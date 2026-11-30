using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// A MathType display equation's paragraph, as MathType makes it: the paragraph style MTDisplayEquation (created as
/// MathType creates it when the document has none: Normal with a centre tab in the middle of the text and a right tab
/// at its end), the equation after a tab on the centre stop (an equation number goes on the right stop). The style's
/// stops are the page's; the paragraph gets stops of its own for the column or table cell it is in.
/// </summary>
internal static class MathTypeLayout
{
    public const string DisplayStyle = "MTDisplayEquation";

    /// <summary>
    /// What the layout needs from the document, read before the write starts (DocumentWrite). Plans read for one write
    /// share the style's state: the first equation that needs the style creates it for the others.
    /// </summary>
    public sealed class Plan(DisplayStyleState style, float lineWidth)
    {
        public DisplayStyleState Style { get; } = style;
        /// <summary>The width of the column or table cell the paragraph is in.</summary>
        public float LineWidth { get; } = lineWidth;
    }

    public sealed class DisplayStyleState(bool exists, float pageTextWidth)
    {
        public bool Exists { get; set; } = exists;
        public float PageTextWidth { get; } = pageTextWidth;
    }

    /// <summary>The plan for a display equation at <paramref name="caret"/>; <paramref name="same"/>: an earlier plan of the same write.</summary>
    public static Plan Read(Range caret, Plan? same = null)
    {
        var document = caret.Document;
        try
        {
            var exists = same?.Style.Exists ?? StyleExists(document);
            var cell = DisplayColumns.CellWidth(caret);
            // the page setup is read only when a width comes from it, and then once (it is slow to get in Word)
            var (page, column) = cell is null || !exists ? DisplayColumns.PageAndColumn(document, caret) : (0f, 0f);
            return new Plan(same?.Style ?? new DisplayStyleState(exists, page), cell ?? column);
        }
        finally
        {
            ComObjects.Release(document);
        }
    }

    private static bool StyleExists(Document document)
    {
        var styles = document.Styles;
        Style? style = null;
        try
        {
            object name = DisplayStyle;
            style = styles[ref name];
            return true;
        }
        catch (COMException)
        {
            // the document has none yet
            return false;
        }
        finally
        {
            ComObjects.Release(style);
            ComObjects.Release(styles);
        }
    }

    /// <summary>Gives the paragraph of <paramref name="range"/> MathType's display layout.</summary>
    public static void ApplyDisplayParagraph(Range range, Plan plan)
    {
        var document = range.Document;
        var paragraph = RangeQueries.ParagraphOf(range);
        var format = paragraph.ParagraphFormat;
        try
        {
            if (!plan.Style.Exists)
            {
                AddDisplayStyle(document, plan.Style.PageTextWidth);
                plan.Style.Exists = true;
            }
            object style = DisplayStyle;
            format.set_Style(ref style);
            if (format.CharacterUnitFirstLineIndent != 0) format.CharacterUnitFirstLineIndent = 0;
            if (format.CharacterUnitLeftIndent != 0) format.CharacterUnitLeftIndent = 0;
            if (format.CharacterUnitRightIndent != 0) format.CharacterUnitRightIndent = 0;
            format.FirstLineIndent = 0;
            format.LeftIndent = 0;
            format.RightIndent = 0;
            SetStops(format, plan.LineWidth);
        }
        finally
        {
            ComObjects.Release(format);
            ComObjects.Release(paragraph);
            ComObjects.Release(document);
        }
    }

    // MTDisplayEquation as MathType makes it; an existing one (MathType's, or adapted by the user) is left as it is.
    private static void AddDisplayStyle(Document document, float pageTextWidth)
    {
        var styles = document.Styles;
        Style? style = null;
        ParagraphFormat? format = null;
        try
        {
            style = styles.Add(DisplayStyle, WdStyleType.wdStyleTypeParagraph);
            object normal = WdBuiltinStyle.wdStyleNormal;
            style.set_BaseStyle(ref normal);
            style.set_NextParagraphStyle(ref normal);
            format = style.ParagraphFormat;
            format.Alignment = WdParagraphAlignment.wdAlignParagraphJustify;
            SetStops(format, pageTextWidth);
        }
        finally
        {
            ComObjects.Release(format);
            ComObjects.Release(style);
            ComObjects.Release(styles);
        }
    }

    // The centre stop in the middle of the width and the right stop at its end, replacing any others. The collection is
    // read again after each change: after ClearAll Word may hand back one that still holds stops inherited from the
    // style, whose Add then has no effect.
    private static void SetStops(ParagraphFormat format, float width)
    {
        var tabs = format.TabStops;
        try { tabs.ClearAll(); }
        finally { ComObjects.Release(tabs); }
        foreach (var (position, alignment) in new[]
                 {
                     (width / 2, WdTabAlignment.wdAlignTabCenter),
                     (width, WdTabAlignment.wdAlignTabRight),
                 })
        {
            tabs = format.TabStops;
            TabStop? stop = null;
            try { stop = tabs.Add(position, alignment, WdTabLeader.wdTabLeaderSpaces); }
            finally
            {
                ComObjects.Release(stop);
                ComObjects.Release(tabs);
            }
        }
    }
}
