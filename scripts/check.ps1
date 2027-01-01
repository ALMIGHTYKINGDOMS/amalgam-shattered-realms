<#
.SYNOPSIS
    Checks that the Amalgam client, server and common crates compile and pass their tests.

.DESCRIPTION
    Runs `cargo check --all-targets` for veloren-common, veloren-server and
    veloren-voxygen, then the test suite (`cargo test`) for each crate.
    Prints one PASS/FAIL line per crate with the error count and exits with a
    non-zero code when anything fails.

.PARAMETER TargetDir
    Shared cargo target directory. Defaults to the CARGO_TARGET_DIR environment
    variable, or <repo>\target when neither is set.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check.ps1
#>
param(
    [string]$TargetDir = ""
)

$ErrorActionPreference = "Continue"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$crates = @("veloren-common", "veloren-server", "veloren-voxygen")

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

Write-Host "Amalgam check"
Write-Host "  repo:       $repo"
Write-Host "  target dir: $TargetDir"
Write-Host ""

function Invoke-Cargo {
    # Runs cargo, prints every line live, and returns the exit code and error lines.
    param([string[]]$CargoArgs)
    $lines = New-Object System.Collections.Generic.List[string]
    # cmd.exe merges stdout and stderr into plain text lines. Without it,
    # Windows PowerShell turns every stderr line into an ErrorRecord and prints
    # an extra "System.Management.Automation.RemoteException" line.
    $cmdLine = "cargo " + ($CargoArgs -join " ") + " 2>&1"
    Push-Location $repo
    try {
        & cmd.exe /d /s /c $cmdLine | ForEach-Object {
            $line = "$_"
            $lines.Add($line)
            Write-Host $line
        }
        $code = $LASTEXITCODE
    }
    finally {
        Pop-Location
    }
    # Count each error line once. Skip cargo's own summary lines ("error: could
    # not compile ...") so the count matches the real compile errors.
    $errorLines = @{}
    foreach ($line in $lines) {
        if ($line -match '^error(\[|:)' -and $line -notmatch '^error: (could not compile|aborting due to|build failed)') {
            $errorLines[$line] = $true
        }
    }
    return [pscustomobject]@{ ExitCode = $code; Errors = $errorLines.Count }
}

$results = @()
$failed = $false

foreach ($crate in $crates) {
    Write-Host "=== $crate : cargo check --all-targets ===" -ForegroundColor Cyan
    $check = Invoke-Cargo -CargoArgs @("check", "-p", $crate, "--all-targets")
    $checkOk = ($check.ExitCode -eq 0)
    if (-not $checkOk) {
        $failed = $true
        # Error lines can be missing when cargo fails before compiling (bad manifest, lock, missing deps).
        if ($check.Errors -eq 0) { $check.Errors = 1 }
    }
    $results += [pscustomobject]@{
        Crate  = $crate
        Stage  = "check"
        Ok     = $checkOk
        Count  = $check.Errors
        Unit   = "errors"
        Detail = ""
    }

    if ($checkOk) {
        Write-Host ""
        Write-Host "=== $crate : cargo test ===" -ForegroundColor Cyan
        $test = Invoke-Cargo -CargoArgs @("test", "-p", $crate)
        $testOk = ($test.ExitCode -eq 0)
        $failedCount = $test.Errors
        if (-not $testOk -and $failedCount -eq 0) { $failedCount = 1 }
        if (-not $testOk) { $failed = $true }
        $results += [pscustomobject]@{
            Crate  = $crate
            Stage  = "tests"
            Ok     = $testOk
            Count  = $failedCount
            Unit   = "failures"
            Detail = ""
        }
    }
    else {
        $results += [pscustomobject]@{
            Crate  = $crate
            Stage  = "tests"
            Ok     = $false
            Count  = 0
            Unit   = "failures"
            Detail = "skipped (check failed)"
        }
    }
    Write-Host ""
}

Write-Host "=== Summary ===" -ForegroundColor Cyan
foreach ($crate in $crates) {
    $checkRow = $results | Where-Object { $_.Crate -eq $crate -and $_.Stage -eq "check" }
    $testRow  = $results | Where-Object { $_.Crate -eq $crate -and $_.Stage -eq "tests" }
    $ok = ($checkRow.Ok -and $testRow.Ok)
    $verdict = "FAIL"
    if ($ok) { $verdict = "PASS" }
    $color = "Red"
    if ($ok) { $color = "Green" }
    $testText = "$($testRow.Count) $($testRow.Unit)"
    if ($testRow.Detail) { $testText = $testRow.Detail }
    $line = "[$verdict] $crate  check: $($checkRow.Count) $($checkRow.Unit)  tests: $testText"
    Write-Host $line -ForegroundColor $color
}

if ($failed) {
    Write-Host ""
    Write-Host "CHECK FAILED" -ForegroundColor Red
    exit 1
}
Write-Host ""
Write-Host "CHECK PASSED" -ForegroundColor Green
exit 0
