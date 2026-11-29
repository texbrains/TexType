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
            WriteConversions(equations, converted);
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

    private void WriteConversions(List<FoundEquation> equations, Converted[] converted)
    {
        // what the writes need is read before the undo record starts
        MathTypeLayout.Plan? first = null;
        var plans = equations.Select((equation, index) =>
            converted[index] is ConvertedMathType && equation.Display ? first = MathTypeLayout.Read(equation.Range, first) : null).ToList();
        var failures = new List<string>();
        var written = 0;
        using (new DocumentWrite(word, Texts.UndoConvert, equations[0].Range))
        {
            for (var index = equations.Count - 1; index >= 0; index--)
            {
                var (equation, result) = (equations[index], converted[index]);
                if (result is ConversionFailed failed)
                {
                    failures.Add(failed.Message);
                    continue;
                }
                var target = equation.Display ? equation.DisplayContent() : equation.Range.Duplicate;
                try
                {
                    WriteOne(target, result, equation.Display, equation.Format == EquationFormat.MathType, plans[index]);
                    written++;
                }
                finally
                {
                    ComObjects.Release(target);
                }
            }
        }
        Feedback.Summary(word, written, failures);
    }

    // One equation's result over its range. A display MathType paragraph that becomes something else gets the
    // document's body style back, centred as a display equation's paragraph.
    private static void WriteOne(Range target, Converted result, bool display, bool fromMathType, MathTypeLayout.Plan? plan)
    {
        Range? written = null;
        try
        {
            switch (result)
            {
                case ConvertedLatex latex:
                    written = WriteText(target, latex.Text);
                    break;
                case ConvertedWordEquation equation:
                    // an inline MathType object stays inline; LaTeX text takes the type Word gives an equation there
                    written = EquationWriter.Write(target, EquationXml.Parse(equation.Omml),
                        display ? WdOMathType.wdOMathDisplay : fromMathType ? WdOMathType.wdOMathInline : null);
                    EquationLayout.ApplySize(written, equation.FontSizePt);
                    break;
                case ConvertedMathType mathType:
                    written = MathTypeWriter.Write(target, mathType.AsEdited(), plan);
                    break;
                default:
                    throw new ProtocolException($"the app's result is {result.GetType().Name}");
            }
            if (display && fromMathType && result is not ConvertedMathType) EquationLayout.BodyDisplayParagraph(written);
            else if (display && result is ConvertedWordEquation) EquationLayout.CenterDisplayParagraph(written);
        }
        finally
        {
            ComObjects.Release(written);
        }
    }

    // Plain text in an equation's place, imported as the equation was (setting the range's text would leave it inside
    // the math zone, as math). Returns the text's range.
    private static Range WriteText(Range target, string text)
    {
        var start = target.Start;
        using var pending = XmlImport.ReplaceRange(target, EquationXml.SingleTextPackage(text));
        var range = RangeQueries.At(target, start, start + text.Length);
        if (range.Text != text)
            throw new InvalidOperationException("Word did not write the LaTeX text where the equation was.");
        XmlImport.Finish(range, pending);
        return range;
    }

    private void WriteLatex(List<LatexParagraph> paragraphs, FoundLatex[][] found)
    {
        var spans = new List<(LatexSpan Span, FoundLatex Found, MathTypeLayout.Plan? Plan)>();
        var failures = new List<string>();
        MathTypeLayout.Plan? first = null;
        try
        {
            for (var index = 0; index < paragraphs.Count; index++)
            {
                foreach (var formula in found[index])
                {
                    if (formula.Result is ConversionFailed failed)
                    {
                        failures.Add($"{formula.Source}: {failed.Message}");
                        continue;
                    }
                    var span = paragraphs[index].Locate(formula);
                    if (span is null) continue;
                    var plan = formula.Result is ConvertedMathType && formula.Display ? first = MathTypeLayout.Read(span.Range, first) : null;
                    spans.Add((span, formula, plan));
                }
            }
            if (spans.Count == 0)
            {
                Feedback.Summary(word, 0, failures, Texts.NoLatexFound);
                return;
            }
            using (new DocumentWrite(word, Texts.UndoLatexToEquations, spans[0].Span.Range))
            {
                for (var index = spans.Count - 1; index >= 0; index--)
                {
                    var (span, formula, plan) = spans[index];
                    if (formula.Display && !span.AloneInParagraph)
                    {
                        // a display formula in running text gets a paragraph of its own
                        span.Range.Text = string.Empty;
                        EquationLayout.IsolateDisplayParagraph(span.Range);
                    }
                    WriteOne(span.Range, formula.Result, formula.Display, fromMathType: false, plan);
                }
            }
            Feedback.Summary(word, spans.Count, failures);
        }
        finally
        {
            spans.ForEach(span => span.Span.Dispose());
        }
    }
}
