using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Xml;
using System.Xml.Linq;
using Microsoft.Office.Interop.PowerPoint;

namespace TexType.PowerPoint;

/// <summary>
/// The saved XML of a slide's text, read from a copy of the presentation (<c>SaveCopyAs</c>: PowerPoint's object model
/// does not export an equation, and the copy leaves the clipboard and the presentation alone; about 0.1 s for a 116 MB
/// deck). A text host is a shape's text (its <c>p:sp</c>) or a table cell's (its <c>a:tc</c>). PowerPoint
/// saves a text shape or table holding an equation twice, an <c>a14</c> choice and an older-host fallback under the
/// same shape id; the choice is the one read.
/// </summary>
internal static class SlideXml
{
    private static readonly XNamespace P = "http://schemas.openxmlformats.org/presentationml/2006/main";
    private static readonly XNamespace A = "http://schemas.openxmlformats.org/drawingml/2006/main";
    private static readonly XNamespace M = "http://schemas.openxmlformats.org/officeDocument/2006/math";
    private static readonly XNamespace R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    private static readonly XNamespace Rel = "http://schemas.openxmlformats.org/package/2006/relationships";
    private static readonly XNamespace Mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    private static readonly XNamespace A14 = "http://schemas.microsoft.com/office/drawing/2010/main";

    /// <summary>The saved text of <paramref name="host"/> on the slide with <paramref name="slideId"/>.</summary>
    public static XElement Text(Presentation presentation, int slideId, TextHost host)
    {
        using var copy = new Snapshot(presentation);
        return copy.Text(host);
    }

    /// <summary>
    /// One saved copy of the presentation, for reading many texts and objects from it (a conversion reads everything it
    /// converts from one copy); the copy is deleted when disposed.
    /// </summary>
    public sealed class Snapshot : IDisposable
    {
        private readonly string path = Path.Combine(Path.GetTempPath(), $"slide-copy-{Guid.NewGuid():N}.pptx");
        private readonly System.Collections.Generic.Dictionary<int, XDocument> slides = [];
        private readonly Stream stream;

        public Snapshot(Presentation presentation)
        {
            presentation.SaveCopyAs(path, PpSaveAsFileType.ppSaveAsOpenXMLPresentation);
            stream = File.OpenRead(path);
            Archive = new ZipArchive(stream, ZipArchiveMode.Read);
        }

        public ZipArchive Archive { get; }

        /// <summary>The saved text of a text host.</summary>
        public XElement Text(TextHost host)
        {
            if (!slides.TryGetValue(host.SlideId, out var slide)) slides[host.SlideId] = slide = Slide(Archive, host.SlideId);
            return Host(slide, host);
        }

        public void Dispose()
        {
            Archive.Dispose();
            stream.Dispose();
            try { File.Delete(path); }
            catch (IOException) { /* a temporary copy left behind */ }
        }
    }

    /// <summary>The equations of a saved text, in order.</summary>
    public static XElement[] Equations(XElement text) => text.Descendants(M + "oMath").ToArray();

    /// <summary>The math zone (<c>a14:m</c>) holding <paramref name="equation"/>.</summary>
    public static XElement Zone(XElement equation) =>
        equation.Ancestors(A14 + "m").FirstOrDefault()
        ?? throw new InvalidDataException("The equation is not in a PowerPoint math zone.");

    /// <summary>
    /// What identifies the text as the author left it: its XML without the proofing results PowerPoint updates by
    /// itself while idle (spelling and smart-tag checks change <c>dirty</c>, <c>err</c> and <c>smtClean</c>).
    /// </summary>
    public static string Fingerprint(XElement text)
    {
        var copy = new XElement(text);
        foreach (var properties in copy.DescendantsAndSelf().Where(element =>
                     element.Name.Namespace == A && element.Name.LocalName is "rPr" or "defRPr" or "endParaRPr"))
        {
            properties.Attribute("dirty")?.Remove();
            properties.Attribute("err")?.Remove();
            properties.Attribute("smtClean")?.Remove();
        }
        using var hash = SHA256.Create();
        return Convert.ToBase64String(hash.ComputeHash(Encoding.UTF8.GetBytes(copy.ToString(SaveOptions.DisableFormatting))));
    }

