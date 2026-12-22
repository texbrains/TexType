# Presses a button of the TexType Ribbon tab without global input. ASCII only; names may be passed as b64:<utf-8>.
#   ribbon.ps1 -Name <button>              Word: the tab is selected and the button invoked through UI Automation
#   ribbon.ps1 -Menu <prefix> [-Item <n>]  Word: prints the label of the menu whose label starts with <prefix>; with
#                                          -Item, opens the menu and clicks its item <n> ("<menu> > <item>": the item
#                                          of a menu in it)
#   ribbon.ps1 -Wps -Nth <n>               WPS (Writer, Presentation): its large Ribbon buttons have no UI Automation name, so the
#                                          tab is selected through UI Automation and a click is posted to the
#                                          window under the centre of the tab's n-th button or menu (KToolButton,
#                                          KMenuButton, left to right; the groups are centred, so no fixed place)
#   ribbon.ps1 -Wps -Nth <n> -Down <k> [-Sub <m>]
#                                          WPS: the n-th control is a menu; its items have no UI Automation
#                                          name either, so item k is chosen with k arrow keys and Enter posted to
#                                          the open menu's window (separators are skipped); -Sub: item k is a menu,
#                                          its item m is chosen
#   ribbon.ps1 -Wps -Count                 WPS: the number of the tab's large buttons and menus (the tab selected)
#   ribbon.ps1 -Wps -X <x> -Y <y>          WPS: the same at a point (physical pixels relative to the window)
#   -App PowerPoint                        the Office forms in PowerPoint instead of Word
param([string]$Name = '', [string]$Menu = '', [string]$Item = '', [switch]$Wps, [switch]$Count, [int]$X = 0, [int]$Y = 0, [int]$Nth = 0, [int]$Down = 0, [int]$Sub = 0,
  [ValidateSet('Word', 'PowerPoint')] [string]$App = 'Word')
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
function Dec($s) { if ($s -like 'b64:*') { [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($s.Substring(4))) } else { $s } }
$Name = Dec $Name; $Menu = Dec $Menu; $Item = Dec $Item
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$AE = [Windows.Automation.AutomationElement]
$TS = [Windows.Automation.TreeScope]
$tabName = 'TexType'
# the time of a click (Unix milliseconds), printed as "at <ms>" for the timed runs
function Now-Ms { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }

