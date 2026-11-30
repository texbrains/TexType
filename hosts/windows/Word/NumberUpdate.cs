using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Equation numbers brought up to date the way MathType's Update Equation Numbers does it: every field of every story
/// of the document updated, the main text first (WordCmds.dot, MTUpdateFields: Fields.Update per story), so references
/// in notes, text boxes, headers and footers follow too. It reaches the fields inside Word equations (measured in Word
/// 16 with TexType's numbered equations), and it is what a collaborator's Ctrl+A, F9 does for the main text, so numbers
/// written by TexType and by anyone else end in one order.
/// </summary>
internal static class NumberUpdate
{
    public static void All(Document document) => EachStory(document, Fields);

    /// <summary>Updates the fields of <paramref name="range"/>; in WPS the references' results are made plain text again.</summary>
    public static void Fields(Range range)
    {
        var fields = range.Fields;
        try
        {
            fields.Update();
            if (OfficeHost.IsWps) PlainReferences(fields);
        }
        finally
        {
            ComObjects.Release(fields);
        }
    }

    /// <summary>
    /// Every number of the document brought up to date, the quickest way each host has (40 numbers, measured). WPS: only
    /// what numbers are made of, in every story: every SEQ field, then every REF field (a reference before its equation
    /// follows the new number), the references' results made plain text again; other fields (a table of contents, dates)
    /// stay as they are (WPS 12.1: 35 to 60 ms, against 90 to 160 ms for every field). Word: every field of each story in
    /// one update, as <see cref="All"/> (Word 16: 44 ms, against about 1 s field by field).
    /// </summary>
    public static void Numbers(Document document)
    {
        if (OfficeHost.IsWps) EachStory(document, NumberFields);
        else All(document);
    }

    private static void NumberFields(Range range)
    {
        var document = range.Document;
        var fields = range.Fields;
        var references = new List<Field>();
        try
        {
            foreach (Field field in fields)
            {
                var type = field.Type;
                if (type == WdFieldType.wdFieldRef)
                {
                    references.Add(field);
                    continue;
                }
                try { if (type == WdFieldType.wdFieldSequence) field.Update(); }
                finally { ComObjects.Release(field); }
            }
            foreach (var reference in references)
            {
                if (OfficeHost.IsWps && AsText(document, reference)) continue;
                reference.Update();
                if (OfficeHost.IsWps) PlainReference(reference);
            }
        }
        finally
        {
            references.ForEach(ComObjects.Release);
            ComObjects.Release(fields);
            ComObjects.Release(document);
        }
    }

