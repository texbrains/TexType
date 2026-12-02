using System;
using System.Collections.Generic;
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

/// <summary>A formula found on a slide for a conversion.</summary>
internal abstract record FoundFormula(int SlideId, int ShapeId);

/// <summary>
/// A PowerPoint equation: where it is in its text (1-based), its OMML and zone as saved, whether it is display (alone in
/// its paragraph) and alone in its shape (the shape's whole text: it can become an object in the shape's place), its size.
/// </summary>
internal sealed record FoundEquation(TextHost Host, int Start, int Length, string Omml, string Zone, bool Display, bool Alone,
    double SizePt) : FoundFormula(Host.SlideId, Host.ShapeId);

/// <summary>A MathType object: its storage; rotated or flipped ones cannot be replaced.</summary>
internal sealed record FoundObject(int SlideId, int ShapeId, byte[] Storage, bool Turned) : FoundFormula(SlideId, ShapeId);

/// <summary>A text that may hold LaTeX: its host, its text with its equations masked, the size of its text.</summary>
internal sealed record FoundText(TextHost Host, string Text, double SizePt);

/// <summary>
/// The shapes a conversion acts on and the formulas and texts in them: the selection (selected shapes, the slides
/// selected in the thumbnails, or the selected characters of one text), or every slide of the presentation. Grouped
/// shapes are not converted (a group's member cannot be replaced on its own); the formulas in them are counted.
/// </summary>
internal sealed class SlideFormulas : IDisposable
{
    private static readonly XNamespace A = "http://schemas.openxmlformats.org/drawingml/2006/main";
    private const char Mask = '\uFFFC';

    private readonly List<(Shape Shape, int SlideId)> shapes = [];
    private (TextHost Host, int Start, int Length)? characters;

    public Presentation Presentation { get; }

    /// <summary>Formulas left because they are in groups.</summary>
    public int Grouped { get; private set; }

    /// <summary>The texts in groups that may hold LaTeX (left by <see cref="TextsWithLatex"/>).</summary>
    public int GroupedLatex { get; private set; }

    // each text read, as it was then (SlideXml.Fingerprint)
    private readonly Dictionary<TextHost, string> fingerprints = [];

    /// <summary>The number of equations in each text read (WPS: the batch's proof of its writes counts from them).</summary>
    public Dictionary<TextHost, int> EquationCounts { get; } = [];

    /// <summary>The texts read that have changed since (from a new saved copy): their formulas are left as they are.</summary>
    public HashSet<TextHost> Changed()
    {
        var changed = new HashSet<TextHost>();
        if (fingerprints.Count == 0) return changed;
        using var copy = new SlideXml.Snapshot(Presentation);
        foreach (var entry in fingerprints)
        {
            try { if (SlideXml.Fingerprint(copy.Text(entry.Key)) != entry.Value) changed.Add(entry.Key); }
            catch (InvalidOperationException) { changed.Add(entry.Key); }
        }
        return changed;
    }

    private SlideFormulas(Presentation presentation) => Presentation = presentation;

    /// <summary>The scope; null when the user did not agree to convert the whole presentation.</summary>
    public static SlideFormulas Of(Application application, bool whole)
    {
        if (application.Windows.Count == 0) throw new InvalidOperationException(Texts.NoSlide);
        var window = application.ActiveWindow;
        Selection? selection = null;
        try
        {
            var scope = new SlideFormulas(window.Presentation);
            if (whole)
            {
                foreach (Slide slide in scope.Presentation.Slides) scope.AddSlide(slide);
                return scope;
            }
            selection = window.Selection;
            switch (selection.Type)
            {
                case PpSelectionType.ppSelectionSlides:
                    foreach (Slide slide in selection.SlideRange) scope.AddSlide(slide);
                    break;
                case PpSelectionType.ppSelectionShapes:
                    foreach (Shape shape in selection.ShapeRange) scope.Add(shape);
                    break;
                case PpSelectionType.ppSelectionText:
                    var range = selection.ShapeRange;
                    var selected = range[1];
                    ComObjects.Release(range);
                    if (selected.Parent is Slide parent && TextHost.Of(parent, selected) is { } host)
                    {
                        var text = selection.TextRange;
                        try { scope.characters = (host, text.Start, text.Length); }
                        finally { ComObjects.Release(text); }
                        if (scope.characters.Value.Length == 0) throw new InvalidOperationException(Texts.SelectContentFirst);
                    }
                    scope.Add(selected);
                    break;
                default:
                    throw new InvalidOperationException(Texts.SelectContentFirst);
            }
            return scope;
        }
        finally
        {
            ComObjects.Release(selection);
            ComObjects.Release(window);
        }
    }

