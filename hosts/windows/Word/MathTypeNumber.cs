using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using static TexType.Word.FieldRuns;

namespace TexType.Word;

/// <summary>
/// A MathType equation number, the field MathType's Insert Number writes for the document's format (WordCmds.dot,
/// MTEqnNumFormat), so that MathType renumbers it, references it and recognises it as its own:
/// <code>
/// {MACROBUTTON MTPlaceRef \* MERGEFORMAT {SEQ MTEqn \h \* MERGEFORMAT}({SEQ MTChap \c \* Arabic \* MERGEFORMAT}.{SEQ MTEqn \c \* Arabic \* MERGEFORMAT})}
/// </code>
/// The brackets and separators are text of the MACROBUTTON's code; the visible SEQ fields show their result there.
/// </summary>
internal static class MathTypeNumber
{
    private static readonly XNamespace W = EquationXml.W;

    public static IEnumerable<XElement> Runs(NumberPattern format)
    {
        var runs = new List<XElement>
        {
            FieldChar("begin"),
            Instruction(@" MACROBUTTON MTPlaceRef \* MERGEFORMAT "),
            FieldChar("begin"),
            Instruction(@" SEQ MTEqn \h \* MERGEFORMAT "),
            FieldChar("end"),
        };
        foreach (var part in format.Parts)
        {
            if (part is NumberCounter counter) runs.AddRange(CounterField(counter));
            else runs.Add(Instruction(((NumberText)part).Text));
        }
        runs.Add(FieldChar("end"));
        return runs;
    }

