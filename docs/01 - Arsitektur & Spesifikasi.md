---
type: spec
status: active
project: "[[00 - Dashboard Proyek]]"
tags:
  - project
  - architecture
---

# 01 - Arsitektur & Spesifikasi

Referensi spesifikasi produk: [[PRD-LiebertDynamicIsland-MVP]].

## Tech Stack (Aktual)
- **Bahasa:** Rust (`edition = "2024"`, `rustc 1.98.1` Linux / `rustc 1.99.1` Windows)
- **UI / Renderer:** `egui` CPU rasterizer pure-Rust (`src/ui/soft_render.rs` `SoftCanvas` ke buffer premultiplied BGRA) untuk overlay utama Wayland (`wl_shm`) & Windows (`UpdateLayeredWindow`), ditambah `eframe 0.37` (`Renderer::Glow`, fitur `x11` & `wayland`) khusus untuk jendela `--settings` on-demand dan fallback X11 — lihat [[03 - Catatan Rapat & Keputusan]] (ADR-018)
- **Windows Bridge:** `windows 0.62` — overlay utama `src/platform/windows_overlay.rs` (`UpdateLayeredWindow` + DIB section 32-bit BGRA, `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`, event-driven `GetMessageW` + `WM_APP` wake + `SetTimer`, tanpa GPU ICD); fallback `eframe` di `src/platform/windows.rs` (`apply_no_activate_hook`, `WM_NCCALCSIZE`, DWM attributes, `set_overlay_click_through`), `Win32_UI_Shell` `SHQueryUserNotificationState` + `spawn_fullscreen_watcher` `250 ms` dengan `classify_fullscreen_rects`, WinRT `UserNotificationListener` (+ polling `500 ms`), `Media_Control` (SMTC), `Storage_Streams` (Album Cover), dan autostart per-user lewat HKCU `...\CurrentVersion\Run` (`RegCreateKeyW`/`RegSetValueExW`/`RegDeleteValueW`, tanpa Administrator)
- **Linux Bridge:** `zbus 6.5` (D-Bus `org.freedesktop.Notifications` & MPRIS2 `org.mpris.MediaPlayer2.*` dengan seleksi pemutar aktif, `Properties.Get("Position")` + `SetPosition` + tracking drift `evaluate_mpris_sync`, dan proxy reuse `CacheProperties::No`), `futures-util 0.3` untuk `MessageStream` pada **fallback monitor pasif** (`org.freedesktop.DBus.Monitoring.BecomeMonitor` menyedot `Notify`/`CloseNotification` bila nama notifikasi dipegang daemon lain), autostart XDG `~/.config/autostart/liebert-dynamic-island.desktop` dengan `Exec` sadar `APPIMAGE`, Hyprland UNIX IPC socket (`.socket.sock` untuk `hl.layer_rule`/`eval`/fullscreen/cursor tracking), serta native Wayland `smithay-client-toolkit 0.19` (fitur `calloop` + `xkbcommon` untuk `KeyboardHandler` Left/Right) + `calloop 0.13` + `wl_shm` (`SlotPool`) di `src/platform/wayland_layer.rs` (dengan pemulihan otomatis `LayerSurface` saat compositor menutup surface); fallback `daemon.rs` + `eframe` untuk X11/non-layer-shell. Metrik System berasal dari `/proc` dan sysfs via `src/sysmon.rs` + `src/battery.rs` (tanpa crate baru); kapasitas disk mengagregasi **seluruh mount nyata** dari `df -P -k` (melewati filesystem pseudo) agar `/home`/`/var` ikut terhitung, bukan hanya root `/`.
- **System Tray, Config & Integrations:** `tray-icon 0.27` (fitur `ksni` murni D-Bus StatusNotifierItem tanpa dependensi GTK di Linux), `serde` + `serde_json` + `toml 1.2`, `directories 6.0`, `ureq 3.5` (LRCLIB, Google Translate `dt=t`, Google Calendar `.ics`, GitHub Releases API `updater.rs`, & fetch HTTP `mpris:artUrl`), `kakasi 0.1` + `any_ascii 0.3` (romanisasi offline multi-aksara), `image 0.25` (`png`, `jpeg`, `webp`, `bmp`, `gif` untuk cover `file://`/`data:image/...;base64`/`http(s)` & ekstraksi warna dominan), `chrono 0.4` + `chrono-tz 0.10`, serta pemutar chime `assets/new-notification.mp3` (Win32 `mciSendStringW` / fallback player CLI Linux) di `src/sound.rs`.

