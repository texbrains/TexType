using System;
using System.Linq;
using System.Runtime.InteropServices;
using System.Xml.Linq;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using ShapeRange = Microsoft.Office.Interop.PowerPoint.ShapeRange;
using TextFrame2 = Microsoft.Office.Interop.PowerPoint.TextFrame2;

namespace TexType.PowerPoint;

/// <summary>
/// A PowerPoint equation being edited: the one the caret or selection is in, or the only one of a selected text box.
/// It is read from the slide's saved XML (the object model does not export an equation; PowerPoint's math zones say
/// which one and where it is in the text) and written back inside its own zone, so it keeps its place, justification
/// and inline or display form. An equation is display when it is alone in its paragraph.
/// </summary>
internal sealed class ExistingEquation : IEquationEdit
{
    private static readonly XNamespace A = "http://schemas.openxmlformats.org/drawingml/2006/main";

    private readonly Application application;
    private readonly TextTarget target;
    private readonly string zone;

    private ExistingEquation(Application application, TextTarget target, string zone, string omml, bool display, double sizePt)
    {
        this.application = application;
        this.target = target;
        this.zone = zone;
        Request = new EditEquation(omml, EquationFormat.WordEquation, display, null, Equations.MathFont, sizePt);
    }

    public EditEquation Request { get; }

    /// <summary>
    /// The equation at the selection; null when the selection is in none or in several. A caret at an equation's start
    /// or end counts with <paramref name="edges"/> (the user chose the equation: Edit, a double-click).
    /// </summary>
    public static ExistingEquation? AtSelection(Application application, bool edges = true)
    {
        if (application.Windows.Count == 0) return null;
        var window = application.ActiveWindow;
        Selection? selection = null;
        ShapeRange? shapes = null;
        Shape? shape = null;
        try
        {
            selection = window.Selection;
            if (selection.Type is not (PpSelectionType.ppSelectionText or PpSelectionType.ppSelectionShapes)) return null;
            shapes = selection.ShapeRange;
            if (shapes.Count != 1) return null;
            shape = shapes[1];
            var slide = shape.Parent as Slide;
            if (slide is null) return null;
            TextHost? host;
            try { host = TextHost.Of(slide, shape); }
            finally { ComObjects.Release(slide); }
            // WPS Presentation's table cells hold no equation TexType writes
            if (host is null || host.Value.IsCell && OfficeHost.IsWps) return null;
            int? caret = null, selected = null;
            if (selection.Type == PpSelectionType.ppSelectionText)
            {
                var text = selection.TextRange;
                try { (caret, selected) = (text.Start, text.Length); }
                finally { ComObjects.Release(text); }
            }
            else if (shape.HasTextFrame != MsoTriState.msoTrue)
            {
                return null;
            }
            var presentation = Presentations.Of(shape);
            var textShape = host.Value.Find(presentation);
            try
            {
                if (textShape is null) return null;
                var zones = Zones(textShape);
                if (Match(zones, caret, selected ?? 0, () => edges) is not { } ordinal) return null;
                return Read(application, host.Value, textShape, zones, ordinal, SlideXml.Text(presentation, host.Value.SlideId, host.Value));
            }
            finally
            {
                ComObjects.Release(textShape);
                ComObjects.Release(presentation);
            }
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(shape);
            ComObjects.Release(shapes);
            ComObjects.Release(selection);
            ComObjects.Release(window);
        }
    }

    /// <summary>
    /// Which of a text's equations (<see cref="Zones"/>) the caret or the selected characters are in: its ordinal; null
    /// when in none or in several. Without a caret, the text's only one. A caret at an equation's start or end is in it
    /// where <paramref name="edges"/> says so (asked only for such a caret), else in the text there.
    /// </summary>
    public static int? Match((int Start, int Length)[] zones, int? caret, int selected, Func<bool> edges)
    {
        int[] Where(Func<(int Start, int Length), bool> test) =>
            Enumerable.Range(0, zones.Length).Where(index => test(zones[index])).ToArray();
        int? Only(int[] found) => found.Length == 1 ? found[0] : null;
        if (caret is not { } position) return Only(Where(_ => true));
        if (selected != 0) return Only(Where(zone => position < zone.Start + zone.Length && position + selected > zone.Start));
        var inside = Where(zone => position > zone.Start && position < zone.Start + zone.Length);
        if (inside.Length > 0) return Only(inside);
        return Only(Where(zone => position == zone.Start || position == zone.Start + zone.Length)) is { } edge && edges()
            ? edge
            : null;
    }

