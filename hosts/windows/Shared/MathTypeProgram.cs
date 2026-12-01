using System;
using System.IO;
using Microsoft.Win32;

namespace TexType.Shared;

/// <summary>MathType itself, which may open its equations on a double-click when it is installed.</summary>
public static class MathTypeProgram
{
    private const string EquationClass = "{0002CE03-0000-0000-C000-000000000046}";

    /// <summary>Whether MathType is installed: its equation class has a server program that exists.</summary>
    public static bool Installed()
    {
        using var key = Registry.ClassesRoot.OpenSubKey($@"CLSID\{EquationClass}\LocalServer32");
        var command = key?.GetValue(null) as string;
        if (string.IsNullOrWhiteSpace(command)) return false;
        var program = command!.Trim();
        program = program.StartsWith("\"", StringComparison.Ordinal)
            ? program.Substring(1, Math.Max(0, program.IndexOf('"', 1) - 1))
            : program.Split(' ')[0];
        return File.Exists(program);
    }

    /// <summary>Whether a double-click on a MathType equation opens TexType's editor (else MathType opens it).</summary>
    public static bool EditorOpens(SettingsView settings) => settings.MathTypeDoubleClickOpensEditor || !Installed();
}
