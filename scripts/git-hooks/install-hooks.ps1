<#
.SYNOPSIS
    Installs the Amalgam git pre-push hook into the shared git hooks folder.

.DESCRIPTION
    Copies scripts/git-hooks/pre-push into <git-common-dir>\hooks\pre-push.
    The hook is shared by the main worktree and every linked worktree.
    An existing pre-push hook is backed up to pre-push.bak first.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/git-hooks/install-hooks.ps1
#>
$ErrorActionPreference = "Stop"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$source = Join-Path $PSScriptRoot "pre-push"

if (-not (Test-Path -LiteralPath $source)) {
    Write-Host "INSTALL FAILED: $source not found." -ForegroundColor Red
    exit 1
}

Push-Location $repo
try {
    $commonDir = (& git rev-parse --git-common-dir 2>$null)
    if ($LASTEXITCODE -ne 0 -or -not $commonDir) {
        Write-Host "INSTALL FAILED: $repo is not a git repository." -ForegroundColor Red
        exit 1
    }
}
finally {
    Pop-Location
}
if (-not [System.IO.Path]::IsPathRooted($commonDir)) {
    $commonDir = Join-Path $repo $commonDir
}
$commonDir = [System.IO.Path]::GetFullPath($commonDir)
$hooksDir = Join-Path $commonDir "hooks"
New-Item -ItemType Directory -Force -Path $hooksDir | Out-Null
$target = Join-Path $hooksDir "pre-push"

if (Test-Path -LiteralPath $target) {
    $existing = Get-Content -LiteralPath $target -Raw
    $new = Get-Content -LiteralPath $source -Raw
    if ($existing -eq $new) {
        Write-Host "Pre-push hook already installed: $target"
        exit 0
    }
    Copy-Item -LiteralPath $target -Destination "$target.bak" -Force
    Write-Host "Backed up old hook to $target.bak"
}

# Write with LF line endings: git for Windows runs hooks with sh, which needs LF.
$hookText = (Get-Content -LiteralPath $source -Raw) -replace "`r`n", "`n"
[System.IO.File]::WriteAllText($target, $hookText, (New-Object System.Text.UTF8Encoding($false)))
Write-Host "Installed pre-push hook: $target"
Write-Host "It runs scripts/check.ps1 on git push and refuses the push on failure."
exit 0
