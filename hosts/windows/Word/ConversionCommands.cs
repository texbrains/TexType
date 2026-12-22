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
/// A numbered display equation keeps its number in the new format (a Word equation's in its OMML, a MathType object's
/// field after it) and its references keep pointing at it; LaTeX text has no number.
/// </summary>
internal sealed class ConversionCommands(WordApplication word, OfficeDispatcher ui, Hello hello)
{
    public void Convert(ConvertTarget target, bool wholeDocument, SettingsView settings)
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
        ConvertEquations request;
        Numbered numbered;
        string[] originals;
        try
        {
            var exports = equations.Select(equation => equation.Export()).ToArray();
            numbered = ReadNumbers(equations, exports, settings);
            originals = equations.Select((equation, index) => numbered.Formats[index] is not null && equation.Format == EquationFormat.MathType
                ? NumberedExport(equation.Range)
                : exports[index]).ToArray();
            request = new ConvertEquations(
                equations.Select((equation, index) => equation.Request(exports[index],
                    target == ConvertTarget.WordEquation && numbered.Formats[index] is { } format ? new EquationNumbering(numbered.Series, format.Parts) : null)).ToArray(),
                target, EquationLayout.MathFont(equations[0].Range));
        }
        catch
        {
            equations.ForEach(equation => equation.Dispose());
            throw;
        }
        _ = RunAsync(request, equations, answer =>
        {
            var converted = (answer as EquationsConverted)?.Equations
                ?? throw new ProtocolException($"the app answered convertEquations with {answer.GetType().Name}");
            if (converted.Length != equations.Count)
                throw new ProtocolException($"the app converted {converted.Length} of {equations.Count} equations");
            WriteConversions(equations, originals, converted, numbered);
        });
    }

    private static string NumberedExport(Range shape)
    {
        var range = WithNumber(shape);
        try { return range.WordOpenXML; }
        finally { ComObjects.Release(range); }
    }

    // A numbered MathType object with its number: the result replaces both (it brings its own number, or none).
    private static Range WithNumber(Range shape)
    {
        var range = shape.Duplicate;
        range.End = MathTypeNumber.EndOf(shape) ?? shape.End;
        return range;
    }

    // The number format of each numbered display equation (null: it has no number), with the reference bookmarks on the
    // number; the document's series, and the main text's format.
    private sealed class Numbered(NumberPattern?[] formats, NumberMarks[] marks, string series, NumberPattern main)
    {
        public NumberPattern?[] Formats { get; } = formats;
        public NumberMarks[] Marks { get; } = marks;
        public string Series { get; } = series;
        public NumberPattern Main { get; } = main;
    }

    private Numbered ReadNumbers(List<FoundEquation> equations, string[] exports, SettingsView settings)
    {
        var document = word.ActiveDocument;
        try
        {
            var formats = NumberFormats.Of(document, settings.NumberFormat);
            var written = equations.Select(equation =>
                equation.Display && DocumentNumbering.IsNumbered(equation) ? formats.At(equation.Range) : null).ToArray();
            var marks = equations.Select((equation, index) => written[index] is null ? NumberMarks.None
                : equation.Format == EquationFormat.WordEquation ? EquationReferences.MarksOnEquation(equation.Range, () => exports[index])
                : EquationReferences.MarksOnMathType(equation.Range)).ToArray();
            return new Numbered(written, marks, DocumentNumbering.Label(word, document), formats.Main);
        }
        finally
        {
            ComObjects.Release(document);
        }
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

    // Each equation's result over it, through one batch: an equation that did not convert, that the user changed while
    // the app worked, or whose write fails, stays as it is and is listed. An inline MathType object stays inline; LaTeX
    // text takes the type Word gives an equation there; a MathType display equation's paragraph that gets something
    // else gets the body style back. A numbered MathType object is replaced with its number (the result brings its own,
    // or none); the reference bookmarks are put on the new number, the breaks the format needs placed, and every number
    // updated, in the equations' document (not the active one: the user may have switched meanwhile).
    private void WriteConversions(List<FoundEquation> equations, string[] originals, Converted[] converted, Numbered numbered)
    {
        using var batch = new FormulaBatch(word, Texts.UndoConvert);
        var written = new List<(NumberMarks Marks, bool MathType, NumberPattern? Format)>();
        for (var index = 0; index < equations.Count; index++)
        {
            var (equation, result) = (equations[index], converted[index]);
            if (result is ConversionFailed failed)
            {
                batch.Skip(failed.Message);
                continue;
            }
            if (equation.Changed)
            {
                batch.Skip(Texts.ChangedMeanwhile);
                continue;
            }
            var fromMathType = equation.Format == EquationFormat.MathType;
            var shape = equation.Display ? Shape.Display : fromMathType ? Shape.Inline : Shape.Auto;
            var format = numbered.Formats[index];
            var item = Item(result, format);
            var target = format is not null && fromMathType ? WithNumber(equation.Range) : equation.Range.Duplicate;
            written.Add((item is TextItem ? NumberMarks.None : numbered.Marks[index], item is MathTypeItem, format));
            batch.Add(target, item, new Placement(shape, leavesMathTypeDisplay: equation.Display && fromMathType),
                originalPackage: originals[index]);
        }
        if (numbered.Formats.All(format => format is null))
        {
            batch.Run();
            return;
        }
        var document = equations[0].Range.Document;
        try
        {
            var changes = new List<ReferenceChange>();
            batch.Run(after: () =>
            {
                EquationReferences.Rewrite(document, changes);
                EquationBreaks.Ensure(document, numbered.Main, numbered.Series);
                NumberUpdate.Numbers(document, numbered.Series);
            }, each: (index, range) =>
            {
                if (written[index] is (var marks, var mathType, { } format))
                    changes.AddRange(EquationReferences.Rebind(document, marks, range, mathType, NumberFrame.Of(format)));
            }, restart: changes.Clear);
        }
        finally
        {
            ComObjects.Release(document);
        }
    }

    private static WriteItem Item(Converted result, NumberPattern? number) => result switch
    {
        ConvertedFormula formula => WriteItem.Of(formula.Formula, number),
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
                // none: outside the selection, or no longer in the paragraph
                using var span = paragraphs[index].Locate(formula);
                if (span is null) continue;
                if (formula.Result is ConversionFailed failed)
                {
                    batch.Skip($"{formula.Source}: {failed.Message}");
                    continue;
                }
                var placement = new Placement(formula.Display ? Shape.Display : Shape.Auto,
                    ownParagraph: formula.Display && !span.AloneInParagraph);
                batch.Add(span.Range.Duplicate, Item(formula.Result, null), placement, label: formula.Source);
            }
        }
        batch.Run(Texts.NoLatexFound);
    }
}