# A menu in an open menu of Word, opened as a user does: UI Automation's Expand leaves it closed (Word 16, measured), so
# a click is posted to the open menu's window, at the item.
function Open-Inner($element) {
  Add-Type @'
using System; using System.Runtime.InteropServices;
public static class MenuClick {
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, int m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
'@
  [void][MenuClick]::SetProcessDPIAware()
  $box = $element.Current.BoundingRectangle
  $window = $element
  while ($window.Current.NativeWindowHandle -eq 0) { $window = [Windows.Automation.TreeWalker]::ControlViewWalker.GetParent($window) }
  if ($window.Current.ProcessId -ne $p.Id) { throw 'the menu is not the host''s' }
  $h = [IntPtr]$window.Current.NativeWindowHandle
  $at = New-Object MenuClick+POINT; $at.X = [int]($box.Left + $box.Width / 2); $at.Y = [int]($box.Top + $box.Height / 2)
  [void][MenuClick]::ScreenToClient($h, [ref]$at)
  $place = [IntPtr](($at.Y -shl 16) -bor ($at.X -band 0xFFFF))
  [void][MenuClick]::PostMessage($h, 0x0200, [IntPtr]0, $place)   # WM_MOUSEMOVE
  Start-Sleep -Milliseconds 60
  [void][MenuClick]::PostMessage($h, 0x0201, [IntPtr]1, $place)   # WM_LBUTTONDOWN
  Start-Sleep -Milliseconds 80
  [void][MenuClick]::PostMessage($h, 0x0202, [IntPtr]0, $place)   # WM_LBUTTONUP
}

if (-not $Wps) {
  # the host's frame window (Word: OpusApp, PowerPoint: PPTFrameClass): the process's "main window" may be a tooltip
  # (a link's, in a table of contents)
  $process, $frameClass = if ($App -eq 'PowerPoint') { 'POWERPNT', 'PPTFrameClass' } else { 'WINWORD', 'OpusApp' }
  $p = Get-Process -Name $process | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
  if (-not $p) { throw ('no ' + $App + ' window') }
  $opus = $AE::RootElement.FindFirst($TS::Children, (New-Object Windows.Automation.AndCondition(
    (New-Object Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $p.Id)),
    (New-Object Windows.Automation.PropertyCondition($AE::ClassNameProperty, $frameClass)))))
  $main = if ($opus) { $opus } else { $AE::FromHandle($p.MainWindowHandle) }
  $tabCond = New-Object Windows.Automation.AndCondition(
    (New-Object Windows.Automation.PropertyCondition($AE::ControlTypeProperty, [Windows.Automation.ControlType]::TabItem)),
    (New-Object Windows.Automation.PropertyCondition($AE::NameProperty, $tabName)))
  $tab = $main.FindFirst($TS::Descendants, $tabCond)
  if (-not $tab) { throw 'TexType tab not found (add-in not loaded?)' }
  $tab.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
  Start-Sleep -Milliseconds 600
  if ($Menu) {
    # the menu itself: the element of that label that opens (a group may carry the same label)
    # three tries: elements that vanish while they are searched (a tooltip, the Ribbon redrawn after a command) make
    # the search fail or are skipped, and the next try looks again
    $found = $null
    $expandable = New-Object Windows.Automation.PropertyCondition($AE::IsExpandCollapsePatternAvailableProperty, $true)
    for ($try = 1; $try -le 3 -and -not $found; $try++) {
      $all = @()
      try { $all = @($main.FindAll($TS::Descendants, $expandable)) } catch { }
      foreach ($e in $all) {
        try { if ($e.Current.Name.StartsWith($Menu)) { $found = $e; break } } catch { }
      }
      if (-not $found) { Start-Sleep -Milliseconds 700 }
    }
    if (-not $found) { throw ('menu not found: ' + $Menu) }
    if (-not $Item) { return $found.Current.Name }
    # three tries: a menu opened while the add-in redraws the Ribbon (after a command) does not open
    for ($try = 1; $try -le 3; $try++) {
      $found.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
      Start-Sleep -Milliseconds 800
      # the open menu is a window of its own under the desktop, a menu in it another
      # the item that can be clicked (other elements may carry the same name: the text inside it, other tabs' controls)
      $names = @($Item -split ' > ')
      for ($level = 0; $level -lt $names.Count; $level++) {
        $itemCond = New-Object Windows.Automation.PropertyCondition($AE::NameProperty, $names[$level])
        $opened = $false
        $roots = @($AE::RootElement.FindAll($TS::Children, (New-Object Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $p.Id)))) + @($main)
        foreach ($w in $roots) {
          # a window that closes while it is searched (a tooltip, the Ribbon redrawn) is skipped; the next try looks again
          $hits = try { @($w.FindAll($TS::Descendants, $itemCond)) } catch [Windows.Automation.ElementNotAvailableException] { @() }
          foreach ($hit in $hits) {
            $pattern = $null
            if ($level -lt $names.Count - 1) {
              if (-not $opened -and $hit.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern)) { Open-Inner $hit; $opened = $true }
              continue
            }
            if ($hit.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) { $at = Now-Ms; $pattern.Toggle(); return 'toggled menu item ' + $Item + ' at ' + $at }
            if ($hit.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) { $at = Now-Ms; $pattern.Invoke(); return 'invoked menu item ' + $Item + ' at ' + $at }
          }
        }
        if (-not $opened) { break }
        Start-Sleep -Milliseconds 800
      }
      Start-Sleep -Milliseconds 700
    }
    throw ('no clickable menu item: ' + $Item)
  }
  $cond = New-Object Windows.Automation.AndCondition(
    (New-Object Windows.Automation.PropertyCondition($AE::ControlTypeProperty, [Windows.Automation.ControlType]::Button)),
    (New-Object Windows.Automation.PropertyCondition($AE::NameProperty, $Name)))
  $b = $main.FindFirst($TS::Descendants, $cond)
  if (-not $b) { throw ('button not found: ' + $Name) }
  $at = Now-Ms
  $b.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
  return 'invoked at ' + $at
}

Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Win {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr p, EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern IntPtr ChildWindowFromPointEx(IntPtr h, POINT p, uint flags);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, int m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint c, uint t);
  public static string Cls(IntPtr h) { var c = new StringBuilder(256); GetClassName(h, c, 256); return c.ToString(); }
  public static List<IntPtr> Children(IntPtr p) { var r = new List<IntPtr>(); EnumChildWindows(p, (h, l) => { if (IsWindowVisible(h)) r.Add(h); return true; }, IntPtr.Zero); return r; }
}
'@
# physical pixels, as a window capture measures them
[void][Win]::SetProcessDPIAware()
$pids = [uint32[]]@(Get-Process -Name wps -ErrorAction Stop | ForEach-Object { [uint32]$_.Id })
# a presentation's add-in runs in wpp.exe: its menus are wpp's windows
$menuPids = [uint32[]]@($pids + @(Get-Process -Name wpp -ErrorAction SilentlyContinue | ForEach-Object { [uint32]$_.Id }))
$top = [IntPtr]::Zero
[void][Win]::EnumWindows({ param($h, $l)
  $p = [uint32]0; [void][Win]::GetWindowThreadProcessId($h, [ref]$p)
  if ($pids -contains $p -and [Win]::IsWindowVisible($h) -and [Win]::Cls($h) -eq 'OpusApp') { $script:top = $h; return $false }
  return $true }, [IntPtr]::Zero)
