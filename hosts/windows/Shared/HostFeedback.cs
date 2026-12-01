using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows.Forms;

namespace TexType.Shared;

/// <summary>
/// Talks to the user: the host's status line where it has one (Word's status bar; PowerPoint has none), and message
/// boxes over the host's active window (<paramref name="window"/> answers its handle, zero when no window is open).
/// </summary>
public sealed class HostFeedback(Func<IntPtr> window, Action<string>? status)
{
    /// <summary>A command failed.</summary>
    public void Report(Exception error)
    {
        status?.Invoke(Texts.Status(error.Message));
        // The app has brought its open editor to the front; that says enough.
        if (error is AppErrorException { Code: ErrorCode.Busy }) return;
        MessageBox.Show(Owner(), error.Message, Texts.Caption, MessageBoxButtons.OK, MessageBoxIcon.Warning);
    }

    /// <summary>Something the user should know (nothing was done).</summary>
    public void Tell(string message)
    {
        status?.Invoke(Texts.Status(message));
        MessageBox.Show(Owner(), message, Texts.Caption, MessageBoxButtons.OK, MessageBoxIcon.Information);
    }

    /// <summary>Asks before a command changes the whole document or presentation.</summary>
    public bool Confirm(string question) =>
        MessageBox.Show(Owner(), question, Texts.Caption, MessageBoxButtons.OKCancel, MessageBoxIcon.Question)
        == DialogResult.OK;

    /// <summary>
    /// How a conversion went: the count in the status line; the formulas left as they were, with the reasons, in a
    /// message box (the first ten); <paramref name="none"/> when nothing was found to convert.
    /// </summary>
    public void Summary(int converted, List<string> failures, string? none = null)
    {
        status?.Invoke(Texts.Status(Texts.ConvertedCount(converted)));
        if (failures.Count == 0)
        {
            if (none is not null && converted == 0) Tell(none);
            return;
        }
        // the same reason once, with how many it holds for
        var reasons = failures.GroupBy(reason => reason).ToList();
        var lines = reasons.Take(10).Select(group => "• " + group.Key + (group.Count() > 1 ? Texts.Times(group.Count()) : string.Empty));
        var more = reasons.Count > 10 ? "\n…" : string.Empty;
        var text = Texts.ConvertedCount(converted) + "\n" + Texts.NotConverted(failures.Count) + "\n" + string.Join("\n", lines) + more;
        MessageBox.Show(Owner(), text, Texts.Caption, MessageBoxButtons.OK, MessageBoxIcon.Warning);
    }

    /// <summary>The host's active window, for dialogs over it; none when no window is open.</summary>
    public IWin32Window? Owner()
    {
        var handle = window();
        return handle == IntPtr.Zero ? null : new WindowHandle(handle);
    }

    private sealed class WindowHandle(IntPtr handle) : IWin32Window
    {
        public IntPtr Handle { get; } = handle;
    }
}
