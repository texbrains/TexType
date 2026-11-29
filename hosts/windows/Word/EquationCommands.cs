using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using Task = System.Threading.Tasks.Task;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// The commands: insert an inline or display equation, edit the selected or double-clicked one. The document is read
/// when the command starts; the app's editor is awaited off Word's UI thread; the answer is written back on it.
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

    private void Start(IEquationEdit edit) => _ = RunAsync(edit);

    private async Task RunAsync(IEquationEdit edit)
    {
        try
        {
            var answer = await AppClient.SendAsync(hello, edit.Request).ConfigureAwait(false);
            switch (answer)
            {
                case FormulaEdited edited:
                    await ui.InvokeAsync(() => edit.Apply(edited.Formula)).ConfigureAwait(false);
                    break;
                case Cancelled:
                    break;
                default:
                    throw new ProtocolException($"the app answered editEquation with {answer.GetType().Name}");
            }
        }
        catch (Exception error)
        {
            await ui.InvokeAsync(() => Feedback.Report(word, error)).ConfigureAwait(false);
        }
        finally
        {
            await ui.InvokeAsync(edit.Dispose).ConfigureAwait(false);
        }
    }
}

/// <summary>One equation being edited: the request for the app, and how its answer is written into the document.</summary>
internal interface IEquationEdit : IDisposable
{
    EditEquation Request { get; }

    /// <summary>Writes the edited formula into the document (through <see cref="FormulaWriter"/>); on Word's UI thread.</summary>
    void Apply(Formula formula);
}
