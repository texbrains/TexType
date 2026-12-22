using System;
using System.Collections.Generic;
using System.Linq;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Range.InsertXML of a one-paragraph package over a range inside a paragraph, with the same result in Word and WPS
/// Writer: the paragraph stays one paragraph, with its own formatting.
/// <list type="bullet">
/// <item>WPS (measured on 12.1.0.28488) imports the package's last paragraph mark unless the package paragraph
/// carries w:doNotImportParagraphEnd, which WPS writes into its own partial exports. When the package brings SEQ fields WPS
/// also counts the document's numbers again, so text before the place and after it changes too (12.1.0.28022, measured: one
/// character more in the hidden break of the chapter after it): the range moves with it, and the text after the paragraph
/// says nothing about the import there.</item>
/// <item>Word drops that mark at a paragraph's end, but imports it in some other places (before text, at the end of
/// a table cell, before a field: there after the field's hidden start; Word 16, measured) by no rule that can be
/// read beforehand. So the import's result is read: it changes only the target's paragraph, so the characters
/// after that paragraph stay the same; if the paragraph of the imported content now ends before them, the mark came
/// with the package and is deleted.</item>
/// <item>Word gives the paragraph the package paragraph's formatting, wherever the content lands (a heading became
/// Normal; copying the paragraph's properties into the package does not keep its style, which the package does not
/// define; Word 16, measured). So the paragraph's formatting is taken before the import and given back after it,
/// which leaves its properties exactly as they were. WPS keeps the paragraph's own formatting (12.1.0.29690, measured:
/// a heading with its own indents, spacing and alignment), so there nothing is given back.</item>
/// <item>WPS reads a field instruction inside an equation as math text, both as an import gives it (<c>m:r</c> holding
/// <c>w:instrText</c>) and as Word saves it (<c>m:t</c> in a math run): its "*" becomes U+2217, the code shows as
/// italic letters or the field evaluates wrongly ("Error! Bookmark not defined", a chapter number one too high), and
/// WPS's export of the equation is no longer well-formed XML (12.1.0.29690, measured). It keeps the field when the
/// instruction is normal-text math (<c>m:nor</c>, <c>m:t</c>), so the package's instructions are written so for
/// WPS.</item>
/// </list>
/// </summary>
internal static class XmlImport
{
    /// <summary>
    /// What an import needs to finish: what followed the target's paragraph, and its formatting (neither in WPS);
    /// <see cref="Start"/>: where the imported content begins.
    /// </summary>
    public sealed class Pending(int afterParagraph, ParagraphFormat? format) : IDisposable
    {
        public int AfterParagraph { get; } = afterParagraph;
        public ParagraphFormat? Format { get; } = format;
        public int Start { get; set; }

        public void Dispose() => ComObjects.Release(Format);
    }

    /// <summary>Imports <paramref name="package"/> over <paramref name="range"/> (not ending with its paragraph's mark).</summary>
    public static Pending ReplaceRange(Range range, XDocument package)
    {
        var paragraph = RangeQueries.ParagraphOf(range);
        Pending pending;
        try
        {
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
            InstructionsAsMathText(EquationXml.MainBody(package));
        }
        pending.Start = range.Start;
        range.InsertXML(EquationXml.Write(package));
        if (OfficeHost.IsWps) pending.Start = range.Start;
        return pending;
    }

    /// <summary>
    /// Makes the paragraph of <paramref name="imported"/> (the imported content) whole again, with its own formatting;
    /// true when a paragraph mark was deleted (the content's ranges must be found again then).
    /// </summary>
    public static bool Finish(Range imported, Pending pending)
    {
        if (OfficeHost.IsWps) return false;
        KeepTrackedMark(imported);
        var rejoined = RejoinParagraph(imported, pending.AfterParagraph);
        if (pending.Format is not null)
        {
            var paragraph = RangeQueries.ParagraphOf(imported);
            try { paragraph.ParagraphFormat = pending.Format; }
            finally { ComObjects.Release(paragraph); }
        }
        return rejoined;
    }

