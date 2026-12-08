using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using TextRange = Microsoft.Office.Interop.PowerPoint.TextRange;

namespace TexType.PowerPoint;

/// <summary>
/// The formula panel in PowerPoint and WPS Presentation (<see cref="PanelSession"/>). When it is opened, the panel shows
/// the formula selected or at the caret (a slide's equations are read from a saved copy, so only then); while it
/// follows the caret it keeps what it shows. A new formula goes to the caret (inline, unless the mark says display) or,
/// without a caret, onto the slide; a MathType object is always its own shape. A double-click
/// (<see cref="DoubleClickHook"/>) on a MathType object is taken from PowerPoint, which would start MathType, unless
/// the user lets MathType open its equations (and it is installed); one on a PowerPoint equation is left to PowerPoint,
/// which puts the caret there, and the panel opens for the equation at the caret. The panel goes under the caret's
/// line (none without a caret: the panel appears under the window's middle).
/// </summary>
internal sealed class SlidePanel(Application application, OfficeDispatcher ui, HostFeedback feedback, Func<SettingsView> settings)
    : IPanelHost
{
    private Shape? claimed;

    /// <summary>Opens the panel (set once the session is made).</summary>
    public Action? Open { get; set; }

    public Panel? Describe(bool focus, bool numbered, bool chosen)
    {
        if (application.Windows.Count == 0) return null;
        var window = application.ActiveWindow;
        try
        {
            PanelPlace place = new UnchangedPlace();
            if (focus)
            {
                using var equation = Existing();
                place = equation is not null ? new EquationPlace(equation.Request) : NewPlace(window);
            }
            return new Panel((ulong)window.HWND, CaretLine(window), place, focus);
        }
        finally
        {
            ComObjects.Release(window);
        }
    }

    public IEquationEdit Target(PanelMark mark) =>
        Existing() ?? (IEquationEdit)NewEquation.AtSelection(application, display: mark != PanelMark.Inline);

    /// <summary>At a double-click's second press: whether it is TexType's (a MathType object TexType opens).</summary>
    public bool ClaimDoubleClick(int x, int y)
    {
        ComObjects.Release(claimed);
        claimed = MathTypeAt(x, y);
        if (claimed is null) return false;
        if (MathTypeProgram.EditorOpens(settings())) return true;
        ComObjects.Release(claimed);
        claimed = null;
        return false;
    }

    /// <summary>After a double-click: the panel opens for the claimed MathType object (selected), or the PowerPoint equation now at the caret.</summary>
    public void AfterDoubleClick(bool wasClaimed)
    {
        var shape = wasClaimed ? claimed : null;
        claimed = null;
        // once the hook has returned and PowerPoint has handled the press
        ui.Post(() =>
        {
            try
            {
                ComObjects.Release(shape);
                if (!wasClaimed)
                {
                    using var equation = ExistingEquation.AtSelection(application);
                    if (equation is null) return;
                }
                Open?.Invoke();
            }
            catch (Exception error)
            {
                feedback.Report(error);
            }
        });
    }

    // The selected MathType object, or the PowerPoint equation at the caret.
    private IEquationEdit? Existing() =>
        (IEquationEdit?)ExistingMathType.AtSelection(application) ?? ExistingEquation.AtSelection(application);

    // A new formula at the caret goes inline, one without a caret onto the slide (as a display one).
    private static PanelPlace NewPlace(DocumentWindow window)
    {
        var text = SelectedText(window);
        ComObjects.Release(text);
        return new NewPlace(text is null ? PanelMark.Display : PanelMark.Inline);
    }

    // The caret's line on the screen; none without a caret (the panel appears under the window's middle).
    private static ScreenRect? CaretLine(DocumentWindow window)
    {
        var text = SelectedText(window);
        if (text is null) return null;
        try
        {
            var left = window.PointsToScreenPixelsX(text.BoundLeft);
            var top = window.PointsToScreenPixelsY(text.BoundTop);
            var right = window.PointsToScreenPixelsX(text.BoundLeft + text.BoundWidth);
            var bottom = window.PointsToScreenPixelsY(text.BoundTop + text.BoundHeight);
            return new ScreenRect(left, top, Math.Max(right, left + 1), bottom);
        }
        catch (COMException)
        {
            // PowerPoint gives no bounds for this caret (measured: E_FAIL)
            return null;
        }
        finally
        {
            ComObjects.Release(text);
        }
    }

    // The selected text or caret; none when the selection is not in a text.
    private static TextRange? SelectedText(DocumentWindow window)
    {
        var selection = window.Selection;
        try { return selection.Type == PpSelectionType.ppSelectionText ? selection.TextRange : null; }
        finally { ComObjects.Release(selection); }
    }

    // The MathType object under a screen point, when it is the topmost shape there (the one the click reaches); it is
    // selected, as a first click selects it. PowerPoint's RangeFromPoint never returns an embedded object.
    private Shape? MathTypeAt(int x, int y)
    {
        try
        {
            if (application.Windows.Count == 0) return null;
            var window = application.ActiveWindow;
            try
            {
                if (window.View.Slide is not Slide slide) return null;
                var shapes = slide.Shapes;
                try
                {
                    for (var index = shapes.Count; index >= 1; index--)
                    {
                        var shape = shapes[index];
                        if (shape.Visible != MsoTriState.msoTrue
                            || x < window.PointsToScreenPixelsX(shape.Left) || x > window.PointsToScreenPixelsX(shape.Left + shape.Width)
                            || y < window.PointsToScreenPixelsY(shape.Top) || y > window.PointsToScreenPixelsY(shape.Top + shape.Height))
                        {
                            ComObjects.Release(shape);
                            continue;
                        }
                        if (!MathTypeShapes.IsMathType(shape))
                        {
                            ComObjects.Release(shape);
                            return null;
                        }
                        shape.Select(MsoTriState.msoTrue);
                        return shape;
                    }
                    return null;
                }
                finally
                {
                    ComObjects.Release(shapes);
                    ComObjects.Release(slide);
                }
            }
            finally
            {
                ComObjects.Release(window);
            }
        }
        catch (COMException)
        {
            return null;
        }
    }
}
