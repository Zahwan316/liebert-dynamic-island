# AGENTS.md — Liebert Dynamic Island Collaboration Guide

Panduan kerja untuk manusia dan AI coding agent di repository **Liebert Dynamic Island**.

## 1. Project Overview & Scope
- **Tujuan:** Overlay Dynamic Island native Rust yang ringan dan non-intrusif di top-center layar untuk **Windows 10/11** dan **Linux (X11/Wayland)** (`edition = "2024"`).
- **Sumber Kebenaran Produk & Progres:**
  - `docs/PRD-LiebertDynamicIsland-MVP.md` — Cakupan MVP (P0 = System Notifications + Overlay + Interaksi + Tray/Config; P1/P2 di luar MVP). Jangan hapus atau timpa file PRD ini.
  - `docs/00 - Dashboard Proyek.md` — Ringkasan tujuan, navigasi vault Obsidian, dan milestones M1–M4.

## 2. Commands
```sh
cargo test                                 # Unit tests (config & state machine)
cargo clippy --all-targets -- -D warnings  # Lint wajib bersih sebelum selesai
cargo run -- --spike-notifications         # Uji akses listener notifikasi OS
cargo run -- --demo                        # Jalankan UI dengan notifikasi demo (1s delay)
cargo build --release                      # Binary release (lto = "thin", strip = true)
```

## 3. Module Boundaries
- `src/state.rs`: Pure OS-agnostic `NotificationItem`, state machine `IslandState` (`Idle` ↔ `Compact` ↔ `Expanded`), queue, deduplikasi ID, dan timer. Jangan masukkan tipe `windows`, `zbus`, atau `egui` ke sini.
- `src/platform/{mod,windows,linux}.rs`: Isolasi seluruh API spesifik OS (`windows 0.62` WinRT/Win32 dan `zbus 6.5` D-Bus) di balik facade `PlatformEvent` di `src/platform/mod.rs`.
- `src/ui/mod.rs`: Renderer pill transparan berbasis `eframe 0.37` (`logic` + `ui`, event-driven `request_repaint_after`).
- `src/tray.rs`: System tray (`tray-icon 0.27`) dan polling `MenuEvent`.
- `src/config.rs`: Persistensi `config.toml` lokal (`%APPDATA%` / `~/.config`) dengan fallback `Default` aman saat file hilang/rusak.

## 4. Engineering Standards & API Gotchas
- **Smallest Complete Change:** Hindari abstraksi berlebih, wrapper kosong, dependensi baru untuk hal kecil, Electron/WebView, telemetri, hak Administrator/root, atau log isi notifikasi persisten ke disk.
- **Target Performa MVP:** RAM idle `< 25 MB` (`< 50 MB` expanded), CPU idle `< 0.5%`, latency notifikasi `< 150 ms`, animasi `>= 60 FPS`.
- **Verifikasi Wajib:** Setiap perubahan kode Rust harus lolos `cargo test` dan `cargo clippy --all-targets -- -D warnings` setelah edit terakhir.
- **API Gotchas:**
  - `eframe 0.37`: Implementasi `eframe::App` memakai `fn ui(&mut self, ui: &mut egui::Ui, ...)` dan `fn logic(&mut self, ctx: &egui::Context, ...)` (bukan `update`), dengan `Renderer::Glow`.
  - `windows 0.62`: `IAsyncOperation` di-await secara sinkron di background thread dengan `.join()` (bukan `.get()`).
  - `zbus 6.5`: Menjalankan async D-Bus server via `zbus::block_on`; pada Linux `org.freedesktop.Notifications` hanya mengizinkan satu daemon aktif per session.
  - **Shortcut Aktif:** Wayland `wlr-layer-shell` belum didukung `winit`/`eframe` (`src/platform/linux.rs`). Kompromi sementara wajib diberi komentar `// shortcut: <the limit>, <when to upgrade>`.

