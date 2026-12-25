#requires -Version 5.1
# Menjalankan Clux Launcher dalam mode pengembangan (Tauri dev).
$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

$npm = 'npm.cmd'
$runtimes = Join-Path $repoRoot 'src-tauri\resources\runtimes'
if (-not (Test-Path (Join-Path $runtimes '21\bin\java.exe'))) {
    Write-Host 'Runtime belum lengkap. Menjalankan scripts/setup-runtimes.ps1 ...' -ForegroundColor Yellow
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'setup-runtimes.ps1')
    if ($LASTEXITCODE -ne 0) { throw 'setup-runtimes.ps1 gagal' }
}

if (-not (Test-Path (Join-Path $repoRoot 'node_modules'))) {
    Write-Host 'node_modules belum ada. Menjalankan npm install ...' -ForegroundColor Yellow
    & $npm install
    if ($LASTEXITCODE -ne 0) { throw 'npm install gagal' }
}

& $npm run tauri dev
exit $LASTEXITCODE
