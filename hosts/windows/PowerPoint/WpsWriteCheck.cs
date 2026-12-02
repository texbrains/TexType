using System;
using System.Collections.Generic;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;

namespace TexType.PowerPoint;

/// <summary>
/// WPS Presentation: the proof that a batch's writes did what they should (an equation pasted is an equation, LaTeX
/// put over an equation is text), taken once at the batch's end. WPS has no math zones, so a write is proved from a
/// saved copy of the whole presentation, which takes longer the larger the deck (on 10 slides most of a write's time);
/// a batch counts each text's equations before its first write (from what the batch read) and checks the counts of
/// every text it wrote in one saved copy.
/// </summary>
internal sealed class WpsWriteCheck : IDisposable
{
    [ThreadStatic] private static WpsWriteCheck? current;
    private readonly IReadOnlyDictionary<TextHost, int> known;
    private readonly Dictionary<TextHost, (int Before, int Added, int Removed)> hosts = [];

    private WpsWriteCheck(IReadOnlyDictionary<TextHost, int> known) => this.known = known;

    /// <summary>
    /// The batch's check (<paramref name="counts"/>: the equations of the texts the batch read); null outside WPS
    /// (PowerPoint proves each write by its math zones).
    /// </summary>
    public static WpsWriteCheck? Begin(IReadOnlyDictionary<TextHost, int> counts) =>
        OfficeHost.IsWps ? current = new WpsWriteCheck(counts) : null;

    /// <summary>The check of the batch running, null when each write is proved where it is made.</summary>
    public static WpsWriteCheck? Current => current;

    /// <summary>Before a write into a shape's text: its equations counted the first time (its text as it is now).</summary>
    public void Writing(Shape shape, string liveText)
    {
        var host = HostOf(shape);
        if (hosts.ContainsKey(host)) return;
        var before = known.TryGetValue(host, out var count) ? count
            : WpsMathText.MayContainMath(liveText) ? WpsEquations.Zones(shape).Length : 0;
        hosts[host] = (before, 0, 0);
    }

    /// <summary>A write pasted an equation into a shape's text.</summary>
    public void Added(Shape shape) => Count(shape, added: 1, removed: 0);

    /// <summary>A write put text over an equation of a shape's text.</summary>
    public void Removed(Shape shape) => Count(shape, added: 0, removed: 1);

    /// <summary>
    /// From one saved copy of the presentation: the writes that made no equation (<c>Missing</c>) and the equations that
    /// stayed math under the text put over them (<c>Stayed</c>).
    /// </summary>
    public (int Missing, int Stayed) Verify(Presentation presentation)
    {
        if (hosts.Count == 0) return (0, 0);
        var (missing, stayed) = (0, 0);
        using var copy = new SlideXml.Snapshot(presentation);
        foreach (var pair in hosts)
        {
            var (before, added, removed) = pair.Value;
            var expected = before + added - removed;
            var shape = pair.Key.Find(presentation);
            try
            {
                var found = shape is null ? null : WpsMathText.Locate(copy.Text(pair.Key), WpsEquations.Live(shape))?.Length;
                if (found is null)
                {
                    (missing, stayed) = (missing + added, stayed + removed);
                    continue;
                }
                if (found < expected) missing += Math.Min(added, expected - found.Value);
                if (found > expected) stayed += Math.Min(removed, found.Value - expected);
            }
            catch (InvalidOperationException)
            {
                (missing, stayed) = (missing + added, stayed + removed);
            }
            finally
            {
                ComObjects.Release(shape);
            }
        }
        return (missing, stayed);
    }

    public void Dispose()
    {
        if (ReferenceEquals(current, this)) current = null;
    }

    private void Count(Shape shape, int added, int removed)
    {
        var host = HostOf(shape);
        var (before, a, r) = hosts[host];
        hosts[host] = (before, a + added, r + removed);
    }

    private static TextHost HostOf(Shape shape)
    {
        var slide = shape.Parent as Slide ?? throw new InvalidOperationException(Texts.EquationChanged);
        try { return new TextHost(slide.SlideID, shape.Id); }
        finally { ComObjects.Release(slide); }
    }
}
