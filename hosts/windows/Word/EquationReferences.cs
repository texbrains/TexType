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
/// The bookmarks references have on a number that is about to be written again, and the number's frame (null when there is
/// no bookmark: then nobody needs it).
/// </summary>
internal sealed record NumberMarks(List<string> Names, NumberFrame? Frame)
{
    public static readonly NumberMarks None = new([], null);
}

/// <summary>
/// References to write again after their number was: those to the bookmark <paramref name="Name"/>. With a
/// <paramref name="NewName"/> they are MathType's, which cannot point into a Word equation, and become Word references to
/// that bookmark; without one the frame they have around their field changes from <paramref name="Before"/>.
/// </summary>
internal sealed record ReferenceChange(string Name, string? NewName, NumberFrame? Before, NumberFrame After);

/// <summary>
/// References to equation numbers, in the forms Word and MathType use themselves, so that F9, printing and MathType's
/// update keep them right without TexType:
/// <list type="bullet">
/// <item>a Word equation's number gets a bookmark (the product's prefix) over its fields, and the reference is
/// <c>({REF bookmark \h \* CHARFORMAT})</c>, the number's frame (<see cref="NumberFrame"/>) as text around the field,
/// all in the reference's own formatting: Ctrl+click goes to the equation;</item>
/// <item>a MathType number gets MathType's own bookmark <c>ZEqnNum</c> + six digits over "(...)" (MathType's MTMarkRef),
/// and the reference is MathType's <c>{GOTOBUTTON ZEqnNum… {REF ZEqnNum… \* CHARFORMAT \!}}</c>.</item>
/// </list>
/// An existing bookmark on the number is used again.
/// </summary>
internal static class EquationReferences
{
    // MathType's bookmarks (MTMarkRef)
    private const string MathTypePrefix = "ZEqnNum";

    private static readonly Random Names = new();

