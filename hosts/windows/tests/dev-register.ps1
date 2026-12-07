# Registers a built add-in library for the current user, for development (no administrator rights): the Word one
# (its Word and WPS Writer classes), or with -App PowerPoint the PowerPoint one (PowerPoint and WPS Presentation). As
# app/src/install.rs registers them: each host's class with its own identifier from product.toml, the WPS class on
# WPS's allow list and the Office class on its block list. The assembly comes from the build output
# (dotnet build hosts/windows -c <Configuration> -p:Platform=<Platform>).
#
#   powershell -ExecutionPolicy Bypass -File hosts/windows/tests/dev-register.ps1 [-App Word|PowerPoint] [-Platform x64|x86] [-Configuration Release|Debug]
#   powershell -ExecutionPolicy Bypass -File hosts/windows/tests/dev-register.ps1 [-App Word|PowerPoint] -Unregister [-Platform x64|x86]
#
# The COM classes go into the registry view of the platform (a host of that bitness loads them). Word and WPS Writer
# both read HKCU\Software\Microsoft\Office\Word\Addins, PowerPoint and WPS Presentation ...\PowerPoint\Addins; WPS's
# lists are HKCU\Software\Kingsoft\Office\WPS (Writer) or ...\WPP (Presentation) \AddinsWL and \AddinsBL.
# Close the host and WPS before running it.
param(
    [ValidateSet('Word', 'PowerPoint')] [string] $App = 'Word',
    [ValidateSet('x64', 'x86')] [string] $Platform = 'x64',
    [ValidateSet('Release', 'Debug')] [string] $Configuration = 'Release',
    [switch] $Unregister
)
$ErrorActionPreference = 'Stop'

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path
$product = @{}
foreach ($line in [System.IO.File]::ReadAllLines((Join-Path $root 'product.toml'))) {
    if ($line -match '^(\w+)\s*=\s*"([^"]*)"') { $product[$Matches[1]] = $Matches[2] }
}
$wpsKey = if ($App -eq 'Word') { 'wps_writer' } else { 'wps_presentation' }
# the Office class and the WPS class of the library: product.toml key, class name, whether it is WPS's
$classes = @(
    @{ Key = $App.ToLowerInvariant(); Class = "TexType.$App.Connect"; Wps = $false },
    @{ Key = $wpsKey; Class = "TexType.$App.WpsConnect"; Wps = $true }
)
foreach ($c in $classes) {
    $c.ProgId = $product["$($c.Key)_addin_progid"]
    $c.Clsid = '{' + $product["$($c.Key)_addin_clsid"] + '}'
    if (-not $c.ProgId -or $c.Clsid -eq '{}') { throw "product.toml has no $($c.Key)_addin_progid or $($c.Key)_addin_clsid" }
}

$view = if ($Platform -eq 'x86') { [Microsoft.Win32.RegistryView]::Registry32 } else { [Microsoft.Win32.RegistryView]::Registry64 }
$classesView = [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]::CurrentUser, $view)
$user = [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]::CurrentUser, [Microsoft.Win32.RegistryView]::Default)
$wpsLists = if ($App -eq 'Word') { 'Software\Kingsoft\Office\WPS' } else { 'Software\Kingsoft\Office\WPP' }

function Remove-ListValue([string] $list, [string] $name) {
    $key = $user.OpenSubKey("$wpsLists\$list", $true)
    if ($key) { $key.DeleteValue($name, $false); $key.Close() }
}

if ($Unregister) {
    foreach ($c in $classes) {
        $classesView.DeleteSubKeyTree("Software\Classes\CLSID\$($c.Clsid)", $false)
        $user.DeleteSubKeyTree("Software\Classes\$($c.ProgId)", $false)
        $user.DeleteSubKeyTree("Software\Microsoft\Office\$App\Addins\$($c.ProgId)", $false)
        Remove-ListValue 'AddinsWL' $c.ProgId
        Remove-ListValue 'AddinsBL' $c.ProgId
        Write-Output "Unregistered $($c.ProgId) ($Platform)."
    }
    return
}

$dll = Join-Path $root "target\windows\bin\$App\$Platform\$Configuration\net472\TexType.$App.dll"
if (-not (Test-Path $dll)) { throw "Not built: $dll" }
$assembly = [System.Reflection.AssemblyName]::GetAssemblyName($dll)
# mscoree takes the path as it is after file:///; an escaped URI (%20) fails to load.
$codeBase = 'file:///' + $dll

function Set-Values($key, [hashtable] $values) {
    foreach ($name in $values.Keys) { $key.SetValue($name, $values[$name]) }
}

foreach ($c in $classes) {
    $server = @{
        'Class' = $c.Class
        'Assembly' = $assembly.FullName
        'RuntimeVersion' = 'v4.0.30319'
        'CodeBase' = $codeBase
    }
    $class = $classesView.CreateSubKey("Software\Classes\CLSID\$($c.Clsid)")
    $class.SetValue('', 'TexType')
    $inproc = $class.CreateSubKey('InprocServer32')
    $inproc.SetValue('', 'mscoree.dll')
    $inproc.SetValue('ThreadingModel', 'Both')
    Set-Values $inproc $server
    $versioned = $inproc.CreateSubKey($assembly.Version.ToString())
    Set-Values $versioned $server
    $class.CreateSubKey('ProgId').SetValue('', $c.ProgId)
    # The category of .NET classes.
    [void] $class.CreateSubKey('Implemented Categories\{62C8FE65-4EBB-45E7-B440-6E39B2CDBF29}')

    $progIdKey = $user.CreateSubKey("Software\Classes\$($c.ProgId)")
    $progIdKey.SetValue('', $c.Class)
    $progIdKey.CreateSubKey('CLSID').SetValue('', $c.Clsid)

    $name = if ($c.Wps) { 'TexType (WPS)' } else { 'TexType' }
    $addin = $user.CreateSubKey("Software\Microsoft\Office\$App\Addins\$($c.ProgId)")
    $addin.SetValue('FriendlyName', $name)
    $addin.SetValue('Description', $name)
    $addin.SetValue('LoadBehavior', 3, [Microsoft.Win32.RegistryValueKind]::DWord)
    $addin.SetValue('CommandLineSafe', 0, [Microsoft.Win32.RegistryValueKind]::DWord)

    $into, $outOf = if ($c.Wps) { 'AddinsWL', 'AddinsBL' } else { 'AddinsBL', 'AddinsWL' }
    $user.CreateSubKey("$wpsLists\$into").SetValue($c.ProgId, '')
    Remove-ListValue $outOf $c.ProgId
    Write-Output "Registered $($c.ProgId) ($Platform): $dll"
}
