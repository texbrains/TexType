using System;

namespace TexType.Shared;

/// <summary>
/// The few settings the add-ins act on, read from the app's settings (core/settings, user.rs): the format a new
/// equation is inserted in, whether double-clicking a MathType equation opens TexType's editor, and the number format
/// of a document without numbers. A setting the answer leaves out has its default, as in the app.
/// </summary>
public sealed record SettingsView(EquationFormat InsertFormat, bool MathTypeDoubleClickOpensEditor, NumberFormat NumberFormat)
{
    public static readonly SettingsView Default = new(EquationFormat.WordEquation, true, NumberFormat.ChapterDot);

    public static SettingsView From(UserSettings answer)
    {
        var settings = answer.Settings;
        try
        {
            var format = settings.TryGet("insertFormat", out var value)
                ? MessageJson.EquationFormatOf(value, "insertFormat")
                : Default.InsertFormat;
            var opensEditor = settings.TryGet("mathtypeDoubleClickOpensEditor", out var flag)
                ? flag as bool? ?? throw new FormatException("'mathtypeDoubleClickOpensEditor' is not true or false")
                : Default.MathTypeDoubleClickOpensEditor;
            var numberFormat = settings.TryGet("numberFormat", out var number)
                ? MessageJson.NumberFormatOf(number, "numberFormat")
                : Default.NumberFormat;
            return new SettingsView(format, opensEditor, numberFormat);
        }
        catch (FormatException error)
        {
            throw new ProtocolException($"the app sent settings this add-in does not know: {error.Message}");
        }
    }
}
