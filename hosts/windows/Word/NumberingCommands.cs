using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using Task = System.Threading.Tasks.Task;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// The numbering commands that change the document without the editor, each one undo entry ending with every number
/// updated: update numbers (missing chapter / section breaks placed first: headings added since, by anyone); number
/// the display equations of the selection or the document that have none (not in table cells); remove the numbers of
/// the selection; change the document's number format (every number rewritten, the breaks' restarts set to match);
/// insert a chapter or section break. A Word equation's number is changed by the app from the equation's own OMML
/// (numberEquations, never through LaTeX); a MathType number is MathType's field, written here.
/// </summary>
internal sealed class NumberingCommands(WordApplication word, OfficeDispatcher ui, Hello hello)
{
    public void UpdateNumbers(SettingsView settings)
    {
        var (document, format, series) = Numbering(settings);
        try
        {
            new FormulaBatch(word, Texts.UndoUpdateNumbers).Run(
                before: () => EquationBreaks.Ensure(document, format, series),
                after: () => NumberUpdate.All(document));
            word.StatusBar = Texts.Failed(Texts.NumbersUpdated);
        }
        finally
        {
            ComObjects.Release(document);
        }
    }

    public void NumberDisplay(bool wholeDocument, SettingsView settings)
    {
        var scope = Scope(wholeDocument, Texts.NumberDocumentQuestion);
        if (scope is null) return;
        var (document, format, series) = Numbering(settings);
        List<FoundEquation> found;
        try { found = DocumentEquations.In(scope); }
        finally { ComObjects.Release(scope); }
        var inTables = found.Count(equation => equation.Display && RangeQueries.InTable(equation.Range));
        var pick = found.Where(equation => equation.Display && !RangeQueries.InTable(equation.Range) && !IsNumbered(equation)).ToList();
        Release(found.Except(pick));
        if (pick.Count == 0)
        {
            Feedback.Tell(word, inTables > 0 ? Texts.NoNumberInTable : Texts.NothingToNumber);
            ComObjects.Release(document);
            return;
        }
        var mathTypes = pick.Where(equation => equation.Format == EquationFormat.MathType).ToList();
        MathTypeLayout.Plan? shared = null;
        var plans = mathTypes.Select(equation => shared = MathTypeLayout.Read(equation.Range, shared)).ToList();
        Renumber(document, pick.Where(equation => equation.Format == EquationFormat.WordEquation).ToList(),
            new EquationNumbering(series, format), Texts.UndoNumberEquations,
            before: () => DocumentNumbering.SetFormat(document, format),
            afterEquations: () =>
            {
                for (var index = mathTypes.Count - 1; index >= 0; index--)
                    AddMathTypeNumber(document, mathTypes[index].Range, format, plans[index]);
                EquationBreaks.Ensure(document, format, series);
            },
            held: mathTypes);
        if (inTables > 0) word.StatusBar = Texts.Failed(Texts.SkippedInTables(inTables));
    }

    public void RemoveNumbers(SettingsView settings)
    {
        var scope = Scope(false, string.Empty);
        if (scope is null) return;
        var (document, _, _) = Numbering(settings);
        List<FoundEquation> found;
        try { found = DocumentEquations.In(scope); }
        finally { ComObjects.Release(scope); }
        var pick = found.Where(IsNumbered).ToList();
        Release(found.Except(pick));
        if (pick.Count == 0)
        {
            Feedback.Tell(word, Texts.NothingNumbered);
            ComObjects.Release(document);
            return;
        }
        var mathTypes = pick.Where(equation => equation.Format == EquationFormat.MathType).ToList();
        Renumber(document, pick.Where(equation => equation.Format == EquationFormat.WordEquation).ToList(), null,
            Texts.UndoRemoveNumbers,
            before: () => { },
            afterEquations: () => mathTypes.AsEnumerable().Reverse().ToList().ForEach(equation => RemoveMathTypeNumber(equation.Range)),
            held: mathTypes);
    }

