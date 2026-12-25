# Clux Launcher

Minecraft: Java Edition launcher untuk Windows — dibangun dari nol dengan **Tauri 2**, **Rust**, dan **React**. Runtime Java 8, 17, 21, dan 25 dibundel di dalam aplikasi; seluruh daftar versi diambil langsung dari API Mojang.

> **Desain: "Editorial Ink"** — dark mode dengan tipografi editorial (Instrument Serif · Inter Tight · JetBrains Mono) dan satu aksen Vermillion `#F54927`.

## Status

| Fase | Isi | Status |
|---|---|---|
| 0 | Fondasi repo, Tauri + React, shell desain "Editorial Ink", runtime built-in (Java 8/17/21/25), status runtime | ✅ Selesai |
| 1 | Core Rust: manifest Mojang, resolver, downloader SHA-1, argumen launch, CLI headless → main menu 1.21.x | ⏳ Berikutnya |
| 2 | UI fungsional: katalog versi nyata, instance, unduh, Mainkan, log | ⬜ |
| 3 | Semua runtime & versi fokus (1.20.4, 1.21.11, 26.1.x, 26.4.1) | ⬜ |
| 4 | Polish & installer NSIS `0.1.0` | ⬜ |

Rencana lengkap ada di [`plan.md`](plan.md).

## Fitur saat ini (Fase 0)

- Jendela Tauri tanpa dekorasi dengan title bar kustom (drag, perkecil, perbesar, tutup).
- Onboarding profil offline (username 1–16 karakter) — untuk singleplayer. Akun Microsoft menyusul di fase terpisah.
- Halaman **Beranda**, **Versi** (pratinjau tata letak indeks), **Pengaturan** (ubah nama offline, daftar runtime built-in), dan **Tentang** (lisensi & komponen).
- Backend Rust `get_runtime_status` + `get_app_info`: mendeteksi runtime Java built-in beserta versi, rilis, dan lokasinya.

## Persyaratan Pengembangan

- Windows 10/11 64-bit
- [Node.js](https://nodejs.org/) 20+ (diuji dengan v24)
- [Rust](https://rustup.rs/) stable dengan toolchain `x86_64-pc-windows-msvc`
- Visual Studio Build Tools (VC++ x64) — diuji dengan VS 2022 Community
- WebView2 Runtime (sudah ada di Windows 10/11 modern)

> Di PowerShell yang memblokir `npm.ps1` (ExecutionPolicy), gunakan `npm.cmd` atau `cmd /c npm ...`.

## Menyiapkan Runtime Built-in

Runtime JRE **tidak di-commit** ke git (ukurannya ±550 MB setelah ekstrak). Setelah clone, jalankan sekali:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/setup-runtimes.ps1
```

Script akan:

1. Mengambil rilis terbaru dari GitHub (`adoptium/temurin{8,17,21,25}-binaries`).
2. Mengunduh JRE Windows x64 (`OpenJDK*U-jre_x64_windows_hotspot_*.zip`) ke `src-tauri/resources/.cache/`.
3. Memverifikasi **SHA-256** terhadap digest GitHub.
4. Mengekstrak ke `src-tauri/resources/runtimes/<major>/` dan menulis `runtime.json`.

| Java | Dipakai untuk versi Minecraft |
|---|---|
| 8 | ≤ 1.16.5 (legacy) |
| 17 | 1.17 – 1.20.4 |
| 21 | 1.20.5 – 1.21.11 |
| 25 | 26.x (termasuk 26.4.1) |

Opsi: `-Force` untuk pasang ulang, `-Majors 21,25` untuk sebagian saja.

## Menjalankan & Membangun

```powershell
npm.cmd install
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/setup-runtimes.ps1

# Mode pengembangan (Vite + Tauri)
npm.cmd run tauri dev

# Cek tipe & build frontend saja
npm.cmd run typecheck
npm.cmd run build

# Build installer NSIS
npm.cmd run tauri build
```

Atau pakai pembungkus: `scripts/dev.ps1` dan `scripts/build.ps1`.

Hasil installer NSIS ada di `src-tauri/target/release/bundle/nsis/`. Build Fase 0 dengan keempat runtime menghasilkan `Clux Launcher_0.1.0_x64-setup.exe` sekitar **114 MB** (x64, mode `currentUser`).

> Runtime JRE ikut dipaketkan ke installer. Tanpa menjalankan `scripts/setup-runtimes.ps1`, aplikasi tetap bisa dibangun tetapi keempat runtime akan tampil "Belum ada".

## Struktur Proyek

```
clux-experiment/
├─ src/                     # Frontend React + TypeScript + Vite
│  ├─ components/           # TitleBar, Rail, PageHeader
│  ├─ pages/                # Onboarding, Home, Versions, Settings, About
│  ├─ lib/                  # ipc.ts (invoke Tauri), types.ts
│  └─ styles/               # tokens.css, base.css, app.css
├─ src-tauri/               # Aplikasi Tauri 2 (Rust)
│  ├─ src/                  # lib.rs, main.rs, runtime.rs
│  ├─ capabilities/         # izin jendela & plugin
│  ├─ icons/                # ikon aplikasi (app-icon.svg → generated)
│  └─ resources/runtimes/   # JRE built-in (gitignored, diisi script)
├─ scripts/                 # setup-runtimes.ps1, dev.ps1, build.ps1
├─ plan.md                  # Rencana proyek lengkap
└─ LICENSE                  # GNU GPLv3
```

## Lokasi Data (runtime aplikasi)

```
%APPDATA%\CluxLauncher\
├─ meta\        # cache version_manifest_v2.json (Fase 1)
├─ versions\    # version JSON per versi (Fase 1)
├─ libraries\   # library Maven dari Mojang (Fase 1)
├─ assets\      # asset index & objek (Fase 1)
├─ natives\     # natives hasil ekstrak (Fase 1)
├─ instances\   # instance.json, game\, logs\ (Fase 1)
└─ logs\        # log aplikasi
```

## Lisensi & Catatan Hukum

- Kode proyek ini dilisensikan **GNU GPLv3** — lihat [`LICENSE`](LICENSE).
- **Tidak ada aset Minecraft** (client jar, assets, libraries, natives) yang dibundel atau di-commit. Semua diunduh saat runtime dari server Mojang atas permintaan pengguna.
- Runtime JRE berasal dari **Eclipse Temurin** (GPLv2 + Classpath Exception); lisensi tiap runtime ikut tersimpan di foldernya.
- Proyek ini tidak berafiliasi dengan Mojang atau Microsoft. Minecraft adalah merek dagang Mojang Synergies AB.
- Tidak ada kode dari PojavLauncher, Prism Launcher, MultiMC, HMCL, atau launcher lain yang digunakan.
