using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Finding fields and chapter breaks in a long document without visiting all of its fields (Word only; the method of an
/// earlier add-in, docs/SOURCES.md): Word's Find over the field codes, then the fields of the paragraph it found. A thesis
/// of 1,585 fields and MathType objects: 0.1 s, all its fields read 0.4 s (Word 16, in the add-in, measured). Not where
/// that is the slower way or misses a field (<see cref="Usable"/>).
/// </summary>
internal static class FieldSearch
{
    /// <summary>
    /// Whether the document is searched this way. Not in WPS, whose Find does not search the field codes inside equations;
    /// not with tracked changes, as Find can miss a field with a revised result; and not when Word equations outweigh the
    /// fields: Find takes 1 to 12 ms for each it passes (the more has been written since the document was opened, the
    /// longer), a field is read in 0.25 ms (Word 16, measured: 200 equations and 172 fields 0.2 to 2.5 s by Find, 0.03 to
    /// 0.09 s by the fields).
    /// </summary>
    public static bool Usable(Document document) => !OfficeHost.IsWps && !ManyEquations(document) && !HasRevisions(document);

    private static bool ManyEquations(Document document)
    {
        var maths = document.OMaths;
        Fields? fields = null;
        try
        {
            var count = maths.Count;
            if (count == 0) return false;
            fields = document.Fields;
            return count * 4 > fields.Count;
        }
        finally
        {
            ComObjects.Release(fields);
            ComObjects.Release(maths);
        }
    }

    private static bool HasRevisions(Document document)
    {
        Revisions? revisions = null;
        try
        {
            revisions = document.Revisions;
            return revisions.Count > 0;
        }
        catch (COMException)
        {
            return true;
        }
        finally
        {
            ComObjects.Release(revisions);
        }
    }

    /// <summary>
    /// The paragraphs of <paramref name="scope"/>'s story from <paramref name="start"/> to <paramref name="end"/> whose
    /// field codes (hidden text included) hold <paramref name="text"/>, in order; each once. The caller owns them.
    /// </summary>
    /// <remarks>
    /// Find in the main text alone. After a search of the field codes there, one in another story (notes, headers, text
    /// boxes) makes Word keep field codes and hidden text shown when it quits: every document opened from then on shows
    /// them (Word 16, measured). Those stories hold few fields: they are read.
    /// </remarks>
    public static List<Range> ParagraphsWith(Range scope, int start, int end, string text, bool matchCase = false) =>
        Search(scope, start, end, text, matchCase, int.MaxValue);

    /// <summary>The first paragraph <see cref="ParagraphsWith"/> finds, or null.</summary>
    public static Range? Next(Range scope, int start, int end, string text, bool matchCase = false) =>
        Search(scope, start, end, text, matchCase, 1) is { Count: 1 } found ? found[0] : null;

    // One range and its Find for the whole search, moved on after each hit (a new range and Find per hit cost 30 to 50 ms
    // each in a thesis).
    private static List<Range> Search(Range scope, int start, int end, string text, bool matchCase, int most)
    {
        if (scope.StoryType != WdStoryType.wdMainTextStory) return Read(scope, start, end, text, matchCase, most);
        var found = new List<Range>();
        var search = RangeQueries.At(scope, start, end);
        var retrieval = search.TextRetrievalMode;
        Find? find = null;
        // Word's retrieval mode outlives the range it was set on (later Range.Text reads follow it), so it is put back
        var (codes, hidden) = (retrieval.IncludeFieldCodes, retrieval.IncludeHiddenText);
        try
        {
            retrieval.IncludeFieldCodes = true;
            retrieval.IncludeHiddenText = true;
            find = search.Find;
            find.ClearFormatting();
            find.Text = text;
            find.Forward = true;
            find.Wrap = WdFindWrap.wdFindStop;
            find.Format = false;
            find.MatchCase = matchCase;
            find.MatchWholeWord = false;
            find.MatchWildcards = false;
            find.MatchSoundsLike = false;
            find.MatchAllWordForms = false;
            while (found.Count < most && start < end && find.Execute())
            {
                var paragraph = search.Duplicate;
                paragraph.Expand(WdUnits.wdParagraph);
                if (paragraph.End <= start || paragraph.Start >= end)
                {
                    ComObjects.Release(paragraph);
                    throw new InvalidOperationException("Word's search left the range it was given.");
                }
                found.Add(paragraph);
                // Word moves a hit inside a field back to the field's code: the search goes on after the whole paragraph
                start = paragraph.End;
                search.SetRange(start, end);
                // (set again: the hidden break codes must stay searchable)
                retrieval.IncludeFieldCodes = true;
                retrieval.IncludeHiddenText = true;
            }
            return found;
        }
        catch
        {
            found.ForEach(ComObjects.Release);
            throw;
        }
        finally
        {
            retrieval.IncludeFieldCodes = codes;
            retrieval.IncludeHiddenText = hidden;
            ComObjects.Release(find);
            ComObjects.Release(retrieval);
            ComObjects.Release(search);
        }
    }

    // The same from the fields themselves.
    private static List<Range> Read(Range story, int start, int end, string text, bool matchCase, int most)
    {
        var found = new List<Range>();
        EachField(story, start, end, field =>
        {
            var code = field.Code;
            try
            {
                var holds = (code.Text ?? string.Empty).IndexOf(text, matchCase ? StringComparison.Ordinal : StringComparison.OrdinalIgnoreCase) >= 0;
                // (one paragraph may hold several such fields, and a field another one)
                if (!holds || found.Count == most || found.Count > 0 && code.Start < found[found.Count - 1].End) return false;
                var paragraph = code.Duplicate;
                paragraph.Expand(WdUnits.wdParagraph);
                found.Add(paragraph);
                return false;
            }
            finally
            {
                ComObjects.Release(code);
            }
        });
        return found;
    }

    /// <summary>
    /// The paragraphs of the main text at outline levels 1 to <paramref name="deepest"/>, in order: start, end, where the
    /// paragraph before starts (its own start for the first one), and the level.
    /// </summary>
    public static List<(int Start, int End, int Before, WdOutlineLevel Level)> Headings(Document document, WdOutlineLevel deepest)
    {
        var found = new List<(int Start, int End, int Before, WdOutlineLevel Level)>();
        var content = document.Content;
        Paragraphs? all = null;
        Paragraph? before = null;
        try
        {
            using (RangeQueries.WithHidden(content))
            {
                all = content.Paragraphs;
                foreach (Paragraph paragraph in all)
                {
                    // the paragraph format's level: Paragraph.OutlineLevel takes a hundred times as long (Word 16, measured:
                    // 141 paragraphs 9 ms and 820 ms)
                    var format = paragraph.Format;
                    WdOutlineLevel level;
                    try { level = format.OutlineLevel; }
                    finally { ComObjects.Release(format); }
                    if (level <= deepest)
                    {
                        var (start, end) = Place(paragraph);
                        found.Add((start, end, before is null ? start : Place(before).Start, level));
                    }
                    ComObjects.Release(before);
                    before = paragraph;
                }
            }
            return found;
        }
        finally
        {
            ComObjects.Release(before);
            ComObjects.Release(all);
            ComObjects.Release(content);
        }
    }

    private static (int Start, int End) Place(Paragraph paragraph)
    {
        var range = paragraph.Range;
        try { return (range.Start, range.End); }
        finally { ComObjects.Release(range); }
    }

    /// <summary>
    /// The fields of <paramref name="range"/> alone. Word lists the fields before a table too when the range ends at a
    /// cell's end mark (Word 16), so that mark is left out.
    /// </summary>
    public static Fields Local(Range range)
    {
        var local = range.Duplicate;
        try
        {
            if (local.End > local.Start)
            {
                var last = RangeQueries.TextAt(local, local.End - 1, local.End);
                if (last is "\a" or "\r\a") local.End--;
            }
            return local.Fields;
        }
        finally
        {
            ComObjects.Release(local);
        }
    }

    /// <summary>The text of <paramref name="range"/> with its field codes and hidden text; Word's retrieval mode put back.</summary>
    public static string TextWithCodes(Range range)
    {
        var retrieval = range.TextRetrievalMode;
        try
        {
            var (codes, hidden) = (retrieval.IncludeFieldCodes, retrieval.IncludeHiddenText);
            retrieval.IncludeFieldCodes = true;
            retrieval.IncludeHiddenText = true;
            try { return range.Text ?? string.Empty; }
            finally
            {
                retrieval.IncludeFieldCodes = codes;
                retrieval.IncludeHiddenText = hidden;
            }
        }
        finally
        {
            ComObjects.Release(retrieval);
        }
    }

    /// <summary>
    /// Visits the fields of the story from <paramref name="start"/> to <paramref name="end"/> in order, 32 paragraphs at
    /// a time (a range's own Fields stays bounded where <c>Document.Fields</c> walks every earlier field), each
    /// field once: by where its code starts. <paramref name="visit"/> gets the field and answers whether it keeps it (the
    /// others are released after it).
    /// </summary>
    public static void EachField(Range story, int start, int end, Func<Field, bool> visit)
    {
        var lastCode = -1;
        var cursor = start;
        while (cursor < end)
        {
            var window = RangeQueries.At(story, cursor, cursor);
            Fields? fields = null;
            try
            {
                window.MoveEnd(WdUnits.wdParagraph, 32);
                if (window.End > end) window.End = end;
                if (window.End <= cursor) break;
                fields = Local(window);
                var count = fields.Count;
                for (var index = 1; index <= count; index++)
                {
                    var field = fields[index];
                    Range? code = null;
                    var kept = false;
                    try
                    {
                        code = field.Code;
                        var codeStart = code.Start;
                        if (codeStart <= lastCode || codeStart < start) continue;
                        lastCode = codeStart;
                        kept = visit(field);
                    }
                    finally
                    {
                        ComObjects.Release(code);
                        if (!kept) ComObjects.Release(field);
                    }
                }
                cursor = window.End;
            }
            finally
            {
                ComObjects.Release(fields);
                ComObjects.Release(window);
            }
        }
    }
}
