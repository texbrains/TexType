using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Xml.Linq;

namespace TexType.PowerPoint;

/// <summary>
/// Where WPS Presentation's equations are in a text. WPS has no math zones (it answers with a placeholder range); its
/// text spells every equation inline: the math characters as WPS stores them (an italic x is U+1D465), each structure
/// (fraction, script, radical, delimiter, matrix, ...) opened by U+001A and each of its arguments closed by U+001B, in
/// the order of the arguments in the OMML. Spelling WPS's own saved XML of the text the same way gives each equation's
/// exact characters in the live text (the earlier add-in's finding, docs/SOURCES.md).
/// </summary>
internal static class WpsMathText
{
    private const char StructureStart = '\u001A';
    private const char ArgumentEnd = '\u001B';

    private static readonly XNamespace A = "http://schemas.openxmlformats.org/drawingml/2006/main";
    private static readonly XNamespace M = "http://schemas.openxmlformats.org/officeDocument/2006/math";
    private static readonly XNamespace Mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    private static readonly XName Zone = XName.Get("m", "http://schemas.microsoft.com/office/drawing/2010/main");

    private static readonly HashSet<string> Structures = new(StringComparer.Ordinal)
    {
        "acc", "bar", "borderBox", "box", "d", "eqArr", "f", "func", "groupChr", "limLow",
        "limUpp", "m", "nary", "phant", "rad", "sPre", "sSub", "sSubSup", "sSup",
    };

    /// <summary>False when the text certainly holds no structure or math letter (a cheap filter before a saved copy is read).</summary>
    public static bool MayContainMath(string text) =>
        text.IndexOf(StructureStart) >= 0 || text.IndexOf('\uD835') >= 0 || text.IndexOf('\u210E') >= 0;

    /// <summary>
    /// The 1-based start and length of each equation (a14:m) of a saved text, in order; null when the saved text does not
    /// spell <paramref name="liveText"/> exactly, so no position can be trusted.
    /// </summary>
    public static (int Start, int Length)[]? Locate(XElement text, string liveText)
    {
        var zones = new List<(int Start, int Length)>();
        var spelled = new StringBuilder(liveText.Length);
        var paragraphs = text.Element(XName.Get("txBody", "http://schemas.openxmlformats.org/presentationml/2006/main"))
            ?.Elements(A + "p").ToArray()
            ?? text.Element(A + "txBody")?.Elements(A + "p").ToArray()
            ?? [];
        for (var index = 0; index < paragraphs.Length; index++)
        {
            if (index > 0) spelled.Append('\r');
            foreach (var child in Live(paragraphs[index]))
            {
                // WPS saves the break before a display equation as a CR inside the run before it, which reads back as a
                // line feed
                if (child.Name == A + "r" || child.Name == A + "fld")
                    spelled.Append(((string?)child.Element(A + "t") ?? string.Empty).Replace("\r\n", "\r").Replace('\n', '\r'));
                else if (child.Name == A + "br")
                    spelled.Append('\v');
                else if (child.Name == Zone)
                {
                    var start = spelled.Length;
                    SpellChildren(child, spelled);
                    zones.Add((start + 1, spelled.Length - start));
                }
            }
        }
        return spelled.ToString() == liveText ? zones.ToArray() : null;
    }

    private static void Spell(XElement element, StringBuilder text)
    {
        if (element.Name.Namespace != M) return;
        var name = element.Name.LocalName;
        if (name.EndsWith("Pr", StringComparison.Ordinal)) return;
        if (name == "r")
        {
            foreach (var run in element.Elements(M + "t")) text.Append(run.Value);
            return;
        }
        if (!Structures.Contains(name))
        {
            SpellChildren(element, text);
            return;
        }
        text.Append(StructureStart);
        foreach (var argument in element.Elements())
        {
            if (argument.Name.Namespace != M || argument.Name.LocalName.EndsWith("Pr", StringComparison.Ordinal)) continue;
            // a matrix row adds no mark of its own: each cell is an argument
            foreach (var cell in argument.Name == M + "mr" ? argument.Elements(M + "e") : [argument])
            {
                SpellChildren(cell, text);
                text.Append(ArgumentEnd);
            }
        }
    }

    private static void SpellChildren(XElement element, StringBuilder text)
    {
        foreach (var child in Live(element)) Spell(child, text);
    }

    // Child elements, an mc:AlternateContent replaced by its first choice (the branch WPS and PowerPoint show).
    private static IEnumerable<XElement> Live(XElement element)
    {
        foreach (var child in element.Elements())
        {
            if (child.Name != Mc + "AlternateContent")
            {
                yield return child;
                continue;
            }
            var live = child.Elements(Mc + "Choice").FirstOrDefault() ?? child.Element(Mc + "Fallback");
            if (live is null) continue;
            foreach (var nested in live.Elements()) yield return nested;
        }
    }
}
