using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Xml;
using System.Xml.Linq;
using Microsoft.Office.Interop.PowerPoint;

namespace TexType.PowerPoint;

/// <summary>
/// MathType objects in presentation files. A new one is written into a staging presentation as the markup PowerPoint
/// saves for a MathType equation (a graphic frame with an embedded <c>Equation.DSMT4</c> object and its picture), which
/// PowerPoint loads without starting any OLE server, so it works whether or not MathType is installed (pasting the
/// object would start MathType). An existing one is read from a saved copy of the presentation, found by its slide and
/// shape id (shape names are not unique), without starting MathType.
/// </summary>
internal static class MathTypePackage
{
    private static readonly XNamespace P = "http://schemas.openxmlformats.org/presentationml/2006/main";
    private static readonly XNamespace A = "http://schemas.openxmlformats.org/drawingml/2006/main";
    private static readonly XNamespace R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    private static readonly XNamespace Rel = "http://schemas.openxmlformats.org/package/2006/relationships";
    private static readonly XNamespace ContentTypes = "http://schemas.openxmlformats.org/package/2006/content-types";
    private const string OleRelationship = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject";
    private const string ImageRelationship = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
    private const string ProgId = "Equation.DSMT4";

    /// <summary>The name of the rectangle a staging slide holds where the equation goes.</summary>
    public const string Placeholder = "MathType staging placeholder";

    /// <summary>A MathType object read from a slide: its storage, and the size its picture has at 100 %.</summary>
    public sealed record Equation(byte[] Object, float NaturalWidthPt, float NaturalHeightPt);

    /// <summary>The MathType object of the shape with <paramref name="shapeId"/> on the slide with <paramref name="slideId"/>.</summary>
    public static Equation Read(Presentation presentation, int slideId, int shapeId)
    {
        using var copy = new SlideXml.Snapshot(presentation);
        return Read(copy, slideId, shapeId);
    }

    /// <summary>The MathType object of a shape, from a saved copy of the presentation.</summary>
    public static Equation Read(SlideXml.Snapshot copy, int slideId, int shapeId)
    {
        {
            var archive = copy.Archive;
            const string presentationPart = "ppt/presentation.xml";
            var slide = ReadXml(archive, presentationPart).Descendants(P + "sldId")
                .SingleOrDefault(element => (int?)element.Attribute("id") == slideId)
                ?? throw new InvalidOperationException(Shared.Texts.EquationChanged);
            var slidePart = Target(archive, presentationPart, (string?)slide.Attribute(R + "id"));
            var frame = ReadXml(archive, slidePart).Descendants(P + "graphicFrame")
                .FirstOrDefault(element => (int?)element.Element(P + "nvGraphicFramePr")?.Element(P + "cNvPr")?.Attribute("id") == shapeId)
                ?? throw new InvalidOperationException(Shared.Texts.EquationChanged);
            var ole = frame.Descendants(P + "oleObj").FirstOrDefault()
                ?? throw new InvalidDataException("The MathType object has no storage.");
            if (ole.Element(P + "link") is not null) throw new InvalidOperationException(Shared.Texts.LinkedMathType);
            var entry = archive.GetEntry(Target(archive, slidePart, (string?)ole.Attribute(R + "id")))
                ?? throw new InvalidDataException("The MathType object's storage is missing.");
            if (entry.Length is <= 0 or > 64 * 1024 * 1024) throw new InvalidDataException("The MathType object's storage has an invalid size.");
            using var stream = entry.Open();
            using var buffer = new MemoryStream();
            stream.CopyTo(buffer);
            return new Equation(buffer.ToArray(),
                (float)((double?)ole.Attribute("imgW") ?? 0) / 12700f, (float)((double?)ole.Attribute("imgH") ?? 0) / 12700f);
        }
    }

