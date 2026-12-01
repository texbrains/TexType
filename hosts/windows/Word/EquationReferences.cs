using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using static TexType.Word.FieldRuns;

namespace TexType.Word;

/// <summary>A numbered equation a reference can point at: its number as shown, what it looks like, where it is.</summary>
internal sealed class ReferenceTarget(FoundEquation equation, string number, string preview) : IDisposable
{
    public FoundEquation Equation { get; } = equation;
    public string Number { get; } = number;
    public string Preview { get; } = preview;
    public void Dispose() => Equation.Dispose();
}

/// <summary>
/// References to equation numbers, in the forms Word and MathType use themselves, so that F9, printing and MathType's
/// update keep them right without TexType:
/// <list type="bullet">
/// <item>a Word equation's number gets a bookmark (the product's prefix) over its fields, and the reference is
/// <c>({REF bookmark \h \* CHARFORMAT})</c>, plain text in the reference's own formatting: Ctrl+click goes to the
/// equation;</item>
/// <item>a MathType number gets MathType's own bookmark <c>ZEqnNum</c> + six digits over "(...)" (MathType's MTMarkRef),
/// and the reference is MathType's <c>{GOTOBUTTON ZEqnNum… {REF ZEqnNum… \* CHARFORMAT \!}}</c>.</item>
/// </list>
/// An existing bookmark on the number is used again.
/// </summary>
internal static class EquationReferences
{
    private static readonly Random Names = new();

    /// <summary>Every numbered display equation of the document, in order.</summary>
    public static List<ReferenceTarget> Targets(Document document)
    {
        var found = DocumentEquations.NumberedCandidates(document);
        var targets = new List<ReferenceTarget>();
        foreach (var equation in found)
        {
            var number = equation.Format == EquationFormat.WordEquation ? WordNumber(equation.Range) : MathTypeNumber(equation.Range);
            if (number is null)
            {
                equation.Dispose();
                continue;
            }
            var preview = equation.Format == EquationFormat.WordEquation
                ? Clean((equation.Range.Text ?? string.Empty).Split('#')[0])
                : Texts.MathTypeFormat;
            targets.Add(new ReferenceTarget(equation, number, preview));
        }
        return targets;
    }

    /// <summary>The reference to <paramref name="target"/> at <paramref name="caret"/>, inside the caller's undo record.</summary>
    public static void Insert(Document document, ReferenceTarget target, Range caret)
    {
        var mathType = target.Equation.Format == EquationFormat.MathType;
        var (start, end) = mathType ? MathTypeNumberSpan(target.Equation.Range) : WordNumberSpan(target.Equation.Range);
        var bookmark = Bookmark(document, start, end, mathType ? "ZEqnNum" : Product.WordBookmarkPrefix, mathType ? 6 : 8);
        var runs = mathType
            ? Field($" GOTOBUTTON {bookmark} ", Field($@" REF {bookmark} \* CHARFORMAT \! ", target.Number))
            : WordReference(bookmark, target.Number.Trim('(', ')'));
        var at = caret.Duplicate;
        var startAt = at.Start;
        try
        {
            using (var pending = XmlImport.ReplaceRange(at, EquationXml.SingleParagraphPackage(runs.ToArray())))
                XmlImport.Finish(at, pending);
            UpdateParagraphAt(at, startAt);
        }
        finally
        {
            ComObjects.Release(at);
        }
    }

    // The fields of the paragraph a reference was just written into, at <start>.
    private static void UpdateParagraphAt(Range story, int start)
    {
        var written = RangeQueries.At(story, start, start + 1);
        var paragraph = RangeQueries.ParagraphOf(written);
        try { NumberUpdate.Fields(paragraph); }
        finally
        {
            ComObjects.Release(paragraph);
            ComObjects.Release(written);
        }
    }

    /// <summary>The names of the reference bookmarks inside <paramref name="range"/> (an equation, or a MathType number's field).</summary>
    public static List<string> BookmarksIn(Range range)
    {
        var names = new List<string>();
        var bookmarks = range.Bookmarks;
        try
        {
            for (var index = 1; index <= bookmarks.Count; index++)
            {
                var bookmark = bookmarks[index];
                try
                {
                    if (bookmark.Name.StartsWith(Product.WordBookmarkPrefix, StringComparison.Ordinal)
                        || bookmark.Name.StartsWith("ZEqnNum", StringComparison.Ordinal))
                        names.Add(bookmark.Name);
                }
                finally
                {
                    ComObjects.Release(bookmark);
                }
            }
        }
        finally
        {
            ComObjects.Release(bookmarks);
        }
        return names;
    }