if ($top -eq [IntPtr]::Zero) { throw 'no visible WPS window' }

# The Ribbon is a Qt widget tree inside its host child window (Writer: bosa_sdm_...; a presentation: the main window
# itself); its tabs are KRbTabButton buttons. A presentation's Ribbon (in wpp.exe's frame) is missing from a
# descendant search; walking the control view finds it.
$ribbonHost = [Win]::Children($top) | Where-Object { [Win]::Cls($_) -like 'bosa_sdm*' } | Select-Object -First 1
if (-not $ribbonHost) { $ribbonHost = $top }
function Ribbon-Elements {
  $walker = [Windows.Automation.TreeWalker]::ControlViewWalker
  $found = New-Object System.Collections.Generic.List[object]
  $stack = New-Object System.Collections.Stack
  $stack.Push(@($AE::FromHandle($ribbonHost), 0))
  while ($stack.Count) {
    $item = $stack.Pop(); $e = $item[0]
    if ($e.Current.ClassName -match '^K(RbTabButton|ToolButton|MenuButton)$') { $found.Add($e) }
    if ($item[1] -ge 24) { continue }
    $c = $walker.GetFirstChild($e)
    while ($null -ne $c) { $stack.Push(@($c, ($item[1] + 1))); $c = $walker.GetNextSibling($c) }
  }
  $found
}
$tab = Ribbon-Elements | Where-Object { $_.Current.ClassName -eq 'KRbTabButton' -and $_.Current.Name -eq $tabName } | Select-Object -First 1
if (-not $tab) { throw 'TexType tab not found (add-in not connected?)' }
$selection = $null
if ($tab.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$selection)) { $selection.Select() }
else { $tab.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
# the tab's Ribbon is drawn a moment after the tab is selected
Start-Sleep -Milliseconds 1000

$r = New-Object Win+RECT; [void][Win]::GetWindowRect($top, [ref]$r)
if ($Nth -gt 0 -or $Count) {
  $below = $tab.Current.BoundingRectangle.Bottom
  $buttons = @(Ribbon-Elements | Where-Object { $_.Current.ClassName -ne 'KRbTabButton' } |
    # (the Ribbon's band only: a presentation's slide pane has tool buttons too)
    Where-Object { $_.Current.BoundingRectangle.Width -gt 0 -and $_.Current.BoundingRectangle.Top -ge $below -and
      $_.Current.BoundingRectangle.Top -lt $below + 4 * $tab.Current.BoundingRectangle.Height } |
    Sort-Object { $_.Current.BoundingRectangle.Left })
  if ($Count) { return ('buttons ' + $buttons.Count) }
  if ($buttons.Count -lt $Nth) { throw ('the tab has ' + $buttons.Count + ' large buttons, not ' + $Nth) }
  $b = $buttons[$Nth - 1].Current.BoundingRectangle
  $X = [int]($b.Left + $b.Width / 2) - $r.L; $Y = [int]($b.Top + $b.Height / 2) - $r.T
}
$screen = New-Object Win+POINT; $screen.X = $r.L + $X; $screen.Y = $r.T + $Y
$h = $top
for ($depth = 0; $depth -lt 12; $depth++) {
  $pt = New-Object Win+POINT; $pt.X = $screen.X; $pt.Y = $screen.Y
  [void][Win]::ScreenToClient($h, [ref]$pt)
  $child = [Win]::ChildWindowFromPointEx($h, $pt, 0x0001 -bor 0x0004)   # skip invisible and transparent windows
  if ($child -eq [IntPtr]::Zero -or $child -eq $h) { break }
  $h = $child
}
$pt = New-Object Win+POINT; $pt.X = $screen.X; $pt.Y = $screen.Y
[void][Win]::ScreenToClient($h, [ref]$pt)
$lparam = [IntPtr](($pt.Y -shl 16) -bor ($pt.X -band 0xFFFF))
function Click {
  [void][Win]::PostMessage($h, 0x0200, [IntPtr]0, $lparam)   # WM_MOUSEMOVE
  Start-Sleep -Milliseconds 40
  [void][Win]::PostMessage($h, 0x0201, [IntPtr]1, $lparam)   # WM_LBUTTONDOWN
  Start-Sleep -Milliseconds 80
  $script:at = Now-Ms
  [void][Win]::PostMessage($h, 0x0202, [IntPtr]0, $lparam)   # WM_LBUTTONUP
}
$clicked = 'clicked ' + [Win]::Cls($h) + ' (' + $pt.X + ',' + $pt.Y + ')'
if ($Down -le 0) { Click; return $clicked + ' at ' + $at }

# the open menu: a new top-level popup window of WPS; three tries, as a menu clicked while the add-in redraws the
# Ribbon (after a command or a setting) does not open
$popup = [IntPtr]::Zero
for ($try = 1; $try -le 3 -and $popup -eq [IntPtr]::Zero; $try++) {
  Click
  for ($i = 0; $i -lt 20 -and $popup -eq [IntPtr]::Zero; $i++) {
    Start-Sleep -Milliseconds 150
    [void][Win]::EnumWindows({ param($w, $l)
      $p = [uint32]0; [void][Win]::GetWindowThreadProcessId($w, [ref]$p)
      if ($menuPids -contains $p -and [Win]::IsWindowVisible($w) -and [Win]::Cls($w) -eq 'Qt5QWindowPopupSaveBits') { $script:popup = $w; return $false }
      return $true }, [IntPtr]::Zero)
  }
}
if ($popup -eq [IntPtr]::Zero) { throw ($clicked + '; no menu opened') }
# keys posted while the menu is still being laid out are lost (seen right after the add-in's dialog closed)
Start-Sleep -Milliseconds 700
function Key($vk, $extended) {
  $l = 1 -bor ([Win]::MapVirtualKey($vk, 0) -shl 16) -bor $(if ($extended) { 1 -shl 24 } else { 0 })
  [void][Win]::PostMessage($popup, 0x0100, [IntPtr]$vk, [IntPtr]$l)                  # WM_KEYDOWN
  Start-Sleep -Milliseconds 60
  [void][Win]::PostMessage($popup, 0x0101, [IntPtr]$vk, [IntPtr]($l -bor 0xC0000000))  # WM_KEYUP
  Start-Sleep -Milliseconds 120
}
for ($i = 0; $i -lt $Down; $i++) { Key 0x28 $true }   # Down
if ($Sub -gt 0) {
  # Right opens the menu with its first item chosen; WPS gives the open menu's keys to the innermost one
  Key 0x27 $true
  Start-Sleep -Milliseconds 700
  for ($i = 1; $i -lt $Sub; $i++) { Key 0x28 $true }
}
$at = Now-Ms
Key 0x0D $false                                       # Enter
$clicked + '; menu item ' + $Down + $(if ($Sub) { '.' + $Sub }) + ' at ' + $at
