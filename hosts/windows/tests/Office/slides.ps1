# The test presentation of a PowerPoint run, through PowerPoint's COM objects (no global input). ASCII only; strings
# may be passed as b64:<utf-8>.
#   slides.ps1 -Action launch                    starts PowerPoint (it loads the add-in); prints its process id
#   slides.ps1 -Action newdeck -Path <pptx> [-Text places|formulas:<n>x<m>]   makes the test deck in the running
#                                                PowerPoint (places: placeholders and a group; formulas: n slides of m
#                                                text boxes with LaTeX)
#   slides.ps1 -Action caret -Path <pptx> -Index <shape> -Offset <k>          the caret after k characters of a shape
#   slides.ps1 -Action select-text -Path <pptx> -Index <shape> -Offset <k> -Length <n>
#   slides.ps1 -Action select-shape -Path <pptx> -Index <shape>
#   slides.ps1 -Action cell -Path <pptx> -Index <shape> -Row <r> -Column <c> -Offset <k>   the caret in a table cell
#   slides.ps1 -Action no-selection -Path <pptx>                              nothing selected on the slide
#   slides.ps1 -Action set-text -Path <pptx> -Index <shape> -Text <text>      a shape's whole text
#   slides.ps1 -Action zones -Path <pptx> -Index <shape>   PowerPoint's math zones of a shape's text (start+length),
#                                                and whether PowerPoint says the caret is in an equation
#   slides.ps1 -Action state -Path <pptx>       the slide's shapes as JSON (from a saved copy: equations are read there)
#   slides.ps1 -Action snapshot -Path <pptx>    the slide's saved XML without proofing marks (for exact comparisons)
#   slides.ps1 -Action undo|redo|save|reopen|quit -Path <pptx>
#   -Wps                                        the deck in WPS Presentation: found in the Running Object Table by its
#                                                path; 'open' opens it there (and connects the add-in), 'quit' closes
#                                                it (WPS keeps running); no undo / redo (WPS ignores them through COM);
#                                                'newdeck' runs in PowerPoint
param([string]$Action, [string]$Path, [int]$Index = 1, [int]$Offset = 0, [int]$Length = 0, [int]$Row = 1, [int]$Column = 1,
  [string]$Text = '', [switch]$Wps)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
if ($Text -like 'b64:*') { $Text = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($Text.Substring(4))) }
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem

Add-Type @'
using System; using System.Runtime.InteropServices; using System.Runtime.InteropServices.ComTypes;
public static class Rot {
  [DllImport("ole32.dll")] static extern int GetRunningObjectTable(int r, out IRunningObjectTable t);
  [DllImport("ole32.dll")] static extern int CreateBindCtx(int r, out IBindCtx c);
  public static object Find(string path) {
    IRunningObjectTable rot; GetRunningObjectTable(0, out rot);
    IEnumMoniker e; rot.EnumRunning(out e);
    var m = new IMoniker[1];
    while (e.Next(1, m, IntPtr.Zero) == 0) {
      IBindCtx c; CreateBindCtx(0, out c);
      string name; m[0].GetDisplayName(c, null, out name);
      if (string.Equals(name, path, StringComparison.OrdinalIgnoreCase)) { object o; rot.GetObject(m[0], out o); return o; }
    }
    return null;
  }
}
'@

function Get-App { [Runtime.InteropServices.Marshal]::GetActiveObject('PowerPoint.Application') }
function Get-Deck {
  if ($Wps) {
    # (never BindToMoniker: a file that is not open would be opened by it)
    for ($try = 1; $try -le 5; $try++) { $d = [Rot]::Find($Path); if ($d) { return $d }; Start-Sleep -Milliseconds 500 }
    throw ('not open in WPS: ' + $Path)
  }
  $app = Get-App
  foreach ($open in $app.Presentations) { if ($open.FullName -eq $Path) { return $open } }
  throw ('not open: ' + $Path)
}
function Get-Shape($deck, $n) { $deck.Slides.Item(1).Shapes.Item($n) }
function Show-Slide($deck) { $w = $deck.Windows.Item(1); $w.Activate(); $w.View.GotoSlide(1); $w }

# The saved slide 1 of a copy of the deck.
function Read-Slide($deck) {
  $copy = Join-Path ([IO.Path]::GetTempPath()) ('slide-test-' + [guid]::NewGuid().ToString('N') + '.pptx')
  $deck.SaveCopyAs($copy)
  try {
    $zip = [IO.Compression.ZipFile]::OpenRead($copy)
    try {
      $reader = New-Object IO.StreamReader($zip.GetEntry('ppt/slides/slide1.xml').Open(), [Text.Encoding]::UTF8)
      try { [xml]$reader.ReadToEnd() } finally { $reader.Close() }
    } finally { $zip.Dispose() }
  } finally { Remove-Item $copy -ErrorAction SilentlyContinue }
}

