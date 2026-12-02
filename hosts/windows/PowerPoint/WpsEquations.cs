using System;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using ShapeRange = Microsoft.Office.Interop.PowerPoint.ShapeRange;
using TextRange = Microsoft.Office.Interop.PowerPoint.TextRange;

namespace TexType.PowerPoint;

/// <summary>
/// Equations in WPS Presentation, which has neither math zones nor a paste of PowerPoint's equation clipboard package
/// (the earlier add-in's findings, docs/SOURCES.md). An equation is found by matching WPS's saved XML of the text to
/// its live text (<see cref="WpsMathText"/>). One is written by pasting WPS's own copy of it, taken from a windowless
/// scratch presentation that imported a one-slide file holding the equation's paragraph (Slides.InsertFromFile reads
/// equations; the user's presentation never gets a temporary slide). WPS's TextRange.Paste always appends at the end of
/// the text, so the target is selected and the window's own Paste used; nothing is pasted unless WPS selected exactly
/// the target, and the text around the pasted part must be the text that was around the target.
/// </summary>
internal static class WpsEquations
{
    private const int Attempts = 3;

    /// <summary>The equations of a shape's text located in a saved copy the caller has (the text of <paramref name="host"/>).</summary>
    public static (int Start, int Length)[] Zones(Shape shape, SlideXml.Snapshot copy, TextHost host)
    {
        var live = Live(shape);
        if (!WpsMathText.MayContainMath(live)) return [];
        return WpsMathText.Locate(copy.Text(host), live) ?? throw new InvalidOperationException(Texts.WpsEquationsNotLocated);
    }

    /// <summary>The equations of a shape's text: (start, length) of each, in order.</summary>
    public static (int Start, int Length)[] Zones(Shape shape)
    {
        var live = Live(shape);
        if (!WpsMathText.MayContainMath(live)) return [];
        var slide = shape.Parent as Slide ?? throw new InvalidOperationException(Texts.EquationChanged);
        try
        {
            var presentation = (Presentation)(object)slide.Parent;
            try
            {
                return WpsMathText.Locate(SlideXml.Text(presentation, slide.SlideID, new TextHost(slide.SlideID, shape.Id)), live)
                    ?? throw new InvalidOperationException(Texts.WpsEquationsNotLocated);
            }
            finally
            {
                ComObjects.Release(presentation);
            }
        }
        finally
        {
            ComObjects.Release(slide);
        }
    }

    /// <summary>
    /// <paramref name="paragraph"/> (<see cref="EquationPackage.Paragraph"/>) pasted over characters start to start +
    /// length of the shape's text: the pasted characters' start and length. The shape's slide must be in view; the
    /// caller keeps the user's clipboard.
    /// </summary>
    public static (int Start, int Length) Paste(Application application, Shape shape, int start, int length, string paragraph)
    {
        var path = Path.Combine(Path.GetTempPath(), $"equation-slide-{Guid.NewGuid():N}.pptx");
        var presentations = application.Presentations;
        Presentation? scratch = null;
        try
        {
            File.WriteAllBytes(path, WpsEquationSlide.Build(paragraph));
            scratch = presentations.Add(MsoTriState.msoFalse);
            var copied = Copy(scratch, path);
            return PasteCopied(application, shape, start, length, copied);
        }
        finally
        {
            if (scratch is not null)
            {
                try
                {
                    scratch.Saved = MsoTriState.msoTrue;
                    scratch.Close();
                }
                catch (COMException) { /* closed with WPS */ }
                ComObjects.Release(scratch);
            }
            ComObjects.Release(presentations);
            try { File.Delete(path); }
            catch (IOException) { /* a temporary file left behind */ }
        }
    }

