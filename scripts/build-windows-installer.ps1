param(
    [string]$Version = "0.18.0",
    [string]$Nsis = "C:\Program Files (x86)\NSIS\makensis.exe"
)

$ErrorActionPreference = "Stop"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$outDir = Join-Path $repo "dist"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$outFile = Join-Path $outDir "Amalgam-The-Shattered-Realms-Setup-$Version.exe"

if (-not (Test-Path -LiteralPath $Nsis)) {
    throw "NSIS makensis not found at '$Nsis'. Install NSIS or pass -Nsis <path>."
}
$inputs = @(
    "target\release\veloren-voxygen.exe",
    "target\release\veloren-server-cli.exe",
    "assets\voxygen\background\bg_main.jpg",
    "assets\voxygen\logo.ico",
    "brand\installer\welcome.bmp",
    "brand\installer\header.bmp",
    "installer\Amalgam-Setup.nsi",
    "LICENSE"
)
foreach ($input in $inputs) {
    if (-not (Test-Path -LiteralPath (Join-Path $repo $input))) {
        throw "Missing installer input: $input"
    }
}

& $Nsis "/DROOT=$repo" "/DOUTFILE=$outFile" "/DVERSION=$Version" (Join-Path $repo "installer\Amalgam-Setup.nsi")
if ($LASTEXITCODE -ne 0) {
    throw "makensis failed with exit code $LASTEXITCODE"
}

$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $outFile).Hash.ToLowerInvariant()
$checksumFile = Join-Path $outDir "SHA256SUMS"
"$hash  $(Split-Path $outFile -Leaf)" | Set-Content -Encoding ascii -LiteralPath $checksumFile
$size = (Get-Item -LiteralPath $outFile).Length
"Built $outFile ($([math]::Round($size / 1MB, 1)) MiB)"
"SHA256 $hash"