    private void AddSlide(Slide slide)
    {
        foreach (Shape shape in slide.Shapes) Add(shape);
        ComObjects.Release(slide);
    }

    private void Add(Shape shape)
    {
        if (shape.Parent is not Slide slide)
        {
            ComObjects.Release(shape);
            return;
        }
        shapes.Add((shape, slide.SlideID));
        ComObjects.Release(slide);
    }

    /// <summary>The formulas of the scope, read from one saved copy.</summary>
    public List<FoundFormula> Formulas()
    {
        var found = new List<FoundFormula>();
        using var copy = new SlideXml.Snapshot(Presentation);
        foreach (var (shape, slideId) in shapes)
        {
            if (shape.Type == MsoShapeType.msoGroup)
            {
                Grouped += GroupedFormulas(shape);
                continue;
            }
            if (MathTypeShapes.IsMathType(shape))
            {
                var turned = shape.Rotation != 0 || shape.HorizontalFlip == MsoTriState.msoTrue || shape.VerticalFlip == MsoTriState.msoTrue;
                found.Add(new FoundObject(slideId, shape.Id, MathTypePackage.Read(copy, slideId, shape.Id).Object, turned));
                continue;
            }
            foreach (var (host, textShape) in TextsOf(shape, slideId))
            {
                try { found.AddRange(Equations(copy, host, textShape)); }
                finally { if (host.IsCell) ComObjects.Release(textShape); }
            }
        }
        return found;
    }

    /// <summary>The texts of the scope that may hold LaTeX (their equations masked, so nothing they spell is read).</summary>
    public List<FoundText> TextsWithLatex()
    {
        var found = new List<FoundText>();
        using var copy = new SlideXml.Snapshot(Presentation);
        foreach (var (shape, slideId) in shapes)
        {
            if (shape.Type == MsoShapeType.msoGroup)
            {
                GroupedLatex += GroupedLatexTexts(shape);
                continue;
            }
            foreach (var (host, textShape) in TextsOf(shape, slideId))
            {
                try
                {
                    var text = textShape.TextFrame.TextRange;
                    var value = text.Text ?? string.Empty;
                    ComObjects.Release(text);
                    if (value.IndexOf('$') < 0 && value.IndexOf('\\') < 0) continue;
                    var masked = value.ToCharArray();
                    var zones = ExistingEquation.Zones(textShape, copy, host);
                    EquationCounts[host] = zones.Length;
                    foreach (var (start, length) in zones)
                        for (var index = start - 1; index < start - 1 + length && index < masked.Length; index++) masked[index] = Mask;
                    // the selected characters only
                    if (characters is { } selected && selected.Host == host)
                        for (var index = 0; index < masked.Length; index++)
                            if (index < selected.Start - 1 || index >= selected.Start - 1 + selected.Length) masked[index] = Mask;
                    fingerprints[host] = SlideXml.Fingerprint(copy.Text(host));
                    found.Add(new FoundText(host, new string(masked), EquationWriter.Size(textShape, 1, 0) ?? EquationBox.DefaultSizePt));
                }
                finally
                {
                    if (host.IsCell) ComObjects.Release(textShape);
                }
            }
        }
        return found;
    }

    // The texts of a shape: its own (the shape itself), or each cell's of a table (a cell's text shape, which the caller
    // releases).
    private static IEnumerable<(TextHost Host, Shape Text)> TextsOf(Shape shape, int slideId)
    {
        if (shape.HasTable == MsoTriState.msoTrue)
        {
            // WPS Presentation's table cells hold no equation TexType writes
            if (OfficeHost.IsWps) yield break;
            var table = shape.Table;
            int rows = table.Rows.Count, columns = table.Columns.Count;
            for (var row = 1; row <= rows; row++)
                for (var column = 1; column <= columns; column++)
                {
                    var cell = table.Cell(row, column);
                    var text = cell.Shape;
                    ComObjects.Release(cell);
                    yield return (new TextHost(slideId, shape.Id, row, column), text);
                }
            ComObjects.Release(table);
            yield break;
        }
        if (shape.HasTextFrame == MsoTriState.msoTrue && shape.TextFrame.HasText == MsoTriState.msoTrue)
            yield return (new TextHost(slideId, shape.Id), shape);
    }

