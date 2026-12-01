using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;

namespace TexType.PowerPoint;

/// <summary>Presentations, windows and slides around a shape.</summary>
internal static class Views
{
    /// <summary>
    /// The shape's slide in view in its presentation's window, which is made active: a paste goes to the active view.
    /// Nothing is changed when it is in view already (activating and going to a slide make PowerPoint redraw).
    /// </summary>
    public static void Show(Application application, Shape shape)
    {
        var slide = shape.Parent as Slide ?? throw new InvalidOperationException(Texts.EquationChanged);
        Presentation? presentation = null;
        DocumentWindows? windows = null;
        DocumentWindow? window = null;
        try
        {
            presentation = (Presentation)(object)slide.Parent;
            if (Showing(application, presentation, slide.SlideID)) return;
            windows = presentation.Windows;
            if (windows.Count == 0) throw new InvalidOperationException(Texts.NoSlide);
            window = windows[1];
            window.Activate();
            window.View.GotoSlide(slide.SlideIndex);
        }
        finally
        {
            ComObjects.Release(window);
            ComObjects.Release(windows);
            ComObjects.Release(presentation);
            ComObjects.Release(slide);
        }
    }

    // Whether the active window shows the slide of the presentation (then it is only activated).
    private static bool Showing(Application application, Presentation presentation, int slideId)
    {
        DocumentWindow? window = null;
        try
        {
            if (application.Windows.Count == 0) return false;
            window = application.ActiveWindow;
            var shown = window.View.Slide as Slide;
            try
            {
                if (shown is null || shown.SlideID != slideId || !ReferenceEquals(Presentations.Of(window), presentation)
                    && Presentations.Of(window).FullName != presentation.FullName)
                    return false;
            }
            finally
            {
                ComObjects.Release(shown);
            }
            window.Activate();
            return true;
        }
        catch (COMException)
        {
            return false;
        }
        finally
        {
            ComObjects.Release(window);
        }
    }

    /// <summary>The slide in view in the active window, and its presentation (the caller releases both); null when none.</summary>
    public static (Presentation Presentation, Slide Slide)? ActiveSlide(Application application)
    {
        if (application.Windows.Count == 0) return null;
        var window = application.ActiveWindow;
        try
        {
            if (window.View.Slide is not Slide slide) return null;
            return ((Presentation)(object)slide.Parent, slide);
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(window);
        }
    }
}

/// <summary>A shape's or window's presentation.</summary>
internal static class Presentations
{
    public static Presentation Of(Shape shape)
    {
        var slide = shape.Parent as Slide ?? throw new InvalidOperationException(Texts.EquationChanged);
        try { return (Presentation)(object)slide.Parent; }
        finally { ComObjects.Release(slide); }
    }

    public static Presentation Of(DocumentWindow window) => window.Presentation;
}
