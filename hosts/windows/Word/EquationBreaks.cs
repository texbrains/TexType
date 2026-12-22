using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using static TexType.Word.FieldRuns;

namespace TexType.Word;

/// <summary>
/// The hidden chapter and section breaks the equation numbers count from, in MathType's own form (its "Insert Next
/// Chapter" / "Insert Next Section", WordCmds.dot MTSecNum), so that MathType and plain Word count with them too. Each
/// is a paragraph of its own in the character style MTEquationSection (hidden, red, as MathType makes it):
/// <code>
/// {MACROBUTTON MTEditEquationSection2 Equation Chapter 1 Section 1 {SEQ MTEqn \r \h}{SEQ MTSec \r 1 \h}{SEQ MTChap \r 1 \h}}
/// {MACROBUTTON MTEditEquationSection2 Equation Chapter (Next) Section 1 {SEQ MTEqn \r \h}{SEQ MTSec \r 1 \h}{SEQ MTChap \h}}
/// {MACROBUTTON MTEditEquationSection2 Equation Section (Next) {SEQ MTEqn \r \h}{SEQ MTSec \h}}
/// </code>
/// followed by <c>{SEQ series \r 0 \h}</c>, which restarts the Word-equation series where MathType's counter restarts.
/// Placed for a format that numbers by chapter: chapter 1 at the document's start; next chapter after every outline
/// level 1 paragraph but the first (equations before it are chapter 1 and continue into it); when it numbers by section
/// too, next section after every level 2 paragraph but the first of its chapter (the same rule). A format by section
/// alone (MathType's own default, <c>(#S1.#E1)</c>) counts the breaks the user places: only the one at the document's
/// start is added, when there is none at all. A break someone else placed is kept.
/// </summary>
internal static class EquationBreaks
{
    private const string Style = "MTEquationSection";
    private const string Macro = "MTEditEquationSection";

    private enum Kind
    {
        Start,
        Chapter,
        Section,
    }

    /// <summary>
    /// Places the breaks <paramref name="format"/> needs that are missing, and gives a break MathType placed the reset of
    /// the Word-equation series it lacks; inside the caller's undo record. Returns where the first change was made (the
    /// numbers from there to the end may change), or null when nothing changed.
    /// </summary>
    public static int? Ensure(Document document, NumberPattern format, string series)
    {
        var (chapters, sections) = (format.Uses(Counter.Chapter), format.Uses(Counter.Section));
        if (!chapters && !sections) return null;
        var breaks = Breaks(document, series);
        List<(int Position, Kind Kind)> missing = !chapters ? breaks.Count == 0 ? [(0, Kind.Start)] : []
            : FieldSearch.Usable(document)
            ? Missing(breaks.Select(found => found.Start).ToHashSet(),
                FieldSearch.Headings(document, WdOutlineLevel.wdOutlineLevel1).Select(h => (h.Start, h.End, h.Before, Chapter: true))
                    .Concat(sections
                        ? FieldSearch.Headings(document, WdOutlineLevel.wdOutlineLevel2).Select(h => (h.Start, h.End, h.Before, Chapter: false))
                        : [])
                    .OrderBy(h => h.Start).ToList())
            : Missing(document, breaks, sections);
        // After every break without a field of the Word-equation series (MathType's own break, or one made when the
        // document's Word equations counted in another series, such as Word's caption label in another language): the
        // reset ours have, restarting; Retarget then sets it as the format needs.
        var resets = breaks.Where(found => !found.HasSeries).Select(found => found.AfterMacro).ToList();
        if (missing.Count > 0) EnsureStyle(document);
        // everything from the end backwards: earlier positions stay where they were read
        var inserts = missing.Select(item => (item.Position, Write: (Action)(() => Insert(document, item.Position, item.Kind, series))))
            .Concat(resets.Select(end => (Position: end, Write: (Action)(() => AddSeriesReset(document, end, series)))));
        var ordered = inserts.OrderByDescending(insert => insert.Position).ToList();
        foreach (var insert in ordered) insert.Write();
        if (resets.Count > 0)
        {
            Retarget(document, format);
            return 0;
        }
        return ordered.Count > 0 ? ordered[ordered.Count - 1].Position : null;
    }

