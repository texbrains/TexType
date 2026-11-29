using System.Xml.Linq;

namespace TexType.Word;

/// <summary>The runs a field is written with in a package (numbers, breaks, references).</summary>
internal static class FieldRuns
{
    private static readonly XNamespace W = EquationXml.W;

    /// <summary>A field's begin, separate or end mark.</summary>
    public static XElement FieldChar(string kind) =>
        new(W + "r", new XElement(W + "fldChar", new XAttribute(W + "fldCharType", kind)));

    /// <summary>Part of a field's code.</summary>
    public static XElement Instruction(string text) =>
        new(W + "r", new XElement(W + "instrText", new XAttribute(XNamespace.Xml + "space", "preserve"), text));

    /// <summary>Plain text, such as a field's result.</summary>
    public static XElement Text(string text) =>
        new(W + "r", new XElement(W + "t", new XAttribute(XNamespace.Xml + "space", "preserve"), text));
}
