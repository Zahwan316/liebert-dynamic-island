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
- **System Tray, Config & Integrations:** `tray-icon 0.27` (fitur `ksni` murni D-Bus StatusNotifierItem tanpa dependensi GTK di Linux), `serde` + `serde_json` + `toml 1.2`, `directories 6.0`, `ureq 3.5` (Better Lyrics TTML, Unison TTML, BiniLyrics `lrc.red` TTML/LRC, LRCLIB, QQMusic LRC, Google Translate `dt=t`/`dt=rm`, Google Calendar `.ics`, OAuth2 Discord PKCE token exchange, GitHub Releases API `updater.rs`, & fetch HTTP `mpris:artUrl`), `any_ascii 0.3` + konverter Kana Hepburn lokal (romanisasi offline multi-aksara tanpa `kakasi`), `image 0.25` (`png`, `jpeg`, `webp`, `bmp` untuk cover `file://`/`data:image/...;base64`/`http(s)` & ekstraksi warna dominan), `chrono 0.4` + pembaca biner TZif pure-Rust `src/tz.rs` (tanpa `chrono-tz`), serta pemutar chime `assets/new-notification.mp3` (Win32 `mciSendStringW` / fallback player CLI Linux) di `src/sound.rs`. Tema kini dibagi menjadi `ThemeCollection::Assets` (16 gaya dari `assets/theme/`, default `minimalism_dark`) dan `ThemeCollection::Liebert` (49 tema bawaan sebelumnya).

