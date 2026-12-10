# temporary: presses real keys (virtual-key codes through SendInput, so the input method sees them as typing) while
# the TexType panel is the foreground window; refuses when another window is in front. -Keys: letters, digits, space.
param([string] $Keys, [string] $Process = 'TexType')
$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class RealKeys {
    [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort wVk; public ushort wScan; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Explicit, Size = 40)] struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KEYBDINPUT ki; }
    [DllImport("user32.dll")] static extern uint SendInput(uint n, INPUT[] inputs, int size);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code, uint type);
    public static uint ForegroundPid() { uint pid; GetWindowThreadProcessId(GetForegroundWindow(), out pid); return pid; }
    public static void Press(ushort vk) {
        var scan = (ushort)MapVirtualKey(vk, 0);
        var down = new INPUT { type = 1, ki = new KEYBDINPUT { wVk = vk, wScan = scan } };
        var up = new INPUT { type = 1, ki = new KEYBDINPUT { wVk = vk, wScan = scan, dwFlags = 2 } };
        SendInput(2, new[] { down, up }, Marshal.SizeOf(typeof(INPUT)));
    }
}
'@
$pids = @(Get-Process $Process -ErrorAction SilentlyContinue | ForEach-Object Id)
foreach ($c in $Keys.ToCharArray()) {
  $front = [RealKeys]::ForegroundPid()
  if ($pids -notcontains [int]$front) { "REFUSED: the foreground window belongs to process $front"; exit 1 }
  $vk = [int][char]::ToUpperInvariant($c)
  if (-not (($vk -ge 0x30 -and $vk -le 0x39) -or ($vk -ge 0x41 -and $vk -le 0x5A) -or $vk -eq 0x20)) { "UNSUPPORTED: $c"; exit 1 }
  [RealKeys]::Press([uint16]$vk)
  Start-Sleep -Milliseconds 120
}
'typed'
