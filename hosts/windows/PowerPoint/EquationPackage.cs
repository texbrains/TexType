using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Xml;
using System.Xml.Linq;

namespace TexType.PowerPoint;

/// <summary>
/// PowerPoint's own clipboard package for text with an equation ("Art::Text ClipFormat"): a stored ZIP whose drawing
/// part holds a text paragraph with one <c>a14:m</c> equation, which <c>TextRange.Paste</c> turns into an equation in
/// the target text (the earlier add-in's package, docs/SOURCES.md). The equation comes from the
/// app in PowerPoint's form (DrawingML run properties); the package adds only the paragraph around it and the runs'
/// language, which PowerPoint's own Insert Equation takes from the text at the caret (without it PowerPoint picked run
/// languages itself, and next to text saved by WPS it tagged digits and operators Arabic, which WPS drew mirrored).
/// </summary>
internal static class EquationPackage
{
    public const string Format = "Art::Text ClipFormat";

    private const string M = "http://schemas.openxmlformats.org/officeDocument/2006/math";
    private const string A = "http://schemas.openxmlformats.org/drawingml/2006/main";
    private const string R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    private const string A14 = "http://schemas.microsoft.com/office/drawing/2010/main";
    private const string LockedCanvas = "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas";
    private const string Relationships = "http://schemas.openxmlformats.org/package/2006/relationships";
    private const string DrawingPart = "clipboard/drawings/drawing1.xml";

    /// <summary>
    /// The package for a new equation: <paramref name="omml"/> (one m:oMath in PowerPoint's form) in a paragraph of its
    /// own, centred and without a bullet when <paramref name="display"/>; the paragraph mark at <paramref name="sizePt"/>.
    /// </summary>
    public static byte[] New(string omml, double sizePt, bool display, string? language) =>
        Zip(Parts(Paragraph(Zone(Equation(omml, language)), sizePt, display)));

    /// <summary>
    /// The package for an edit: the edited equation's zone as the slide saved it (<paramref name="zone"/>, its
    /// <c>a14:m</c>) with the new equation in place of its own, so it keeps its justification and inline or display form.
    /// </summary>
    public static byte[] Edit(string omml, double sizePt, string zone, string? language)
    {
        XElement original;
        try
        {
            original = XElement.Parse(zone, LoadOptions.PreserveWhitespace);
        }
        catch (XmlException error)
        {
            throw new InvalidDataException("The edited equation's zone is not valid XML.", error);
        }
        if (original.Name != XName.Get("m", A14))
            throw new InvalidDataException("The edited equation is not in a PowerPoint math zone.");
        var equations = original.Descendants(XName.Get("oMath", M)).ToArray();
        if (equations.Length != 1)
            throw new InvalidDataException("The edited math zone does not hold exactly one equation.");
        equations[0].ReplaceWith(Equation(omml, language));
        return Zip(Parts(Paragraph(original, sizePt, display: false)));
    }

    /// <summary>
    /// The text paragraph of <see cref="New"/> or <see cref="Edit"/> alone (<paramref name="zone"/> null for a new
    /// equation), declaring the namespaces it uses: WPS Presentation takes it in a slide file instead of the clipboard.
    /// </summary>
    public static string Paragraph(string omml, double sizePt, bool display, string? zone, string? language)
    {
        XElement paragraph;
        if (zone is null)
        {
            paragraph = Paragraph(Zone(Equation(omml, language)), sizePt, display);
        }
        else
        {
            var original = XElement.Parse(zone, LoadOptions.PreserveWhitespace);
            var equations = original.Descendants(XName.Get("oMath", M)).ToArray();
            if (original.Name != XName.Get("m", A14) || equations.Length != 1)
                throw new InvalidDataException("The edited math zone does not hold exactly one equation.");
            equations[0].ReplaceWith(Equation(omml, language));
            paragraph = Paragraph(original, sizePt, display: false);
        }
        paragraph.SetAttributeValue(XNamespace.Xmlns + "a", A);
        paragraph.SetAttributeValue(XNamespace.Xmlns + "a14", A14);
        paragraph.SetAttributeValue(XNamespace.Xmlns + "m", M);
        return paragraph.ToString(SaveOptions.DisableFormatting);
    }