## Struktur Folder Kode
```text
liebert-dynamic-island/
├── Cargo.toml
├── CHANGELOG.md                 # Catatan rilis kronologis (juga di-embed ke tab About Settings sebagai Changelogs)
├── PRODUCT.md                   # Profil produk & batas kendala antarmuka Impeccable
├── DESIGN.md                    # Spesifikasi sistem desain & token normatif Liebert Dynamic Island
├── LICENSE.md                   # Lisensi GPL-3.0-or-later
├── AGENTS.md                    # Panduan kolaborasi & aturan repo
├── .github/workflows/
│   └── release.yml              # GitHub Actions: AppImage + tar.gz, zip + NSIS installer, bundel AUR
├── assets/                      # .desktop, ikon maskot 256x256 (PNG/ICO), sumber JPEG, & new-notification.mp3 terbundel
├── docs/                        # Dokumentasi Obsidian & PRD
├── installer/windows/
│   └── installer.nsi            # Installer NSIS Windows (per-user, Start Menu, ikon ICO & uninstaller)
├── packaging/aur/
│   ├── PKGBUILD                 # Paket AUR: build dari tag v0.4.2 via cargo --locked
│   └── .SRCINFO                 # Metadata AUR dengan tag v0.4.2
├── scripts/
│   ├── build-appimage.sh        # Packaging AppImage Linux (x86_64)
│   └── build-linux-release.sh   # Build binary + AppImage + tar.gz Linux
└── src/
    ├── main.rs                  # Entry point, CLI flags (--ui, --settings, --ipc-addr/--ipc-sock, --spike-notifications)
    ├── daemon.rs                  # Headless background daemon & on-demand UI spawner (fallback X11 / --ui + sinkronisasi re-fetch lirik ConfigSaved)
    ├── ipc.rs                   # Protokol IPC JSON-lines via TCP loopback (DaemonToUi incl. FullscreenState / UiToDaemon)
    ├── config.rs                # Load/save config.toml (8 LyricLayout, IdleDisplayMode::System + modular IdlePillModule list, DesktopClockLayout + posisi/scale widget, DockPinnedApp + dock_enabled, fullscreen exclusions + fullscreen_peek, show_game_guide, CustomTheme, 50 presets, Dark/Light ThemeMode)
    ├── state.rs                 # Island state machine (Idle, Compact, Expanded), queue, hover peek/collapse hold, fullscreen peek strip, countdown shrink frac, filter Brave + HTML/entitas, & auto-hide delay
    ├── sound.rs                 # Pemutar chime assets/new-notification.mp3 (Win32 MCI multimedia & Linux CLI fallback)
    ├── dock.rs                  # Penemuan aplikasi terinstal (.desktop / Start Menu .lnk), pelacakan jendela aktif (Hyprland/X11/Win32), fokus/launch, & Sleep/Restart/Shutdown
    ├── controls.rs              # Worker OS Quick Controls: volume/mute, brightness, radio & ConnectWifiSecured (nmcli + Win32 WLAN/Radio), audio output, Wayland/Win32 night light, screenshot/recording
    ├── discord.rs               # Worker Discord Local IPC (named pipe / Unix socket) + SHA-256 PKCE OAuth2 loopback helpers (dipakai bersama Discord & Google) & kontrol voice/speakers real-time
    ├── updater.rs               # Pengecekan & installer otomatis GitHub Releases lintas OS (normalisasi path `//`/`\\`, script PowerShell detached Windows, cleanup env AppImage Linux)
    ├── net.rs                   # Agent HTTP `ureq` bersama (`OnceLock`) + `url_encode()` untuk kalender, Discord, lirik, controls, updater, & Game Guide
    ├── game_guide.rs            # Tab Game Guide: URL/preset Genshin Teyvat, pencarian & parser hasil lineup Valorant (YouTube/Web/Fandom), jendela Chromium `--app=` terisolasi yang menempel di Expanded card, pelacakan HWND/X11/Hyprland, buka browser/copy
    ├── tz.rs                    # Pembaca biner TZif `/usr/share/zoneinfo` + fixed offset UTC pure-Rust (pengganti chrono-tz)
    ├── clock.rs                 # Jam digital & formatter zona waktu IANA (via tz.rs) untuk overlay & desktop clock widget
    ├── clock_light.rs           # Formatter jam/validasi zona ringan (via tz.rs) untuk Settings
    ├── lyrics.rs                # LRC / Enhanced LRC parser, karaoke progress, duration-aware bounded cache & validated LRCLIB matcher, Revised Romanization Korea lokal + romaji `sl`-aware, batch gabungan `dt=t`+`dt=rm` paralel dari baris awal, event `LyricsLoaded` parsial progresif, cache fallback tanpa durasi, deduplikasi request, translate worker terindeks `⟪k⟫` + biseksi fallback + `trim_heap()` (stack 256 KiB)
    ├── todo.rs                  # TodoStore & persistensi todos.toml
    ├── pomodoro.rs              # PomodoroTimer (Focus/Short/Long Break, set_phase/add_minutes & siklus 4 sesi)
    ├── calendar.rs              # RFC 5545 .ics parser & Google Calendar OAuth PKCE S256 (`run_google_oauth_flow`) + sync worker
    ├── calendar_types.rs        # CalendarEvent/CalendarCommand & helper horizon tanpa memuat parser .ics ke Settings
    ├── sysmon.rs                # Sampler CPU/RAM/disk/net, GPU/VRAM, suhu CPU/GPU, daftar partisi semua disk, live Game FPS/Frametime, & polling privasi mic/kamera independen
    ├── battery.rs               # Baterai Win32 GetSystemPowerStatus / sysfs power_supply
    ├── tray.rs                  # System tray menu & lifecycle control
    ├── ui/
    │   ├── mod.rs               # Overlay pill (modular Custom IdlePillModule + external privacy indicator + tooltip, live tab/System FPS pill, peek strip) & Expanded HUD (suhu System tab, swipe tab kursor, 8 LyricLayout, Tasks 2-col, grouped Notifications, Game Guide, Discord, Controls, Desktop Clock/Dock fallback X11)
    │   ├── desktop_clock.rs     # Widget Desktop Clock (5 layout, drag-and-drop koordinat, toggle date/seconds/backdrop)
    │   ├── dock.rs              # Bar Dock (tombol All Apps, pinned + active apps, tooltip, right-click pin) & floating launcher window (search, Sleep/Restart/Shutdown)
    │   ├── soft_render.rs       # Pure-Rust CPU egui ClippedPrimitive rasterizer (premultiplied BGRA/RGBA dengan evaluasi edge_fn per scanline bebas seam)
    │   ├── icons.rs             # Vector icons (Microphone, Camera dengan lensa, Thermometer, curved arcs Volume/Wifi, crescent Moon mesh, dll.), maskot idle & musik, & token NeutralRamp/SP_1..6
    │   ├── fonts.rs             # Font blob `mmap` bersama + registrasi Bold & Monospace ringan tanpa default fonts
    │   ├── settings_eframe.rs   # Host X11 `--settings` berbasis eframe/Glow (hanya bukan Windows)
    │   └── settings.rs          # Dashboard Settings matte borderless responsif (rail kiri, builder modul idle pill `NEW`, kontrol Desktop Clock & Dock `NEW`, updater `exit_for_update` pasca-download)
    └── platform/
        ├── mod.rs               # Facade lintas OS (`PlatformEvent::PrivacyActivity`), `FullscreenState` + game detection & app exclusion matching, & dekoder ikon notifikasi 28×28
        ├── light.rs             # Font discovery, lazy extra scripts, `list_running_apps()`, autostart, `configure_low_ram_allocator` & `trim_heap`
        ├── windows.rs           # Win32 hover/cursor/no-activate/DWM, `detect_fullscreen_state` + proses name, WinRT Notifications (+ AppDisplayInfo logo) & SMTC, HKCU Run autostart
        ├── windows_overlay.rs   # Native Win32 UpdateLayeredWindow + DIB SoftCanvas overlay runner, DesktopClockLayeredWindow (`HWND_BOTTOM` drag-drop), DockLayeredWindow, AllAppsLayeredWindow, & Settings TCP IPC (`check_update`, `install_update`)
        ├── windows_settings.rs  # Native Win32 borderless CreateDIBSection SoftCanvas standalone Settings runner (menghormati `ViewportCommand::Close`)
        ├── linux.rs             # D-Bus Notifications + passive monitor fallback, MPRIS2 cached proxy, Hyprland/X11 IPC + `hypr_cursor_pos`, `detect_fullscreen_state`, XDG autostart, & fontconfig lookup
        ├── wayland_layer.rs     # Native Wayland wlr-layer-shell wl_shm + SoftCanvas overlay + `AuxSurface` (`DesktopClock`, `Dock`, `AllApps`) & recovery loop + Settings UNIX IPC
        └── wayland_settings.rs  # Native Wayland xdg_shell wl_shm + SoftCanvas standalone Settings runner (menghormati `ViewportCommand::Close`)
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
- **`Idle`:** Pill compact di top-center atau menyatu seamless dengan tepi atas monitor (`y = 0`) lewat transisi `notch_morph` (`Top Notch` ↔ `Floating Island`), menampilkan badge cover/badge musik (bisa ditukar posisinya dengan maskot via `swap_pill_mascot_cover`) + lirik karaoke **Bold** (`Original` atau `Romaji`/`Translate` sesuai `karaoke_lyric_mode`, disinkronkan via `duration` LRCLIB, `end_ms` jeda instrumental, & `lyric_offset_ms`) + 3-bar equalizer saat musik diputar, jam zona waktu dengan lebar pill adaptif otomatis yang selalu rata tengah simetris, jadwal terdekat, atau **indikator baterai** (glyph vektor mengisi sesuai persentase + status `Charging`/`Full`/`Plugged`/`Battery` + sapuan energi/pulse rendah saat relevan). Mode idle juga mengikuti tab aktif (`Music`/`Calendar`/`Timer`/`System`/`Battery`; tab tanpa default seperti `Notifications`/`Controls`/`Screenshot`/`Game Guide` menampilkan `Clock`), mendukung mode `Custom` (ikon + label) dan jarak mascot-clock (`idle_mascot_gap`); lebar pill clock memasukkan gap tersebut. Indikator privasi mic/camera aktif (best-effort, pulse) ditampilkan kecil saat terdeteksi. Lebar pill juga mengikuti lirik bila `auto_width` aktif (rentang `180–420` logical px). Otomatis tersembunyi saat `auto_hide` atau `hide_in_fullscreen` aktif, kecuali ada rekam aktif; bila `fullscreen_peek` aktif saat fullscreen, pill diganti strip `8*s` px di `y = 0` yang membesar kembali saat di-hover.
- **`Compact`:** Pill melebar menampilkan avatar aplikasi bersih (atau inisial netral-aksen), judul + nama aplikasi inline tanpa badge pill berwarna, preview body 2 baris rata kiri (`notif_body_color32`), indikator jumlah antrean `monospace`, serta bar timer auto-collapse satu aksen di dasar pill.
- **`Expanded`:** Aktif saat hover pada `Compact` (menjeda timer). Saat notifikasi aktif, metadata sender/age berada di bar atas dengan `Inbox`/`Settings`, pesan langsung tampil di permukaan utama (tanpa kotak `msg_frame` bertingkat), dan tombol `Dismiss`/`Install update` tersusun di bawah. Untuk mode dashboard, konten memakai header label + tombol Settings serta tombol panah kiri/kanan `draw_side_nav`; navigasi berpindah melalui modul aktif (`Overview` asimetris hero Clock/Media/Jadwal + strip utilitas, `Notifications`, `Music` [untouched], `Todo` bersih tanpa badge `"DONE"`, `Calendar` dengan angka tabular `monospace`, `Pomodoro` [untouched], `Controls` terunifikasi satu aksen, `Screenshot`, `Discord`, `System` [untouched], `Battery` `monospace` donut). Jendela **Settings** memakai rail kiri `164 px` + konten kanan bertumpu pada komponen borderless `settings_section`, `setting_row`, `settings_switch`, slider matte kustom + readout `monospace`, dan `segmented_bar` left-to-right di atas palet `NeutralRamp` Dark/Light, tanpa badge `"NEW"` maupun blob latar dekoratif. Juga menghormati opsi `show_notifications`. Tab **Updates** memakai `UpdateInstallProgress` untuk merender progres unduhan/fase instalasi dengan satu bar aksen dan readout persen; ketika update dimulai dari Settings sementara overlay hidup, Settings mengirim perintah IPC `quit_for_update` lalu memasang update secara lokal, sedangkan tombol `Install update` pada notifikasi overlay tetap memakai worker yang sama di dalam overlay.