## 5. Mandatory Obsidian Docs Sync (`/docs`)
Root vault Obsidian proyek berada di `/docs` (`.obsidian/` tetap di `.gitignore`). Setiap modifikasi kode atau konfigurasi **wajib** diikuti pembaruan sebelum selesai:
1. **`docs/04 - Changelog & Dev Log.md`:** Tambahkan entri terbaru di paling atas di bawah `## YYYY-MM-DD` menggunakan sub-heading `### Added` / `### Changed` / `### Fixed` / `### Removed`, cantumkan path file dalam inline code dan wikilink ke catatan terkait.
2. **`docs/02 - Daftar Tugas & Backlog.md` & `docs/00 - Dashboard Proyek.md`:** Ubah `- [ ]` menjadi `- [x]` untuk tugas atau milestone yang benar-benar selesai dan terverifikasi.
3. **`docs/01 - Arsitektur & Spesifikasi.md` & `docs/03 - Catatan Rapat & Keputusan.md`:** Perbarui bila struktur modul, skema data, atau keputusan teknis berubah.
4. **Konfirmasi Akhir:** Sebutkan daftar catatan `/docs` yang diperbarui di akhir respons.

## 6. Standing Release & Packaging Workflow (User Preference)
- Setiap perubahan selesai pada suatu request, **biasakan otomatis**:
  1. **Naikkan versi** (`X.Y.Z` → naikkan angka belakang `Z + 1`; jika `Z >= 10`, reset `Z = 0` dan naikkan angka tengah `Y += 1`; jika `Y >= 10`, reset `Y = 0` dan naikkan angka depan `X += 1`) pada `Cargo.toml`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, string versi internal (`src/platform/linux.rs`, `src/lyrics.rs`), dan `README.md` (plus `Cargo.lock` via Cargo).
  2. **Build AppImage Linux** (`./scripts/build-linux-release.sh` → `dist/*.AppImage` & `dist/*.tar.gz`), **bundel AUR** (`liebert-dynamic-island-aur-<version>.tar.gz`), serta **Windows Installer** (`installer/windows/installer.nsi` — bangun langsung bila `makensis`/Windows toolchain tersedia pada host, atau laporkan jujur bila host Linux tidak memiliki toolchain Windows/NSIS sementara workflow CI `.github/workflows/release.yml` menanganinya).
  3. **Sinkronkan `/docs` & `CHANGELOG.md`**, buat commit bersih, lalu **push ke `dev-main`** (`git push origin dev-main`).
  4. **Alur Rilis Fitur / Perbaikan Bug (`dev-main` → `main` → GitHub Releases):** Bila ada penambahan fitur dan/atau perbaikan bug dan seluruh verifikasi di `dev-main` sudah aman/lolos, **pindah ke branch `main`** (`git checkout main && git merge dev-main`), **generate/perbarui `CHANGELOG.md` & catatan rilis**, push `main` + tag `v<version>`, dan **upload seluruh berkas rilis ke GitHub Releases** (melalui GitHub REST API/CLI bila kredensial tersedia dan/atau trigger `.github/workflows/release.yml`).
  5. **Wajib Sertakan Release Notes pada GitHub Release:** Setiap GitHub Release **wajib** menyertakan Release Notes yang jelas dan terstruktur (ringkasan perubahan `Added`/`Changed`/`Fixed` yang diekstrak dari bagian versi terkait pada `CHANGELOG.md` beserta catatan instalasi/aset bila relevan), baik melalui `.github/workflows/release.yml` (`body_path`) maupun saat pembuatan/pembaruan rilis via API.

## 7. Standing RAM Budget Task (User Preference)
- **Setiap** request perubahan kode, jalankan juga task penurunan memori: target `< 10 MB` RAM untuk **overlay Dynamic Island** dan **jendela Settings**, di **Windows dan Linux**.
- Lakukan optimasi nyata (mis. mengurangi font/atlas, cache, alokasi per-frame, atau beban renderer), ukur RSS/Pss bila memungkinkan, dan laporkan hasilnya **jujur** — bila target belum tercapai, sebutkan pengukuran dan penghalangnya serta catat sebagai utang teknis di `/docs`. Jangan mengklaim `< 10 MB` tanpa pengukuran.