$A = 'http://schemas.openxmlformats.org/drawingml/2006/main'
$M = 'http://schemas.openxmlformats.org/officeDocument/2006/math'
$PML = 'http://schemas.openxmlformats.org/presentationml/2006/main'
$MC = 'http://schemas.openxmlformats.org/markup-compatibility/2006'

# A shape element in the branch PowerPoint shows (not in an mc:Fallback).
function Is-Shown($e) {
  for ($n = $e.ParentNode; $null -ne $n; $n = $n.ParentNode) { if ($n.LocalName -eq 'Fallback' -and $n.NamespaceURI -eq $MC) { return $false } }
  return $true
}

# WPS: opens the deck in WPS Presentation and connects the add-in (WPS lists a newly registered add-in unconnected)
function Open-InWps {
  $exe = (Get-ItemProperty 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\wpp.exe' -ErrorAction SilentlyContinue).'(default)'
  if (-not $exe) { $exe = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\wpp.exe').'(default)' }
  Start-Process -FilePath $exe -ArgumentList ('"' + $Path + '"')
  $d = $null
  for ($i = 0; $i -lt 120 -and -not $d; $i++) { Start-Sleep -Milliseconds 500; $d = [Rot]::Find($Path) }
  if (-not $d) { throw ('WPS did not open ' + $Path) }
  $progId = ''
  foreach ($line in [IO.File]::ReadAllLines((Join-Path (Resolve-Path (Join-Path $PSScriptRoot '..\..\..\..')).Path 'product.toml'))) {
    if ($line -match '^wps_presentation_addin_progid\s*=\s*"([^"]*)"') { $progId = $Matches[1] }
  }
  $c = $d.Application.COMAddIns.Item($progId)
  if (-not $c.Connect) { $c.Connect = $true }
  'opened in WPS ' + $d.Application.Version + ', add-in connected ' + $c.Connect
}

switch ($Action) {
  'open' { if (-not $Wps) { throw 'open: WPS only' }; Open-InWps }
  'launch' {
    $exe = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\powerpnt.exe').'(default)'
    $proc = Start-Process -FilePath $exe -PassThru
    'pid ' + $proc.Id
  }
  'newdeck' {
    if (Test-Path $Path) { Remove-Item $Path }
    $app = Get-App
    $deck = $app.Presentations.Add(-1)
    if ($Text -eq 'places') {
      # a title and content slide (its body a bulleted list) and a group of two text boxes
      $slide = $deck.Slides.Add(1, 2)  # ppLayoutText
      $slide.Shapes.Item(1).TextFrame.TextRange.Text = 'Title'
      $slide.Shapes.Item(2).TextFrame.TextRange.Text = "First item`rSecond item"
      $g1 = $slide.Shapes.AddTextbox(1, 40, 420, 200, 40); $g1.TextFrame.TextRange.Text = 'In a group'
      $g2 = $slide.Shapes.AddTextbox(1, 300, 420, 200, 40); $g2.TextFrame.TextRange.Text = 'Also grouped'
      [void]$slide.Shapes.Range([object[]]@($g1.Name, $g2.Name)).Group()
      $deck.SaveAs($Path)
      return ('deck ' + $deck.Name + ' (places)')
    }
    if ($Text -like 'formulas:*') {
      # n slides of m text boxes, each holding one LaTeX formula alone and one in running text
      $n, $m = $Text.Substring(9).Split('x') | ForEach-Object { [int]$_ }
      for ($s = 1; $s -le $n; $s++) {
        $slide = $deck.Slides.Add($s, 12)
        for ($k = 0; $k -lt $m; $k++) {
          $box = $slide.Shapes.AddTextbox(1, 20 + ($k % 2) * 460, 20 + [math]::Floor($k / 2) * 50, 440, 40)
          $box.TextFrame.TextRange.Text = $(if ($k % 2 -eq 0) { '$$\frac{a_' + $k + '}{b}+\sqrt{x}$$' } else { 'Let $x_' + $k + '^2+1$ be.' })
          $box.TextFrame.TextRange.Font.Size = 18
        }
      }
      $deck.SaveAs($Path)
      return ('deck ' + $deck.Name + ' (' + $n + ' slides of ' + $m + ' formulas)')
    }
    $slide = $deck.Slides.Add(1, 12)  # blank
    $box = $slide.Shapes.AddTextbox(1, 40, 40, 600, 60)
    $box.TextFrame.TextRange.Text = 'Before after.'
    $box.TextFrame.TextRange.Font.Size = 24
    $two = $slide.Shapes.AddTextbox(1, 40, 140, 600, 120)
    $two.TextFrame.TextRange.Text = "Line one.`rLine two."
    $two.TextFrame.TextRange.Font.Size = 20
    $table = $slide.Shapes.AddTable(2, 2, 40, 300, 400, 80)
    $table.Table.Cell(1, 1).Shape.TextFrame.TextRange.Text = 'Cell'
    $deck.SaveAs($Path)
    'deck ' + $deck.Name
  }
  'caret' {
    $deck = Get-Deck; [void](Show-Slide $deck)
    (Get-Shape $deck $Index).TextFrame.TextRange.Characters($Offset + 1, 0).Select()
    'caret in shape ' + $Index + ' after ' + $Offset
  }
  'zones' {
    $deck = Get-Deck
    # (not $text: the parameter $Text is a string)
    $range = (Get-Shape $deck $Index).TextFrame2.TextRange
    $all = $range.MathZones(-1, -1)
    $list = @(for ($n = 1; $n -le $all.Count; $n++) { $z = $range.MathZones($n, 1); '{0}+{1}' -f $z.Start, $z.Length })
    'zones of shape ' + $Index + ': ' + ($list -join ' ') + '; caret in an equation: ' + (-not $deck.Application.CommandBars.GetEnabledMso('EquationInsertNew'))
  }
  'set-text' {
    # shape n's whole text (b64 allowed); a line feed starts a new paragraph
    $deck = Get-Deck
    (Get-Shape $deck $Index).TextFrame.TextRange.Text = $Text.Replace("`n", "`r")
    'text of shape ' + $Index + ' set'
  }
  'select-text' {
    $deck = Get-Deck; [void](Show-Slide $deck)
    (Get-Shape $deck $Index).TextFrame.TextRange.Characters($Offset + 1, $Length).Select()
    'selected ' + $Length + ' characters of shape ' + $Index + ' after ' + $Offset
  }
  'select-shape' {
    $deck = Get-Deck; [void](Show-Slide $deck)
    (Get-Shape $deck $Index).Select()
    'selected shape ' + $Index
  }
  'animate-object' {
    # a fade on the n-th embedded object, in the main sequence
    $deck = Get-Deck
    $n = 0
    foreach ($s in $deck.Slides.Item(1).Shapes) { if ($s.Type -eq 7) { $n++; if ($n -eq $Index) { [void]$deck.Slides.Item(1).TimeLine.MainSequence.AddEffect($s, 10); return ('fade on object ' + $Index) } } }
    throw ('no object ' + $Index)
  }
  'animations' {
    # the main sequence's effects: the class of the shape each animates (an object's ProgID, else its type)
    $deck = Get-Deck
    $effects = @()
    foreach ($e in $deck.Slides.Item(1).TimeLine.MainSequence) { $s = $e.Shape; $effects += $(if ($s.Type -eq 7) { $s.OLEFormat.ProgID + ' at ' + [math]::Round($s.Left, 1) } else { 'type ' + $s.Type }) }
    ConvertTo-Json -Compress @($effects)
  }
  'bullets' {
    # whether each paragraph of shape n shows its bullet
    $deck = Get-Deck
    # ($range: PowerShell's names ignore case, so $text would be the -Text parameter)
    $range = (Get-Shape $deck $Index).TextFrame.TextRange
    $shown = @()
    for ($i = 1; $i -le $range.Paragraphs().Count; $i++) { $shown += ($range.Paragraphs($i, 1).ParagraphFormat.Bullet.Visible -eq -1) }
    ConvertTo-Json -Compress @($shown)
  }
  'select-last' {
    # the last shape of the slide (the newest)
    $deck = Get-Deck; [void](Show-Slide $deck)
    $shapes = $deck.Slides.Item(1).Shapes
    $shapes.Item($shapes.Count).Select()
    'selected shape ' + $shapes.Count
  }
  'select-object' {
    # the n-th embedded object of the slide
    $deck = Get-Deck; [void](Show-Slide $deck)
    $n = 0
    foreach ($s in $deck.Slides.Item(1).Shapes) { if ($s.Type -eq 7) { $n++; if ($n -eq $Index) { $s.Select(); return ('selected object ' + $Index + ' (' + $s.OLEFormat.ProgID + ')') } } }
    throw ('no object ' + $Index)
  }
  'cell' {
    $deck = Get-Deck; [void](Show-Slide $deck)
    (Get-Shape $deck $Index).Table.Cell($Row, $Column).Shape.TextFrame.TextRange.Characters($Offset + 1, 0).Select()
    'caret in cell ' + $Row + ',' + $Column + ' after ' + $Offset
  }
  'no-selection' {
    $deck = Get-Deck; $w = Show-Slide $deck
    $w.Selection.Unselect()
    'nothing selected'
  }
  'state' {
    $deck = Get-Deck
    $slide = Read-Slide $deck
    $shapes = @()
    foreach ($sp in $slide.GetElementsByTagName('sp', $PML)) {
      if (-not (Is-Shown $sp)) { continue }
      $paragraphs = @()
      foreach ($para in $sp.GetElementsByTagName('p', $A)) {
        $text = ''
        $math = @()
        foreach ($n in $para.SelectNodes('.//*')) {
          if ($n.LocalName -eq 't' -and $n.NamespaceURI -eq $A) {
            $inMath = $false
            for ($q = $n.ParentNode; $null -ne $q -and -not [object]::ReferenceEquals($q, $para); $q = $q.ParentNode) { if ($q.NamespaceURI -eq $M) { $inMath = $true } }
            if (-not $inMath) { $text += $n.InnerText }
          }
          if ($n.LocalName -eq 'oMath' -and $n.NamespaceURI -eq $M) {
            $t = ($n.GetElementsByTagName('t', $M) | ForEach-Object { $_.InnerText }) -join ''
            $sizes = @($n.GetElementsByTagName('rPr', $A) | ForEach-Object { $_.GetAttribute('sz') } | Select-Object -Unique)
            $math += [pscustomobject]@{ text = $t; sizes = $sizes }
            $text += '[' + $t + ']'
          }
        }
        # Item(0): a pipeline would unroll an element into its children
        $ppr = $para.GetElementsByTagName('pPr', $A).Item(0)
        $align = if ($ppr) { $ppr.GetAttribute('algn') } else { '' }
        $paragraphs += [pscustomobject]@{ text = $text; align = $align; math = $math }
      }
      $id = $sp.GetElementsByTagName('cNvPr', $PML).Item(0)
      $shapes += [pscustomobject]@{ id = $id.GetAttribute('id'); name = $id.GetAttribute('name'); paragraphs = $paragraphs }
    }
    $cells = @()
    foreach ($tc in $slide.GetElementsByTagName('tc', $A)) {
      if (-not (Is-Shown $tc)) { continue }
      $cells += (($tc.GetElementsByTagName('t', $A) | ForEach-Object { $_.InnerText }) -join '') + ' math=' + $tc.GetElementsByTagName('oMath', $M).Count
    }
    # embedded objects (graphic frames holding an oleObj): class and frame in points
    $objects = @()
    # (PowerPoint saves an object's oleObj twice in its frame: a VML choice and a fallback with the picture)
    foreach ($frame in $slide.GetElementsByTagName('graphicFrame', $PML)) {
      $ole = $frame.GetElementsByTagName('oleObj', $PML).Item(0)
      if ($null -eq $ole -or -not (Is-Shown $frame)) { continue }
      # the frame's own transform (an a:ext also stands in extension lists)
      $xfrm = $frame.GetElementsByTagName('xfrm', $PML).Item(0)
      $off = $xfrm.GetElementsByTagName('off', $A).Item(0); $ext = $xfrm.GetElementsByTagName('ext', $A).Item(0)
      $objects += [pscustomobject]@{ progId = $ole.GetAttribute('progId'); x = [math]::Round([double]$off.GetAttribute('x') / 12700, 1); y = [math]::Round([double]$off.GetAttribute('y') / 12700, 1); w = [math]::Round([double]$ext.GetAttribute('cx') / 12700, 1); h = [math]::Round([double]$ext.GetAttribute('cy') / 12700, 1) }
    }
    ConvertTo-Json -Depth 8 -Compress ([pscustomobject]@{ shapes = $shapes; cells = $cells; objects = $objects })
  }
  'totals' {
    # over every slide: equations, MathType objects, texts with LaTeX left (from a saved copy)
    $deck = Get-Deck
    $copy = Join-Path ([IO.Path]::GetTempPath()) ('slide-test-' + [guid]::NewGuid().ToString('N') + '.pptx')
    $deck.SaveCopyAs($copy)
    $equations = 0; $objects = 0; $latex = 0
    try {
      $zip = [IO.Compression.ZipFile]::OpenRead($copy)
      try {
        foreach ($entry in $zip.Entries | Where-Object { $_.FullName -match '^ppt/slides/slide\d+\.xml$' }) {
          $reader = New-Object IO.StreamReader($entry.Open(), [Text.Encoding]::UTF8)
          [xml]$x = $reader.ReadToEnd(); $reader.Close()
          # (loop names unlike $M, $A: PowerShell's names ignore case)
          foreach ($equation in $x.GetElementsByTagName('oMath', $M)) { if (Is-Shown $equation) { $equations++ } }
          foreach ($frame in $x.GetElementsByTagName('graphicFrame', $PML)) { if ((Is-Shown $frame) -and $frame.GetElementsByTagName('oleObj', $PML).Count -gt 0) { $objects++ } }
          foreach ($node in $x.GetElementsByTagName('t', $A)) { if ((Is-Shown $node) -and $node.InnerText.Contains('$')) { $latex++ } }
        }
      } finally { $zip.Dispose() }
    } finally { Remove-Item $copy -ErrorAction SilentlyContinue }
    ConvertTo-Json -Compress ([pscustomobject]@{ equations = $equations; objects = $objects; latex = $latex })
  }
  'snapshot' {
    $deck = Get-Deck
    $slide = Read-Slide $deck
    foreach ($e in @($slide.SelectNodes('//*[@dirty or @err or @smtClean]'))) {
      foreach ($attribute in 'dirty', 'err', 'smtClean') { if ($e.HasAttribute($attribute)) { $e.RemoveAttribute($attribute) } }
    }
    # an object's VML shape id (spid) is handed out again by a redo
    foreach ($e in @($slide.GetElementsByTagName('oleObj', $PML))) { if ($e.HasAttribute('spid')) { $e.RemoveAttribute('spid') } }
    # a table's modification counter (p14:modId) changes with every change, also one undone
    foreach ($e in @($slide.GetElementsByTagName('modId', 'http://schemas.microsoft.com/office/powerpoint/2010/main'))) { $e.SetAttribute('val', '0') }
    # neighbouring text runs of the same formatting as one (PowerPoint's undo leaves a run split where it was cut)
    foreach ($para in @($slide.GetElementsByTagName('p', $A))) {
      $prev = $null
      foreach ($child in @($para.ChildNodes)) {
        $isRun = $child.LocalName -eq 'r' -and $child.NamespaceURI -eq $A
        if ($isRun -and $null -ne $prev) {
          $rp = $prev.GetElementsByTagName('rPr', $A).Item(0); $rc = $child.GetElementsByTagName('rPr', $A).Item(0)
          # $null first: an element on the left of -eq filters its children
          $same = ($null -eq $rp -and $null -eq $rc) -or ($null -ne $rp -and $null -ne $rc -and $rp.OuterXml -eq $rc.OuterXml)
          if ($same) {
            $prev.GetElementsByTagName('t', $A).Item(0).InnerText += $child.GetElementsByTagName('t', $A).Item(0).InnerText
            [void]$para.RemoveChild($child)
            continue
          }
        }
        $prev = if ($isRun) { $child } else { $null }
      }
    }
    $slide.DocumentElement.OuterXml
  }
  { $Wps -and $_ -in 'undo', 'redo' } { throw ($Action + ': WPS ignores it through COM') }
  'undo' { $deck = Get-Deck; [void](Show-Slide $deck); $deck.Application.CommandBars.ExecuteMso('Undo'); Start-Sleep -Milliseconds 400; 'undo' }
  'redo' { $deck = Get-Deck; [void](Show-Slide $deck); $deck.Application.CommandBars.ExecuteMso('Redo'); Start-Sleep -Milliseconds 400; 'redo' }
  'save' { (Get-Deck).Save(); 'saved' }
  'reopen' {
    if ($Wps) { (Get-Deck).Close(); Start-Sleep -Milliseconds 1500; Open-InWps; return }
    $deck = Get-Deck; $app = $deck.Application
    $deck.Close()
    Start-Sleep -Milliseconds 500
    $again = $app.Presentations.Open($Path)
    'reopened ' + $again.Name
  }
  'quit' {
    if ($Wps) {
      $deck = [Rot]::Find($Path)
      if (-not $deck) { 'the deck is not open in WPS'; return }
      $deck.Saved = -1; $deck.Close()
      'closed the deck in WPS'; return
    }
    try { $app = Get-App } catch { 'PowerPoint is not running'; return }
    foreach ($open in @($app.Presentations)) { $open.Saved = -1; $open.Close() }
    $app.Quit()
    'PowerPoint quit'
  }
  default { throw ('unknown action ' + $Action) }
}