### Preferensi Teks & Font Bold Lirik
- **`TextAlign` (`src/config.rs`) & `LyricsBold` (`src/ui/mod.rs`, `src/platform/`):** enum `Left` (default) / `Center` / `Right`, disimpan sebagai `text_align` di `config.toml` dan dipilih lewat tombol di tab Appearance Settings. `LayoutJob::halign` + `galley_draw_pos` + `aligned_galley_x` memastikan teks satu baris maupun multi-baris ter-wrap rata presisi di pill maupun expanded (notifikasi, Home, Todo, Calendar, Music). Keluarga font `LyricsBold` memuat font Bold sistem Linux/Windows (+ sibling bold dari font pilihan & fallback CJK `All`) agar lirik utama selalu tebal tanpa mengandalkan `RichText::strong()`. `install_base_fallback_fonts` juga mendaftarkan fallback emoji/simbol/Thai: Segoe UI Emoji (`seguiemj.ttf`), Segoe UI Symbol, dan Leelawadee UI di Windows; Noto Color Emoji, Noto Sans Symbols2, dan Noto Sans Thai (dengan `fc-match` sebagai cadangan) di Linux — karena `FontDefinitions::empty()` tidak lagi membawa emoji bawaan egui.
- **Bounded caches:** `IslandState.queue` maksimal `MAX_QUEUED_NOTIFICATIONS = 32`, worker lirik memakai `BoundedCache` (raw 32, enriched 64) tanpa `duration_secs` pada kunci, dan `alerted_events` dipangkas ke `ALERT_RETENTION_SECS = 86_400`. Gradient texture cache dikuantisasi per 8 kanal warna agar animasi spring tidak meng-upload ulang tekstur tiap frame. `SoftCanvas` memindahkan piksel `TexturesDelta` (`Arc::get_mut`/`mem::take`) alih-alih meng-clone; decode album art memakai plafon `2048 px` / `16 MiB` lalu di-resize ke `128×128` (batas `1024 px` menolak cover `1280×720` dan membuat fetch Linux gagal). Cache tekstur `album_art_key` memakai hash konten, bukan `Arc::as_ptr`, karena IPC selalu mengirim `Arc` baru; hash penuh kini dihitung sekali per sidik jari (`album_art_fingerprint`: pointer + panjang + 8 byte tepi) dan lebar idle clock di-cache per detik tampilan (`clock_width_cache`) agar tidak ada layout glyph per frame.
- **Navigasi tab & layout expanded (`src/ui/mod.rs`):** Semua perubahan tab (keyboard, chevron samping, click-through Home, tombol Battery) lewat `IslandApp::switch_tab(next, direction, ctx)` yang menulis `TabSwitch { direction, started_at }` dan meminta repaint. `tab_transition_state()` menghasilkan fade + slide masuk 180 ms; `step_logic()` hanya memilih `repaint_after = 0` selama transisi, sehingga idle tetap event-driven. Expanded memakai satu lebar tetap `expanded_width.max(468)*s` untuk semua tab agar kartu tidak bergeser; `auto_width` hanya menganimasikan pill lirik idle (`180–420`s) dan tidak melebarkan kanvas permanen Windows. Gambar cover hanya dilukis di separuh kanan tab Music expanded saat `expanded_lyrics_album_background` aktif; warna `dominant_rgb` cover mewarnai gradient pill lirik hanya saat `pill_album_cover_color` aktif. `slider_shape` kini di-tile di seluruh playbar lagu, sementara dot dock bawah tetap lingkaran; slider volume di kolom kiri Music kini berupa tombol pill yang membuka `lyrics_volume_popup_open` (slider horizontal mengambang di atas tombol, ditutup klik kedua/klik luar/pindah tab); gutter arrow `26*s` dan `draw_side_nav` tidak berubah. Header tab non-Overview menampilkan clock+tanggal (`format_clock_with_date`). Swipe touchpad/drag kursor berpindah tab (arah kiri=next, kanan=prev) melalui path transisi yang sama. Game Guide inline WebView/iframe belum didukung; browser tetap docked eksternal.
- **Gesture tab & fullscreen peek (`src/ui/mod.rs`):** Touchpad memakai `smooth_scroll_delta` (ambang `70*s`, dominasi horizontal `1.25`, cooldown `260 ms`) dan drag kursor memakai background `ui.interact(..., Sense::drag())` (ambang `56*s`, satu switch per drag). Keduanya memanggil `navigate_tab` + `switch_tab` sehingga konsisten dengan keyboard/panah, dilewati saat mengetik, dan tidak mengalahkan child widget. `fullscreen_peek` menghitung `peek_mode` hanya saat `hide_in_fullscreen && fullscreen_active && active.is_none() && visual == Idle`; strip memakai lebar `idle_width.clamp(140, 200)` dan `effective_top_offset = 0`, dengan pad hover Windows `10 px` serta trigger atas Linux/Windows agar strip 8 px tetap mudah dijangkau.
- **Daur hidup overlay:** `IslandApp::ui` membatalkan `close_requested()` root viewport; hanya `TrayAction::Exit` yang menutup aplikasi. Di Linux, auto-hide mengecilkan viewport ke `1×1` (bukan `Visible(false)`), dan layer-shell yang ditutup compositor mengembalikan `Err` agar `main.rs` menjalankan fallback eframe.

