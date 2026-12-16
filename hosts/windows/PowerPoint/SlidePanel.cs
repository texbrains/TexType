using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using TextRange = Microsoft.Office.Interop.PowerPoint.TextRange;

namespace TexType.PowerPoint;

/// <summary>
/// The formula panel in PowerPoint and WPS Presentation (<see cref="PanelSession"/>; decided 2026-12-09). Opened, the
/// panel shows the selected MathType object, the equation at the caret or of a selected text box, or a new formula at
/// the caret (inline, unless the mark says display) or, without a caret, on the slide in view. While it is open it
/// follows the text caret only: the equation the caret comes into (read from a saved copy only then, or when its text
/// changed), or text; a caret at an equation's start or end is in the equation where the host says so (it types math
/// there; WPS Presentation never says so at an edge), in the text otherwise, and after an insert the caret is in the
/// text right after the equation, so the panel is ready for the next formula. A shape selected, moved or resized leaves
/// the panel as it is; another slide in view turns it to a new formula on that slide. An insert writes what the panel
/// shows, never the selection of the moment.
/// The panel stays open after a PowerPoint equation is written and closes after a MathType object (always a shape of
/// its own, nothing to go on with).
/// A double-click (<see cref="DoubleClickHook"/>) on a MathType object is taken from PowerPoint, which would start
/// MathType, unless the user lets MathType open its equations (and it is installed); one on a PowerPoint equation is
/// left to PowerPoint, which puts the caret there, and the panel opens for the equation at the caret. The panel goes
/// under the caret's line (none without a caret: the panel appears under the window's middle).
/// </summary>
internal sealed class SlidePanel(Application application, OfficeDispatcher ui, HostFeedback feedback, Func<SettingsView> settings)
    : IPanelHost
{
    private Shape? claimed;
    // what the panel shows, where an insert from it goes
    private Shown? shown;
    // WPS Presentation, which has no math zones: the equations last located in a text (from a saved copy), kept while
    // its live text stays the same
    private (TextHost Host, string Live, (int Start, int Length)[] Zones)? located;

    /// <summary>Opens the panel (set once the session is made).</summary>
    public Action? Open { get; set; }

    public Panel? Describe(bool focus, bool numbered, bool chosen)
    {
        if (application.Windows.Count == 0) return null;
        var window = application.ActiveWindow;
        try
        {
            var next = focus ? Opened(chosen) : Followed();
            if (next is null) return null;
            if (!ReferenceEquals(next, shown))
            {
                (shown as ShownEquation)?.Edit.Dispose();
                shown = next;
            }
            return new Panel((ulong)window.HWND, CaretLine(window), next.Place, focus);
        }
        finally
        {
            ComObjects.Release(window);
        }
    }

    public IEquationEdit Target(PanelMark mark)
    {
        shown ??= Opened(chosen: false);
        var display = mark != PanelMark.Inline;
        switch (shown)
        {
            case ShownEquation equation:
                // the session disposes the edit once written; what the panel shows next is read again
                shown = null;
                return equation.Edit;
            case ShownCaret caret:
                if (LiveText(caret.Caret.Host) != caret.Live) throw new InvalidOperationException(Texts.TextChanged);
                return NewEquation.InText(application, caret.Caret, display);
            case ShownSlide slide:
                return NewEquation.OnSlide(application, slide.SlideId, display);
            default:
                throw new InvalidOperationException(Texts.NoSlide);
        }
    }

    public bool StaysOpen(Formula written) => written is not MathTypeFormula;

    /// <summary>
    /// Where the text caret is (start, end, and whether the host says it is in an equation), read every moment while
    /// the panel is open: typing is followed also where the host tells no selection change for it, and so is the caret
    /// going to the other side of an equation's edge. Null when the selection is not in a text.
    /// </summary>
    public WatchedCaret? CaretPlace()
    {
        if (application.Windows.Count == 0) return null;
        var window = application.ActiveWindow;
        var text = SelectedText(window);
        try { return text is null ? null : new WatchedCaret(text.Start, text.Start + text.Length, CaretInEquation()); }
        finally
        {
            ComObjects.Release(text);
            ComObjects.Release(window);
        }
    }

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

    // Opened by the user: the selected MathType object; the equation at the caret (at its start or end too when the
    // user chose it: Edit, a double-click; else where the host says the caret is in it) or text there; the only
    // equation of a selected text box; else a new formula on the slide in view.
    private Shown Opened(bool chosen)
    {
        if (CaretText.Of(application) is { } caret) return AtCaret(caret, edges: chosen);
        var active = Views.ActiveSlide(application) ?? throw new InvalidOperationException(Texts.NoSlide);
        ComObjects.Release(active.Presentation);
        int slideId;
        try { slideId = active.Slide.SlideID; }
        finally { ComObjects.Release(active.Slide); }
        var edit = (IEquationEdit?)ExistingMathType.AtSelection(application) ?? ExistingEquation.AtSelection(application);
        return edit is null ? new ShownSlide(slideId) : new ShownEquation(slideId, edit, Key: null);
    }

    // Following: the text caret (the equation it is in, or text); a shape selected or none leaves the panel as it is,
    // unless another slide is in view (a new formula there).
    private Shown? Followed()
    {
        if (CaretText.Of(application) is { } caret) return AtCaret(caret, edges: false);
        if (Views.ActiveSlide(application) is not { } active) return null;
        ComObjects.Release(active.Presentation);
        try
        {
            var slideId = active.Slide.SlideID;
            return shown is null || shown.SlideId == slideId ? null : new ShownSlide(slideId);
        }
        finally
        {
            ComObjects.Release(active.Slide);
        }
    }

    // The caret's place: the equation it is in (the one shown again while it and its text are the same, else read from a
    // saved copy), or the text.
    private Shown AtCaret(CaretText caret, bool edges)
    {
        var active = Views.ActiveSlide(application) ?? throw new InvalidOperationException(Texts.NoSlide);
        ComObjects.Release(active.Slide);
        var presentation = active.Presentation;
        Shape? shape = null;
        SlideXml.Snapshot? copy = null;
        try
        {
            shape = caret.Host.Find(presentation) ?? throw new InvalidOperationException(Texts.EquationChanged);
            var live = Live(shape);
            var zones = ZonesOf(caret.Host, shape, live, presentation, ref copy);
            if (ExistingEquation.Match(zones, caret.Start, caret.Length, () => edges || CaretInEquation()) is not { } ordinal)
                return new ShownCaret(caret, live);
            var (start, length) = zones[ordinal];
            var key = $"{caret.Host}/{ordinal}/{start}/{length}/{Piece(live, start, length)}";
            if (shown is ShownEquation { Key: { } known } same && known == key) return same;
            copy ??= new SlideXml.Snapshot(presentation);
            return new ShownEquation(caret.Host.SlideId, ExistingEquation.Read(application, caret.Host, shape, zones, ordinal,
                copy.Text(caret.Host)), key);
        }
        finally
        {
            copy?.Dispose();
            ComObjects.Release(shape);
            ComObjects.Release(presentation);
        }
    }

    // The host's own answer for a caret at an equation's edge, as Word's: in an equation its Insert Equation command is
    // off (measured 2026-12-10, the caret put through the object model). PowerPoint 365: off at an equation's start and
    // inside it, on in the text and right after the equation. WPS Presentation 12.1.0.28022: off only inside, on at both
    // edges also when the caret comes from inside, and a letter inserted there stayed out of the equation: an edge is
    // text there, so a one-letter equation shows only when selected (or chosen: edit, a double-click).
    private bool CaretInEquation()
    {
        var bars = application.CommandBars;
        try { return !bars.GetEnabledMso("EquationInsertNew"); }
        catch (COMException) { return false; }
        finally { ComObjects.Release(bars); }
    }

    // A text's equations: PowerPoint's math zones; in WPS located in a saved copy (made here when needed), kept while the
    // live text is the same.
    private (int Start, int Length)[] ZonesOf(TextHost host, Shape shape, string live, Presentation presentation,
        ref SlideXml.Snapshot? copy)
    {
        if (!OfficeHost.IsWps) return ExistingEquation.Zones(shape);
        if (located is { } known && known.Host == host && known.Live == live) return known.Zones;
        (int Start, int Length)[] zones = [];
        if (WpsMathText.MayContainMath(live))
        {
            copy ??= new SlideXml.Snapshot(presentation);
            zones = ExistingEquation.Zones(shape, copy, host);
        }
        located = (host, live, zones);
        return zones;
    }

    // The live text of a text host now (empty when it is gone).
    private string LiveText(TextHost host)
    {
        var active = Views.ActiveSlide(application) ?? throw new InvalidOperationException(Texts.NoSlide);
        ComObjects.Release(active.Slide);
        Shape? shape = null;
        try
        {
            shape = host.Find(active.Presentation);
            return shape is null ? string.Empty : Live(shape);
        }
        finally
        {
            ComObjects.Release(shape);
            ComObjects.Release(active.Presentation);
        }
    }

    private static string Live(Shape shape)
    {
        var text = shape.TextFrame.TextRange;
        try { return text.Text ?? string.Empty; }
        finally { ComObjects.Release(text); }
    }

    // The characters start..start + length - 1 (1-based) of a live text; empty where they are not all there.
    private static string Piece(string live, int start, int length) =>
        start >= 1 && start - 1 + length <= live.Length ? live.Substring(start - 1, length) : string.Empty;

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
        catch (COMException) { return null; }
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

    // What the panel shows: on which slide, and the place it tells the panel.
    private abstract record Shown(int SlideId)
    {
        public abstract PanelPlace Place { get; }
    }

    // An equation to edit; a PowerPoint equation at the caret has a key (its text, place and characters), by which the
    // panel goes on showing it while the caret moves inside it.
    private sealed record ShownEquation(int SlideId, IEquationEdit Edit, string? Key) : Shown(SlideId)
    {
        public override PanelPlace Place => new EquationPlace(Edit.Request);
    }

    // A new formula at the caret's characters; the live text then, which must be the same when it is written.
    private sealed record ShownCaret(CaretText Caret, string Live) : Shown(Caret.Host.SlideId)
    {
        public override PanelPlace Place => new NewPlace(PanelMark.Inline);
    }

    // A new formula onto the slide, without a caret.
    private sealed record ShownSlide(int SlideId) : Shown(SlideId)
    {
        public override PanelPlace Place => new NewPlace(PanelMark.Display);
    }
}
