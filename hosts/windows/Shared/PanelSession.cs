using System;
using System.Diagnostics;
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

    /// <summary>Where an insert from the panel goes: the equation the panel shows, or a new formula in <paramref name="mark"/>'s shape.</summary>
    IEquationEdit Target(PanelMark mark);

    /// <summary>Whether the panel stays open once <paramref name="written"/> is written (else it closes).</summary>
    bool StaysOpen(Formula written);
}

/// <summary>
/// Where the caret is in the text (<paramref name="Start"/>, <paramref name="End"/>), as the panel watches it while it is
/// open; <paramref name="InEquation"/>: the host says the caret is in an equation, which at an equation's edge differs
/// at one place (the side of the edge, which the arrow keys change without moving the caret's place).
/// </summary>
public readonly record struct WatchedCaret(int Start, int End, bool InEquation = false);

/// <summary>
/// The add-in's side of the formula panel (decided 2026-12-07; the panel itself is the app's). Opened by the user
/// (<see cref="Open"/>: the ribbon, a double-click, the panel's shortcut), the panel shows what the caret is at: a
/// caret move after a rest at once, moves close together once the caret rests (<see cref="CaretMoved"/>), until the user
/// closes the panel; what it shows goes to the app in order on one connection kept open. Another connection stays open
/// meanwhile, waiting for what the user does in the panel: an insert is written through the host's
/// <see cref="IEquationEdit"/> (the app makes the formula) and its outcome goes back with the next wait (the reason
/// shows in the panel when it is not written; the panel gives the document the focus back itself, and closes when the
/// host says so: <see cref="IPanelHost.StaysOpen"/>); the shortcut opens the panel.
/// The add-in waits from the host's start (<see cref="Start"/>), so the shortcut works before the panel was ever
/// opened. When the app goes away the session ends; the next <see cref="Start"/> (a host window activated) or
/// <see cref="Open"/> begins it again.
/// </summary>
public sealed class PanelSession : IDisposable
{
    // a caret move after this long without one is followed at once; moves closer together (typing, a drag) are followed
    // once the caret rests this long
    private const int RestMs = 150;
    private readonly Hello hello;
    private readonly OfficeDispatcher ui;
    private readonly IPanelHost host;
    private readonly Action<Exception> report;
    private readonly Timer rest;
    // since the panel last followed the caret (not running before the first time)
    private readonly Stopwatch sinceFollowed = new();
    // what the panel shows goes to the app in order (requests on separate connections may be answered out of order);
    // one not sent yet is replaced by a newer one
    private readonly object sending = new();
    private Panel? unsent;
    private bool sendingNow;
    // the session's requests (what the panel shows, the formulas inserts write) take turns on one connection kept open:
    // a connection is about 14 ms to open (Word 16, measured 2026-12-07)
    private readonly System.Threading.SemaphoreSlim lane = new(1, 1);
    private AppClient.AppConnection? kept;
    // a host that does not tell typing as a selection change: where its caret is in the text, read while the panel is
    // open, and the last place read
    private readonly Func<WatchedCaret?>? caretPlace;
    private readonly Timer? watch;
    private WatchedCaret? lastPlace;
    private bool open;
    private bool waiting;
    // the numbered-equation button: the next new formula is numbered
    private bool numbered;

    /// <summary>
    /// Create it on Office's UI thread. <paramref name="caretPlace"/>: for a host that tells no selection change while
    /// the user types (Word, measured 2026-12-07; WPS does) or none when the caret goes to the other side of an
    /// equation's edge (PowerPoint), where the caret is (null when it cannot be read now), read every moment while the
    /// panel is open: a change is a caret move. Scrolling changes nothing there, so the panel does not move while the
    /// user scrolls.
    /// </summary>
    public PanelSession(Hello hello, OfficeDispatcher ui, IPanelHost host, Action<Exception> report, Func<WatchedCaret?>? caretPlace = null)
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
            Follow();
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

