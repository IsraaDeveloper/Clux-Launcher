# Clux Launcher

Minecraft: Java Edition launcher untuk Windows — dibangun dari nol dengan **Tauri 2**, **Rust**, dan **React**. Runtime Java 8, 17, 21, dan 25 dibundel di dalam aplikasi; seluruh daftar versi diambil langsung dari API Mojang.

> **Desain** — gelap dan tenang: latar near-black, teks warm off-white, satu aksen Vermillion `#F54927`, tipografi Instrument Serif · Inter Tight · JetBrains Mono. Tanpa gradien, glow, bayangan, atau tekstur dekoratif.

## Status

| Fase | Isi | Status |
|---|---|---|
| 0 | Fondasi repo, Tauri + React, shell UI, runtime built-in (Java 8/17/21/25), status runtime | ✅ Selesai |
| 1 | Core Rust: manifest Mojang, resolver, downloader SHA-1, argumen launch, CLI headless → main menu 1.21.x | ✅ Selesai |
| 2 | UI fungsional: katalog versi nyata, instance, unduh, Mainkan, stop, log, ringkasan crash, pengaturan | ✅ Selesai |
| 3 | Semua runtime & versi fokus (1.20.4, 1.21.11, 26.1.2, 26.4.1) + legacy 1.12.2 | ✅ Selesai |
| 4 | Polish & installer NSIS `0.1.0` | ⬜ Berikutnya |

Rencana lengkap ada di [`plan.md`](plan.md).

## Fitur saat ini

- Jendela Tauri tanpa dekorasi dengan title bar kustom (drag, perkecil, perbesar, tutup).
- Onboarding profil offline (username 3–16 karakter) untuk singleplayer. Akun Microsoft menyusul di fase terpisah.
- **Beranda** — daftar instance (status siap/berjalan/mengunduh, terakhir dimainkan), Mainkan atau Hentikan langsung, dan pintasan ke katalog.
- **Versi** — katalog nyata dari manifest resmi Mojang (936 versi saat ini), pencarian, filter Semua/Release/Snapshot/Didukung/Terpasang, badge dukungan + Java, dan tombol Buat instance.
- **Instance** — nama versi besar, status dukungan, Mainkan (unduh otomatis bila perlu lalu jalankan), Unduh saja, Batalkan, Hentikan; pengaturan per-instance (RAM maksimum, resolusi, renderer `--graphicsBackend` untuk 26.2+, argumen JVM tambahan); tab log Peluncuran/latest.log; hapus instance dengan konfirmasi; buka folder game.
- **Drawer unduhan** — progres file/byte per tahap (metadata, client & library, natives, aset), bisa dibatalkan, selesai/gagal/dibatalkan.
- **Log live & crash** — output Minecraft tampil langsung di halaman Instance, ringkasan crash (kode keluar + baris error terakhir) dengan tombol salin ringkasan.
- **Pengaturan** — nama offline, RAM minimum/maksimum global, resolusi bawaan, status runtime built-in + lokasi data (buka folder), serta **Tentang** (lisensi & komponen).
- Backend Tauri: 18 command (`get_runtime_status`, `get_app_info`, `get_settings`, `save_settings`, `fetch_versions`, `install_version`, `cancel_install`, `list_instances`, `get_instance`, `get_running_games`, `create_instance`, `update_instance`, `delete_instance`, `open_instance_folder`, `open_data_folder`, `get_instance_logs`, `launch_instance`, `stop_instance`) dan event `install-stage`, `install-progress`, `install-finished`, `game-started`, `game-log`, `game-exit`, `instances-changed`.
- **Mesin peluncuran Rust** (`crates/clux-core`): manifest & cache, rule evaluator Windows (termasuk aturan legacy `disallow`), resolusi library + natives x64, unduhan paralel dengan verifikasi SHA-1 dan pemakaian ulang file valid, ekstraksi natives, aset, argumen JVM/game, akun offline, peluncuran proses, hook progres/tahap/pembatalan.
- **Kompatibilitas versi fokus** — 1.20.4 (Java 17), 1.21.x (Java 21), 26.1.x (Java 25, GLFW) dan 26.2–26.4.x (Java 25, SDL3, Vulkan default + fallback OpenGL) sudah diverifikasi masuk dunia baru; layout natives 26.4+ (`natives/<hash>/java`, `jna`, `lwjgl`, `netty`) diturunkan otomatis dari argumen JVM manifes. Versi legacy seperti 1.12.2 berjalan dengan Java 8 built-in dan ditandai "Lama" di katalog.
- **CLI headless** (`crates/clux-cli`): daftar versi, pasang versi, dan jalankan Minecraft langsung dari terminal.

