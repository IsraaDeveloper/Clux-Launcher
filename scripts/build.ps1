#requires -Version 5.1
# Membangun installer NSIS Clux Launcher (butuh runtime built-in sudah terpasang).
$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

$npm = 'npm.cmd'
$runtimes = Join-Path $repoRoot 'src-tauri\resources\runtimes'
foreach ($major in 8, 17, 21, 25) {
    if (-not (Test-Path (Join-Path $runtimes "$major\bin\java.exe"))) {
        Write-Host "Runtime Java $major belum ada. Menjalankan scripts/setup-runtimes.ps1 ..." -ForegroundColor Yellow
        & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'setup-runtimes.ps1')
        if ($LASTEXITCODE -ne 0) { throw 'setup-runtimes.ps1 gagal' }
        break
    }
}

if (-not (Test-Path (Join-Path $repoRoot 'node_modules'))) {
    Write-Host 'node_modules belum ada. Menjalankan npm install ...' -ForegroundColor Yellow
    & $npm install
    if ($LASTEXITCODE -ne 0) { throw 'npm install gagal' }
}

& $npm run tauri build
exit $LASTEXITCODE
