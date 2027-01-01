<#
.SYNOPSIS
    Runs the checks, then builds the Windows release client and copies it to Build_Amalgam\Amalgam.exe.

.DESCRIPTION
    Calls scripts/check.ps1 first. When it passes, runs `cargo build --release`
    for veloren-voxygen (binary `amalgam`), copies the exe to
    Build_Amalgam\Amalgam.exe, and prints the version, commit hash and size.

.PARAMETER TargetDir
    Shared cargo target directory. Defaults to the CARGO_TARGET_DIR environment
    variable, or <repo>\target when neither is set.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1
#>
param(
    [string]$TargetDir = ""
)

$ErrorActionPreference = "Stop"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

if (-not $TargetDir) {
    if ($env:CARGO_TARGET_DIR) { $TargetDir = $env:CARGO_TARGET_DIR }
    else { $TargetDir = Join-Path $repo "target" }
}
$TargetDir = [System.IO.Path]::GetFullPath($TargetDir)
$env:CARGO_TARGET_DIR = $TargetDir

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    # cargo is often not on the Windows PATH; rustup installs it here.
    $cargoDirs = @()
    if ($env:CARGO_HOME) { $cargoDirs += (Join-Path $env:CARGO_HOME "bin") }
    $cargoDirs += (Join-Path $env:USERPROFILE ".cargo\bin")
    foreach ($dir in $cargoDirs) {
        if (Test-Path -LiteralPath (Join-Path $dir "cargo.exe")) {
            $env:PATH = "$dir;$env:PATH"
            Write-Host "cargo was not in PATH. Added $dir for this run."
            break
        }
    }
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "FAIL cargo was not found in PATH. Install Rust or add cargo to PATH." -ForegroundColor Red
    exit 1
}

function Get-WorkspaceVersion {
    $lines = Get-Content -LiteralPath (Join-Path $repo "Cargo.toml")
    $inSection = $false
    foreach ($line in $lines) {
        if ($line -match '^\s*\[workspace\.package\]') { $inSection = $true; continue }
        if ($inSection -and $line -match '^\s*\[') { break }
        if ($inSection -and $line -match '^\s*version\s*=\s*"([^"]+)"') { return $Matches[1] }
    }
    return "unknown"
}

Write-Host "=== Step 1/3: check ===" -ForegroundColor Cyan
& (Join-Path $PSScriptRoot "check.ps1") -TargetDir $TargetDir
$checkCode = $LASTEXITCODE
if ($checkCode -ne 0) {
    Write-Host ""
    Write-Host "BUILD FAILED: check.ps1 failed with exit code $checkCode. No release build was made." -ForegroundColor Red
    exit $checkCode
}

Write-Host ""
Write-Host "=== Step 2/3: cargo build --release -p veloren-voxygen --bin amalgam ===" -ForegroundColor Cyan
Push-Location $repo
try {
    & cargo build --release -p veloren-voxygen --bin amalgam
    $buildCode = $LASTEXITCODE
}
finally {
    Pop-Location
}
if ($buildCode -ne 0) {
    Write-Host ""
    Write-Host "BUILD FAILED: cargo build exited with code $buildCode." -ForegroundColor Red
    exit $buildCode
}

$exe = Join-Path $TargetDir "release\amalgam.exe"
if (-not (Test-Path -LiteralPath $exe)) {
    Write-Host "BUILD FAILED: release exe not found at $exe" -ForegroundColor Red
    exit 1
}

Write-Host ""
Write-Host "=== Step 3/3: copy to Build_Amalgam\Amalgam.exe ===" -ForegroundColor Cyan
$outDir = Join-Path $repo "Build_Amalgam"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$outExe = Join-Path $outDir "Amalgam.exe"
Copy-Item -LiteralPath $exe -Destination $outExe -Force

$version = Get-WorkspaceVersion
$commit = "unknown"
Push-Location $repo
try {
    $commit = (& git rev-parse --short HEAD 2>$null)
    if ($LASTEXITCODE -ne 0 -or -not $commit) { $commit = "unknown" }
}
catch {
    $commit = "unknown"
}
finally {
    Pop-Location
}
$item = Get-Item -LiteralPath $outExe
$sizeMb = [math]::Round($item.Length / 1MB, 1)

Write-Host ""
Write-Host "BUILD PASSED" -ForegroundColor Green
Write-Host "  version: $version"
Write-Host "  commit:  $commit"
Write-Host "  size:    $sizeMb MiB ($($item.Length) bytes)"
Write-Host "  output:  $outExe"
exit 0