    /// <summary>
    /// Every numbered display equation of the document, in order; <paramref name="formats"/> (the document's) say which
    /// brackets a Word equation's number shows.
    /// </summary>
    public static List<ReferenceTarget> Targets(Document document, NumberFormats formats)
    {
        var found = DocumentEquations.NumberedCandidates(document);
        var targets = new List<ReferenceTarget>();
        foreach (var equation in found)
        {
            var number = equation.Format == EquationFormat.WordEquation
                ? WordNumber(equation.Range, formats.At(equation.Range))
                : MathTypeNumber.Shown(equation.Range) is { } shown ? shown.Frame.Opening + shown.Counters + shown.Frame.Closing : null;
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

    /// <summary>The frame of a numbered Word equation's number; read before the undo record starts (it exports the equation).</summary>
    public static NumberFrame FrameOf(FoundEquation equation) => FrameIn(equation.Export());

    private static NumberFrame FrameIn(string export) =>
        NumberFrame.InEquation(EquationXml.EquationAt(EquationXml.ParsePackage(export), 0));

    /// <summary>
    /// The reference to <paramref name="target"/> at <paramref name="caret"/>, inside the caller's undo record; one to a
    /// Word equation has the number's <paramref name="frame"/> around it.
    /// </summary>
    public static void Insert(Document document, ReferenceTarget target, NumberFrame? frame, Range caret)
    {
        var (start, end) = frame is null ? MathTypeNumberSpan(target.Equation.Range) : WordNumberSpan(target.Equation.Range);
        var bookmark = Bookmark(document, start, end, frame is null ? MathTypePrefix : Product.WordBookmarkPrefix, frame is null ? 6 : 8);
        var runs = frame is null
            ? Field($" GOTOBUTTON {bookmark} ", Field($@" REF {bookmark} \* CHARFORMAT \! ", target.Number))
            : WordReference(bookmark, Clean(RangeQueries.TextAt(target.Equation.Range, start, end)), frame);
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

    /// <summary>
    /// The reference bookmarks on the number of a Word equation, before it is written again; <paramref name="export"/> gives
    /// the equation's export (Word takes long to make one, and it is needed only for a number with a bookmark).
    /// </summary>
    public static NumberMarks MarksOnEquation(Range equation, Func<string> export)
    {
        var names = BookmarksIn(equation);
        return names.Count == 0 ? NumberMarks.None : new NumberMarks(names, FrameIn(export()));
    }

    /// <summary>The same for the number of a MathType object.</summary>
    public static NumberMarks MarksOnMathType(Range shape)
    {
        var paragraph = RangeQueries.ParagraphOf(shape);
        try
        {
            var names = BookmarksIn(paragraph);
            return names.Count == 0 ? NumberMarks.None : new NumberMarks(names, MathTypeNumber.Shown(shape)?.Frame);
        }
        finally
        {
            ComObjects.Release(paragraph);
        }
    }

    /// <summary>The names of the reference bookmarks inside <paramref name="range"/> (an equation, or the paragraph of a MathType number).</summary>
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
                        || bookmark.Name.StartsWith(MathTypePrefix, StringComparison.Ordinal))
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
    /// The bookmarks <paramref name="marks"/> put back over the rewritten number of <paramref name="equation"/> (a Word
    /// equation's range, or a MathType object's), whose frame is now <paramref name="frame"/>, so that the references to it
    /// keep working. A bookmark keeps the form its references expect, whatever the equation's format now is: a Word-form
    /// bookmark on a MathType number marks its counters (the reference has the frame itself); a MathType bookmark cannot
    /// mark a Word equation's brackets (they are the equation's, not text), so a Word-form bookmark takes its place. The
    /// changes returned are the references to write again with <see cref="Rewrite(Document, IReadOnlyCollection{ReferenceChange})"/>
    /// once the batch's writes are done.
    /// </summary>
    public static List<ReferenceChange> Rebind(Document document, NumberMarks marks, Range equation, bool mathType, NumberFrame frame)
    {
        var changes = new List<ReferenceChange>();
        if (marks.Names.Count == 0) return changes;
        var (start, end) = mathType ? MathTypeNumberSpan(equation) : WordNumberSpan(equation);
        var bookmarks = document.Bookmarks;
        try
        {
            foreach (var name in marks.Names)
            {
                var (from, to, bound) = (start, end, name);
                if (name.StartsWith(Product.WordBookmarkPrefix, StringComparison.Ordinal))
                {
                    if (mathType) (from, to) = (start + frame.Opening.Length, end - frame.Closing.Length);
                    if (marks.Frame != frame) changes.Add(new ReferenceChange(name, null, marks.Frame, frame));
                }
                else if (!mathType)
                {
                    bound = FreeName(bookmarks, Product.WordBookmarkPrefix, 8);
                    changes.Add(new ReferenceChange(name, bound, null, frame));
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
        return changes;
    }

    /// <summary>
    /// The references of <paramref name="changes"/> written again, in every story (one may be in a note or a text box);
    /// inside the caller's undo record, after its equation writes. A reference whose frame is not (or no longer) the
    /// number's, such as one the user took the brackets off, keeps the text it has.
    /// </summary>
    public static void Rewrite(Document document, IReadOnlyCollection<ReferenceChange> changes)
    {
        if (changes.Count == 0) return;
        var byName = changes.ToDictionary(change => change.Name, StringComparer.OrdinalIgnoreCase);
        var usable = FieldSearch.Usable(document);
        NumberUpdate.EachStory(document, story => Rewrite(story, byName, usable));
    }

    private static void Rewrite(Range story, Dictionary<string, ReferenceChange> changes, bool usable)
    {
        var spans = new List<(int Start, int End, ReferenceChange Change)>();
        void Look(Fields fields)
        {
            foreach (Field field in fields)
            {
                Range? code = null;
                Range? result = null;
                try
                {
                    var type = field.Type;
                    if (type is not (WdFieldType.wdFieldGoToButton or WdFieldType.wdFieldRef)) continue;
                    code = field.Code;
                    var name = Regex.Match(code.Text ?? string.Empty, @"^\s*(?:GOTOBUTTON|REF)\s+(\S+)", RegexOptions.IgnoreCase).Groups[1].Value;
                    // (the REF inside MathType's reference is not one of its own)
                    if (!changes.TryGetValue(name, out var change) || change.NewName is not null != (type == WdFieldType.wdFieldGoToButton)) continue;
                    if (type == WdFieldType.wdFieldRef) result = field.Result;
                    spans.Add((code.Start - 1, (result ?? code).End + 1, change));
                }
                finally
                {
                    ComObjects.Release(result);
                    ComObjects.Release(code);
                    ComObjects.Release(field);
                }
            }
        }
        // Word: the paragraphs whose field codes name a bookmark of the kind (a thesis has more than a thousand fields)
        foreach (var prefix in changes.Values.Select(change => change.NewName is null ? Product.WordBookmarkPrefix : MathTypePrefix).Distinct())
        {
            if (!usable) break;
            foreach (var paragraph in FieldSearch.ParagraphsWith(story, story.Start, story.End, prefix))
            {
                var fields = FieldSearch.Local(paragraph);
                try { Look(fields); }
                finally
                {
                    ComObjects.Release(fields);
                    ComObjects.Release(paragraph);
                }
            }
        }
        if (!usable)
        {
            var all = story.Fields;
            try { Look(all); }
            finally { ComObjects.Release(all); }
        }
        // from the end backwards: earlier positions stay where they were read
        foreach (var (start, end, change) in spans.Distinct().OrderByDescending(span => span.Start))
        {
            if (change.NewName is { } renamed) WriteWordReference(story, start, end, renamed, change.After);
            else if (change.Before is { } before) Reframe(story, start, end, before, change.After);
        }
    }

    // A Word reference to <bookmark> over MathType's.
    private static void WriteWordReference(Range story, int start, int end, string bookmark, NumberFrame frame)
    {
        var at = RangeQueries.At(story, start, end);
        try
        {
            using (var pending = XmlImport.ReplaceRange(at, EquationXml.SingleParagraphPackage(WordReference(bookmark, "1", frame).ToArray())))
                XmlImport.Finish(at, pending);
            UpdateParagraphAt(at, start);
        }
        finally
        {
            ComObjects.Release(at);
        }
    }

    // The text around the REF field from <start> to <end>, when it is the number's former frame.
    private static void Reframe(Range story, int start, int end, NumberFrame before, NumberFrame after)
    {
        var (first, last) = (start - before.Opening.Length, end + before.Closing.Length);
        if (first < 0 || last > story.End || RangeQueries.TextAt(story, first, start) != before.Opening
            || RangeQueries.TextAt(story, end, last) != before.Closing) return;
        // the closing text first: the opening one moves the field
        foreach (var (from, to, text) in new[] { (end, last, after.Closing), (first, start, after.Opening) })
        {
            var at = RangeQueries.At(story, from, to);
            try { at.Text = text; }
            finally { ComObjects.Release(at); }
        }
    }

    // The frame as text around a REF: \* CHARFORMAT, the result takes the code's formatting; without it Word copies the
    // number as math (an equation inside the text; Word 16, measured)
    private static List<XElement> WordReference(string bookmark, string number, NumberFrame frame)
    {
        var runs = new List<XElement>();
        if (frame.Opening.Length > 0) runs.Add(Text(frame.Opening));
        runs.AddRange(Field($@" REF {bookmark} \h \* CHARFORMAT ", number));
        if (frame.Closing.Length > 0) runs.Add(Text(frame.Closing));
        return runs;
    }

    // A Word equation's number as shown, for a list: the text after its "#". Word's brackets are line marks in it (and the
    // equation array's end one more): the ones the document's format has there, else round ones.
    private static string? WordNumber(Range equation, NumberPattern format)
    {
        var text = equation.Text ?? string.Empty;
        if (!text.Contains("#") || DocumentNumbering.SeriesIn(equation) is null) return null;
        var pieces = text.Substring(text.LastIndexOf('#') + 1).TrimEnd('\r').Split('\r');
        if (pieces.Length == 1) return Clean(pieces[0]);
        var at = pieces[0].Length;
        var kind = at < format.Opening.Length ? Math.Max(0, "([{".IndexOf(format.Opening[at])) : 0;
        return Clean(pieces[0] + "([{"[kind] + pieces[1] + ")]}"[kind] + string.Concat(pieces.Skip(2)));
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