### Cara pakai singkat

1. Isi nama pemain offline saat pertama dibuka.
2. Buka **Versi**, cari versi (mis. `1.21.11`), klik **Buat instance**.
3. Di halaman Instance klik **Mainkan** — file game diunduh dengan progres di pojok kanan bawah, lalu Minecraft terbuka. Atau klik **Unduh saja** untuk memasang tanpa menjalankan.
4. Setelah bermain, klik **Hentikan** (atau tutup jendela Minecraft). Log dan ringkasan keluar tampil di halaman Instance.
5. Di **Pengaturan** atur RAM/resolusi bawaan serta nama profil; pengaturan khusus instance (termasuk renderer OpenGL/Vulkan untuk 26.2+) ada di halaman Instance.

## CLI Headless

```powershell
# dari root repo (butuh Rust MSVC + runtime built-in dari scripts/setup-runtimes.ps1)
cargo run --manifest-path crates\Cargo.toml -p clux-cli -- versions --kind release --limit 10
cargo run --manifest-path crates\Cargo.toml -p clux-cli -- versions --search 1.21

cargo run --manifest-path crates\Cargo.toml -p clux-cli -- install 1.21.11
cargo run --manifest-path crates\Cargo.toml -p clux-cli -- launch 1.21.11 --offline Clux
```

Atau pakai binary hasil build: `crates\target\debug\clux.exe` (atau `crates\target\release\clux.exe` setelah `cargo build --release --manifest-path crates\Cargo.toml`).

| Perintah | Keterangan |
|---|---|
| `clux versions [--kind release\|snapshot\|old_beta\|old_alpha\|all] [--search <teks>] [--limit <n>]` | Daftar versi dari manifest resmi Mojang |
| `clux install <versi>` | Unduh version JSON, client jar, libraries, natives, logging config, dan aset ke folder data |
| `clux launch <versi> --offline <nama> [opsi]` | Pasang bila perlu lalu jalankan Minecraft; log dialirkan ke terminal |

Opsi `launch`:

- `--instance <nama>` — folder instance di `instances\<nama>\` (default: id versi, mis. `1.21.11`).
- `--memory <MB>` / `--min-memory <MB>` — batas heap maksimum/minimum (default 2048 / 512).
- `--width <px>` / `--height <px>` — ukuran jendela kustom (harus berpasangan; tanpa ini memakai ukuran bawaan manifest, 854 × 480).
- `--detach` — lepas proses latar dan langsung kembali ke terminal.
- `--dry-run` — pastikan terpasang lalu cetak perintah Java tanpa menjalankannya.
- `-- <argumen game>` — argumen tambahan untuk Minecraft.

Opsi global (sebelum subperintah atau di mana saja): `--data-dir <path>` dan `--runtimes-dir <path>`; keduanya juga bisa lewat env `CLUX_DATA_DIR` / `CLUX_RUNTIMES_DIR`.

Perilaku penting:

- File yang SHA-1-nya cocok dipakai ulang; unduhan diverifikasi SHA-1 dan file rusak diunduh ulang.
- Natives `natives-windows` (x64) diekstrak ke `natives\<sha1-16>\` dengan penanda `.clux-natives`; jar natives tidak masuk classpath.
- Akun offline: UUID deterministik (v3) dari nama pemain, `access_token="0"`, `user_type="legacy"`.
- Java dipilih otomatis dari `javaVersion.majorVersion` manifest (8/17/21/25) memakai runtime built-in.
- Server Mojang menolak token offline (401) untuk profil/Realms; ini normal dan tidak menghalangi main menu maupun singleplayer.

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
| 8 | ≤ 1.16.5 (legacy; 1.12.2 terverifikasi) |
| 17 | 1.17 – 1.20.4 |
| 21 | 1.20.5 – 1.21.11 |
| 25 | 26.x (termasuk 26.1.2, 26.4.1) |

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

# Test & build mesin peluncur Rust
cargo test --manifest-path crates\Cargo.toml
cargo build --manifest-path crates\Cargo.toml

# Build installer NSIS
npm.cmd run tauri build
```