    private IEnumerable<FoundEquation> Equations(SlideXml.Snapshot copy, TextHost host, Shape shape)
    {
        var zones = ExistingEquation.Zones(shape, copy, host);
        EquationCounts[host] = zones.Length;
        if (zones.Length == 0) yield break;
        var text = copy.Text(host);
        fingerprints[host] = SlideXml.Fingerprint(text);
        var equations = SlideXml.Equations(text);
        if (equations.Length != zones.Length) throw new InvalidOperationException(Texts.EquationsNotRead);
        var whole = WholeText(text);
        for (var index = 0; index < zones.Length; index++)
        {
            var (start, length) = zones[index];
            if (characters is { } selected && selected.Host == host
                && !(start < selected.Start + selected.Length && start + length > selected.Start))
                continue;
            var zone = SlideXml.Zone(equations[index]);
            var paragraph = zone.Parent;
            var display = paragraph is not null && paragraph.Elements()
                .Where(element => element.Name != A + "pPr" && element.Name != A + "endParaRPr")
                .SequenceEqual([zone]);
            yield return new FoundEquation(host, start, length, equations[index].ToString(SaveOptions.DisableFormatting),
                zone.ToString(SaveOptions.DisableFormatting), display, Alone: !host.IsCell && zones.Length == 1 && whole.Trim().Length == 0,
                SizeOf(shape, start, length));
        }
    }

    // The text of a saved text outside its equations.
    private static string WholeText(XElement text) =>
        string.Concat(text.Descendants(A + "t").Where(t => !t.Ancestors().Any(a => a.Name.LocalName == "oMath")).Select(t => t.Value));

    private static double SizeOf(Shape shape, int start, int length)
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

    // The formulas in a group, counted (not converted).
    private static int GroupedFormulas(Shape group)
    {
        var count = 0;
        var items = group.GroupItems;
        try
        {
            for (var index = 1; index <= items.Count; index++)
            {
                var item = items[index];
                try
                {
                    if (MathTypeShapes.IsMathType(item)) count++;
                    else if (item.HasTextFrame == MsoTriState.msoTrue) count += ExistingEquation.Zones(item).Length;
                }
                finally
                {
                    ComObjects.Release(item);
                }
            }
        }
        finally
        {
            ComObjects.Release(items);
        }
        return count;
    }

    // The texts in a group that may hold LaTeX, counted (not converted).
    private static int GroupedLatexTexts(Shape group)
    {
        var count = 0;
        var items = group.GroupItems;
        try
        {
            for (var index = 1; index <= items.Count; index++)
            {
                var item = items[index];
                try
                {
                    if (item.HasTextFrame != MsoTriState.msoTrue) continue;
                    var text = item.TextFrame.TextRange;
                    var value = text.Text ?? string.Empty;
                    ComObjects.Release(text);
                    if (value.IndexOf('$') >= 0 || value.IndexOf('\\') >= 0) count++;
                }
                finally
                {
                    ComObjects.Release(item);
                }
            }
        }
        finally
        {
            ComObjects.Release(items);
        }
        return count;
    }

    /// <summary>The shape with an id on a slide of the scope's presentation (the caller releases it); null when gone.</summary>
    public Shape? Find(int slideId, int shapeId)
    {
        var slide = Slides.Find(Presentation, slideId);
        if (slide is null) return null;
        try
        {
            foreach (Shape shape in slide.Shapes)
            {
                if (shape.Id == shapeId) return shape;
                ComObjects.Release(shape);
            }
            return null;
        }
        finally
        {
            ComObjects.Release(slide);
        }
    }

    public void Dispose()
    {
        foreach (var (shape, _) in shapes) ComObjects.Release(shape);
        shapes.Clear();
        ComObjects.Release(Presentation);
    }
}
