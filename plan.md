# Clux Launcher — Rencana Proyek (Windows · Tauri)

Minecraft: Java Edition launcher untuk **Windows**, dibangun dari nol dengan **Tauri 2**.
Dokumen ini menggantikan rencana-rencana sebelumnya. Fase 0 sudah dieksekusi; kode ada di repositori ini.

- **Nama aplikasi:** Clux Launcher
- **Package / identifier:** `com.israadev.cluxlauncher`
- **Target:** Windows 10/11 64-bit (x64)
- **Repo:** https://github.com/IsraaDeveloper/Clux-Launcher (branch `main`, lisensi GPLv3)
- **Status:** Fase 0 dan Fase 1 selesai — core Rust + CLI headless berhasil membuka Minecraft 1.21.11 sampai main menu; UI disederhanakan menjadi gelap minimalis; berikutnya Fase 2 ([Bagian 12](#12-keputusan-final))
- **Terakhir diperbarui:** 2026-12-25

---

## 1. Tujuan & Ruang Lingkup

1. Launcher Minecraft Java Edition untuk Windows yang mengambil **seluruh daftar versi langsung dari API Mojang** (version manifest v2).
2. Semua versi ditampilkan; **fokus dukungan: 1.20 sampai 26.4.x** (release + snapshot di rentang itu). Versi lebih lama berstatus legacy (Java 8 sudah tersedia built-in, jadi bisa diaktifkan di fase ekstra).
3. **Tauri 2** sebagai kerangka aplikasi: backend Rust + frontend web ringan, UI dark mode dengan desain tipografi minimalis yang unik.
4. **Auth offline dulu** (username bebas) untuk singleplayer. Antarmuka auth dibuat siap diperluas ke Microsoft login nanti, tanpa fitur online sekarang.
5. **Runtime Java built-in** (Java 8, 17, 21, 25) — tidak ada unduhan runtime saat aplikasi dipakai.
6. Kode 100% milik sendiri — tidak fork, tidak copy-paste dari Prism/MultiMC/HMCL/Pojav/launcher lain.

### Di luar lingkup (saat ini)

- Android/iOS/Linux/macOS.
- Microsoft/Xbox login, multiplayer online, Realms.
- Mod loader (Fabric/Forge/NeoForge) — kandidat fase ekstra.
- Auto-update aplikasi.

---

## 2. Prinsip & Lisensi

- **Repo memakai GPLv3** (sesuai `LICENSE` yang sudah ada di repo). Semua kode baru mengikuti lisensi tersebut; jangan hapus/ubah `LICENSE`.
- **Referensi** hanya spesifikasi publik: format version JSON & argumen launch, API Mojang, dokumentasi OpenJDK/Adoptium, dan pengamatan black-box launcher lain.
- **Komponen pihak ketiga** (semuanya upstream, bukan fork launcher):

| Komponen | Sumber | Lisensi | Peran |
|---|---|---|---|
| Tauri 2 | crates.io / npm | Apache-2.0 / MIT | Kerangka aplikasi desktop (backend Rust + WebView2) |
| React + TypeScript + Vite | npm | MIT | Frontend UI |
| Font display/body/mono | Google Fonts (OFL), dibundel lokal sebagai woff2 | SIL OFL 1.1 | Identitas tipografi |
| Eclipse Temurin JRE 8/17/21/25 | GitHub Releases Adoptium | GPLv2 + Classpath Exception | Runtime Minecraft, dibundel sebagai resource aplikasi |
| Library Rust (reqwest, tokio, serde, sha1, dll.) | crates.io | MIT/Apache-2.0 | HTTP, async, serialisasi, hashing |
| LWJGL + libraries Minecraft | Diunduh dari server Mojang saat runtime | BSD-3 dsb. | Natives Windows sudah termasuk |

- **Tidak ada aset Mojang yang dibundel** di repo/installer. Client jar, libraries, assets, natives diunduh saat runtime dari server Mojang atas permintaan pengguna.
- Tidak ada fitur pembajakan/bypass. Mode offline hanya untuk singleplayer; bermain di server online tetap butuh akun Microsoft asli (fase berikutnya).
- Halaman **About** mencantumkan lisensi aplikasi dan komponen pihak ketiga.

---

## 3. Temuan Mojang & Lingkungan (dicek 2026-12-25)

### 3.1 API Mojang

Endpoint: `https://piston-meta.mojang.com/mc/game/version_manifest_v2.json` — 936 versi. Rilis terbaru: **26.4.1**.

| Kelompok versi | Java | LWJGL | Windowing | Grafis | Catatan |
|---|---|---|---|---|---|
| ≤1.16.5 | 8 | LWJGL 2 (versi lama) | GLFW | OpenGL | Legacy, Java 8 tersedia built-in |
| 1.17 – 1.20.4 | 17 | 3.3.1 / 3.3.2 | GLFW | OpenGL | 1.17 meminta Java 16 → pakai Java 17 |
| 1.20.5 – 1.21.11 | 21 | 3.3.3 | GLFW | OpenGL | **Fokus utama, paling matang** |
| 26.1 – 26.1.2 | 25 | 3.4.1 | GLFW | OpenGL | |
| 26.2 | 25 | 3.4.1 | GLFW | OpenGL + Vulkan eksperimental | `lwjgl-vulkan` mulai ada |
| 26.3 | 25 | 3.4.3 | SDL3 | OpenGL (Vulkan eksperimental) | `lwjgl-sdl` |
| 26.4 – 26.4.1 | 25 | 3.4.3-mojang | SDL3 | **Vulkan default**, OpenGL fallback | `--graphicsBackend opengl\|vulkan\|default` |

Di Windows semua kebutuhan di atas **didukung native oleh Minecraft + driver**; tidak ada shim grafis/windowing yang perlu ditulis.

### 3.2 Mesin pengembangan

| Item | Hasil cek |
|---|---|
| OS | Windows 10 Home 19045, 64-bit, RAM 5,9 GB |
| Rust | `rustc`/`cargo` 1.100.0, toolchain default `stable-x86_64-pc-windows-msvc` |
| MSVC | Visual Studio 2022 Community + VC Tools x86/x64 terpasang |
| Node | v24.22.3; **`npm.ps1` diblokir ExecutionPolicy → pakai `npm.cmd`** |
| WebView2 | Terpasang (159.0.4402.78) |
| Git | `user.name=IsraaDeveloper`, remote `main` bisa diakses; push akan diuji di Fase 0 |
| JDK | Temurin 21 (`C:\Users\ISRAA\.jdks\temurin-21`) — tidak wajib untuk Tauri |
| Disk | D: ±82 GB kosong (proyek & `target` di D), C: ±20 GB (cache cargo/npm) |

### 3.3 Runtime JRE (Temurin, x64 Windows, dari GitHub Releases)

`api.adoptium.net` mengembalikan 403 dari jaringan ini, jadi rilis di-resolve lewat **GitHub API/Releases** (`adoptium/temurinXX-binaries`) yang terbukti bisa diakses.

| Java | Rilis terbaru | Zip | Perkiraan ekstrak |
|---|---|---|---|
| 8 | `jdk8u514-b01` | 38,3 MB | ±110 MB |
| 17 | `jdk-17.0.21.1+2` | 41,8 MB | ±120 MB |
| 21 | `jdk-21.0.13.1+2` | 46,8 MB | ±135 MB |
| 25 | `jdk-25.0.5.1+2` | 55,9 MB | ±160 MB |

Total resource runtime di installer: **±400–550 MB** (terkompresi di installer ±180–250 MB). Ini konsekuensi dari runtime built-in yang diminta; tidak ada unduhan runtime oleh pengguna.

---

## 4. Desain: gelap minimalis

Konsep: launcher yang tenang dan fungsional — latar near-black, teks warm off-white, satu aksen Vermillion, tipografi sebagai pembeda. Tidak ada dekorasi yang tidak punya fungsi. (Awalnya "Editorial Ink"; sejak redesain UI, seluruh efek dekoratif — gradien, glow, bayangan, tekstur grain/noise, nomor indeks, panah, dan kalimat pemasaran — dihapus.)

### 4.1 Prinsip

- **Fungsi dulu.** Setiap elemen harus memberi informasi atau aksi. Tidak ada hero pemasaran, slogan, penomoran, atau ornamen.
- **Satu aksen saja.** Dasar near-black + teks warm paper white + satu warna aksen; status siap memakai titik aksen, status kosong memakai titik bergaris.
- **Datar sepenuhnya.** Tanpa gradien, `box-shadow`, glow, blur, grain/noise, atau garis dekoratif.
- **Tipografi jelas.** Judul dan isi memakai Inter Tight; Instrument Serif hanya untuk wordmark; JetBrains Mono untuk metadata, path, dan perintah.
- **Motion seperlunya.** Transisi 120 ms untuk hover/fokus; menghormati `prefers-reduced-motion`.
- **Tetap mudah dipahami.** Label jelas berbahasa Indonesia, tombol utama selalu terlihat, status tidak pernah ambigu.

### 4.2 Design Tokens

| Token | Nilai | Keterangan |
|---|---|---|
| `--ink` | `#0B0B0C` | Latar utama |
| `--ink-2` | `#131315` | Permukaan sekunder (input, item nav aktif, panel) |
| `--ink-3` | `#1A1A1D` | Permukaan tersier |
| `--paper` | `#F2EFE6` | Teks utama (warm off-white) |
| `--paper-dim` | `rgba(242,239,230,.72)` | Teks isi sekunder |
| `--muted` | `#8C887E` | Teks sekunder/metadata |
| `--line` | `rgba(242,239,230,.10)` | Hairline pemisah |
| `--line-strong` | `rgba(242,239,230,.22)` | Border input, track scrollbar |
| `--accent` | `#F54927` | "Vermillion" — satu-satunya aksen (hover `#FF6A4A`, teks di atasnya `#140503`) |
| `--danger` | `#FF7A66` | Teks/status error (lebih terang dari aksen agar terbaca di atas `--ink`) |

- **Font (dibundel lokal, woff2, OFL):**
  - **Instrument Serif** — hanya wordmark `Clux` di rail dan panel onboarding.
  - **Inter Tight** — judul halaman (24 px), isi (13,5–14,5 px), tombol, input.
  - **JetBrains Mono** — label bagian, metadata runtime, nilai path, perintah CLI, status (10–12 px; uppercase + letter-spacing 0.08em untuk label kecil).
- **Bentuk:** sudut 0–2 px, border 1 px, tombol utama blok aksen datar; fokus keyboard berupa outline aksen 2 px.
- **Tekstur:** tidak ada. Latar polos `--ink`.

### 4.3 Elemen Utama

1. **Wordmark** `Clux` (serif) di rail kiri; klik kembali ke Beranda.
2. **Rail** berisi navigasi teks (`Beranda`, `Versi`, `Pengaturan`, `Tentang`), nama pemain offline, dan status runtime `n/4 runtime siap` dengan titik status.
3. **Header halaman** seragam: judul + satu kalimat deskripsi, dipisahkan hairline dari isi.
4. **Bagian** (`section`) dengan judul kecil, hairline, dan isi berupa daftar baris atau pasangan `dt/dd`; tanpa kartu bertumpuk.
5. **Daftar baris** (runtime, pemetaan versi, komponen): label di kiri, detail di tengah, status di kanan.
6. **Title bar kustom** tanpa dekorasi (drag region + kontrol minimalis), menyatu dengan latar.
7. **Command list** monospace dengan prompt `$` untuk perintah CLI di halaman Versi.

### 4.4 Peta Layar

| Layar | Isi |
|---|---|
| Pertama kali | Panel nama pemain offline (username 3–16 karakter) dan tombol "Lanjut" |
| Beranda | Ringkasan (profil, runtime, folder data, versi) + daftar runtime Java bawaan |
| Versi | Pemetaan versi → runtime + perintah CLI (katalog dan pemasangan lewat UI menyusul di Fase 2) |
| Pengaturan | Ubah nama offline, status runtime Java (versi, rilis, folder, atau alasan belum tersedia), lokasi data |
| Tentang | Deskripsi singkat, versi, identifier, lisensi, repositori, komponen pihak ketiga, catatan hukum |

Navigasi: rail kiri ramping berisi empat item teks tanpa nomor; status profil & runtime di bagian bawah. Jendela default 1180×760, minimum 980×640, resizable.

---

## 5. Arsitektur

```
clux-experiment/  (= repo Clux-Launcher)
├─ plan.md · README.md · LICENSE · .gitignore
├─ package.json · vite.config.ts · tsconfig.json · index.html
├─ src/                          # Frontend React + TypeScript (Vite)
│  ├─ app/                       # router/state, layout, title bar
│  ├─ pages/                     # onboarding, home, versions, instance, settings, about
│  ├─ components/                # komponen editorial (Rule, MonoLabel, VersionRow, ...)
│  ├─ styles/                    # tokens.css, base.css, fonts/ (woff2)
│  └─ lib/                       # ipc.ts (invoke/listen), types.ts, format.ts
├─ src-tauri/                    # Aplikasi Tauri 2 (Rust)
│  ├─ Cargo.toml · tauri.conf.json · build.rs
│  ├─ capabilities/ · icons/
│  ├─ resources/runtimes/        # JRE 8/17/21/25 (gitignored, diisi script)
│  └─ src/                       # main.rs, commands/, launch/, state.rs
├─ crates/
│  ├─ clux-core/                 # library Rust murni: manifest, rules, resolver, downloader, args, instance, settings
│  └─ clux-cli/                  # CLI headless untuk tes cepat (install / launch / runtime)
├─ scripts/
│  ├─ setup-runtimes.ps1         # unduh + verifikasi + ekstrak JRE ke resources (gitignored)
│  └─ dev.ps1 / build.ps1        # pembungkus npm.cmd + tauri
└─ docs/                         # catatan teknis, screenshot
```

### 5.1 Pembagian tanggung jawab

- **`crates/clux-core` (Rust murni, tanpa Tauri):**
  - Klien manifest + cache, parser version JSON (`serde`), rule evaluator (`os.name=windows`, `os.arch=x86_64`, versi OS dari `GetVersionEx`/registry), resolver library/asset/natives.
  - Downloader async (`reqwest` + `tokio`) dengan konkurensi terbatas, progress callback, verifikasi SHA1 (Mojang).
  - Builder argumen JVM + game untuk Windows, penggantian placeholder, sanitasi flag.
  - Model `Instance`, `Settings`, `RuntimeMajor`, path; pemetaan versi → major Java (`javaVersion.majorVersion` → 8/17/21/25 dengan aturan fallback).
  - Trait `AccountProvider` dengan implementasi `OfflineAccount` (username → UUID deterministik) sebagai pintu masuk auth nanti.
- **`src-tauri` (glue):**
  - Tauri commands: `get_settings`, `save_settings`, `fetch_versions`, `create_instance`, `list_instances`, `update_instance`, `delete_instance`, `launch_instance`, `stop_instance`, `cancel_downloads`, `get_runtime_status`, `read_log`, `open_path`.
  - Event ke frontend: `download-progress`, `install-stage`, `game-log`, `game-exit`, `instance-changed`.
  - `launch/`: spawn `resources/runtimes/<major>/bin/java.exe` (atau path ekstrak di dev), flag `CREATE_NO_WINDOW`, working dir = `game/`, reader stdout/stderr → event + file log, kill process tree via `taskkill /PID <pid> /T /F` saat Stop.
  - Path runtime: dev → `src-tauri/resources/runtimes`; release → `resource_dir()` Tauri. Dicek saat startup dan dikirim ke UI.
  - Plugin minimal: `tauri-plugin-opener` (buka folder), `tauri-plugin-dialog` (pilih folder game di fase berikut), `tauri-plugin-window-state` (opsional).
- **Frontend:** React + TypeScript + Vite. Tanpa UI kit berat; styling memakai CSS Modules + design tokens (tidak wajib Tailwind). State ringan (Zustand atau Context). Semua I/O lewat `invoke`/`listen`; tidak ada HTTP langsung dari WebView.

### 5.2 Alur Launch

1. **Manifest** → ambil `version_manifest_v2.json`, cache di `%APPDATA%\CluxLauncher\meta\`; UI menampilkan semua versi + badge dukungan.
2. **Version JSON** → unduh, simpan `versions/<id>/<id>.json`.
3. **Resolusi library** → evaluasi `rules` dengan `os.name=windows`, `os.arch=x86_64`, versi OS; ambil artifact utama + `natives-windows` x64 (buang natives arsitektur lain).
4. **Download** → client jar, libraries, asset index, assets; paralel terbatas, progress, resume/lewati file valid (SHA1), cache lintas instance.
5. **Natives** → ekstrak jar `natives-windows` ke `natives/<hash>/`.
6. **Runtime** → major dari `javaVersion` (8/17/21/25); pastikan `runtimes/<major>/bin/java.exe` ada (built-in).
7. **Args** →
   - JVM: `arguments.jvm` + `default-user-jvm` (rule Windows, versi OS ≥ 10.0.17134 → ZGC), placeholder `natives_directory`, `classpath`, `launcher_name=Clux Launcher`, `launcher_version`; tambah `-Xmx`/`-Xms` dari setting.
   - Game: `arguments.game` + placeholder akun offline (`auth_player_name`, `auth_uuid`, `auth_access_token=""`, `clientid`, `auth_xuid`), `version_name`, `game_directory`, `assets_root`, `assets_index_name`, `version_type`, resolusi; untuk 26.2+ tambah `--graphicsBackend` bila user memilih.
8. **Spawn** proses terpisah; stdout/stderr dialirkan ke UI dan `instances/<id>/logs/<timestamp>.log`; status bermain/keluar dikirim lewat event.
9. **Selesai/crash** → exit code + ringkasan exception (`FATAL`/stack trace) + tombol salin/buka log.

---

## 6. Runtime Build-in

- **Lokasi sumber di repo (tidak di-commit):** `src-tauri/resources/runtimes/{8,17,21,25}/` berisi hasil ekstrak Temurin JRE (x64 Windows).
- **Pengisian:** `scripts/setup-runtimes.ps1` — resolve rilis terbaru lewat GitHub API (`adoptium/temurinXX-binaries`), unduh zip, verifikasi SHA-256, ekstrak, tulis `runtime.json` (versi, hash, sumber, lisensi). `.gitignore` mengecualikan `src-tauri/resources/runtimes/` dan file zip. Clone baru cukup menjalankan script ini sekali sebelum build.
- **Pemetaan versi → Java:**

| `javaVersion` / rentang | Runtime dipakai |
|---|---|
| ≤1.16.5 (JSON: 8) | Java 8 |
| 1.17 – 1.20.4 (JSON: 16/17) | Java 17 |
| 1.20.5 – 1.21.11 (JSON: 21) | Java 21 |
| 26.x (JSON: 25) | Java 25 |

- **Tauri bundle:** `bundle.resources` menyertakan `resources/runtimes/**` sehingga ikut masuk installer. Target bundle: **NSIS** (`npm run tauri build`), opsional MSI (butuh WiX).
- **Lisensi:** `LICENSE`/`NOTICE` tiap JRE ikut di folder runtime dan ditampilkan di halaman Tentang.

---

## 7. Data & Lokasi File

```
%APPDATA%\CluxLauncher\             (root default; bisa diubah di Pengaturan)
├─ config.json                      # setting global (RAM default, resolusi, renderer, akun offline, dll.)
├─ meta\version_manifest_v2.json
├─ versions\<id>\<id>.json
├─ libraries\<maven-path>
├─ assets\indexes\<id>.json
├─ assets\objects\<2-digit-prefix>\<sha1>
├─ natives\<hash>\
├─ instances\<instance-id>\
│  ├─ instance.json                 # versi, nama, RAM, resolusi, renderer, argumen tambahan
│  ├─ game\                         # working directory Minecraft (saves, options.txt, mods, ...)
│  └─ logs\                         # log tiap launch
└─ logs\launcher.log                # log aplikasi (frontend error, backend)
```

---

## 8. Fase & Milestone (setiap selesai fitur → commit & push ke `main`)

Repo saat ini hanya berisi `LICENSE`; Fase 0 dimulai dengan clone ke folder kerja. Konvensi commit: Conventional Commits (`feat:`, `fix:`, `chore:`, `docs:`, `style:`), satu push setiap satu item fitur selesai. **Tidak pernah commit** `node_modules/`, `target/`, `dist/`, `src-tauri/resources/runtimes/`, file zip/JRE, token, atau log.

### Fase 0 — Fondasi repo, Tauri, desain dasar, runtime built-in
- [x] Clone repo ke folder kerja; `.gitignore`; `plan.md` + `README.md`.
- [x] Scaffold Tauri 2 + React + TypeScript + Vite (manual/`create-tauri-app`), identifier `com.israadev.cluxlauncher`, nama jendela "Clux Launcher".
- [x] Design tokens, font woff2 lokal (Instrument Serif, Inter Tight, JetBrains Mono), shell UI: rail navigasi + title bar kustom + halaman kosong.
- [x] `scripts/setup-runtimes.ps1` → unduh & ekstrak JRE 8/17/21/25 ke `resources/runtimes/`.
- [x] Command `get_runtime_status` + tampilan status runtime di UI.
- [x] `npm.cmd run tauri dev` membuka jendela Clux Launcher.
- **Selesai bila:** aplikasi tampil dengan shell desain baru & keempat runtime terdeteksi. Push.

### Fase 1 — Core Rust + peluncuran vanilla headless
- [x] `crates/clux-core`: manifest + cache, parser version JSON, rule evaluator Windows, resolver, downloader SHA1 dengan progress, builder argumen, instance/settings store, pemetaan runtime.
- [x] Unit test `clux-core` dengan fixture version JSON (1.20.4, 1.21.4, 1.21.11, 26.4.1) di `crates/clux-core/tests/fixtures/` — 36 test lulus.
- [x] `crates/clux-cli`: `clux versions`, `clux install <id>`, `clux launch <id> --offline <nama>`.
- [x] Redesain UI ke gelap minimalis (hapus gradien, glow, grain, ornamen, dan konten pemasaran).
- **Selesai bila:** `clux launch 1.21.x --offline Clux` membuka Minecraft sampai **main menu** dari terminal. ✅ Diverifikasi dengan 1.21.11 (Java 21): unduh 4.655 file (525,9 MB), pemakaian ulang 100% pada jalankan ulang, jendela "Minecraft 1.21.11" sampai main menu, keluar bersih (exit 0). Push.

### Fase 2 — UI utama yang fungsional
- [ ] Onboarding username offline; Beranda; halaman Versi (API Mojang, cari, filter, badge dukungan, buat instance); halaman Instance.
- [ ] Alur unduh dengan drawer progress + event `download-progress`; tombol **Mainkan**; status bermain; stop; log live + log viewer; ringkasan crash.
- [ ] Pengaturan (RAM, resolusi, lokasi data), Tentang + lisensi.
- **Selesai bila:** dari UI: buat instance 1.21.x → unduh → Mainkan → masuk world baru → keluar → lihat log. Push.

### Fase 3 — Semua runtime & versi fokus (termasuk 26.4.x)
- [ ] Verifikasi 1.20.4 (Java 17), 1.21.11 (Java 21), 26.1.x (Java 25, GLFW), 26.4.1 (Java 25, SDL3; Vulkan default + fallback `--graphicsBackend opengl`).
- [ ] Selector renderer di Pengaturan/Instance untuk 26.2+.
- [ ] Penanganan quirk version JSON per kelompok (flag JVM baru, `default-user-jvm`, path natives).
- [ ] (Opsional cepat) uji satu versi legacy 1.8.9/1.12.2 dengan Java 8 built-in → tandai status dukungan di UI.
- **Selesai bila:** keempat perwakilan versi fokus masuk main menu dan world baru dari aplikasi. Push.

### Fase 4 — Polish & rilis
- [ ] Penyempurnaan tipografi/motion/empty states/aksesibilitas (fokus keyboard, kontras, reduced-motion).
- [ ] Ikon aplikasi, splash/loading, versi `0.1.0`.
- [ ] Build installer NSIS (`npm.cmd run tauri build`) + cek instalasi di folder bersih.
- [ ] README final (setup, cara build, screenshot), halaman lisensi lengkap.
- **Selesai bila:** installer terpasang dan menjalankan Minecraft tanpa JDK/Gradle/Node di sistem. Push + tag `v0.1.0`.

### Fase 5 — Ekstra (opsional, menunggu arahan)
- [ ] Microsoft login (device code flow) + penyimpanan token aman.
- [ ] Fabric, lalu Forge/NeoForge.
- [ ] Dukungan penuh versi ≤1.19, quick play, import folder `.minecraft`.

---

## 9. Risiko & Mitigasi

| Risiko | Dampak | Mitigasi |
|---|---|---|
| Installer besar (±180–250 MB) karena 4 JRE built-in | Sedang | Diterima sesuai permintaan; runtime dikompresi installer; JRE tidak masuk git |
| `tauri build` pertama mengunduh banyak crate + tooling NSIS | Sedang | Wajar; dilakukan sekali; target & cache di D: |
| Build Tauri butuh `link.exe` MSVC | Rendah | VS 2022 Community + VC Tools sudah terpasang; `cargo check` diuji di Fase 0 |
| PowerShell memblokir `npm.ps1` | Rendah | Selalu pakai `npm.cmd` atau `cmd /c npm ...` di script |
| RAM mesin 5,9 GB saat dev + main MC | Sedang | Tutup aplikasi lain saat tes; `-Xmx1G`–`2G`; hindari build bersamaan dengan main |
| 4 JRE menambah waktu build/copy | Rendah | Resource di bind/copy saat bundling; dev memakai path lokal |
| Custom title bar di Windows (drag, snap, maximize) | Rendah | Pakai `data-tauri-drag-region` + fallback ke dekorasi bawaan bila bermasalah |
| Flag JVM 26.x (ZGC, CompactObjectHeaders) bermasalah | Rendah–sedang | Sanitasi flag adaptif + fallback G1; bisa override lewat argumen tambahan |
| Driver Vulkan 26.4 bermasalah di PC tertentu | Sedang | Selector `--graphicsBackend` (default/opengl/vulkan) |
| Push ke GitHub butuh kredensial | Rendah | Git sudah login; diuji di Fase 0; kalau gagal, minta bantuan autentikasi |
| Perubahan format Mojang | Rendah | Parser toleran, cache, pesan error jelas, log mentah |
| Sengketa lisensi | Sedang | Kode asli, tanpa aset Mojang, lisensi pihak ketiga dicatat |

---

## 10. Definisi Versi `0.1.0`

- Installer Windows x64 terpasang dan membuka Clux Launcher dengan desain "Editorial Ink".
- Semua versi dari API Mojang tampil; 1.20–26.4.x bisa diunduh dan dimainkan (offline, singleplayer) memakai runtime built-in.
- Pengaturan dasar, log, dan penanganan crash berfungsi.

---

## 11. Catatan Perubahan dari Rencana Sebelumnya

- Target Android dibatalkan; fokus Windows.
- Stack berubah dari Kotlin/Compose Desktop → **Tauri 2 (Rust + React/TypeScript)**; struktur modul disesuaikan menjadi `crates/clux-core`, `crates/clux-cli`, `src-tauri`, `src`.
- Nama & package: **Clux Launcher** / `com.israadev.cluxlauncher`; folder data `%APPDATA%\CluxLauncher`.
- Runtime JRE berubah dari on-demand → **built-in** (Java 8, 17, 21, 25).
- Auth Microsoft ditunda; untuk saat ini **offline saja**.
- Desain visual ditetapkan: see [Bagian 4](#4-desain-editorial-ink).

---

## 12. Keputusan Final (dijawab 2026-12-25)

| # | Topik | Keputusan |
|---|---|---|
| 1 | Runtime built-in | **Java 8, 17, 21, 25** (konfirmasi: "15" adalah salah ketik dari 25) |
| 2 | Frontend | **React + TypeScript + Vite**, styling CSS tokens sendiri, tanpa UI kit berat |
| 3 | Desain | Konsep **"Editorial Ink"** disetujui; aksen **Vermillion `#F54927`**; font Instrument Serif + Inter Tight + JetBrains Mono |
| 4 | Alur Git | Commit & **push langsung ke `main`** setiap satu fitur selesai; commit Conventional Commits |
| 5 | Installer | Cukup **NSIS** (`Clux Launcher_0.1.0_x64-setup.exe`); tanpa MSI |

Tidak ada pertanyaan terbuka. Begitu ada aba-aba "mulai", eksekusi dimulai dari **Fase 0** di [Bagian 8](#8-fase--milestone-setiap-selesai-fitur--commit--push-ke-main).
