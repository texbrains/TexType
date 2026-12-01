using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Finding fields, chapter breaks and headings in a long document without visiting all of them (Word only; VisualTeX
/// 1.3.2 <c>WordNumberingFieldCollection</c>, <c>MathTypeFieldLocator</c>): Word's Find over the field codes or a
/// paragraph format, then the fields of the paragraph it found. <c>Document.Fields</c> and <c>Document.Paragraphs</c>
/// walk the whole document (a thesis of 1,256 paragraphs and 1,585 fields: the outline level of every paragraph 2.9 s,
/// Find by outline level 0.15 to 0.26 s, both out of process; measured). Not in WPS, whose Find does not search the field
/// codes inside equations. A document with tracked changes is not searched this way either: a field with a revised
/// result can be missing from Find (VisualTeX).
/// </summary>
internal static class FieldSearch
{
    /// <summary>Whether the document can be searched this way (Word, and no tracked change in it).</summary>
    public static bool Usable(Document document) => !OfficeHost.IsWps && !HasRevisions(document);

    public static bool HasRevisions(Document document)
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
    /// text or field codes (hidden text included) hold <paramref name="text"/>, in order; each once. The caller owns them.
    /// </summary>
    public static List<Range> ParagraphsWith(Range scope, int start, int end, string text, bool matchCase = false) =>
        Search(scope, start, end, text, matchCase, int.MaxValue);

    /// <summary>The first paragraph <see cref="ParagraphsWith"/> finds, or null.</summary>
    public static Range? Next(Range scope, int start, int end, string text, bool matchCase = false) =>
        Search(scope, start, end, text, matchCase, 1) is { Count: 1 } found ? found[0] : null;

    // One range and its Find for the whole search, moved on after each hit (a new range and Find per hit cost 30 to 50 ms
    // each in a thesis).
    private static List<Range> Search(Range scope, int start, int end, string text, bool matchCase, int most)
    {
        var found = new List<Range>();
        var search = RangeQueries.At(scope, start, end);
        var retrieval = search.TextRetrievalMode;
        Find? find = null;
        // Word's retrieval mode outlives the range it was set on (later Range.Text reads follow it: VisualTeX), so it is put back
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

    /// <summary>
    /// The paragraphs of the main text at outline level <paramref name="level"/>, in order: start, end, and where the
    /// paragraph before starts (its own start for the first one).
    /// </summary>
    public static List<(int Start, int End, int Before)> Headings(Document document, WdOutlineLevel level)
    {
        var found = new List<(int Start, int End, int Before)>();
        var content = document.Content;
        var end = content.End;
        var search = content.Duplicate;
        Find? find = null;
        ParagraphFormat? format = null;
        try
        {
            find = search.Find;
            find.ClearFormatting();
            find.Text = string.Empty;
            find.Forward = true;
            find.Wrap = WdFindWrap.wdFindStop;
            find.Format = true;
            find.MatchWildcards = false;
            format = find.ParagraphFormat;
            format.OutlineLevel = level;
            var last = -1;
            while (find.Execute())
            {
                if (search.End <= last) throw new InvalidOperationException("Word's search for headings made no progress.");
                last = search.End;
                // one hit holds every paragraph in a row with the format
                var paragraphs = search.Paragraphs;
                try
                {
                    foreach (Paragraph paragraph in paragraphs)
                    {
                        var range = paragraph.Range;
                        try { found.Add((range.Start, range.End, Before(document, range.Start))); }
                        finally
                        {
                            ComObjects.Release(range);
                            ComObjects.Release(paragraph);
                        }
                    }
                }
                finally
                {
                    ComObjects.Release(paragraphs);
                }
                if (last >= end) break;
                search.SetRange(last, end);
            }
            return found;
        }
        finally
        {
            ComObjects.Release(format);
            ComObjects.Release(find);
            ComObjects.Release(search);
            ComObjects.Release(content);
        }
    }

    // Where the paragraph before the one starting at <start> starts.
    private static int Before(Document document, int start)
    {
        if (start == 0) return 0;
        var point = document.Range(start - 1, start - 1);
        try
        {
            var paragraph = RangeQueries.ParagraphOf(point);
            try { return paragraph.Start; }
            finally { ComObjects.Release(paragraph); }
        }
        finally
        {
            ComObjects.Release(point);
        }
    }

    /// <summary>
    /// The fields of <paramref name="range"/> alone. Word lists the fields before a table too when the range ends at a
    /// cell's end mark (Word 16), so that mark is left out (VisualTeX <c>WordFormulaHost.GetLocalFields</c>).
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
    /// a time (VisualTeX: a range's own Fields stays bounded where <c>Document.Fields</c> walks every earlier field), each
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