    private static void AddSeriesReset(Document document, int end, string series)
    {
        var at = document.Range(end, end);
        try
        {
            using (var pending = XmlImport.ReplaceRange(at, EquationXml.SingleParagraphPackage(SeriesReset(series))))
                XmlImport.Finish(at, pending);
        }
        finally
        {
            ComObjects.Release(at);
        }
    }

    // A paragraph holding a break (MathType's or ours): where it starts, where MathType's field in it ends, and whether a
    // field of the Word-equation series is in it.

    private static List<(int Start, int AfterMacro, bool HasSeries)> Breaks(Document document, string series)
    {
        var found = new List<(int Start, int AfterMacro, bool HasSeries)>();
        EachBreak(document, code =>
        {
            var paragraph = RangeQueries.ParagraphOf(code);
            try { found.Add((paragraph.Start, code.End + 1, DocumentNumbering.SeriesNames(paragraph).Contains(series))); }
            finally { ComObjects.Release(paragraph); }
        });
        return found;
    }

    /// <summary>The Word-equation series the first break that restarts one restarts, or null.</summary>
    public static string? Series(Document document)
    {
        if (!FieldSearch.Usable(document))
        {
            string? found = null;
            EachBreak(document, code =>
            {
                if (found is not null) return;
                var paragraph = RangeQueries.ParagraphOf(code);
                try { found = DocumentNumbering.SeriesNames(paragraph).FirstOrDefault(); }
                finally { ComObjects.Release(paragraph); }
            });
            return found;
        }
        // Word: break by break with Find, up to the first that restarts one (usually the first)
        var content = document.Content;
        try
        {
            var from = content.Start;
            while (FieldSearch.Next(content, from, content.End, Macro) is { } paragraph)
            {
                try
                {
                    if (DocumentNumbering.SeriesNames(paragraph).FirstOrDefault() is { } series) return series;
                    from = paragraph.End;
                }
                finally
                {
                    ComObjects.Release(paragraph);
                }
            }
            return null;
        }
        finally
        {
            ComObjects.Release(content);
        }
    }

    // The code of every break's MACROBUTTON in the main text, in order. In Word the paragraphs whose field codes name the
    // macro, found with Find (a thesis: 8 breaks among 1,585 fields in 0.17 s out of process, measured); in WPS one pass
    // over the fields, a code read only for a MACROBUTTON (reading every code made the pass take most of an update).
    private static void EachBreak(Document document, Action<Range> visit)
    {
        var content = document.Content;
        try
        {
            if (FieldSearch.Usable(document))
            {
                foreach (var paragraph in FieldSearch.ParagraphsWith(content, content.Start, content.End, Macro))
                {
                    var fields = FieldSearch.Local(paragraph);
                    try
                    {
                        foreach (Field field in fields)
                            VisitBreak(field, visit);
                    }
                    finally
                    {
                        ComObjects.Release(fields);
                        ComObjects.Release(paragraph);
                    }
                }
                return;
            }
            var all = content.Fields;
            try
            {
                foreach (Field field in all)
                    VisitBreak(field, visit);
            }
            finally
            {
                ComObjects.Release(all);
            }
        }
        finally
        {
            ComObjects.Release(content);
        }
    }

    private static void VisitBreak(Field field, Action<Range> visit)
    {
        Range? code = null;
        try
        {
            if (field.Type != WdFieldType.wdFieldMacroButton) return;
            code = field.Code;
            if ((code.Text ?? string.Empty).Contains(Macro)) visit(code);
        }
        finally
        {
            ComObjects.Release(code);
            ComObjects.Release(field);
        }
    }