    /// <summary>
    /// Replaces the staging placeholder on the first slide of the staging package <paramref name="path"/> with a MathType
    /// object: its storage <paramref name="storage"/>, its picture <paramref name="picture"/> (a placeable WMF), at
    /// its natural size (<paramref name="widthPt"/> by <paramref name="heightPt"/>, whatever the placeholder's size).
    /// </summary>
    public static void Write(string path, byte[] storage, byte[] picture, double widthPt, double heightPt)
    {
        using var file = File.Open(path, FileMode.Open, FileAccess.ReadWrite);
        using var archive = new ZipArchive(file, ZipArchiveMode.Update);
        const string presentationPart = "ppt/presentation.xml";
        var first = ReadXml(archive, presentationPart).Descendants(P + "sldId").FirstOrDefault()
            ?? throw new InvalidDataException("The staging presentation has no slide.");
        var slidePart = Target(archive, presentationPart, (string?)first.Attribute(R + "id"));
        var slash = slidePart.LastIndexOf('/');
        var relsPart = slidePart.Substring(0, slash + 1) + "_rels/" + slidePart.Substring(slash + 1) + ".rels";
        var slide = ReadXml(archive, slidePart);
        var relationships = ReadXml(archive, relsPart);
        var placeholder = slide.Descendants(P + "sp").SingleOrDefault(shape =>
                (string?)shape.Element(P + "nvSpPr")?.Element(P + "cNvPr")?.Attribute("name") == Placeholder)
            ?? throw new InvalidDataException("The staging placeholder is missing.");
        var id = (string?)placeholder.Element(P + "nvSpPr")!.Element(P + "cNvPr")!.Attribute("id") ?? "2";
        var transform = new XElement(A + "xfrm",
            new XElement(A + "off", new XAttribute("x", "0"), new XAttribute("y", "0")),
            new XElement(A + "ext", new XAttribute("cx", Emu(widthPt)), new XAttribute("cy", Emu(heightPt))));
        var used = new HashSet<string>(relationships.Root!.Elements(Rel + "Relationship")
            .Select(item => (string?)item.Attribute("Id") ?? string.Empty), StringComparer.Ordinal);
        string NewId(string stem)
        {
            var n = 1;
            while (used.Contains(stem + n)) n++;
            used.Add(stem + n);
            return stem + n;
        }
        string NewPart(string folder, string stem, string extension)
        {
            var n = 1;
            while (archive.GetEntry($"ppt/{folder}/{stem}{n}.{extension}") is not null) n++;
            return $"ppt/{folder}/{stem}{n}.{extension}";
        }
        static string Emu(double points) => Math.Max(1L, (long)Math.Round(points * 12700d)).ToString(System.Globalization.CultureInfo.InvariantCulture);
        var storagePart = NewPart("embeddings", "oleObject", "bin");
        var picturePart = NewPart("media", "image", "wmf");
        var storageId = NewId("rIdOle");
        var pictureId = NewId("rIdPicture");
        relationships.Root.Add(
            new XElement(Rel + "Relationship", new XAttribute("Id", storageId), new XAttribute("Type", OleRelationship),
                new XAttribute("Target", "../" + storagePart.Substring(4))),
            new XElement(Rel + "Relationship", new XAttribute("Id", pictureId), new XAttribute("Type", ImageRelationship),
                new XAttribute("Target", "../" + picturePart.Substring(4))));
        placeholder.ReplaceWith(new XElement(P + "graphicFrame",
            new XElement(P + "nvGraphicFramePr",
                new XElement(P + "cNvPr", new XAttribute("id", id), new XAttribute("name", "Equation")),
                new XElement(P + "cNvGraphicFramePr", new XElement(A + "graphicFrameLocks", new XAttribute("noChangeAspect", "1"))),
                new XElement(P + "nvPr")),
            new XElement(P + "xfrm", transform.Elements()),
            new XElement(A + "graphic",
                new XElement(A + "graphicData", new XAttribute("uri", "http://schemas.openxmlformats.org/presentationml/2006/ole"),
                    new XElement(P + "oleObj",
                        new XAttribute("name", "Equation"), new XAttribute(R + "id", storageId),
                        new XAttribute("imgW", Emu(widthPt)), new XAttribute("imgH", Emu(heightPt)),
                        new XAttribute("progId", ProgId),
                        new XElement(P + "embed"),
                        new XElement(P + "pic",
                            new XElement(P + "nvPicPr",
                                new XElement(P + "cNvPr", new XAttribute("id", "0"), new XAttribute("name", string.Empty)),
                                new XElement(P + "cNvPicPr"), new XElement(P + "nvPr")),
                            new XElement(P + "blipFill",
                                new XElement(A + "blip", new XAttribute(R + "embed", pictureId)),
                                new XElement(A + "stretch", new XElement(A + "fillRect"))),
                            new XElement(P + "spPr",
                                new XElement(transform),
                                new XElement(A + "prstGeom", new XAttribute("prst", "rect"), new XElement(A + "avLst")))))))));
        var types = ReadXml(archive, "[Content_Types].xml");
        foreach (var (extension, type) in new[] { ("bin", "application/vnd.openxmlformats-officedocument.oleObject"), ("wmf", "image/x-wmf") })
        {
            if (!types.Root!.Elements(ContentTypes + "Default").Any(item =>
                    string.Equals((string?)item.Attribute("Extension"), extension, StringComparison.OrdinalIgnoreCase)))
                types.Root.AddFirst(new XElement(ContentTypes + "Default", new XAttribute("Extension", extension), new XAttribute("ContentType", type)));
        }
        WriteXml(archive, slidePart, slide);
        WriteXml(archive, relsPart, relationships);
        WriteXml(archive, "[Content_Types].xml", types);
        WriteBytes(archive, storagePart, storage);
        WriteBytes(archive, picturePart, picture);
    }

