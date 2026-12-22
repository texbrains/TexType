using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// The formula panel in Word and WPS Writer (<see cref="PanelSession"/>): the caret is on an equation (a Word
/// equation, or a selected MathType object: the panel edits it) or in text, where a new formula goes as the mark says
/// (decided 2026-12-07): display in an empty paragraph, inline elsewhere, numbered after the numbered-equation button.
/// The panel goes under the caret's line; where the host gives no caret position (the caret out of view), it appears
/// under the window's middle.
/// </summary>
internal sealed class WordPanel(WordApplication word, Func<SettingsView> settings) : IPanelHost
{
    // the panel shows an equation the user chose: an insert replaces it also where the caret only touches it
    private bool chosenEquation;

    public Panel? Describe(bool focus, bool numbered, bool chosen)
    {
        var windows = word.Windows;
        try { if (windows.Count == 0) return null; }
        finally { ComObjects.Release(windows); }
        var window = word.ActiveWindow;
        var selection = word.Selection;
        Range? caret = null;
        try
        {
            caret = selection.Range;
            PanelPlace place;
            using (var equation = Existing(selection, touching: chosen))
            {
                chosenEquation = chosen && equation is not null;
                if (equation is not null) place = new EquationPlace(equation.Request);
                else
                {
                    caret.Collapse(WdCollapseDirection.wdCollapseEnd);
                    place = new NewPlace(numbered ? PanelMark.Numbered : EmptyParagraph(caret) ? PanelMark.Display : PanelMark.Inline);
                }
            }
            return new Panel((ulong)window.Hwnd, CaretLine(window, caret), place, focus);
        }
        finally
        {
            ComObjects.Release(caret);
            ComObjects.Release(selection);
            ComObjects.Release(window);
        }
    }

    /// <summary>
    /// Where the caret is in the text (Word tells no selection change while the user types); null without a document
    /// window (no selection then) or when Word refuses now.
    /// </summary>
    public WatchedCaret? CaretPlace()
    {
        Selection? selection = null;
        try
        {
            var windows = word.Windows;
            try { if (windows.Count == 0) return null; }
            finally { ComObjects.Release(windows); }
            selection = word.Selection;
            if (selection is null) return null;
            return new WatchedCaret(selection.Start, selection.End);
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(selection);
        }
    }

    public IEquationEdit Target(PanelMark mark)
    {
        var selection = word.Selection;
        try
        {
            return Existing(selection, touching: chosenEquation) ?? mark switch
            {
                PanelMark.Numbered => NewEquation.Numbered(word, settings()),
                _ => NewEquation.AtSelection(word, display: mark == PanelMark.Display),
            };
        }
        finally
        {
            ComObjects.Release(selection);
        }
    }

    // the panel stays open after every write: the document goes on round the formula
    public bool StaysOpen(Formula written) => true;

    /// <summary>
    /// The equation <paramref name="selection"/> is on, for the panel to edit; none when it is in text, or on a MathType
    /// object MathType itself opens (the user's setting, MathType installed). A caret that only touches an equation
    /// (right before or after it) counts with <paramref name="touching"/> (the user chose it: edit, a double-click).
    /// </summary>
    public IEquationEdit? Existing(Selection selection, bool touching)
    {
        if (ExistingMathType.At(word, selection) is { } mathType)
        {
            if (MathTypeProgram.EditorOpens(settings())) return mathType;
            mathType.Dispose();
            return null;
        }
        // a caret at an equation's edge is in it where Word says so (Word types math there), in the text otherwise
        // (Word types text there, and a new formula goes there)
        return ExistingEquation.At(word, selection, settings().NumberFormat, () => touching || CaretInEquation());
    }

    // The host's own answer for a caret at an equation's edge: in an equation its Insert Equation command is off
    // (measured 2026-12-09, Word 365: off at an equation's start, and at its end coming from inside; on at its end coming
    // from the text; a letter typed went into the equation exactly where it was off). WPS Writer answers the same way
    // (measured 2026-12-10, 12.1.0.28022, a one-letter equation: off at its start and at its end coming from inside, on
    // at its end coming from the text; a letter typed with TypeText went into the equation exactly where it was off).
    private bool CaretInEquation()
    {
        var bars = word.CommandBars;
        try { return !bars.GetEnabledMso("EquationInsertNew"); }
        catch (COMException) { return false; }
        finally { ComObjects.Release(bars); }
    }

    // a paragraph with nothing but white space: a new formula there is a display one
    private static bool EmptyParagraph(Range caret)
    {
        // (where the formula goes: not into a hidden break before the text)
        var place = caret.Duplicate;
        Range? paragraph = null;
        try
        {
            EquationBreaks.SkipBreaks(place, display: false);
            paragraph = RangeQueries.ParagraphOf(place);
            return string.IsNullOrWhiteSpace(paragraph.Text);
        }
        finally
        {
            ComObjects.Release(paragraph);
            ComObjects.Release(place);
        }
    }

    // The caret's line on the screen (WPS 12.1 gives it too, measured 2026-12-07); none where the host gives none (the
    // caret out of view: Word refuses).
    private static ScreenRect? CaretLine(Window window, Range caret)
    {
        try
        {
            window.GetPoint(out var left, out var top, out var width, out var height, caret);
            return new ScreenRect(left, top, left + Math.Max(width, 1), top + height);
        }
        catch (COMException)
        {
            return null;
        }
    }
}
