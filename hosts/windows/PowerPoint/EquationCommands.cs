using System;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;

namespace TexType.PowerPoint;

/// <summary>
/// The commands: insert an inline or display formula, edit the selected one. The slide is read when the command starts;
/// the app's editor is awaited and its answer written back by <see cref="EditSession"/>.
/// </summary>
internal sealed class EquationCommands(Application application, OfficeDispatcher ui, Hello hello, HostFeedback feedback)
{
    public void Insert(bool display) => Start(NewEquation.AtSelection(application, display));

    public void EditSelected() =>
        Start(ExistingEquation.AtSelection(application) ?? throw new InvalidOperationException(Texts.NoEquationSelected));

    private void Start(IEquationEdit edit) => _ = EditSession.RunAsync(hello, edit, ui, feedback.Report);
}
