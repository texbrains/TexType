using System;
using System.Threading.Tasks;

namespace TexType.Shared;

/// <summary>One formula being edited: the request for the app, and how its answer is written into the host.</summary>
public interface IEquationEdit : IDisposable
{
    EditEquation Request { get; }

    /// <summary>Writes the edited formula into the document or slide; on Office's UI thread.</summary>
    void Apply(Formula formula);
}

/// <summary>
/// The editor's round trip for one formula: the request is sent and the app's editor awaited off Office's UI thread; the
/// answer is written back on it. Every failure goes to <paramref name="report"/>, on the UI thread; the edit is disposed
/// there at the end.
/// </summary>
public static class EditSession
{
    public static async Task RunAsync(Hello hello, IEquationEdit edit, OfficeDispatcher ui, Action<Exception> report)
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
            await ui.InvokeAsync(() => report(error)).ConfigureAwait(false);
        }
        finally
        {
            await ui.InvokeAsync(edit.Dispose).ConfigureAwait(false);
        }
    }
}
