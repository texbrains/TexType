using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using ShapeRange = Microsoft.Office.Interop.PowerPoint.ShapeRange;
using TextRange = Microsoft.Office.Interop.PowerPoint.TextRange;

namespace TexType.PowerPoint;

/// <summary>Where the text caret or selection is: its text, and its characters there (1-based, PowerPoint's text positions).</summary>
internal readonly record struct CaretText(TextHost Host, int Start, int Length)
{
    /// <summary>
    /// The active window's text caret or selection, read without a saved copy; null when the selection is not in a text.
    /// Throws for a caret in a WPS Presentation table cell, which holds no equation TexType writes.
    /// </summary>
    public static CaretText? Of(Application application)
    {
        if (application.Windows.Count == 0) return null;
        var window = application.ActiveWindow;
        Selection? selection = null;
        ShapeRange? shapes = null;
        Shape? shape = null;
        TextRange? text = null;
        try
        {
            selection = window.Selection;
            if (selection.Type != PpSelectionType.ppSelectionText) return null;
            shapes = selection.ShapeRange;
            if (shapes.Count != 1) return null;
            shape = shapes[1];
            if (OfficeHost.IsWps && shape.HasTable == MsoTriState.msoTrue) throw new InvalidOperationException(Texts.NoTableCellInWps);
            var slide = shape.Parent as Slide;
            if (slide is null) return null;
            TextHost? host;
            try { host = TextHost.Of(slide, shape); }
            finally { ComObjects.Release(slide); }
            if (host is null) return null;
            text = selection.TextRange;
            return new CaretText(host.Value, text.Start, text.Length);
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(text);
            ComObjects.Release(shape);
            ComObjects.Release(shapes);
            ComObjects.Release(selection);
            ComObjects.Release(window);
        }
    }
}

/// <summary>
/// Characters of a text the user has selected or put the caret in (1-based, PowerPoint's text positions), with the
/// text's fingerprint when they were read (<see cref="SlideXml.Fingerprint"/>): before anything is written there the
/// text must still be as it was, so the positions still mean the same characters.
/// </summary>
internal sealed record TextTarget(TextHost Host, int Start, int Length, string Fingerprint)
{
    /// <summary>The characters of <paramref name="caret"/>, with the fingerprint of its text now (a saved copy is read).</summary>
    public static TextTarget Of(Presentation presentation, CaretText caret) => new(caret.Host, caret.Start, caret.Length,
        SlideXml.Fingerprint(SlideXml.Text(presentation, caret.Host.SlideId, caret.Host)));

    /// <summary>The text shape, its text unchanged since it was read (the caller releases it); throws when it changed.</summary>
    public Shape Unchanged(Presentation presentation)
    {
        var shape = Host.Find(presentation) ?? throw new InvalidOperationException(Texts.EquationChanged);
        try
        {
            if (SlideXml.Fingerprint(SlideXml.Text(presentation, Host.SlideId, Host)) != Fingerprint)
                throw new InvalidOperationException(Texts.TextChanged);
            return shape;
        }
        catch
        {
            ComObjects.Release(shape);
            throw;
        }
    }
}
