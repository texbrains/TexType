using System;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// A new equation: it goes where the selection ends when the command starts (a selection is not replaced), in the
/// format the user inserts in (the app decides from its settings). An inline Word equation goes into the text there
/// and takes the type Word gives it (alone in its paragraph Word makes it display); a display equation gets its own
/// paragraph (a Word equation's is centred, a MathType object's has MathType's display layout), and the caret moves
/// to the paragraph after it. With the caret inside a Word equation, the new content joins that equation at the caret
/// (always as a Word equation), and the joined equation is selected. A numbered equation is a display equation in the
/// document's number format (after the equation the caret is in, never joined; at a heading's end after its break): the chapter breaks it needs are placed
/// and every number of the document is updated, in the same undo entry, as MathType does after Insert Number.
/// </summary>
internal sealed class NewEquation : IEquationEdit
{
    private readonly WordApplication word;
    private readonly Range caret;
    private readonly bool display;
    // The equation the caret is inside, if any; Word moves the range along with edits elsewhere meanwhile.
    private readonly Range? joined;
    private readonly bool joinedDisplay;
    private readonly Numbering? numbering;

    /// <summary>A numbered equation's format and series, and the format it is inserted in.</summary>
    private sealed class Numbering(NumberFormat format, string series, EquationFormat insertFormat)
    {
        public NumberFormat Format { get; } = format;
        public string Series { get; } = series;
        public EquationFormat InsertFormat { get; } = insertFormat;
    }

    private NewEquation(WordApplication word, Range caret, bool display, Range? joined, bool joinedDisplay, Numbering? numbering,
        EditEquation request)
    {
        this.word = word;
        this.caret = caret;
        this.display = display;
        this.joined = joined;
        this.joinedDisplay = joinedDisplay;
        this.numbering = numbering;
        Request = request;
    }

    public EditEquation Request { get; }

    public static NewEquation AtSelection(WordApplication word, bool display) => At(word, display, null);

    /// <summary>A numbered display equation at the selection, in the format the user inserts in and the document's number format.</summary>
    public static NewEquation Numbered(WordApplication word, SettingsView settings)
    {
        var document = word.ActiveDocument;
        var selection = word.Selection;
        var at = selection.Range;
        try
        {
            // decided 2026-11-28: a display equation in a table cell is never numbered
            if (RangeQueries.InTable(at)) throw new InvalidOperationException(Texts.NoNumberInTable);
            var numbering = new Numbering(DocumentNumbering.Format(document, settings.NumberFormat),
                DocumentNumbering.Label(word, document), settings.InsertFormat);
            return At(word, true, numbering);
        }
        finally
        {
            ComObjects.Release(at);
            ComObjects.Release(selection);
            ComObjects.Release(document);
        }
    }

    private static NewEquation At(WordApplication word, bool display, Numbering? numbering)
    {
        var selection = word.Selection;
        Range? caret = null;
        OMath? around = null;
        Range? aroundRange = null;
        try
        {
            caret = selection.Range;
            caret.Collapse(WdCollapseDirection.wdCollapseEnd);
            around = EquationLocator.Around(caret);
            if (around is not null && numbering is not null)
            {
                // a numbered equation goes after the equation, not into it
                aroundRange = around.Range;
                caret.SetRange(aroundRange.End, aroundRange.End);
                ComObjects.Release(around);
                around = null;
            }
            if (numbering is not null) EquationBreaks.SkipFollowing(caret);
            var number = numbering is { InsertFormat: EquationFormat.WordEquation }
                ? new EquationNumbering(numbering.Series, numbering.Format)
                : null;
            var format = numbering?.InsertFormat ?? (around is null ? null : EquationFormat.WordEquation);
            var request = new EditEquation(null, format, display, number, EquationLayout.MathFont(caret),
                display ? EquationLayout.DisplayTextSize(caret) : EquationLayout.TextSize(caret));
            var equation = new NewEquation(word, caret, display, around?.Range,
                around?.Type == WdOMathType.wdOMathDisplay, numbering, request);
            caret = null;
            return equation;
        }
        finally
        {
            ComObjects.Release(aroundRange);
            ComObjects.Release(around);
            ComObjects.Release(caret);
            ComObjects.Release(selection);
        }
    }

    public void Apply(Formula formula)
    {
        if (joined is not null)
        {
            Join(joined, formula as WordEquationFormula
                ?? throw new ProtocolException($"the app answered an equation join with a {formula.GetType().Name}"));
            return;
        }
        var placement = new Placement(display ? Shape.Display : Shape.Auto, ownParagraph: display,
            caret: display ? CaretPlace.AfterDisplay : CaretPlace.AfterFormula);
        if (numbering is null)
        {
            FormulaWriter.WriteOne(word, Texts.UndoInsertEquation, caret, WriteItem.Of(formula), placement);
            return;
        }
        var document = caret.Document;
        try
        {
            FormulaWriter.WriteOne(word, Texts.UndoInsertNumbered, caret, WriteItem.Of(formula, numbering.Format), placement,
                before: () => DocumentNumbering.SetFormat(document, numbering.Format),
                after: written =>
                {
                    // breaks after the write: a paragraph inserted before the caret's would move it. One inserted right
                    // before the written equation (at the document's start, after a heading) drags the range's start
                    // along (Word 16), so the range is set back to the equation, which ends where it ended.
                    var length = written.End - written.Start;
                    var placed = EquationBreaks.Ensure(document, numbering.Format, numbering.Series);
                    written.Start = written.End - length;
                    // the numbers after the new one (to the end when a break was placed: chapters after it moved on)
                    NumberUpdate.From(document, Math.Min(placed ?? int.MaxValue, written.Start), numbering.Series, toEnd: placed is not null);
                });
        }
        finally
        {
            ComObjects.Release(document);
        }
    }

    // The equation is written again with the new content where the caret is, as an edit writes it.
    private void Join(Range equationRange, WordEquationFormula edited)
    {
        var marker = "TTM" + Guid.NewGuid().ToString("N");
        var merged = EquationXml.Splice(ExportWithMarker(equationRange, marker), marker, EquationXml.Parse(edited.Omml));
        FormulaWriter.WriteOne(word, Texts.UndoInsertEquation, equationRange, new EquationItem(merged, edited.FontSizePt),
            new Placement(joinedDisplay ? Shape.Display : Shape.Inline, caret: CaretPlace.OnFormula));
    }

    // The equation's export with a marker where the caret is: the marker is typed, the equation exported and the
    // marker taken back with one Undo. This is done before the write, as no XML may be read inside it.
    private XDocument ExportWithMarker(Range equationRange, string marker)
    {
        var document = caret.Document;
        try
        {
            caret.Text = marker;
            try
            {
                return EquationXml.ParsePackage(equationRange.WordOpenXML);
            }
            finally
            {
                document.Undo(1);
                if ((equationRange.Text ?? string.Empty).Contains(marker))
                    throw new InvalidOperationException("The insertion point could not be taken out of the equation again.");
            }
        }
        finally
        {
            ComObjects.Release(document);
        }
    }

    public void Dispose()
    {
        ComObjects.Release(joined);
        ComObjects.Release(caret);
    }
}
