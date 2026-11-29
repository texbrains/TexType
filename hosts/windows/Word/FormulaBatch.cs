using System;
using System.Collections.Generic;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// Many formulas written as one command, through <see cref="FormulaWriter"/>'s core step. Everything the writes need is
/// read first (MathType's display layouts, sharing one style check; each target's text for the guard), then the items
/// are written from the end backwards, so the targets not yet written keep their places, in one undo entry. Each item
/// is written under a guard: one that fails is put back exactly as it was and listed with the reason, and the others are
/// still written. Items the app could not make are listed without touching the document. Only when a failed item cannot
/// be put back does the batch stop; what it wrote stays, and the command's undo entry takes it all back. WPS rolls a
/// whole undo record back when a call inside it fails (see <see cref="DocumentWrite"/>), so there each item is an undo
/// entry of its own.
/// </summary>
internal sealed class FormulaBatch(WordApplication word, string undoName) : IDisposable
{
    private sealed class Entry(Range target, WriteItem item, Placement placement, string? label, string? originalPackage)
    {
        public Range Target { get; } = target;
        public WriteItem Item { get; } = item;
        public Placement Placement { get; } = placement;
        public string? Label { get; } = label;
        public string? OriginalPackage { get; } = originalPackage;
        public MathTypeLayout.Plan? Plan { get; set; }
        public string OriginalText { get; set; } = string.Empty;
        public int Start { get; set; }
        public int Length { get; set; }
    }

    private readonly List<Entry> entries = [];
    private readonly List<string> failures = [];
    // told each written item's index (the order of Add) and range, inside the undo entry
    private Action<int, Range>? onWritten;

    /// <summary>
    /// An item to write over <paramref name="target"/>, in document order; the batch releases the range.
    /// <paramref name="label"/> names the item in the list of failures; <paramref name="originalPackage"/> is the
    /// target's export when it holds a formula (what is put back if the write fails), null when it holds text.
    /// </summary>
    public void Add(Range target, WriteItem item, Placement placement, string? label = null, string? originalPackage = null) =>
        entries.Add(new Entry(target, item, placement, label, originalPackage));

    /// <summary>An item the app could not make: listed, the document is not touched.</summary>
    public void Skip(string reason) => failures.Add(reason);

    /// <summary>
    /// Writes the items and tells the user how it went; <paramref name="noneFound"/> when nothing was there to write.
    /// <paramref name="before"/> and <paramref name="after"/> change the document in the same undo entry, before the
    /// items and after them (numbering: chapter breaks, MathType numbers, the number update); in WPS each is an entry of
    /// its own, as every item is there.
    /// </summary>
    public void Run(string? noneFound = null, Action? before = null, Action? after = null, Action<int, Range>? each = null)
    {
        onWritten = each;
        if (entries.Count == 0 && before is null && after is null)
        {
            Feedback.Summary(word, 0, failures, noneFound);
            return;
        }
        MathTypeLayout.Plan? shared = null;
        foreach (var entry in entries)
        {
            entry.Plan = FormulaWriter.Prepare(entry.Target, entry.Item, entry.Placement, shared);
            shared = entry.Plan ?? shared;
        }
        var written = 0;
        if (OfficeHost.IsWps)
        {
            Alone(before);
            for (var index = entries.Count - 1; index >= 0; index--)
            {
                bool done, stop;
                using (new DocumentWrite(word, undoName, entries[index].Target))
                    (done, stop) = Guarded(entries[index]);
                if (done) written++;
                if (stop) break;
            }
            Alone(after);
        }
        else
        {
            using var write = entries.Count > 0 ? new DocumentWrite(word, undoName, entries[0].Target) : AtSelection();
            before?.Invoke();
            for (var index = entries.Count - 1; index >= 0; index--)
            {
                var (done, stop) = Guarded(entries[index]);
                if (done) written++;
                if (stop) break;
            }
            after?.Invoke();
        }
        if (entries.Count > 0 || failures.Count > 0) Feedback.Summary(word, written, failures);
    }

    private void Alone(Action? change)
    {
        if (change is null) return;
        using var write = AtSelection();
        change();
    }

    // An undo entry with the selection left where it is.
    private DocumentWrite AtSelection()
    {
        var selection = word.Selection;
        var range = selection.Range;
        try { return new DocumentWrite(word, undoName, range); }
        finally
        {
            ComObjects.Release(range);
            ComObjects.Release(selection);
        }
    }

    // One item under the guard: (written, stop the batch).
    private (bool Done, bool Stop) Guarded(Entry entry)
    {
        // read right before the write: the batch's before step and the later items change the text around it
        entry.OriginalText = entry.Target.Text ?? string.Empty;
        entry.Start = entry.Target.Start;
        entry.Length = entry.Target.End - entry.Target.Start;
        var storyBefore = entry.Target.StoryLength;
        try
        {
            var written = FormulaWriter.Write(entry.Target, entry.Item, entry.Placement, entry.Plan);
            try { onWritten?.Invoke(entries.IndexOf(entry), written); }
            finally { ComObjects.Release(written); }
            return (true, false);
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            failures.Add(entry.Label is null ? error.Message : $"{entry.Label}: {error.Message}");
            if (PutBack(entry, storyBefore)) return (false, false);
            failures.Add(Texts.BatchStopped);
            return (false, true);
        }
    }

    // The failed item's place made what it was before: the text the item's write left there (the target's place, grown
    // or shrunk by what the write changed) replaced by the original, then checked. False when that did not work.
    private static bool PutBack(Entry entry, int storyBefore)
    {
        Range? region = null;
        try
        {
            var end = entry.Start + entry.Length + (entry.Target.StoryLength - storyBefore);
            region = RangeQueries.At(entry.Target, entry.Start, end);
            if ((region.Text ?? string.Empty) == entry.OriginalText) return true;
            if (entry.OriginalPackage is { } package)
            {
                using var pending = XmlImport.ReplaceRange(region, EquationXml.ParsePackage(package));
                var restored = RangeQueries.At(entry.Target, entry.Start, entry.Start + entry.Length);
                try { XmlImport.Finish(restored, pending); }
                finally { ComObjects.Release(restored); }
            }
            else
            {
                ComObjects.Release(TextWriter.Write(region, entry.OriginalText));
            }
            return RangeQueries.TextAt(entry.Target, entry.Start, entry.Start + entry.Length) == entry.OriginalText;
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            return false;
        }
        finally
        {
            ComObjects.Release(region);
        }
    }

    public void Dispose()
    {
        foreach (var entry in entries) ComObjects.Release(entry.Target);
        entries.Clear();
    }
}
