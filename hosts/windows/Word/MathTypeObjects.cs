using System;
using System.IO;
using Microsoft.Office.Interop.Word;
using Microsoft.Win32;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Finds MathType objects (embedded Equation.DSMT4 objects): the one a selection is, the one an import has just made;
/// and tells whether MathType itself is installed (it may then open its equations on a double-click).
/// </summary>
internal static class MathTypeObjects
{
    private const string MathTypeClass = "{0002CE03-0000-0000-C000-000000000046}";

    /// <summary>
    /// The range of the MathType object <paramref name="selected"/> is (that object and nothing else), or null. An
    /// embedded object is an EMBED field: its range is the whole field, its code hidden.
    /// </summary>
    public static Range? Selected(Range selected)
    {
        var shapes = selected.InlineShapes;
        try
        {
            if (shapes.Count != 1) return null;
            var shape = shapes[1];
            var range = shape.Range;
            try
            {
                if (selected.Start < range.Start || selected.End > range.End || !IsMathType(shape)) return null;
                var found = range;
                range = null;
                return found;
            }
            finally
            {
                ComObjects.Release(range);
                ComObjects.Release(shape);
            }
        }
        finally
        {
            ComObjects.Release(shapes);
        }
    }

    /// <summary>
    /// The range of the MathType object an import at <paramref name="position"/> made: the first embedded object starting
    /// at most a few characters after it (Word may place it behind hidden characters). Its program is not asked: the
    /// import put exactly one object there, before anything that was, and reading an object's ProgID makes Word load it
    /// (35 to 105 ms, Word 16, measured).
    /// </summary>
    public static Range Imported(Range story, int position)
    {
        var caret = RangeQueries.At(story, position, position);
        var paragraph = RangeQueries.ParagraphOf(caret);
        var probe = RangeQueries.At(story, position, Math.Min(paragraph.End + 2, paragraph.StoryLength));
        var shapes = probe.InlineShapes;
        try
        {
            for (var index = 1; index <= shapes.Count; index++)
            {
                var shape = shapes[index];
                var range = shape.Range;
                try
                {
                    if (range.Start >= position && range.Start - position <= 16 && shape.Type == WdInlineShapeType.wdInlineShapeEmbeddedOLEObject)
                    {
                        var found = range;
                        range = null;
                        return found;
                    }
                }
                finally
                {
                    ComObjects.Release(range);
                    ComObjects.Release(shape);
                }
            }
            throw new InvalidOperationException(Texts.NoObjectCreated);
        }
        finally
        {
            ComObjects.Release(shapes);
            ComObjects.Release(probe);
            ComObjects.Release(paragraph);
            ComObjects.Release(caret);
        }
    }

    /// <summary>
    /// Whether an inline shape is a MathType equation (Equation.DSMT4, or an older Equation.DSMT3): read from its EMBED
    /// field's code. Its OLEFormat.ProgID loads the object (35 to 105 ms each, Word 16, measured: minutes in a thesis of
    /// 631 equations); it is read only where the shape has no field (WPS).
    /// </summary>
    public static bool IsMathType(InlineShape shape)
    {
        if (shape.Type != WdInlineShapeType.wdInlineShapeEmbeddedOLEObject) return false;
        if (FieldCode(shape) is { } code) return code.IndexOf("Equation.DSMT", StringComparison.OrdinalIgnoreCase) >= 0;
        var format = shape.OLEFormat;
        try
        {
            var progId = format.ProgID ?? string.Empty;
            return progId.StartsWith("Equation.DSMT", StringComparison.OrdinalIgnoreCase);
        }
        finally
        {
            ComObjects.Release(format);
        }
    }

    // The code of the shape's EMBED field; null when the host gives the shape none.
    private static string? FieldCode(InlineShape shape)
    {
        Field? field = null;
        Range? code = null;
        try
        {
            field = shape.Field;
            if (field is null) return null;
            code = field.Code;
            return code.Text;
        }
        catch (System.Runtime.InteropServices.COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(code);
            ComObjects.Release(field);
        }
    }

    /// <summary>Whether MathType is installed: its equation class has a server program that exists.</summary>
    public static bool MathTypeInstalled()
    {
        using var key = Registry.ClassesRoot.OpenSubKey($@"CLSID\{MathTypeClass}\LocalServer32");
        var command = key?.GetValue(null) as string;
        if (string.IsNullOrWhiteSpace(command)) return false;
        var program = command!.Trim();
        program = program.StartsWith("\"", StringComparison.Ordinal)
            ? program.Substring(1, Math.Max(0, program.IndexOf('"', 1) - 1))
            : program.Split(' ')[0];
        return File.Exists(program);
    }
}