    public void ChangeFormat(NumberFormat format, SettingsView settings)
    {
        var (document, _, series) = Numbering(settings);
        List<FoundEquation> found;
        var content = document.Content;
        try { found = DocumentEquations.In(content); }
        finally { ComObjects.Release(content); }
        var pick = found.Where(IsNumbered).ToList();
        Release(found.Except(pick));
        var mathTypes = pick.Where(equation => equation.Format == EquationFormat.MathType).ToList();
        Renumber(document, pick.Where(equation => equation.Format == EquationFormat.WordEquation).ToList(),
            new EquationNumbering(series, format), Texts.UndoNumberFormat,
            before: () =>
            {
                DocumentNumbering.SetFormat(document, format);
                EquationBreaks.Retarget(document, format);
            },
            afterEquations: () =>
            {
                for (var index = mathTypes.Count - 1; index >= 0; index--)
                    ReplaceMathTypeNumber(mathTypes[index].Range, format);
                EquationBreaks.Ensure(document, format, series);
            },
            held: mathTypes);
    }

    public void InsertBreak(bool chapter, SettingsView settings)
    {
        var (document, _, series) = Numbering(settings);
        var selection = word.Selection;
        Range? paragraph = null;
        try
        {
            var at = selection.Range;
            try { paragraph = RangeQueries.ParagraphOf(at); }
            finally { ComObjects.Release(at); }
            var start = paragraph.Start;
            new FormulaBatch(word, Texts.UndoInsertBreak).Run(
                before: () => EquationBreaks.InsertBefore(document, start, chapter, series),
                after: () => NumberUpdate.All(document));
        }
        finally
        {
            ComObjects.Release(paragraph);
            ComObjects.Release(selection);
            ComObjects.Release(document);
        }
    }

    // The Word equations get their new numbers from the app (none: there are none, only the changes around them run);
    // everything in one undo entry, every number updated at its end. Whatever inserts or deletes text next to an
    // equation (MathType numbers, breaks) runs after the Word equations are written: an insertion right before an
    // equation's range drags the range's start along (Word 16, measured: a rewritten MathType number in the paragraph
    // before made the next equation's range start inside it). The document is released at the end.
    private void Renumber(Document document, List<FoundEquation> equations, EquationNumbering? number, string undoName,
        Action before, Action afterEquations, List<FoundEquation> held)
    {
        void Write(IReadOnlyList<Converted>? converted, IReadOnlyList<string> exports)
        {
            using var batch = new FormulaBatch(word, undoName);
            for (var index = 0; index < equations.Count; index++)
            {
                switch (converted![index])
                {
                    case ConversionFailed failed: batch.Skip(failed.Message); break;
                    case ConvertedFormula formula:
                        batch.Add(equations[index].Range.Duplicate, WriteItem.Of(formula.Formula), new Placement(Shape.Display),
                            originalPackage: exports[index]);
                        break;
                    default: throw new ProtocolException($"the app's result is {converted[index].GetType().Name}");
                }
            }
            batch.Run(before: before, after: () =>
            {
                afterEquations();
                NumberUpdate.All(document);
            });
        }

        if (equations.Count == 0)
        {
            try { Write(Array.Empty<Converted>(), Array.Empty<string>()); }
            finally { Release(held); ComObjects.Release(document); }
            return;
        }
        var exports = equations.Select(equation => ExistingEquation.Export(equation.Range)).ToList();
        var request = new NumberEquations(
            equations.Select((equation, index) => new NumberEquation(exports[index], EquationLayout.EquationSize(equation.Range))).ToArray(),
            number, EquationLayout.MathFont(equations[0].Range));
        _ = RunAsync(request, answer =>
        {
            var converted = (answer as EquationsConverted)?.Equations
                ?? throw new ProtocolException($"the app answered numberEquations with {answer.GetType().Name}");
            if (converted.Length != equations.Count)
                throw new ProtocolException($"the app numbered {converted.Length} of {equations.Count} equations");
            Write(converted, exports);
        }, () =>
        {
            Release(equations);
            Release(held);
            ComObjects.Release(document);
        });
    }

