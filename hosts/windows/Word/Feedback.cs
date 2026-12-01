using System;
using System.Collections.Generic;
using System.Windows.Forms;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>Talks to the user (<see cref="HostFeedback"/>): Word's status bar, and message boxes over Word's window.</summary>
internal static class Feedback
{
    /// <summary>A command failed.</summary>
    public static void Report(WordApplication word, Exception error) => For(word).Report(error);

    /// <summary>Something the user should know (nothing was done).</summary>
    public static void Tell(WordApplication word, string message) => For(word).Tell(message);

    /// <summary>Asks before a command changes the whole document.</summary>
    public static bool Confirm(WordApplication word, string question) => For(word).Confirm(question);

    /// <summary>How a conversion went (<see cref="HostFeedback.Summary"/>).</summary>
    public static void Summary(WordApplication word, int converted, List<string> failures, string? none = null) =>
        For(word).Summary(converted, failures, none);

    /// <summary>Word's active window, for dialogs over it; none when no document is open.</summary>
    public static IWin32Window? Owner(WordApplication word) => For(word).Owner();

    private static HostFeedback For(WordApplication word) => new(() => Window(word), text => word.StatusBar = text);

    private static IntPtr Window(WordApplication word)
    {
        var windows = word.Windows;
        try
        {
            if (windows.Count == 0) return IntPtr.Zero;
            var window = word.ActiveWindow;
            try { return new IntPtr(window.Hwnd); }
            finally { ComObjects.Release(window); }
        }
        finally
        {
            ComObjects.Release(windows);
        }
    }
}
