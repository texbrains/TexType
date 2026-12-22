using System;
using Task = System.Threading.Tasks.Task;

namespace TexType.Shared;

/// <summary>
/// The settings the add-in acts on, as the app last gave them: read when the add-in starts, after each command and
/// after the user changes one in the ribbon. The ribbon and the double-click need an answer at once, so they read this copy; until the app
/// has answered it holds the defaults. The settings themselves are the app's (core/settings).
/// </summary>
public sealed class SettingsCache(OfficeDispatcher ui, Hello hello)
{
    public SettingsView Current { get; private set; } = SettingsView.Default;

    /// <summary>Raised on Office's UI thread when <see cref="Current"/> has changed.</summary>
    public event Action? Changed;

    public void Refresh() => _ = Run(new GetSettings(), report: null);

    /// <summary>Sets the format new equations are inserted in; a failure is reported through <paramref name="report"/>.</summary>
    public void SetInsertFormat(EquationFormat format, Action<Exception> report) =>
        _ = Run(new SetInsertFormat(format), report);

    /// <summary>Remembers the number format the user chose last; a failure is reported through <paramref name="report"/>.</summary>
    public void SetNumberFormat(NumberPattern format, Action<Exception> report) =>
        _ = Run(new SetNumberPattern(format.Text), report);

    private async Task Run(RequestBody request, Action<Exception>? report)
    {
        try
        {
            var answer = await AppClient.SendAsync(hello, request).ConfigureAwait(false);
            if (answer is not UserSettings settings)
                throw new ProtocolException($"the app answered {request.GetType().Name} with {answer.GetType().Name}");
            var view = SettingsView.From(settings);
            await ui.InvokeAsync(() =>
            {
                Current = view;
                Texts.Follow(view.Language);
                Changed?.Invoke();
            }).ConfigureAwait(false);
        }
        catch (Exception error) when (report is not null)
        {
            await ui.InvokeAsync(() => report(error)).ConfigureAwait(false);
        }
        catch (Exception)
        {
            // The app may not be running yet: the copy stays as it is until the next read.
        }
    }
}
