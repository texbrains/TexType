using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;

namespace TexType.PowerPoint;

/// <summary>
/// The commands: insert an inline or display formula, edit the selected or double-clicked one. The slide is read when
/// the command starts; the app's editor is awaited and its answer written back by <see cref="EditSession"/>.
/// A double-click (<see cref="DoubleClickHook"/>) on a MathType object is taken from PowerPoint, which would start
/// MathType, unless the user lets MathType open its equations (and it is installed); one on a PowerPoint equation is
/// left to PowerPoint, which puts the caret there, and the editor opens for the equation at the caret.
/// </summary>
internal sealed class EquationCommands(Application application, OfficeDispatcher ui, Hello hello, HostFeedback feedback,
    Func<SettingsView> settings)
{
    private Shape? claimed;
    // the formula a double-click opened last, and when: a double-click is not taken twice
    private (string Formula, DateTime At) lastOpened;

    public void Insert(bool display) => Start(NewEquation.AtSelection(application, display));

    public void EditSelected() =>
        Start((IEquationEdit?)ExistingMathType.AtSelection(application) ?? ExistingEquation.AtSelection(application)
            ?? throw new InvalidOperationException(Texts.NoEquationSelected));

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

    /// <summary>After a double-click: the claimed MathType object, or the PowerPoint equation now at the caret, opened.</summary>
    public void AfterDoubleClick(bool wasClaimed)
    {
        var shape = wasClaimed ? claimed : null;
        claimed = null;
        // once the hook has returned and PowerPoint has handled the press
        ui.Post(() =>
        {
            try
            {
                if (shape is not null)
                {
                    try { Open($"object {shape.Id}", ExistingMathType.Of(application, shape)); }
                    finally { ComObjects.Release(shape); }
                }
                else if (ExistingEquation.AtSelection(application) is { } equation)
                {
                    Open($"equation {equation.Request.WordOpenXml?.GetHashCode()}", equation);
                }
            }
            catch (Exception error)
            {
                feedback.Report(error);
            }
        });
    }

    private void Open(string formula, IEquationEdit edit)
    {
        if (lastOpened.Formula == formula && DateTime.UtcNow - lastOpened.At < TimeSpan.FromSeconds(1))
        {
            edit.Dispose();
            return;
        }
        lastOpened = (formula, DateTime.UtcNow);
        Start(edit);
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

    private void Start(IEquationEdit edit) => _ = EditSession.RunAsync(hello, edit, ui, feedback.Report);
}