    /// <summary>
    /// The number of a MathType object as it shows: its counters with the text between them, and the text around them;
    /// null when it has none.
    /// </summary>
    public static (string Counters, NumberFrame Frame)? Shown(Range shape)
    {
        var paragraph = RangeQueries.ParagraphOf(shape);
        var fields = paragraph.Fields;
        try
        {
            string? number = null;
            var values = new List<string>();
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                try
                {
                    var text = code.Text ?? string.Empty;
                    if (text.Contains("MTPlaceRef")) number = text;
                    else if (number is not null && Counted.IsMatch(text) && !text.Contains(@"\h"))
                    {
                        var result = field.Result;
                        try { values.Add(result.Text ?? string.Empty); }
                        finally { ComObjects.Release(result); }
                    }
                }
                finally
                {
                    ComObjects.Release(code);
                    ComObjects.Release(field);
                }
            }
            if (number is null) return null;
            // the code's own text: before the hidden count, before the first counter, between them, after the last
            var texts = Nested.Split(number);
            if (values.Count == 0 || texts.Length != values.Count + 2) return null;
            var counters = string.Concat(values.Select((value, k) => k == 0 ? value : texts[k + 1] + value));
            return (counters, new NumberFrame(texts[1], texts[texts.Length - 1]));
        }
        finally
        {
            ComObjects.Release(fields);
            ComObjects.Release(paragraph);
        }
    }

    /// <summary>
    /// The format the number of a MathType object is written in, in MathType's notation (from its field's code); null when
    /// it has no number or one that counts in another way.
    /// </summary>
    public static string? FormatOf(Range shape)
    {
        var field = FieldOf(shape);
        if (field is null) return null;
        var code = field.Code;
        try
        {
            var text = code.Text ?? string.Empty;
            var (texts, fields) = (Nested.Split(text), Nested.Matches(text));
            if (fields.Count < 2) return null;
            // (the first field in it is the hidden count)
            var format = texts[1];
            for (var index = 1; index < fields.Count; index++)
            {
                if (Visible.Match(fields[index].Value) is not { Success: true } counter
                    || NumberPattern.StyleOf(counter.Groups["style"].Value) is not { } style) return null;
                format += NumberPattern.Token(CounterOf(counter.Groups["name"].Value), style) + texts[index + 1];
            }
            return format;
        }
        finally
        {
            ComObjects.Release(code);
            ComObjects.Release(field);
        }
    }

    private static readonly Regex Visible = new(@"^\x13\s*SEQ\s+(?<name>MT(?:Chap|Sec|Eqn))\s+\\c\s+\\\*\s+(?<style>\w+)");

    /// <summary>The counter MathType's series <paramref name="name"/> holds.</summary>
    public static Counter CounterOf(string name) => name switch
    {
        "MTChap" => Counter.Chapter,
        "MTSec" => Counter.Section,
        _ => Counter.Equation,
    };

    // a counter's field, and a field in another one's code (between Word's marks for its begin and end)
    private static readonly Regex Counted = new(@"^\s*SEQ\s+MT(Chap|Sec|Eqn)\b");
    private static readonly Regex Nested = new(@"\x13[^\x13\x15]*\x15");

    /// <summary>The MTPlaceRef field in the paragraph of a MathType object, if any.</summary>
    public static Field? FieldOf(Range shape)
    {
        var paragraph = RangeQueries.ParagraphOf(shape);
        var fields = paragraph.Fields;
        try
        {
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                var isNumber = (code.Text ?? string.Empty).Contains("MTPlaceRef");
                ComObjects.Release(code);
                if (isNumber) return field;
                ComObjects.Release(field);
            }
            return null;
        }
        finally
        {
            ComObjects.Release(fields);
            ComObjects.Release(paragraph);
        }
    }

    /// <summary>Where the number of a MathType object ends (after its field's end mark); null when it has none.</summary>
    public static int? EndOf(Range shape) => SpanOf(shape)?.End;

    /// <summary>
    /// The number deleted to the character, from its field's start mark to its end mark (Word's MACROBUTTON has no
    /// result, so the end mark follows the code; see <see cref="SpanOf"/> for WPS). Field.Delete would take the paragraph mark after the field with it (Word's
    /// smart paragraph deletion) and join the next paragraph. Returns where the field was.
    /// </summary>
    public static int? Delete(Range shape)
    {
        if (SpanOf(shape) is not { } span) return null;
        var range = RangeQueries.At(shape, span.Start, span.End);
        try { range.Delete(); }
        finally { ComObjects.Release(range); }
        return span.Start;
    }

    /// <summary>The number and the TAB before it taken out; the object's own TAB stays.</summary>
    public static void Remove(Range shape)
    {
        if (Delete(shape) is not { } start) return;
        if (start > 0 && RangeQueries.TextAt(shape, start - 1, start) == "\t")
        {
            var tab = RangeQueries.At(shape, start - 1, start);
            try { tab.Delete(); }
            finally { ComObjects.Release(tab); }
        }
    }

    /// <summary>The number of a MathType object, from its field's start mark to after its end mark; null when it has none.</summary>
    public static (int Start, int End)? SpanOf(Range shape)
    {
        var field = FieldOf(shape);
        if (field is null) return null;
        var code = field.Code;
        var paragraph = RangeQueries.ParagraphOf(shape);
        try
        {
            var end = code.End + 1;
            // WPS gives the MACROBUTTON a separator and an empty result when it updates it (12.1.0.29690), so the
            // field ends further on. The number ends its paragraph in MathType's layout: field marks alone up to the
            // paragraph mark are the rest of it.
            var last = paragraph.End - 1;
            if (last > end && RangeQueries.TextAt(shape, code.End, last).All(char.IsControl)) end = last;
            return (code.Start - 1, end);
        }
        finally
        {
            ComObjects.Release(paragraph);
            ComObjects.Release(code);
            ComObjects.Release(field);
        }
    }

    private static IEnumerable<XElement> CounterField(NumberCounter counter)
    {
        var series = counter.Counter switch
        {
            Counter.Chapter => "MTChap",
            Counter.Section => "MTSec",
            _ => "MTEqn",
        };
        return
        [
            FieldChar("begin"),
            Instruction($@" SEQ {series} \c \* {NumberPattern.SwitchOf(counter.Style)} \* MERGEFORMAT "),
            FieldChar("separate"),
            new XElement(W + "r", new XElement(W + "rPr", new XElement(W + "noProof")),
                new XElement(W + "instrText", NumberPattern.Written(1, counter.Style))),
            FieldChar("end"),
        ];
    }
}
