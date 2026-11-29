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
/// (always as a Word equation), and the joined equation is selected.
/// </summary>
internal sealed class NewEquation : IEquationEdit
{
    private readonly WordApplication word;
    private readonly Range caret;
    private readonly bool display;
    // The equation the caret is inside, if any; Word moves the range along with edits elsewhere meanwhile.
    private readonly Range? joined;
    private readonly bool joinedDisplay;

    private NewEquation(WordApplication word, Range caret, bool display, Range? joined, bool joinedDisplay, EditEquation request)
    {
        this.word = word;
        this.caret = caret;
        this.display = display;
        this.joined = joined;
        this.joinedDisplay = joinedDisplay;
        Request = request;
    }

    public EditEquation Request { get; }

    public static NewEquation AtSelection(WordApplication word, bool display)
    {
        var selection = word.Selection;
        Range? caret = null;
        OMath? around = null;
        try
        {
            caret = selection.Range;
            caret.Collapse(WdCollapseDirection.wdCollapseEnd);
            around = EquationLocator.Around(caret);
            var request = new EditEquation(
                null, around is null ? null : EquationFormat.WordEquation, display, EquationLayout.MathFont(caret),
                EquationLayout.TextSize(caret));
            var equation = new NewEquation(word, caret, display, around?.Range,
                around?.Type == WdOMathType.wdOMathDisplay, request);
            caret = null;
            return equation;
        }
        finally
        {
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
        FormulaWriter.WriteOne(word, Texts.UndoInsertEquation, caret, WriteItem.Of(formula), placement);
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
