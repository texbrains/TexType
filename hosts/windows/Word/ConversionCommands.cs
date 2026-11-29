using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using Task = System.Threading.Tasks.Task;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// The conversion commands, for the selection or the whole document (asked first): equations into Word equations,
/// MathType objects or LaTeX text, and LaTeX written in the text into equations of the format the user inserts in.
/// Everything is read first, the app converts it all in one request, and the answer is written in one undo entry,
/// from the end backwards. An equation the app cannot convert stays as it is; the user is told which and why.
/// </summary>
internal sealed class ConversionCommands(WordApplication word, OfficeDispatcher ui, Hello hello)
{
    public void Convert(ConvertTarget target, bool wholeDocument)
    {
        var scope = Scope(wholeDocument, Texts.ConvertDocumentQuestion);
        if (scope is null) return;
        List<FoundEquation> equations;
        try
        {
            equations = DocumentEquations.In(scope)
                .Where(equation => !AlreadyIn(equation, target, out var same) || Dispose(same))
                .ToList();
        }
        finally
        {
            ComObjects.Release(scope);
        }
        if (equations.Count == 0)
        {
            Feedback.Tell(word, Texts.NothingToConvert);
            return;
        }
        var request = new ConvertEquations(
            equations.Select(equation => equation.Request()).ToArray(), target, EquationLayout.MathFont(equations[0].Range));
        _ = RunAsync(request, equations, answer =>
        {
            var converted = (answer as EquationsConverted)?.Equations
                ?? throw new ProtocolException($"the app answered convertEquations with {answer.GetType().Name}");
            if (converted.Length != equations.Count)
                throw new ProtocolException($"the app converted {converted.Length} of {equations.Count} equations");
            WriteConversions(equations, request.Equations, converted);
        });
    }

    public void LatexToEquations(bool wholeDocument)
    {
        var scope = Scope(wholeDocument, Texts.LatexDocumentQuestion);
        if (scope is null) return;
        try
        {
            var paragraphs = LatexParagraphs.Read(scope, wholeDocument ? null : (scope.Start, scope.End));
            if (paragraphs.Count == 0)
            {
                Feedback.Tell(word, Texts.NoLatexFound);
                return;
            }
            var request = new LatexToEquations(
                paragraphs.Select(paragraph => paragraph.Request).ToArray(), EquationLayout.MathFont(scope));
            _ = RunAsync(request, paragraphs, answer =>
            {
                var found = (answer as LatexConverted)?.Paragraphs
                    ?? throw new ProtocolException($"the app answered latexToEquations with {answer.GetType().Name}");
                if (found.Length != paragraphs.Count)
                    throw new ProtocolException($"the app answered for {found.Length} of {paragraphs.Count} paragraphs");
                WriteLatex(paragraphs, found);
            });
        }
        finally
        {
            ComObjects.Release(scope);
        }
    }

    // The selection (it must hold something), or the document's text after the user agreed.
    private Range? Scope(bool wholeDocument, string question)
    {
        if (wholeDocument)
        {
            if (!Feedback.Confirm(word, question)) return null;
            var document = word.ActiveDocument;
            try { return document.Content; }
            finally { ComObjects.Release(document); }
        }
        var selection = word.Selection;
        try
        {
            if (selection.Start == selection.End) throw new InvalidOperationException(Texts.SelectContentFirst);
            return selection.Range;
        }
        finally
        {
            ComObjects.Release(selection);
        }
    }

    private static bool AlreadyIn(FoundEquation equation, ConvertTarget target, out FoundEquation same)
    {
        same = equation;
        return target == ConvertTarget.WordEquation && equation.Format == EquationFormat.WordEquation
            || target == ConvertTarget.MathType && equation.Format == EquationFormat.MathType;
    }

    private static bool Dispose(IDisposable disposable)
    {
        disposable.Dispose();
        return false;
    }

    private async Task RunAsync<T>(RequestBody request, List<T> held, Action<ResponseBody> write) where T : IDisposable
    {
        try
        {
            var answer = await AppClient.SendAsync(hello, request).ConfigureAwait(false);
            await ui.InvokeAsync(() => write(answer)).ConfigureAwait(false);
        }
        catch (Exception error)
        {
            await ui.InvokeAsync(() => Feedback.Report(word, error)).ConfigureAwait(false);
        }
        finally
        {
            await ui.InvokeAsync(() => held.ForEach(item => item.Dispose())).ConfigureAwait(false);
        }
    }

    // Each equation's result over it, through one batch: an equation that did not convert, or whose write fails, stays
    // as it is and is listed. An inline MathType object stays inline; LaTeX text takes the type Word gives an equation
    // there; a MathType display equation's paragraph that gets something else gets the body style back.
    private void WriteConversions(List<FoundEquation> equations, ConvertEquation[] requests, Converted[] converted)
    {
        using var batch = new FormulaBatch(word, Texts.UndoConvert);
        for (var index = 0; index < equations.Count; index++)
        {
            var (equation, result) = (equations[index], converted[index]);
            if (result is ConversionFailed failed)
            {
                batch.Skip(failed.Message);
                continue;
            }
            var fromMathType = equation.Format == EquationFormat.MathType;
            var shape = equation.Display ? Shape.Display : fromMathType ? Shape.Inline : Shape.Auto;
            batch.Add(equation.Range.Duplicate, Item(result), new Placement(shape, leavesMathTypeDisplay: equation.Display && fromMathType),
                originalPackage: requests[index].WordOpenXml);
        }
        batch.Run();
    }

    private static WriteItem Item(Converted result) => result switch
    {
        ConvertedFormula formula => WriteItem.Of(formula.Formula),
        ConvertedLatex latex => new TextItem(latex.Text),
        _ => throw new ProtocolException($"the app's result is {result.GetType().Name}"),
    };

    // The formulas found in the paragraphs' text over their LaTeX, through one batch; a display formula in running text
    // gets a paragraph of its own. One that did not convert, or whose write fails, stays as text and is listed.
    private void WriteLatex(List<LatexParagraph> paragraphs, FoundLatex[][] found)
    {
        using var batch = new FormulaBatch(word, Texts.UndoLatexToEquations);
        for (var index = 0; index < paragraphs.Count; index++)
        {
            foreach (var formula in found[index])
            {
                if (formula.Result is ConversionFailed failed)
                {
                    batch.Skip($"{formula.Source}: {failed.Message}");
                    continue;
                }
                using var span = paragraphs[index].Locate(formula);
                if (span is null) continue;
                var placement = new Placement(formula.Display ? Shape.Display : Shape.Auto,
                    ownParagraph: formula.Display && !span.AloneInParagraph);
                batch.Add(span.Range.Duplicate, Item(formula.Result), placement, label: formula.Source);
            }
        }
        batch.Run(Texts.NoLatexFound);
    }
}
