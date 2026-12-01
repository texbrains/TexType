using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;

namespace TexType.PowerPoint;

/// <summary>
/// Left-button double-clicks on PowerPoint's slides, seen by a mouse hook on PowerPoint's own UI thread (WH_MOUSE; the
/// hook sees only this thread's mouse messages, nothing of other programs). PowerPoint takes mouse messages in order,
/// so when the second press is taken the first has been fully handled and PowerPoint can be asked what lies under the
/// pointer (a desktop-wide hook would see it earlier, on another thread, and could not call PowerPoint). Only presses on
/// the document window itself pair (its slide, thumbnails and notes: window classes <c>mdiClass</c> and
/// <c>paneClassDC</c>); presses on dialogs, menus, galleries and panes never do. <c>claim</c> decides at the second
/// press: true swallows it, so PowerPoint does not act on it (it would start MathType for a MathType object);
/// <c>after</c> runs afterwards with whether it was claimed.
/// </summary>
internal sealed class DoubleClickHook(Func<int, int, bool> claim, Action<bool> after) : IDisposable
{
    private const int WhMouse = 7;
    private const int HcAction = 0;
    private const int WmLButtonDown = 0x0201;
    private const int WmLButtonDblClk = 0x0203;
    private const int WmNcLButtonDown = 0x00A1;
    private const int WmNcLButtonDblClk = 0x00A3;
    private const uint HtClient = 1;
    private const int SmCxDoubleClick = 36;
    private const int SmCyDoubleClick = 37;
    private static readonly string[] PageClasses = ["mdiClass", "paneClassDC"];

    private HookProc? callback;
    private IntPtr hook;
    // the first press of a pair not yet complete
    private (IntPtr Window, long At, int X, int Y)? first;

    /// <summary>Installs the hook; on PowerPoint's UI thread.</summary>
    public void Start()
    {
        if (hook != IntPtr.Zero) return;
        callback = OnMouse;
        hook = SetWindowsHookEx(WhMouse, callback, IntPtr.Zero, GetCurrentThreadId());
        if (hook == IntPtr.Zero) throw new Win32Exception(Marshal.GetLastWin32Error(), "the double-click hook could not be installed");
    }

    private IntPtr OnMouse(int code, IntPtr wParam, IntPtr lParam)
    {
        // a peek (HC_NOREMOVE) is not acted on: once, when the message is taken
        if (code != HcAction) return CallNextHookEx(hook, code, wParam, lParam);
        var message = wParam.ToInt32();
        if (message is WmNcLButtonDown or WmNcLButtonDblClk)
        {
            first = null;
            return CallNextHookEx(hook, code, wParam, lParam);
        }
        if (message is not (WmLButtonDown or WmLButtonDblClk)) return CallNextHookEx(hook, code, wParam, lParam);
        var input = Marshal.PtrToStructure<MouseInput>(lParam);
        var onPage = input.HitTest == HtClient && Array.IndexOf(PageClasses, ClassOf(input.Window)) >= 0;
        if (!IsSecondPress(message, input, onPage)) return CallNextHookEx(hook, code, wParam, lParam);
        bool claimed;
        try { claimed = claim(input.Point.X, input.Point.Y); }
        catch (Exception) { claimed = false; }
        try { after(claimed); }
        catch (Exception) { /* the double-click goes on as PowerPoint's own */ }
        return claimed ? new IntPtr(1) : CallNextHookEx(hook, code, wParam, lParam);
    }

    // Windows pairs the presses itself (WM_LBUTTONDBLCLK) only for window classes that ask for it; otherwise they are
    // paired here, on the same page window, within the double-click time and distance.
    private bool IsSecondPress(int message, MouseInput input, bool onPage)
    {
        if (message == WmLButtonDblClk)
        {
            first = null;
            return onPage;
        }
        if (!onPage)
        {
            first = null;
            return false;
        }
        var now = (long)(Stopwatch.GetTimestamp() * (1000d / Stopwatch.Frequency));
        if (first is { } press && press.Window == input.Window && now - press.At >= 0 && now - press.At <= GetDoubleClickTime()
            && Math.Abs((long)input.Point.X - press.X) <= Math.Max(1, GetSystemMetrics(SmCxDoubleClick))
            && Math.Abs((long)input.Point.Y - press.Y) <= Math.Max(1, GetSystemMetrics(SmCyDoubleClick)))
        {
            first = null;
            return true;
        }
        first = (input.Window, now, input.Point.X, input.Point.Y);
        return false;
    }

    private static string ClassOf(IntPtr window)
    {
        var name = new StringBuilder(64);
        return GetClassName(window, name, name.Capacity) > 0 ? name.ToString() : string.Empty;
    }

    public void Dispose()
    {
        if (hook != IntPtr.Zero) UnhookWindowsHookEx(hook);
        hook = IntPtr.Zero;
        callback = null;
    }

    private delegate IntPtr HookProc(int code, IntPtr wParam, IntPtr lParam);

    [StructLayout(LayoutKind.Sequential)]
    private struct Point
    {
        public int X;
        public int Y;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MouseInput
    {
        public Point Point;
        public IntPtr Window;
        public uint HitTest;
        public UIntPtr ExtraInfo;
    }

    [DllImport("user32.dll", SetLastError = true)]
    private static extern IntPtr SetWindowsHookEx(int idHook, HookProc callback, IntPtr module, uint threadId);
    [DllImport("user32.dll")]
    private static extern bool UnhookWindowsHookEx(IntPtr hook);
    [DllImport("user32.dll")]
    private static extern IntPtr CallNextHookEx(IntPtr hook, int code, IntPtr wParam, IntPtr lParam);
    [DllImport("kernel32.dll")]
    private static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")]
    private static extern uint GetDoubleClickTime();
    [DllImport("user32.dll")]
    private static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetClassName(IntPtr window, StringBuilder name, int capacity);
}
