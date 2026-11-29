using System;
using System.Globalization;
using System.Xml.Linq;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// The package a MathType object is imported from: one paragraph holding the object as Word stores an embedded
/// Equation.DSMT4 (w:object with its VML picture shape and o:OLEObject), the picture and the object as binary parts.
/// No MathType program is needed: Word shows the stored picture until someone edits the object.
/// </summary>
internal static class MathTypePackage
{
    private static readonly XNamespace W = EquationXml.W;
    private static readonly XNamespace R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    private static readonly XNamespace O = "urn:schemas-microsoft-com:office:office";
    private static readonly XNamespace V = "urn:schemas-microsoft-com:vml";
    private static readonly XNamespace Package = "http://schemas.microsoft.com/office/2006/xmlPackage";
    private static readonly XNamespace Relationships = "http://schemas.openxmlformats.org/package/2006/relationships";
    public const string ProgId = "Equation.DSMT4";

    /// <summary>
    /// The package for the app's answer; <paramref name="displayTab"/> puts a tab before the object (a display equation
    /// on MathType's centre tab).
    /// </summary>
    public static XDocument Build(MathTypeFormula edited, bool displayTab, NumberFormat? number = null)
    {
        var objectBytes = Decode(edited.Object, "object");
        var picture = Decode(edited.Picture, "picture");
        if (!(edited.WidthPt > 0 && edited.HeightPt > 0))
            throw new ProtocolException($"the app's MathType picture is {edited.WidthPt} x {edited.HeightPt} pt");

        // the shape's identifiers become the document's: a new one for every object, so Word need not renumber them
        var instance = BitConverter.ToUInt32(Guid.NewGuid().ToByteArray(), 0) % 2_000_000_000u;
        var shapeId = "_x0000_i" + (1025u + instance).ToString(CultureInfo.InvariantCulture);
        var objectId = "_" + (1u + instance).ToString(CultureInfo.InvariantCulture);
        string Points(double value) => value.ToString("0.###", CultureInfo.InvariantCulture);

        var wordObject = new XElement(W + "object",
            // the object's own size, in whole points (as MathType's): Word's size when it is reset
            new XAttribute(W + "dxaOrig", OriginalTwips(edited.WidthPt)),
            new XAttribute(W + "dyaOrig", OriginalTwips(edited.HeightPt)),
            PictureShapeType(),
            new XElement(V + "shape",
                new XAttribute("id", shapeId),
                new XAttribute("type", "#_x0000_t75"),
                new XAttribute("style", $"width:{Points(edited.WidthPt)}pt;height:{Points(edited.HeightPt)}pt"),
                new XAttribute(O + "ole", string.Empty),
                new XElement(V + "imagedata", new XAttribute(R + "id", "rId1"), new XAttribute(O + "title", string.Empty))),
            new XElement(O + "OLEObject",
                new XAttribute("Type", "Embed"),
                new XAttribute("ProgID", ProgId),
                new XAttribute("ShapeID", shapeId),
                new XAttribute("DrawAspect", "Content"),
                new XAttribute("ObjectID", objectId),
                new XAttribute(R + "id", "rId2")));
        var paragraph = new XElement(W + "p",
            displayTab ? new XElement(W + "r", new XElement(W + "tab")) : null,
            new XElement(W + "r", wordObject),
            number is not null ? new XElement(W + "r", new XElement(W + "tab")) : null,
            number is { } numbered ? MathTypeNumber.Runs(numbered) : null);
        var document = new XElement(W + "document",
            new XAttribute(XNamespace.Xmlns + "w", W),
            new XAttribute(XNamespace.Xmlns + "r", R),
            new XAttribute(XNamespace.Xmlns + "o", O),
            new XAttribute(XNamespace.Xmlns + "v", V),
            new XElement(W + "body", paragraph, new XElement(W + "sectPr")));

        XElement Relationship(string id, string type, string target) =>
            new(Relationships + "Relationship",
                new XAttribute("Id", id),
                new XAttribute("Type", "http://schemas.openxmlformats.org/officeDocument/2006/relationships/" + type),
                new XAttribute("Target", target));
        XElement XmlPart(string name, string contentType, XElement content) =>
            new(Package + "part",
                new XAttribute(Package + "name", name),
                new XAttribute(Package + "contentType", contentType),
                new XElement(Package + "xmlData", content));
        XElement BinaryPart(string name, string contentType, byte[] bytes) =>
            new(Package + "part",
                new XAttribute(Package + "name", name),
                new XAttribute(Package + "contentType", contentType),
                new XElement(Package + "binaryData", Convert.ToBase64String(bytes)));
        const string RelationshipsType = "application/vnd.openxmlformats-package.relationships+xml";
        return new XDocument(new XElement(Package + "package",
            new XAttribute(XNamespace.Xmlns + "pkg", Package),
            XmlPart("/_rels/.rels", RelationshipsType,
                new XElement(Relationships + "Relationships", Relationship("rId1", "officeDocument", "word/document.xml"))),
            XmlPart("/word/document.xml", "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
                document),
            XmlPart("/word/_rels/document.xml.rels", RelationshipsType,
                new XElement(Relationships + "Relationships",
                    Relationship("rId1", "image", "media/image1.wmf"),
                    Relationship("rId2", "oleObject", "embeddings/oleObject1.bin"))),
            BinaryPart("/word/media/image1.wmf", "image/x-wmf", picture),
            BinaryPart("/word/embeddings/oleObject1.bin", "application/vnd.openxmlformats-officedocument.oleObject",
                objectBytes)));
    }

    private static byte[] Decode(string base64, string what)
    {
        try
        {
            return Convert.FromBase64String(base64);
        }
        catch (FormatException)
        {
            throw new ProtocolException($"the app's MathType {what} is not base64");
        }
    }

    private static int OriginalTwips(double points) =>
        Math.Max(1, (int)Math.Round(points, MidpointRounding.AwayFromZero)) * 20;

    // Word's shape type for a picture (75), as Word writes it for every embedded object.
    private static XElement PictureShapeType()
    {
        XElement Formula(string equation) => new(V + "f", new XAttribute("eqn", equation));
        return new XElement(V + "shapetype",
            new XAttribute("id", "_x0000_t75"),
            new XAttribute("coordsize", "21600,21600"),
            new XAttribute(O + "spt", "75"),
            new XAttribute(O + "preferrelative", "t"),
            new XAttribute("path", "m@4@5l@4@11@9@11@9@5xe"),
            new XAttribute("filled", "f"),
            new XAttribute("stroked", "f"),
            new XElement(V + "stroke", new XAttribute("joinstyle", "miter")),
            new XElement(V + "formulas",
                Formula("if lineDrawn pixelLineWidth 0"),
                Formula("sum @0 1 0"),
                Formula("sum 0 0 @1"),
                Formula("prod @2 1 2"),
                Formula("prod @3 21600 pixelWidth"),
                Formula("prod @3 21600 pixelHeight"),
                Formula("sum @0 0 1"),
                Formula("prod @6 1 2"),
                Formula("prod @7 21600 pixelWidth"),
                Formula("sum @8 21600 0"),
                Formula("prod @7 21600 pixelHeight"),
                Formula("sum @10 21600 0")),
            new XElement(V + "path",
                new XAttribute(O + "extrusionok", "f"),
                new XAttribute("gradientshapeok", "t"),
                new XAttribute(O + "connecttype", "rect")),
            new XElement(O + "lock", new XAttribute(V + "ext", "edit"), new XAttribute("aspectratio", "t")));
    }
}
