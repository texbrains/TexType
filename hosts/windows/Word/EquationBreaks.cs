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
/// Which breaks a document needs, and where: <see cref="BreakPlaces"/>. A break someone else placed is kept. The appendix
/// begins with a break to chapter 1 that carries its mark (<see cref="NumberFormats"/>).
/// </summary>
internal static class EquationBreaks
{
    private const string Style = "MTEquationSection";
    private const string Macro = "MTEditEquationSection";

    // A break of the document, where MathType's field in it ends, and whether a field of the Word-equation series is in it.
    private sealed record Placed(Break Break, int AfterMacro, bool HasSeries);

    /// <summary>
    /// Places the breaks the document's formats need that are missing (<paramref name="fallback"/>: the main text's when the
    /// document has none), and gives a break MathType placed the reset of the Word-equation series it lacks; inside the
    /// caller's undo record. A break that text typed under its heading has pushed down is put back under the heading when
    /// a number stands between them (it would count in the chapter before). Returns where the first change was made (the
    /// numbers from there to the end may change), or null when nothing changed.
    /// </summary>
    public static int? Ensure(Document document, NumberPattern fallback, string series)
    {
        var formats = NumberFormats.Of(document, fallback);
        var parts = formats.AppendixStart is null ? new[] { formats.Main } : [formats.Main, formats.Appendix];
        if (parts.Length == 1 && !formats.Main.Uses(Counter.Chapter) && !formats.Main.Uses(Counter.Section)) return null;
        var placed = Placings(document, series);
        var headings = parts.Any(format => format.Uses(Counter.Chapter)) ? Headings(document, parts.Any(format => format.Uses(Counter.Section))) : [];
        var changes = new List<(int Position, Action<int> Write)>();
        foreach (var place in BreakPlaces.Missing(placed.Select(item => item.Break).ToList(), headings, formats))
        {
            if (place.Astray is { } astray)
            {
                if (!Numbered(document, place.Position, astray.Start)) continue;
                changes.Add((astray.Start, at => Remove(document, at)));
            }
            changes.Add((place.Position, at => Insert(document, at, place.Kind, series)));
        }
        if (changes.Count > 0) EnsureStyle(document);
        // After every break without a field of the Word-equation series (MathType's own break, or one made when the
        // document's Word equations counted in another series, such as Word's caption label in another language): the
        // reset ours have, restarting; Retarget then sets it as the format needs.
        var resets = placed.Where(item => !item.HasSeries).ToList();
        changes.AddRange(resets.Select(item => (item.AfterMacro, (Action<int>)(at => AddSeriesReset(document, at, series)))));
        Write(document, changes);
        if (resets.Count > 0)
        {
            Retarget(document, fallback);
            return 0;
        }
        return changes.Count > 0 ? changes.Min(change => change.Position) : null;
    }

    // Each change at its place, from the end backwards: earlier places stay where they were read, except in WPS, which
    // counts the document's numbers again when a break goes or comes and writes their results also before it (12.1.0.28022,
    // measured: one character more in the first break). A range moves with that. (There is none at the document's end,
    // whose change comes first.)
    private static void Write(Document document, List<(int Position, Action<int> Write)> changes)
    {
        var content = document.Content;
        var end = content.End;
        ComObjects.Release(content);
        var places = changes.OrderByDescending(change => change.Position)
            .Select(change => (change.Position, At: change.Position < end ? document.Range(change.Position, change.Position) : null, change.Write)).ToList();
        try { places.ForEach(place => place.Write(place.At?.Start ?? place.Position)); }
        finally { places.ForEach(place => ComObjects.Release(place.At)); }
    }

