using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>An equation's size, font and paragraph: what is read before editing and set after writing.</summary>
internal static class EquationLayout
{
    // Word's font sizes run from 1 to 1638 points; a range of mixed sizes reads as wdUndefined (9999999).
    public const float MaxSize = 1638;

    /// <summary>The size of the text at <paramref name="caret"/>.</summary>
    public static float TextSize(Range caret)
    {
        var font = caret.Font;
        try
        {
            var size = font.Size;
            return size is > 0 and <= MaxSize ? size : throw new InvalidOperationException(Texts.NoTextSize);
        }
        finally
        {
            ComObjects.Release(font);
        }
    }

    /// <summary>The size of an equation; one of mixed sizes is edited at the size of its first character.</summary>
    public static float EquationSize(Range equation)
    {
        var font = equation.Font;
        var size = font.Size;
        ComObjects.Release(font);
        if (size is > 0 and <= MaxSize) return size;
        var first = RangeQueries.At(equation, equation.Start, equation.Start + 1);
        try { return TextSize(first); }
        finally { ComObjects.Release(first); }
    }

    /// <summary>
    /// The document's math font. WPS has none (it reports the placeholder "default"); its equations are drawn in
    /// Cambria Math.
    /// </summary>
    public static string MathFont(Range range)
    {
        if (OfficeHost.IsWps) return "Cambria Math";
        var document = range.Document;
        try { return document.OMathFontName; }
        finally { ComObjects.Release(document); }
    }

    /// <summary>Gives the written equation the size the user chose, on its baseline (no raised or lowered position).</summary>
    public static void ApplySize(Range equation, double size)
    {
        var font = equation.Font;
        try
        {
            font.Position = 0;
            font.Size = (float)size;
            font.SizeBi = (float)size;
        }
        finally
        {
            ComObjects.Release(font);
        }
    }

    /// <summary>
    /// Makes the collapsed <paramref name="caret"/> the start of an empty paragraph of its own, with a paragraph after it
    /// for the caret to go to: text before or after the caret is split off into its own paragraph. Split off a list item,
    /// the paragraph is no list item (as Enter and Backspace make it in Word): Word refuses to make an equation in a list
    /// paragraph display ("Command failed", Word 16, measured).
    /// </summary>
    public static void IsolateDisplayParagraph(Range caret)
    {
        var paragraph = RangeQueries.ParagraphOf(caret);
        // split off a heading, the equation's paragraph would be a heading too (in the outline, the contents and the
        // numbering's chapters): it gets the style Word gives the paragraph after the heading
        object? bodyStyle = StyleAfterHeading(paragraph);
        try
        {
            var position = caret.Start;
            var textBefore = position > paragraph.Start;
            // In a table cell the next paragraph may be in the next cell, so the cell gets its own.
            var paragraphAfter = position < paragraph.End - 1 || paragraph.End >= paragraph.StoryLength
                || RangeQueries.InTable(paragraph);
            // Marks typed at the caret, as Enter makes them: the paragraphs keep the paragraph's own properties (a
            // paragraph added after its mark would take the next paragraph's: before a heading, a heading). The mark
            // takes the formatting of the character before it, after an equation the equation's, as a typed one does.
            var breaks = (textBefore ? "\r" : string.Empty) + (paragraphAfter ? "\r" : string.Empty);
            // At the start of a paragraph holding a Word equation the caret may be inside the equation, where Word refuses
            // a typed mark ("a math object cannot contain a paragraph mark", Word 16, measured): a paragraph is inserted
            // before it instead.
            if (!textBefore && paragraphAfter && HasMath(paragraph)) caret.InsertParagraphBefore();
            else if (breaks.Length > 0) caret.Text = breaks;
            var start = position + (textBefore ? 1 : 0);
            caret.SetRange(start, start);
            var isolated = RangeQueries.ParagraphOf(caret);
            var list = isolated.ListFormat;
            try
            {
                if (bodyStyle is not null) isolated.set_Style(ref bodyStyle);
                if (list.ListType != WdListType.wdListNoNumbering) list.RemoveNumbers(WdNumberType.wdNumberParagraph);
            }
            finally
            {
                ComObjects.Release(list);
                ComObjects.Release(isolated);
            }
        }
        finally
        {
            ComObjects.Release(bodyStyle);
            ComObjects.Release(paragraph);
        }
    }

