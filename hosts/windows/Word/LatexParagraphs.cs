using System;
using System.Collections.Generic;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>A paragraph whose text may hold LaTeX: its range, its text as sent to the app, and the request.</summary>
internal sealed class LatexParagraph(Range range, string text, double fontSizePt, (int Start, int End)? within) : IDisposable
{
    public Range Range { get; } = range;
    public TextParagraph Request { get; } = new(text, fontSizePt);

    /// <summary>
    /// The range of a formula the app found in the text, or null when it is outside the selection. Positions in the
    /// text are the paragraph's character positions unless the paragraph holds characters its text leaves out (a
    /// field's code, an object); then the formula's text is searched for in the paragraph.
    /// </summary>
    public LatexSpan? Locate(FoundLatex found)
    {
        var start = Range.Start + (int)found.Start;
        var end = Range.Start + (int)found.End;
        var range = RangeQueries.At(Range, start, end);
        if (range.Text != found.Source)
        {
            ComObjects.Release(range);
            range = Search(found.Source, start);
            if (range is null) return null;
        }
        if (within is { } selection && (range.Start < selection.Start || range.End > selection.End))
        {
            ComObjects.Release(range);
            return null;
        }
        var around = RangeQueries.TextAt(Range, Range.Start, range.Start) + RangeQueries.TextAt(Range, range.End, Range.End);
        return new LatexSpan(range, around.Trim(' ', '\t', '\r', '\a', '\u000B').Length == 0);
    }

    // Word's Find takes "^" as the start of a special character ("^{" is refused) and at most 255 characters: the
    // text's start is searched for, with "^" doubled, and the whole text checked where it was found.
    private const int FindLength = 120;

    private Range? Search(string text, int from)
    {
        var range = RangeQueries.At(Range, Math.Min(Math.Max(from, Range.Start), Range.End), Range.End);
        var find = range.Find;
        try
        {
            find.ClearFormatting();
            find.Text = text.Substring(0, Math.Min(text.Length, FindLength)).Replace("^", "^^");
            find.MatchCase = true;
            find.MatchWildcards = false;
            find.Forward = true;
            find.Wrap = WdFindWrap.wdFindStop;
            while (find.Execute() && range.Start >= Range.Start && range.End <= Range.End)
            {
                var whole = RangeQueries.At(Range, range.Start, Math.Min(range.Start + text.Length, Range.End));
                if (whole.Text == text)
                {
                    ComObjects.Release(range);
                    return whole;
                }
                ComObjects.Release(whole);
                range.SetRange(range.End, Range.End);
            }
            ComObjects.Release(range);
            return null;
        }
        finally
        {
            ComObjects.Release(find);
        }
    }

    public void Dispose() => ComObjects.Release(Range);
}

/// <summary>A formula's text in a paragraph, and whether it is all the paragraph holds.</summary>
internal sealed class LatexSpan(Range range, bool aloneInParagraph) : IDisposable
{
    public Range Range { get; } = range;
    public bool AloneInParagraph { get; } = aloneInParagraph;

    public void Dispose() => ComObjects.Release(Range);
}

/// <summary>The paragraphs of a range whose text may hold LaTeX (a dollar sign or a backslash delimiter).</summary>
internal static class LatexParagraphs
{
    public static List<LatexParagraph> Read(Range scope, (int Start, int End)? selection)
    {
        var found = new List<LatexParagraph>();
        var paragraphs = scope.Paragraphs;
        try
        {
            foreach (Paragraph paragraph in paragraphs)
            {
                var range = paragraph.Range;
                var text = range.Text ?? string.Empty;
                if (text.IndexOf('$') >= 0 || text.Contains("\\(") || text.Contains("\\["))
                    found.Add(new LatexParagraph(range, text, EquationLayout.EquationSize(range), selection));
                else
                    ComObjects.Release(range);
                ComObjects.Release(paragraph);
            }
        }
        finally
        {
            ComObjects.Release(paragraphs);
        }
        return found;
    }
}
