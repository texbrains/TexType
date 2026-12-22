using System;

namespace TexType.Shared;

/// <summary>
/// The few settings the add-ins act on, read from the app's settings (core/settings, user.rs): the format a new
/// equation is inserted in, whether double-clicking a MathType equation opens TexType's editor, the number format
/// of a document without numbers, and the language of the texts. A setting the answer leaves out has its default, as
/// in the app.
/// </summary>
public sealed record SettingsView(
    EquationFormat InsertFormat, bool MathTypeDoubleClickOpensEditor, NumberPattern NumberFormat, Language Language)
{
    public static readonly SettingsView Default =
        new(EquationFormat.WordEquation, true, NumberPattern.Of("(#C1.#E1)")!, Language.System);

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
            var numberFormat = settings.TryGet("numberPattern", out var pattern)
                ? NumberPattern.Of(pattern as string ?? string.Empty) ?? throw new FormatException($"'numberPattern' is no number format: {pattern}")
                : Default.NumberFormat;
            var language = settings.TryGet("language", out var name)
                ? LanguageOf(name)
                : Default.Language;
            return new SettingsView(format, opensEditor, numberFormat, language);
        }
        catch (FormatException error)
        {
            throw new ProtocolException($"the app sent settings this add-in does not know: {error.Message}");
        }
    }

    private static Language LanguageOf(object? value) => value switch
    {
        "system" => Language.System,
        "zh" => Language.Zh,
        "en" => Language.En,
        _ => throw new FormatException("'language' is not system, zh or en"),
    };
}

/// <summary>The language setting (core/settings, language.rs).</summary>
public enum Language
{
    System,
    Zh,
    En,
}
