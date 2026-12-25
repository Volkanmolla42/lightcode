$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

Write-Host "[1/3] Building lightcode (release)..." -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release failed"
}

$distDir = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $distDir | Out-Null

$portableDst = Join-Path $distDir "lightcode-portable.exe"
Copy-Item -Force (Join-Path $root "target\release\lightcode.exe") $portableDst
Write-Host "[2/3] Copied portable binary: $portableDst" -ForegroundColor Green

$isccCandidates = @(
    (Get-Command "ISCC.exe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) }

$iscc = $isccCandidates | Select-Object -First 1
if (-not $iscc) {
    throw "Inno Setup 6 (ISCC.exe) not found. Install via: winget install JRSoftware.InnoSetup"
}

Write-Host "[3/3] Building installer with Inno Setup..." -ForegroundColor Cyan
& $iscc (Join-Path $root "installer\lightcode.iss")
if ($LASTEXITCODE -ne 0) {
    throw "ISCC failed"
}

Write-Host "Done! Artifacts in $distDir" -ForegroundColor Green
Get-ChildItem $distDir | Select-Object Name, @{Name='SizeMB';Expression={[math]::Round($_.Length / 1MB, 2)}}
