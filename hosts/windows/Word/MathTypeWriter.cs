using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Writes a MathType object into the document by importing a package that holds only the object (and, for a new
/// display equation, the tab before it), over an old object's range or at a caret; a new display equation's paragraph
/// then gets MathType's layout (the import gives the paragraph the package paragraph's style); last the object is
/// lowered so its equation's baseline sits on the line's (the object only, never the field's marks: see Lower).
/// </summary>
internal static class MathTypeWriter
{
    /// <summary>
    /// Writes the app's object over <paramref name="at"/>; with <paramref name="display"/> as a new display equation in
    /// the empty paragraph there. Returns the object's range.
    /// </summary>
    public static Range Write(Range at, MathTypeFormula edited, MathTypeLayout.Plan? display, NumberPattern? number = null)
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

    // Word places a picture's bottom on the baseline; the part below the equation's baseline goes under it. Only the
    // object's own character is lowered (the EMBED field's result): the field's code and end marks stay on the baseline,
    // as MathType leaves them. Text typed after the object takes its format from the end mark, so lowering the whole
    // field lowered that text with the formula and the formula stood above the line. A range with no EMBED field is
    // lowered whole. Word saves the object as one run with the object's position, so after a reopen the whole field is
    // lowered again and text typed right after it sinks, as after MathType's own objects (setting the caret's format
    // instead marks the document changed and adds an undo step, measured). Word's object model sets the position in
    // whole points (the file keeps half points).
    private static void Lower(Range range, double depthPt)
    {
        var position = -(int)Math.Round(depthPt, MidpointRounding.AwayFromZero);
        var result = FieldResult(range);
        Font? font = null;
        try
        {
            if (result is not null)
            {
                font = range.Font;
                font.Position = 0;
                ComObjects.Release(font);
            }
            font = (result ?? range).Font;
            font.Position = position;
        }
        finally
        {
            ComObjects.Release(font);
            ComObjects.Release(result);
        }
    }

    // The one character the EMBED field shows (the object), or null when the range is not one such field.
    private static Range? FieldResult(Range range)
    {
        Fields? fields = null;
        Field? field = null;
        Range? result = null;
        try
        {
            fields = range.Fields;
            if (fields.Count != 1) return null;
            field = fields[1];
            if (field.Type != WdFieldType.wdFieldEmbed) return null;
            result = field.Result;
            if (result.Start < range.Start || result.End > range.End || result.End - result.Start != 1) return null;
            var found = result;
            result = null;
            return found;
        }
        finally
        {
            ComObjects.Release(result);
            ComObjects.Release(field);
            ComObjects.Release(fields);
        }
    }
}
