using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Equation numbers brought up to date: the fields numbers are made of, in every story (the main text first, then notes,
/// text boxes, headers and footers), in the order a collaborator's own update (MathType's Update Equation Numbers, Ctrl+A
/// F9) counts them, so numbers written by TexType and by anyone else end in one order. Not every field as MathType does:
/// in a thesis that is a minute of Word frozen (288 pages, 1,593 fields: 54 s in Word 16, measured; updating the figure
/// captions' SEQ and STYLEREF fields alone took 75 s), and the user's other fields (contents, captions) stay as they are.
/// </summary>
internal static class NumberUpdate
{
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
    /// Every number of the document brought up to date: in every story, the SEQ fields of the equation counters
    /// (MathType's MTEqn, MTChap and MTSec, and each Word-equation series TexType's chapter breaks restart: <c>SEQ label
    /// \r 0 \h</c>) that show a number other than Word's counting gives them, one by one in document order (the host
    /// counts a SEQ field from the codes before it, so a hidden one and one that is right need no update: after an insert
    /// in a thesis only the numbers after it in its chapter change); a field in another form is updated, and the rest of
    /// its series too. Then the references to numbers (TexType's, MathType's ZEqnNum ones, and Word's own cross-references
    /// whose bookmark lies in an equation), the references' results made plain text again in WPS.
    /// </summary>
    /// <remarks>
    /// <paramref name="series"/>: the Word-equation series, also when no chapter break restarts it (a continuous format).
    /// In a document that is searched (<see cref="FieldSearch.Usable"/>) a story's fields are read 32 paragraphs at a time
    /// (<see cref="FieldSearch.EachField"/>).
    /// </remarks>
    public static void Numbers(Document document, string? series = null)
    {
        var usable = FieldSearch.Usable(document);
        EachStory(document, story => NumberFields(story, series, usable));
    }

    /// <summary>
    /// The numbers after a change at <paramref name="position"/> (an equation numbered, its number removed, a break
    /// placed) brought up to date, as an earlier add-in does after an insert (docs/SOURCES.md): only the part a change
    /// there can renumber, from its paragraph to the next break that restarts the equation counters (to the end with a
    /// continuous format), as numbers before it and after that break count the same. In it, the SEQ fields of MathType's
    /// counters and of <paramref name="series"/>, one by one (a Word equation's number is inside the equation, where
    /// Word's update of a range leaves fields out). Then the references to the numbers in that part, found by
    /// their bookmarks' names in every story. Changes from <paramref name="position"/> to <paramref name="through"/>: to
    /// the first restart after <paramref name="through"/>. With <paramref name="toEnd"/> (a break was placed or changed:
    /// the chapter or section of everything after it changes) to the end. In a document that is not searched:
    /// <see cref="Numbers"/>.
    /// </summary>
    public static void From(Document document, int position, string series, bool toEnd = false, int? through = null)
    {
        if (!FieldSearch.Usable(document))
        {
            Numbers(document, series);
            return;
        }
        var content = document.Content;
        Range? changed = null;
        try
        {
            var end = content.End;
            var point = RangeQueries.At(content, Math.Min(position, end - 1), Math.Min(position, end - 1));
            int start;
            try
            {
                var paragraph = RangeQueries.ParagraphOf(point);
                try { start = paragraph.Start; }
                finally { ComObjects.Release(paragraph); }
            }
            finally
            {
                ComObjects.Release(point);
            }
            changed = RangeQueries.At(content, start, toEnd ? end : NextRestart(content, Math.Max(start, through ?? start), end));
            // counted from the start (Word counts a SEQ from every one before it), updated where wrong: a field update
            // costs about 2.5 ms in a thesis, reading what a field shows a fraction of that
            var counted = RangeQueries.At(content, content.Start, changed.End);
            try { NumberFields(counted, series, bounded: true, withReferences: false); }
            finally { ComObjects.Release(counted); }
            UpdateReferences(document, NumberBookmarks(document, changed));
        }
        finally
        {
            ComObjects.Release(changed);
            ComObjects.Release(content);
        }
    }

    // Where the first break after <start> that restarts MathType's equation counter begins (the Word-series reset beside
    // it restarts with it: EquationBreaks.Retarget), else <end>.
    private static int NextRestart(Range content, int start, int end)
    {
        var from = start;
        while (from < end && FieldSearch.Next(content, from, end, Breaks) is { } paragraph)
        {
            try
            {
                // (a break in the changed paragraph itself, as MathType places one at the caret, ends nothing)
                if (paragraph.Start > start && Restarts.IsMatch(FieldSearch.TextWithCodes(paragraph))) return paragraph.Start;
                from = paragraph.End;
            }
            finally
            {
                ComObjects.Release(paragraph);
            }
        }
        return end;
    }

    private const string Breaks = "MTEditEquationSection";

    private static readonly Regex Restarts = new(@"SEQ\s+MTEqn\s+\\r", RegexOptions.IgnoreCase);

    // The names of the bookmarks in <range> that mark an equation number references can point at: TexType's, MathType's
    // ZEqnNum ones, and Word's own (_Ref) when inside an equation. Hidden bookmarks are listed only while shown.
    private static List<string> NumberBookmarks(Document document, Range range)
    {
        var names = new List<string>();
        var all = document.Bookmarks;
        var shown = all.ShowHidden;
        Bookmarks? inside = null;
        try
        {
            all.ShowHidden = true;
            inside = range.Bookmarks;
            foreach (Bookmark bookmark in inside)
            {
                Range? marked = null;
                OMaths? maths = null;
                try
                {
                    var name = bookmark.Name;
                    if (name.StartsWith(Product.WordBookmarkPrefix, StringComparison.OrdinalIgnoreCase)
                        || name.StartsWith("ZEqnNum", StringComparison.OrdinalIgnoreCase))
                        names.Add(name);
                    else if (name.StartsWith("_Ref", StringComparison.OrdinalIgnoreCase))
                    {
                        marked = bookmark.Range;
                        maths = marked.OMaths;
                        if (maths.Count > 0) names.Add(name);
                    }
                }
                finally
                {
                    ComObjects.Release(maths);
                    ComObjects.Release(marked);
                    ComObjects.Release(bookmark);
                }
            }
        }
        finally
        {
            all.ShowHidden = shown;
            ComObjects.Release(inside);
            ComObjects.Release(all);
        }
        return names;
    }

    // Every REF field to one of <names>, in every story: the paragraphs whose field codes hold the name, found with Find
    // (milliseconds, where reading every field's code of a thesis took seconds), then the REF fields in them.
    private static void UpdateReferences(Document document, List<string> names)
    {
        if (names.Count == 0) return;
        var wanted = new HashSet<string>(names, StringComparer.OrdinalIgnoreCase);
        EachStory(document, story =>
        {
            var done = new HashSet<int>();
            foreach (var name in names)
            {
                foreach (var paragraph in FieldSearch.ParagraphsWith(story, story.Start, story.End, name))
                {
                    var fields = FieldSearch.Local(paragraph);
                    try
                    {
                        foreach (Field field in fields)
                        {
                            Range? code = null;
                            try
                            {
                                if (field.Type != WdFieldType.wdFieldRef) continue;
                                code = field.Code;
                                if (OtherReference.Match(code.Text ?? string.Empty) is { Success: true } reference
                                    && wanted.Contains(reference.Groups["name"].Value) && done.Add(code.Start))
                                    field.Update();
                            }
                            finally
                            {
                                ComObjects.Release(code);
                                ComObjects.Release(field);
                            }
                        }
                    }
                    finally
                    {
                        ComObjects.Release(fields);
                        ComObjects.Release(paragraph);
                    }
                }
            }
        });
    }

    private static readonly string[] MathTypeCounters = ["MTEqn", "MTChap", "MTSec"];

    private static void NumberFields(Range range, string? wordSeries, bool bounded, bool withReferences = true)
    {
        var document = range.Document;
        Fields? fields = null;
        // each number to put right: its series, and what Word would count for it, when that is known
        var sequences = new List<(Field Field, string Name, string? Number)>();
        var references = new List<Field>();
        var series = new HashSet<string>(MathTypeCounters, StringComparer.OrdinalIgnoreCase);
        if (wordSeries is not null) series.Add(wordSeries);
        var counters = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        // series with a field in another form: Word's count of them is not known from there on
        var unknown = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        // whether the field is kept for an update
        bool Visit(Field field)
        {
            var type = field.Type;
            if (type != WdFieldType.wdFieldSequence && (type != WdFieldType.wdFieldRef || !withReferences)) return false;
            var code = field.Code;
            string text;
            try { text = code.Text ?? string.Empty; }
            finally { ComObjects.Release(code); }
            if (type == WdFieldType.wdFieldSequence && SequenceName.Match(text) is { Success: true } sequence)
            {
                var name = sequence.Groups["name"].Value.Trim('"');
                if (SeriesReset.IsMatch(text)) series.Add(name);
                var counted = Count(text, counters);
                if (counted is null) unknown.Add(name);
                if (counted is { Hidden: true } || counted is { } shown && !unknown.Contains(name) && Shows(field, shown.Text))
                    return false;
                sequences.Add((field, name, unknown.Contains(name) ? null : counted?.Text));
                return true;
            }
            if (type == WdFieldType.wdFieldRef && NumberReference(document, text))
            {
                references.Add(field);
                return true;
            }
            return false;
        }
        try
        {
            if (bounded) FieldSearch.EachField(range, range.Start, range.End, Visit);
            else
            {
                fields = range.Fields;
                foreach (Field field in fields)
                    if (!Visit(field)) ComObjects.Release(field);
            }
            PutRight(sequences.Where(item => series.Contains(item.Name)).ToList(),
                // in the main text, whose fields Count counts as Word does; not with Track Changes on, where the old number
                // stays beside a new one: Word's own update knows how
                write: !OfficeHost.IsWps && range.StoryType == WdStoryType.wdMainTextStory && !document.TrackRevisions);
            foreach (var reference in references)
            {
                if (OfficeHost.IsWps ? AsText(document, reference) : ShowsNumber(document, reference)) continue;
                reference.Update();
                if (OfficeHost.IsWps) PlainReference(reference);
            }
        }
        finally
        {
            sequences.ForEach(item => ComObjects.Release(item.Field));
            references.ForEach(ComObjects.Release);
            ComObjects.Release(fields);
            ComObjects.Release(document);
        }
    }

    // Each number made what Word counts for it: with <write> the ones in Word equations written, the others updated by Word.
    // Word counts the last one written of each series itself: were it another number, Word updates them all.
    private static void PutRight(List<(Field Field, string Name, string? Number)> numbers, bool write)
    {
        var last = new Dictionary<string, (Field Field, string Number)>(StringComparer.OrdinalIgnoreCase);
        foreach (var (field, name, number) in numbers)
        {
            if (write && number is not null && Written(field, number)) last[name] = (field, number);
            else field.Update();
        }
        var right = true;
        foreach (var (field, number) in last.Values)
        {
            field.Update();
            right &= Shows(field, number);
        }
        if (!right) numbers.ForEach(item => item.Field.Update());
    }

    // A number inside a Word equation written as Word's update of its field leaves it (the same document, measured): the
    // update takes Word 14 to 80 ms, as it counts through the equations before it again, a write 1 ms. False for a field
    // elsewhere.
    private static bool Written(Field field, string number)
    {
        var result = field.Result;
        OMaths? maths = null;
        try
        {
            maths = result.OMaths;
            // (an empty result has no formatting the number could take)
            if (maths.Count == 0 || string.IsNullOrEmpty(result.Text)) return false;
            result.Text = number;
            return true;
        }
        catch (COMException)
        {
            // text the user has locked: left to Word's update
            return false;
        }
        finally
        {
            ComObjects.Release(maths);
            ComObjects.Release(result);
        }
    }

    private static readonly Regex SequenceName = new(@"^\s*SEQ\s+(?<name>""[^""]+""|[^\s\\]+)", RegexOptions.IgnoreCase);

    // the Word-equation series' restart TexType writes into a chapter break, after MathType's own fields
    private static readonly Regex SeriesReset = new(@"\\r\s+0\s+\\h", RegexOptions.IgnoreCase);

    private static readonly Regex OtherReference = new(@"^\s*REF\s+(?<name>[^\s\\]+)", RegexOptions.IgnoreCase);

    // A reference to an equation number: TexType's, MathType's (REF ZEqnNum...), or Word's own cross-reference whose
    // bookmark lies inside an equation (a collaborator's Insert Cross-reference to a Word equation's number).
    private static bool NumberReference(Document document, string code)
    {
        if (OwnReference.IsMatch(code)) return true;
        if (OtherReference.Match(code) is not { Success: true } reference) return false;
        var name = reference.Groups["name"].Value;
        if (name.StartsWith("ZEqnNum", StringComparison.OrdinalIgnoreCase)) return true;
        if (!name.StartsWith("_Ref", StringComparison.OrdinalIgnoreCase)) return false;
        Bookmarks? bookmarks = null;
        Bookmark? bookmark = null;
        Range? marked = null;
        OMaths? maths = null;
        try
        {
            bookmarks = document.Bookmarks;
            if (!bookmarks.Exists(name)) return false;
            object key = name;
            bookmark = bookmarks[ref key];
            marked = bookmark.Range;
            maths = marked.OMaths;
            return maths.Count > 0;
        }
        finally
        {
            ComObjects.Release(maths);
            ComObjects.Release(marked);
            ComObjects.Release(bookmark);
            ComObjects.Release(bookmarks);
        }
    }

    /// <summary>
    /// Whether every number of the main text shows what an update would give it: each SEQ field counted by Word's rules
    /// (<see cref="Count"/>) against what it shows, and each of TexType's references against the text of its bookmark. A
    /// field in any other form counts as not right.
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
                    if (Count(code.Text ?? string.Empty, counters) is not { } counted) return false;
                    if (!counted.Hidden && !Shows(field, counted.Text)) return false;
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

    /// <summary>
    /// A SEQ field counted by Word's rules (<c>\r n</c> restarts, <c>\c</c> repeats, <c>\h</c> hides, <c>\*</c> names the
    /// style: numbers, roman numerals or letters), <paramref name="counters"/> holding each series' count so far: what it
    /// shows, or that it is hidden; null for a field in any other form.
    /// </summary>
    private static (string Text, bool Hidden)? Count(string code, Dictionary<string, int> counters)
    {
        var match = Sequence.Match(code);
        if (!match.Success) return null;
        var name = match.Groups["name"].Value.Trim('"');
        counters.TryGetValue(name, out var value);
        var style = CounterStyle.Arabic;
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
                case "\\*" when parts.Length > 1 && parts[1].ToUpperInvariant() is "MERGEFORMAT" or "CHARFORMAT": break;
                case "\\*" when parts.Length > 1 && NumberPattern.StyleOf(parts[1]) is { } named: style = named; break;
                default: return null;
            }
        }
        value = restart ?? (repeat ? value : value + 1);
        counters[name] = value;
        return (NumberPattern.Written(value, style), hidden);
    }

    // Whether the field's result reads the number.
    private static bool Shows(Field field, string number)
    {
        var result = field.Result;
        try { return Plain(result.Text) == number; }
        finally { ComObjects.Release(result); }
    }

    // SEQ <name> followed by switches (each a backslash, its letter or *, and an optional argument)
    private static readonly Regex Sequence = new(
        @"^\s*SEQ\s+(?<name>""[^""]+""|[^\s\\]+)(?<switch>\s+\\(?:\*\s+\S+|[A-Za-z](?:\s+[^\s\\]+)?))*\s*$", RegexOptions.IgnoreCase);

    // Whether one of TexType's references to a Word equation's number shows it already (an update takes Word as long as a
    // number's). A reference whose number is gone does not: Word's update says so.
    private static bool ShowsNumber(Document document, Field field)
    {
        var code = field.Code;
        try
        {
            return OwnReference.Match(code.Text ?? string.Empty) is { Success: true } reference
                && ReferenceRight(document, field, reference.Groups["name"].Value, withoutBookmark: false);
        }
        finally
        {
            ComObjects.Release(code);
        }
    }

    private static bool ReferenceRight(Document document, Field field, string name, bool withoutBookmark = true)
    {
        Bookmarks? bookmarks = null;
        Bookmark? bookmark = null;
        Range? marked = null;
        Range? result = null;
        try
        {
            bookmarks = document.Bookmarks;
            if (!bookmarks.Exists(name)) return withoutBookmark;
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
