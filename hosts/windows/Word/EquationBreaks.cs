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
/// Placed: chapter 1 at the document's start; next chapter after every outline level 1 paragraph but the first
/// (equations before it are chapter 1 and continue into it); with a section format, next section after every level 2
/// paragraph but the first of its chapter (the same rule). A break someone else placed is kept.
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
    /// the Word-equation series it lacks; inside the caller's undo record. Returns how many breaks were placed.
    /// </summary>
    public static int Ensure(Document document, NumberFormat format, string series)
    {
        if (!DocumentNumbering.UsesChapter(format)) return 0;
        var missing = Missing(document, DocumentNumbering.UsesSection(format));
        if (missing.Count > 0)
        {
            EnsureStyle(document);
            // from the end backwards: earlier positions stay where they were read
            foreach (var (position, kind) in missing.OrderByDescending(item => item.Position))
                Insert(document, position, kind, series);
        }
        if (AddSeriesResets(document, series) > 0) Retarget(document, format);
        return missing.Count;
    }

    // After every break without a field of the Word-equation series (MathType's own break, or one made when the
    // document's Word equations counted in another series, such as Word's caption label in another language): the reset
    // ours have, restarting; Retarget then sets it as the format needs.
    private static int AddSeriesResets(Document document, string series)
    {
        var ends = new List<int>();
        var content = document.Content;
        var fields = content.Fields;
        try
        {
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                try
                {
                    if (field.Type != WdFieldType.wdFieldMacroButton || !(code.Text ?? string.Empty).Contains(Macro)) continue;
                    var paragraph = RangeQueries.ParagraphOf(code);
                    try
                    {
                        if (!DocumentNumbering.SeriesNames(paragraph).Contains(series)) ends.Add(code.End + 1);
                    }
                    finally
                    {
                        ComObjects.Release(paragraph);
                    }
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
            ComObjects.Release(content);
        }
        foreach (var end in ends.OrderByDescending(end => end))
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
        return ends.Count;
    }

    /// <summary>A chapter (or section) break of its own before the paragraph starting at <paramref name="start"/> (the user's).</summary>
    public static void InsertBefore(Document document, int start, bool chapter, string series)
    {
        EnsureStyle(document);
        Insert(document, start, chapter ? Kind.Chapter : Kind.Section, series);
    }

    /// <summary>
    /// Sets where the equation counters restart for <paramref name="format"/>, as MathType's format change does: at a
    /// chapter break when the format numbers by chapter, at a section break when it numbers by section (MTEqn \r and
    /// the Word-series \r 0); elsewhere they go on (\c). Nothing else of a break changes.
    /// </summary>
    public static void Retarget(Document document, NumberFormat format)
    {
        var content = document.Content;
        var fields = content.Fields;
        try
        {
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                try
                {
                    var text = code.Text ?? string.Empty;
                    if (field.Type != WdFieldType.wdFieldMacroButton || !text.Contains(Macro)) continue;
                    var restart = text.Contains("MTChap") ? DocumentNumbering.UsesChapter(format) : DocumentNumbering.UsesSection(format);
                    RetargetParagraph(code, restart);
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
            ComObjects.Release(content);
        }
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

    private static List<(int Position, Kind Kind)> Missing(Document document, bool sections)
    {
        var breaks = BreakParagraphs(document);
        var missing = new List<(int, Kind)>();
        var paragraphs = new List<(int Start, int End, WdOutlineLevel Level)>();
        var all = document.Paragraphs;
        try
        {
            foreach (Paragraph paragraph in all)
            {
                var range = paragraph.Range;
                try { paragraphs.Add((range.Start, range.End, paragraph.OutlineLevel)); }
                finally
                {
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

    // The starts of the paragraphs that hold a break (MathType's or ours).
    private static HashSet<int> BreakParagraphs(Document document)
    {
        var starts = new HashSet<int>();
        var content = document.Content;
        var fields = content.Fields;
        try
        {
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                try
                {
                    if (field.Type != WdFieldType.wdFieldMacroButton || !(code.Text ?? string.Empty).Contains(Macro)) continue;
                    var paragraph = RangeQueries.ParagraphOf(code);
                    try { starts.Add(paragraph.Start); }
                    finally { ComObjects.Release(paragraph); }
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
            ComObjects.Release(content);
        }
        return starts;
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