    /// <summary>
    /// A numbered equation at the end of a paragraph that breaks follow (a heading's break is the paragraph after it) goes
    /// after the breaks: the start of the paragraph after them. Written before them, it would push the heading's break
    /// away from the heading, a second break would be placed and the first would count as a chapter of its own. Unchanged
    /// when no paragraph follows the breaks.
    /// </summary>
    public static void SkipFollowing(Range caret)
    {
        var paragraph = RangeQueries.ParagraphOf(caret);
        var probe = caret.Duplicate;
        try
        {
            if (caret.Start != paragraph.End - 1) return;
            var storyLength = paragraph.StoryLength;
            var position = paragraph.End;
            while (position < storyLength)
            {
                probe.SetRange(position, position);
                var next = RangeQueries.ParagraphOf(probe);
                try
                {
                    if (!IsBreak(next)) break;
                    position = next.End;
                }
                finally
                {
                    ComObjects.Release(next);
                }
            }
            if (position > paragraph.End && position < storyLength) caret.SetRange(position, position);
        }
        finally
        {
            ComObjects.Release(probe);
            ComObjects.Release(paragraph);
        }
    }

    // Whether the paragraph holds a break (a paragraph has few fields: listed in both hosts).
    private static bool IsBreak(Range paragraph)
    {
        var found = false;
        var fields = paragraph.Fields;
        try
        {
            foreach (Field field in fields)
                VisitBreak(field, _ => found = true);
        }
        finally
        {
            ComObjects.Release(fields);
        }
        return found;
    }

    /// <summary>A chapter (or section) break of its own before the paragraph starting at <paramref name="start"/> (the user's).</summary>
    public static void InsertBefore(Document document, int start, bool chapter, string series)
    {
        EnsureStyle(document);
        Insert(document, start, chapter ? Kind.Chapter : Kind.Section, series);
    }

    /// <summary>
    /// Sets where the equation counters restart for <paramref name="format"/>: at a chapter break when the format numbers
    /// by chapter or section (a chapter begins with section 1), at a section break when it numbers by section (MTEqn \r
    /// and the Word-series \r 0); elsewhere they go on (\c). Nothing else of a break changes.
    /// </summary>
    public static void Retarget(Document document, NumberPattern format)
    {
        var sections = format.Uses(Counter.Section);
        var chapters = sections || format.Uses(Counter.Chapter);
        EachBreak(document, code => RetargetParagraph(code, (code.Text ?? string.Empty).Contains("MTChap") ? chapters : sections));
    }

