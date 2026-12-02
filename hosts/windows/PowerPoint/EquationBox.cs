using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;

namespace TexType.PowerPoint;

/// <summary>
/// A new text box holding one equation, for a formula inserted without a text caret: no fill, no line, no margins,
/// no wrapping, sized to its text, in the middle of the slide (<see cref="Placement"/>), as the earlier add-in makes it
/// (docs/SOURCES.md).
/// </summary>
internal static class EquationBox
{
    /// <summary>The default size of a new text box's text, the size a formula without a caret gets.</summary>
    public const double DefaultSizePt = 18;

    /// <summary>The box in the middle of the slide, selected.</summary>
    public static void Add(Application application, Slide slide, string omml, double sizePt, bool display)
    {
        var shape = Make(application, slide, omml, sizePt, display);
        try
        {
            Placement.Center(slide, shape);
            shape.Select();
        }
        finally
        {
            ComObjects.Release(shape);
        }
    }

    /// <summary>The box, at the top left of the slide (the caller places it and releases it).</summary>
    public static Shape Make(Application application, Slide slide, string omml, double sizePt, bool display)
    {
        var shape = slide.Shapes.AddTextbox(MsoTextOrientation.msoTextOrientationHorizontal, 0, 0, 100, 40);
        try
        {
            Format(shape);
            EquationWriter.IntoText(application, shape, 1, 0, omml, sizePt, display, zone: null);
            return shape;
        }
        catch
        {
            try { shape.Delete(); }
            catch (COMException) { /* the undo entry takes it back */ }
            ComObjects.Release(shape);
            throw;
        }
    }

    /// <summary>A box holding plain text (LaTeX code), formatted as an equation's box (the caller places and releases it).</summary>
    public static Shape Text(Slide slide, string text, double sizePt)
    {
        var shape = slide.Shapes.AddTextbox(MsoTextOrientation.msoTextOrientationHorizontal, 0, 0, 100, 40);
        Format(shape);
        var range = shape.TextFrame.TextRange;
        try
        {
            range.Text = text;
            range.Font.Size = (float)sizePt;
        }
        finally
        {
            ComObjects.Release(range);
        }
        return shape;
    }

    private static void Format(Shape shape)
    {
        shape.Fill.Visible = MsoTriState.msoFalse;
        shape.Line.Visible = MsoTriState.msoFalse;
        var frame = shape.TextFrame2;
        try
        {
            frame.MarginLeft = 0;
            frame.MarginRight = 0;
            frame.MarginTop = 0;
            frame.MarginBottom = 0;
            frame.WordWrap = MsoTriState.msoFalse;
            frame.AutoSize = MsoAutoSize.msoAutoSizeShapeToFitText;
            frame.VerticalAnchor = MsoVerticalAnchor.msoAnchorMiddle;
            frame.TextRange.ParagraphFormat.Alignment = MsoParagraphAlignment.msoAlignCenter;
        }
        finally
        {
            ComObjects.Release(frame);
        }
        // WPS ignores TextFrame2.WordWrap (an equation wider than its box would wrap) and its bottom margin
        if (OfficeHost.IsWps)
        {
            var old = shape.TextFrame;
            try
            {
                old.WordWrap = MsoTriState.msoFalse;
                old.MarginBottom = 0;
            }
            finally
            {
                ComObjects.Release(old);
            }
        }
    }
}
