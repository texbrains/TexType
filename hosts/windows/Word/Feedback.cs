using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows.Forms;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>Talks to the user: Word's status bar, and message boxes over Word's window.</summary>
internal static class Feedback
{
    /// <summary>A command failed.</summary>
    public static void Report(WordApplication word, Exception error)
    {
        word.StatusBar = Texts.Status(error.Message);
        System.IO.File.AppendAllText(System.IO.Path.Combine(System.IO.Path.GetDirectoryName(typeof(Feedback).Assembly.Location)!, "probe-errors.txt"), DateTime.Now + " " + error + "\n\n"); // PROBE: remove
        // The app has brought its open editor to the front; that says enough.
        if (error is AppErrorException { Code: ErrorCode.Busy }) return;
        MessageBox.Show(Owner(word), error.Message, Texts.Caption, MessageBoxButtons.OK, MessageBoxIcon.Warning);
    }

    /// <summary>Something the user should know (nothing was done).</summary>
    public static void Tell(WordApplication word, string message)
    {
        word.StatusBar = Texts.Status(message);
        MessageBox.Show(Owner(word), message, Texts.Caption, MessageBoxButtons.OK, MessageBoxIcon.Information);
    }

    /// <summary>Asks before a command changes the whole document.</summary>
    public static bool Confirm(WordApplication word, string question) =>
        MessageBox.Show(Owner(word), question, Texts.Caption, MessageBoxButtons.OKCancel, MessageBoxIcon.Question)
        == DialogResult.OK;

    /// <summary>
    /// How a conversion went: the count in the status bar; the equations left as they were, with the reasons, in a
    /// message box (the first ten); <paramref name="none"/> when nothing was found to convert.
    /// </summary>
    public static void Summary(WordApplication word, int converted, List<string> failures, string? none = null)
    {
        word.StatusBar = Texts.Status(Texts.ConvertedCount(converted));
        if (failures.Count == 0)
        {
            if (none is not null && converted == 0) Tell(word, none);
            return;
        }
        var lines = failures.Take(10).Select(reason => "• " + reason);
        var more = failures.Count > 10 ? "\n…" : string.Empty;
        var text = Texts.ConvertedCount(converted) + "\n" + Texts.NotConverted(failures.Count) + "\n" + string.Join("\n", lines) + more;
        MessageBox.Show(Owner(word), text, Texts.Caption, MessageBoxButtons.OK, MessageBoxIcon.Warning);
    }

    /// <summary>Word's active window, for dialogs over it; none when no document is open.</summary>
    public static IWin32Window? Owner(WordApplication word)
    {
        var windows = word.Windows;
        try
        {
            if (windows.Count == 0) return null;
            var window = word.ActiveWindow;
            try { return new WindowHandle(new IntPtr(window.Hwnd)); }
            finally { ComObjects.Release(window); }
        }
        finally
        {
            ComObjects.Release(windows);
        }
    }

    private sealed class WindowHandle(IntPtr handle) : IWin32Window
    {
        public IntPtr Handle { get; } = handle;
    }
}
