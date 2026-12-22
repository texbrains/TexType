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
}

/// <summary>A paragraph that holds a break, and whether the break counts a chapter (or a section).</summary>
internal sealed record Break(int Start, int End, bool Chapter);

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
/// is none at all.
/// </summary>
internal static class BreakPlaces
{
    /// <summary>The breaks <paramref name="headings"/> lack, in no order; both lists are in document order.</summary>
    public static List<BreakPlace> Missing(IReadOnlyList<Break> breaks, IReadOnlyList<Heading> headings, NumberPattern format)
    {
        var start = new BreakPlace(0, BreakKind.Start, null);
        if (!format.Uses(Counter.Chapter)) return format.Uses(Counter.Section) && breaks.Count == 0 ? [start] : [];

        // chapter 1 begins with a break before the first heading or in its paragraph, else with the one the heading has as
        // the others do, else at the document's start
        var first = headings.FirstOrDefault(heading => heading.Chapter);
        var opened = breaks.Any(found => found.Start <= (first?.Start ?? int.MaxValue));
        var needing = Needing(headings, opened ? first : null, format.Uses(Counter.Section)).ToList();
        var own = OwnBreaks(breaks, needing, headings);
        var places = new List<BreakPlace>();
        if (!opened && (first is null || !own.ContainsKey(first))) places.Add(start);
        foreach (var heading in needing.Where(heading => heading != first))
        {
            var kind = heading.Chapter ? BreakKind.Chapter : BreakKind.Section;
            if (!own.TryGetValue(heading, out var found)) places.Add(new BreakPlace(heading.End, kind, null));
            else if (found.Start > heading.End) places.Add(new BreakPlace(heading.End, kind, found));
        }
        return places;
    }

    // The headings with a break of their own: every chapter but <counted>, which the break before it counts, and with
    // <sections> every section but the first of its chapter, which the chapter's break counts.
    private static IEnumerable<Heading> Needing(IEnumerable<Heading> headings, Heading? counted, bool sections)
    {
        var sectionSeen = false;
        foreach (var heading in headings)
        {
            if (heading.Chapter ? heading != counted : sections && sectionSeen) yield return heading;
            sectionSeen = !heading.Chapter;
        }
    }

    // Which break is whose; each belongs to one heading only (an empty chapter's break after its heading is not the next
    // one's).
    private static Dictionary<Heading, Break> OwnBreaks(IEnumerable<Break> breaks, List<Heading> needing, IReadOnlyList<Heading> headings)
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
        // else further down, before the next heading like it
        foreach (var heading in needing)
        {
            var next = headings.FirstOrDefault(other => other.Start > heading.Start && (other.Chapter || !heading.Chapter))?.Start ?? int.MaxValue;
            Take(heading, found => found.Start > heading.End && found.Start < next);
        }
        return own;
    }
}