    private static XDocument Slide(ZipArchive archive, int slideId)
    {
        var slide = Read(archive, "ppt/presentation.xml").Descendants(P + "sldId")
            .SingleOrDefault(element => (int?)element.Attribute("id") == slideId)
            ?? throw new InvalidOperationException(Shared.Texts.EquationChanged);
        var id = (string?)slide.Attribute(R + "id");
        var relationship = Read(archive, "ppt/_rels/presentation.xml.rels").Descendants(Rel + "Relationship")
            .SingleOrDefault(element => (string?)element.Attribute("Id") == id)
            ?? throw new InvalidDataException("The slide's relationship is missing.");
        var target = (string?)relationship.Attribute("Target") ?? throw new InvalidDataException("The slide has no part.");
        if ((string?)relationship.Attribute("TargetMode") == "External") throw new InvalidDataException("The slide is external.");
        var uri = new Uri(new Uri("https://package.invalid/ppt/presentation.xml"), target);
        if (uri.Host != "package.invalid") throw new InvalidDataException("The slide's part is outside the package.");
        return Read(archive, Uri.UnescapeDataString(uri.AbsolutePath.TrimStart('/')));
    }

    private static XElement Host(XDocument slide, TextHost host)
    {
        if (!host.IsCell)
        {
            return slide.Descendants(P + "sp").Where(element =>
                    (int?)element.Element(P + "nvSpPr")?.Element(P + "cNvPr")?.Attribute("id") == host.ShapeId
                    && element.Element(P + "txBody") is not null)
                .Where(Active).SingleOrDefault()
                ?? throw new InvalidOperationException(Shared.Texts.EquationChanged);
        }
        var frame = slide.Descendants(P + "graphicFrame").Where(element =>
                (int?)element.Element(P + "nvGraphicFramePr")?.Element(P + "cNvPr")?.Attribute("id") == host.ShapeId
                && element.Descendants(A + "tbl").Any())
            .Where(Active).SingleOrDefault()
            ?? throw new InvalidOperationException(Shared.Texts.EquationChanged);
        // each row holds one a:tc per grid column (merged ones too), in the order of Table.Cell(row, column)
        var cell = frame.Descendants(A + "tbl").Single().Elements(A + "tr").ElementAtOrDefault(host.Row - 1)
            ?.Elements(A + "tc").ElementAtOrDefault(host.Column - 1);
        return cell?.Element(A + "txBody") is null ? throw new InvalidOperationException(Shared.Texts.EquationChanged) : cell;
    }

    // Whether the element is in the branch PowerPoint shows: not in a fallback of mc:AlternateContent. Only the single
    // a14 choice PowerPoint writes for math is known; anything else is refused rather than read from the wrong branch.
    private static bool Active(XElement element)
    {
        foreach (var branch in element.Ancestors().Where(ancestor => ancestor.Parent?.Name == Mc + "AlternateContent"))
        {
            var choices = branch.Parent!.Elements(Mc + "Choice").ToArray();
            if (choices.Length != 1)
                throw new InvalidDataException("The shape is saved with several compatibility choices.");
            var requires = ((string?)choices[0].Attribute("Requires") ?? string.Empty)
                .Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries);
            if (requires.Length == 0 || requires.Any(prefix => choices[0].GetNamespaceOfPrefix(prefix) != A14))
                throw new InvalidDataException("The shape is saved in a compatibility form TexType does not read.");
            if (!ReferenceEquals(branch, choices[0])) return false;
        }
        return true;
    }

    private static XDocument Read(ZipArchive archive, string part)
    {
        var entry = archive.GetEntry(part) ?? throw new InvalidDataException("The saved presentation has no " + part);
        using var stream = entry.Open();
        using var reader = XmlReader.Create(stream, new XmlReaderSettings
        {
            DtdProcessing = DtdProcessing.Prohibit,
            XmlResolver = null,
            MaxCharactersInDocument = 64 * 1024 * 1024,
        });
        return XDocument.Load(reader, LoadOptions.PreserveWhitespace);
    }
}
