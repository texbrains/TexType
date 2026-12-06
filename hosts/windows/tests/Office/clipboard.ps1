# The user's clipboard kept in files around a run that copies and pastes: -Save <folder> writes its text, HTML, RTF,
# picture and file list there; -Restore <folder> puts them back (also by hand after a run that died). ASCII only.
param([string]$Save = '', [string]$Restore = '')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$C = [Windows.Forms.Clipboard]
if ($Save) {
  New-Item -ItemType Directory -Force -Path $Save | Out-Null
  $kept = @()
  if ($C::ContainsText([Windows.Forms.TextDataFormat]::UnicodeText)) { [IO.File]::WriteAllText((Join-Path $Save 'text.txt'), $C::GetText([Windows.Forms.TextDataFormat]::UnicodeText)); $kept += 'text' }
  if ($C::ContainsText([Windows.Forms.TextDataFormat]::Html)) { [IO.File]::WriteAllText((Join-Path $Save 'html.txt'), $C::GetText([Windows.Forms.TextDataFormat]::Html)); $kept += 'html' }
  if ($C::ContainsText([Windows.Forms.TextDataFormat]::Rtf)) { [IO.File]::WriteAllText((Join-Path $Save 'rtf.txt'), $C::GetText([Windows.Forms.TextDataFormat]::Rtf)); $kept += 'rtf' }
  if ($C::ContainsImage()) { $C::GetImage().Save((Join-Path $Save 'image.png'), [Drawing.Imaging.ImageFormat]::Png); $kept += 'image' }
  if ($C::ContainsFileDropList()) { [IO.File]::WriteAllLines((Join-Path $Save 'files.txt'), [string[]]@($C::GetFileDropList())); $kept += 'files' }
  [IO.File]::WriteAllText((Join-Path $Save 'saved.txt'), ($kept -join ','))
  'clipboard saved: ' + $(if ($kept.Count) { $kept -join ', ' } else { 'empty' })
  return
}
if ($Restore) {
  $marker = Join-Path $Restore 'saved.txt'
  if (-not (Test-Path $marker)) { 'nothing saved in ' + $Restore; return }
  $data = New-Object Windows.Forms.DataObject
  $file = { param($n) Join-Path $Restore $n }
  if (Test-Path (& $file 'text.txt')) { $data.SetText([IO.File]::ReadAllText((& $file 'text.txt')), [Windows.Forms.TextDataFormat]::UnicodeText) }
  if (Test-Path (& $file 'html.txt')) { $data.SetText([IO.File]::ReadAllText((& $file 'html.txt')), [Windows.Forms.TextDataFormat]::Html) }
  if (Test-Path (& $file 'rtf.txt')) { $data.SetText([IO.File]::ReadAllText((& $file 'rtf.txt')), [Windows.Forms.TextDataFormat]::Rtf) }
  if (Test-Path (& $file 'image.png')) { $data.SetImage([Drawing.Image]::FromFile((& $file 'image.png'))) }
  if (Test-Path (& $file 'files.txt')) { $f = New-Object Collections.Specialized.StringCollection; $f.AddRange([IO.File]::ReadAllLines((& $file 'files.txt'))); $data.SetFileDropList($f) }
  # (an empty file reads as nothing: the clipboard was empty)
  $saved = [IO.File]::ReadAllText($marker).Trim()
  if ($saved) { $C::SetDataObject($data, $true) } else { $C::Clear() }
  'clipboard restored: ' + $(if ($saved) { $saved } else { 'empty' })
}
