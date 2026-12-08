using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace TexType.Shared;

/// <summary>A place a formula from the panel is written to: the request describing it, and how the formula is written.</summary>
public interface IEquationEdit : IDisposable
{
    EditEquation Request { get; }

    /// <summary>Writes the formula into the document or slide; on Office's UI thread.</summary>
    void Apply(Formula formula);
}

/// <summary>What a host gives the formula panel; called on Office's UI thread.</summary>
public interface IPanelHost
{
    /// <summary>
    /// The panel for what the caret is at now (<paramref name="focus"/>: the user opened it, the panel takes the
    /// focus); null when no document window is open. <paramref name="numbered"/>: a new formula is to be numbered (the
    /// numbered-equation button); <paramref name="chosen"/>: the user opened it on an equation (edit, a double-click),
    /// which counts also where the caret only touches it.
    /// </summary>
    Panel? Describe(bool focus, bool numbered, bool chosen);

    /// <summary>Where an insert from the panel goes: the equation the caret is on, or a new formula in <paramref name="mark"/>'s shape.</summary>
    IEquationEdit Target(PanelMark mark);
}

/// <summary>
/// The add-in's side of the formula panel (decided 2026-12-07; the panel itself is the app's). Opened by the user
/// (<see cref="Open"/>: the ribbon, a double-click, the panel's shortcut), the panel shows what the caret is at: each
/// caret move is sent a moment after the caret rests (<see cref="CaretMoved"/>) until the user closes the panel. One connection
/// stays open meanwhile, waiting for what the user does in the panel: an insert is written through the host's
/// <see cref="IEquationEdit"/> (the app makes the formula) and its outcome goes back with the next wait (the reason
/// shows in the panel when it is not written; the panel gives the document the focus back itself); the shortcut opens
/// the panel.
/// The add-in waits from the host's start (<see cref="Start"/>), so the shortcut works before the panel was ever
/// opened. When the app goes away the session ends; the next <see cref="Start"/> (a host window activated) or
/// <see cref="Open"/> begins it again.
/// </summary>
public sealed class PanelSession : IDisposable
{
    // how long the caret rests before the panel follows it
    private const int RestMs = 150;
    private readonly Hello hello;
    private readonly OfficeDispatcher ui;
    private readonly IPanelHost host;
    private readonly Action<Exception> report;
    private readonly Timer rest;
    // a host that does not tell typing as a selection change: where its caret is in the text, read while the panel is
    // open, and the last place read
    private readonly Func<(int Start, int End)?>? caretPlace;
    private readonly Timer? watch;
    private (int Start, int End)? lastPlace;
    private bool open;
    private bool waiting;
    // the numbered-equation button: the next new formula is numbered
    private bool numbered;

    /// <summary>
    /// Create it on Office's UI thread. <paramref name="caretPlace"/>: for a host that tells no selection change while
    /// the user types (Word, measured 2026-12-07; WPS does), where the caret is in the text (null when it cannot be read
    /// now), read every moment while the panel is open: a change is a caret move. Scrolling changes nothing there, so
    /// the panel does not move while the user scrolls.
    /// </summary>
    public PanelSession(Hello hello, OfficeDispatcher ui, IPanelHost host, Action<Exception> report, Func<(int Start, int End)?>? caretPlace = null)
    {
        this.hello = hello;
        this.ui = ui;
        this.host = host;
        this.report = report;
        this.caretPlace = caretPlace;
        rest = new Timer { Interval = RestMs };
        rest.Tick += (_, _) =>
        {
            rest.Stop();
            // a timer of the host's thread: a failure is told instead of reaching the host
            try { Show(focus: false, chosen: false); }
            catch (Exception error) { report(error); }
        };
        if (caretPlace is null) return;
        watch = new Timer { Interval = RestMs };
        watch.Tick += (_, _) =>
        {
            try
            {
                var place = caretPlace();
                if (place is null || place == lastPlace) return;
                lastPlace = place;
                CaretMoved();
            }
            // a host that cannot answer now (busy, closing) is asked again at the next moment
            catch (Exception error) when (error is InvalidOperationException or COMException)
            {
            }
            // any other failure is a fault: told once, and the watch stops
            catch (Exception error)
            {
                watch.Stop();
                report(error);
            }
        };
    }

    /// <summary>
    /// Waits for the panel from now on (the host has started, or a window of it is active again after the app went
    /// away): the panel's shortcut works in this host only while its add-in waits. Nothing is shown.
    /// </summary>
    public void Start()
    {
        if (waiting) return;
        waiting = true;
        _ = WaitAsync();
    }

