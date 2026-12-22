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
internal sealed class NumberingCommands(WordApplication word, OfficeDispatcher ui, Hello hello, Action changed)
{
    public void UpdateNumbers(SettingsView settings)
    {
        var (document, format, series) = Numbering(settings);
        try
        {
            new FormulaBatch(word, Texts.UndoUpdateNumbers).Run(
                before: () => EquationBreaks.Ensure(document, format, series),
                after: () => NumberUpdate.Numbers(document, series));
            word.StatusBar = Texts.Status(Texts.NumbersUpdated);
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
        var pick = found.Where(equation => equation.Display && !RangeQueries.InTable(equation.Range) && !DocumentNumbering.IsNumbered(equation)).ToList();
        Release(found.Except(pick));
        if (pick.Count == 0)
        {
            Feedback.Tell(word, inTables > 0 ? Texts.NoNumberInTable : Texts.NothingToNumber);
            ComObjects.Release(document);
            return;
        }
        var mathTypes = pick.Where(equation => equation.Format == EquationFormat.MathType).ToList();
        // The numbers from the first picked equation on change (from the first break placed, to the end, when one was), to
        // the restart after the last one, read when the numbers are updated: the numbers written before move it on (Word
        // moves a range along with what is inserted before it). Nothing is inserted before the first one.
        var first = pick.Min(equation => equation.Range.Start);
        int? placed = null;
        List<MathTypeLayout.Plan> Plans()
        {
            MathTypeLayout.Plan? shared = null;
            return mathTypes.Select(equation => shared = MathTypeLayout.Read(equation.Range, shared)).ToList();
        }
        var plans = Plans();
        Renumber(document, pick.Where(equation => equation.Format == EquationFormat.WordEquation).ToList(),
            series, format, Texts.UndoNumberEquations,
            before: () => DocumentNumbering.SetFormat(document, format),
            afterEquations: _ =>
            {
                for (var index = mathTypes.Count - 1; index >= 0; index--)
                    AddMathTypeNumber(document, mathTypes[index].Range, format, plans[index]);
                placed = EquationBreaks.Ensure(document, format, series);
            },
            held: mathTypes, restart: () => plans = Plans(),
            update: () => NumberUpdate.From(document, Math.Min(placed ?? int.MaxValue, first), series, toEnd: placed is not null,
                through: pick.Max(equation => equation.Range.Start)));
        if (inTables > 0) word.StatusBar = Texts.Status(Texts.SkippedInTables(inTables));
    }

    public void RemoveNumbers(SettingsView settings)
    {
        var scope = Scope(false, string.Empty);
        if (scope is null) return;
        var (document, _, series) = Numbering(settings);
        List<FoundEquation> found;
        try { found = DocumentEquations.In(scope); }
        finally { ComObjects.Release(scope); }
        var pick = found.Where(DocumentNumbering.IsNumbered).ToList();
        Release(found.Except(pick));
        if (pick.Count == 0)
        {
            Feedback.Tell(word, Texts.NothingNumbered);
            ComObjects.Release(document);
            return;
        }
        var mathTypes = pick.Where(equation => equation.Format == EquationFormat.MathType).ToList();
        var first = pick.Min(equation => equation.Range.Start);
        Renumber(document, pick.Where(equation => equation.Format == EquationFormat.WordEquation).ToList(),
            series, null, Texts.UndoRemoveNumbers,
            before: () => { },
            afterEquations: _ => mathTypes.AsEnumerable().Reverse().ToList().ForEach(equation => MathTypeNumber.Remove(equation.Range)),
            held: mathTypes,
            update: () => NumberUpdate.From(document, first, series, through: pick.Max(equation => equation.Range.Start)));
    }

    /// <summary>A number format of the user's own, entered over the document's; null when the user cancelled.</summary>
    public NumberPattern? AskFormat(SettingsView settings)
    {
        var document = word.ActiveDocument;
        try { return NumberFormatDialog.Ask(Feedback.Owner(word), Texts.NumberFormatTitle, DocumentNumbering.Format(document, settings.NumberFormat)); }
        finally { ComObjects.Release(document); }
    }

    /// <summary>The document's number format changed to <paramref name="format"/>: every number of it, and its breaks and references, follow.</summary>
    public void ChangeFormat(NumberPattern format, SettingsView settings)
    {
        var (document, _, series) = Numbering(settings);
        List<FoundEquation> found;
        var content = document.Content;
        try { found = DocumentEquations.In(content); }
        finally { ComObjects.Release(content); }
        var pick = found.Where(DocumentNumbering.IsNumbered).ToList();
        Release(found.Except(pick));
        var mathTypes = pick.Where(equation => equation.Format == EquationFormat.MathType).ToList();
        Renumber(document, pick.Where(equation => equation.Format == EquationFormat.WordEquation).ToList(),
            series, format, Texts.UndoNumberFormat,
            before: () =>
            {
                DocumentNumbering.SetFormat(document, format);
                EquationBreaks.Retarget(document, format);
            },
            afterEquations: changes =>
            {
                for (var index = mathTypes.Count - 1; index >= 0; index--)
                    changes.AddRange(ReplaceMathTypeNumber(mathTypes[index].Range, format));
                // the breaks only where numbers count from them: in a document without numbers a hidden break at its
                // start would give text written there its hidden style (WPS, measured: the text replaced in the whole
                // document took it)
                if (pick.Count > 0) EquationBreaks.Ensure(document, format, series);
            },
            held: mathTypes,
            update: () => NumberUpdate.Numbers(document, series));
    }

    /// <summary>A reference at the end of the selection to the numbered equation chosen in the dialog.</summary>
    public void InsertReference(SettingsView settings)
    {
        var document = word.ActiveDocument;
        var selection = word.Selection;
        var caret = selection.Range;
        caret.Collapse(WdCollapseDirection.wdCollapseEnd);
        var targets = EquationReferences.Targets(document, DocumentNumbering.Format(document, settings.NumberFormat));
        try
        {
            if (targets.Count == 0)
            {
                Feedback.Tell(word, Texts.NoNumberedEquations);
                return;
            }
            var before = targets.FindLastIndex(target => target.Equation.Range.Start < caret.Start);
            var chosen = ReferenceDialog.Show(Feedback.Owner(word), targets, Math.Max(0, before));
            if (chosen < 0) return;
            var target = targets[chosen];
            var frame = target.Equation.Format == EquationFormat.WordEquation ? EquationReferences.FrameOf(target.Equation) : null;
            using (new DocumentWrite(word, Texts.UndoInsertReference, caret))
                EquationReferences.Insert(document, target, frame, caret);
        }
        finally
        {
            targets.ForEach(target => target.Dispose());
            ComObjects.Release(caret);
            ComObjects.Release(selection);
            ComObjects.Release(document);
        }
    }

    public void InsertBreak(bool chapter, SettingsView settings)
    {
        var (document, format, series) = Numbering(settings);
        var selection = word.Selection;
        Range? paragraph = null;
        try
        {
            var at = selection.Range;
            try { paragraph = RangeQueries.ParagraphOf(at); }
            finally { ComObjects.Release(at); }
            var start = paragraph.Start;
            new FormulaBatch(word, Texts.UndoInsertBreak).Run(
                before: () =>
                {
                    EquationBreaks.InsertBefore(document, start, chapter, series);
                    // a new break restarts the counters only where the format numbers by it
                    EquationBreaks.Retarget(document, format);
                },
                // the chapter or section of everything after the new break changes
                after: () => NumberUpdate.From(document, start, series, toEnd: true));
        }
        finally
        {
            ComObjects.Release(paragraph);
            ComObjects.Release(selection);
            ComObjects.Release(document);
        }
    }

    // The Word equations get their new numbers from the app, in <format> (none: their numbers are taken off; without Word
    // equations only the changes around them run); everything in one undo entry, every number updated at its end. Whatever
    // inserts or deletes text next to an equation (MathType numbers, breaks) runs after the Word equations are written, in
    // <afterEquations>, which adds the references to write again after its numbers: an insertion right before an equation's
    // range drags the range's start along (Word 16, measured: a rewritten MathType number in the paragraph before made the
    // next equation's range start inside it). A Word equation the user changed while the app worked is left as it is and
    // listed. The document is released at the end; the ribbon is told (the format menu shows the document's format).
    private void Renumber(Document document, List<FoundEquation> equations, string series, NumberPattern? format, string undoName,
        Action before, Action<List<ReferenceChange>> afterEquations, List<FoundEquation> held, Action update, Action? restart = null)
    {
        void Write(IReadOnlyList<Converted>? converted, IReadOnlyList<string> exports)
        {
            using var batch = new FormulaBatch(word, undoName);
            foreach (var equation in held) batch.Hold(equation.Range);
            // the bookmarks references point at, put back over each rewritten number (none when the number is removed)
            var marks = new List<NumberMarks>();
            var changes = new List<ReferenceChange>();
            for (var index = 0; index < equations.Count; index++)
            {
                switch (converted![index])
                {
                    case ConversionFailed failed: batch.Skip(failed.Message); break;
                    case ConvertedFormula when equations[index].Changed: batch.Skip(Texts.ChangedMeanwhile); break;
                    case ConvertedFormula formula:
                        batch.Add(equations[index].Range.Duplicate, WriteItem.Of(formula.Formula), new Placement(Shape.Display),
                            originalPackage: exports[index]);
                        marks.Add(format is null ? NumberMarks.None : EquationReferences.MarksOnEquation(equations[index].Range, exports[index]));
                        break;
                    default: throw new ProtocolException($"the app's result is {converted[index].GetType().Name}");
                }
            }
            batch.Run(before: before, after: () =>
            {
                afterEquations(changes);
                EquationReferences.Rewrite(document, changes);
                update();
            }, each: (index, range) =>
            {
                if (format is not null)
                    changes.AddRange(EquationReferences.Rebind(document, marks[index], range, mathType: false, NumberFrame.Of(format)));
            }, restart: () =>
                {
                    changes.Clear();
                    restart?.Invoke();
                });
            changed();
        }

        if (equations.Count == 0)
        {
            try { Write(Array.Empty<Converted>(), Array.Empty<string>()); }
            finally { Release(held); ComObjects.Release(document); }
            return;
        }
        List<string> exports;
        NumberEquations request;
        try
        {
            exports = equations.Select(equation => equation.Export()).ToList();
            var number = format is null ? null : new EquationNumbering(series, format.Parts);
            request = new NumberEquations(
                equations.Select((equation, index) =>
                    new NumberEquation(EquationXml.ForApp(exports[index]), EquationLayout.EquationSize(equation.Range), number)).ToArray(),
                EquationLayout.MathFont(equations[0].Range));
        }
        catch
        {
            Release(equations);
            Release(held);
            ComObjects.Release(document);
            throw;
        }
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

    private (Document Document, NumberPattern Format, string Series) Numbering(SettingsView settings)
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

    private static void Release(IEnumerable<FoundEquation> equations)
    {
        foreach (var equation in equations.ToList()) equation.Dispose();
    }

    // TAB and MathType's number after the object, and the paragraph laid out as a numbered display equation.
    private static void AddMathTypeNumber(Document document, Range shape, NumberPattern format, MathTypeLayout.Plan plan)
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

    private static int ParagraphEnd(Range range)
    {
        var paragraph = RangeQueries.ParagraphOf(range);
        try { return paragraph.End; }
        finally { ComObjects.Release(paragraph); }
    }

    // MathType's number written again in another format, where it was; the references to write again.
    private static List<ReferenceChange> ReplaceMathTypeNumber(Range shape, NumberPattern format)
    {
        var marks = EquationReferences.MarksOnMathType(shape);
        if (MathTypeNumber.Delete(shape) is not { } start) return [];
        // WPS: where the number was, read again: deleting a number a reference points at changed the text before the
        // object (12.1.0.29690, measured: 32 characters), and the number ends the object's paragraph
        if (OfficeHost.IsWps) start = ParagraphEnd(shape) - 1;
        var at = RangeQueries.At(shape, start, start);
        try
        {
            using (var pending = XmlImport.ReplaceRange(at, EquationXml.SingleParagraphPackage(MathTypeNumber.Runs(format).ToArray())))
                XmlImport.Finish(at, pending);
            var document = shape.Document;
            try { return EquationReferences.Rebind(document, marks, shape, mathType: true, NumberFrame.Of(format)); }
            finally { ComObjects.Release(document); }
        }
        finally
        {
            ComObjects.Release(at);
        }
    }
}