    /// <summary>
    /// The equation <paramref name="ordinal"/> of a text whose equations are <paramref name="zones"/> and whose saved
    /// XML is <paramref name="text"/>.
    /// </summary>
    public static ExistingEquation Read(Application application, TextHost host, Shape shape, (int Start, int Length)[] zones,
        int ordinal, XElement text)
    {
        var (start, length) = zones[ordinal];
        var equations = SlideXml.Equations(text);
        if (equations.Length != zones.Length) throw new InvalidOperationException(Texts.EquationsNotRead);
        var equation = equations[ordinal];
        var zone = SlideXml.Zone(equation);
        var paragraph = zone.Parent;
        var display = paragraph is not null && paragraph.Elements()
            .Where(element => element.Name != A + "pPr" && element.Name != A + "endParaRPr")
            .SequenceEqual([zone]);
        var target = new TextTarget(host, start, length, SlideXml.Fingerprint(text));
        return new ExistingEquation(application, target, zone.ToString(SaveOptions.DisableFormatting),
            equation.ToString(SaveOptions.DisableFormatting), display, Size(shape, start, length));
    }

    /// <summary>
    /// The text's equations as PowerPoint's math zones: (start, length) of each, in order. WPS has no math zones: its
    /// equations are located in its saved text, from <paramref name="copy"/> (the text of <paramref name="host"/>) when
    /// the caller has one.
    /// </summary>
    public static (int Start, int Length)[] Zones(Shape shape, SlideXml.Snapshot? copy = null, TextHost? host = null)
    {
        if (OfficeHost.IsWps)
        {
            if (copy is not null && host is { } known) return WpsEquations.Zones(shape, copy, known);
            return shape.Parent is Slide ? WpsEquations.Zones(shape) : [];
        }
        TextFrame2? frame = null;
        TextRange2? text = null, all = null;
        try
        {
            frame = shape.TextFrame2;
            text = frame.TextRange;
            all = text.MathZones[-1, -1];
            var count = all.Count;
            var zones = new (int, int)[count];
            for (var index = 1; index <= count; index++)
            {
                var zone = text.MathZones[index, 1];
                try { zones[index - 1] = (zone.Start, zone.Length); }
                finally { ComObjects.Release(zone); }
            }
            return zones;
        }
        catch (COMException)
        {
            return [];
        }
        finally
        {
            ComObjects.Release(all);
            ComObjects.Release(text);
            ComObjects.Release(frame);
        }
    }

    // The equation's size: its characters' (one size), else a new text box's.
    private static double Size(Shape shape, int start, int length)
    {
        TextFrame2? frame = null;
        TextRange2? text = null, range = null;
        try
        {
            frame = shape.TextFrame2;
            text = frame.TextRange;
            range = text.Characters[start, length];
            var size = range.Font.Size;
            return size is > 0 and <= 1000 ? size : EquationBox.DefaultSizePt;
        }
        catch (COMException)
        {
            return EquationBox.DefaultSizePt;
        }
        finally
        {
            ComObjects.Release(range);
            ComObjects.Release(text);
            ComObjects.Release(frame);
        }
    }

    public void Apply(Formula formula)
    {
        if (formula is not WordEquationFormula equation)
            throw new ProtocolException($"the app answered a PowerPoint equation's edit with a {formula.GetType().Name}");
        var active = Views.ActiveSlide(application) ?? throw new InvalidOperationException(Texts.EquationChanged);
        ComObjects.Release(active.Slide);
        try
        {
            var shape = target.Unchanged(active.Presentation);
            try
            {
                SlideWrite.Run(application, () =>
                {
                    // a cell takes its equation only as typed text (CellEquations)
                    if (target.Host.IsCell)
                        CellEquations.Write(application, shape, target.Start, target.Length, equation.Omml,
                            equation.FontSizePt, display: false);
                    else
                        EquationWriter.IntoText(application, shape, target.Start, target.Length, equation.Omml,
                            equation.FontSizePt, display: false, zone);
                });
            }
            finally
            {
                ComObjects.Release(shape);
            }
        }
        finally
        {
            ComObjects.Release(active.Presentation);
        }
    }

    public void Dispose() { }
}
