using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using Timer = System.Windows.Forms.Timer;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// WPS: the numbers brought up to date after the user deletes (or pastes) numbered equations. When a numbered equation is deleted,
/// WPS recounts every number itself and counts each equation's fields as if they came after the next chapter break, so
/// every number until the last chapter shows the next chapter, before the deletion too (12.1.0.29690, measured: no form
/// of the breaks changes it); in Word the numbers only stay as they were until they are updated.
/// <list type="bullet">
/// <item>Noticed by the active document's number of fields (about 0.1 ms to read), looked at after every selection
/// change (posted, so after WPS has finished the edit) and on a timer for deletions that move no selection. Only when it
/// changed are the SEQ fields counted (2 ms for 40 numbers); when that changed too (typing changes neither), the numbers
/// are checked against Word's counting rules (<see cref="NumberUpdate.NumbersRight"/>, 5 ms). Numbers that are right
/// are left alone: after an Undo they are, and an update then would end the Redo.</item>
/// <item>Wrong numbers are updated (<see cref="NumberUpdate.Numbers"/>: the SEQ and REF fields only, so a table of
/// contents is not rebuilt; 40 numbers in about 35 ms). Not the breaks: a deletion adds no heading.</item>
/// <item>As one undo entry, "Update Numbers": WPS records a field update, so one Undo takes the update back and a second
/// the deletion, whose numbers are right again.</item>
/// <item>TexType's own writes count as seen (<see cref="DocumentWrite.Ended"/>): a command that removes numbers is not
/// followed by a second update.</item>
/// </list>
/// </summary>
internal sealed class WpsNumberWatch : IDisposable
{
    private const int IntervalMs = 250;

    private readonly WordApplication word;
    private readonly OfficeDispatcher ui;
    private readonly Timer timer;
    // the document last looked at, by name, and its counts then
    private string? document;
    private int fields = -1;
    private int sequences = -1;
    private bool updating;
    private bool posted;

    public WpsNumberWatch(WordApplication word, OfficeDispatcher ui)
    {
        this.word = word;
        this.ui = ui;
        timer = new Timer { Interval = IntervalMs };
        timer.Tick += (_, _) => Check(seen: false);
        word.WindowSelectionChange += OnSelectionChange;
        DocumentWrite.Ended += OnWritten;
        timer.Start();
    }

    private void OnSelectionChange(Selection selection)
    {
        if (posted) return;
        posted = true;
        ui.Post(() =>
        {
            posted = false;
            Check(seen: false);
        });
    }

    // TexType's write is not a deletion of the user's: its counts are the new state.
    private void OnWritten() => Check(seen: true);

    private void Check(bool seen)
    {
        if (updating) return;
        Documents? documents = null;
        Document? active = null;
        Range? content = null;
        Fields? all = null;
        try
        {
            documents = word.Documents;
            if (documents.Count == 0) return;
            active = word.ActiveDocument;
            var name = active.FullName;
            content = active.Content;
            all = content.Fields;
            var count = all.Count;
            if (name == document && count == fields && !seen) return;
            var sequenceCount = Sequences(all);
            var changed = name == document && sequenceCount != sequences && !seen;
            (document, fields, sequences) = (name, count, sequenceCount);
            // only numbers that are wrong are updated: after an Undo the numbers are right, and an update then would
            // end the Redo
            if (changed && !NumberUpdate.NumbersRight(active)) Update(active);
        }
        catch (COMException)
        {
            // WPS is busy (a dialog, an edit in progress): the next look tries again
        }
        finally
        {
            ComObjects.Release(all);
            ComObjects.Release(content);
            ComObjects.Release(active);
            ComObjects.Release(documents);
        }
    }

    private static int Sequences(Fields all)
    {
        var count = 0;
        foreach (Field field in all)
        {
            try { if (field.Type == WdFieldType.wdFieldSequence) count++; }
            finally { ComObjects.Release(field); }
        }
        return count;
    }

    private void Update(Document active)
    {
        updating = true;
        var record = word.UndoRecord;
        try
        {
            record.StartCustomRecord(Texts.UndoUpdateNumbers);
            try { NumberUpdate.Numbers(active); }
            finally { record.EndCustomRecord(); }
            word.StatusBar = Texts.Status(Texts.NumbersUpdated);
        }
        finally
        {
            ComObjects.Release(record);
            updating = false;
        }
        // the update's own result is the state now
        Check(seen: true);
    }

    public void Dispose()
    {
        timer.Stop();
        timer.Dispose();
        word.WindowSelectionChange -= OnSelectionChange;
        DocumentWrite.Ended -= OnWritten;
    }
}