    // The app's equation, with the runs' language.
    private static XElement Equation(string omml, string? language)
    {
        var math = XElement.Parse(omml, LoadOptions.PreserveWhitespace);
        if (math.Name != XName.Get("oMath", M))
            throw new InvalidDataException("The app's equation is not one m:oMath.");
        if (language is not null)
        {
            foreach (var properties in math.Descendants(XName.Get("rPr", A)))
            {
                properties.SetAttributeValue("lang", language);
                properties.SetAttributeValue("altLang", language);
            }
        }
        return math;
    }

    private static XElement Zone(XElement math) =>
        new(XName.Get("m", A14),
            new XElement(XName.Get("oMathPara", M),
                new XElement(XName.Get("oMathParaPr", M),
                    new XElement(XName.Get("jc", M), new XAttribute(XName.Get("val", M), "centerGroup"))),
                math));

    private static XElement Paragraph(XElement zone, double sizePt, bool display)
    {
        var size = (long)Math.Round(sizePt * 100.0, MidpointRounding.AwayFromZero);
        return new XElement(XName.Get("p", A),
            display
                ? new XElement(XName.Get("pPr", A), new XAttribute("algn", "ctr"), new XElement(XName.Get("buNone", A)))
                : null,
            zone,
            new XElement(XName.Get("endParaRPr", A), new XAttribute("sz", size)));
    }

    private static List<KeyValuePair<string, string>> Parts(XElement paragraph)
    {
        XNamespace a = A;
        XNamespace lc = LockedCanvas;
        XElement Frame() =>
            new(a + "xfrm",
                new XElement(a + "off", new XAttribute("x", 0), new XAttribute("y", 0)),
                new XElement(a + "ext", new XAttribute("cx", 0), new XAttribute("cy", 0)));
        var drawing = new XElement(a + "graphic",
            new XAttribute(XNamespace.Xmlns + "a", A),
            new XAttribute(XNamespace.Xmlns + "a14", A14),
            new XAttribute(XNamespace.Xmlns + "m", M),
            new XElement(a + "graphicData", new XAttribute("uri", LockedCanvas),
                new XElement(lc + "lockedCanvas", new XAttribute(XNamespace.Xmlns + "lc", LockedCanvas),
                    new XElement(a + "nvGrpSpPr",
                        new XElement(a + "cNvPr", new XAttribute("id", 0), new XAttribute("name", string.Empty)),
                        new XElement(a + "cNvGrpSpPr")),
                    new XElement(a + "grpSpPr",
                        new XElement(a + "xfrm",
                            new XElement(a + "off", new XAttribute("x", 0), new XAttribute("y", 0)),
                            new XElement(a + "ext", new XAttribute("cx", 0), new XAttribute("cy", 0)),
                            new XElement(a + "chOff", new XAttribute("x", 0), new XAttribute("y", 0)),
                            new XElement(a + "chExt", new XAttribute("cx", 0), new XAttribute("cy", 0)))),
                    new XElement(a + "sp",
                        new XElement(a + "nvSpPr",
                            new XElement(a + "cNvPr", new XAttribute("id", 0), new XAttribute("name", string.Empty)),
                            new XElement(a + "cNvSpPr")),
                        new XElement(a + "spPr", Frame(),
                            new XElement(a + "prstGeom", new XAttribute("prst", "rect"), new XElement(a + "avLst"))),
                        new XElement(a + "txSp",
                            new XElement(a + "txBody",
                                new XElement(a + "bodyPr", new XElement(a + "noAutofit")),
                                new XElement(a + "lstStyle"),
                                paragraph),
                            Frame())))));
        return
        [
            new("[Content_Types].xml", "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/clipboard/drawings/drawing1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawing+xml\"/><Override PartName=\"/clipboard/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/></Types>"),
            new("_rels/.rels", Rels("drawing", DrawingPart)),
            new(DrawingPart, drawing.ToString(SaveOptions.DisableFormatting)),
            new("clipboard/drawings/_rels/drawing1.xml.rels", Rels("theme", "../theme/theme1.xml")),
            new("clipboard/theme/theme1.xml", Theme()),
        ];
    }

    private static string Rels(string kind, string target) =>
        $"<Relationships xmlns=\"{Relationships}\"><Relationship Id=\"rId1\" Type=\"{R}/{kind}\" Target=\"{target}\"/></Relationships>";

    private static string Theme() =>
        $"<a:clipboardTheme xmlns:a=\"{A}\">{ThemeElements()}<a:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/></a:clipboardTheme>";

