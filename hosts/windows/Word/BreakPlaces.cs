using System;
using System.Collections.Generic;
using System.Linq;
using TexType.Shared;

namespace TexType.Word;

internal enum BreakKind
{
    /// <summary>To chapter 1, at the document's start.</summary>
    Start,
    /// <summary>To the next chapter.</summary>
    Chapter,
    /// <summary>To the next section.</summary>
    Section,
    /// <summary>To chapter 1, with the appendix's mark.</summary>
    Appendix,
}

/// <summary>A paragraph that holds a break, and whether the break counts a chapter (or a section).</summary>
internal sealed record Break(int Start, int End, bool Chapter)
{
    public bool Holds(int? place) => place >= Start && place < End;
}

/// <summary>A chapter (outline level 1) or section (level 2) heading, and where the paragraph before it starts.</summary>
internal sealed record Heading(int Start, int End, int Before, bool Chapter);

/// <summary>
/// A break to place at <paramref name="Position"/>; <paramref name="Astray"/>: it is there already, but further down, where
/// text typed under the heading has pushed it.
/// </summary>
internal sealed record BreakPlace(int Position, BreakKind Kind, Break? Astray);

/// <summary>
/// Which break belongs to which heading, and which headings lack one (positions only, nothing of Word). For a format that
/// numbers by chapter: chapter 1 begins at the document's start; every outline level 1 paragraph but the first begins the
/// next chapter (equations before the first are chapter 1 and continue into it); when it numbers by section too, every
/// level 2 paragraph but the first of its chapter begins the next section. A format by section alone (MathType's own
/// default, <c>(#S1.#E1)</c>) counts the breaks the user places: only the one at the document's start is added, when there
/// is none at all. The appendix begins with a break of its own; from there on the same holds for its format.
/// </summary>
internal static class BreakPlaces
{
    /// <summary>The breaks <paramref name="headings"/> lack, in no order; both lists are in document order.</summary>
    public static List<BreakPlace> Missing(IReadOnlyList<Break> breaks, IReadOnlyList<Heading> headings, NumberFormats formats)
    {
        var places = new List<BreakPlace>();
        var main = formats.Main;
        var beginning = breaks.FirstOrDefault(found => found.Holds(formats.AppendixStart));
        var appendix = beginning?.Start ?? formats.AppendixStart ?? int.MaxValue;
        var begins = BeginsAppendix(breaks, headings, beginning);
        var needing = new List<Heading>();
        // the first chapter's heading, while no break before it or in its paragraph begins chapter 1
        Heading? opening = null;
        if (main.Uses(Counter.Chapter))
        {
            var first = headings.FirstOrDefault(heading => heading.Chapter && heading.Start < appendix);
            var opened = breaks.Any(found => found.Start < appendix && found.Start <= (first?.Start ?? int.MaxValue));
            if (!opened && first is null) places.Add(new BreakPlace(0, BreakKind.Start, null));
            else if (!opened) opening = first;
            needing.AddRange(Needing(headings.Where(heading => heading.Start < appendix && heading != begins), opened ? first : null, main.Uses(Counter.Section)));
        }
        else if (main.Uses(Counter.Section) && !breaks.Any(found => found.Start < appendix))
            places.Add(new BreakPlace(0, BreakKind.Start, null));
        if (formats.AppendixStart is not null && formats.Appendix.Uses(Counter.Chapter))
            needing.AddRange(Needing(headings.Where(heading => heading.Start >= appendix), begins, formats.Appendix.Uses(Counter.Section)));

        var own = OwnBreaks(breaks.Where(found => found != beginning), needing, headings, appendix);
        foreach (var heading in needing)
        {
            var kind = heading.Chapter ? BreakKind.Chapter : BreakKind.Section;
            var has = own.TryGetValue(heading, out var found);
            if (heading == opening)
            {
                if (!has) places.Add(new BreakPlace(0, BreakKind.Start, null));
            }
            else if (!has) places.Add(new BreakPlace(heading.End, kind, null));
            else if (found.Start > heading.End) places.Add(new BreakPlace(heading.End, kind, found));
        }
        return places;
    }

    // The headings of a part with a break of their own: every chapter but the one the part's first break counts, and with
    // <sections> every section but the first of its chapter, which the chapter's break counts.
    private static IEnumerable<Heading> Needing(IEnumerable<Heading> part, Heading? counted, bool sections)
    {
        var sectionSeen = false;
        foreach (var heading in part)
        {
            if (heading.Chapter ? heading != counted : sections && sectionSeen) yield return heading;
            sectionSeen = !heading.Chapter;
        }
    }

    // Which break is whose; each belongs to one heading only (an empty chapter's break after its heading is not the next
    // one's).
    private static Dictionary<Heading, Break> OwnBreaks(IEnumerable<Break> breaks, List<Heading> needing, IReadOnlyList<Heading> headings, int appendix)
    {
        var free = breaks.ToList();
        var own = new Dictionary<Heading, Break>();
        void Take(Heading heading, Func<Break, bool> belongs)
        {
            if (own.ContainsKey(heading) || free.FirstOrDefault(found => found.Chapter == heading.Chapter && belongs(found)) is not { } taken) return;
            own.Add(heading, taken);
            free.Remove(taken);
        }
        // in the paragraph after the heading (TexType's place), in its own (MathType's Insert Next Chapter at the caret), or
        // in the paragraph before it (the user's break command on the heading)
        foreach (var heading in needing)
            foreach (var near in new[] { heading.End, heading.Start, heading.Before })
                Take(heading, found => found.Start == near);
        // else further down, before the next heading like it and in the same part of the document
        foreach (var heading in needing)
        {
            var next = headings.FirstOrDefault(other => other.Start > heading.Start && (other.Chapter || !heading.Chapter))?.Start ?? int.MaxValue;
            var end = heading.Start < appendix ? Math.Min(next, appendix) : next;
            Take(heading, found => found.Start > heading.End && found.Start < end);
        }
        return own;
    }

    // The chapter heading the appendix's break counts: the one whose own break comes right before the appendix's
    // (EquationBreaks.AppendixPlace), else the one right after it, else the one right before it, else the first after it.
    private static Heading? BeginsAppendix(IReadOnlyList<Break> breaks, IReadOnlyList<Heading> headings, Break? beginning)
    {
        if (beginning is not { Start: var start }) return null;
        var before = start;
        while (breaks.FirstOrDefault(found => found.End == before) is { } earlier) before = earlier.Start;
        var chapters = headings.Where(heading => heading.Chapter).ToList();
        return (before < start ? chapters.FirstOrDefault(heading => heading.End == before || heading.Start == before) : null)
            ?? chapters.FirstOrDefault(heading => heading.Before == start && heading.Start > start)
            ?? chapters.FirstOrDefault(heading => heading.End == start || heading.Start == start)
            ?? chapters.FirstOrDefault(heading => heading.Start > start);
    }
}