    // The imported equation copied: as WPS spells it in text.
    private static string Copy(Presentation scratch, string path)
    {
        var slides = scratch.Slides;
        try
        {
            slides.InsertFromFile(path, 0, 1, 1);
            if (slides.Count != 1) throw new InvalidOperationException(Texts.NoPresentationEquation);
            var shapes = slides[1].Shapes;
            if (shapes.Count != 1) throw new InvalidOperationException(Texts.NoPresentationEquation);
            var text = shapes[1].TextFrame.TextRange;
            try
            {
                if (text.Length == 0) throw new InvalidOperationException(Texts.NoPresentationEquation);
                var spelled = text.Text ?? string.Empty;
                // a clipboard listener (an input method, a clipboard history) holding the clipboard makes the copy fail
                for (var attempt = 1; ; attempt++)
                {
                    try
                    {
                        text.Copy();
                        Clipboard.ServeSentMessages(20);
                        return spelled;
                    }
                    catch (COMException) when (attempt < 5)
                    {
                        Clipboard.ServeSentMessages(100 * attempt);
                    }
                }
            }
            finally
            {
                ComObjects.Release(text);
                ComObjects.Release(shapes);
            }
        }
        finally
        {
            ComObjects.Release(slides);
        }
    }

    private static (int Start, int Length) PasteCopied(Application application, Shape shape, int start, int length, string copied)
    {
        var original = Live(shape);
        if (start < 1 || length < 0 || start - 1 + length > original.Length) throw new InvalidOperationException(Texts.EquationChanged);
        var text = shape.TextFrame.TextRange;
        TextRange? target = null;
        try
        {
            target = original.Length == 0 ? text : text.Characters(start, length);
            target.Select();
        }
        finally
        {
            if (!ReferenceEquals(target, text)) ComObjects.Release(target);
            ComObjects.Release(text);
        }
        RequireSelection(application, shape, start, length);
        // an edit that only restyled its equation pastes the same spelling over itself: the text stays as it was
        var same = copied == original.Substring(start - 1, length);
        for (var attempt = 1; ; attempt++)
        {
            var window = application.ActiveWindow;
            try { window.View.Paste(); }
            catch (COMException) when (attempt < Attempts) { /* tried again */ }
            finally { ComObjects.Release(window); }
            var after = Live(shape);
            if (same || after != original)
            {
                var pasted = after.Length - (original.Length - length);
                if (pasted <= 0 || !after.StartsWith(original.Substring(0, start - 1), StringComparison.Ordinal)
                    || !after.EndsWith(original.Substring(start - 1 + length), StringComparison.Ordinal))
                    throw new InvalidOperationException(Texts.NoPresentationEquation);
                return (start, pasted);
            }
            if (attempt >= Attempts) throw new InvalidOperationException($"{Texts.NoPresentationEquation} ({Texts.ClipboardHeldBy(Clipboard.Holder())})");
            Clipboard.ServeSentMessages(100 * attempt);
        }
    }

    private static void RequireSelection(Application application, Shape shape, int start, int length)
    {
        var window = application.ActiveWindow;
        Selection? selection = null;
        ShapeRange? shapes = null;
        TextRange? selected = null;
        try
        {
            selection = window.Selection;
            if (selection.Type == PpSelectionType.ppSelectionText)
            {
                shapes = selection.ShapeRange;
                selected = selection.TextRange;
                if (shapes.Count == 1 && shapes[1].Id == shape.Id && selected.Start == start && selected.Length == length) return;
            }
            throw new InvalidOperationException(Texts.WpsNotSelected);
        }
        finally
        {
            ComObjects.Release(selected);
            ComObjects.Release(shapes);
            ComObjects.Release(selection);
            ComObjects.Release(window);
        }
    }

    /// <summary>The shape's live text as WPS spells it.</summary>
    public static string Live(Shape shape)
    {
        if (shape.HasTextFrame != MsoTriState.msoTrue) return string.Empty;
        var text = shape.TextFrame.TextRange;
        try { return text.Text ?? string.Empty; }
        finally { ComObjects.Release(text); }
    }
}
