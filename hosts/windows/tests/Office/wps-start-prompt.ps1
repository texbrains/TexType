# WPS's window that asks to be made the default office program (WPS 12.1.0.28022 shows it at its start and refuses every
# call to its documents meanwhile), closed as its X does (WM_CLOSE), never answered. Only a window whose text names the
# default office program is closed. Prints how many. ASCII only.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class StartPrompt {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  // (not WPS's own window, OpusApp: reading all of it slows WPS down while it opens a document)
  public static List<IntPtr> Of(HashSet<uint> processes) {
    var found = new List<IntPtr>();
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (!processes.Contains(p) || !IsWindowVisible(h)) return true;
      var c = new StringBuilder(64); GetClassName(h, c, 64);
      if (c.ToString() != "OpusApp") found.Add(h);
      return true; }, IntPtr.Zero);
    return found;
  }
}
'@
$processes = New-Object 'System.Collections.Generic.HashSet[uint32]'
Get-Process wps -ErrorAction SilentlyContinue | ForEach-Object { [void]$processes.Add([uint32]$_.Id) }
# "default office program" as the window writes it
$asks = -join ([char]0x9ED8, [char]0x8BA4, [char]0x529E, [char]0x516C, [char]0x8F6F, [char]0x4EF6)
$closed = 0
foreach ($h in [StartPrompt]::Of($processes)) {
  # (a window that closes while it is read is skipped)
  try {
    $all = [Windows.Automation.AutomationElement]::FromHandle($h).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    if (-not ($all | Where-Object { $_.Current.Name -and $_.Current.Name.Contains($asks) })) { continue }
    [void][StartPrompt]::PostMessage($h, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
    $closed++
  } catch [Windows.Automation.ElementNotAvailableException] { }
}
'prompts closed: ' + $closed