## Struktur Folder Kode
```text
liebert-dynamic-island/
├── Cargo.toml
├── CHANGELOG.md                 # Catatan rilis kronologis (juga di-embed ke tab About Settings sebagai Changelogs)
├── LICENSE.md                   # Lisensi GPL-3.0-or-later
├── AGENTS.md                    # Panduan kolaborasi & aturan repo
├── .github/workflows/
│   └── release.yml              # GitHub Actions: AppImage + tar.gz, zip + NSIS installer, bundel AUR
├── assets/                      # .desktop, ikon maskot 256x256 (PNG/ICO), sumber JPEG, & new-notification.mp3 terbundel
├── docs/                        # Dokumentasi Obsidian & PRD
├── installer/windows/
│   └── installer.nsi            # Installer NSIS Windows (per-user, Start Menu, ikon ICO & uninstaller)
├── packaging/aur/
│   ├── PKGBUILD                 # Paket AUR: build dari tag v0.2.9 via cargo --locked
│   └── .SRCINFO                 # Metadata AUR dengan tag v0.2.9
├── scripts/
│   ├── build-appimage.sh        # Packaging AppImage Linux (x86_64)
│   └── build-linux-release.sh   # Build binary + AppImage + tar.gz Linux
└── src/
    ├── main.rs                  # Entry point, CLI flags (--ui, --settings, --ipc-addr/--ipc-sock, --spike-notifications)
    ├── daemon.rs                # Headless background daemon & on-demand UI spawner (fallback X11 / --ui)
    ├── ipc.rs                   # Protokol IPC JSON-lines via TCP loopback (DaemonToUi / UiToDaemon)
    ├── config.rs                # Load/save config.toml (idle/expanded width + pill-only auto_width, delays hover_delay_ms/tab_switch_delay_ms, sounds, auto_update, colors, presets, BackgroundMaterial, slider_shape, split album cover color/image toggles, swap_pill_mascot_cover, clock, idle mode, .ics URL)
    ├── state.rs                 # Island state machine (Idle, Compact, Expanded), queue, hover peek/collapse hold, countdown shrink frac, filter Brave + HTML/entitas, & auto-hide delay
    ├── sound.rs                 # Pemutar chime assets/new-notification.mp3 (Win32 MCI multimedia & Linux CLI fallback)
    ├── controls.rs              # Worker OS Quick Controls: volume/mute, brightness, radio, audio output, night light, screenshot/recording (Linux nmcli/wpctl/BlueZ/grim/wf-recorder + Windows Win32 COM/Wlan/Bluetooth/ffmpeg)
    ├── updater.rs               # Pengecekan & installer otomatis GitHub Releases lintas OS
    ├── clock.rs                 # Jam digital & formatter zona waktu IANA (chrono-tz) untuk overlay
    ├── clock_light.rs           # Formatter jam/validasi zona ringan tanpa chrono-tz untuk Settings
    ├── lyrics.rs                # LRC / Enhanced LRC parser, karaoke progress, duration-aware bounded cache & validated LRCLIB matcher, romaji & translate worker (stack 256 KiB)
    ├── todo.rs                  # TodoStore & persistensi todos.toml
    ├── pomodoro.rs              # PomodoroTimer (Focus/Short/Long Break & siklus 4 sesi)
    ├── calendar.rs              # RFC 5545 .ics parser & Google Calendar sync worker
    ├── calendar_types.rs        # CalendarEvent/CalendarCommand & helper horizon tanpa memuat parser .ics ke Settings
    ├── sysmon.rs                # Sampler CPU/RAM/disk/net + suhu CPU/GPU, utilisasi GPU & VRAM (Win32 PDH/DXGI/WMI + /proc/sysfs/nvidia-smi)
    ├── battery.rs               # Baterai Win32 GetSystemPowerStatus / sysfs power_supply
    ├── tray.rs                  # System tray menu & lifecycle control
    ├── ui/
    │   ├── mod.rs               # Overlay pill (gooey drop, 16-shape bottom slider dot dock, Controls/Screenshot tabs, donut Pomodoro, centering konsisten, readable brand/notif layout), spring physics, & UI loop
    │   ├── soft_render.rs       # Pure-Rust CPU egui ClippedPrimitive rasterizer (premultiplied BGRA/RGBA)
    │   ├── icons.rs             # Vector icons, maskot idle kedip+glow, & maskot musik (jeda diam, rotasi mata-saja, EQ tegak)
    │   ├── fonts.rs             # Font blob `mmap` bersama + registrasi Bold ringan tanpa default fonts
    │   ├── settings_eframe.rs   # Host X11 `--settings` berbasis eframe/Glow (hanya bukan Windows)
    │   └── settings.rs          # Dashboard Bento Grid Settings responsif (overview teks + thumbnail maskot per tab, chip NEW inline di samping setting, progress slider shape picker, toggle warna/gambar cover terpisah + swap, Update checker/toggle, About Changelogs + kontributor nama-saja) + --settings runner 600×400
    └── platform/
        ├── mod.rs               # Facade lintas OS + dekoder ikon notifikasi 28×28 (`decode_notification_icon_bytes`, `decode_raw_notification_image`)
        ├── light.rs             # Font discovery, autostart, bring-window-to-front, `configure_low_ram_allocator` & `trim_heap` (glibc malloc_trim + Win32 SetProcessWorkingSetSize/HeapCompact)
        ├── windows.rs           # Win32 hover/cursor/no-activate/DWM, fullscreen watcher, WinRT Notifications (+ AppDisplayInfo logo) & SMTC, HKCU Run autostart
        ├── windows_overlay.rs   # Native Win32 UpdateLayeredWindow + DIB SoftCanvas overlay runner & Settings TCP IPC (`check_update`, `install_update`)
        ├── windows_settings.rs  # Native Win32 borderless (WS_POPUP/WM_NCCALCSIZE/WM_NCHITTEST + custom controls + DWM round) CreateDIBSection SoftCanvas standalone Settings runner
        ├── linux.rs             # D-Bus Notifications + passive monitor fallback, MPRIS2 cached proxy, Hyprland/X11 IPC, XDG autostart, & fontconfig lookup
        ├── wayland_layer.rs     # Native Wayland wlr-layer-shell wl_shm + SoftCanvas overlay & recovery loop + Settings UNIX IPC
        └── wayland_settings.rs  # Native Wayland xdg_shell wl_shm + SoftCanvas standalone Settings runner (tanpa OpenGL/LLVM)
```

