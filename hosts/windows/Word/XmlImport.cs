using System;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Range.InsertXML of a one-paragraph package over a range inside a paragraph, with the same result in Word and WPS
/// Writer: the paragraph stays one paragraph, with its own formatting.
/// <list type="bullet">
/// <item>WPS (measured on 12.1.0.28488) imports the package's last paragraph mark unless the package paragraph
/// carries w:doNotImportParagraphEnd, which WPS writes into its own partial exports.</item>
/// <item>Word drops that mark at a paragraph's end, but imports it in some other places (before text, at the end of
/// a table cell, before a field: there after the field's hidden start; Word 16, measured) by no rule that can be
/// read beforehand. So the import's result is read: it changes only the target's paragraph, so the characters
/// after that paragraph stay the same; if the paragraph of the imported content now ends before them, the mark came
/// with the package and is deleted.</item>
/// <item>Word gives the paragraph the package paragraph's formatting, wherever the content lands (a heading became
/// Normal; copying the paragraph's properties into the package does not keep its style, which the package does not
/// define; Word 16, measured). So the paragraph's formatting is taken before the import and given back after it,
/// which leaves its properties exactly as they were.</item>
/// </list>
/// </summary>
internal static class XmlImport
{
    /// <summary>What an import needs to finish: what followed the target's paragraph, and its formatting.</summary>
    public sealed class Pending(int afterParagraph, ParagraphFormat? format) : IDisposable
    {
        public int AfterParagraph { get; } = afterParagraph;
        public ParagraphFormat? Format { get; } = format;

        public void Dispose() => ComObjects.Release(Format);
    }

    /// <summary>Imports <paramref name="package"/> over <paramref name="range"/> (not ending with its paragraph's mark).</summary>
    public static Pending ReplaceRange(Range range, XDocument package)
    {
        var paragraph = RangeQueries.ParagraphOf(range);
        Pending pending;
        try
        {
            // WPS: whether it needs the formatting given back is not measured yet (step 7d)
            pending = new Pending(range.StoryLength - paragraph.End, OfficeHost.IsWps ? null : SavedFormat(paragraph));
        }
        finally
        {
            ComObjects.Release(paragraph);
        }
        if (OfficeHost.IsWps)
        {
            var packageParagraph = EquationXml.MainBody(package).Element(EquationXml.W + "p")!;
            var properties = packageParagraph.Element(EquationXml.W + "pPr");
            if (properties is null) packageParagraph.AddFirst(properties = new XElement(EquationXml.W + "pPr"));
            properties.Add(new XElement(EquationXml.W + "doNotImportParagraphEnd"));
        }
        range.InsertXML(EquationXml.Write(package));
        return pending;
    }

    /// <summary>
    /// Makes the paragraph of <paramref name="imported"/> (the imported content) whole again, with its own formatting;
    /// true when a paragraph mark was deleted (the content's ranges must be found again then).
    /// </summary>
    public static bool Finish(Range imported, Pending pending)
    {
        var rejoined = RejoinParagraph(imported, pending.AfterParagraph);
        if (pending.Format is not null)
        {
            var paragraph = RangeQueries.ParagraphOf(imported);
            try { paragraph.ParagraphFormat = pending.Format; }
            finally { ComObjects.Release(paragraph); }
        }
        return rejoined;
    }

    private static ParagraphFormat SavedFormat(Range paragraph)
    {
        var format = paragraph.ParagraphFormat;
        try { return format.Duplicate; }
        finally { ComObjects.Release(format); }
    }

    private static bool RejoinParagraph(Range imported, int afterParagraph)
    {
        var paragraph = RangeQueries.ParagraphOf(imported);
        try
        {
            if (imported.StoryLength - paragraph.End == afterParagraph) return false;
            var end = paragraph.End;
            if (RangeQueries.TextAt(imported, end - 1, end) != "\r")
                throw new InvalidOperationException("The import broke the paragraph somewhere else than at a paragraph mark.");
            var mark = RangeQueries.At(imported, end - 1, end);
            try { mark.Delete(); }
            finally { ComObjects.Release(mark); }
            return true;
        }
        finally
        {
            ComObjects.Release(paragraph);
        }
    }
}
