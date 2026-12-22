using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// A new equation: it goes where the selection ends when the panel inserts it (a selection is not replaced), in the
/// format the user inserts in (the app decides from its settings). An inline equation goes into the text there and
/// stays inline, also alone in its paragraph (the panel's mark chose it); a display equation gets its own
/// paragraph (a Word equation's is centred, a MathType object's has MathType's display layout), and the caret moves
/// to the paragraph after it. (With the caret inside an equation the panel edits that equation: no new one goes
/// there.) A numbered equation is a display equation in the number format of the part of the document it goes in, the main
/// text or the appendix (at a heading's end after its break): the chapter breaks it needs are placed and every number of
/// the document is updated, in the same undo entry, as MathType does after Insert Number.
/// </summary>
internal sealed class NewEquation : IEquationEdit
{
    private readonly WordApplication word;
    private readonly Range caret;
    private readonly bool display;
    private readonly Numbering? numbering;

    // the number format of the part of the document it goes in (null: it gets no number)
    private readonly NumberPattern? numberFormat;

    /// <summary>A numbered equation's series, the document's number formats, and the format it is inserted in.</summary>
    private sealed class Numbering(NumberFormats formats, string series, EquationFormat insertFormat)
    {
        public NumberFormats Formats { get; } = formats;
        public string Series { get; } = series;
        public EquationFormat InsertFormat { get; } = insertFormat;
    }

    private NewEquation(WordApplication word, Range caret, bool display, Numbering? numbering, NumberPattern? numberFormat, EditEquation request)
    {
        this.word = word;
        this.caret = caret;
        this.display = display;
        this.numbering = numbering;
        this.numberFormat = numberFormat;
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
            var numbering = new Numbering(NumberFormats.Of(document, settings.NumberFormat),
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
        try
        {
            caret = selection.Range;
            caret.Collapse(WdCollapseDirection.wdCollapseEnd);
            EquationBreaks.SkipBreaks(caret, display);
            var format = numbering?.Formats.At(caret);
            var number = numbering is { InsertFormat: EquationFormat.WordEquation }
                ? new EquationNumbering(numbering.Series, format!.Parts)
                : null;
            var request = new EditEquation(null, numbering?.InsertFormat, display, number, EquationLayout.MathFont(caret),
                display ? EquationLayout.DisplayTextSize(caret) : EquationLayout.TextSize(caret));
            var equation = new NewEquation(word, caret, display, numbering, format, request);
            caret = null;
            return equation;
        }
        finally
        {
            ComObjects.Release(caret);
            ComObjects.Release(selection);
        }
    }

    public void Apply(Formula formula)
    {
        var placement = new Placement(display ? Shape.Display : Shape.Inline, ownParagraph: display,
            caret: display ? CaretPlace.AfterDisplay : CaretPlace.AfterFormula);
        if (numbering is null)
        {
            FormulaWriter.WriteOne(word, Texts.UndoInsertEquation, caret, WriteItem.Of(formula), placement);
            return;
        }
        var document = caret.Document;
        try
        {
            FormulaWriter.WriteOne(word, Texts.UndoInsertNumbered, caret, WriteItem.Of(formula, numberFormat), placement,
                before: () => DocumentNumbering.SetFormat(document, numbering.Formats.Main),
                after: written =>
                {
                    // breaks after the write: a paragraph inserted before the caret's would move it. One inserted right
                    // before the written equation (at the document's start, after a heading) drags the range's start
                    // along (Word 16), so the range is set back to the equation, which ends where it ended.
                    var length = written.End - written.Start;
                    var placed = EquationBreaks.Ensure(document, numbering.Formats.Main, numbering.Series);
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

    public void Dispose() => ComObjects.Release(caret);
}