    // Whether an equation's number (its fields that show) stands between the two places.
    private static bool Numbered(Document document, int start, int end)
    {
        var between = document.Range(start, end);
        var fields = between.Fields;
        var found = false;
        try
        {
            foreach (Field field in fields)
            {
                Range? code = null;
                try
                {
                    if (found || field.Type != WdFieldType.wdFieldSequence) continue;
                    code = field.Code;
                    found = !(code.Text ?? string.Empty).Contains(@"\h");
                }
                finally
                {
                    ComObjects.Release(code);
                    ComObjects.Release(field);
                }
            }
            return found;
        }
        finally
        {
            ComObjects.Release(fields);
            ComObjects.Release(between);
        }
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

    private static List<Placed> Placings(Document document, string series)
    {
        var found = new List<Placed>();
        EachBreak(document, code =>
        {
            var paragraph = RangeQueries.ParagraphOf(code);
            try
            {
                found.Add(new Placed(new Break(paragraph.Start, paragraph.End, CountsChapter(code)), code.End + 1,
                    DocumentNumbering.SeriesNames(paragraph).Contains(series)));
            }
            finally
            {
                ComObjects.Release(paragraph);
            }
        });
        return found;
    }

    // Whether the break counts a chapter (else a section), from its MACROBUTTON's code.
    private static bool CountsChapter(Range code) => (code.Text ?? string.Empty).Contains("MTChap");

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

    // The code of every break's MACROBUTTON in the main text, in order: of the paragraphs whose field codes name the macro,
    // found with Find, or in a document that is not searched (FieldSearch.Usable) in one pass over the fields, a code read
    // only for a MACROBUTTON (reading every code made the pass take most of an update).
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
    /// Moves the <paramref name="caret"/> of a new formula out of the breaks' way. In a break's own paragraph it goes after
    /// it: while hidden text is not shown, Word puts a caret at the start of the text after a break before the break (Word
    /// 16, measured), and a formula there would count in the chapter before. A <paramref name="display"/> equation at the end
    /// of a paragraph that breaks follow (a heading's break is the paragraph after it) goes after them, not between the
    /// heading and its break.
    /// </summary>
    public static void SkipBreaks(Range caret, bool display)
    {
        var paragraph = RangeQueries.ParagraphOf(caret);
        try
        {
            var inBreak = Blank(paragraph) && IsBreak(paragraph);
            if (!inBreak && !(display && caret.Start == paragraph.End - 1)) return;
            var position = AfterBreaks(paragraph);
            if ((inBreak || position > paragraph.End) && position < paragraph.StoryLength) caret.SetRange(position, position);
        }
        finally
        {
            ComObjects.Release(paragraph);
        }
    }

    // Whether the paragraph shows nothing (U+0001 is an embedded object).
    private static bool Blank(Range paragraph) =>
        (paragraph.Text ?? string.Empty).All(c => c != '\u0001' && (char.IsControl(c) || char.IsWhiteSpace(c)));

    // The end of the breaks that follow <paragraph>: its own end when none does.
    private static int AfterBreaks(Range paragraph)
    {
        var probe = paragraph.Duplicate;
        try
        {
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
            return position;
        }
        finally
        {
            ComObjects.Release(probe);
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
        Insert(document, start, chapter ? BreakKind.Chapter : BreakKind.Section, series);
    }

    /// <summary>
    /// Where the appendix's break goes to begin the appendix at <paramref name="paragraph"/>: before it, or after the break
    /// it has as a heading (in it or right after it), which would count one chapter more.
    /// </summary>
    public static int AppendixPlace(Range paragraph)
    {
        var after = AfterBreaks(paragraph);
        return after > paragraph.End || IsBreak(paragraph) ? after : paragraph.Start;
    }

    /// <summary>
    /// The appendix's break, before the paragraph starting at <paramref name="start"/>, with the format the user
    /// <paramref name="chose"/> for the appendix (null: it follows the main text's).
    /// </summary>
    public static void BeginAppendix(Document document, int start, NumberPattern? chosen, string series)
    {
        EnsureStyle(document);
        Insert(document, start, BreakKind.Appendix, series, chosen);
    }

    /// <summary>The end of the break <paramref name="place"/> is in.</summary>
    public static int EndOf(Document document, int place)
    {
        var at = document.Range(place, place);
        Range? paragraph = null;
        try
        {
            paragraph = RangeQueries.ParagraphOf(at);
            return paragraph.End;
        }
        finally
        {
            ComObjects.Release(paragraph);
            ComObjects.Release(at);
        }
    }

    /// <summary>
    /// The break <paramref name="place"/> is in taken out with its paragraph; its fields alone when the user has typed text
    /// into the paragraph or joined it with one of text.
    /// </summary>
    public static void Remove(Document document, int place)
    {
        var at = document.Range(place, place);
        var tracking = document.TrackRevisions;
        Range? paragraph = null;
        Fields? fields = null;
        try
        {
            paragraph = RangeQueries.ParagraphOf(at);
            // (the break is no text of the user's: gone for good, not a tracked deletion that still counts)
            if (tracking) document.TrackRevisions = false;
            if (Blank(paragraph))
            {
                using (RangeQueries.WithHidden(paragraph)) paragraph.Delete();
                return;
            }
            fields = paragraph.Fields;
            // from the last: a break's fields are MathType's with three in it, the series' reset and the appendix's mark
            for (var index = fields.Count; index >= 1; index--)
            {
                var field = fields[index];
                Range? code = null;
                try
                {
                    code = field.Code;
                    var text = code.Text ?? string.Empty;
                    if (text.Contains(Macro) || text.Contains(Product.AppendixMark) || IsSeriesReset(text)) field.Delete();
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
            if (tracking) document.TrackRevisions = true;
            ComObjects.Release(fields);
            ComObjects.Release(paragraph);
            ComObjects.Release(at);
        }
    }

    // The Word-equation series' field after MathType's in a break: hidden, restarting or going on.
    private static bool IsSeriesReset(string code) =>
        SequenceName(code) is { } name && name is not ("MTEqn" or "MTSec" or "MTChap") && code.Contains(@"\h");

    private static string? SequenceName(string code)
    {
        var match = System.Text.RegularExpressions.Regex.Match(code, @"^\s*SEQ\s+(""[^""]+""|\S+)\s");
        return match.Success ? match.Groups[1].Value : null;
    }

    /// <summary>
    /// Sets where the equation counters restart for the document's formats (<paramref name="fallback"/>: the main text's
    /// when it has none): at a chapter break when the format there numbers by chapter or section (a chapter begins with
    /// section 1), at a section break when it numbers by section, at the appendix's always (MTEqn \r and the Word-series
    /// \r 0); elsewhere they go on (\c). Nothing else of a break changes.
    /// </summary>
    public static void Retarget(Document document, NumberPattern fallback)
    {
        var formats = NumberFormats.Of(document, fallback);
        EachBreak(document, code =>
        {
            var paragraph = RangeQueries.ParagraphOf(code);
            try
            {
                var format = formats.At(code);
                RetargetParagraph(paragraph, restart: paragraph.Start <= formats.AppendixStart && formats.AppendixStart < paragraph.End
                    || format.Uses(Counter.Section) || CountsChapter(code) && format.Uses(Counter.Chapter));
            }
            finally
            {
                ComObjects.Release(paragraph);
            }
        });
    }

    // The break's MTEqn field and the Word-series field after it: restarting (\r) or going on (\c).
    private static void RetargetParagraph(Range paragraph, bool restart)
    {
        var fields = paragraph.Fields;
        try
        {
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                try
                {
                    if (SequenceName(code.Text ?? string.Empty) is not { } name || name is "MTSec" or "MTChap") continue;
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
        }
    }

    // The document's chapter headings, and with <sections> the section headings too, in order.
    private static List<Heading> Headings(Document document, bool sections) =>
        FieldSearch.Headings(document, sections ? WdOutlineLevel.wdOutlineLevel2 : WdOutlineLevel.wdOutlineLevel1)
            .Select(heading => new Heading(heading.Start, heading.End, heading.Before, heading.Level == WdOutlineLevel.wdOutlineLevel1)).ToList();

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

    // A break paragraph before the paragraph starting at <position> (at the story's end: after the last paragraph); the
    // appendix's with its mark.
    private static void Insert(Document document, int position, BreakKind kind, string series, NumberPattern? chosen = null)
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
            var fields = Fields(kind, series).Concat(kind == BreakKind.Appendix ? HiddenMark(chosen) : []);
            using (var pending = XmlImport.ReplaceRange(empty, EquationXml.SingleParagraphPackage(fields.ToArray())))
                XmlImport.Finish(empty, pending);
            var written = RangeQueries.ParagraphOf(empty);
            try
            {
                object style = Style;
                written.set_Style(ref style);
                if (kind == BreakKind.Appendix) NumberFormats.SetBookmark(document, written);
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

    private static XElement[] Fields(BreakKind kind, string series)
    {
        var (label, section, chapter) = kind switch
        {
            BreakKind.Chapter => ("Equation Chapter (Next) Section 1", @" SEQ MTSec \r 1 \h \* MERGEFORMAT ", @" SEQ MTChap \h \* MERGEFORMAT "),
            BreakKind.Section => ("Equation Section (Next)", @" SEQ MTSec \h \* MERGEFORMAT ", (string?)null),
            _ => ("Equation Chapter 1 Section 1", @" SEQ MTSec \r 1 \h \* MERGEFORMAT ", @" SEQ MTChap \r 1 \h \* MERGEFORMAT "),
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

    private static XElement[] HiddenMark(NumberPattern? chosen) =>
        [FieldChar("begin"), Instruction(NumberFormats.MarkCode(chosen)), FieldChar("end")];

    private static XElement[] SeriesReset(string series)
    {
        var token = series.Any(char.IsWhiteSpace) ? $"\"{series}\"" : series;
        return [FieldChar("begin"), Instruction($@" SEQ {token} \r 0 \h \* MERGEFORMAT "), FieldChar("end")];
    }

    private static IEnumerable<XElement> HiddenField(string code) =>
        [FieldChar("begin"), Instruction(code), FieldChar("separate"), FieldChar("end")];
}
