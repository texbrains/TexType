using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// The numbering commands that change the document without the editor, each one undo entry ending with every number
/// updated (<see cref="Renumbering"/>): update numbers (missing chapter / section breaks placed first: headings added
/// since, by anyone); number the display equations of the selection or the document that have none (not in table cells);
/// remove the numbers of the selection; change the number format of the main text or of the appendix (every number of that
/// part rewritten, the breaks' restarts set to match); begin the appendix at the caret or cancel it; insert a chapter or
/// section break; insert a reference.
/// </summary>
internal sealed class NumberingCommands(WordApplication word, Renumbering renumbering)
{
    /// <summary>
    /// Every number brought up to date. One in the other part's format (its equation was moved between the main text and the
    /// appendix, or MathType, which has one format, numbered it in the appendix) gets its own part's; one in any third
    /// format was chosen by someone and stays.
    /// </summary>
    public void UpdateNumbers(SettingsView settings)
    {
        var (document, formats, series) = Numbering(settings);
        var strayed = formats.AppendixStart is null || formats.Appendix.Text == formats.Main.Text ? []
            : Numbered(document, equation => DocumentNumbering.WrittenIn(equation, formats.InAppendix(equation.Range) ? formats.Main : formats.Appendix));
        renumbering.Run(document, series, strayed.Select(equation => new Renumbered(equation, formats.At(equation.Range))).ToList(),
            Texts.UndoUpdateNumbers,
            before: () => { },
            after: () => EquationBreaks.Ensure(document, formats.Main, series),
            update: () =>
            {
                NumberUpdate.Numbers(document, series);
                word.StatusBar = Texts.Status(Texts.NumbersUpdated);
            });
    }

    public void NumberDisplay(bool wholeDocument, SettingsView settings)
    {
        var scope = Scope(wholeDocument, Texts.NumberDocumentQuestion);
        if (scope is null) return;
        var (document, formats, series) = Numbering(settings);
        List<FoundEquation> found;
        try { found = DocumentEquations.In(scope); }
        finally { ComObjects.Release(scope); }
        var inTables = found.Count(equation => equation.Display && RangeQueries.InTable(equation.Range));
        var pick = Keep(found, equation => equation.Display && !RangeQueries.InTable(equation.Range) && !DocumentNumbering.IsNumbered(equation));
        if (pick.Count == 0)
        {
            Feedback.Tell(word, inTables > 0 ? Texts.NoNumberInTable : Texts.NothingToNumber);
            ComObjects.Release(document);
            return;
        }
        // The numbers from the first picked equation on change (from the first break placed, to the end, when one was), to
        // the restart after the last one, read when the numbers are updated: the numbers written before move it on (Word
        // moves a range along with what is inserted before it). Nothing is inserted before the first one.
        var first = pick.Min(equation => equation.Range.Start);
        int? placed = null;
        renumbering.Run(document, series, pick.Select(equation => new Renumbered(equation, formats.At(equation.Range))).ToList(),
            Texts.UndoNumberEquations,
            before: () => DocumentNumbering.SetFormat(document, formats.Main),
            after: () => placed = EquationBreaks.Ensure(document, formats.Main, series),
            update: () =>
            {
                NumberUpdate.From(document, Math.Min(placed ?? int.MaxValue, first), series, toEnd: placed is not null,
                    through: pick.Max(equation => equation.Range.Start));
                if (inTables > 0) word.StatusBar = Texts.Status(Texts.SkippedInTables(inTables));
            });
    }

    public void RemoveNumbers(SettingsView settings)
    {
        var scope = Scope(false, string.Empty);
        if (scope is null) return;
        var (document, _, series) = Numbering(settings);
        List<FoundEquation> pick;
        try { pick = Keep(DocumentEquations.In(scope), DocumentNumbering.IsNumbered); }
        finally { ComObjects.Release(scope); }
        if (pick.Count == 0)
        {
            Feedback.Tell(word, Texts.NothingNumbered);
            ComObjects.Release(document);
            return;
        }
        var first = pick.Min(equation => equation.Range.Start);
        renumbering.Run(document, series, pick.Select(equation => new Renumbered(equation, null)).ToList(), Texts.UndoRemoveNumbers,
            before: () => { },
            after: () => { },
            update: () => NumberUpdate.From(document, first, series, through: pick.Max(equation => equation.Range.Start)));
    }

