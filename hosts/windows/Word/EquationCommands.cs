using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// The commands: insert an inline or display equation, edit the selected or double-clicked one. The document is read
/// when the command starts; the app's editor is awaited and its answer written back by <see cref="EditSession"/>.
/// </summary>
internal sealed class EquationCommands(WordApplication word, OfficeDispatcher ui, Hello hello)
{
    public void Insert(bool display) => Start(NewEquation.AtSelection(word, display));

    public void InsertNumbered(SettingsView settings) => Start(NewEquation.Numbered(word, settings));

    public void EditSelected(SettingsView settings)
    {
        var selection = word.Selection;
        try
        {
            Start(Existing(selection, settings) ?? throw new InvalidOperationException(Texts.NoEquationSelected));
        }
        finally
        {
            ComObjects.Release(selection);
        }
    }

    /// <summary>
    /// Opens the editor for the equation <paramref name="selection"/> is in (a double-click); false when it is in none,
    /// or when it is a MathType object that MathType itself is to open.
    /// </summary>
    public bool EditAt(Selection selection, SettingsView settings)
    {
        var edit = Existing(selection, settings);
        if (edit is null) return false;
        if (edit is ExistingMathType && !settings.MathTypeDoubleClickOpensEditor && MathTypeObjects.MathTypeInstalled())
        {
            edit.Dispose();
            return false;
        }
        Start(edit);
        return true;
    }

    private IEquationEdit? Existing(Selection selection, SettingsView settings) =>
        (IEquationEdit?)ExistingMathType.At(word, selection) ?? ExistingEquation.At(word, selection, settings.NumberFormat);

    // Each edit writes its answer through FormulaWriter.
    private void Start(IEquationEdit edit) => _ = EditSession.RunAsync(hello, edit, ui, error => Feedback.Report(word, error));
}