    /// <summary>The package's theme as a presentation's theme part (<see cref="WpsEquationSlide"/>).</summary>
    internal static string PresentationTheme() =>
        $"<a:theme xmlns:a=\"{A}\" name=\"Office\">{ThemeElements()}<a:objectDefaults/><a:extraClrSchemeLst/></a:theme>";

    private static string ThemeElements()
    {
        var colors = string.Concat(new[]
        {
            ("dk1", "000000"), ("lt1", "FFFFFF"), ("dk2", "44546A"), ("lt2", "E7E6E6"), ("accent1", "4472C4"),
            ("accent2", "ED7D31"), ("accent3", "A5A5A5"), ("accent4", "FFC000"), ("accent5", "5B9BD5"),
            ("accent6", "70AD47"), ("hlink", "0563C1"), ("folHlink", "954F72"),
        }.Select(color => $"<a:{color.Item1}><a:srgbClr val=\"{color.Item2}\"/></a:{color.Item1}>"));
        const string fill = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
        const string fonts = "<a:latin typeface=\"Cambria Math\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/>";
        static string Three(string value) => string.Concat(Enumerable.Repeat(value, 3));
        return $"<a:themeElements><a:clrScheme name=\"Office\">{colors}</a:clrScheme><a:fontScheme name=\"Office\"><a:majorFont>{fonts}</a:majorFont><a:minorFont>{fonts}</a:minorFont></a:fontScheme><a:fmtScheme name=\"Office\"><a:fillStyleLst>{Three(fill)}</a:fillStyleLst><a:lnStyleLst>{Three($"<a:ln w=\"12700\">{fill}<a:prstDash val=\"solid\"/></a:ln>")}</a:lnStyleLst><a:effectStyleLst>{Three("<a:effectStyle><a:effectLst/></a:effectStyle>")}</a:effectStyleLst><a:bgFillStyleLst>{Three(fill)}</a:bgFillStyleLst></a:fmtScheme></a:themeElements>";
    }

    // A ZIP of stored entries with UTF-8 names, dated 1980-01-01, as PowerPoint's own package is.
    internal static byte[] Zip(IReadOnlyList<KeyValuePair<string, string>> entries)
    {
        using var output = new MemoryStream();
        using var writer = new BinaryWriter(output);
        var records = new List<(byte[] Name, uint Crc, uint Size, uint Offset)>();
        foreach (var entry in entries)
        {
            var name = Encoding.UTF8.GetBytes(entry.Key);
            var contents = Encoding.UTF8.GetBytes(entry.Value);
            var offset = (uint)output.Position;
            var crc = Crc32(contents);
            writer.Write(0x04034b50u); writer.Write((ushort)20); writer.Write((ushort)0x0800);
            writer.Write((ushort)0); writer.Write((ushort)0); writer.Write((ushort)33);
            writer.Write(crc); writer.Write((uint)contents.Length); writer.Write((uint)contents.Length);
            writer.Write((ushort)name.Length); writer.Write((ushort)0);
            writer.Write(name); writer.Write(contents);
            records.Add((name, crc, (uint)contents.Length, offset));
        }
        var centralOffset = (uint)output.Position;
        foreach (var record in records)
        {
            writer.Write(0x02014b50u); writer.Write((ushort)20); writer.Write((ushort)20); writer.Write((ushort)0x0800);
            writer.Write((ushort)0); writer.Write((ushort)0); writer.Write((ushort)33);
            writer.Write(record.Crc); writer.Write(record.Size); writer.Write(record.Size);
            writer.Write((ushort)record.Name.Length); writer.Write((ushort)0); writer.Write((ushort)0);
            writer.Write((ushort)0); writer.Write((ushort)0); writer.Write(0u); writer.Write(record.Offset);
            writer.Write(record.Name);
        }
        var centralSize = (uint)output.Position - centralOffset;
        writer.Write(0x06054b50u); writer.Write((ushort)0); writer.Write((ushort)0);
        writer.Write((ushort)records.Count); writer.Write((ushort)records.Count);
        writer.Write(centralSize); writer.Write(centralOffset); writer.Write((ushort)0);
        writer.Flush();
        return output.ToArray();
    }

    private static uint Crc32(byte[] bytes)
    {
        var crc = 0xffffffffu;
        foreach (var value in bytes)
        {
            crc ^= value;
            for (var bit = 0; bit < 8; bit++) crc = (crc >> 1) ^ (0xedb88320u & (0u - (crc & 1)));
        }
        return ~crc;
    }
}
