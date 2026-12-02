using System;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using ShapeRange = Microsoft.Office.Interop.PowerPoint.ShapeRange;

namespace TexType.PowerPoint;

/// <summary>
/// MathType objects on slides, each its own shape (a text box holds only text and PowerPoint equations). A new one goes
/// in the middle of the slide in view at its picture's size; an edited one is replaced at the same place and scale,
/// keeping what belongs to the shape (<see cref="ShapeReplacement"/>). The object comes into the slide from a staging
/// presentation (<see cref="MathTypePackage"/>) through the clipboard, the only way PowerPoint takes a shape from
/// another presentation; the user's clipboard is saved and put back.
/// </summary>
internal static class MathTypeShapes
{
    private const int Attempts = 5;

    // The staging presentation as saved (a blank slide holding the placeholder), made once: making it is most of an
    // object's time in WPS
    private static byte[]? stagingTemplate;

    /// <summary>Whether the shape is an embedded MathType object (its class read without starting MathType).</summary>
    public static bool IsMathType(Shape shape)
    {
        try
        {
            if (shape.Type != MsoShapeType.msoEmbeddedOLEObject) return false;
            var format = shape.OLEFormat;
            try { return format.ProgID.StartsWith("Equation.DSMT", StringComparison.OrdinalIgnoreCase); }
            finally { ComObjects.Release(format); }
        }
        catch (COMException)
        {
            return false;
        }
    }

    /// <summary>A new MathType object on the slide at its picture's size (the caller places and releases it).</summary>
    public static Shape Make(Application application, Slide slide, MathTypeFormula formula)
    {
        var shape = Paste(application, slide, formula);
        shape.LockAspectRatio = MsoTriState.msoTrue;
        shape.Width = (float)formula.WidthPt;
        shape.Height = (float)formula.HeightPt;
        return shape;
    }

    /// <summary>A new MathType object in the middle of the slide with <paramref name="slideId"/>, selected.</summary>
    public static void Insert(Application application, Presentation presentation, int slideId, MathTypeFormula formula)
    {
        var slide = Slides.Find(presentation, slideId) ?? throw new InvalidOperationException(Texts.EquationChanged);
        try
        {
            SlideWrite.Run(application, () =>
            {
                var shape = Make(application, slide, formula);
                try
                {
                    Placement.Center(slide, shape);
                    shape.Select();
                }
                finally
                {
                    ComObjects.Release(shape);
                }
            });
        }
        finally
        {
            ComObjects.Release(slide);
        }
    }

    /// <summary>
    /// <paramref name="source"/> replaced by the edited object, at its place and the scale it was shown at
    /// (<paramref name="scale"/>: its size over its picture's natural size), selected.
    /// </summary>
    public static void Replace(Application application, Slide slide, Shape source, MathTypeFormula formula, double scale)
    {
        SlideWrite.Run(application, () =>
        {
            var shape = Paste(application, slide, formula);
            try
            {
                shape.LockAspectRatio = MsoTriState.msoTrue;
                shape.Width = (float)(formula.WidthPt * scale);
                shape.Height = (float)(formula.HeightPt * scale);
                shape.Left = source.Left;
                shape.Top = source.Top;
                ShapeReplacement.Replace(slide, source, shape);
                shape.Select();
            }
            catch
            {
                try { shape.Delete(); }
                catch (COMException) { /* the undo entry takes it back */ }
                throw;
            }
            finally
            {
                ComObjects.Release(shape);
            }
        });
    }

    // The object made in a staging presentation (saved, rewritten as package markup, opened again without a window)
    // and pasted into the slide: the pasted shape (the caller releases it).
    private static Shape Paste(Application application, Slide slide, MathTypeFormula formula)
    {
        var folder = Path.Combine(Path.GetTempPath(), $"mathtype-staging-{Guid.NewGuid():N}");
        Directory.CreateDirectory(folder);
        var presentations = application.Presentations;
        Presentation? staging = null;
        try
        {
            var package = Path.Combine(folder, "equation.pptx");
            File.WriteAllBytes(package, stagingTemplate ??= StagingTemplate(presentations, folder));
            MathTypePackage.Write(package, Convert.FromBase64String(formula.Object), Convert.FromBase64String(formula.Picture),
                formula.WidthPt, formula.HeightPt);
            staging = presentations.Open(package, MsoTriState.msoTrue, MsoTriState.msoFalse, MsoTriState.msoFalse);
            var shapes = staging.Slides[1].Shapes;
            try
            {
                if (shapes.Count != 1) throw new InvalidOperationException(Texts.NoMathTypeCreated);
                var staged = shapes[1];
                try
                {
                    if (!IsMathType(staged)) throw new InvalidOperationException(Texts.NoMathTypeCreated);
                    using (Clipboard.Preserve()) return CopyInto(staged, slide);
                }
                finally
                {
                    ComObjects.Release(staged);
                }
            }
            finally
            {
                ComObjects.Release(shapes);
            }
        }
        finally
        {
            if (staging is not null)
            {
                try { staging.Close(); }
                catch (COMException) { /* closed with PowerPoint */ }
                ComObjects.Release(staging);
            }
            ComObjects.Release(presentations);
            try { Directory.Delete(folder, true); }
            catch (IOException) { /* a temporary folder left behind */ }
        }
    }

    private static byte[] StagingTemplate(Microsoft.Office.Interop.PowerPoint.Presentations presentations, string folder)
    {
        var path = Path.Combine(folder, "staging.pptx");
        var staging = presentations.Add(MsoTriState.msoFalse);
        try
        {
            var slide = staging.Slides.Add(1, PpSlideLayout.ppLayoutBlank);
            var shapes = slide.Shapes;
            var placeholder = shapes.AddShape(MsoAutoShapeType.msoShapeRectangle, 0, 0, 10, 10);
            placeholder.Name = MathTypePackage.Placeholder;
            ComObjects.Release(placeholder);
            ComObjects.Release(shapes);
            ComObjects.Release(slide);
            staging.SaveCopyAs(path, PpSaveAsFileType.ppSaveAsOpenXMLPresentation);
        }
        finally
        {
            try { staging.Close(); }
            catch (COMException) { /* closed with the host */ }
            ComObjects.Release(staging);
        }
        var bytes = File.ReadAllBytes(path);
        File.Delete(path);
        return bytes;
    }

    // Copy renders lazily: a clipboard listener (an input method, a clipboard history) reading the new data keeps the
    // clipboard open until PowerPoint has rendered it on this thread, and Paste then finds it empty. Its requests are
    // served before pasting and between tries.
    private static Shape CopyInto(Shape shape, Slide slide)
    {
        for (var attempt = 1; ; attempt++)
        {
            ShapeRange? pasted = null;
            try
            {
                shape.Copy();
                Clipboard.ServeSentMessages(attempt == 1 ? 40 : 150 * attempt);
                pasted = slide.Shapes.Paste();
                if (pasted.Count == 1) return pasted[1];
                throw new InvalidOperationException(Texts.NoMathTypeCreated);
            }
            catch (COMException error) when (attempt >= Attempts)
            {
                throw new InvalidOperationException($"{error.Message} ({Texts.ClipboardHeldBy(Clipboard.Holder())})", error);
            }
            catch (COMException)
            {
                // tried again
            }
            finally
            {
                ComObjects.Release(pasted);
            }
        }
    }
}