    /// <summary>
    /// A number format of the user's own for the main text or the <paramref name="appendix"/>, entered over the one it has;
    /// null when the user cancelled (or was told that there is no appendix).
    /// </summary>
    public NumberPattern? AskFormat(bool appendix, SettingsView settings)
    {
        var document = word.ActiveDocument;
        try
        {
            var formats = NumberFormats.Of(document, settings.NumberFormat);
            if (appendix && NoAppendix(formats)) return null;
            return NumberFormatDialog.Ask(Feedback.Owner(word), appendix ? Texts.AppendixFormat : Texts.NumberFormatTitle,
                appendix ? formats.Appendix : formats.Main);
        }
        finally
        {
            ComObjects.Release(document);
        }
    }

    /// <summary>
    /// The number format of the main text, or of the <paramref name="appendix"/>, changed to <paramref name="format"/>:
    /// every number of that part, its breaks and the references follow; the appendix's too while they follow the main
    /// text's. False when nothing was done: there is no appendix (the user was told).
    /// </summary>
    public bool ChangeFormat(NumberPattern format, bool appendix, SettingsView settings)
    {
        var (document, formats, series) = Numbering(settings);
        if (appendix && NoAppendix(formats))
        {
            ComObjects.Release(document);
            return false;
        }
        var changed = appendix ? formats with { Chosen = format } : formats with { Main = format };
        var any = false;
        var numbers = Numbered(document, equation =>
        {
            any = true;
            return formats.InAppendix(equation.Range) ? appendix || formats.Chosen is null : !appendix;
        });
        renumbering.Run(document, series, numbers.Select(equation => new Renumbered(equation, changed.At(equation.Range))).ToList(),
            appendix ? Texts.AppendixFormat : Texts.UndoNumberFormat,
            before: () =>
            {
                DocumentNumbering.SetFormat(document, changed.Main);
                if (appendix) NumberFormats.Choose(document, format);
                EquationBreaks.Retarget(document, changed.Main);
            },
            // the breaks only where numbers count from them: in a document without numbers a hidden break at its start
            // would give text written there its hidden style (WPS, measured: the text replaced in the whole document took
            // it)
            after: () => { if (any) EquationBreaks.Ensure(document, changed.Main, series); },
            update: () => NumberUpdate.Numbers(document, series));
        return true;
    }

    /// <summary>
    /// The appendix begins at the caret's paragraph: from there to the document's end the equations count from A, in the
    /// appendix's format. A document has one appendix: one marked before begins here instead.
    /// </summary>
    public void BeginAppendix(SettingsView settings)
    {
        var (document, formats, series) = Numbering(settings);
        var selection = word.Selection;
        var caret = selection.Range;
        Range? paragraph = null;
        try
        {
            caret.Collapse(WdCollapseDirection.wdCollapseStart);
            if (OutsideText(caret))
            {
                ComObjects.Release(document);
                return;
            }
            paragraph = RangeQueries.ParagraphOf(caret);
            var place = EquationBreaks.AppendixPlace(paragraph);
            if (formats.AppendixStart is { } start && EquationBreaks.EndOf(document, start) == place)
            {
                Feedback.Tell(word, Texts.AppendixHere);
                ComObjects.Release(document);
                return;
            }
            MoveAppendix(document, series, formats, formats with { AppendixStart = place }, Texts.BeginAppendix);
        }
        finally
        {
            ComObjects.Release(paragraph);
            ComObjects.Release(caret);
            ComObjects.Release(selection);
        }
    }

