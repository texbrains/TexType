using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>Small reads of a range's surroundings that the writers share.</summary>
internal static class RangeQueries
{
    /// <summary>
    /// The range of the one paragraph <paramref name="range"/> begins in. A chapter or section break, whose mark is hidden, is
    /// a paragraph of its own (<see cref="WithHidden"/>).
    /// </summary>
    public static Range ParagraphOf(Range range)
    {
        var seen = range.Paragraphs;
        try
        {
            if (seen.Count != 1)
                throw new InvalidOperationException($"The range {range.Start}-{range.End} spans {seen.Count} paragraphs.");
            if (OfficeHost.IsWps) return First(seen);
        }
        finally
        {
            ComObjects.Release(seen);
        }
        var start = At(range, range.Start, range.Start);
        Paragraphs? own = null;
        try
        {
            using (WithHidden(start))
            {
                own = start.Paragraphs;
                return First(own);
            }
        }
        finally
        {
            ComObjects.Release(own);
            ComObjects.Release(start);
        }
    }

    private static Range First(Paragraphs paragraphs)
    {
        var paragraph = paragraphs[1];
        try { return paragraph.Range; }
        finally { ComObjects.Release(paragraph); }
    }

    /// <summary>
    /// <paramref name="range"/> counts hidden text until this is disposed. While hidden text is not shown, Word leaves it out
    /// of what a range answers: a hidden break and the paragraph after it are one paragraph, with the break's start and no
    /// style, and deleting a range of hidden text deletes nothing (Word 16, measured). WPS always counts it.
    /// </summary>
    public static IDisposable WithHidden(Range range) => new HiddenCounted(OfficeHost.IsWps ? null : range.TextRetrievalMode);

    // (the setting outlives the range it was made on, so it is put back)
    private sealed class HiddenCounted : IDisposable
    {
        private readonly TextRetrievalMode? retrieval;
        private readonly bool before;

        public HiddenCounted(TextRetrievalMode? retrieval)
        {
            this.retrieval = retrieval;
            if (retrieval is null) return;
            before = retrieval.IncludeHiddenText;
            retrieval.IncludeHiddenText = true;
        }

        public void Dispose()
        {
            if (retrieval is null) return;
            retrieval.IncludeHiddenText = before;
            ComObjects.Release(retrieval);
        }
    }

    /// <summary>Whether the range is in a table (from the document's structure, not from its layout).</summary>
    public static bool InTable(Range range)
    {
        var tables = range.Tables;
        try { return tables.Count > 0; }
        finally { ComObjects.Release(tables); }
    }

    /// <summary>A new range from <paramref name="start"/> to <paramref name="end"/> in the story of <paramref name="story"/>.</summary>
    public static Range At(Range story, int start, int end)
    {
        var range = story.Duplicate;
        range.SetRange(start, end);
        return range;
    }

    public static string TextAt(Range story, int start, int end)
    {
        var range = At(story, start, end);
        try { return range.Text ?? string.Empty; }
        finally { ComObjects.Release(range); }
    }
}
