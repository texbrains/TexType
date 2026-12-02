using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;

namespace TexType.PowerPoint;

/// <summary>
/// The text an equation is written into: a shape's own text, or one table cell's (PowerPoint keeps an equation in a
/// cell as text; pictures and OLE objects cannot go into a cell). Named by the shape's id, and the cell's row and
/// column; the slide by its id. Ids, not object references: they stay valid while the editor is open.
/// </summary>
internal readonly record struct TextHost(int SlideId, int ShapeId, int Row = 0, int Column = 0)
{
    public bool IsCell => Row > 0;

    /// <summary>The text shape: the shape itself, or the cell's (the caller releases it); null when it is gone.</summary>
    public Shape? Find(Presentation presentation)
    {
        var slide = Slides.Find(presentation, SlideId);
        if (slide is null) return null;
        var shapes = slide.Shapes;
        try
        {
            for (var index = 1; index <= shapes.Count; index++)
            {
                var shape = shapes[index];
                if (shape.Id != ShapeId)
                {
                    ComObjects.Release(shape);
                    continue;
                }
                if (!IsCell) return shape.HasTextFrame == MsoTriState.msoTrue ? shape : Released(shape);
                try { return shape.HasTable == MsoTriState.msoTrue ? CellShape(shape, Row, Column) : null; }
                finally { ComObjects.Release(shape); }
            }
            return null;
        }
        finally
        {
            ComObjects.Release(shapes);
            ComObjects.Release(slide);
        }
    }

    /// <summary>The text of a selected text range's shape: the shape, or the table cell PowerPoint marks selected.</summary>
    public static TextHost? Of(Slide slide, Shape shape)
    {
        if (shape.HasTable != MsoTriState.msoTrue) return new TextHost(slide.SlideID, shape.Id);
        // WPS Presentation's table cells hold no equation TexType writes (and WPS does not implement Cell.Selected)
        if (OfficeHost.IsWps) return null;
        return SelectedCell(shape) is { } cell ? new TextHost(slide.SlideID, shape.Id, cell.Row, cell.Column) : null;
    }

    private static Shape? Released(Shape shape)
    {
        ComObjects.Release(shape);
        return null;
    }

    private static Shape CellShape(Shape table, int row, int column)
    {
        Table? grid = null;
        Cell? cell = null;
        try
        {
            grid = table.Table;
            cell = grid.Cell(row, column);
            return cell.Shape;
        }
        catch (COMException error)
        {
            throw new InvalidOperationException(Texts.EquationChanged, error);
        }
        finally
        {
            ComObjects.Release(cell);
            ComObjects.Release(grid);
        }
    }

    // The cell holding the text caret or selection: PowerPoint marks exactly that cell Selected (a merged cell: each of
    // its grid positions, all with the merged cell's frame; the first is the one whose text it is). None when no cell
    // or several cells are selected.
    private static (int Row, int Column)? SelectedCell(Shape table)
    {
        Table? grid = null;
        try
        {
            grid = table.Table;
            (int Row, int Column)? found = null;
            (float Left, float Top, float Width, float Height)? frame = null;
            int rows = grid.Rows.Count, columns = grid.Columns.Count;
            for (var row = 1; row <= rows; row++)
            {
                for (var column = 1; column <= columns; column++)
                {
                    Cell? cell = null;
                    Shape? shape = null;
                    try
                    {
                        cell = grid.Cell(row, column);
                        if (!cell.Selected) continue;
                        shape = cell.Shape;
                        var bounds = (shape.Left, shape.Top, shape.Width, shape.Height);
                        if (frame is null)
                        {
                            (frame, found) = (bounds, (row, column));
                        }
                        else if (Math.Abs(frame.Value.Left - bounds.Left) >= 0.5f || Math.Abs(frame.Value.Top - bounds.Top) >= 0.5f
                                 || Math.Abs(frame.Value.Width - bounds.Width) >= 0.5f || Math.Abs(frame.Value.Height - bounds.Height) >= 0.5f)
                        {
                            return null;
                        }
                    }
                    finally
                    {
                        ComObjects.Release(shape);
                        ComObjects.Release(cell);
                    }
                }
            }
            return found;
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(grid);
        }
    }
}

/// <summary>Slides by their id.</summary>
internal static class Slides
{
    /// <summary>The slide with <paramref name="slideId"/> (the caller releases it); null when it is gone.</summary>
    public static Slide? Find(Presentation presentation, int slideId)
    {
        var slides = presentation.Slides;
        try
        {
            // WPS answers FindBySlideID with null even for a slide it has: scanned there
            if (!OfficeHost.IsWps)
            {
                try { return slides.FindBySlideID(slideId); }
                catch (COMException) { return null; }
            }
            for (var index = 1; index <= slides.Count; index++)
            {
                var slide = slides[index];
                if (slide.SlideID == slideId) return slide;
                ComObjects.Release(slide);
            }
            return null;
        }
        finally
        {
            ComObjects.Release(slides);
        }
    }
}
