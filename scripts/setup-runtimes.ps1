#requires -Version 5.1
<#
.SYNOPSIS
    Mengunduh Eclipse Temurin JRE (Windows x64) untuk runtime built-in Clux Launcher.

.DESCRIPTION
    Untuk setiap major Java (default: 8, 17, 21, 25):
      1. Mencari rilis terbaru lewat GitHub API (adoptium/temurinXX-binaries).
      2. Mengunduh asset zip JRE x64 Windows (di-cache di src-tauri/resources/.cache).
      3. Memverifikasi SHA-256 terhadap digest dari GitHub.
      4. Mengekstrak ke src-tauri/resources/runtimes/<major>/ dan menulis runtime.json.

    Folder runtime tidak di-commit ke git (lihat .gitignore). Jalankan script ini sekali
    setelah clone, sebelum `npm run tauri dev` / `npm run tauri build`.

.PARAMETER Majors
    Daftar major Java yang dipasang. Default: 8, 17, 21, 25.

.PARAMETER Force
    Pasang ulang walaupun runtime sudah ada.

.PARAMETER Dest
    Folder tujuan. Default: src-tauri/resources/runtimes.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts/setup-runtimes.ps1
#>
[CmdletBinding()]
param(
    [int[]]$Majors = @(8, 17, 21, 25),
    [switch]$Force,
    [string]$Dest
)

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$repoRoot = Split-Path -Parent $PSScriptRoot
if (-not $Dest) {
    $Dest = Join-Path $repoRoot 'src-tauri\resources\runtimes'
}
$cacheDir = Join-Path $repoRoot 'src-tauri\resources\.cache'
New-Item -ItemType Directory -Force -Path $Dest, $cacheDir | Out-Null

$repoByMajor = @{
    8  = 'temurin8-binaries'
    17 = 'temurin17-binaries'
    21 = 'temurin21-binaries'
    25 = 'temurin25-binaries'
}
$headers = @{
    'User-Agent' = 'Clux-Launcher-Setup'
    'Accept'     = 'application/vnd.github+json'
}

function Get-Sha256 {
    param([string]$Path)
    (Get-FileHash -Algorithm SHA256 -Path $Path).Hash.ToLowerInvariant()
}

function Expand-Zip {
    param([string]$ZipPath, [string]$TargetDir)
    if (Test-Path $TargetDir) { Remove-Item -Recurse -Force $TargetDir }
    New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
    $tar = Get-Command tar.exe -ErrorAction SilentlyContinue
    if ($tar) {
        & tar.exe -xf $ZipPath -C $TargetDir
        if ($LASTEXITCODE -ne 0) { throw "tar.exe gagal mengekstrak $ZipPath" }
    }
    else {
        Expand-Archive -Path $ZipPath -DestinationPath $TargetDir -Force
    }
}

foreach ($major in $Majors) {
    if (-not $repoByMajor.ContainsKey($major)) {
        throw "Major Java $major tidak didukung oleh script ini. Pilihan: $($repoByMajor.Keys -join ', ')"
    }

    $target = Join-Path $Dest "$major"
    $metaPath = Join-Path $target 'runtime.json'
    $javaExePath = Join-Path $target 'bin\java.exe'

    if ((Test-Path $javaExePath) -and (Test-Path $metaPath) -and -not $Force) {
        Write-Host "[$major] sudah terpasang - lewati (pakai -Force untuk pasang ulang)" -ForegroundColor DarkGray
        continue
    }

    $repo = $repoByMajor[$major]
    Write-Host "[$major] mengambil info rilis terbaru dari $repo ..."
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/adoptium/$repo/releases/latest" -Headers $headers -TimeoutSec 60

    $asset = $release.assets |
        Where-Object { $_.name -match '^OpenJDK.*-jre_x64_windows_hotspot_.*\.zip$' } |
        Select-Object -First 1
    if (-not $asset) {
        throw "Asset JRE Windows x64 tidak ditemukan pada rilis $($release.tag_name)"
    }

    $zipPath = Join-Path $cacheDir $asset.name
    $needDownload = $true
    if (Test-Path $zipPath) {
        $existingSha = Get-Sha256 $zipPath
        if ($asset.digest -and ($asset.digest -eq "sha256:$existingSha")) {
            $needDownload = $false
        }
        elseif (-not $asset.digest -and ((Get-Item $zipPath).Length -eq $asset.size)) {
            $needDownload = $false
        }
    }

    if ($needDownload) {
        Write-Host ("[$major] mengunduh {0} ({1:N1} MB) ..." -f $asset.name, ($asset.size / 1MB))
        & curl.exe -L --fail --retry 3 --retry-delay 2 -sS -o $zipPath $asset.browser_download_url
        if ($LASTEXITCODE -ne 0) {
            if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
            throw "Gagal mengunduh $($asset.name)"
        }
    }
    else {
        Write-Host "[$major] memakai cache $($asset.name)"
    }

    $sha = Get-Sha256 $zipPath
    if ($asset.digest) {
        $expected = ($asset.digest -replace '^sha256:', '').ToLowerInvariant()
        if ($sha -ne $expected) {
            Remove-Item -Force $zipPath
            throw "SHA-256 tidak cocok untuk $($asset.name). Unduhan dihapus; jalankan ulang script."
        }
        Write-Host "[$major] SHA-256 terverifikasi" -ForegroundColor DarkGray
    }
    else {
        Write-Warning "[$major] GitHub tidak menyediakan digest untuk asset ini; checksum hanya dicatat."
    }

    $extractDir = Join-Path $cacheDir "extract-$major"
    Write-Host "[$major] mengekstrak ..."
    Expand-Zip -ZipPath $zipPath -TargetDir $extractDir

    $javaExe = Get-ChildItem -Path $extractDir -Recurse -Filter 'java.exe' -File |
        Where-Object { $_.Directory.Name -eq 'bin' } |
        Select-Object -First 1
    if (-not $javaExe) { throw "java.exe tidak ditemukan setelah ekstrak $($asset.name)" }
    $sourceRoot = $javaExe.Directory.Parent.FullName

    if (Test-Path $target) { Remove-Item -Recurse -Force $target }
    New-Item -ItemType Directory -Force -Path $target | Out-Null
    Get-ChildItem -Path $sourceRoot -Force | ForEach-Object {
        Move-Item -Path $_.FullName -Destination $target -Force
    }
    Remove-Item -Recurse -Force $extractDir -ErrorAction SilentlyContinue

    $javaVersion = $null
    $releaseFile = Join-Path $target 'release'
    if (Test-Path $releaseFile) {
        $match = Select-String -Path $releaseFile -Pattern '^JAVA_VERSION="?([^"]+)"?' | Select-Object -First 1
        if ($match) { $javaVersion = $match.Matches[0].Groups[1].Value }
    }

    $meta = [ordered]@{
        major       = $major
        vendor      = 'Eclipse Temurin'
        release     = $release.tag_name
        javaVersion = $javaVersion
        asset       = $asset.name
        sourceUrl   = $asset.browser_download_url
        sha256      = $sha
        license     = 'GPLv2 with Classpath Exception'
        installedAt = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    }
    # Write without BOM so Rust/JSON parsers read it cleanly.
    $json = $meta | ConvertTo-Json
    [System.IO.File]::WriteAllText($metaPath, $json, (New-Object System.Text.UTF8Encoding($false)))

    Write-Host ("[$major] siap: Java {0} ({1})" -f $javaVersion, $release.tag_name) -ForegroundColor Green
}

Write-Host ''
Write-Host "Runtime tersimpan di: $Dest" -ForegroundColor Cyan