    /// <summary>
    /// WPS's form of every field instruction inside the equations of <paramref name="scope"/>: a normal-text math run
    /// (<c>m:nor</c>, <c>m:t</c>). True when an instruction was in another form.
    /// </summary>
    public static bool InstructionsAsMathText(XElement scope)
    {
        var changed = false;
        foreach (var equation in scope.DescendantsAndSelf(EquationXml.M + "oMath").Where(math => !math.Ancestors(EquationXml.M + "oMath").Any()))
        {
            // for each open field: whether its result has begun
            var fields = new Stack<bool>();
            foreach (var run in equation.Descendants(EquationXml.M + "r").ToList())
            {
                if (run.Element(EquationXml.W + "fldChar") is { } mark)
                {
                    switch ((string?)mark.Attribute(EquationXml.W + "fldCharType"))
                    {
                        case "begin": fields.Push(false); break;
                        case "separate" when fields.Count > 0: fields.Pop(); fields.Push(true); break;
                        case "end" when fields.Count > 0: fields.Pop(); break;
                    }
                    continue;
                }
                var instruction = run.Element(EquationXml.W + "instrText");
                var inCode = fields.Count > 0 && !fields.Peek();
                if (instruction is null && !(inCode && run.Element(EquationXml.M + "t") is not null)) continue;
                var properties = run.Element(EquationXml.M + "rPr");
                if (properties is null) run.AddFirst(properties = new XElement(EquationXml.M + "rPr"));
                if (properties.Element(EquationXml.M + "nor") is null)
                {
                    // m:nor follows m:lit in the schema's order
                    var nor = new XElement(EquationXml.M + "nor");
                    if (properties.Element(EquationXml.M + "lit") is { } lit) lit.AddAfterSelf(nor);
                    else properties.AddFirst(nor);
                    changed = true;
                }
                if (instruction is not null)
                {
                    instruction.ReplaceWith(new XElement(EquationXml.M + "t", new XAttribute(XNamespace.Xml + "space", "preserve"), instruction.Value));
                    changed = true;
                }
            }
        }
        return changed;
    }

    // With Track Changes on, Word imports the package's paragraph mark also at a paragraph's end and records the
    // paragraph's own mark as deleted (Word 16, measured; with Track Changes off it drops the package's mark there): the
    // deletion is rejected, so the package's mark is the one the paragraph is rejoined without and only the content is
    // a tracked insertion.
    private static void KeepTrackedMark(Range imported)
    {
        var document = imported.Document;
        try
        {
            if (!document.TrackRevisions) return;
            var paragraph = RangeQueries.ParagraphOf(imported);
            var after = RangeQueries.At(imported, imported.End, Math.Min(paragraph.End + 1, imported.StoryLength));
            var revisions = after.Revisions;
            try
            {
                foreach (Revision revision in revisions)
                {
                    var range = revision.Range;
                    try
                    {
                        if (revision.Type == WdRevisionType.wdRevisionDelete && range.Text == "\r") revision.Reject();
                    }
                    finally
                    {
                        ComObjects.Release(range);
                        ComObjects.Release(revision);
                    }
                }
            }
            finally
            {
                ComObjects.Release(revisions);
                ComObjects.Release(after);
                ComObjects.Release(paragraph);
            }
        }
        finally
        {
            ComObjects.Release(document);
        }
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
            // the package's mark goes for good: with Track Changes on, Word would keep it as a tracked deletion (and
            // accepting it would join the paragraph with the next one; Word 16, measured)
            var mark = RangeQueries.At(imported, end - 1, end);
            var document = imported.Document;
            var tracking = document.TrackRevisions;
            try
            {
                if (tracking) document.TrackRevisions = false;
                mark.Delete();
            }
            finally
            {
                if (tracking) document.TrackRevisions = true;
                ComObjects.Release(document);
                ComObjects.Release(mark);
            }
            return true;
        }
        finally
        {
            ComObjects.Release(paragraph);
        }
    }
}
