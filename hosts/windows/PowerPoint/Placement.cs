using System;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;

namespace TexType.PowerPoint;

/// <summary>Where a new formula shape goes: the middle of its slide, moved diagonally off a shape already centred there.</summary>
internal static class Placement
{
    private const float Step = 24;

    public static void Center(Slide slide, Shape shape)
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
        var (left, top) = ((slideWidth - shape.Width) / 2, (slideHeight - shape.Height) / 2);
        for (var attempt = 0; attempt < 20 && Occupied(slide, shape, left + shape.Width / 2, top + shape.Height / 2); attempt++)
        {
            left += Step;
            top += Step;
        }
        shape.Left = left;
        shape.Top = top;
    }

    // Whether another shape's centre is within 4 pt of the point.
    private static bool Occupied(Slide slide, Shape placed, float x, float y)
    {
        var shapes = slide.Shapes;
        try
        {
            for (var index = 1; index <= shapes.Count; index++)
            {
                var shape = shapes[index];
                try
                {
                    if (shape.Id == placed.Id) continue;
                    if (Math.Abs(shape.Left + shape.Width / 2 - x) < 4 && Math.Abs(shape.Top + shape.Height / 2 - y) < 4) return true;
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
