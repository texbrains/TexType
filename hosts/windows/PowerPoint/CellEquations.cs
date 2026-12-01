using System;
using System.Runtime.InteropServices;
using System.Threading;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using TextFrame2 = Microsoft.Office.Interop.PowerPoint.TextFrame2;
using TextRange = Microsoft.Office.Interop.PowerPoint.TextRange;

namespace TexType.PowerPoint;

/// <summary>
/// An equation in a table cell. PowerPoint turns an equation pasted into a cell into linear text (its own copy of one
/// too); only typing one there builds it up. So a cell gets its equation the way typing does (the earlier add-in's way,
/// docs/SOURCES.md): PowerPoint's own linear format of the equation, made in a scratch text box right of the slide (where a
/// paste keeps the math), written into the cell and built up by PowerPoint's Insert Equation and Professional commands.
/// The linear format keeps no formatting: colours and run fonts are lost (a documented limit).
/// </summary>
internal static class CellEquations
{
    /// <summary>Writes <paramref name="omml"/> over characters of the cell's text (a display one in its own paragraph).</summary>
    public static void Write(Application application, Shape cell, int start, int length, string omml, double sizePt, bool display)
    {
        var original = Text(cell);
        if (start < 1 || length < 0 || start - 1 + length > original.Length)
            throw new InvalidOperationException(Texts.EquationChanged);
        var linear = Linear(application, cell, omml, sizePt);
        var before = display && start > 1 && original[start - 2] != '\r';
        var after = display && start - 1 + length < original.Length && original[start - 1 + length] != '\r';
        var text = cell.TextFrame.TextRange;
        TextRange? target = null;
        try
        {
            target = text.Characters(start, length);
            // assigned, never deleted: Delete also removes a space next to the text
            target.Text = (before ? "\r" : string.Empty) + linear + (after ? "\r" : string.Empty);
        }
        finally
        {
            ComObjects.Release(target);
            ComObjects.Release(text);
        }
        var at = start + (before ? 1 : 0);
        // the linear text as PowerPoint holds it (an assignment can change characters)
        var written = Text(cell).Length - (original.Length - length) - (before ? 1 : 0) - (after ? 1 : 0);
        if (written <= 0) throw new InvalidOperationException(Texts.NoPresentationEquation);
        Views.Show(application, cell);
        var zone = ZoneAt(cell, at, written);
        if (zone is null)
        {
            Select(cell, at, written);
            Execute(application, "EquationInsertNew");
            zone = ZoneAt(cell, at, written) ?? throw new InvalidOperationException(Texts.NoPresentationEquation);
        }
        Select(cell, zone.Value.Start, zone.Value.Length);
        Execute(application, "EquationProfessional");
        zone = ZoneAt(cell, at, 1) ?? throw new InvalidOperationException(Texts.NoPresentationEquation);
        if (display) Center(cell, zone.Value.Start, zone.Value.Length);
        try { Select(cell, zone.Value.Start + zone.Value.Length, 0); }
        catch (COMException) { /* the equation is written; the caret stays where PowerPoint left it */ }
    }

    // PowerPoint's linear format of the equation, made in a scratch text box right of the slide (never in view).
    private static string Linear(Application application, Shape cell, string omml, double sizePt)
    {
        var slide = cell.Parent as Slide ?? throw new InvalidOperationException(Texts.EquationChanged);
        Shape? box = null;
        try
        {
            var presentation = (Presentation)(object)slide.Parent;
            float right;
            try { right = presentation.PageSetup.SlideWidth + 100; }
            finally { ComObjects.Release(presentation); }
            box = slide.Shapes.AddTextbox(MsoTextOrientation.msoTextOrientationHorizontal, right, 0, 800, 100);
            EquationWriter.IntoText(application, box, 1, 0, omml, sizePt, display: false, zone: null);
            var zone = ZoneAt(box, 1, Text(box).Length) ?? throw new InvalidOperationException(Texts.NoPresentationEquation);
            Select(box, zone.Start, zone.Length);
            Execute(application, "EquationLinearFormat");
            var text = Text(box);
            zone = ZoneAt(box, 1, text.Length) ?? throw new InvalidOperationException(Texts.NoPresentationEquation);
            var linear = zone.Start - 1 + zone.Length <= text.Length ? text.Substring(zone.Start - 1, zone.Length) : string.Empty;
            return linear.Trim().Length == 0 ? throw new InvalidOperationException(Texts.NoPresentationEquation) : linear;
        }
        finally
        {
            if (box is not null)
            {
                try { box.Delete(); }
                catch (COMException) { /* the undo entry takes it back */ }
            }
            ComObjects.Release(box);
            ComObjects.Release(slide);
        }
    }

    private static void Center(Shape cell, int start, int length)
    {
        var text = cell.TextFrame.TextRange;
        TextRange? equation = null;
        try
        {
            equation = text.Characters(start, length);
            var paragraph = equation.ParagraphFormat;
            paragraph.Alignment = PpParagraphAlignment.ppAlignCenter;
            paragraph.Bullet.Visible = MsoTriState.msoFalse;
            ComObjects.Release(paragraph);
        }
        catch (COMException)
        {
            // the equation is written; its paragraph keeps PowerPoint's alignment
        }
        finally
        {
            ComObjects.Release(equation);
            ComObjects.Release(text);
        }
    }

    // The math zone of the text overlapping characters start to start + length.
    private static (int Start, int Length)? ZoneAt(Shape shape, int start, int length)
    {
        TextFrame2? frame = null;
        TextRange2? text = null, all = null;
        try
        {
            frame = shape.TextFrame2;
            text = frame.TextRange;
            all = text.MathZones[-1, -1];
            for (var index = 1; index <= all.Count; index++)
            {
                var zone = text.MathZones[index, 1];
                try
                {
                    if (zone.Start < start + Math.Max(1, length) && zone.Start + zone.Length > start) return (zone.Start, zone.Length);
                }
                finally
                {
                    ComObjects.Release(zone);
                }
            }
            return null;
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(all);
            ComObjects.Release(text);
            ComObjects.Release(frame);
        }
    }

    // PowerPoint's ribbon commands act on the selection once PowerPoint has taken it in.
    private static void Select(Shape shape, int start, int length)
    {
        var text = shape.TextFrame.TextRange;
        TextRange? range = null;
        try
        {
            range = text.Characters(start, length);
            range.Select();
        }
        finally
        {
            ComObjects.Release(range);
            ComObjects.Release(text);
        }
        System.Windows.Forms.Application.DoEvents();
    }

    private static void Execute(Application application, string command)
    {
        var bars = application.CommandBars;
        try
        {
            for (var attempt = 0; !bars.GetEnabledMso(command); attempt++)
            {
                if (attempt == 20) throw new InvalidOperationException(Texts.NoPresentationEquation);
                Thread.Sleep(25);
                System.Windows.Forms.Application.DoEvents();
            }
            bars.ExecuteMso(command);
        }
        finally
        {
            ComObjects.Release(bars);
        }
        System.Windows.Forms.Application.DoEvents();
    }

    private static string Text(Shape shape)
    {
        var text = shape.TextFrame.TextRange;
        try { return text.Text ?? string.Empty; }
        finally { ComObjects.Release(text); }
    }
}