    private static bool HasMath(Range paragraph)
    {
        var maths = paragraph.OMaths;
        try { return maths.Count > 0; }
        finally { ComObjects.Release(maths); }
    }

    /// <summary>
    /// The size of the text a display equation at <paramref name="caret"/> stands in: the caret's, or at a heading the
    /// size of the style its paragraph gets (<see cref="IsolateDisplayParagraph"/>), not the heading's.
    /// </summary>
    public static float DisplayTextSize(Range caret)
    {
        var paragraph = RangeQueries.ParagraphOf(caret);
        var next = StyleAfterHeading(paragraph);
        try
        {
            if (next is not Style style) return TextSize(caret);
            var font = style.Font;
            try { return font.Size is > 0 and <= MaxSize ? font.Size : throw new InvalidOperationException(Texts.NoTextSize); }
            finally { ComObjects.Release(font); }
        }
        finally
        {
            ComObjects.Release(next);
            ComObjects.Release(paragraph);
        }
    }

    // The style Word gives the paragraph after a heading (its "style for following paragraph"); none when the paragraph
    // is body text.
    private static object? StyleAfterHeading(Range paragraph)
    {
        var format = paragraph.ParagraphFormat;
        bool heading;
        try { heading = format.OutlineLevel != WdOutlineLevel.wdOutlineLevelBodyText; }
        finally { ComObjects.Release(format); }
        if (!heading) return null;
        object current = paragraph.get_Style();
        var style = (Style)current;
        try { return style.get_NextParagraphStyle(); }
        finally { ComObjects.Release(style); }
    }

    /// <summary>
    /// A display equation's paragraph: centred, without indents (also those set in characters). Only what differs is set:
    /// every property set costs Word a few milliseconds (Word 16, measured: 22 ms for all seven).
    /// </summary>
    public static void CenterDisplayParagraph(Range equation)
    {
        var paragraph = RangeQueries.ParagraphOf(equation);
        var format = paragraph.ParagraphFormat;
        try
        {
            if (format.Alignment != WdParagraphAlignment.wdAlignParagraphCenter) format.Alignment = WdParagraphAlignment.wdAlignParagraphCenter;
            if (format.CharacterUnitFirstLineIndent != 0) format.CharacterUnitFirstLineIndent = 0;
            if (format.CharacterUnitLeftIndent != 0) format.CharacterUnitLeftIndent = 0;
            if (format.CharacterUnitRightIndent != 0) format.CharacterUnitRightIndent = 0;
            if (format.FirstLineIndent != 0) format.FirstLineIndent = 0;
            if (format.LeftIndent != 0) format.LeftIndent = 0;
            if (format.RightIndent != 0) format.RightIndent = 0;
        }
        finally
        {
            ComObjects.Release(format);
            ComObjects.Release(paragraph);
        }
    }

    /// <summary>
    /// A paragraph that held a MathType display equation and now holds something else: the tabs and spaces of MathType's
    /// layout around it removed, the document's body style (Normal) instead of MathType's display style, centred without
    /// indents.
    /// </summary>
    public static void BodyDisplayParagraph(Range content)
    {
        var paragraph = RangeQueries.ParagraphOf(content);
        var format = paragraph.ParagraphFormat;
        try
        {
            RemoveBlank(content, content.End, paragraph.End - 1);
            RemoveBlank(content, paragraph.Start, content.Start);
            object normal = WdBuiltinStyle.wdStyleNormal;
            format.set_Style(ref normal);
        }
        finally
        {
            ComObjects.Release(format);
            ComObjects.Release(paragraph);
        }
        CenterDisplayParagraph(content);
    }

    // Deletes the text between start and end when it is only tabs and spaces, and the line break Word puts between them
    // and an equation it makes display there.
    private static void RemoveBlank(Range story, int start, int end)
    {
        if (end <= start || RangeQueries.TextAt(story, start, end).Trim(' ', '\t', '\v').Length > 0) return;
        var blank = RangeQueries.At(story, start, end);
        try { blank.Delete(); }
        finally { ComObjects.Release(blank); }
    }

    /// <summary>The caret after a display equation: the start of the next paragraph.</summary>
    public static void CaretAfterDisplay(Selection selection, Range equation)
    {
        var paragraph = RangeQueries.ParagraphOf(equation);
        try { selection.SetRange(paragraph.End, paragraph.End); }
        finally { ComObjects.Release(paragraph); }
    }
}