### Distribusi & Rilis
- **`scripts/build-linux-release.sh`:** `cargo build --release --locked` → `build-appimage.sh` → staging `liebert-dynamic-island-linux-x86_64/` (binary, `LICENSE.md`, `README.md`, `.desktop`, ikon) → `dist/*.tar.gz` dan `dist/*.AppImage`.
- **`installer/windows/installer.nsi`:** Instalasi NSIS per-user di `%LOCALAPPDATA%\Programs\Liebert Dynamic Island`, shortcut Start Menu, entri Uninstall di registry HKCU, dan uninstaller. Dibangun di job Windows GitHub Actions dengan `makensis` dari direktori staging.
- **`packaging/aur/`:** `PKGBUILD` meng-clone tag `v$pkgver`, membangun dengan `cargo build --release --locked`, lalu memasang binary ke `/usr/bin`, lisensi, `.desktop`, dan ikon. `.SRCINFO` digenerate via `makepkg --printsrcinfo`. Publikasi ke AUR masih manual (butuh akun maintainer); bundel keduanya ikut sebagai aset release.
- **`.github/workflows/release.yml`:** Tag `v*` memicu build Linux + Windows, mengekstrak bagian versi terkait dari `CHANGELOG.md` ke `release-notes.md` (`body_path`), lalu `softprops/action-gh-release` mengunggah AppImage, tar.gz, zip, installer `.exe`, dan bundel AUR beserta Release Notes terstruktur.