    /// <summary>
    /// The bookmarks <paramref name="names"/> put back over the rewritten number of <paramref name="equation"/> (a Word
    /// equation's range, or a MathType object's), so that the references to it keep working. A bookmark keeps the form
    /// its references expect, whatever the equation's format now is: a Word-form bookmark on a MathType number marks the
    /// number inside MathType's brackets (its reference has its own); a MathType bookmark cannot mark a Word equation's
    /// brackets (they are the equation's, not text), so a Word-form bookmark takes its place and the pairs returned
    /// (old, new) are the references to rewrite with <see cref="Rewrite"/> once the batch's writes are done.
    /// </summary>
    public static List<(string Old, string New)> Rebind(Document document, IReadOnlyCollection<string> names, Range equation, bool mathType)
    {
        var renames = new List<(string, string)>();
        if (names.Count == 0) return renames;
        var (start, end) = mathType ? MathTypeNumberSpan(equation) : WordNumberSpan(equation);
        var bookmarks = document.Bookmarks;
        try
        {
            foreach (var name in names)
            {
                var (from, to, bound) = (start, end, name);
                if (name.StartsWith(Product.WordBookmarkPrefix, StringComparison.Ordinal))
                {
                    if (mathType) (from, to) = (start + 1, end - 1);
                }
                else if (!mathType)
                {
                    bound = FreeName(bookmarks, Product.WordBookmarkPrefix, 8);
                    renames.Add((name, bound));
                }
                var target = document.Range(from, to);
                object at = target;
                try { ComObjects.Release(bookmarks.Add(bound, ref at)); }
                finally { ComObjects.Release(target); }
            }
        }
        finally
        {
            ComObjects.Release(bookmarks);
        }
        return renames;
    }

    /// <summary>
    /// MathType's references (<c>GOTOBUTTON</c>) to the old bookmarks of <paramref name="renames"/> rewritten in the Word
    /// form to the new ones, in every story (a reference may be in a note or a text box); inside the caller's undo record,
    /// after its equation writes.
    /// </summary>
    public static void Rewrite(Document document, IReadOnlyCollection<(string Old, string New)> renames)
    {
        if (renames.Count == 0) return;
        NumberUpdate.EachStory(document, story => Rewrite(story, renames));
    }

    private static void Rewrite(Range story, IReadOnlyCollection<(string Old, string New)> renames)
    {
        var spans = new List<(int Start, int End, string Name)>();
        var fields = story.Fields;
        try
        {
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                try
                {
                    if (field.Type != WdFieldType.wdFieldGoToButton) continue;
                    var match = Regex.Match(code.Text ?? string.Empty, @"^\s*GOTOBUTTON\s+(\S+)");
                    if (!match.Success) continue;
                    foreach (var (old, renamed) in renames)
                        if (match.Groups[1].Value == old) spans.Add((code.Start - 1, code.End + 1, renamed));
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
        // from the end backwards: earlier positions stay where they were read
        foreach (var (start, end, name) in spans.OrderByDescending(span => span.Start))
        {
            var at = RangeQueries.At(story, start, end);
            try
            {
                using (var pending = XmlImport.ReplaceRange(at, EquationXml.SingleParagraphPackage(WordReference(name, "1").ToArray())))
                    XmlImport.Finish(at, pending);
                UpdateParagraphAt(at, start);
            }
            finally
            {
                ComObjects.Release(at);
            }
        }
    }

    // "(" REF ")": \* CHARFORMAT, the result takes the code's formatting; without it Word copies the number as math (an
    // equation inside the text; Word 16, measured)
    private static List<XElement> WordReference(string bookmark, string number)
    {
        var runs = new List<XElement> { Text("(") };
        runs.AddRange(Field($@" REF {bookmark} \h \* CHARFORMAT ", number));
        runs.Add(Text(")"));
        return runs;
    }

    // A Word equation's number as shown: the text after its "#", in brackets.
    private static string? WordNumber(Range equation)
    {
        var text = equation.Text ?? string.Empty;
        if (!text.Contains("#") || DocumentNumbering.SeriesIn(equation) is null) return null;
        return "(" + Clean(text.Substring(text.LastIndexOf('#') + 1)) + ")";
    }

    // A MathType number as shown: its visible SEQ results joined as its code joins them.
    private static string? MathTypeNumber(Range shape)
    {
        var paragraph = RangeQueries.ParagraphOf(shape);
        var fields = paragraph.Fields;
        try
        {
            string? code = null;
            var parts = new List<string>();
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var fieldCode = field.Code;
                try
                {
                    var text = fieldCode.Text ?? string.Empty;
                    if (text.Contains("MTPlaceRef")) code = text;
                    else if (code is not null && Regex.IsMatch(text, @"^\s*SEQ\s+MT(Chap|Sec|Eqn)\b") && !text.Contains(@"\h"))
                    {
                        var result = field.Result;
                        try { parts.Add(result.Text ?? string.Empty); }
                        finally { ComObjects.Release(result); }
                    }
                }
                finally
                {
                    ComObjects.Release(fieldCode);
                    ComObjects.Release(field);
                }
            }
            if (code is null || parts.Count == 0) return null;
            var last = Regex.IsMatch(code, @"-\s*\S*\s*SEQ\s+MTEqn\s+\\c") ? "-" : ".";
            return "(" + (parts.Count == 1 ? parts[0] : string.Join(".", parts.Take(parts.Count - 1)) + last + parts[parts.Count - 1]) + ")";
        }
        finally
        {
            ComObjects.Release(fields);
            ComObjects.Release(paragraph);
        }
    }

    // The fields of a Word equation's number: from the first SEQ field's start to the last one's end. A display equation
    // is alone in its paragraph, so the paragraph's fields are read when the range gives none (WPS hands back the
    // written equation's range as its paragraph mark after a MathType display equation was replaced; measured).
    private static (int Start, int End) WordNumberSpan(Range equation)
    {
        if (SeqSpan(equation) is { } span) return span;
        var paragraph = RangeQueries.ParagraphOf(equation);
        try { return SeqSpan(paragraph) ?? throw new InvalidOperationException(Texts.NoNumberedEquations); }
        finally { ComObjects.Release(paragraph); }
    }

    private static (int Start, int End)? SeqSpan(Range equation)
    {
        var fields = equation.Fields;
        try
        {
            int? start = null;
            var end = 0;
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                var result = field.Result;
                try
                {
                    if (!Regex.IsMatch(code.Text ?? string.Empty, @"^\s*SEQ\s")) continue;
                    start ??= code.Start - 1;
                    end = Math.Max(end, result.End + 1);
                }
                finally
                {
                    ComObjects.Release(result);
                    ComObjects.Release(code);
                    ComObjects.Release(field);
                }
            }
            return start is { } first ? (first, end) : null;
        }
        finally
        {
            ComObjects.Release(fields);
        }
    }