## Alur Komponen Utama
1. **Startup:** `config.rs` membaca `config.toml` → `tray.rs` membuat ikon tray → `platform` memunculkan listener notifikasi di background thread/async task → `ui` membuka overlay window dalam state `Idle`. Perubahan `start_with_os` dipanggil lewat facade `platform::set_autostart` (HKCU Run / XDG `.desktop`) hanya saat nilainya berubah, baik dari Settings mandiri, Settings inline, maupun `UiToDaemon::ConfigSaved`.
2. **Notifikasi Masuk:** OS memicu event (`UserNotificationListener` di Windows / D-Bus di Linux) → `platform` memetakan payload ke `NotificationItem` → kirim via channel ke `state.rs` (antrean sederhana) → `ui` beranimasi ke `Compact`. Di Linux, bila `org.freedesktop.Notifications` sudah dipegang daemon lain, `platform/linux.rs` beralih ke mode monitor pasif (`BecomeMonitor` + `MessageStream`) dan menyedot method call `Notify`/`CloseNotification` tanpa menghentikan daemon pengguna.
3. **Interaksi & Dismiss:** Hover menjeda timer dan masuk ke `Expanded`; klik `Dismiss` (atau timer 5 detik habis) menutup item aktif dan menampilkan item berikutnya di queue atau kembali ke `Idle`.

