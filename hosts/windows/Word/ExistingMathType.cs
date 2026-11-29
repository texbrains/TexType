using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// A MathType object in the document being edited: the export of its run goes to the app, and the answer replaces the
/// object in place (what is around it, a display equation's tab and number included, stays) and stays selected.
/// </summary>
internal sealed class ExistingMathType : IEquationEdit
{
    private readonly WordApplication word;
    // The object's range; Word moves it along with edits elsewhere while the editor is open.
    private readonly Range range;

    private ExistingMathType(WordApplication word, Range range, EditEquation request)
    {
        this.word = word;
        this.range = range;
        Request = request;
    }

    public EditEquation Request { get; }

    /// <summary>The MathType object <paramref name="selection"/> is, or null when it is none.</summary>
    public static ExistingMathType? At(WordApplication word, Selection selection)
    {
        var selected = selection.Range;
        Range? range = null;
        try
        {
            range = MathTypeObjects.Selected(selected);
            if (range is null) return null;
            var request = new EditEquation(
                range.WordOpenXML, EquationFormat.MathType, IsDisplay(range), EquationLayout.MathFont(range),
                TextSize(range));
            var equation = new ExistingMathType(word, range, request);
            range = null;
            return equation;
        }
        finally
        {
            ComObjects.Release(range);
            ComObjects.Release(selected);
        }
    }

    public void Apply(ResponseBody edited)
    {
        if (edited is not MathTypeEdited mathType)
            throw new ProtocolException($"the app answered a MathType edit with {edited.GetType().Name}");
        EnsureStillThere();
        using var write = new DocumentWrite(word, Texts.UndoEditEquation, range);
        var replaced = MathTypeWriter.Write(range, mathType, display: null);
        try { replaced.Select(); }
        finally { ComObjects.Release(replaced); }
    }

    public void Dispose() => ComObjects.Release(range);

    /// <summary>A display equation is alone in its paragraph, apart from tabs and spaces around it.</summary>
    public static bool IsDisplay(Range shape)
    {
        var paragraph = RangeQueries.ParagraphOf(shape);
        try
        {
            var around = RangeQueries.TextAt(shape, paragraph.Start, shape.Start)
                + RangeQueries.TextAt(shape, shape.End, paragraph.End);
            return around.Trim('\t', ' ', '\r', '\a').Length == 0;
        }
        finally
        {
            ComObjects.Release(paragraph);
        }
    }

    // The size of the text the object stands in (the app reads the equation's own size from its data).
    private static float TextSize(Range shape)
    {
        try { return EquationLayout.TextSize(shape); }
        catch (InvalidOperationException) { return 12; }
    }

    // The range must still be exactly one MathType object: the user may have deleted it meanwhile.
    private void EnsureStillThere()
    {
        var current = MathTypeObjects.Selected(range) ?? throw new InvalidOperationException(Texts.EquationChanged);
        ComObjects.Release(current);
    }
}
