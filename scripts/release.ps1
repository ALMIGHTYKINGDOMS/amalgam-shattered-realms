<#
.SYNOPSIS
    Cuts an Amalgam release: bumps the workspace version, writes a dated changelog entry and runs the build.

.DESCRIPTION
    1. Bumps [workspace.package] version in Cargo.toml by 0.0.1 (patch).
    2. Writes a dated entry to docs/amalgam/CHANGELOG.md.
    3. Runs scripts/build.ps1 (check, release build, copy to Build_Amalgam\Amalgam.exe).
    4. Prints the paths for upload.
    The script does not commit or push. Review the diff, then commit and push yourself.

.PARAMETER TargetDir
    Shared cargo target directory. Defaults to the CARGO_TARGET_DIR environment
    variable, or <repo>\target when neither is set.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/release.ps1
#>
param(
    [string]$TargetDir = ""
)

$ErrorActionPreference = "Stop"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Read-Text([string]$Path) {
    return ([System.IO.File]::ReadAllText($Path))
}
function Write-Text([string]$Path, [string]$Text) {
    [System.IO.File]::WriteAllText($Path, $Text, $utf8NoBom)
}

# --- 1. Bump the workspace version ---
$cargoToml = Join-Path $repo "Cargo.toml"
$raw = Read-Text $cargoToml
$marker = [regex]::Match($raw, '(?m)^[ \t]*\[workspace\.package\][^\n]*\n')
if (-not $marker.Success) {
    Write-Host "RELEASE FAILED: [workspace.package] not found in $cargoToml" -ForegroundColor Red
    exit 1
}
$headLen = $marker.Index + $marker.Length
$rest = $raw.Substring($headLen)
$nextSection = [regex]::Match($rest, '(?m)^[ \t]*\[')
$versionMatch = [regex]::Match($rest, '(?m)^(?<pre>[ \t]*version[ \t]*=[ \t]*")(?<maj>\d+)\.(?<min>\d+)\.(?<pat>\d+)(?<post>")')
if (-not $versionMatch.Success -or ($nextSection.Success -and $nextSection.Index -lt $versionMatch.Index)) {
    Write-Host "RELEASE FAILED: no version line in [workspace.package] in $cargoToml" -ForegroundColor Red
    exit 1
}
$old = "$($versionMatch.Groups['maj'].Value).$($versionMatch.Groups['min'].Value).$($versionMatch.Groups['pat'].Value)"
$new = "$($versionMatch.Groups['maj'].Value).$($versionMatch.Groups['min'].Value).$([int]$versionMatch.Groups['pat'].Value + 1)"
$rest = $rest.Substring(0, $versionMatch.Index) + $versionMatch.Groups['pre'].Value + $new + $versionMatch.Groups['post'].Value + $rest.Substring($versionMatch.Index + $versionMatch.Length)
Write-Text $cargoToml ($raw.Substring(0, $headLen) + $rest)
Write-Host "Version bumped: $old -> $new (Cargo.toml [workspace.package])"

# --- 2. Dated changelog entry ---
$date = Get-Date -Format "yyyy-MM-dd"
$changelog = Join-Path $repo "docs\amalgam\CHANGELOG.md"
$changelogDir = Split-Path -Parent $changelog
New-Item -ItemType Directory -Force -Path $changelogDir | Out-Null
$entry = @"
## [$new] - $date

- Release build.
"@ -replace "`r`n", "`n"

if (Test-Path -LiteralPath $changelog) {
    $existing = ((Read-Text $changelog) -replace "`r`n", "`n")
    $idx = $existing.IndexOf("`n## ")
    if ($idx -lt 0 -and $existing.StartsWith("## ")) { $idx = -1 }
    if ($idx -ge 0) {
        $text = $existing.Substring(0, $idx + 1) + $entry + "`n`n" + $existing.Substring($idx + 1)
    }
    else {
        $text = $existing.TrimEnd() + "`n`n" + $entry
    }
}
else {
    $text = "# Amalgam changelog`n`nDated release entries, newest first. Written by scripts/release.ps1.`n`n" + $entry
}
Write-Text $changelog $text
Write-Host "Changelog updated: $changelog"

# --- 3. Build ---
Write-Host ""
if ($TargetDir) {
    & (Join-Path $PSScriptRoot "build.ps1") -TargetDir $TargetDir
}
else {
    & (Join-Path $PSScriptRoot "build.ps1")
}
$buildCode = $LASTEXITCODE
if ($buildCode -ne 0) {
    Write-Host ""
    Write-Host "RELEASE FAILED: build.ps1 failed with exit code $buildCode." -ForegroundColor Red
    Write-Host "The version bump and changelog entry were kept so you can fix the build and rerun build.ps1."
    exit $buildCode
}

# --- 4. Upload paths ---
Write-Host ""
Write-Host "RELEASE PASSED" -ForegroundColor Green
Write-Host "  version:   $new"
Write-Host "  date:      $date"
Write-Host "  upload:    $(Join-Path $repo 'Build_Amalgam\Amalgam.exe')"
Write-Host "  changelog: $changelog"
Write-Host "  manifest:  $cargoToml"
Write-Host "Nothing was committed or pushed. Check the diff, commit, and push."
exit 0