    private static void WriteXml(ZipArchive archive, string part, XDocument document)
    {
        using var buffer = new MemoryStream();
        using (var writer = XmlWriter.Create(buffer, new XmlWriterSettings { Encoding = new System.Text.UTF8Encoding(false) }))
            document.Save(writer);
        WriteBytes(archive, part, buffer.ToArray());
    }

    private static void WriteBytes(ZipArchive archive, string part, byte[] bytes)
    {
        archive.GetEntry(part)?.Delete();
        using var stream = archive.CreateEntry(part).Open();
        stream.Write(bytes, 0, bytes.Length);
    }

    // The part a relationship of an owner part points at.
    private static string Target(ZipArchive archive, string owner, string? id)
    {
        var slash = owner.LastIndexOf('/');
        var rels = owner.Substring(0, slash + 1) + "_rels/" + owner.Substring(slash + 1) + ".rels";
        var relationship = ReadXml(archive, rels).Descendants(Rel + "Relationship")
            .SingleOrDefault(element => (string?)element.Attribute("Id") == id)
            ?? throw new InvalidDataException("A relationship of the presentation is missing.");
        if (string.Equals((string?)relationship.Attribute("TargetMode"), "External", StringComparison.OrdinalIgnoreCase))
            throw new InvalidOperationException(Shared.Texts.LinkedMathType);
        var target = (string?)relationship.Attribute("Target") ?? throw new InvalidDataException("A relationship has no target.");
        var uri = new Uri(new Uri("https://package.invalid/" + owner), target);
        if (uri.Host != "package.invalid") throw new InvalidDataException("A relationship points outside the presentation.");
        return Uri.UnescapeDataString(uri.AbsolutePath.TrimStart('/'));
    }

    private static XDocument ReadXml(ZipArchive archive, string part)
    {
        var entry = archive.GetEntry(part) ?? throw new InvalidDataException("The presentation has no " + part);
        using var stream = entry.Open();
        using var reader = XmlReader.Create(stream, new XmlReaderSettings
        {
            DtdProcessing = DtdProcessing.Prohibit,
            XmlResolver = null,
            MaxCharactersInDocument = 64 * 1024 * 1024,
        });
        return XDocument.Load(reader);
    }
}