## 8. GitHub Release CI Error Gate (User Preference)
- **Wajib cek build GitHub Release sebelum memulai perintah baru:** Setiap kali menerima perintah/request baru dari pengguna, periksa terlebih dahulu status run terbaru `.github/workflows/release.yml` di GitHub Actions.
- **Perbaiki dulu jika gagal:** Bila build/workflow GitHub Release terakhir mengalami error (`conclusion == "failure"`), investigasi log job yang gagal, perbaiki error tersebut terlebih dahulu, rilis ulang perbaikannya hingga CI hijau (`§6`), **baru** lanjutkan mengerjakan perintah/permintaan dari pengguna.

## 9. Settings UI Convention — `NEW` Badge & Lifecycle (User Preference)
- **Setiap menambah settingan baru, wajib menambahkan badge `NEW` di sampingnya** pada `src/ui/settings.rs` menggunakan helper bersama (`setting_toggle_row_new`, `setting_row_new`, `setting_field_header_with_badge`, atau `paint_new_badge`), berbentuk pill borderless (`Stroke::NONE`) ber-kontras tinggi mengikuti `readable_accent`.
- **Matikan badge `NEW` pada update versi berikutnya:** Badge `NEW` hanya boleh aktif untuk opsi yang baru ditambahkan pada **rilis versi saat ini**. Saat berpindah ke update/versi berikutnya, hapus badge `NEW` dari opsi versi sebelumnya (ubah kembali ke `setting_toggle_row` / `setting_row` / `setting_field_header`) agar pengguna tidak bingung.
- **Hapus setting yang bertabrakan atau usang:** Bila fitur baru menggantikan atau bertabrakan dengan setting lama, hapus/bersihkan setting lama yang tidak berguna dari UI Settings.

## 10. Pre-Push & Pre-Release Test/Clippy Verification Gate (User Preference)
- **Wajib cek & verifikasi test sebelum push/release ke GitHub:** Sebelum melakukan `git push` atau membuat tag release (`v*`), **wajib** menjalankan `cargo test` dan `cargo clippy --all-targets -- -D warnings` hingga seluruh test dan lint lolos tanpa error/warning.
- **Audit lintas platform (`#[cfg(windows)]` & `#[cfg(target_os = "linux")]`):** Jika host tidak dapat melakukan cross-compile penuh untuk target OS lain, wajib mengaudit seluruh diff kode platform-spesifik (termasuk aturan clippy seperti `collapsible_if`, `dead_code`, serta kesesuaian signature API `windows 0.62` / `zbus 6.5`) sebelum push/release agar `runtest` di GitHub Actions CI tidak mengalami error.

## 11. Theme Style Parity — Native `box-shadow`, Border, Depth & `Poppins` (User Preference)
- **Render Nyata per Gaya di `SoftCanvas` / `src/ui/`:** Pada setiap rilis yang menyentuh tema atau UI, pastikan `box-shadow`, ketebalan/warna `border`, `radius`, `gap`, `padding`, dan `depth` (`L0–L4`) khusus masing-masing gaya dari `assets/theme/RULES.md` (termasuk soft drop shadow, hard offset `neo_brutalism`, dual shadow `neumorphism`, inner bevel `claymorphism`, ambient glow `anime`/`cyberpunk_2077`, sheen `glassmorphism`, dan zero-shadow `flat`) **benar-benar dirender secara nyata** di `SoftCanvas` / `src/ui/` pada **Windows dan Linux**.
- **Default Font & Tombol Fungsional:** Default font UI wajib **`Poppins`** (`assets/fonts/Poppins-*.ttf`), dan seluruh tombol/kontrol pada setiap tema wajib berfungsi sebagaimana mestinya di Windows dan Linux.
- **Integrasi Wajib ke Settings (`src/ui/settings.rs`):** Setiap tema dan setiap varian layout di dalam `assets/theme/*/*_layout_variant/` **wajib** didaftarkan dan dapat dipilih pengguna di tab **Settings** yang sesuai (beserta persistensi `config.toml`, sinkronisasi live Windows & Linux, dan badge `NEW` sesuai §9 pada rilis saat ditambahkan).

