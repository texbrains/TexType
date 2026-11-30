using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// One change to the document: everything written until Dispose is one entry of the undo list. Every write of the
/// add-in goes through one, which keeps three rules of Word and WPS in one place:
/// <list type="bullet">
/// <item>Whatever the change needs from the document is read before it starts. Word silently ends a custom undo
/// record when WordOpenXML is read inside it, and every later write becomes an undo entry of its own.</item>
/// <item>The selection is moved onto the range being written first. WPS's Undo restores an equation that was
/// rewritten with the caret inside it with its first characters emptied (WPS 12.1.0.29681), and Word refuses the import
/// ("cannot edit Range") inside a hyperlink and in the last paragraph when the selection is elsewhere and the screen
/// is not updated (Word 16, measured).</item>
/// <item>In WPS a failed call inside the record makes WPS roll back the whole record when it ends, so WPS paths
/// must not call members that fail there.</item>
/// <item>The undo record and the selection are the active window's, so the target's document is activated first:
/// the user may have switched documents while the app worked.</item>
/// <item>Word does not update the screen until the write ends: with it on, Word lays out the rest of the document after
/// each change (a paragraph mark inserted before 40 numbered equations: 60 to 125 ms; with it off, under 1 ms; Word 16,
/// measured). WPS showed no difference, so it is left alone there.</item>
/// </list>
/// </summary>
internal sealed class DocumentWrite : IDisposable
{
    private readonly UndoRecord record;
    private readonly WordApplication word;
    private readonly bool screen;

    public DocumentWrite(WordApplication word, string name, Range target)
    {
        this.word = word;
        var document = target.Document;
        try { document.Activate(); }
        finally { ComObjects.Release(document); }
        target.Select();
        screen = word.ScreenUpdating;
        if (!OfficeHost.IsWps && screen) word.ScreenUpdating = false;
        record = word.UndoRecord;
        record.StartCustomRecord(name);
    }

    /// <summary>Raised after every write of the add-in's has ended (its undo entry closed).</summary>
    public static event Action? Ended;

    public void Dispose()
    {
        try { record.EndCustomRecord(); }
        finally
        {
            ComObjects.Release(record);
            if (!OfficeHost.IsWps && screen) word.ScreenUpdating = true;
        }
        Ended?.Invoke();
    }
}