    private async Task RunAsync(RequestBody request, Action<ResponseBody> write, Action release)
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
            await ui.InvokeAsync(release).ConfigureAwait(false);
        }
    }

    private (Document Document, NumberFormat Format, string Series) Numbering(SettingsView settings)
    {
        var document = word.ActiveDocument;
        return (document, DocumentNumbering.Format(document, settings.NumberFormat), DocumentNumbering.Label(word, document));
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
            if (selection.Start == selection.End) throw new InvalidOperationException(Texts.SelectEquationsFirst);
            return selection.Range;
        }
        finally
        {
            ComObjects.Release(selection);
        }
    }

    private static bool IsNumbered(FoundEquation equation) => equation.Format == EquationFormat.WordEquation
        ? (equation.Range.Text ?? string.Empty).Contains("#") && DocumentNumbering.SeriesIn(equation.Range) is not null
        : MathTypeNumberField(equation.Range) is { } field && Release(field);

    private static bool Release(Field field)
    {
        ComObjects.Release(field);
        return true;
    }

    private static void Release(IEnumerable<FoundEquation> equations)
    {
        foreach (var equation in equations.ToList()) equation.Dispose();
    }

    // The MTPlaceRef field in the paragraph of a MathType object, if any.
    private static Field? MathTypeNumberField(Range shape)
    {
        var paragraph = RangeQueries.ParagraphOf(shape);
        var fields = paragraph.Fields;
        try
        {
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                var isNumber = (code.Text ?? string.Empty).Contains("MTPlaceRef");
                ComObjects.Release(code);
                if (isNumber) return field;
                ComObjects.Release(field);
            }
            return null;
        }
        finally
        {
            ComObjects.Release(fields);
            ComObjects.Release(paragraph);
        }
    }

    // MathType's number field deleted to the character: from its start mark to its end mark (a MACROBUTTON has no
    // result, so the end mark follows the code). Field.Delete would take the paragraph mark after the field with it
    // (Word's smart paragraph deletion) and join the next paragraph. Returns where the field was.
    private static int? DeleteNumberField(Range shape)
    {
        var field = MathTypeNumberField(shape);
        if (field is null) return null;
        int start, end;
        var code = field.Code;
        try { (start, end) = (code.Start - 1, code.End + 1); }
        finally
        {
            ComObjects.Release(code);
            ComObjects.Release(field);
        }
        var range = RangeQueries.At(shape, start, end);
        try { range.Delete(); }
        finally { ComObjects.Release(range); }
        return start;
    }

    // TAB and MathType's number after the object, and the paragraph laid out as a numbered display equation.
    private static void AddMathTypeNumber(Document document, Range shape, NumberFormat format, MathTypeLayout.Plan plan)
    {
        var after = document.Range(shape.End, shape.End);
        try
        {
            var runs = new List<System.Xml.Linq.XElement> { new(EquationXml.W + "r", new System.Xml.Linq.XElement(EquationXml.W + "tab")) };
            runs.AddRange(MathTypeNumber.Runs(format));
            using (var pending = XmlImport.ReplaceRange(after, EquationXml.SingleParagraphPackage(runs.ToArray())))
                XmlImport.Finish(after, pending);
            MathTypeLayout.ApplyDisplayParagraph(shape, plan);
        }
        finally
        {
            ComObjects.Release(after);
        }
    }

    // MathType's number and the TAB before it taken out; the object's own TAB stays.
    private static void RemoveMathTypeNumber(Range shape)
    {
        if (DeleteNumberField(shape) is not { } start) return;
        if (start > 0 && RangeQueries.TextAt(shape, start - 1, start) == "\t")
        {
            var tab = RangeQueries.At(shape, start - 1, start);
            try { tab.Delete(); }
            finally { ComObjects.Release(tab); }
        }
    }

    // MathType's number written again in another format, where it was.
    private static void ReplaceMathTypeNumber(Range shape, NumberFormat format)
    {
        if (DeleteNumberField(shape) is not { } start) return;
        var at = RangeQueries.At(shape, start, start);
        try
        {
            using var pending = XmlImport.ReplaceRange(at, EquationXml.SingleParagraphPackage(MathTypeNumber.Runs(format).ToArray()));
            XmlImport.Finish(at, pending);
        }
        finally
        {
            ComObjects.Release(at);
        }
    }
}
