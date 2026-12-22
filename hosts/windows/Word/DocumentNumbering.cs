using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Text.RegularExpressions;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// A document's equation numbering, kept where Word and MathType keep it, so that numbers inserted without TexType
/// follow it (requirement A13):
/// <list type="bullet">
/// <item>the format in MathType's custom document property <c>MTEquationNumber2</c> (<see cref="NumberPattern"/>;
/// MathType's Insert Number reads it for every new number), with <c>MTCustomEquationNumber</c> for one MathType's dialog
/// has only as its advanced format, and <c>MTEqnNumsOnRight</c>;</item>
/// <item>the series of the Word-equation numbers: the one the document's numbered equations already count in, else
/// Word's caption label for equations (公式, Equation, ...), so that Word's Insert Caption continues it.</item>
/// </list>
/// </summary>
internal static class DocumentNumbering
{
    private const string FormatProperty = "MTEquationNumber2";
    private const string AdvancedProperty = "MTCustomEquationNumber";
    private const string RightProperty = "MTEqnNumsOnRight";
    // msoPropertyTypeBoolean, msoPropertyTypeString
    private const int BooleanProperty = 2;
    private const int StringProperty = 4;

    private static readonly Regex Series = new(
        @"^\s*SEQ\s+(?:""(?<name>[^""]+)""|(?<name>\S+))", RegexOptions.CultureInvariant);

    /// <summary>The document's format, whoever chose it; <paramref name="fallback"/> when it has none a number can be written in.</summary>
    public static NumberPattern Format(Document document, NumberPattern fallback) =>
        CustomProperty(document, FormatProperty) is { } text && NumberPattern.Of(text) is { } format ? format : fallback;

    /// <summary>Writes the format where MathType reads it; numbers on the right, as TexType writes them.</summary>
    public static void SetFormat(Document document, NumberPattern format)
    {
        SetCustomProperty(document, FormatProperty, StringProperty, format.Text);
        SetCustomProperty(document, AdvancedProperty, StringProperty, NumberPattern.MathTypeShows(format.Text).Simple ? null : "1");
        SetCustomProperty(document, RightProperty, BooleanProperty, true);
    }

    /// <summary>
    /// The series of the document's numbered Word equations, else the one its chapter breaks restart (the series the
    /// document was numbered in: Word's caption label can be another one now, such as "Equation" for a document numbered
    /// with "公式"; measured on the dev PC), else Word's caption label for equations.
    /// </summary>
    public static string Label(WordApplication word, Document document)
    {
        var maths = document.OMaths;
        try
        {
            for (var index = 1; index <= maths.Count; index++)
            {
                var math = maths[index];
                var range = math.Range;
                try
                {
                    if (!(range.Text ?? string.Empty).Contains("#")) continue;
                    if (SeriesIn(range) is { } series) return series;
                }
                finally
                {
                    ComObjects.Release(range);
                    ComObjects.Release(math);
                }
            }
        }
        finally
        {
            ComObjects.Release(maths);
        }
        if (EquationBreaks.Series(document) is { } restarted) return restarted;
        // looked up among all labels: WPS (12.1.0.29690) refuses CaptionLabels[id] and CaptionLabels[name]
        var labels = word.CaptionLabels;
        try
        {
            for (var index = 1; index <= labels.Count; index++)
            {
                object at = index;
                var label = labels[ref at];
                try
                {
                    if (label.ID == WdCaptionLabelID.wdCaptionEquation) return label.Name;
                }
                finally
                {
                    ComObjects.Release(label);
                }
            }
            throw new InvalidOperationException("the host has no caption label for equations");
        }
        finally
        {
            ComObjects.Release(labels);
        }
    }

    /// <summary>Whether an equation has a number: a Word equation's is in its OMML, a MathType object's is the field after it.</summary>
    public static bool IsNumbered(FoundEquation equation) => equation.Format == EquationFormat.WordEquation
        ? (equation.Range.Text ?? string.Empty).Contains("#") && SeriesIn(equation.Range) is not null
        : MathTypeNumber.EndOf(equation.Range) is not null;

    /// <summary>
    /// Whether the number of a numbered <paramref name="equation"/> is written in <paramref name="format"/>: the same
    /// counters in the same styles, with the same text around and between them.
    /// </summary>
    public static bool WrittenIn(FoundEquation equation, NumberPattern format)
    {
        if (equation.Format == EquationFormat.MathType) return MathTypeNumber.FormatOf(equation.Range) == format.Text;
        // (each of Word's brackets is a line mark in the equation's text, whichever it is)
        return FormatOf(equation.Range) is { } written && written.Length == format.Text.Length
            && written.Zip(format.Text, (found, wanted) => found == wanted || found == '\r' && "()[]{}".Contains(wanted)).All(same => same);
    }