    /// <summary>
    /// The caret moved: the open panel follows at once when the caret had rested (a click), else once it rests (typing,
    /// a drag, the arrow keys held).
    /// </summary>
    public void CaretMoved()
    {
        if (!open) return;
        if (!rest.Enabled && (!sinceFollowed.IsRunning || sinceFollowed.ElapsedMilliseconds >= RestMs))
        {
            sinceFollowed.Restart();
            // once the host has finished what raised the move
            ui.Post(Follow);
            return;
        }
        rest.Stop();
        rest.Start();
    }

    // The panel follows the caret; on the host's thread, outside any call of the host's (a failure is told instead of
    // reaching it).
    private void Follow()
    {
        try
        {
            if (!open) return;
            sinceFollowed.Restart();
            // the watch takes the place followed as known: a move the host told is not followed twice
            if (caretPlace is not null) lastPlace = caretPlace();
            Show(focus: false, chosen: false);
        }
        catch (Exception error) { report(error); }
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
        lock (sending)
        {
            unsent = request;
            if (sendingNow) return;
            sendingNow = true;
        }
        _ = SendAsync();
    }

    // Sends the panel's requests until none is left unsent.
    private async Task SendAsync()
    {
        while (true)
        {
            Panel request;
            lock (sending)
            {
                if (unsent is null)
                {
                    sendingNow = false;
                    return;
                }
                request = unsent;
                unsent = null;
            }
            try
            {
                await RequestAsync(request).ConfigureAwait(false);
            }
            catch (Exception error)
            {
                // the panel is not shown: the session goes on (its wait ends it when the app has gone, and a wait
                // started again beside it would be cancelled)
                await ui.InvokeAsync(() =>
                {
                    if (request.Focus || !AppGone(error)) report(error);
                }).ConfigureAwait(false);
            }
        }
    }

    // The answer to one request on the kept connection, when its turn comes; a kept connection the app has closed (it
    // was started again) is opened again once.
    private async Task<ResponseBody> RequestAsync(RequestBody request)
    {
        await lane.WaitAsync().ConfigureAwait(false);
        try
        {
            if (kept is { } connection)
            {
                // the requests are the same when sent again (what the panel shows, a formula made)
                try
                {
                    return await connection.SendAsync(request).ConfigureAwait(false);
                }
                catch (IOException)
                {
                    connection.Dispose();
                    kept = null;
                }
                // an answer that breaks the protocol leaves the connection in an unknown state; an error answer does not
                catch (Exception error) when (error is not AppErrorException)
                {
                    connection.Dispose();
                    kept = null;
                    throw;
                }
            }
            var fresh = await AppClient.AppConnection.OpenAsync(hello).ConfigureAwait(false);
            kept = fresh;
            try
            {
                return await fresh.SendAsync(request).ConfigureAwait(false);
            }
            catch (Exception error) when (error is not AppErrorException)
            {
                fresh.Dispose();
                kept = null;
                throw;
            }
        }
        finally
        {
            lane.Release();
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
            var answer = await RequestAsync(new WriteFormula(insert.Latex, edit.Request)).ConfigureAwait(false);
            var formula = (answer as FormulaEdited ?? throw new ProtocolException($"the app answered writeFormula with {answer.GetType().Name}")).Formula;
            // the place is let go in the same call as the write: a call of its own waits behind the host's redrawing
            // (up to 47 ms in Word 16, measured 2026-12-07), and the panel learns the insert is written only after it
            var target = edit;
            edit = null;
            var stays = await ui.InvokeAsync(() =>
            {
                try
                {
                    target.Apply(formula);
                    numbered = false;
                }
                finally
                {
                    target.Dispose();
                }
                if (host.StaysOpen(formula)) return true;
                // the panel closes: it follows the caret again once it is opened
                open = false;
                rest.Stop();
                watch?.Stop();
                return false;
            }).ConfigureAwait(false);
            return new PanelWritten(Close: !stays);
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
        kept?.Dispose();
        lane.Dispose();
    }
}