    /// <summary>
    /// Whether every number of the main text shows what an update would give it: each SEQ field's value counted by Word's
    /// rules (<c>\r n</c> restarts, <c>\c</c> repeats, <c>\h</c> hides, Arabic numbers) against what it shows, and each of
    /// TexType's references against the text of its bookmark. A field in any other form counts as not right.
    /// </summary>
    public static bool NumbersRight(Document document)
    {
        var content = document.Content;
        var fields = content.Fields;
        var counters = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        try
        {
            foreach (Field field in fields)
            {
                Range? code = null;
                Range? result = null;
                try
                {
                    var type = field.Type;
                    if (type == WdFieldType.wdFieldRef)
                    {
                        code = field.Code;
                        if (OwnReference.Match(code.Text ?? string.Empty) is { Success: true } reference
                            && !ReferenceRight(document, field, reference.Groups["name"].Value)) return false;
                        continue;
                    }
                    if (type != WdFieldType.wdFieldSequence) continue;
                    code = field.Code;
                    var match = Sequence.Match(code.Text ?? string.Empty);
                    if (!match.Success) return false;
                    var name = match.Groups["name"].Value.Trim('"');
                    counters.TryGetValue(name, out var value);
                    var hidden = false;
                    var restart = (int?)null;
                    var repeat = false;
                    foreach (Capture capture in match.Groups["switch"].Captures)
                    {
                        var parts = capture.Value.Trim().Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries);
                        switch (parts[0].ToLowerInvariant())
                        {
                            case "\\h": hidden = true; break;
                            case "\\c": repeat = true; break;
                            case "\\n": break;
                            // MathType writes "\r" with no number before "\h": a restart from 0
                            case "\\r": restart = parts.Length > 1 && int.TryParse(parts[1], out var to) ? to : 0; break;
                            case "\\*" when parts.Length > 1 && parts[1].ToUpperInvariant() is "ARABIC" or "MERGEFORMAT" or "CHARFORMAT": break;
                            default: return false;
                        }
                    }
                    value = restart ?? (repeat ? value : value + 1);
                    counters[name] = value;
                    if (hidden) continue;
                    result = field.Result;
                    if (Plain(result.Text) != value.ToString(System.Globalization.CultureInfo.InvariantCulture)) return false;
                }
                finally
                {
                    ComObjects.Release(result);
                    ComObjects.Release(code);
                    ComObjects.Release(field);
                }
            }
            return true;
        }
        finally
        {
            ComObjects.Release(fields);
            ComObjects.Release(content);
        }
    }

    // SEQ <name> followed by switches (each a backslash, its letter or *, and an optional argument)
    private static readonly Regex Sequence = new(
        @"^\s*SEQ\s+(?<name>""[^""]+""|[^\s\\]+)(?<switch>\s+\\(?:\*\s+\S+|[A-Za-z](?:\s+[^\s\\]+)?))*\s*$", RegexOptions.IgnoreCase);

    private static bool ReferenceRight(Document document, Field field, string name)
    {
        Bookmarks? bookmarks = null;
        Bookmark? bookmark = null;
        Range? marked = null;
        Range? result = null;
        try
        {
            bookmarks = document.Bookmarks;
            if (!bookmarks.Exists(name)) return true;
            object key = name;
            bookmark = bookmarks[ref key];
            marked = bookmark.Range;
            result = field.Result;
            return Plain(result.Text) == Plain(marked.Text);
        }
        finally
        {
            ComObjects.Release(result);
            ComObjects.Release(marked);
            ComObjects.Release(bookmark);
            ComObjects.Release(bookmarks);
        }
    }

    // WPS: TexType's reference to a Word equation's number (REF <bookmark> \h \* CHARFORMAT) gets the number's text as
    // its result, which is what REF gives with CHARFORMAT: WPS's own update copies the number as math, which is made
    // plain text again anyway, and slowly (about 110 ms for one reference after the numbers were updated one by one;
    // 12.1.0.29690, measured). False for any other reference, which is updated as usual.
    private static bool AsText(Document document, Field field)
    {
        Range? code = null;
        Bookmarks? bookmarks = null;
        Bookmark? bookmark = null;
        Range? marked = null;
        Range? result = null;
        try
        {
            code = field.Code;
            var match = OwnReference.Match(code.Text ?? string.Empty);
            if (!match.Success) return false;
            var name = match.Groups["name"].Value;
            bookmarks = document.Bookmarks;
            // a missing bookmark: REF shows the host's error
            if (!bookmarks.Exists(name)) return false;
            object key = name;
            bookmark = bookmarks[ref key];
            marked = bookmark.Range;
            var text = Plain(marked.Text);
            result = field.Result;
            if (Plain(result.Text) == text) return true;
            PlainReference(field, text);
            return true;
        }
        finally
        {
            ComObjects.Release(result);
            ComObjects.Release(marked);
            ComObjects.Release(bookmark);
            ComObjects.Release(bookmarks);
            ComObjects.Release(code);
        }
    }

    private static string Plain(string? text) => new((text ?? string.Empty).Where(c => !char.IsControl(c)).ToArray());

    private static readonly Regex OwnReference = new(
        @"^\s*REF\s+(?<name>" + Regex.Escape(Product.WordBookmarkPrefix) + @"\d+)\s+\\h\s+\\\*\s+CHARFORMAT\s*$", RegexOptions.IgnoreCase);

    private static void PlainReferences(Fields fields)
    {
        for (var index = fields.Count; index >= 1; index--)
        {
            var field = fields[index];
            Range? code = null;
            try
            {
                code = field.Code;
                if (Reference.IsMatch(code.Text ?? string.Empty)) PlainReference(field);
            }
            finally
            {
                ComObjects.Release(code);
                ComObjects.Release(field);
            }
        }
    }

    // WPS's REF evaluation copies a number that sits inside an equation as math (one-character equations in the math
    // font, where Word gives plain text in the reference's own format, \* CHARFORMAT); TexType would then find them as
    // equations. WPS keeps text given to such a result inside the math and has no OMath.Remove, so the equations are
    // deleted and their text written in their place (12.1.0.29690, measured; see docs/SOURCES.md).
    // With <paramref name="text"/>: that text is the result, whatever the result held.
    private static void PlainReference(Field field, string? text = null)
    {
        Range? result = null;
        OMaths? maths = null;
        try
        {
            result = field.Result;
            maths = result.OMaths;
            if (maths.Count == 0)
            {
                if (text is not null) result.Text = text;
                return;
            }
            text ??= Plain(result.Text);
            // one deletion from the first equation's start to the last one's end (a number's digits and its separator
            // are equations of their own)
            var (first, last) = (maths[1], maths[maths.Count]);
            var (firstRange, lastRange) = (first.Range, last.Range);
            var span = RangeQueries.At(result, firstRange.Start, lastRange.End);
            try { span.Delete(); }
            finally
            {
                ComObjects.Release(span);
                ComObjects.Release(lastRange);
                ComObjects.Release(firstRange);
                ComObjects.Release(last);
                ComObjects.Release(first);
            }
            ComObjects.Release(result);
            result = field.Result;
            result.InsertAfter(text);
        }
        finally
        {
            ComObjects.Release(maths);
            ComObjects.Release(result);
        }
    }

    private static readonly Regex Reference = new(@"^\s*REF\s", RegexOptions.IgnoreCase);

    /// <summary>Every story of the document (the main text first) and the linked parts of each, such as further text boxes.</summary>
    public static void EachStory(Document document, Action<Range> visit)
    {
        var stories = document.StoryRanges;
        try
        {
            foreach (Range first in stories)
            {
                var story = first;
                while (story is not null)
                {
                    try { visit(story); }
                    catch
                    {
                        ComObjects.Release(story);
                        throw;
                    }
                    var next = story.NextStoryRange;
                    ComObjects.Release(story);
                    story = next;
                }
            }
        }
        finally
        {
            ComObjects.Release(stories);
        }
    }
}