    // The break's MTEqn field and the Word-series field after it: restarting (\r) or going on (\c).
    private static void RetargetParagraph(Range breakCode, bool restart)
    {
        var paragraph = RangeQueries.ParagraphOf(breakCode);
        var fields = paragraph.Fields;
        try
        {
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                try
                {
                    var match = System.Text.RegularExpressions.Regex.Match(code.Text ?? string.Empty, @"^\s*SEQ\s+(""[^""]+""|\S+)\s");
                    if (!match.Success || match.Groups[1].Value is "MTSec" or "MTChap") continue;
                    var name = match.Groups[1].Value;
                    var wanted = name == "MTEqn"
                        ? (restart ? @" SEQ MTEqn \r \h \* MERGEFORMAT " : @" SEQ MTEqn \c \h \* MERGEFORMAT ")
                        : (restart ? $@" SEQ {name} \r 0 \h \* MERGEFORMAT " : $@" SEQ {name} \c \h \* MERGEFORMAT ");
                    if (code.Text != wanted) code.Text = wanted;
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

    // The same rules as below over the headings Find gave (Word): each heading's start, end, the start of the paragraph
    // before it, and whether it is a chapter (outline level 1) or a section (level 2) heading; in order.
    private static List<(int Position, Kind Kind)> Missing(HashSet<int> breaks, List<(int Start, int End, int Before, bool Chapter)> headings)
    {
        var missing = new List<(int, Kind)>();
        var firstChapter = headings.FindIndex(h => h.Chapter);
        var firstChapterStart = firstChapter < 0 ? int.MaxValue : headings[firstChapter].Start;
        if (!breaks.Any(start => start <= firstChapterStart)) missing.Add((0, Kind.Start));
        var used = new HashSet<int>();
        bool HasBreak((int Start, int End, int Before, bool Chapter) heading)
        {
            // the paragraph after the heading starts at its end
            foreach (var near in new[] { heading.End, heading.Start, heading.Before })
            {
                if (!breaks.Contains(near) || !used.Add(near)) continue;
                return true;
            }
            return false;
        }
        var sectionSeen = false;
        for (var index = 0; index < headings.Count; index++)
        {
            var heading = headings[index];
            if (heading.Chapter)
            {
                sectionSeen = false;
                if (index == firstChapter) used.Add(heading.Start);
                else if (!HasBreak(heading)) missing.Add((heading.End, Kind.Chapter));
            }
            else
            {
                if (sectionSeen && !HasBreak(heading)) missing.Add((heading.End, Kind.Section));
                sectionSeen = true;
            }
        }
        return missing;
    }

    private static List<(int Position, Kind Kind)> Missing(Document document, List<(int Start, int AfterMacro, bool HasSeries)> found, bool sections)
    {
        var breaks = found.Select(item => item.Start).ToHashSet();
        var missing = new List<(int, Kind)>();
        var paragraphs = new List<(int Start, int End, WdOutlineLevel Level)>();
        var all = document.Paragraphs;
        try
        {
            foreach (Paragraph paragraph in all)
            {
                var range = paragraph.Range;
                // the paragraph format's outline level: Paragraph.OutlineLevel took 15 to 20 ms a paragraph (Word 16, measured)
                var format = paragraph.Format;
                try { paragraphs.Add((range.Start, range.End, format.OutlineLevel)); }
                finally
                {
                    ComObjects.Release(format);
                    ComObjects.Release(range);
                    ComObjects.Release(paragraph);
                }
            }
        }
        finally
        {
            ComObjects.Release(all);
        }
        var firstChapter = paragraphs.FindIndex(p => p.Level == WdOutlineLevel.wdOutlineLevel1);
        var firstChapterStart = firstChapter < 0 ? int.MaxValue : paragraphs[firstChapter].Start;
        // a break in the first heading's paragraph or before it starts chapter 1
        if (!breaks.Any(start => start <= firstChapterStart)) missing.Add((0, Kind.Start));
        // A heading's break may be in the paragraph after it (TexType's place), in the heading's own paragraph (MathType's
        // Insert Next Chapter at the caret) or in the paragraph before it (the user's break command on the heading). Each
        // break counts for one heading only: an empty chapter's break after its heading is not the next one's.
        var used = new HashSet<int>();
        bool HasBreak(int index)
        {
            foreach (var near in new[] { index + 1, index, index - 1 })
            {
                if (near < 0 || near >= paragraphs.Count || !breaks.Contains(paragraphs[near].Start)
                    || !used.Add(paragraphs[near].Start)) continue;
                return true;
            }
            return false;
        }
        var sectionSeen = false;
        for (var index = 0; index < paragraphs.Count; index++)
        {
            var (_, end, level) = paragraphs[index];
            if (level == WdOutlineLevel.wdOutlineLevel1)
            {
                sectionSeen = false;
                if (index == firstChapter) used.Add(paragraphs[index].Start);
                else if (!HasBreak(index)) missing.Add((end, Kind.Chapter));
            }
            else if (level == WdOutlineLevel.wdOutlineLevel2 && sections)
            {
                if (sectionSeen && !HasBreak(index)) missing.Add((end, Kind.Section));
                sectionSeen = true;
            }
        }
        return missing;
    }

    // MathType's ValidateSectionStyle: a character style on Default Paragraph Font, red, hidden.
    private static void EnsureStyle(Document document)
    {
        var styles = document.Styles;
        Style? style = null;
        try
        {
            object name = Style;
            try
            {
                style = styles[ref name];
                return;
            }
            catch (COMException)
            {
                // the document has none yet
            }
            object type = WdStyleType.wdStyleTypeCharacter;
            style = styles.Add(Style, ref type);
            object baseStyle = WdBuiltinStyle.wdStyleDefaultParagraphFont;
            style.set_BaseStyle(ref baseStyle);
            var font = style.Font;
            try
            {
                font.ColorIndex = WdColorIndex.wdRed;
                font.Hidden = -1;
            }
            finally
            {
                ComObjects.Release(font);
            }
        }
        finally
        {
            ComObjects.Release(style);
            ComObjects.Release(styles);
        }
    }

    // A break paragraph before the paragraph starting at <position> (at the story's end: after the last paragraph).
    private static void Insert(Document document, int position, Kind kind, string series)
    {
        var content = document.Content;
        int start;
        try
        {
            if (position >= content.End)
            {
                content.InsertParagraphAfter();
                start = content.End - 1;
            }
            else
            {
                var at = document.Range(position, position);
                try { at.InsertParagraphBefore(); }
                finally { ComObjects.Release(at); }
                start = position;
            }
        }
        finally
        {
            ComObjects.Release(content);
        }
        var empty = document.Range(start, start);
        try
        {
            var paragraph = RangeQueries.ParagraphOf(empty);
            try
            {
                object normal = WdBuiltinStyle.wdStyleNormal;
                paragraph.set_Style(ref normal);
            }
            finally
            {
                ComObjects.Release(paragraph);
            }
            using (var pending = XmlImport.ReplaceRange(empty, EquationXml.SingleParagraphPackage(Fields(kind, series))))
                XmlImport.Finish(empty, pending);
            var written = RangeQueries.ParagraphOf(empty);
            try
            {
                object style = Style;
                written.set_Style(ref style);
            }
            finally
            {
                ComObjects.Release(written);
            }
        }
        finally
        {
            ComObjects.Release(empty);
        }
    }

    private static XElement[] Fields(Kind kind, string series)
    {
        var (label, section, chapter) = kind switch
        {
            Kind.Start => ("Equation Chapter 1 Section 1", @" SEQ MTSec \r 1 \h \* MERGEFORMAT ", @" SEQ MTChap \r 1 \h \* MERGEFORMAT "),
            Kind.Chapter => ("Equation Chapter (Next) Section 1", @" SEQ MTSec \r 1 \h \* MERGEFORMAT ", @" SEQ MTChap \h \* MERGEFORMAT "),
            _ => ("Equation Section (Next)", @" SEQ MTSec \h \* MERGEFORMAT ", (string?)null),
        };
        var runs = new List<XElement>();
        runs.Add(FieldChar("begin"));
        runs.Add(Instruction(" MACROBUTTON MTEditEquationSection2 "));
        runs.Add(Instruction(label));
        runs.AddRange(HiddenField(@" SEQ MTEqn \r \h \* MERGEFORMAT "));
        runs.AddRange(HiddenField(section));
        if (chapter is not null) runs.AddRange(HiddenField(chapter));
        runs.Add(FieldChar("separate"));
        runs.Add(FieldChar("end"));
        runs.AddRange(SeriesReset(series));
        return runs.ToArray();
    }

    private static XElement[] SeriesReset(string series)
    {
        var token = series.Any(char.IsWhiteSpace) ? $"\"{series}\"" : series;
        return [FieldChar("begin"), Instruction($@" SEQ {token} \r 0 \h \* MERGEFORMAT "), FieldChar("end")];
    }

    private static IEnumerable<XElement> HiddenField(string code) =>
        [FieldChar("begin"), Instruction(code), FieldChar("separate"), FieldChar("end")];
}
