using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// The width a display line is laid out in: its table cell's (without the cell's padding), else its column's. Tab
/// stops count from the left edge of that column (Word 16 and Word for Mac, measured with two-column sections), so a
/// stop sized from the whole page lands in the wrong place in a column. Columns of different widths get no special
/// handling (decided 2026-11-28): the narrowest, which keeps a line inside every column, without asking Word for the
/// line's place on the page.
/// </summary>
internal static class DisplayColumns
{
    /// <summary>The width of the table cell <paramref name="range"/> is in (without its padding); null outside a table.</summary>
    public static float? CellWidth(Range range)
    {
        if (!RangeQueries.InTable(range)) return null;
        var cells = range.Cells;
        Cell? cell = null;
        try
        {
            if (cells.Count == 0) return null;
            cell = cells[1];
            var width = cell.Width - cell.LeftPadding - cell.RightPadding;
            // Word reports wdUndefined (9999999) for a cell whose width it does not keep
            return width is > 1 and < 1584 ? width : null;
        }
        finally
        {
            ComObjects.Release(cell);
            ComObjects.Release(cells);
        }
    }

    /// <summary>
    /// The width of the page's text and of the column at <paramref name="range"/>, from its section's page setup, read
    /// once: Word takes 80 to 100 ms for every page setup it hands out (Word 16, measured).
    /// </summary>
    public static (float Page, float Column) PageAndColumn(Document document, Range range)
    {
        var sections = range.Sections;
        Section? section = null;
        PageSetup? setup = null;
        TextColumns? columns = null;
        try
        {
            if (sections.Count > 0)
            {
                section = sections[1];
                setup = section.PageSetup;
            }
            setup ??= document.PageSetup;
            var page = Math.Max(72f, setup.PageWidth - setup.LeftMargin - setup.RightMargin);
            columns = setup.TextColumns;
            if (columns.Count <= 1) return (page, page);
            if (columns.EvenlySpaced != 0) return (page, columns.Width);
            return (page, Narrowest(columns) ?? page);
        }
        finally
        {
            ComObjects.Release(columns);
            ComObjects.Release(setup);
            ComObjects.Release(section);
            ComObjects.Release(sections);
        }
    }

    private static float? Narrowest(TextColumns columns)
    {
        float? narrowest = null;
        for (var index = 1; index <= columns.Count; index++)
        {
            var column = columns[index];
            try { narrowest = Math.Min(narrowest ?? float.MaxValue, column.Width); }
            finally { ComObjects.Release(column); }
        }
        return narrowest;
    }
}
