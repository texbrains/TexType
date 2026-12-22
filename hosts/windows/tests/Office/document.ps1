# The test document in Word or WPS Writer, through COM. Every action finds the document by its path in the Running
# Object Table, so a program that merely owns .docx files on this PC is never driven by mistake. No global input.
# ASCII only (PowerShell 5.1 reads a BOM-less script as the system code page). Names may be passed as b64:<utf-8>.
#   newdoc [-Where equation|word-numbered]   write a two-paragraph .docx (with -Where equation: the first paragraph
#                                   ends with the inline equation a+b, written in the file); -Where word-numbered:
#                                   numbered equations (1.1) (1.2) (2.1) as Word saves them, and a reference to (1.2);
#                                   with -Index c -Offset n: c chapters of n numbered equations
#   start | quit | save | reopen    start the host with the document; close it (Word: quit Word); save; close + open
#   connect                         connect the add-in (WPS does not connect a newly registered add-in by itself)
#   state                           JSON: equations, MathType objects, paragraphs, hyperlinks, content controls,
#                                   revisions (Word, COM)
#   xstate                          the same read from the saved file (out-of-process COM sees no equations in WPS)
#   caret -Where end|after-omath|past-omath [-Index n] | caret-at -Index p -Offset n | caret-after-text -Index p -Name text
#   caret-cell | caret-last | caret-home | hidden-text -Where shown|hidden | caret-box | caret-link-start -Index n | select-omath -Index n | select-object -Index n
#   caret-after-object -Index n
#   object-size -Index n            JSON: object n's width and height (pt), proportions locked
#   scale-object -Index n -Where corner|side -Offset <per cent>   resize object n as its handles do
#   paragraph-format -Index n       JSON: paragraph n's style, indents, spacing, alignment and outline level
#   setup-edge | add-table | track -Where on|off | set-text -Name <text, paragraphs split by LF>
#   select-paragraph -Index n | lock-text -Name <text>
#   heading -Index n -Where <level> | caret-end-of -Name <paragraph text start> | delete-paragraph -Name <text start>
#   delete-omath -Index n           deletes the paragraph of equation n | move-omath -Index n -Name <paragraph start>
#   select-math -Index n | delete-math -Index n   the same for WPS: equation n's paragraph found in the saved file,
#                                   selected without its mark | deleted
#   numbers                         JSON: each numbered equation (Word equation or MathType number): its kind and the
#                                   results of its visible SEQ fields (chapter, section, equation)
#   xnumbers                        the same read from the saved file (out-of-process COM sees no equations in WPS)
#   shown                           JSON: each equation number of the saved file as a reader sees it, brackets included
#   breaks                          JSON: each chapter / section break of the saved file: its label and its counters' fields
#   property -Name <name> [-Where <value> -Times 2]   the document's custom property, set first with -Times 2
#   undo | redo [-Times n]
#   chars -Index p                  paragraph p's characters as code points (Word: hidden field markers read as nothing)
#   body-xml                        JSON: each paragraph's XML without the formulas (see the action)
#   select-last -Where omath|object | counts | list (a bulleted list at the end)
#   copy-math -Index n -Where copy|cut | copy-object -Index n -Where copy|cut | paste-before -Name <paragraph start>
#   pack -Name <folder>             a .docx from a folder of package parts
#   open [-Name <open test document>] | close
#   watch -Where end|fields|text|shape|busy -Times <s>   prints ready, then done <Unix ms> when the command has
#                                   finished
param(
  [Parameter(Mandatory = $true)][string]$Action,
  [Parameter(Mandatory = $true)][string]$Path,
  [string]$Name = '', [string]$Where = 'end', [int]$Index = 1, [int]$Offset = 0, [int]$Times = 1, [switch]$Wps
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
function Dec($s) { if ($s -like 'b64:*') { [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($s.Substring(4))) } else { $s } }
$Name = Dec $Name; $Where = Dec $Where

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
function Get-Doc {
  # WPS: any version but Word's (WPS 12.1 reports 12.x, WPS 365 reports 14.0)
  # five tries: a host still busy with a command answers the first calls with nothing
  for ($try = 1; $try -le 5; $try++) {
    $d = [Rot]::Find($Path)
    if ($d -and (($d.Application.Version -like '16*') -ne [bool]$Wps)) { return $d }
    Start-Sleep -Milliseconds 500
  }
  if (-not $d) { throw ('not open: ' + $Path) }
  throw ('not the expected host: ' + $d.Application.Name + ' ' + $d.Application.Version)
}
function Get-Exe {
  $key = if ($Wps) { 'wps.exe' } else { 'Winword.exe' }
  foreach ($hive in 'HKCU:', 'HKLM:') {
    $p = Get-ItemProperty "$hive\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\$key" -ErrorAction SilentlyContinue
    if ($p) { return $p.'(default)' }
  }
  throw "$key is not installed"
}
function Out-Json($o) { $o | ConvertTo-Json -Depth 6 -Compress }
# the saved file's document part (the document is saved first)
function Read-Saved($d) {
  $d.Save()
  Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
  $fs = [IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite')
  try {
    $zip = New-Object IO.Compression.ZipArchive($fs, 'Read')
    $reader = New-Object IO.StreamReader($zip.GetEntry('word/document.xml').Open())
    [xml]$x = $reader.ReadToEnd(); $reader.Close(); $zip.Dispose()
    return $x
  } finally { $fs.Close() }
}
# the paragraph (1-based, as Paragraphs.Item counts) of each equation in the saved file, in document order
function Math-Paragraphs($d) {
  $x = Read-Saved $d
  $ns = New-Object Xml.XmlNamespaceManager($x.NameTable)
  $ns.AddNamespace('w', 'http://schemas.openxmlformats.org/wordprocessingml/2006/main')
  $ns.AddNamespace('m', 'http://schemas.openxmlformats.org/officeDocument/2006/math')
  $out = @(); $index = 0
  foreach ($p in $x.SelectNodes('//w:body//w:p', $ns)) {
    $index++
    foreach ($m in $p.SelectNodes('.//m:oMath', $ns)) { $out += $index }
  }
  return $out
}

switch ($Action) {
  'newdoc' {
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    if (Test-Path $Path) { Remove-Item $Path }
    $math = ''
    if ($Where -eq 'equation') {
      $run = { param($t, $plain) '<m:r>' + $(if ($plain) { '<m:rPr><m:sty m:val="p"/></m:rPr>' } else { '' }) + '<w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math"/></w:rPr><m:t>' + $t + '</m:t></m:r>' }
      $math = '<m:oMath>' + (& $run 'a' $false) + (& $run '+' $true) + (& $run 'b' $false) + '</m:oMath>'
    }
    $body = '<w:p><w:r><w:t xml:space="preserve">TexType test: </w:t></w:r>' + $math + '</w:p><w:p><w:r><w:t>Second paragraph.</w:t></w:r></w:p>'
    if ($Where -eq 'word-numbered') {
      # numbered equations as Word saves them (instructions as math text), chapters 1 and 2 from hidden breaks, and a
      # reference to the second number
      $prefix = ''
      foreach ($line in [IO.File]::ReadAllLines((Join-Path (Resolve-Path (Join-Path $PSScriptRoot '..\..\..\..')).Path 'product.toml'))) {
        if ($line -match '^word_bookmark_prefix\s*=\s*"([^"]*)"') { $prefix = $Matches[1] }
      }
      $mark = $prefix + '10000002'
      $hidden = '<w:rPr><w:vanish/></w:rPr>'
      $fc = { param($type) '<w:r>' + $hidden + '<w:fldChar w:fldCharType="' + $type + '"/></w:r>' }
      $it = { param($code) '<w:r>' + $hidden + '<w:instrText xml:space="preserve"> ' + $code + ' </w:instrText></w:r>' }
      $break = { param($label, $chap) '<w:p>' + (& $fc 'begin') + (& $it ('MACROBUTTON MTEditEquationSection2 ' + $label)) +
        (& $fc 'begin') + (& $it 'SEQ MTEqn \r \h \* MERGEFORMAT') + (& $fc 'end') +
        (& $fc 'begin') + (& $it 'SEQ MTSec \r 1 \h \* MERGEFORMAT') + (& $fc 'end') +
        (& $fc 'begin') + (& $it ('SEQ MTChap ' + $chap + '\h \* MERGEFORMAT')) + (& $fc 'end') +
        (& $fc 'separate') + (& $fc 'end') +
        (& $fc 'begin') + (& $it 'SEQ Equation \r 0 \h \* MERGEFORMAT') + (& $fc 'end') + '</w:p>' }
      $mfc = { param($type) '<m:r><w:fldChar w:fldCharType="' + $type + '"/></m:r>' }
      $mt = { param($t) '<m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t xml:space="preserve">' + $t + '</m:t></m:r>' }
      $seq = { param($code, $value) (& $mfc 'begin') + (& $mt (' ' + $code + ' ')) + (& $mfc 'separate') + (& $mt $value) + (& $mfc 'end') }
      $eq = { param($letter, $chap, $n, $mark)
        $start = ''; $end = ''
        if ($mark) { $start = '<w:bookmarkStart w:id="1" w:name="' + $mark + '"/>'; $end = '<w:bookmarkEnd w:id="1"/>' }
        '<w:p><w:pPr><w:jc w:val="center"/></w:pPr><m:oMathPara><m:oMath><m:eqArr><m:eqArrPr><m:maxDist m:val="1"/></m:eqArrPr><m:e>' +
        '<m:r><m:t>' + $letter + '#</m:t></m:r><m:d><m:dPr/><m:e>' + $start +
        (& $seq 'SEQ MTChap \c \* Arabic \* MERGEFORMAT' $chap) + '<m:r><m:rPr><m:nor/></m:rPr><m:t>.</m:t></m:r>' +
        (& $seq 'SEQ Equation \* ARABIC \* MERGEFORMAT' $n) + $end +
        '</m:e></m:d></m:e></m:eqArr></m:oMath></m:oMathPara></w:p>' }
      $ref = '<w:p><w:r><w:t xml:space="preserve">See (</w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r>' +
        '<w:r><w:instrText xml:space="preserve"> REF ' + $mark + ' \h \* CHARFORMAT </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>' +
        '<w:r><w:t>1.2</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:t>)</w:t></w:r></w:p>'
      $body = (& $break 'Equation Chapter 1 Section 1' '\r 1 ') + '<w:p><w:r><w:t>Chapter one</w:t></w:r></w:p>' +
        (& $eq 'a' '1' '1' $null) + (& $eq 'b' '1' '2' $mark) +
        (& $break 'Equation Chapter (Next) Section 1' '') + '<w:p><w:r><w:t>Chapter two</w:t></w:r></w:p>' +
        (& $eq 'c' '2' '1' $null) + $ref
      if ($Offset -gt 0) {
        # -Index chapters (outline level 1 titles) of -Offset numbered equations, each followed by text
        $body = & $break 'Equation Chapter 1 Section 1' '\r 1 '
        for ($c = 1; $c -le $Index; $c++) {
          if ($c -gt 1) { $body += & $break 'Equation Chapter (Next) Section 1' '' }
          $body += '<w:p><w:pPr><w:outlineLvl w:val="0"/></w:pPr><w:r><w:t>Chapter ' + $c + '</w:t></w:r></w:p>'
          for ($k = 1; $k -le $Offset; $k++) {
            $body += (& $eq 'x' "$c" "$k" $(if ($c -eq 1 -and $k -eq 2) { $mark } else { $null })) +
              '<w:p><w:r><w:t>Text ' + $c + '.' + $k + '.</w:t></w:r></w:p>'
          }
        }
        $body += $ref
      }
    }
    $parts = @{
      '[Content_Types].xml' = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>'
      '_rels/.rels' = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>'
      'word/document.xml' = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body>' + $body + '</w:body></w:document>'
    }
    $zip = [IO.Compression.ZipFile]::Open($Path, 'Create')
    foreach ($k in $parts.Keys) {
      $s = New-Object IO.StreamWriter($zip.CreateEntry($k).Open(), (New-Object Text.UTF8Encoding $false))
      $s.Write($parts[$k]); $s.Close()
    }
    $zip.Dispose()
    'created ' + $Path
  }
  'start' {
    $p = Start-Process -FilePath (Get-Exe) -ArgumentList ('"' + $Path + '"') -PassThru
    'pid ' + $p.Id
  }
  'connect' {
    $root = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..\..')).Path
    $progId = ''
    foreach ($line in [IO.File]::ReadAllLines((Join-Path $root 'product.toml'))) {
      if ($line -match '^wps_writer_addin_progid\s*=\s*"([^"]*)"') { $progId = $Matches[1] }
    }
    $c = (Get-Doc).Application.COMAddIns.Item($progId)
    if (-not $c.Connect) { $c.Connect = $true }
    'connected ' + $c.Connect
  }
  'state' {
    $d = Get-Doc
    $eqs = @()
    for ($i = 1; $i -le $d.OMaths.Count; $i++) {
      $m = $d.OMaths.Item($i)
      # the equation's structure in short: math elements and texts, no properties
      $omml = [regex]::Match($m.Range.WordOpenXML, '<m:oMath>.*</m:oMath>', 'Singleline').Value
      $short = $omml -replace '<w:rPr>.*?</w:rPr>', '' -replace '<m:rPr>.*?</m:rPr>', '' -replace '<m:(\w+)Pr>.*?</m:\1Pr>', '' -replace '<m:ctrlPr>.*?</m:ctrlPr>', ''
      $eqs += @{ text = $m.Range.Text; display = ($m.Type -eq 0); size = $m.Range.Font.Size; xml = $short }
    }
    # embedded objects: ProgID, paragraph, vertical position (of the object's character: an EMBED field's result; marks:
    # its code's), size, the paragraph's style
    $objects = @()
    for ($i = 1; $i -le $d.InlineShapes.Count; $i++) {
      $s = $d.InlineShapes.Item($i)
      if ($s.Type -ne 1) { continue }
      $r = $s.Range
      $para = $d.Range(0, $r.Start).Paragraphs.Count
      $f = $s.Field
      $objects += @{ progId = $s.OLEFormat.ProgID; paragraph = $para; width = $s.Width; height = $s.Height
        position = $(if ($f) { $f.Result.Font.Position } else { $r.Font.Position }); marks = $(if ($f) { $f.Code.Font.Position } else { 0 })
        style = $r.Paragraphs.Item(1).Style.NameLocal }
    }
    $paras = @(); foreach ($p in $d.Paragraphs) { $paras += $p.Range.Text }
    $links = $d.Hyperlinks.Count
    $ccs = $d.ContentControls.Count
    Out-Json @{ equations = $eqs; objects = $objects; paragraphs = $paras; links = $links; ccs = $ccs; revs = $d.Revisions.Count
      linkMath = $(if ($links) { $d.Hyperlinks.Item(1).Range.OMaths.Count } else { 0 })
      ccMath = $(if ($ccs) { $d.ContentControls.Item(1).Range.OMaths.Count } else { 0 }) }
  }
  'xstate' {
    $d = Get-Doc
    $d.Save()
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $fs = [IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite')
    $zip = New-Object IO.Compression.ZipArchive($fs, 'Read')
    $reader = New-Object IO.StreamReader($zip.GetEntry('word/document.xml').Open())
    [xml]$x = $reader.ReadToEnd(); $reader.Close()
    $styles = @{}
    $entry = $zip.GetEntry('word/styles.xml')
    if ($entry) {
      $reader = New-Object IO.StreamReader($entry.Open()); [xml]$sx = $reader.ReadToEnd(); $reader.Close()
      foreach ($st in $sx.DocumentElement.ChildNodes) { if ($st.LocalName -eq 'style') { $styles[$st.GetAttribute('styleId', 'http://schemas.openxmlformats.org/wordprocessingml/2006/main')] = $st.name.val } }
    }
    $zip.Dispose(); $fs.Close()
    $ns = New-Object Xml.XmlNamespaceManager($x.NameTable)
    $w = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main'
    $ns.AddNamespace('w', $w)
    $ns.AddNamespace('m', 'http://schemas.openxmlformats.org/officeDocument/2006/math')
    $eqs = @()
    foreach ($m in $x.SelectNodes('//m:oMath', $ns)) {
      $text = -join @($m.SelectNodes('.//m:t', $ns) | ForEach-Object { $_.InnerText })
      $xml = $m.OuterXml -replace ' xmlns:\w+="[^"]*"', ''
      $eqs += @{ text = $text; display = ($m.ParentNode.LocalName -eq 'oMathPara'); size = $null; xml = $xml.Substring(0, [Math]::Min(1500, $xml.Length)) }
    }
    $ns.AddNamespace('o', 'urn:schemas-microsoft-com:office:office')
    $ns.AddNamespace('v', 'urn:schemas-microsoft-com:vml')
    # paragraphs as Word reads them: a tab as a tab, an embedded object as U+0001
    $paras = @(); $objects = @(); $index = 0
    foreach ($p in $x.SelectNodes('//w:body//w:p', $ns)) {
      $index++
      $paras += (-join @($p.SelectNodes('.//w:t|.//m:t|.//w:tab[not(ancestor::w:tabs)]|.//w:object', $ns) | ForEach-Object { $n = $_; switch ($n.LocalName) { 'tab' { "`t" } 'object' { [string][char]1 } default { $n.InnerText } } }))
      foreach ($ob in $p.SelectNodes('.//w:object', $ns)) {
        $ole = $ob.SelectSingleNode('o:OLEObject', $ns)
        $style = [string]$ob.SelectSingleNode('v:shape', $ns).GetAttribute('style')
        $size = { param($k) if ($style -match "$k\s*:\s*([\d.]+)pt") { [double]$Matches[1] } else { $null } }
        $position = $ob.SelectSingleNode('../w:rPr/w:position', $ns)
        $pStyle = $p.SelectSingleNode('w:pPr/w:pStyle', $ns)
        $styleName = if ($pStyle) { $styles[$pStyle.GetAttribute('val', $w)] } else { 'Normal' }
        $objects += @{ progId = $(if ($ole) { $ole.GetAttribute('ProgID') } else { $null }); paragraph = $index
          position = $(if ($position) { [double]$position.GetAttribute('val', $w) / 2 } else { 0 }); width = (& $size 'width'); height = (& $size 'height'); style = $styleName }
      }
    }
    # hyperlinks as elements or as HYPERLINK fields; an equation is in a field link when it lies between its separator and end
    $links = $x.SelectNodes('//w:hyperlink', $ns).Count + @($x.SelectNodes('//w:instrText', $ns) | Where-Object { $_.InnerText -match 'HYPERLINK' }).Count
    $linkMath = $x.SelectNodes('//w:hyperlink//m:oMath', $ns).Count
    $field = $null
    foreach ($n in $x.SelectNodes('//w:fldChar|//m:oMath|//w:instrText', $ns)) {
      $type = if ($n.LocalName -eq 'fldChar') { $n.GetAttribute('fldCharType', $w) } else { '' }
      if ($n.LocalName -eq 'instrText' -and $n.InnerText -match 'HYPERLINK') { $field = 'code' }
      elseif ($type -eq 'separate' -and $field -eq 'code') { $field = 'result' }
      elseif ($type -eq 'end') { $field = $null }
      elseif ($n.LocalName -eq 'oMath' -and $field -eq 'result') { $linkMath++ }
    }
    Out-Json @{ equations = $eqs; objects = $objects; paragraphs = $paras; links = $links; ccs = $x.SelectNodes('//w:sdt', $ns).Count
      revs = $x.SelectNodes('//w:ins|//w:del', $ns).Count; linkMath = $linkMath; ccMath = $x.SelectNodes('//w:sdt//m:oMath', $ns).Count }
  }
  'caret' {
    $d = Get-Doc
    $d.Activate()
    $d.Application.Activate()
    switch ($Where) {
      'end' { $r = $d.Paragraphs.Item(1).Range; $r.MoveEnd(1, -1) | Out-Null; $r.Collapse(0); $r.Select() }
      'after-omath' { $r = $d.OMaths.Item($Index).Range; $r.Collapse(0); $r.Select() }
      # out of the equation into the text after it: Word's caret at an equation's end is in it; one move right leaves it
      'past-omath' { $r = $d.OMaths.Item($Index).Range; $r.Collapse(0); $r.Select(); $d.Application.Selection.MoveRight(1, 1) | Out-Null }
      default { throw "unknown caret place $Where" }
    }
    'caret ' + $Where
  }
  'caret-at' {
    $d = Get-Doc
    $d.Activate()
    $pos = $d.Paragraphs.Item($Index).Range.Start + $Offset
    $d.Range($pos, $pos).Select()
    'caret at ' + $pos
  }
  'caret-after-text' {
    # right after the first place in paragraph -Index whose text reads -Name (field codes read as nothing)
    $d = Get-Doc
    $d.Activate()
    $p = $d.Paragraphs.Item($Index).Range
    for ($pos = $p.Start; $pos -lt $p.End; $pos++) {
      if ($d.Range($pos, $pos + $Name.Length).Text -ceq $Name) { $d.Range($pos + $Name.Length, $pos + $Name.Length).Select(); return "caret at $($pos + $Name.Length)" }
    }
    throw "text not found in paragraph ${Index}: $Name"
  }
  'caret-cell' {
    $d = Get-Doc
    $d.Activate()
    $r = $d.Tables.Item(1).Cell(1, 1).Range
    $r.MoveEnd(1, -1) | Out-Null
    $r.Collapse(0)
    $r.Select()
    'caret at the end of cell 1'
  }
  'caret-last' {
    $d = Get-Doc
    $d.Activate()
    $r = $d.Paragraphs.Item($d.Paragraphs.Count).Range
    $r.Collapse(1)
    $r.Select()
    'caret in the last paragraph: ' + $r.Start
  }
  'caret-home' {
    # the caret at the start of its line, as the Home key puts it (after a hidden break before the text)
    $d = Get-Doc
    $d.Activate()
    $d.Application.Selection.HomeKey(5) | Out-Null
    'caret at ' + $d.Application.Selection.Start
  }
  'hidden-text' {
    # hidden text (the chapter / section breaks) -Where shown or hidden (the usual view)
    $view = (Get-Doc).ActiveWindow.View
    $view.ShowAll = $false
    $view.ShowHiddenText = ($Where -eq 'shown')
    'hidden text ' + $Where
  }
  'caret-box' {
    # a new text box with the caret in it
    $d = Get-Doc
    $d.Activate()
    $box = $d.Shapes.AddTextbox(1, 320, 60, 120, 40)
    $box.TextFrame.TextRange.Text = 'A box.'
    $box.TextFrame.TextRange.Select()
    $s = $d.Application.Selection
    $s.Collapse(1)
    'caret in a text box: story ' + $s.StoryType
  }
  'caret-link-start' {
    # the start of hyperlink n's text
    $d = Get-Doc
    $d.Activate()
    $pos = $d.Hyperlinks.Item($Index).Range.Start
    $d.Range($pos, $pos).Select()
    'caret at the start of hyperlink ' + $Index + ': ' + $pos
  }
  'select-omath' {
    $d = Get-Doc
    $d.Activate()
    $d.Application.Activate()
    $d.OMaths.Item($Index).Range.Select()
    'selected equation ' + $Index
  }
  'select-object' {
    $d = Get-Doc
    $d.Activate()
    $d.Application.Activate()
    $d.InlineShapes.Item($Index).Range.Select()
    'selected object ' + $Index
  }
  'object-size' {
    # object n's size in points and whether its proportions are locked (Word reads an OLE object's scale as 0)
    $s = (Get-Doc).InlineShapes.Item($Index)
    Out-Json @{ width = $s.Width; height = $s.Height; lock = $s.LockAspectRatio }
  }
  'scale-object' {
    # what dragging object n's handles does: -Where corner sets both scales to -Offset per cent; -Where side sets
    # only its width to -Offset per cent of what it is
    $s = (Get-Doc).InlineShapes.Item($Index)
    if ($Where -eq 'corner') { $s.ScaleWidth = $Offset; $s.ScaleHeight = $Offset }
    elseif ($Where -eq 'side') { $s.Width = $s.Width * $Offset / 100 }
    else { throw "unknown handle $Where" }
    'scaled object ' + $Index + ' (' + $Where + ' ' + $Offset + ' %)'
  }
  'caret-after-object' {
    $d = Get-Doc
    $d.Activate()
    $r = $d.InlineShapes.Item($Index).Range; $r.Collapse(0); $r.Select()
    'caret after object ' + $Index
  }
  'front' {
    # the program of the window in front
    Add-Type 'using System; using System.Runtime.InteropServices; public static class Front { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); }'
    $id = 0; [Front]::GetWindowThreadProcessId([Front]::GetForegroundWindow(), [ref]$id) | Out-Null
    (Get-Process -Id $id).ProcessName
  }
  'type-here' {
    # types the text where the caret is, as a user does, and says which equation texts the document has then and the
    # typed text's look ("a|b#bold=0 italic=0"); the typing is taken back
    $d = Get-Doc
    $d.Activate()
    $s = $d.Application.Selection
    $start = $s.Start
    $s.TypeText($Name)
    $typed = $d.Range($start, $start + $Name.Length).Font
    $look = "bold=$([int][bool]$typed.Bold) italic=$([int][bool]$typed.Italic)"
    $texts = @(); foreach ($m in $d.OMaths) { $texts += $m.Range.Text }
    $d.Undo(1) | Out-Null
    ($texts -join '|') + '#' + $look
  }
  'type-keep' {
    # types the text where the caret is, as a user does (a return for each LF), and leaves it there
    $s = (Get-Doc).Application.Selection
    foreach ($line in $Name.Split([char]10)) { if ($n) { $s.TypeParagraph() }; $n = $true; if ($line) { $s.TypeText($line) } }
    'typed ' + $Name.Length + ' characters'
  }
  'type-after-object' {
    # types the text after object n as a user does (Word's typing format, from the character before) and says how far
    # it is raised or lowered
    $d = Get-Doc
    $d.Activate()
    $r = $d.InlineShapes.Item($Index).Range; $r.Collapse(0); $r.Select()
    $start = $d.Application.Selection.Start
    $d.Application.Selection.TypeText($Name)
    [string]$d.Range($start, $start + $Name.Length).Font.Position
  }
  'setup-edge' {
    # paragraph 3: a hyperlink "link text"; paragraph 4: a rich text content control "cc text"; paragraph 5: text
    $d = Get-Doc
    function AddParagraph($text) {
      $d.Content.InsertParagraphAfter()
      $d.Paragraphs.Item($d.Paragraphs.Count).Range.InsertBefore($text)
      $d.Paragraphs.Item($d.Paragraphs.Count).Range
    }
    $p = AddParagraph 'link text'
    [void]$d.Hyperlinks.Add($d.Range($p.Start, $p.Start + 9), 'https://example.com/')
    $p = AddParagraph 'cc text'
    $cc = 'content control: '
    try { [void]$d.ContentControls.Add(0, $d.Range($p.Start, $p.Start + 7)); $cc += 'added' } catch { $cc += 'not supported: ' + $_.Exception.Message }
    [void](AddParagraph 'tracked text')
    # paragraph 6: a heading with its own indents, spacing and alignment
    $p = (AddParagraph 'styled text').Paragraphs.Item(1)
    $p.Style = -2
    $f = $p.Format
    $f.LeftIndent = 36; $f.RightIndent = 18; $f.FirstLineIndent = 12; $f.SpaceBefore = 6; $f.SpaceAfter = 18; $f.Alignment = 2
    $d.Save()
    'set up; ' + $cc
  }
  'set-text' {
    # (emptied first, in the body style: text set over a document of equations goes into one of them)
    $d = Get-Doc
    $d.Content.Delete() | Out-Null
    $d.Paragraphs.Item(1).Style = -1
    $d.Content.Font.Reset()
    $d.Content.Text = $Name.Replace("`n", "`r")
    'text set: ' + $d.Paragraphs.Count + ' paragraphs'
  }
  'select-paragraph' {
    $d = Get-Doc
    $d.Activate()
    $r = $d.Paragraphs.Item($Index).Range; $r.MoveEnd(1, -1) | Out-Null; $r.Select()
    'selected paragraph ' + $Index
  }
  'paragraph-format' {
    $p = (Get-Doc).Paragraphs.Item($Index)
    $f = $p.Format
    Out-Json @{ style = [string]$p.Style.NameLocal; left = $f.LeftIndent; right = $f.RightIndent; first = $f.FirstLineIndent;
      before = $f.SpaceBefore; after = $f.SpaceAfter; align = [int]$f.Alignment; outline = [int]$f.OutlineLevel }
  }
  'heading' {
    # a built-in heading style (Heading 1 = -2, Heading 2 = -3, ...), whatever the language
    $d = Get-Doc
    $d.Paragraphs.Item($Index).Style = [int](-1 - [int]$Where)
    'heading ' + $Where + ': ' + $d.Paragraphs.Item($Index).Range.Text.Trim()
  }
  'caret-end-of' {
    $d = Get-Doc
    $d.Activate()
    # a table of contents' lines start with the headings' text: not those
    $tocs = @(); foreach ($t in $d.TablesOfContents) { $tocs += , @($t.Range.Start, $t.Range.End) }
    foreach ($p in $d.Paragraphs) {
      if (-not $p.Range.Text.StartsWith($Name)) { continue }
      $at = $p.Range.Start
      if ($tocs | Where-Object { $at -ge $_[0] -and $at -lt $_[1] }) { continue }
      $r = $p.Range; $r.MoveEnd(1, -1) | Out-Null; $r.Collapse(0); $r.Select(); return ('caret after ' + $Name + ' at ' + $r.Start)
    }
    throw ('no paragraph starts with ' + $Name)
  }
  'ranges' {
    # where each paragraph and each equation is (character positions), and the equations' paragraphs
    $d = Get-Doc
    $paras = @(); foreach ($p in $d.Paragraphs) { $paras += ('{0}-{1}' -f $p.Range.Start, $p.Range.End) }
    $maths = @(); foreach ($m in $d.OMaths) { $maths += ('{0}-{1} in {2} paragraph(s)' -f $m.Range.Start, $m.Range.End, $m.Range.Paragraphs.Count) }
    Out-Json @{ paragraphs = $paras; equations = $maths }
  }
  'ref-results' {
    # the results of the REF fields in the paragraph that starts with the text (a GOTOBUTTON's display is not in its text)
    $d = Get-Doc
    foreach ($p in $d.Paragraphs) {
      if (-not $p.Range.Text.StartsWith($Name)) { continue }
      $out = @(); foreach ($f in $p.Range.Fields) { if ($f.Code.Text -match '^\s*REF\s') { $out += $f.Result.Text } }
      return (Out-Json @($out))
    }
    throw ('no paragraph starts with ' + $Name)
  }
  'statusbar' { [string](Get-Doc).Application.StatusBar }
  'set-last' {
    # the text of the document's last paragraph
    $d = Get-Doc
    $last = $d.Paragraphs.Last.Range; $last.MoveEnd(1, -1) | Out-Null; $last.Text = $Name
    'last paragraph: ' + $Name
  }
  'select-math' {
    # WPS (out-of-process COM sees no equations): the paragraph of equation n, found in the saved file, selected
    # without its mark
    $d = Get-Doc
    $d.Activate()
    $p = (Math-Paragraphs $d)[$Index - 1]
    $r = $d.Paragraphs.Item($p).Range; $r.MoveEnd(1, -1) | Out-Null; $r.Select()
    'selected paragraph ' + $p + ' of equation ' + $Index
  }
  'caret-in-numbered' {
    # WPS: the caret inside the n-th numbered Word equation, found by the paragraphs' text (WPS shows an equation's text
    # and its "#" there, though not the equation; the saved file's paragraphs do not match: WPS saves a display equation
    # and the text after it in one w:p), before the last character of its paragraph
    $d = Get-Doc
    $d.Activate()
    $seen = 0
    foreach ($p in $d.Paragraphs) {
      $r = $p.Range
      if (-not $r.Text.Contains('#')) { continue }
      $seen++
      if ($seen -lt $Index) { continue }
      $c = $d.Range($r.End - 2, $r.End - 2); $c.Select()
      return ('caret in numbered equation ' + $Index + ' at ' + $c.Start)
    }
    throw ('no numbered equation ' + $Index)
  }
  'delete-math' {
    $d = Get-Doc
    $p = (Math-Paragraphs $d)[$Index - 1]
    $d.Paragraphs.Item($p).Range.Delete() | Out-Null
    'deleted paragraph ' + $p + ' of equation ' + $Index
  }
  'delete-omath' {
    $d = Get-Doc
    $d.OMaths.Item($Index).Range.Paragraphs.Item(1).Range.Delete() | Out-Null
    'deleted the paragraph of equation ' + $Index
  }
  'move-omath' {
    # the paragraph of equation n (WPS: found in the saved file) moved before the paragraph that starts with the text, not
    # through the clipboard
    $d = Get-Doc
    $from = if ($Wps) { $d.Paragraphs.Item((Math-Paragraphs $d)[$Index - 1]).Range } else { $d.OMaths.Item($Index).Range.Paragraphs.Item(1).Range }
    $to = $null
    foreach ($p in $d.Paragraphs) { $r = $p.Range; if ($r.Text -and $r.Text.StartsWith($Name)) { $to = $d.Range($r.Start, $r.Start) } }
    if (-not $to) { throw ('no paragraph starts with ' + $Name) }
    $to.FormattedText = $from.FormattedText
    [void]$from.Delete()
    'moved equation ' + $Index + ' before ' + $Name
  }
  'append' {
    # a new last paragraph with the text, in the body style
    $d = Get-Doc
    $d.Content.InsertParagraphAfter()
    $last = $d.Paragraphs.Last; $last.Style = -1
    $r = $last.Range; $r.MoveEnd(1, -1) | Out-Null; $r.Text = $Name
    # -Where caret: the caret at its end
    if ($Where -eq 'caret') { $d.Activate(); $r = $d.Paragraphs.Last.Range; $r.MoveEnd(1, -1) | Out-Null; $r.Collapse(0); $r.Select() }
    'appended ' + $Name
  }
  'heading-of' {
    # the paragraph that starts with the text in a built-in heading style (Heading 1 = -2, ...)
    $d = Get-Doc
    foreach ($p in $d.Paragraphs) {
      if ($p.Range.Text.StartsWith($Name)) { $p.Style = [int](-1 - [int]$Where); return ('heading ' + $Where + ': ' + $Name) }
    }
    throw ('no paragraph starts with ' + $Name)
  }
  'caret-start-of' {
    $d = Get-Doc
    $d.Activate()
    foreach ($p in $d.Paragraphs) {
      if ($p.Range.Text.StartsWith($Name)) { $r = $p.Range; $r.Collapse(1); $r.Select(); return ('caret before ' + $Name) }
    }
    throw ('no paragraph starts with ' + $Name)
  }
  'levels' {
    # each paragraph's outline level (10: body text) and the start of its text
    $d = Get-Doc
    $out = @(); foreach ($p in $d.Paragraphs) { $t = $p.Range.Text; $out += ('{0}:{1}' -f $p.OutlineLevel, $t.Substring(0, [Math]::Min(12, $t.Length)).Trim()) }
    Out-Json @($out)
  }
  'numbers' {
    $d = Get-Doc
    $out = @()
    foreach ($p in $d.Paragraphs) {
      $r = $p.Range
      $kind = $null; $parts = @()
      foreach ($f in $r.Fields) {
        # (a table cell's paragraph lists the fields of the paragraph before the table too)
        $c = $f.Code
        if ($c.Start -lt $r.Start -or $c.Start -ge $r.End) { continue }
        $code = $c.Text
        if ($code -match 'MTPlaceRef') { $kind = 'mathtype' }
        if ($code -match '^\s*SEQ\s' -and $code -notmatch '\\h') { $parts += $f.Result.Text }
      }
      if ($r.OMaths.Count -gt 0 -and $r.Text.Contains('#')) { $kind = 'word' }
      if ($kind) { $out += @{ kind = $kind; parts = @($parts); text = $r.Text } }
    }
    Out-Json @($out)
  }
  'xnumbers' {
    # the same read from the saved file (WPS: out-of-process COM sees no equations): fields in document order, nested,
    # with the text of their results; a Word equation's number per equation (it is inside the equation, and WPS saves a
    # display equation and the text after it in one w:p), a MathType number per paragraph
    $x = Read-Saved (Get-Doc)
    $w = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main'
    $ns = New-Object Xml.XmlNamespaceManager($x.NameTable)
    $ns.AddNamespace('w', $w)
    $ns.AddNamespace('m', 'http://schemas.openxmlformats.org/officeDocument/2006/math')
    $out = @()
    $units = foreach ($p in $x.SelectNodes('//w:body//w:p', $ns)) {
      $numbered = @($p.SelectNodes('.//m:oMath', $ns) | Where-Object { $_.InnerText.Contains('#') })
      if ($numbered.Count) { $numbered } else { $p }
    }
    foreach ($p in $units) {
      $fields = @(); $stack = New-Object Collections.ArrayList; $text = ''
      foreach ($n in $p.SelectNodes('.//w:fldChar|.//w:instrText|.//w:t|.//m:t|.//w:fldSimple', $ns)) {
        switch ($n.LocalName) {
          'fldChar' {
            $type = $n.GetAttribute('fldCharType', $w)
            if ($type -eq 'begin') { [void]$stack.Add(@{ code = ''; result = ''; inResult = $false }) }
            elseif ($type -eq 'separate' -and $stack.Count) { $stack[$stack.Count - 1].inResult = $true }
            elseif ($type -eq 'end' -and $stack.Count) { $fields += $stack[$stack.Count - 1]; $stack.RemoveAt($stack.Count - 1) }
          }
          'instrText' {
            # WPS writes the results of fields nested in a code (MathType's number) as instruction text
            if ($stack.Count -and $stack[$stack.Count - 1].inResult) { foreach ($f in $stack) { if ($f.inResult) { $f.result += $n.InnerText } } }
            elseif ($stack.Count) { $stack[$stack.Count - 1].code += $n.InnerText }
          }
          'fldSimple' { $fields += @{ code = $n.GetAttribute('instr', $w); result = $n.InnerText } }
          default {
            # an instruction inside an equation may be math text (WPS's form): text before the separator is code
            if ($stack.Count -and -not $stack[$stack.Count - 1].inResult) { $stack[$stack.Count - 1].code += $n.InnerText; continue }
            $text += $n.InnerText
            foreach ($f in $stack) { if ($f.inResult) { $f.result += $n.InnerText } }
          }
        }
      }
      $kind = $null; $parts = @()
      foreach ($f in $fields) {
        if ($f.code -match 'MTPlaceRef') { $kind = 'mathtype' }
        if ($f.code -match '^\s*SEQ\s' -and $f.code -notmatch '\\h') { $parts += $f.result }
      }
      if ($p.LocalName -eq 'oMath' -and $text.Contains('#')) { $kind = 'word' }
      if ($kind) { $out += @{ kind = $kind; parts = @($parts); text = $text } }
    }
    Out-Json @($out)
  }
  'shown' {
    # JSON: each equation number of the saved file as a reader sees it, with its brackets and words: "word [1-1]" (a Word
    # equation: what follows its "#"), "mathtype (1.1)" (MathType's field, its fields' results in their places)
    $x = Read-Saved (Get-Doc)
    $w = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main'
    $m = 'http://schemas.openxmlformats.org/officeDocument/2006/math'
    $ns = New-Object Xml.XmlNamespaceManager($x.NameTable)
    $ns.AddNamespace('w', $w); $ns.AddNamespace('m', $m)
    # a Word equation's text without its fields' codes; the brackets of a delimiter around what is in it
    $script:open = @(); $script:text = ''
    function Read-Math($node) {
      foreach ($n in $node.ChildNodes) {
        switch ($n.LocalName) {
          'd' {
            $side = { param($name, $default) $c = $n.SelectSingleNode('m:dPr/m:' + $name, $ns); if ($c) { $c.GetAttribute('val', $m) } else { $default } }
            $script:text += (& $side 'begChr' '('); Read-Math $n; $script:text += (& $side 'endChr' ')')
          }
          'fldChar' {
            switch ($n.GetAttribute('fldCharType', $w)) {
              'begin' { $script:open += 'code' }
              'separate' { $script:open[$script:open.Count - 1] = 'result' }
              'end' { $script:open = @($script:open | Select-Object -First ($script:open.Count - 1)) }
            }
          }
          't' { if ($script:open -notcontains 'code') { $script:text += $n.InnerText } }
          'instrText' { }
          default { Read-Math $n }
        }
      }
    }
    $out = @()
    foreach ($n in $x.SelectNodes('//w:body//m:oMath|//w:body//w:instrText[contains(., "MTPlaceRef")]', $ns)) {
      if ($n.LocalName -eq 'oMath') {
        $script:open = @(); $script:text = ''
        Read-Math $n
        if ($script:text.Contains('#') -and $n.InnerXml -match 'SEQ') { $out += 'word ' + $script:text.Substring($script:text.LastIndexOf('#') + 1) }
        continue
      }
      # the runs from MTPlaceRef to the end of its field: its own code text, and the results of the fields in it
      $text = $n.InnerText.Substring($n.InnerText.IndexOf('MERGEFORMAT') + 11); $depth = 0; $result = $false
      for ($r = $n.ParentNode.NextSibling; $r -and $depth -ge 0; $r = $r.NextSibling) {
        if ($r.LocalName -eq 'fldSimple') { $text += $r.InnerText; continue }
        foreach ($c in $r.ChildNodes) {
          if ($c.LocalName -eq 'fldChar') {
            switch ($c.GetAttribute('fldCharType', $w)) {
              'begin' { $depth++; $result = $false }
              'separate' { if ($depth -eq 0) { $depth = -1 } else { $result = $true } }
              'end' { $depth--; $result = $false }
            }
          }
          elseif ($c.LocalName -in 'instrText', 't' -and $depth -ge 0 -and ($depth -eq 0 -or $result)) { $text += $c.InnerText }
        }
      }
      $out += 'mathtype ' + $text.Trim()
    }
    Out-Json @($out)
  }
  'breaks' {
    # JSON: each chapter / section break of the saved file: its label and what its fields do with the counters
    # ("Equation Chapter 1 Section 1 | MTEqn \r | MTSec \r 1 | MTChap \r 1 | Equation \r 0")
    $x = Read-Saved (Get-Doc)
    $ns = New-Object Xml.XmlNamespaceManager($x.NameTable)
    $ns.AddNamespace('w', 'http://schemas.openxmlformats.org/wordprocessingml/2006/main')
    $out = @()
    foreach ($p in $x.SelectNodes('//w:body//w:p[.//w:instrText[contains(., "MTEditEquationSection")]]', $ns)) {
      $code = -join @($p.SelectNodes('.//w:instrText', $ns) | ForEach-Object { $_.InnerText })
      $line = [regex]::Match($code, 'MTEditEquationSection2?\s+(.*?)\s*SEQ').Groups[1].Value
      foreach ($s in [regex]::Matches($code, 'SEQ\s+(\S+)\s+((?:\\[rc](?:\s+\d+)?\s+)?)\\h')) { $line += ' | ' + ($s.Groups[1].Value + ' ' + $s.Groups[2].Value).Trim() }
      foreach ($s in [regex]::Matches($code, 'ADDIN\s+(.*?)\s*$')) { $line += ' | ADDIN ' + $s.Groups[1].Value }
      $out += $line
    }
    Out-Json @($out)
  }
  'property' {
    # the document's custom property -Name; with -Times 2 it is set to -Where first (as MathType's dialog sets its format)
    $properties = (Get-Doc).CustomDocumentProperties
    $get = { param($o, $member, $arguments) [System.__ComObject].InvokeMember($member, [Reflection.BindingFlags]::GetProperty, $null, $o, $arguments) }
    $found = $null
    for ($i = 1; $i -le (& $get $properties 'Count' $null); $i++) {
      $each = & $get $properties 'Item' @($i)
      if ((& $get $each 'Name' $null) -eq $Name) { $found = $each }
    }
    if ($Times -eq 2) {
      if ($found) { [System.__ComObject].InvokeMember('Value', [Reflection.BindingFlags]::SetProperty, $null, $found, @($Where)) }
      else { $found = [System.__ComObject].InvokeMember('Add', [Reflection.BindingFlags]::InvokeMethod, $null, $properties, @($Name, $false, 4, $Where)) }
    }
    if ($found) { [string](& $get $found 'Value' $null) } else { '(none)' }
  }
  'lock-text' {
    # the first occurrence of the text in a rich text content control whose contents cannot be changed
    $d = Get-Doc
    $r = $d.Content
    if (-not $r.Find.Execute($Name)) { throw ('text not found: ' + $Name) }
    $cc = $d.ContentControls.Add(0, $r)
    $cc.LockContents = $true
    'locked ' + $Name
  }
  'add-table' {
    # a one-row, two-cell table after the last paragraph ("cell" | ""), and a paragraph after it
    $d = Get-Doc
    $d.Content.InsertParagraphAfter()
    $t = $d.Tables.Add($d.Paragraphs.Item($d.Paragraphs.Count).Range, 1, 2)
    $t.Cell(1, 1).Range.Text = 'cell'
    'table added'
  }
  'track' {
    $d = Get-Doc
    $d.TrackRevisions = ($Where -eq 'on')
    'track changes ' + $d.TrackRevisions
  }
  'chars' {
    $d = Get-Doc
    $p = $d.Paragraphs.Item($Index).Range
    $out = @()
    for ($pos = $p.Start; $pos -lt $p.End; $pos++) {
      $out += ($pos.ToString() + ':' + ((([char[]]($d.Range($pos, $pos + 1).Text + '')) | ForEach-Object { '{0:X}' -f [int]$_ }) -join '+'))
    }
    'paragraph ' + $Index + ': ' + ($out -join ' ')
  }
  'body-xml' {
    # JSON: every paragraph of the saved file as XML, without the formulas: equations, MathType objects (their runs),
    # chapter / section break paragraphs, and paragraphs that held a formula and no text are left out; revision ids,
    # bookmarks, proofing marks and the paragraph ids each save makes are dropped, and neighbouring text runs of the
    # same formatting are joined (a formula written inside a run splits it)
    $x = Read-Saved (Get-Doc)
    $w = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main'
    $ns = New-Object Xml.XmlNamespaceManager($x.NameTable)
    $ns.AddNamespace('w', $w)
    $ns.AddNamespace('m', 'http://schemas.openxmlformats.org/officeDocument/2006/math')
    $out = @()
    foreach ($p in @($x.SelectNodes('//w:body//w:p', $ns))) {
      if (@($p.SelectNodes('.//w:instrText', $ns) | Where-Object { $_.InnerText -match 'MTEditEquationSection' }).Count) { continue }
      $q = $p.CloneNode($true)
      $formula = $false
      foreach ($n in @($q.SelectNodes('.//m:oMathPara|.//m:oMath', $ns))) { if ($n.ParentNode) { [void]$n.ParentNode.RemoveChild($n); $formula = $true } }
      foreach ($n in @($q.SelectNodes('.//w:r[w:object]', $ns))) { [void]$n.ParentNode.RemoveChild($n); $formula = $true }
      # a tracked insertion of nothing but the formula
      foreach ($n in @($q.SelectNodes('.//w:ins[not(*)]|.//w:del[not(*)]', $ns))) { [void]$n.ParentNode.RemoveChild($n) }
      # and the paragraph mark a display formula splits a paragraph with (Track Changes records it as inserted; WPS gives
      # it its East Asian font hint and language): the mark's formatting is not compared in WPS
      foreach ($n in @($q.SelectNodes($(if ($Wps) { 'w:pPr/w:rPr' } else { 'w:pPr/w:rPr[not(*)]' }), $ns))) { [void]$n.ParentNode.RemoveChild($n) }
      foreach ($n in @($q.SelectNodes('w:pPr[not(*)]', $ns))) { [void]$n.ParentNode.RemoveChild($n) }
      if ($formula -and -not ($q.SelectNodes('.//w:t', $ns) | Where-Object { $_.InnerText.Length })) { continue }
      foreach ($n in @($q.SelectNodes('.//w:bookmarkStart|.//w:bookmarkEnd|.//w:proofErr|.//w:lastRenderedPageBreak', $ns))) { [void]$n.ParentNode.RemoveChild($n) }
      foreach ($n in @($q.SelectNodes('descendant-or-self::*', $ns))) {
        foreach ($a in @($n.Attributes)) {
          if ($a.LocalName -like 'rsid*' -or $a.NamespaceURI -like '*office/word/20*' -or $a.Name -eq 'xml:space') { [void]$n.Attributes.Remove($a) }
        }
      }
      # neighbouring runs that hold only text, with the same formatting, as one
      $runs = @($q.SelectNodes('.//w:r', $ns))
      for ($i = $runs.Count - 1; $i -gt 0; $i--) {
        $a = $runs[$i - 1]; $b = $runs[$i]
        if ($a.NextSibling -ne $b) { continue }
        $only = { param($r) -not ($r.ChildNodes | Where-Object { $_.LocalName -ne 'rPr' -and $_.LocalName -ne 't' }) -and $r.SelectSingleNode('w:t', $ns) }
        if (-not ((& $only $a) -and (& $only $b))) { continue }
        $fa = $a.SelectSingleNode('w:rPr', $ns); $fb = $b.SelectSingleNode('w:rPr', $ns)
        if ([string]$(if ($fa) { $fa.OuterXml }) -ne [string]$(if ($fb) { $fb.OuterXml })) { continue }
        $ta = $a.SelectSingleNode('w:t', $ns)
        $ta.InnerText = $ta.InnerText + (-join @($b.SelectNodes('w:t', $ns) | ForEach-Object { $_.InnerText }))
        [void]$b.ParentNode.RemoveChild($b)
      }
      $out += ($q.OuterXml -replace ' xmlns:\w+="[^"]*"', '')
    }
    Out-Json @($out)
  }
  'select-last' {
    # selects the document's last formula: -Where omath (Word equation; WPS: the caret inside it, before the last
    # character of its paragraph, found in the saved file: a formula ends its paragraph, and a paragraph that holds text
    # too is no selected equation) or object (MathType object)
    $d = Get-Doc
    $d.Activate()
    if ($Where -eq 'object') { $s = $d.InlineShapes; $s.Item($s.Count).Range.Select(); return ('selected object ' + $s.Count) }
    if ($Wps) {
      $all = @(Math-Paragraphs $d)
      $p = $d.Paragraphs.Item($all[$all.Count - 1]).Range
      $r = $d.Range($p.End - 2, $p.End - 2); $r.Select()
      return ('caret in the equation of paragraph ' + $all[$all.Count - 1] + ' at ' + $r.Start)
    }
    $d.OMaths.Item($d.OMaths.Count).Range.Select()
    'selected equation ' + $d.OMaths.Count
  }
  'last-formula' {
    # JSON: the numbers of equations and MathType objects, and the last one's kind (-Where omath|object): display
    # (its paragraph holds nothing else but its number) and numbered (a Word equation's "#", MathType's MTPlaceRef)
    $d = Get-Doc
    $x = Read-Saved $d
    $w = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main'
    $ns = New-Object Xml.XmlNamespaceManager($x.NameTable)
    $ns.AddNamespace('w', $w)
    $ns.AddNamespace('m', 'http://schemas.openxmlformats.org/officeDocument/2006/math')
    $maths = @($x.SelectNodes('//w:body//m:oMath', $ns))
    $objects = @($x.SelectNodes('//w:body//w:object', $ns))
    $last = if ($Where -eq 'object') { $objects[$objects.Count - 1] } else { $maths[$maths.Count - 1] }
    $p = $last.SelectSingleNode('ancestor::w:p[1]', $ns)
    $text = -join @($p.SelectNodes('.//w:t[not(ancestor::m:oMath)]', $ns) | ForEach-Object { $_.InnerText })
    $code = -join @($p.SelectNodes('.//w:instrText', $ns) | ForEach-Object { $_.InnerText })
    $numbered = if ($Where -eq 'object') { $code -match 'MTPlaceRef' } else { (-join @($last.SelectNodes('.//m:t', $ns) | ForEach-Object { $_.InnerText })).Contains('#') }
    $display = if ($Where -eq 'object') { $p.SelectNodes('.//w:tab[not(ancestor::w:tabs)]', $ns).Count -gt 0 -and -not ($text -replace '\(.*\)', '').Trim() } else { $last.ParentNode.LocalName -eq 'oMathPara' }
    Out-Json @{ equations = $maths.Count; objects = $objects.Count; display = [bool]$display; numbered = [bool]$numbered; paragraph = $text }
  }
  'counts' {
    # JSON: the numbers of equations (WPS: from the saved file), MathType objects and paragraphs
    $d = Get-Doc
    $maths = if ($Wps) { @(Math-Paragraphs $d).Count } else { $d.OMaths.Count }
    $objects = 0; foreach ($s in $d.InlineShapes) { if ($s.Type -eq 1) { $objects++ } }
    Out-Json @{ equations = $maths; objects = $objects; paragraphs = $d.Paragraphs.Count }
  }
  'list' {
    # two paragraphs "Item one", "Item two" at the end, in a bulleted list, and a body paragraph after them
    $d = Get-Doc
    foreach ($t in 'Item one', 'Item two', 'After the list.') {
      $d.Content.InsertParagraphAfter()
      $last = $d.Paragraphs.Last; $r = $last.Range; $r.MoveEnd(1, -1) | Out-Null; $r.Text = $t
    }
    $n = $d.Paragraphs.Count
    $d.Range($d.Paragraphs.Item($n - 2).Range.Start, $d.Paragraphs.Item($n - 1).Range.End).ListFormat.ApplyBulletDefault()
    'list added: ' + $d.Paragraphs.Item($n - 2).Range.ListFormat.ListType
  }
  'copy-math' {
    # copies (-Where copy) or cuts (-Where cut) the paragraph of equation n (Word: OMaths; WPS: found in the saved file)
    # with its mark, through the clipboard (back it up first: clipboard.ps1)
    $d = Get-Doc
    $r = if ($Wps) { $p = (Math-Paragraphs $d)[$Index - 1]; $d.Paragraphs.Item($p).Range } else { $p = 'of'; $d.OMaths.Item($Index).Range.Paragraphs.Item(1).Range }
    if ($Where -eq 'cut') { $r.Cut() } else { $r.Copy() }
    $Where + ' paragraph ' + $p + ' of equation ' + $Index
  }
  'copy-object' {
    # the same for the paragraph of MathType object n
    $d = Get-Doc
    $r = $d.InlineShapes.Item($Index).Range.Paragraphs.Item(1).Range
    if ($Where -eq 'cut') { $r.Cut() } else { $r.Copy() }
    $Where + ' the paragraph of object ' + $Index
  }
  'paste-before' {
    # pastes the clipboard at the start of the paragraph that starts with the text
    $d = Get-Doc
    $d.Activate()
    foreach ($p in $d.Paragraphs) {
      if ($p.Range.Text.StartsWith($Name)) { $r = $p.Range; $r.Collapse(1); $r.Select(); $d.Application.Selection.Paste(); return ('pasted before ' + $Name) }
    }
    throw ('no paragraph starts with ' + $Name)
  }
  'pack' {
    # a .docx at -Path from the files of the folder -Name (the parts of a package, as written by fixtures.mjs)
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    if (Test-Path $Path) { Remove-Item $Path }
    [IO.Compression.ZipFile]::CreateFromDirectory($Name, $Path)
    'packed ' + $Path + ' (' + [Math]::Round((Get-Item $Path).Length / 1KB) + ' KB)'
  }
  'open' {
    # opens the document in the running host (Word: the one with the test document -Name)
    if ($Wps) { Start-Process -FilePath (Get-Exe) -ArgumentList ('"' + $Path + '"'); for ($i = 0; $i -lt 120 -and -not [Rot]::Find($Path); $i++) { Start-Sleep -Milliseconds 500 }; return ('opened ' + $Path) }
    $other = [Rot]::Find($Name)
    if (-not $other) { throw ('not open: ' + $Name) }
    $d = $other.Application.Documents.Open($Path)
    $d.Activate()
    'opened ' + $d.Name
  }
  'close' { $d = Get-Doc; $d.Close(0); 'closed ' + $Path }
  'watch' {
    # waits for the host to finish a command that starts after this prints "ready": -Where end (the document's length
    # changes), fields (its number of fields), text (its text), shape (the size of object -Index), busy (the host's
    # window answers no messages for a while: the command runs; the status bar cannot be read back; each stall is
    # printed, done 4 s after the last); a host busy with the command answers once it is done. Prints "done <Unix ms>"
    # with the time of the last change once nothing changed for 600 ms, or "timeout" after -Times seconds.
    $d = Get-Doc
    $app = $d.Application
    Add-Type -Name Win -Namespace Watch -MemberDefinition @'
[DllImport("user32.dll")] public static extern System.IntPtr SendMessageTimeout(System.IntPtr h, int m, System.IntPtr w, System.IntPtr l, int flags, int timeout, out System.IntPtr result);
'@
    if ($Where -eq 'busy') {
      $h = [IntPtr]::Zero
      try { $h = [IntPtr][int64]$d.ActiveWindow.Hwnd } catch { }
      if ($h -eq [IntPtr]::Zero) { $h = (Get-Process -Name $(if ($Wps) { 'wps' } else { 'WINWORD' }) | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1).MainWindowHandle }
      [Console]::Out.WriteLine('ready'); [Console]::Out.Flush()
      $deadline = (Get-Date).AddSeconds($Times)
      $quiet = (Get-Date).AddSeconds(8)
      $last = $null
      while ((Get-Date) -lt $deadline) {
        # no stall at all (the click comes a second or two after ready): the command was shorter than a stall
        if (-not $last -and (Get-Date) -gt $quiet) { return 'done none' }
        $t0 = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        $r = [IntPtr]::Zero
        [void][Watch.Win]::SendMessageTimeout($h, 0, [IntPtr]::Zero, [IntPtr]::Zero, 0, 120000, [ref]$r)
        $t1 = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        # each stall as "stall <start> <end>" (the click's own handling may stall the window before the command)
        if ($t1 - $t0 -gt 60) { $last = $t1; [Console]::Out.WriteLine('stall ' + $t0 + ' ' + $t1); [Console]::Out.Flush() }
        elseif ($last -and $t1 - $last -ge 4000) { return ('done ' + $last) }
        Start-Sleep -Milliseconds 10
      }
      return 'timeout'
    }
    $probe = switch ($Where) {
      'end' { { [string]$d.Content.End } }
      'fields' { { [string]$d.Fields.Count } }
      'text' { { [string]$d.Content.Text } }
      'shape' { { $s = $d.InlineShapes.Item($Index); '{0}x{1}' -f $s.Width, $s.Height } }
      default { throw "unknown watch $Where" }
    }
    $value = & $probe
    [Console]::Out.WriteLine('ready'); [Console]::Out.Flush()
    $deadline = (Get-Date).AddSeconds($Times)
    $changed = $null
    while ((Get-Date) -lt $deadline) {
      $now = $null
      try { $now = & $probe } catch { }
      $at = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
      if ($null -ne $now -and $now -ne $value) {
        $value = $now; $changed = $at
      }
      elseif ($changed -and $at - $changed -ge 600) { return ('done ' + $changed) }
      Start-Sleep -Milliseconds 20
    }
    'timeout'
  }
  'undo' { 'undo ' + (Get-Doc).Undo($Times) }
  'redo' { 'redo ' + (Get-Doc).Redo($Times) }
  'save' { (Get-Doc).Save(); 'saved' }
  'reopen' {
    $d = Get-Doc
    $app = $d.Application
    $d.Close(0)
    Start-Sleep -Milliseconds 500
    if ($Wps) {
      # WPS's Word-compatible object goes with its last document: WPS opens the file again itself
      # (up to a minute, as its document program starts anew; asked again every 20 s, as WPS can lose the request while its
      # start page loads)
      for ($i = 0; $i -lt 120 -and -not [Rot]::Find($Path); $i++) {
        if ($i % 40 -eq 0) { Start-Process -FilePath (Get-Exe) -ArgumentList ('"' + $Path + '"') }
        Start-Sleep -Milliseconds 500
      }
      Start-Sleep -Seconds 2
      return 'reopened ' + (Get-Doc).Name
    }
    $d = $app.Documents.Open($Path)
    $d.Activate()
    'reopened ' + $d.Name
  }
  'quit' {
    $d = Get-Doc
    $app = $d.Application
    $d.Close(0)
    if ($Wps) { 'closed the test document'; return }
    $left = @($app.Documents | ForEach-Object { $_.FullName })
    if ($left.Count) { 'documents still open, Word left running: ' + ($left -join ', '); return }
    # Quit on another thread; this one answers Word's Document Recovery prompt with "keep".
    $ps = [powershell]::Create().AddScript({ param($a) $a.Quit(0) }).AddArgument($app)
    $null = $ps.BeginInvoke()
    $deadline = (Get-Date).AddSeconds(40)
    while ((Get-Date) -lt $deadline) {
      Start-Sleep -Milliseconds 1000
      if (-not (Get-Process WINWORD -ErrorAction SilentlyContinue)) { 'Word quit'; return }
      $report = try { & (Join-Path $PSScriptRoot 'word-recovery-keep.ps1') } catch { 'no Word dialog' }
      if ($report -notmatch 'no Word dialog') { $report }
    }
    'Word still running after 40 s'
  }
  default { throw "unknown action $Action" }
}