## Skema Data & State Machine
### Notification Payload
```rust
pub struct NotificationItem {
    pub id: String,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub icon_rgba: Option<Vec<u8>>,
    pub timestamp: u64,
}
```

### State Machine Overlay
- **`Idle`:** Pill compact di top-center atau menyatu seamless dengan tepi atas monitor (`y = 0`) lewat transisi `notch_morph` (`Top Notch` ↔ `Floating Island`), menampilkan badge cover/badge musik (bisa ditukar posisinya dengan maskot via `swap_pill_mascot_cover`) + lirik karaoke **Bold** (`Original` atau `Romaji`/`Translate` sesuai `karaoke_lyric_mode`, disinkronkan via `duration` LRCLIB, `end_ms` jeda instrumental, & `lyric_offset_ms`) + 3-bar equalizer saat musik diputar, jam zona waktu dengan lebar pill adaptif otomatis yang selalu rata tengah simetris, atau jadwal terdekat; lebar pill juga mengikuti lirik bila `auto_width` aktif (rentang `180–420` logical px). Otomatis tersembunyi saat `auto_hide` atau `hide_in_fullscreen` aktif, kecuali ada rekam aktif.
- **`Compact`:** Pill melebar menampilkan avatar berwarna brand aplikasi (`WhatsApp`, `Discord`, `Gmail`, browser, dll.), badge nama aplikasi + judul yang sejajar sesuai `TextAlign`, preview singkat, serta indikator jumlah antrean; permukaan pill tidak memakai cover atau gradasi album. Timer auto-collapse default 5 detik.
- **`Expanded`:** Aktif saat hover pada `Compact` (menjeda timer). Strip tab, chevron di header, dan toggle `Island`/`Notch` di header sudah dihapus — header hanya memuat **tulisan tab aktif** dan tombol `⚙` Settings (toggle mode tetap ada di Settings → Display). Tombol chevron vektor (`IconKind::ChevronLeft/ChevronRight`) kini berada di **tengah tepi kiri/kanan kartu expanded** via `draw_side_nav` (`ui.interact` + `paint_icon`), dengan **inset konten tengah** agar tidak menimpa teks. Navigasi Left/Right juga berjalan lewat `eframe`, hotkey Win32 `WM_HOTKEY`, dan `KeyboardHandler` Wayland, berpindah melalui modul aktif (`Home`, `Music`, `Todo`, `Calendar`, `Pomodoro`, `Controls`, `Screenshot`, `System`, `Battery` bila `show_battery`) secara wrap-around. Tab `Music` memakai layout kolom cover/now-playing + lirik seperti `v0.1.4` dan slider volume inline. Tab `Controls` memakai dua panel bento (slider brightness vertikal + popup volume vertikal dari ikon speaker + tile ikon Wi‑Fi/Bluetooth/night-light/audio-output), tab `Screenshot` memakai grid tile ikon capture/record, keduanya memakai snapshot dari worker `src/controls.rs`; tab `Pomodoro` memakai donut berlubang dengan waktu di kiri dan tombol di kanan. Panel System menampilkan CPU/RAM/disk dalam **donut chart vektor** (`paint_donut`/`render_stat_donut`) plus jaringan dari `src/sysmon.rs`; baterai dipindah ke **tab Battery** (`render_battery_tab`) dengan donut persentase, status, sisa waktu, dan animasi charging (segmen berjalan + titik orbit, repaint `33 ms` hanya saat charge/full), menampilkan `No battery detected` bila perangkat tidak ada. Settings terpisah memakai grup kiri (9 tab: `Appearance`, `Lyrics`, `Features`, `Updates`, `System`, `Battery`, `Tasks`, `Calendar`, `About`) dan konten kanan scrollable dengan judul tab + kartu bento (judul, subtitle status/`NEW`, isi, dan deskripsi di bawah tiap kontrol: `Startup`, `Taskbar System Monitor`, `Battery Tab`, `Device Status`, `Low Battery Alerts`); tab `Features` memuat kartu `Discord Integration` (Client ID + toggle tab), tab `Updates` memuat auto-update + tautan rilis manual, dan modal perangkat Controls (`Wi-Fi`/`Bluetooth`/`Output`) tampil dengan animasi fade-scale yang di-clip ke kartu. Launcher `--settings` mencoba `HardwareAcceleration::Off` lebih dulu lalu fallback `Preferred`. Juga menghormati opsi `show_notifications`.