## Target Non-Fungsional
- **Startup Time:** `< 500 ms` hingga pill tampil.
- **Notification Latency:** `< 150 ms` dari event OS hingga frame animasi masuk.
- **Resource Footprint:** Permintaan pengguna adalah **`< 10 MB` RAM** untuk overlay dan Settings (`< 0.5%` CPU idle). Pada **v0.5.1** (baseline `v0.4.9`), biner rilis Linux `12,230,952 B` (`11,66 MiB`). Pengukuran langsung pada Wayland (`--release`, `/proc/<pid>/smaps_rollup`) mencatat: overlay `--demo` **`17,304 kB` RSS / `14,644 kB` PSS** (`3,308 kB` `Pss_Anon`, `11,116 kB` `Pss_File`, `220 kB` `Pss_Shmem`) dan Settings `--settings` **`17,592 kB` RSS / `13,636 kB` PSS** (`2,668 kB` `Pss_Anon`, `1,888 kB` `Pss_Shmem`, `9,080 kB` `Pss_File`). `FontFamily::Monospace` di `src/ui/fonts.rs` kini memakai ulang daftar font UI tanpa memuat blob font tambahan. Target total `< 10 MB` **belum tercapai** karena `Pss_File` halaman `.text`/`.rodata`/`.eh_frame` biner monolitik masih dominan; pengukuran Windows belum tersedia di host Linux. Lihat utang teknis ADR-033 sampai ADR-056.
- **Rendering & DPI:** `>= 60 FPS` saat animasi transisi; Per-Monitor DPI Aware v2 (Windows) & fractional scaling (Linux).
- **Privasi & Jaringan:** Data notifikasi OS diproses 100% lokal tanpa telemetri maupun log persisten. Permintaan jaringan keluar bersifat opsional dan terbatas pada metadata lagu (`artist`/`title`) ke `lrclib.net` (saat `show_lyrics` aktif) serta fetch URL `.ics` Google Calendar yang dikonfigurasi pengguna.
