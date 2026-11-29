using System.Collections.Generic;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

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

    public static IEnumerable<XElement> Runs(NumberFormat format)
    {
        var runs = new List<XElement>
        {
            FieldChar("begin"),
            Instruction(@" MACROBUTTON MTPlaceRef \* MERGEFORMAT "),
            FieldChar("begin"),
            Instruction(@" SEQ MTEqn \h \* MERGEFORMAT "),
            FieldChar("end"),
            Instruction("("),
        };
        var separator = format is NumberFormat.ChapterDash or NumberFormat.SectionDash ? "-" : ".";
        if (DocumentNumbering.UsesChapter(format))
        {
            runs.AddRange(Visible(@" SEQ MTChap \c \* Arabic \* MERGEFORMAT "));
            if (DocumentNumbering.UsesSection(format))
            {
                runs.Add(Instruction("."));
                runs.AddRange(Visible(@" SEQ MTSec \c \* Arabic \* MERGEFORMAT "));
            }
            runs.Add(Instruction(separator));
        }
        runs.AddRange(Visible(@" SEQ MTEqn \c \* Arabic \* MERGEFORMAT "));
        runs.Add(Instruction(")"));
        runs.Add(FieldChar("end"));
        return runs;
    }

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
    /// The number deleted to the character, from its field's start mark to its end mark (a MACROBUTTON has no result,
    /// so the end mark follows the code). Field.Delete would take the paragraph mark after the field with it (Word's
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
        try { return (code.Start - 1, code.End + 1); }
        finally
        {
            ComObjects.Release(code);
            ComObjects.Release(field);
        }
    }

    private static IEnumerable<XElement> Visible(string code) =>
    [
        FieldChar("begin"),
        Instruction(code),
        FieldChar("separate"),
        new XElement(W + "r", new XElement(W + "rPr", new XElement(W + "noProof")), new XElement(W + "instrText", "1")),
        FieldChar("end"),
    ];

    private static XElement FieldChar(string kind) =>
        new(W + "r", new XElement(W + "fldChar", new XAttribute(W + "fldCharType", kind)));

    private static XElement Instruction(string text) =>
        new(W + "r", new XElement(W + "instrText", new XAttribute(XNamespace.Xml + "space", "preserve"), text));
}
