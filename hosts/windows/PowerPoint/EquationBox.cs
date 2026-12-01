using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;

namespace TexType.PowerPoint;

/// <summary>
/// A new text box holding one equation, for a formula inserted without a text caret: no fill, no line, no margins,
/// no wrapping, sized to its text, centred on the slide (moved diagonally off a shape already centred there), as
/// the earlier add-in makes it (docs/SOURCES.md).
/// </summary>
internal static class EquationBox
{
    /// <summary>The default size of a new text box's text, the size a formula without a caret gets.</summary>
    public const double DefaultSizePt = 18;

    private const float Step = 24;

    public static void Add(Application application, Slide slide, string omml, double sizePt, bool display)
    {
        var shape = slide.Shapes.AddTextbox(MsoTextOrientation.msoTextOrientationHorizontal, 0, 0, 100, 40);
        try
        {
            Format(shape);
            EquationWriter.IntoText(application, shape, 1, 0, omml, sizePt, display, zone: null);
            Center(slide, shape);
            shape.Select();
        }
        catch
        {
            try { shape.Delete(); }
            catch (COMException) { /* the undo entry takes it back */ }
            throw;
        }
        finally
        {
            ComObjects.Release(shape);
        }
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
        // WPS ignores TextFrame2.WordWrap: an equation wider than its box would wrap
        if (OfficeHost.IsWps) shape.TextFrame.WordWrap = MsoTriState.msoFalse;
    }

    private static void Center(Slide slide, Shape box)
    {
        var presentation = (Presentation)(object)slide.Parent;
        float slideWidth, slideHeight;
        try
        {
            var setup = presentation.PageSetup;
            (slideWidth, slideHeight) = (setup.SlideWidth, setup.SlideHeight);
            ComObjects.Release(setup);
        }
        finally
        {
            ComObjects.Release(presentation);
        }
        var (left, top) = ((slideWidth - box.Width) / 2, (slideHeight - box.Height) / 2);
        for (var attempt = 0; attempt < 20 && Occupied(slide, box, left + box.Width / 2, top + box.Height / 2); attempt++)
        {
            left += Step;
            top += Step;
        }
        box.Left = left;
        box.Top = top;
    }

    // Whether another shape's centre is within 4 pt of the point.
    private static bool Occupied(Slide slide, Shape box, float x, float y)
    {
        var shapes = slide.Shapes;
        try
        {
            for (var index = 1; index <= shapes.Count; index++)
            {
                var shape = shapes[index];
                try
                {
                    if (shape.Id == box.Id) continue;
                    if (Math.Abs(shape.Left + shape.Width / 2 - x) < 4 && Math.Abs(shape.Top + shape.Height / 2 - y) < 4)
                        return true;
                }
                finally
                {
                    ComObjects.Release(shape);
                }
            }
            return false;
        }
        finally
        {
            ComObjects.Release(shapes);
        }
    }
}
