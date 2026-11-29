using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// The width a display line is laid out in: its table cell's (without the cell's padding), else its column's. Tab
/// stops count from the left edge of that column (Word 16 and Word for Mac, measured with two-column sections), so a
/// stop sized from the whole page lands in the wrong place in a column.
/// </summary>
internal static class DisplayColumns
{
    public static float Width(Document document, Range range)
    {
        if (CellWidth(range) is { } cell) return cell;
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
            if (columns.Count <= 1) return page;
            if (columns.EvenlySpaced != 0) return columns.Width;
            return ColumnAt(columns, setup.LeftMargin, range) ?? page;
        }
        finally
        {
            ComObjects.Release(columns);
            ComObjects.Release(setup);
            ComObjects.Release(section);
            ComObjects.Release(sections);
        }
    }

    private static float? CellWidth(Range range)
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

    // Columns of different widths: the one the range's line starts in, from its horizontal position on the page (a
    // layout query, asked only here).
    private static float? ColumnAt(TextColumns columns, float leftMargin, Range range)
    {
        object position = range.get_Information(WdInformation.wdHorizontalPositionRelativeToPage);
        var x = Convert.ToSingle(position) - leftMargin;
        var left = 0f;
        for (var index = 1; index <= columns.Count; index++)
        {
            var column = columns[index];
            try
            {
                var width = column.Width;
                var space = index < columns.Count ? column.SpaceAfter : 0f;
                if (x < left + width + space / 2) return width;
                left += width + space;
            }
            finally
            {
                ComObjects.Release(column);
            }
        }
        return null;
    }
}
