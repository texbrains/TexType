using System;
using System.Linq;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using ShapeRange = Microsoft.Office.Interop.PowerPoint.ShapeRange;

namespace TexType.PowerPoint;

/// <summary>
/// A MathType object on a slide being edited: read from a saved copy of the presentation (the object itself, sent to the
/// app, which keeps the records the edit does not change), replaced at its place and scale when the edit comes back. It
/// must still hold the same equation then (MathType may have changed it meanwhile). A rotated or flipped object is not
/// edited: PowerPoint does not support rotated or flipped MathType objects.
/// </summary>
internal sealed class ExistingMathType : IEquationEdit
{
    private readonly Application application;
    private readonly int slideId;
    private readonly int shapeId;
    private readonly byte[] storage;
    private readonly double scale;

    private ExistingMathType(Application application, int slideId, int shapeId, MathTypePackage.Equation equation, double scale)
    {
        this.application = application;
        this.slideId = slideId;
        this.shapeId = shapeId;
        storage = equation.Object;
        this.scale = scale;
        // the app reads the equation's size and its inline or display form from the object
        Request = new EditEquation(null, EquationFormat.MathType, false, null, Equations.MathFont, EquationBox.DefaultSizePt)
        {
            MathTypeObject = Convert.ToBase64String(storage),
        };
    }

    public EditEquation Request { get; }

    /// <summary>The selected MathType object; null when the selection is not one.</summary>
    public static ExistingMathType? AtSelection(Application application)
    {
        if (application.Windows.Count == 0) return null;
        var window = application.ActiveWindow;
        Selection? selection = null;
        ShapeRange? shapes = null;
        try
        {
            selection = window.Selection;
            if (selection.Type != PpSelectionType.ppSelectionShapes) return null;
            shapes = selection.ShapeRange;
            if (shapes.Count != 1) return null;
            var shape = shapes[1];
            try { return MathTypeShapes.IsMathType(shape) ? Of(application, shape) : null; }
            finally { ComObjects.Release(shape); }
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(shapes);
            ComObjects.Release(selection);
            ComObjects.Release(window);
        }
    }

    /// <summary>The edit of a MathType object (a double-click on it, or the selection).</summary>
    public static ExistingMathType Of(Application application, Shape shape)
    {
        if (shape.Rotation != 0 || shape.HorizontalFlip == MsoTriState.msoTrue || shape.VerticalFlip == MsoTriState.msoTrue)
            throw new InvalidOperationException(Texts.RotatedMathType);
        var slide = shape.Parent as Slide ?? throw new InvalidOperationException(Texts.EquationChanged);
        try
        {
            var presentation = (Presentation)(object)slide.Parent;
            try
            {
                var equation = MathTypePackage.Read(presentation, slide.SlideID, shape.Id);
                var scale = equation.NaturalWidthPt > 0 ? shape.Width / equation.NaturalWidthPt : 1;
                return new ExistingMathType(application, slide.SlideID, shape.Id, equation, scale);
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

    public void Apply(Formula formula)
    {
        if (formula is not MathTypeFormula mathType)
            throw new ProtocolException($"the app answered a MathType edit with a {formula.GetType().Name}");
        var active = Views.ActiveSlide(application) ?? throw new InvalidOperationException(Texts.EquationChanged);
        ComObjects.Release(active.Slide);
        var presentation = active.Presentation;
        var slide = Slides.Find(presentation, slideId);
        Shape? source = null;
        try
        {
            source = slide is null ? null : Find(slide, shapeId);
            if (slide is null || source is null) throw new InvalidOperationException(Texts.EquationChanged);
            // the object as it is now must still hold what was read (MathType may have changed it meanwhile)
            if (!MathTypePackage.Read(presentation, slideId, shapeId).Object.SequenceEqual(storage))
                throw new InvalidOperationException(Texts.EquationChanged);
            MathTypeShapes.Replace(application, slide, source, mathType, scale);
        }
        finally
        {
            ComObjects.Release(source);
            ComObjects.Release(slide);
            ComObjects.Release(presentation);
        }
    }

    private static Shape? Find(Slide slide, int id)
    {
        var shapes = slide.Shapes;
        try
        {
            for (var index = 1; index <= shapes.Count; index++)
            {
                var shape = shapes[index];
                if (shape.Id == id) return shape;
                ComObjects.Release(shape);
            }
            return null;
        }
        finally
        {
            ComObjects.Release(shapes);
        }
    }

    public void Dispose() { }
}
