using System.Text.Json;

namespace TexType.Shared;

/// <summary>
/// The few settings the add-ins act on, read from the app's settings (core/settings, user.rs): the format a new
/// equation is inserted in and whether double-clicking a MathType equation opens TexType's editor. A setting the
/// answer leaves out has its default, as in the app.
/// </summary>
public sealed record SettingsView(EquationFormat InsertFormat, bool MathTypeDoubleClickOpensEditor)
{
    public static readonly SettingsView Default = new(EquationFormat.WordEquation, true);

    public static SettingsView From(UserSettings answer)
    {
        var settings = answer.Settings;
        var format = settings.TryGetProperty("insertFormat", out var value)
            ? JsonSerializer.Deserialize<EquationFormat>(value.GetRawText(), Protocol.Json)
            : Default.InsertFormat;
        var opensEditor = settings.TryGetProperty("mathtypeDoubleClickOpensEditor", out var flag)
            ? flag.GetBoolean()
            : Default.MathTypeDoubleClickOpensEditor;
        return new SettingsView(format, opensEditor);
    }
}