### Preferensi Teks & Font Bold Lirik
- **`TextAlign` (`src/config.rs`) & `LyricsBold` (`src/ui/mod.rs`, `src/platform/`):** enum `Left` (default) / `Center` / `Right`, disimpan sebagai `text_align` di `config.toml` dan dipilih lewat tombol di tab Appearance Settings. `LayoutJob::halign` + `galley_draw_pos` + `aligned_galley_x` memastikan teks satu baris maupun multi-baris ter-wrap rata presisi di pill maupun expanded (notifikasi, Home, Todo, Calendar, Music). Keluarga font `LyricsBold` memuat font Bold sistem Linux/Windows (+ sibling bold dari font pilihan & fallback CJK `All`) agar lirik utama selalu tebal tanpa mengandalkan `RichText::strong()`. `install_base_fallback_fonts` juga mendaftarkan fallback emoji/simbol/Thai: Segoe UI Emoji (`seguiemj.ttf`), Segoe UI Symbol, dan Leelawadee UI di Windows; Noto Color Emoji, Noto Sans Symbols2, dan Noto Sans Thai (dengan `fc-match` sebagai cadangan) di Linux — karena `FontDefinitions::empty()` tidak lagi membawa emoji bawaan egui.
- **Bounded caches:** `IslandState.queue` maksimal `MAX_QUEUED_NOTIFICATIONS = 32`, worker lirik memakai `BoundedCache` (raw 32, enriched 64) tanpa `duration_secs` pada kunci, dan `alerted_events` dipangkas ke `ALERT_RETENTION_SECS = 86_400`. Gradient texture cache dikuantisasi per 8 kanal warna agar animasi spring tidak meng-upload ulang tekstur tiap frame. `SoftCanvas` memindahkan piksel `TexturesDelta` (`Arc::get_mut`/`mem::take`) alih-alih meng-clone; decode album art memakai plafon `2048 px` / `16 MiB` lalu di-resize ke `128×128` (batas `1024 px` menolak cover `1280×720` dan membuat fetch Linux gagal). Cache tekstur `album_art_key` memakai hash konten, bukan `Arc::as_ptr`, karena IPC selalu mengirim `Arc` baru; hash penuh kini dihitung sekali per sidik jari (`album_art_fingerprint`: pointer + panjang + 8 byte tepi) dan lebar idle clock di-cache per detik tampilan (`clock_width_cache`) agar tidak ada layout glyph per frame.
- **Navigasi tab & layout expanded (`src/ui/mod.rs`):** Semua perubahan tab (keyboard, chevron samping, click-through Home, tombol Battery) lewat `IslandApp::switch_tab(next, direction, ctx)` yang menulis `TabSwitch { direction, started_at }` dan meminta repaint. `tab_transition_state()` menghasilkan fade + slide masuk 180 ms; `step_logic()` hanya memilih `repaint_after = 0` selama transisi, sehingga idle tetap event-driven. Expanded memakai satu lebar tetap `expanded_width.max(468)*s` untuk semua tab agar kartu tidak bergeser; `auto_width` hanya menganimasikan pill lirik idle (`180–420`s) dan tidak melebarkan kanvas permanen Windows. Gambar cover hanya dilukis di separuh kanan tab Music expanded saat `expanded_lyrics_album_background` aktif; warna `dominant_rgb` cover mewarnai gradient pill lirik hanya saat `pill_album_cover_color` aktif. `slider_shape` kini di-tile di seluruh playbar lagu, sementara dot dock bawah tetap lingkaran; slider volume di kolom kiri Music kini berupa tombol pill yang membuka `lyrics_volume_popup_open` (slider horizontal mengambang di atas tombol, ditutup klik kedua/klik luar/pindah tab); gutter arrow `26*s` dan `draw_side_nav` tidak berubah.
- **Daur hidup overlay:** `IslandApp::ui` membatalkan `close_requested()` root viewport; hanya `TrayAction::Exit` yang menutup aplikasi. Di Linux, auto-hide mengecilkan viewport ke `1×1` (bukan `Visible(false)`), dan layer-shell yang ditutup compositor mengembalikan `Err` agar `main.rs` menjalankan fallback eframe.