    /// <summary>No appendix any more: its equations count on in the main text's format.</summary>
    public void CancelAppendix(SettingsView settings)
    {
        var (document, formats, series) = Numbering(settings);
        if (NoAppendix(formats)) ComObjects.Release(document);
        else MoveAppendix(document, series, formats, formats with { AppendixStart = null, Chosen = null }, Texts.CancelAppendix);
    }

    // The appendix's break written at its new place, or taken away; the numbers of the equations that change parts written
    // in their new part's format.
    private void MoveAppendix(Document document, string series, NumberFormats from, NumberFormats to, string undoName)
    {
        // (a range: the numbers written before the place move it on)
        var place = to.AppendixStart is { } start ? document.Range(start, start) : null;
        var any = false;
        var numbers = Numbered(document, equation =>
        {
            any = true;
            return from.InAppendix(equation.Range) != to.InAppendix(equation.Range);
        });
        renumbering.Run(document, series, numbers.Select(equation => new Renumbered(equation, to.At(equation.Range))).ToList(), undoName,
            before: () => DocumentNumbering.SetFormat(document, to.Main),
            after: () =>
            {
                if (NumberFormats.Of(document, to.Main).AppendixStart is { } former) EquationBreaks.Remove(document, former);
                if (place is not null) EquationBreaks.BeginAppendix(document, place.Start, to.Chosen, series);
                if (any) EquationBreaks.Ensure(document, to.Main, series);
                EquationBreaks.Retarget(document, to.Main);
            },
            update: () => NumberUpdate.Numbers(document, series), held: place);
    }

    // Whether the caret is in a text box, a note or a header, where no part of the document's text begins; the user is told.
    private bool OutsideText(Range caret)
    {
        if (caret.StoryType == WdStoryType.wdMainTextStory) return false;
        Feedback.Tell(word, Texts.CaretOutsideText);
        return true;
    }

    // Whether the document has no appendix; the user is told how to mark one.
    private bool NoAppendix(NumberFormats formats)
    {
        if (formats.AppendixStart is not null) return false;
        Feedback.Tell(word, Texts.NoAppendix);
        return true;
    }

    /// <summary>A reference at the end of the selection to the numbered equation chosen in the dialog.</summary>
    public void InsertReference(SettingsView settings)
    {
        var document = word.ActiveDocument;
        var selection = word.Selection;
        var caret = selection.Range;
        caret.Collapse(WdCollapseDirection.wdCollapseEnd);
        var targets = EquationReferences.Targets(document, NumberFormats.Of(document, settings.NumberFormat));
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
        var (document, formats, series) = Numbering(settings);
        var selection = word.Selection;
        Range? paragraph = null;
        try
        {
            var at = selection.Range;
            try
            {
                if (OutsideText(at)) return;
                paragraph = RangeQueries.ParagraphOf(at);
            }
            finally
            {
                ComObjects.Release(at);
            }
            var start = paragraph.Start;
            new FormulaBatch(word, Texts.UndoInsertBreak).Run(
                before: () =>
                {
                    EquationBreaks.InsertBefore(document, start, chapter, series);
                    // a new break restarts the counters only where the format numbers by it
                    EquationBreaks.Retarget(document, formats.Main);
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

    private (Document Document, NumberFormats Formats, string Series) Numbering(SettingsView settings)
    {
        var document = word.ActiveDocument;
        return (document, NumberFormats.Of(document, settings.NumberFormat), DocumentNumbering.Label(word, document));
    }

    // The numbered equations of the document's main text that <wanted> picks (it is asked about every one).
    private static List<FoundEquation> Numbered(Document document, Func<FoundEquation, bool> wanted)
    {
        var content = document.Content;
        try { return Keep(DocumentEquations.In(content), equation => DocumentNumbering.IsNumbered(equation) && wanted(equation)); }
        finally { ComObjects.Release(content); }
    }

    // The equations <wanted> picks; the others are released.
    private static List<FoundEquation> Keep(List<FoundEquation> found, Func<FoundEquation, bool> wanted)
    {
        var kept = found.Where(wanted).ToList();
        foreach (var equation in found.Except(kept)) equation.Dispose();
        return kept;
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
}
