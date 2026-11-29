using System.Collections.Generic;
using System.Xml.Linq;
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
