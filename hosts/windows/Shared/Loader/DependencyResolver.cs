using System;
using System.IO;
using System.Reflection;

namespace TexType.Loader;

/// <summary>
/// Loads the add-in's own libraries (TexType.Shared) from the add-in's folder, which Office's process does not search.
/// Compiled into each add-in (it runs before TexType.Shared can be loaded), not into TexType.Shared.
/// Only TexType's: Office loads every COM add-in into one AppDomain, and answering another add-in's request for a
/// library with one of ours would hand it a version it was not built for. For the same reason the add-in ships no
/// library but its own (Shared/Json.cs).
/// </summary>
internal static class DependencyResolver
{
    private static readonly string Folder = Path.GetDirectoryName(typeof(DependencyResolver).Assembly.Location)!;

    public static void Install() => AppDomain.CurrentDomain.AssemblyResolve += Resolve;

    private static Assembly? Resolve(object? sender, ResolveEventArgs args)
    {
        var name = new AssemblyName(args.Name).Name;
        if (!name.StartsWith("TexType.", StringComparison.Ordinal)) return null;
        var path = Path.Combine(Folder, name + ".dll");
        return File.Exists(path) ? Assembly.LoadFrom(path) : null;
    }
}
