using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

namespace TexType.PowerPoint;

/// <summary>
/// PowerPoint takes an equation into text, or an OLE shape from another presentation, only through the clipboard.
/// This keeps that transport from disturbing the user: the user's clipboard is saved before and put back afterwards,
/// and waits serve other programs' clipboard requests instead of blocking them. On Office's UI thread only.
/// </summary>
internal static class Clipboard
{
    private const uint CfText = 1, CfBitmap = 2, CfMetafilePict = 3, CfOemText = 7, CfDib = 8,
        CfPalette = 9, CfUnicodeText = 13, CfEnhMetafile = 14, CfLocale = 16, CfDibV5 = 17;
    private const long MaximumSnapshotBytes = 64L * 1024 * 1024;
    private static int depth;
    private static Snapshot? outer;
    private static OwnerWindow? owner;

    /// <summary>Saves the user's clipboard now and puts it back when disposed; nested scopes share the outermost copy.</summary>
    public static IDisposable Preserve()
    {
        if (depth++ == 0) outer = Snapshot.TryCapture();
        return new Scope();
    }

    /// <summary>
    /// Waits <paramref name="milliseconds"/> serving only sent messages (WM_RENDERFORMAT from a program reading data
    /// PowerPoint copied lazily); posted work such as ribbon callbacks does not run.
    /// </summary>
    public static void ServeSentMessages(int milliseconds)
    {
        const uint QsSendMessage = 0x0040;
        const uint PmQsSendMessage = QsSendMessage << 16;
        var deadline = Environment.TickCount + milliseconds;
        for (int remaining; (remaining = deadline - Environment.TickCount) > 0;)
        {
            MsgWaitForMultipleObjectsEx(0, IntPtr.Zero, (uint)remaining, QsSendMessage, 0);
            PeekMessage(out _, IntPtr.Zero, 0, 0, PmQsSendMessage);
        }
    }

    /// <summary>Makes <paramref name="bytes"/> the clipboard's only content, as the registered format <paramref name="formatName"/>.</summary>
    public static void Place(string formatName, byte[] bytes)
    {
        var format = RegisterClipboardFormat(formatName);
        if (format == 0) throw new InvalidOperationException($"Windows did not register the clipboard format {formatName}.");
        owner ??= new OwnerWindow();
        if (!TryOpen(owner.Handle)) throw new InvalidOperationException($"The clipboard is in use (held by {Holder()}).");
        try
        {
            if (!EmptyClipboard()) throw new InvalidOperationException("Windows did not clear the clipboard.");
            var memory = GlobalAlloc(GmemMoveable, (UIntPtr)bytes.Length);
            if (memory == IntPtr.Zero) throw new OutOfMemoryException("No memory for the clipboard data.");
            var pointer = GlobalLock(memory);
            if (pointer == IntPtr.Zero)
            {
                GlobalFree(memory);
                throw new OutOfMemoryException("The clipboard data could not be written.");
            }
            Marshal.Copy(bytes, 0, pointer, bytes.Length);
            GlobalUnlock(memory);
            if (SetClipboardData(format, memory) == IntPtr.Zero)
            {
                GlobalFree(memory);
                throw new InvalidOperationException("Windows did not accept the clipboard data.");
            }
        }
        finally
        {
            CloseClipboard();
        }
    }

    /// <summary>The program holding the clipboard open, for messages.</summary>
    public static string Holder()
    {
        try
        {
            var window = GetOpenClipboardWindow();
            if (window == IntPtr.Zero) return "nobody";
            GetWindowThreadProcessId(window, out var processId);
            using var process = System.Diagnostics.Process.GetProcessById((int)processId);
            return process.ProcessName;
        }
        catch (Exception)
        {
            return "unknown";
        }
    }

    private const uint GmemMoveable = 0x0002;

    private static bool TryOpen(IntPtr window)
    {
        for (var attempt = 0; attempt < 10; attempt++)
        {
            if (OpenClipboard(window)) return true;
            ServeSentMessages(30 + 20 * attempt);
        }
        return false;
    }

    private sealed class Scope : IDisposable
    {
        private bool disposed;

        public void Dispose()
        {
            if (disposed) return;
            disposed = true;
            if (--depth != 0) return;
            var snapshot = outer;
            outer = null;
            snapshot?.Restore();
        }
    }

    private sealed class Snapshot(List<(uint Format, byte[]? Bytes, IntPtr Metafile)> items)
    {
        public static Snapshot? TryCapture()
        {
            try
            {
                if (!TryOpen(IntPtr.Zero)) return null;
                var items = new List<(uint, byte[]?, IntPtr)>();
                try
                {
                    var formats = new List<uint>();
                    for (var format = EnumClipboardFormats(0); format != 0; format = EnumClipboardFormats(format))
                        formats.Add(format);
                    long total = 0;
                    foreach (var format in formats)
                    {
                        if (IsSkipped(format, formats)) continue;
                        var handle = GetClipboardData(format);
                        if (handle == IntPtr.Zero) continue;
                        if (format == CfEnhMetafile)
                        {
                            var copy = CopyEnhMetaFile(handle, null);
                            if (copy != IntPtr.Zero) items.Add((format, null, copy));
                            continue;
                        }
                        var size = (long)GlobalSize(handle).ToUInt64();
                        if (size <= 0) continue;
                        total += size;
                        // too large to hold: the transport's content stays rather than a partial clipboard
                        if (total > MaximumSnapshotBytes)
                        {
                            Release(items);
                            return null;
                        }
                        var pointer = GlobalLock(handle);
                        if (pointer == IntPtr.Zero) continue;
                        try
                        {
                            var bytes = new byte[size];
                            Marshal.Copy(pointer, bytes, 0, bytes.Length);
                            items.Add((format, bytes, IntPtr.Zero));
                        }
                        finally
                        {
                            GlobalUnlock(handle);
                        }
                    }
                }
                finally
                {
                    CloseClipboard();
                }
                return new Snapshot(items);
            }
            catch (Exception)
            {
                return null;
            }
        }