    // The format a Word equation's number is written in, in MathType's notation; null when it counts in another way.
    private static string? FormatOf(Range equation)
    {
        var format = string.Empty;
        var from = equation.Start;
        var fields = equation.Fields;
        try
        {
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                var result = field.Result;
                try
                {
                    if (Counted.Match(code.Text ?? string.Empty) is not { Success: true } counted
                        || NumberPattern.StyleOf(counted.Groups["style"].Value) is not { } style) return null;
                    var before = RangeQueries.TextAt(equation, from, code.Start - 1);
                    format += (index == 1 ? before.Substring(before.LastIndexOf('#') + 1) : before)
                        + NumberPattern.Token(MathTypeNumber.CounterOf(counted.Groups["name"].Value), style);
                    from = result.End + 1;
                }
                finally
                {
                    ComObjects.Release(result);
                    ComObjects.Release(code);
                    ComObjects.Release(field);
                }
            }
        }
        finally
        {
            ComObjects.Release(fields);
        }
        // the last mark is the end of the equation array
        var after = RangeQueries.TextAt(equation, from, equation.End);
        return format + after.Substring(0, Math.Max(0, after.Length - 1));
    }

    private static readonly Regex Counted = new(@"^\s*SEQ\s+(?:""(?<name>[^""]+)""|(?<name>\S+))\s+(?:\\c\s+)?\\\*\s+(?<style>\w+)");

    /// <summary>The series a numbered Word equation's number counts in (none when it has no TexType or Word number).</summary>
    public static string? SeriesIn(Range equation) => SeriesNames(equation).FirstOrDefault();

    /// <summary>The series other than MathType's that the SEQ fields of <paramref name="range"/> count, in order.</summary>
    public static List<string> SeriesNames(Range range)
    {
        var names = new List<string>();
        var fields = range.Fields;
        try
        {
            for (var index = 1; index <= fields.Count; index++)
            {
                var field = fields[index];
                var code = field.Code;
                try
                {
                    var match = Series.Match(code.Text ?? string.Empty);
                    if (match.Success && match.Groups["name"].Value is not ("MTEqn" or "MTSec" or "MTChap"))
                        names.Add(match.Groups["name"].Value);
                }
                finally
                {
                    ComObjects.Release(code);
                    ComObjects.Release(field);
                }
            }
            return names;
        }
        finally
        {
            ComObjects.Release(fields);
        }
    }

    // Office's DocumentProperties, reached through IDispatch (the interop assemblies of Office's core are not referenced).
    private static string? CustomProperty(Document document, string name)
    {
        object properties = document.CustomDocumentProperties;
        try
        {
            var property = Find(properties, name);
            try { return property is null ? null : Convert.ToString(Get(property, "Value")); }
            finally { ComObjects.Release(property); }
        }
        finally
        {
            ComObjects.Release(properties);
        }
    }

    // Null: the document does not have the property.
    private static void SetCustomProperty(Document document, string name, int type, object? value)
    {
        object properties = document.CustomDocumentProperties;
        object? property = null;
        try
        {
            property = Find(properties, name);
            if (value is null) property?.GetType().InvokeMember("Delete", BindingFlags.InvokeMethod, null, property, null);
            else if (property is not null)
                property.GetType().InvokeMember("Value", BindingFlags.SetProperty, null, property, [value]);
            else
                properties.GetType().InvokeMember("Add", BindingFlags.InvokeMethod, null, properties, [name, false, type, value]);
        }
        finally
        {
            ComObjects.Release(property);
            ComObjects.Release(properties);
        }
    }

    private static object? Find(object properties, string name)
    {
        var count = Convert.ToInt32(Get(properties, "Count"));
        for (var index = 1; index <= count; index++)
        {
            var property = properties.GetType().InvokeMember("Item", BindingFlags.GetProperty, null, properties, [index]);
            if (Convert.ToString(Get(property, "Name")) == name) return property;
            ComObjects.Release(property);
        }
        return null;
    }

    private static object Get(object target, string member) =>
        target.GetType().InvokeMember(member, BindingFlags.GetProperty, null, target, null);
}
