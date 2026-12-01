using System;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Writes an equation into the document by importing a package that holds only the equation, so nothing around it
/// is touched: over an old equation's exact range, or at a caret in text.
/// </summary>
internal static class EquationWriter
{
    // WPS keeps an equation that is alone in its package paragraph a display equation; a word joiner after it keeps
    // an inline one inline during the import and is deleted right after.
    private const string WpsInlineSeparator = "\u2060";

    /// <summary>
    /// Writes <paramref name="equation"/> over <paramref name="at"/> (an equation's range, or a collapsed caret outside
    /// equations) as an equation of <paramref name="type"/>; returns its range. With no type the host decides, as for
    /// an equation typed there: inline among text, display alone in its paragraph.
    /// </summary>
    public static Range Write(Range at, XElement equation, WdOMathType? type)
    {
        var start = at.Start;
        // Alone in its package paragraph, WPS makes every imported equation display: the separator undoes that
        // where the equation is not alone in the document's paragraph either.
        var wpsInline = OfficeHost.IsWps
            && (type == WdOMathType.wdOMathInline || type is null && !AloneInParagraph(at));

        using var pending = XmlImport.ReplaceRange(
            at, EquationXml.SingleEquationPackage(equation, wpsInline ? WpsInlineSeparator : null));

        OMath? math = Imported(at, ref start);
        try
        {
            if (wpsInline)
            {
                RemoveAfter(math, WpsInlineSeparator);
                ComObjects.Release(math);
                math = null;
                math = EquationLocator.Imported(at, start);
            }
            // First the paragraph is whole again: alone in a paragraph broken by the import, the equation is display,
            // and forcing it inline there makes Word add a space after it.
            if (Finish(math, pending))
            {
                ComObjects.Release(math);
                math = null;
                math = EquationLocator.Imported(at, start);
            }
            // WPS makes an inline equation alone in its paragraph display and adds a space when it is forced back;
            // that is left to WPS, as Word's own choice is.
            if (type is { } wanted && math.Type != wanted && (wanted == WdOMathType.wdOMathDisplay || !OfficeHost.IsWps))
                math.Type = wanted;
            return math.Range;
        }
        finally
        {
            ComObjects.Release(math);
        }
    }

    // The equation the import made at `start`. WPS recounts the document's SEQ fields when an import brings new ones,
    // which can change the text before the place (MathType numbers written again; 12.1.0.29690, measured: 47 characters
    // in a 200-formula document); the target range moved with it, so its place is the import's then.
    private static OMath Imported(Range at, ref int start)
    {
        try
        {
            return EquationLocator.Imported(at, start);
        }
        catch (InvalidOperationException) when (OfficeHost.IsWps && at.Start != start)
        {
            start = at.Start;
            return EquationLocator.Imported(at, start);
        }
    }

    // Whether the paragraph of `range` holds nothing besides it (its mark aside).
    private static bool AloneInParagraph(Range range)
    {
        var paragraph = RangeQueries.ParagraphOf(range);
        try
        {
            var around = RangeQueries.TextAt(range, paragraph.Start, range.Start)
                + RangeQueries.TextAt(range, range.End, paragraph.End);
            return around.Trim('\r', '\a').Length == 0;
        }
        finally
        {
            ComObjects.Release(paragraph);
        }
    }

    private static void RemoveAfter(OMath math, string text)
    {
        var range = math.Range;
        var after = RangeQueries.At(range, range.End, range.End + 1);
        try
        {
            if (after.Text != text)
                throw new InvalidOperationException("WPS did not keep the separator after the imported inline equation.");
            after.Delete();
        }
        finally
        {
            ComObjects.Release(after);
            ComObjects.Release(range);
        }
    }

    private static bool Finish(OMath math, XmlImport.Pending pending)
    {
        var range = math.Range;
        try { return XmlImport.Finish(range, pending); }
        finally { ComObjects.Release(range); }
    }
}
