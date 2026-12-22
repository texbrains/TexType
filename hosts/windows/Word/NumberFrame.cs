using System.Linq;
using System.Text;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// The text around a number's counters: its brackets, and words such as 式 in 式(1.1). A reference to a Word equation has it
/// as text around its REF field, whose bookmark marks the counters alone (over Word's brackets a REF copies math).
/// </summary>
internal sealed record NumberFrame(string Opening, string Closing)
{
    private static readonly XNamespace W = EquationXml.W;
    private static readonly XNamespace M = EquationXml.M;

    public static NumberFrame Of(NumberPattern format) => new(format.Opening, format.Closing);

    /// <summary>
    /// The frame of the number of a Word equation, from its OMML (the host's export, or the document's file): the
    /// equation's text gives a line mark for Word's brackets, whichever they are (Word 16, WPS 12.1, measured).
    /// </summary>
    public static NumberFrame InEquation(XElement equation)
    {
        // the text since the last field, and what it was when the first one began
        var text = new StringBuilder();
        string? opening = null;
        var depth = 0;
        void Read(XElement element)
        {
            if (element.Name == M + "d")
            {
                text.Append(Bracket(element, "begChr", "("));
                foreach (var inside in element.Elements(M + "e")) Read(inside);
                text.Append(Bracket(element, "endChr", ")"));
            }
            else if (element.Name != M + "r")
            {
                foreach (var inside in element.Elements()) Read(inside);
            }
            else if (element.Element(W + "fldChar") is { } mark)
            {
                var kind = (string?)mark.Attribute(W + "fldCharType");
                if (kind == "begin" && depth++ == 0)
                {
                    opening ??= text.ToString();
                    text.Clear();
                }
                else if (kind == "end") depth--;
            }
            else if (depth == 0) text.Append(string.Concat(element.Elements(M + "t").Select(part => part.Value)));
        }
        Read(equation);
        var before = opening ?? throw new System.IO.InvalidDataException("The equation's number has no field.");
        return new NumberFrame(before.Substring(before.LastIndexOf('#') + 1), text.ToString());
    }

    private static string Bracket(XElement delimiter, string name, string otherwise) =>
        (string?)delimiter.Element(M + "dPr")?.Element(M + name)?.Attribute(M + "val") ?? otherwise;
}
