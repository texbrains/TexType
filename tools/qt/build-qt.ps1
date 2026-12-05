# Builds the Qt that TexType uses, from Qt's source archives: the one pinned version, as shared libraries (LGPL:
# the user can replace them), release only. Modules: qtbase (Core, Gui, Widgets), qtsvg, qttools (Linguist, lupdate,
# lrelease only) and qttranslations (Qt's own texts in Chinese). Changing the version or the configuration is a
# change of its own (docs/DECISIONS.md).
#
#   powershell -ExecutionPolicy Bypass -File tools\qt\build-qt.ps1 [-Root C:\TexTypeQt] [-Downloads <folder>]
#
# Result: <Root>\<version>\msvc2022_64 (bin, lib, plugins, translations). The build keeps paths short (Root on a
# drive's top level by default) because Qt's build trees are deep. Needs Visual Studio 2022 with C++ (its CMake and
# Ninja). ASCII only (Windows PowerShell 5.1 reads this file as the system code page).

param(
    [string]$Root = (Join-Path $env:SystemDrive 'TexTypeQt'),
    [string]$Downloads = ''
)

$ErrorActionPreference = 'Stop'

$Version = '6.12.1'
$Archives = [ordered]@{
    'qtbase'         = 'b6e3d1eeff882e75cd81b95bf73af33a1209e4f829bc3e3d4b15d938e39bf2af'
    'qtsvg'          = '384c9d4c237929be99baec19480cdf4f92554b0d489180659a1886d4ec1c1d83'
    'qttools'        = 'c6b088ce34da067ed26720c488bff3f9aa8083891663e92a4029c03eeac631f3'
    'qttranslations' = 'de90ad5524c10a05690d43824e325f8dcd5aedcec84196d68ee4a4912f95e5f3'
}
$Url = "https://download.qt.io/archive/qt/$($Version.Substring(0, $Version.LastIndexOf('.')))/$Version/submodules"

$top = Join-Path $Root $Version
$src = Join-Path $top 's'
$build = Join-Path $top 'b'
$prefix = Join-Path $top 'msvc2022_64'
if (-not $Downloads) { $Downloads = Join-Path $top 'downloads' }
New-Item -ItemType Directory -Force $src, $build, $Downloads | Out-Null

# The archives (zip: Windows' tar reads zip but not xz), checked against the pinned SHA-256.
foreach ($module in $Archives.Keys) {
    $name = "$module-everywhere-src-$Version.zip"
    $file = Join-Path $Downloads $name
    if (-not (Test-Path $file)) {
        Write-Host "download $name"
        & curl.exe -sSL --fail -o $file "$Url/$name"
        if ($LASTEXITCODE -ne 0) { throw "download of $name failed" }
    }
    $hash = (Get-FileHash -Algorithm SHA256 $file).Hash.ToLower()
    if ($hash -ne $Archives[$module]) { throw "$name has SHA-256 $hash, expected $($Archives[$module])" }
    $dir = Join-Path $src "$module-everywhere-src-$Version"
    if (-not (Test-Path $dir)) {
        Write-Host "unpack $name"
        & tar.exe -xf $file -C $src
        if ($LASTEXITCODE -ne 0) { throw "unpacking $name failed" }
    }
}

# Visual Studio 2022's x64 environment (compiler, CMake, Ninja).
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -version '[17.0,18.0)' -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1
if (-not $vs) { throw 'Visual Studio 2022 with the C++ tools is needed' }
$vcvars = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'

function Invoke-InVs([string]$command) {
    & cmd.exe /d /c "call `"$vcvars`" >nul && $command"
    if ($LASTEXITCODE -ne 0) { throw "failed: $command" }
}

function Build-Module([string]$module, [string]$configure) {
    $stamp = Join-Path $build "$module.done"
    if (Test-Path $stamp) { Write-Host "$module already built"; return }
    $dir = Join-Path $build $module
    New-Item -ItemType Directory -Force $dir | Out-Null
    Push-Location $dir
    try {
        Write-Host "configure $module"
        Invoke-InVs $configure
        Write-Host "build $module"
        Invoke-InVs 'cmake --build . --parallel'
        Invoke-InVs 'cmake --install .'
    } finally {
        Pop-Location
    }
    Set-Content -Path $stamp -Value (Get-Date -Format o)
}

$base = Join-Path $src "qtbase-everywhere-src-$Version"
Build-Module 'qtbase' ("`"$base\configure.bat`" -prefix `"$prefix`" -release -shared -opensource -confirm-license " +
    '-nomake examples -nomake tests -no-feature-sql')

$configureModule = Join-Path $prefix 'bin\qt-configure-module.bat'
Build-Module 'qtsvg' "`"$configureModule`" `"$(Join-Path $src "qtsvg-everywhere-src-$Version")`""
# Of the tools only the translation tools: Linguist, lupdate, lrelease.
Build-Module 'qttools' ("`"$configureModule`" `"$(Join-Path $src "qttools-everywhere-src-$Version")`" -- " +
    '-DFEATURE_assistant=OFF -DFEATURE_designer=OFF -DFEATURE_qdoc=OFF -DFEATURE_clang=OFF ' +
    '-DFEATURE_distancefieldgenerator=OFF -DFEATURE_pixeltool=OFF -DFEATURE_qtdiag=OFF -DFEATURE_qtplugininfo=OFF ' +
    '-DFEATURE_qdbus=OFF -DFEATURE_qev=OFF -DFEATURE_qtattributionsscanner=OFF')
Build-Module 'qttranslations' "`"$configureModule`" `"$(Join-Path $src "qttranslations-everywhere-src-$Version")`""

Write-Host "Qt $Version is in $prefix"