    /// <summary>
    /// The user opens the panel (<paramref name="numberedFormula"/>: for a numbered display equation;
    /// <paramref name="onEquation"/>: on the equation at the selection, edit or a double-click).
    /// </summary>
    public void Open(bool numberedFormula = false, bool onEquation = false)
    {
        numbered = numberedFormula;
        open = true;
        Show(focus: true, onEquation);
        Start();
        if (watch is null) return;
        lastPlace = caretPlace!();
        watch.Start();
    }

    /// <summary>The caret moved: the open panel follows once it rests.</summary>
    public void CaretMoved()
    {
        if (!open) return;
        rest.Stop();
        rest.Start();
    }

    private void Show(bool focus, bool chosen)
    {
        Panel? request;
        try
        {
            request = host.Describe(focus, numbered, chosen);
        }
        // following the caret: a place the host cannot describe now (a selection over several equations, a busy host
        // refusing the call) is skipped; the next caret move is followed again. Opened by the user, the reason is told.
        catch (Exception error) when (!focus && error is InvalidOperationException or COMException)
        {
            return;
        }
        if (request is null) return;
        _ = ShowAsync(request);
    }

    private async Task ShowAsync(Panel request)
    {
        try
        {
            await AppClient.SendAsync(hello, request).ConfigureAwait(false);
        }
        catch (Exception error)
        {
            await ui.InvokeAsync(() => Ended(error, tell: request.Focus || !AppGone(error))).ConfigureAwait(false);
        }
    }

    private async Task WaitAsync()
    {
        try
        {
            using var connection = await AppClient.AppConnection.OpenAsync(hello).ConfigureAwait(false);
            PanelAfter? after = null;
            while (true)
            {
                var answer = await connection.SendAsync(new PanelWait(after)).ConfigureAwait(false);
                after = null;
                switch (answer)
                {
                    case PanelInsert insert:
                        after = await InsertAsync(insert).ConfigureAwait(false);
                        break;
                    case PanelClosed:
                        await ui.InvokeAsync(() =>
                        {
                            open = false;
                            watch?.Stop();
                        }).ConfigureAwait(false);
                        break;
                    case PanelSummon:
                        await ui.InvokeAsync(() =>
                        {
                            // the shortcut is the user's command: its failure is told, the session goes on
                            try { Open(); }
                            catch (Exception error) { report(error); }
                        }).ConfigureAwait(false);
                        break;
                    default:
                        throw new ProtocolException($"the app answered panelWait with {answer.GetType().Name}");
                }
            }
        }
        catch (Exception error)
        {
            // the app quitting (or started again) ends the session without a word: the user's next command says it
            // when the app is not running
            await ui.InvokeAsync(() => Ended(error, tell: !AppGone(error))).ConfigureAwait(false);
        }
    }

    // The app is not there (any more): it was quit, or started again.
    private static bool AppGone(Exception error) => error is AppNotRunningException or IOException;

    // The session ends: the app went away or broke the protocol. The next Start or Open begins it again.
    private void Ended(Exception error, bool tell)
    {
        rest.Stop();
        watch?.Stop();
        open = false;
        waiting = false;
        if (tell) report(error);
    }

    // An insert from the panel, written where the caret is now: written, or why not (worded for the user).
    private async Task<PanelAfter> InsertAsync(PanelInsert insert)
    {
        IEquationEdit? edit = null;
        try
        {
            edit = await ui.InvokeAsync(() => host.Target(insert.Mark)).ConfigureAwait(false);
            var answer = await AppClient.SendAsync(hello, new WriteFormula(insert.Latex, edit.Request)).ConfigureAwait(false);
            var formula = (answer as FormulaEdited ?? throw new ProtocolException($"the app answered writeFormula with {answer.GetType().Name}")).Formula;
            await ui.InvokeAsync(() =>
            {
                edit.Apply(formula);
                numbered = false;
            }).ConfigureAwait(false);
            return new PanelWritten();
        }
        // the formula is not written: the reason shows in the panel, which keeps it (the app's reason is worded; a
        // host's refusal, such as a locked range, is the host's message)
        catch (Exception error) when (error is not ProtocolException and not AppNotRunningException)
        {
            return new PanelRefused(error.Message);
        }
        finally
        {
            if (edit is not null) await ui.InvokeAsync(edit.Dispose).ConfigureAwait(false);
        }
    }

    public void Dispose()
    {
        rest.Dispose();
        watch?.Dispose();
    }
}