## Alur Komponen Utama
1. **Startup:** `config.rs` membaca `config.toml` → `tray.rs` membuat ikon tray → `platform` memunculkan listener notifikasi di background thread/async task → `ui` membuka overlay window dalam state `Idle`. Perubahan `start_with_os` dipanggil lewat facade `platform::set_autostart` (HKCU Run / XDG `.desktop`) hanya saat nilainya berubah, baik dari Settings mandiri, Settings inline, maupun `UiToDaemon::ConfigSaved`.
2. **Notifikasi Masuk:** OS memicu event (`UserNotificationListener` di Windows / D-Bus di Linux) → `platform` memetakan payload ke `NotificationItem` → kirim via channel ke `state.rs` (antrean sederhana) → `ui` beranimasi ke `Compact`. Di Linux, bila `org.freedesktop.Notifications` sudah dipegang daemon lain, `platform/linux.rs` beralih ke mode monitor pasif (`BecomeMonitor` + `MessageStream`) dan menyedot method call `Notify`/`CloseNotification` tanpa menghentikan daemon pengguna.
3. **Interaksi & Dismiss:** Hover menjeda timer dan masuk ke `Expanded`; klik `Dismiss` (atau timer 5 detik habis) menutup item aktif dan menampilkan item berikutnya di queue atau kembali ke `Idle`.

## Target Non-Fungsional
- **Startup Time:** `< 500 ms` hingga pill tampil.
- **Notification Latency:** `< 150 ms` dari event OS hingga frame animasi masuk.
- **Resource Footprint:** Permintaan pengguna adalah **`< 10 MB` RAM** untuk overlay dan Settings (`< 0.5%` CPU idle). Pada **v0.3.5**, pengukuran langsung pada Wayland (`wayland-1`, `--release`, `/proc/<pid>/smaps_rollup`, 4s settle, 4 sampel) mencatat: overlay `--demo` **`18,508–18,512 kB` RSS / `14,171–14,175 kB` PSS** dan Settings `--settings` **`19,940 kB` RSS / `14,775 kB` PSS** (turun ~4,3 MB pada overlay dibanding `22,82–23,19 MB` RSS v0.3.4). Optimasi nyata v0.3.5: menghapus embed PNG thumbnail + `Image::from_bytes` pada header Settings ke `paint_mascot` vektor, menjarangkan grain Acrylic (`step = 48.0`), serta menghilangkan upload tekstur `gradient_tex` yang tidak perlu pada tab Music. Target total `< 10 MB` **belum tercapai** karena `Private_Dirty` + halaman biner/shared library tetap di atas 10 MB. Pengukuran Windows belum tersedia di host Linux. Lihat utang teknis ADR-033 sampai ADR-043.
- **Rendering & DPI:** `>= 60 FPS` saat animasi transisi; Per-Monitor DPI Aware v2 (Windows) & fractional scaling (Linux).
- **Privasi & Jaringan:** Data notifikasi OS diproses 100% lokal tanpa telemetri maupun log persisten. Permintaan jaringan keluar bersifat opsional dan terbatas pada metadata lagu (`artist`/`title`) ke `lrclib.net` (saat `show_lyrics` aktif) serta fetch URL `.ics` Google Calendar yang dikonfigurasi pengguna.