    // A MathType number's "(...)": after its hidden SEQ MTEqn \h to the end of the MTPlaceRef code (MathType's MTMarkRef).
    private static (int Start, int End) MathTypeNumberSpan(Range shape)
    {
        var paragraph = RangeQueries.ParagraphOf(shape);
        var fields = paragraph.Fields;
        try
        {
            int? outerEnd = null, start = null;
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                try
                {
                    var text = code.Text ?? string.Empty;
                    if (text.Contains("MTPlaceRef")) outerEnd = code.End;
                    else if (outerEnd is not null && start is null && Regex.IsMatch(text, @"^\s*SEQ\s+MTEqn\s+\\h")) start = code.End + 1;
                }
                finally
                {
                    ComObjects.Release(code);
                    ComObjects.Release(field);
                }
            }
            if (start is not { } from || outerEnd is not { } to) throw new InvalidOperationException(Texts.NoNumberedEquations);
            var text2 = RangeQueries.TextAt(shape, from, to);
            return (from, to - (text2.Length - text2.TrimEnd().Length));
        }
        finally
        {
            ComObjects.Release(fields);
            ComObjects.Release(paragraph);
        }
    }

    // A bookmark exactly over [start, end): an existing one used again, else a new one with a free name.
    private static string Bookmark(Document document, int start, int end, string prefix, int digits)
    {
        var bookmarks = document.Bookmarks;
        try
        {
            for (var index = 1; index <= bookmarks.Count; index++)
            {
                var bookmark = bookmarks[index];
                var range = bookmark.Range;
                try
                {
                    if (bookmark.Name.StartsWith(prefix, StringComparison.Ordinal) && range.Start == start && range.End == end)
                        return bookmark.Name;
                }
                finally
                {
                    ComObjects.Release(range);
                    ComObjects.Release(bookmark);
                }
            }
            var name = FreeName(bookmarks, prefix, digits);
            var target = document.Range(start, end);
            object at = target;
            try { ComObjects.Release(bookmarks.Add(name, ref at)); }
            finally { ComObjects.Release(target); }
            return name;
        }
        finally
        {
            ComObjects.Release(bookmarks);
        }
    }

    private static string FreeName(Bookmarks bookmarks, string prefix, int digits)
    {
        string name;
        do name = prefix + Names.Next((int)Math.Pow(10, digits - 1), (int)Math.Pow(10, digits) - 1);
        while (bookmarks.Exists(name));
        return name;
    }

    private static string Clean(string text) => Regex.Replace(text, @"[\r\n\u0001-\u0008\u000b-\u001f]+", "").Trim();

    // A field with a result (and fields inside its code, for GOTOBUTTON).
    private static List<XElement> Field(string code, string result) => Field(code, [Text(result)], separate: true);

    private static List<XElement> Field(string code, IEnumerable<XElement> inner) => Field(code, inner, separate: false);

    private static List<XElement> Field(string code, IEnumerable<XElement> content, bool separate)
    {
        var runs = new List<XElement> { FieldChar("begin"), Instruction(code) };
        if (separate) runs.Add(FieldChar("separate"));
        runs.AddRange(content);
        runs.Add(FieldChar("end"));
        return runs;
    }
}
