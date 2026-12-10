using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>Finds equations: the one a selection is in, the one a caret is inside, and the one an import has just made.</summary>
internal static class EquationLocator
{
    /// <summary>
    /// The equation that holds all of <paramref name="selected"/>, or null when the selection touches none. Word also
    /// lists the rows of a matrix as equations; the outermost one is the equation.
    /// </summary>
    public static OMath? Containing(Range selected)
    {
        var maths = selected.OMaths;
        try
        {
            if (maths.Count == 0) return null;
            return Best(maths, range => range.Start <= selected.Start && selected.End <= range.End ? 0 : -1)
                ?? throw new InvalidOperationException(Texts.SelectOneEquation);
        }
        finally
        {
            ComObjects.Release(maths);
        }
    }

    /// <summary>
    /// The equation the collapsed <paramref name="caret"/> is in, or null: the one it is inside, or one it is at the start
    /// or end of where <paramref name="atEdge"/> says the caret is in it there (asked at most once). Word has two carets
    /// at an equation's edge, one in the equation and one in the text, at the same position.
    /// </summary>
    public static OMath? AtCaret(Range caret, Func<bool> atEdge)
    {
        var position = caret.Start;
        // the caret's paragraph: Word lists no equation for a caret at an equation's end, and for a range holding part
        // of one it gives that part only (measured 2026-12-09); a paragraph holds its equations whole
        var probe = RangeQueries.ParagraphOf(caret);
        var maths = probe.OMaths;
        bool? edge = null;
        try
        {
            return maths.Count == 0 ? null : Best(maths, range =>
                range.Start < position && position < range.End ? 0
                : (range.Start == position || range.End == position) && (edge ??= atEdge()) ? 0
                : -1);
        }
        finally
        {
            ComObjects.Release(maths);
            ComObjects.Release(probe);
        }
    }

    /// <summary>
    /// The equation an import at <paramref name="position"/> made: the nearest one starting at most a few characters
    /// after it (Word may place it behind hidden characters), or the one it joined; the outermost when nested.
    /// </summary>
    public static OMath Imported(Range story, int position)
    {
        var caret = RangeQueries.At(story, position, position);
        var paragraph = RangeQueries.ParagraphOf(caret);
        var probe = RangeQueries.At(story, Math.Max(0, position - 1), Math.Min(paragraph.End + 2, paragraph.StoryLength));
        var maths = probe.OMaths;
        try
        {
            return Best(maths, range =>
                    range.End > position && range.Start - position <= 16 ? Math.Max(0, range.Start - position) : -1)
                ?? throw new InvalidOperationException(Texts.NoEquationCreated);
        }
        finally
        {
            ComObjects.Release(maths);
            ComObjects.Release(probe);
            ComObjects.Release(paragraph);
            ComObjects.Release(caret);
        }
    }

    // The equation with the smallest distance (negative: not a candidate), the widest of equally distant ones.
    private static OMath? Best(OMaths maths, Func<Range, int> distance)
    {
        OMath? best = null;
        var (bestDistance, bestSpan) = (int.MaxValue, -1);
        for (var index = 1; index <= maths.Count; index++)
        {
            var math = maths[index];
            var range = math.Range;
            try
            {
                var (d, span) = (distance(range), range.End - range.Start);
                if (d < 0 || d > bestDistance || d == bestDistance && span <= bestSpan) continue;
                (best, math) = (math, best);
                (bestDistance, bestSpan) = (d, span);
            }
            finally
            {
                ComObjects.Release(range);
                ComObjects.Release(math);
            }
        }
        return best;
    }
}
