using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// An equation found in a range: its range (Word moves it along with edits elsewhere), format, type, and its text when
/// it was found (a command that waits for the app writes only over an equation that has not changed meanwhile).
/// </summary>
internal sealed class FoundEquation(Range range, EquationFormat format, bool display) : IDisposable
{
    private readonly string text = range.Text ?? string.Empty;

    public Range Range { get; } = range;
    public EquationFormat Format { get; } = format;
    public bool Display { get; } = display;

    /// <summary>The user deleted or changed the equation since it was found.</summary>
    public bool Changed => (Range.Text ?? string.Empty) != text;

    /// <summary>The equation's export (read now, before any write): what is put back if its write fails.</summary>
    public string Export() => Format == EquationFormat.WordEquation ? ExistingEquation.Export(Range) : Range.WordOpenXML;

    /// <summary>
    /// What the app needs to convert it, from its <paramref name="export"/>, and its size; <paramref name="number"/> for a
    /// numbered equation that becomes a Word equation.
    /// </summary>
    public ConvertEquation Request(string export, EquationNumbering? number) =>
        new(EquationXml.ForApp(export), Format, Display,
            Format == EquationFormat.WordEquation ? EquationLayout.EquationSize(Range) : 12, number);

    public void Dispose() => ComObjects.Release(Range);
}

/// <summary>Finds the equations in a range: Word's own equations and MathType objects, in document order.</summary>
internal static class DocumentEquations
{
    public static List<FoundEquation> In(Range scope)
    {
        var found = WordEquations(scope).ToList();
        found.AddRange(MathTypes(scope));
        return found.OrderBy(equation => equation.Range.Start).ToList();
    }

    /// <summary>
    /// The numbered equations of the main text and maybe others, in document order: every Word equation (a number is
    /// inside it), and the MathType objects of the paragraphs whose field codes hold MathType's number field, found with
    /// Word's Find (the objects of a thesis are not read one by one). In a document that is not searched
    /// (<see cref="FieldSearch.Usable"/>) every MathType object.
    /// </summary>
    public static List<FoundEquation> NumberedCandidates(Document document)
    {
        var content = document.Content;
        try
        {
            if (!FieldSearch.Usable(document)) return In(content);
            var found = WordEquations(content).ToList();
            foreach (var paragraph in FieldSearch.ParagraphsWith(content, content.Start, content.End, "MTPlaceRef"))
            {
                try { found.AddRange(MathTypes(paragraph)); }
                finally { ComObjects.Release(paragraph); }
            }
            return found.OrderBy(equation => equation.Range.Start).ToList();
        }
        finally
        {
            ComObjects.Release(content);
        }
    }

    /// <summary>The MathType objects of a range, in document order.</summary>
    public static List<FoundEquation> MathTypes(Range scope)
    {
        var found = new List<FoundEquation>();
        var shapes = scope.InlineShapes;
        try
        {
            // (one pass: Item(i) walks the list from its start every time)
            foreach (InlineShape shape in shapes)
            {
                try
                {
                    if (!MathTypeObjects.IsMathType(shape)) continue;
                    var range = shape.Range;
                    found.Add(new FoundEquation(range, EquationFormat.MathType, ExistingMathType.IsDisplay(range)));
                }
                finally
                {
                    ComObjects.Release(shape);
                }
            }
        }
        finally
        {
            ComObjects.Release(shapes);
        }
        return found;
    }

    /// <summary>
    /// The Word equations of a range, in document order. Word lists the rows of a matrix (and other nested math zones) as
    /// equations too: only the outermost count.
    /// </summary>
    public static IEnumerable<FoundEquation> WordEquations(Range scope)
    {
        var maths = scope.OMaths;
        var all = new List<(Range Range, bool Display, int Start, int End)>();
        try
        {
            for (var index = 1; index <= maths.Count; index++)
            {
                var math = maths[index];
                try
                {
                    var range = math.Range;
                    all.Add((range, math.Type == WdOMathType.wdOMathDisplay, range.Start, range.End));
                }
                finally
                {
                    ComObjects.Release(math);
                }
            }
        }
        finally
        {
            ComObjects.Release(maths);
        }
        foreach (var (range, display, start, end) in all)
        {
            var nested = all.Any(other => other.Start <= start && end <= other.End && (other.Start, other.End) != (start, end));
            if (nested) ComObjects.Release(range);
            else yield return new FoundEquation(range, EquationFormat.WordEquation, display);
        }
    }
}