Atau pakai pembungkus: `scripts/dev.ps1` dan `scripts/build.ps1`.

Hasil installer NSIS ada di `src-tauri/target/release/bundle/nsis/`. Build dengan keempat runtime menghasilkan `Clux Launcher_0.1.0_x64-setup.exe` sekitar **114 MB** (x64, mode `currentUser`).

> Runtime JRE ikut dipaketkan ke installer. Tanpa menjalankan `scripts/setup-runtimes.ps1`, aplikasi tetap bisa dibangun tetapi keempat runtime akan tampil "Belum ada".

> CLI mencari runtime di `--runtimes-dir`, lalu env `CLUX_RUNTIMES_DIR`, lalu `resources/runtimes` atau `runtimes` relatif terhadap binary, lalu `src-tauri/resources/runtimes` di root repo / direktori kerja. Menjalankan dari root repo langsung bekerja tanpa konfigurasi tambahan.

## Struktur Proyek

```
clux-experiment/
├─ src/                     # Frontend React + TypeScript + Vite
│  ├─ components/           # TitleBar, Rail, PageHeader, DownloadDrawer
│  ├─ pages/                # Onboarding, Home, Versions, Instance, Settings, About
│  ├─ lib/                  # ipc.ts (invoke + event Tauri), types.ts, format.ts
│  └─ styles/               # tokens.css, base.css, app.css
├─ src-tauri/               # Aplikasi Tauri 2 (Rust)
│  ├─ src/                  # lib.rs, main.rs, runtime.rs, state.rs, catalog.rs, game.rs, commands.rs
│  ├─ capabilities/         # izin jendela & plugin
│  ├─ icons/                # ikon aplikasi (app-icon.svg → generated)
│  └─ resources/runtimes/   # JRE built-in (gitignored, diisi script)
├─ crates/                  # Workspace Rust mesin peluncur
│  ├─ clux-core/            # library: manifest, rules, resolver, download, args, runtime, install, launch
│  ├─ clux-core/tests/      # unit test + fixture version JSON Mojang (1.20.4, 1.21.4, 1.21.11, 26.1.2, 26.4.1)
│  └─ clux-cli/             # CLI: clux versions | install | launch
├─ scripts/                 # setup-runtimes.ps1, dev.ps1, build.ps1
├─ plan.md                  # Rencana proyek lengkap
└─ LICENSE                  # GNU GPLv3
```

## Lokasi Data (runtime aplikasi)

```
%APPDATA%\CluxLauncher\
├─ meta\        # cache version_manifest_v2.json
├─ versions\    # version JSON + client jar per versi
├─ libraries\   # library Maven dari Mojang
├─ assets\      # asset index, objek, logging config
├─ natives\     # natives hasil ekstrak (<sha1-16>\)
├─ instances\   # <instance>\instance.json (pengaturan instance), game\ (dunia, latest.log), logs\launch.log
└─ logs\        # log aplikasi
```

## Lisensi & Catatan Hukum

- Kode proyek ini dilisensikan **GNU GPLv3** — lihat [`LICENSE`](LICENSE).
- **Tidak ada aset Minecraft** (client jar, assets, libraries, natives) yang dibundel atau di-commit. Semua diunduh saat runtime dari server Mojang atas permintaan pengguna.
- Runtime JRE berasal dari **Eclipse Temurin** (GPLv2 + Classpath Exception); lisensi tiap runtime ikut tersimpan di foldernya.
- Proyek ini tidak berafiliasi dengan Mojang atau Microsoft. Minecraft adalah merek dagang Mojang Synergies AB.
- Tidak ada kode dari PojavLauncher, Prism Launcher, MultiMC, HMCL, atau launcher lain yang digunakan.
