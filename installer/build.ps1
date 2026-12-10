[CmdletBinding()]
param(
    [string]$DxcDirectory = $env:M7WALL_DXC_DIR,
    [string]$InnoCompiler = $env:M7WALL_ISCC
)

$ErrorActionPreference = "Stop"

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$target = "x86_64-pc-windows-msvc"
$release = Join-Path $root "target\$target\release"
$dist = [System.IO.Path]::GetFullPath((Join-Path $root "dist"))
$stage = [System.IO.Path]::GetFullPath((Join-Path $dist "M7Wallpaper-Release"))
$script = Join-Path $PSScriptRoot "M7Wallpaper.iss"

if (-not $DxcDirectory) {
    $DxcDirectory = Join-Path $root "tools\dxc"
}

if (-not $InnoCompiler) {
    $foundCompiler = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
    if ($foundCompiler) {
        $InnoCompiler = $foundCompiler.Source
    }
}

if (-not (Test-Path -LiteralPath (Join-Path $DxcDirectory "dxc.exe") -PathType Leaf)) {
    throw "DXC was not found. Pass -DxcDirectory or set M7WALL_DXC_DIR to a folder containing dxc.exe."
}

if (-not (Test-Path -LiteralPath (Join-Path $DxcDirectory "dxcompiler.dll") -PathType Leaf)) {
    throw "dxcompiler.dll was not found in $DxcDirectory."
}

foreach ($notice in @("LICENCE-MIT.txt", "LICENSE-LLVM.txt", "LICENSE.TXT", "ThirdPartyNotices.txt")) {
    if (-not (Test-Path -LiteralPath (Join-Path $DxcDirectory $notice) -PathType Leaf)) {
        throw "DXC license file is missing: $notice"
    }
}

if (-not $InnoCompiler -or -not (Test-Path -LiteralPath $InnoCompiler -PathType Leaf)) {
    throw "ISCC.exe was not found. Pass -InnoCompiler or set M7WALL_ISCC."
}

foreach ($file in @((Join-Path $root "LICENSE"), (Join-Path $root "THIRD-PARTY-NOTICES.txt"))) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
        throw "Required release file is missing: $file"
    }
}

$distPrefix = $dist.TrimEnd([System.IO.Path]::DirectorySeparatorChar) + [System.IO.Path]::DirectorySeparatorChar
if (-not $stage.StartsWith($distPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
    throw "Refusing to prepare a release outside the dist folder: $stage"
}

& cargo build --workspace --release --locked --target $target
if ($LASTEXITCODE -ne 0) {
    throw "Cargo release build failed with exit code $LASTEXITCODE"
}

foreach ($exe in @("m7wall-daemon.exe", "m7wall-studio.exe")) {
    if (-not (Test-Path -LiteralPath (Join-Path $release $exe) -PathType Leaf)) {
        throw "Release executable is missing: $exe"
    }
}

if (Test-Path -LiteralPath $stage) {
    Get-ChildItem -LiteralPath $stage -Force | Remove-Item -Force -Recurse
} else {
    New-Item -ItemType Directory -Path $stage | Out-Null
}

New-Item -ItemType Directory -Force -Path (Join-Path $stage "tools\dxc") | Out-Null
Copy-Item -LiteralPath (Join-Path $release "m7wall-daemon.exe") -Destination $stage
Copy-Item -LiteralPath (Join-Path $release "m7wall-studio.exe") -Destination $stage
Copy-Item -Path (Join-Path $DxcDirectory "*") -Destination (Join-Path $stage "tools\dxc") -Recurse -Force
Copy-Item -LiteralPath (Join-Path $root "LICENSE") -Destination $stage
Copy-Item -LiteralPath (Join-Path $root "THIRD-PARTY-NOTICES.txt") -Destination $stage

& $InnoCompiler $script
if ($LASTEXITCODE -ne 0) {
    throw "Inno Setup compiler failed with exit code $LASTEXITCODE"
}

Get-Item (Join-Path $dist "M7Wallpaper-Setup.exe") |
    Select-Object FullName, Length, LastWriteTime
