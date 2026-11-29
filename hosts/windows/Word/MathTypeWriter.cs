using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Writes a MathType object into the document by importing a package that holds only the object (and, for a new
/// display equation, the tab before it), over an old object's range or at a caret; a new display equation's paragraph
/// then gets MathType's layout (the import gives the paragraph the package paragraph's style); last the object is
/// lowered so its equation's baseline sits on the line's.
/// </summary>
internal static class MathTypeWriter
{
    /// <summary>
    /// Writes the app's object over <paramref name="at"/>; with <paramref name="display"/> as a new display equation in
    /// the empty paragraph there. Returns the object's range.
    /// </summary>
    public static Range Write(Range at, MathTypeFormula edited, MathTypeLayout.Plan? display, NumberFormat? number = null)
    {
        var start = at.Start;
        using var pending = XmlImport.ReplaceRange(at, MathTypePackage.Build(edited, displayTab: display is not null, number));
        var range = MathTypeObjects.Imported(at, start);
        if (XmlImport.Finish(range, pending))
        {
            ComObjects.Release(range);
            range = MathTypeObjects.Imported(at, start);
        }
        if (display is not null) MathTypeLayout.ApplyDisplayParagraph(range, display);
        Lower(range, edited.DepthPt);
        return range;
    }

    // Word places a picture's bottom on the baseline; the part below the equation's baseline goes under it. Word's
    // object model sets the position in whole points (the file keeps half points).
    private static void Lower(Range range, double depthPt)
    {
        if (depthPt is < 0 or > 1584)
            throw new ProtocolException($"the app's MathType picture reaches {depthPt} pt below its baseline");
        var font = range.Font;
        try { font.Position = -(int)Math.Round(depthPt, MidpointRounding.AwayFromZero); }
        finally { ComObjects.Release(font); }
    }
}
