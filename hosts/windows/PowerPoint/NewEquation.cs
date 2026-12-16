using System;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;

namespace TexType.PowerPoint;

/// <summary>
/// A new formula: at the text caret (or over the selected text) in the format the user inserts in, the size of the
/// text there; without a caret, on the slide in view (a PowerPoint equation in a new text box, a MathType object as its
/// own shape), at the size of a new text box's text. A MathType object never goes into text: PowerPoint's text holds
/// only text and its own equations.
/// </summary>
internal sealed class NewEquation : IEquationEdit
{
    private readonly Application application;
    private readonly TextTarget? caret;
    private readonly int slideId;
    private readonly bool display;

    private NewEquation(Application application, TextTarget? caret, int slideId, bool display, double sizePt)
    {
        this.application = application;
        this.caret = caret;
        this.slideId = slideId;
        this.display = display;
        Request = new EditEquation(null, null, display, null, Equations.MathFont, sizePt);
    }

    public EditEquation Request { get; }

    /// <summary>A new formula at the characters of <paramref name="caret"/>, at the size of the text there.</summary>
    public static NewEquation InText(Application application, CaretText caret, bool display)
    {
        var active = Views.ActiveSlide(application) ?? throw new InvalidOperationException(Texts.NoSlide);
        try
        {
            var target = TextTarget.Of(active.Presentation, caret);
            var shape = caret.Host.Find(active.Presentation) ?? throw new InvalidOperationException(Texts.EquationChanged);
            try
            {
                var size = EquationWriter.Size(shape, caret.Start, caret.Length) ?? EquationBox.DefaultSizePt;
                return new NewEquation(application, target, caret.Host.SlideId, display, size);
            }
            finally
            {
                ComObjects.Release(shape);
            }
        }
        finally
        {
            ComObjects.Release(active.Slide);
            ComObjects.Release(active.Presentation);
        }
    }

    /// <summary>A new formula without a caret, onto the slide with <paramref name="slideId"/>.</summary>
    public static NewEquation OnSlide(Application application, int slideId, bool display) =>
        new(application, null, slideId, display, EquationBox.DefaultSizePt);

    public void Apply(Formula formula)
    {
        var active = Views.ActiveSlide(application) ?? throw new InvalidOperationException(Texts.NoSlide);
        var presentation = active.Presentation;
        ComObjects.Release(active.Slide);
        try
        {
            switch (formula)
            {
                case WordEquationFormula equation when caret is not null:
                    var shape = caret.Unchanged(presentation);
                    try
                    {
                        SlideWrite.Run(application, () =>
                        {
                            if (caret.Host.IsCell)
                                CellEquations.Write(application, shape, caret.Start, caret.Length, equation.Omml,
                                    equation.FontSizePt, display);
                            else
                                EquationWriter.IntoText(application, shape, caret.Start, caret.Length, equation.Omml,
                                    equation.FontSizePt, display, zone: null);
                        });
                    }
                    finally
                    {
                        ComObjects.Release(shape);
                    }
                    break;
                case WordEquationFormula equation:
                    var slide = Slides.Find(presentation, slideId) ?? throw new InvalidOperationException(Texts.EquationChanged);
                    try
                    {
                        SlideWrite.Run(application, () =>
                            EquationBox.Add(application, slide, equation.Omml, equation.FontSizePt, display));
                    }
                    finally
                    {
                        ComObjects.Release(slide);
                    }
                    break;
                case MathTypeFormula when caret is { Host.IsCell: true }:
                    throw new InvalidOperationException(Texts.NoObjectInCell);
                case MathTypeFormula mathType:
                    MathTypeShapes.Insert(application, presentation, slideId, mathType);
                    break;
                default:
                    throw new ProtocolException($"the app sent a {formula.GetType().Name}");
            }
        }
        finally
        {
            ComObjects.Release(presentation);
        }
    }

    public void Dispose() { }
}

/// <summary>What every PowerPoint equation shares.</summary>
internal static class Equations
{
    /// <summary>PowerPoint's math font: its equations name no other.</summary>
    public const string MathFont = "Cambria Math";
}