        public void Restore()
        {
            try
            {
                owner ??= new OwnerWindow();
                if (!TryOpen(owner.Handle))
                {
                    Release(items);
                    return;
                }
                try
                {
                    EmptyClipboard();
                    foreach (var (format, bytes, metafile) in items)
                    {
                        if (metafile != IntPtr.Zero)
                        {
                            if (SetClipboardData(format, metafile) == IntPtr.Zero) DeleteEnhMetaFile(metafile);
                            continue;
                        }
                        var memory = GlobalAlloc(GmemMoveable, (UIntPtr)bytes!.Length);
                        if (memory == IntPtr.Zero) continue;
                        var pointer = GlobalLock(memory);
                        if (pointer == IntPtr.Zero)
                        {
                            GlobalFree(memory);
                            continue;
                        }
                        Marshal.Copy(bytes, 0, pointer, bytes.Length);
                        GlobalUnlock(memory);
                        if (SetClipboardData(format, memory) == IntPtr.Zero) GlobalFree(memory);
                    }
                }
                finally
                {
                    CloseClipboard();
                }
            }
            catch (Exception)
            {
                // the user's clipboard could not be put back: it holds the transport's content
            }
        }

        private static void Release(List<(uint Format, byte[]? Bytes, IntPtr Metafile)> items)
        {
            foreach (var item in items)
                if (item.Metafile != IntPtr.Zero) DeleteEnhMetaFile(item.Metafile);
            items.Clear();
        }

        // GDI-handle formats cannot be copied as memory, and Windows makes the text and bitmap variants again from the
        // formats put back. OLE's own markers point at the previous owner's data object, which is gone.
        private static bool IsSkipped(uint format, List<uint> formats)
        {
            if (format is CfBitmap or CfMetafilePict or CfPalette) return true;
            if (format is CfText or CfOemText or CfLocale && formats.Contains(CfUnicodeText)) return true;
            if (format == CfDibV5 && formats.Contains(CfDib)) return true;
            if (format is >= 0x0080 and <= 0x008F) return true; // display / owner-display formats
            if (format is >= 0x0200 and <= 0x03FF) return true; // private and GDI-object ranges
            if (format < 0xC000) return false;
            var name = new StringBuilder(128);
            if (GetClipboardFormatName(format, name, name.Capacity) == 0) return false;
            return name.ToString() is "DataObject" or "Ole Private Data" or "OLE Clipboard Persist On Flush";
        }
    }

    // SetClipboardData fails after EmptyClipboard when the clipboard was opened without an owner window.
    private sealed class OwnerWindow : System.Windows.Forms.NativeWindow
    {
        public OwnerWindow() =>
            CreateHandle(new System.Windows.Forms.CreateParams
            {
                Caption = "TexType PowerPoint clipboard",
                Parent = new IntPtr(-3), // HWND_MESSAGE
            });
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeMessage
    {
        public IntPtr Hwnd;
        public uint Message;
        public UIntPtr WParam;
        public IntPtr LParam;
        public uint Time;
        public int X;
        public int Y;
    }

    [DllImport("user32.dll")]
    private static extern uint MsgWaitForMultipleObjectsEx(uint count, IntPtr handles, uint milliseconds, uint wakeMask, uint flags);
    [DllImport("user32.dll")]
    private static extern bool PeekMessage(out NativeMessage message, IntPtr window, uint filterMin, uint filterMax, uint remove);
    [DllImport("user32.dll")]
    private static extern IntPtr GetOpenClipboardWindow();
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);
    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool OpenClipboard(IntPtr owner);
    [DllImport("user32.dll")]
    private static extern bool CloseClipboard();
    [DllImport("user32.dll")]
    private static extern bool EmptyClipboard();
    [DllImport("user32.dll")]
    private static extern uint EnumClipboardFormats(uint format);
    [DllImport("user32.dll")]
    private static extern IntPtr GetClipboardData(uint format);
    [DllImport("user32.dll")]
    private static extern IntPtr SetClipboardData(uint format, IntPtr memory);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetClipboardFormatName(uint format, StringBuilder name, int capacity);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern uint RegisterClipboardFormat(string format);
    [DllImport("kernel32.dll")]
    private static extern IntPtr GlobalAlloc(uint flags, UIntPtr bytes);
    [DllImport("kernel32.dll")]
    private static extern IntPtr GlobalFree(IntPtr memory);
    [DllImport("kernel32.dll")]
    private static extern IntPtr GlobalLock(IntPtr memory);
    [DllImport("kernel32.dll")]
    private static extern bool GlobalUnlock(IntPtr memory);
    [DllImport("kernel32.dll")]
    private static extern UIntPtr GlobalSize(IntPtr memory);
    [DllImport("gdi32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr CopyEnhMetaFile(IntPtr metafile, string? fileName);
    [DllImport("gdi32.dll")]
    private static extern bool DeleteEnhMetaFile(IntPtr metafile);
}
