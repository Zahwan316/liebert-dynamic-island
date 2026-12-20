---
type: changelog
project: "[[00 - Dashboard Proyek]]"
tags:
  - project
  - dev-log
---

# 04 - Changelog & Dev Log

## 2026-12-21

### Added (v0.6.5)
- `src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/dock.rs`: Menambahkan `ThemeSurfaceStyle`, `Config::surface_style()`, `Config::style_radius_u8()`, `contrast_fg()`, `theme_border_spec()`, dan `paint_styled_surface()` sehingga seluruh gaya tema (`Minimalism Dark`, `Minimalism`, `Flat`, `Glassmorphism`, `Claymorphism`, `Neo Brutalism`, `Neumorphism`, `Cozy`, `Anime`, `Cyberpunk 2077`, `macOS Style`, `Windows 11 Fluent`, `Google Material 3`, `Hyprland Caelestia/end-4/Noctalia`, dan `Liebert`) merender `box-shadow`, border, depth, inner bevel/sheen, dual shadow, ambient glow, atau zero-shadow flat secara nyata di `SoftCanvas` / `egui` (Windows & Linux) dengan font default **`Poppins`**, sesuai `AGENTS.md §11`.
- `src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`: Menambahkan **`DockLayoutStyle::MinimalDark`** (`0. Minimalism Dark`) sebagai layout default Dock mengikuti `assets/theme/Dock_Window_Preview/dock_window_preview_minimalism_dark/code.html` (tile aplikasi rounded-`12px` ber-border `#27272A`, launcher tile kontras tinggi + dot aktif bulat, dot aktif `4px`, inline bordered Media Pill tanpa dot bawah, jam/tanggal tabular rata kanan, dan tombol **Show Desktop** rounded-square).

### Changed (v0.6.5)
- `src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`: Menjadikan **`DockAllAppsLayout::MinimalBento`** sebagai default **All Applications** mengikuti `assets/theme/application_launcher/app_launcher_minimalism_dark/code.html` (shell rounded-`16px` bertema, search well rounded-`12px` ber-border, kartu aplikasi 2-kolom ber-border, dan kontras teks berbasis luminansi aksen).
- `src/ui/settings.rs`: Mematikan badge `NEW` versi `v0.6.4` (`Preset`, `Lyric source`) sesuai [[AGENTS.md]] §9 dan menambahkan badge `NEW` pada **`Layout structure`** (Dock) serta **`All Apps modal layout`**.
- `AGENTS.md`, `assets/theme/**/RULES.md`: Melengkapi seluruh **155/155 folder & subfolder** di `assets/theme/` dengan `RULES.md` (`gap`, `padding`, `border`, warna, `depth`, `box-shadow`, default font `Poppins`, kewajiban baca `code.html` terlebih dahulu, integrasi wajib ke Settings, paritas render nyata `SoftCanvas` / `src/ui/`, dan semua tombol wajib berfungsi di Windows & Linux).

### Fixed (v0.6.5)
- `src/ui/dock.rs`: Memperbaiki **context menu klik kanan seluruh aplikasi di Dock** (Windows & Linux): menambahkan `context_menu` / `ctx_menu_anim` / `closing_context_menu` ke `DockRuntimeState::needs_animation_tick()`, menambah `popup_headroom` (`232 px`) agar menu tidak terpotong di atas Dock, melindungi `bar_bg_resp.secondary_clicked()` dan outside-click close dengan `opened_item_ctx_this_frame`, memperluas hitbox ikon agar klik kanan sedikit meleset/saat magnify tetap membuka menu app terkait, menetapkan `ctx_menu_anim = 1.0` saat dibuka agar langsung tampak jelas, dan mendukung posisi menu untuk Dock vertikal (`Left`/`Right`).

### Notes (RAM Budget v0.6.5)
- Pengukuran live `--demo` `--release` di Linux (`WAYLAND_DISPLAY=wayland-1`, PID `459297`): **`VmRSS = 22,820 kB` (~22.3 MB)**, **`Pss = 18,663 kB` (~18.2 MB)** (`RssAnon = 5,840 kB`, `RssFile = 14,024 kB`, `RssShmem = 2,956 kB`, `Pss_Anon = 5,904 kB`, `Pss_File = 11,125 kB`, `Pss_Shmem = 1,634 kB`). Target `< 10 MB` ([[AGENTS.md]] §7) tetap belum tercapai karena `Pss_File` biner/font + `Pss_Shmem` buffer Wayland sudah melebihi `10 MB`; dicatat jujur sebagai utang teknis.
- `cargo test`: **159 passed, 0 failed**. `cargo clippy --all-targets -- -D warnings`: **bersih (0 warning)**.
- Packaging lokal Linux: `target/release/liebert-dynamic-island`, `dist/liebert-dynamic-island-linux-x86_64.tar.gz`, dan `dist/liebert-dynamic-island-aur-0.6.5.tar.gz` selesai dibangun; `.AppImage` & Windows NSIS `.exe` ditangani `.github/workflows/release.yml` pada tag `v0.6.5`.

## 2026-12-20

### Added (v0.6.4)
- `src/config.rs`, `src/ui/settings.rs`, `assets/theme/*/RULES.md`: Menambahkan 16 tema baru dari folder `assets/theme/` (`Minimalism Dark`, `Minimalism`, `Flat`, `Glassmorphism`, `Claymorphism`, `Neo Brutalism`, `Neumorphism`, `Cozy`, `Anime`, `Cyberpunk 2077 (Asset)`, `macOS Style`, `Windows 11 Fluent`, `Google Material 3`, `Hyprland Caelestia`, `Hyprland end-4`, `Hyprland Noctalia`), menjadikan **`Minimalism Dark`** sebagai tema default, mengelompokkan seluruh 49 tema lama ke dalam koleksi **`Liebert`** (`ThemeCollection`), serta menyinkronkan warna widget & dock (`WidgetTheme::Auto` / `DockTheme::Auto`) secara otomatis mengikuti tema yang dipilih. Terkait [[01 - Arsitektur & Spesifikasi]] & [[03 - Catatan Rapat & Keputusan]].
- `src/config.rs`, `src/lyrics.rs`, `src/daemon.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Menambahkan 4 sumber lirik baru (**Better Lyrics**, **Unison**, **BiniLyrics (`lrc.red`)**, **QQMusic**) via `LyricSource`, parser TTML pure-Rust (`parse_ttml` dengan dukungan word-by-word `<span begin="...">` & decode entitas XML), decoder base64 pure-Rust untuk LRC QQMusic, serta **fallback lintas-sumber otomatis** bila salah satu sumber gagal atau kosong di **Windows dan Linux**.
- `assets/theme/RULES.md`, `assets/theme/*/RULES.md`: Menambahkan file aturan `RULES.md` pada root `assets/theme/` dan 7 folder kategori utama, termasuk aturan wajib bahwa **seluruh tombol & kontrol berfungsi penuh di Windows dan Linux**.

### Changed (v0.6.4)
- `src/ui/desktop_clock.rs`: Memperkuat animasi widget lirik **`Word by Word (Pop)`** (`WidgetLyricLayout::WordByWordPop`) agar jauh lebih ekspresif di Windows dan Linux (kurva elastic overshoot `0.58x -> 1.44x -> 0.95x -> 1.08x`, bounce vertikal, glow & shockwave ring, percikan partikel mikro di sekitar kata aktif, underline kinetic flash, color punch putih/tinta → aksen, depth shadow, jadwal repaint `16 ms`, serta menghormati `reduced_motion`).
- `src/ui/settings.rs`: Menghapus badge `NEW` versi `0.6.3` pada `Dock color source` sesuai [[AGENTS.md]] §9 dan menambahkan badge `NEW` pada pemilih **`Preset`** (berkelompok `Asset Themes` + `Liebert`) serta **`Lyric source`**.
- `src/lyrics.rs`: Mengurangi kapasitas `MAX_RAW_LYRICS_CACHE` / `MAX_ENRICHED_LYRICS_CACHE` dari `8` ke `6` dan memanggil `shrink_to_fit()` pada data TTML tersimpan.

### Fixed (v0.6.4)
- `src/ui/desktop_clock.rs`, `src/ui/dock.rs`: Memperbaiki layout context menu klik kanan pada **seluruh widget desktop** (adaptif 2-kolom Bento vs 1-kolom stacked saat lebar `< 256 px`, ukuran tombol/pill proporsional tanpa overflow, dibungkus `egui::ScrollArea::vertical()`, latar mengikuti tema aktif, kontras teks chip berbasis luminansi aksen, serta ukuran jendela popup `estimate_single_widget_size` diperluas menjadi `348×316`) dan menambahkan clamp viewport + `ScrollArea::vertical()` + tombol `Escape` pada context menu Dock & All Applications di Windows dan Linux.

### Notes (RAM Budget v0.6.4)
- Pengukuran live `--demo` `--release` di Linux (`WAYLAND_DISPLAY=wayland-1`, PID `401330`): **`VmRSS = 20,348 kB` (~19.9 MB)**, **`Pss = 17,306 kB` (~16.9 MB)** (`RssAnon = 4,752 kB`, `RssFile = 13,864 kB`, `RssShmem = 1,732 kB`, `Pss_Anon = 4,752 kB`, `Pss_File = 10,832 kB`, `Pss_Shmem = 1,722 kB`) — turun ~4.2 MB `VmRSS` dibanding `v0.6.3` (`24,568 kB`). Target `< 10 MB` ([[AGENTS.md]] §7) tetap belum tercapai dan dicatat sebagai utang teknis karena halaman file biner + font (`Pss_File`) serta buffer `wl_shm` sudah melebihi `10 MB` sebelum heap `RssAnon`.
- `cargo test`: **158 passed, 0 failed**. `cargo clippy --all-targets -- -D warnings`: **bersih (0 warning)**.
- Catatan packaging host Linux: `target/release/liebert-dynamic-island`, `dist/liebert-dynamic-island-linux-x86_64.tar.gz`, dan `dist/liebert-dynamic-island-aur-0.6.4.tar.gz` berhasil dibangun; `appimagetool`/`mksquashfs` dan `makensis` tidak terpasang di host sehingga `.AppImage` dan Windows NSIS `.exe` ditangani oleh workflow CI `.github/workflows/release.yml` pada tag `v0.6.4`.

## 2026-12-13

### Added (v0.6.3)
- `src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`: Menambahkan opsi **`Dock color source`** (`NEW`, `WidgetColorSource`: **Settings**, **Wallpaper**, **Media Player**) untuk mengambil warna aksen dan latar belakang Dock + popup secara dinamis melalui `derive_tinted_surface_rgb`, terkait [[01 - Arsitektur & Spesifikasi]].
- `src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`: Meredesain modal **All Application** bergaya macOS borderless dengan 4 layout (`GroupedGrid`, `GroupedList`, `CompactGrid`, `MinimalBento`), bilah pencarian Spotlight, filter kategori cepat, 5 tombol shortcut utilitas OS, footer terpadu Power Menu (11 aksi), serta tooltip deskriptif pada setiap tombol, ikon, dan tile di Dock maupun All Applications.
- `src/ui/icons.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: Memecah sidebar & tab **Settings** menjadi 4 grup kategori ber-border (`ISLAND`, `MODULES`, `WORKSPACE`, `SYSTEM`) serta tab modular terpisah (`General`, `Theme & Fonts`, `Pill Mode`, `Expanded & Home`, `Notifications`, `Lyrics`, `Widgets`, `Dock`, `Discord`, `Tasks`, `Calendar`, `System Monitor`, `Battery`, `Updates`, `About`) dengan border `1px` yang jelas antar grup kategori.

### Changed (v0.6.3)
- `src/ui/desktop_clock.rs`: Meredesain widget Clock, Visualizer, Calendar, Controls, dan Lyric bergaya minimalis serta mengubah context menu klik kanan widget menjadi layout **Bento Grid** borderless di layer `Order::Foreground` lengkap dengan tooltip setiap aksi.
- `src/ui/settings.rs`: Mematikan seluruh badge `NEW` versi `0.6.2` sesuai aturan [[AGENTS.md]] §9 sehingga badge `NEW` kini hanya aktif pada opsi baru `v0.6.3` (`Dock color source`).

### Fixed (v0.6.3)
- `src/ui/desktop_clock.rs`, `src/platform/windows_overlay.rs`, `src/platform/wayland_layer.rs`, `src/ui/settings.rs`: Memperbaiki penyimpanan pengaturan dari context menu klik kanan widget (merender menu di `Order::Foreground` agar tidak tertutup kontrol widget lain, menyinkronkan seluruh field `DesktopClockCfgSig` di Windows + cadence redraw instan saat menu terbuka, menambahkan `send_config_to_daemon` & `needs_redraw` di Wayland, serta polling mtime `config.toml` pada `StandaloneSettingsApp` agar Settings tidak menimpa perubahan eksternal).
- `src/ui/desktop_clock.rs`: Memperbaiki deteksi warna **Wallpaper** pada Windows (`ImageReader::with_guessed_format` untuk `TranscodedWallpaper` tanpa ekstensi) dan Linux compositor non-GNOME (`awww`/`swww`/`hyprpaper`/`xfconf-query`/`fehbg`/KDE diprioritaskan sebelum `gsettings` agar tidak berhenti di berkas `.jxl` GNOME yang tidak aktif), serta memblending tint wallpaper langsung pada permukaan card widget (`derive_tinted_surface_rgb`).
- `src/platform/windows_overlay.rs`, `src/ui/desktop_clock.rs`: Memperbaiki error lint Windows Clippy (`clippy::if_same_then_else`, `clippy::unnecessary_lazy_evaluations`, `unused_mut`, dan `clippy::question_mark`) dengan mengekstrak `decode_image_fallback` pada pipeline rilis `v0.6.3` tanpa mengubah nomor versi.

### Notes (RAM Budget v0.6.3)
- Pengukuran live `--demo` `--release` di Linux (`WAYLAND_DISPLAY=wayland-1`) menunjukkan `VmRSS = 24,568 kB` (~24.0 MB) dengan `RssAnon = 6,628 kB`, `RssFile = 14,172 kB`, `RssShmem = 3,768 kB` (turun ~2.9 MB dari v0.6.2 `27,476 kB`). Target `< 10 MB` ([[AGENTS.md]] §7) belum tercapai karena shared memory Wayland/EGL, asset font Poppins, dan buffer `SoftCanvas`; dicatat sebagai utang teknis berkelanjutan.

### Added (v0.6.2)
- `src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/settings.rs`: Menambahkan opsi perataan teks lirik 3 mode (**Left**, **Center**, **Right** via `WidgetTextAlign` / `Lyric text align` `NEW`) pada Widget Lyric (Windows & Linux), terkait [[01 - Arsitektur & Spesifikasi]].
- `src/dock.rs`, `src/ui/dock.rs`: Menambahkan pill filter kategori (`All`, `Web`, `Dev`, `Media`, `Sys`), quick shortcuts, jumlah aplikasi, aksi `PowerAction::Logout`, serta Power Menu foreground 11 opsi (`Shutdown`, `Restart`, `Sleep`, `Logout`, `Lock`, `Settings`, `Device Manager`, `Task Manager`, `File Explorer`, `Command Prompt`, `PowerShell`) di modal All Application.
- `src/dock.rs`, `src/ui/dock.rs`: Menambahkan context menu pada background tray apps (`Open`, `Menu`, `Close`) di popup Tray (`^`) serta aksi gear Wifi/Sounds yang langsung membuka Settings OS native (Windows & Linux).
- `src/ui/mod.rs`, `src/ui/icons.rs`, `src/ui/desktop_clock.rs`: Melengkapi 24 item LIDI Motion & Physics (`SystemOsdState` OSD morph + scroll-volume pada Idle pill, Dual-Activity Pomodoro+Music mini-pill, WebView Safe-Sync + top loading shimmer bar, Blur-Scale + staggered expanded transitions, Album Art play/pause `0.88x`–`1.0x` scale, Mascot notification alert bounce, Smooth Marquee song title, button press scale, 130ms hover color lerp, dan icon morphing) serta meredesain context menu klik kanan widget menjadi kartu floating spring+bounce tepat di posisi kursor.

### Changed (v0.6.2)
- `AGENTS.md`, `src/ui/settings.rs`: Menambahkan aturan §9 (`NEW` Badge & Lifecycle — badge `NEW` hanya aktif untuk opsi baru versi berjalan dan dimatikan di update berikutnya) dan membersihkan badge `NEW` versi sebelumnya (`0.6.0`/`0.6.1`).
- `src/ui/dock.rs`: Meredesain tile ikon Dock dengan latar minimalis, memperjelas kontras hover pada context menu, serta merapikan layout Media Wing & modal All Application.

### Fixed (v0.6.2)
- `src/ui/desktop_clock.rs`: Memperbaiki misalignment center teks Widget Lyric (menggunakan `galley.rect` origin agar center/left/right presisi) dan jarak vertikal antar baris (`WordByWordPop` & semua layout lirik) agar tidak bertabrakan.
- `src/dock.rs`, `src/ui/dock.rs`, `src/platform/linux.rs`, `src/platform/windows.rs`: Mempertahankan cache thumbnail window agar Overview tetap tampil saat aplikasi di-minimize, memperbaiki hit-test tombol close (`×`), memperbaiki auto-hide Dock dengan bounding box nyata (`bar`/`preview`/`menu`), mengunci posisi Y footer Power Menu All Apps menggunakan foreground `egui::Area`, menambahkan fallback rasterisasi `.svg` icon di Linux, memperbaiki deteksi `IsIconic` Windows, dan memperkuat deteksi aplikasi fullscreen (`SHQueryUserNotificationState` di Windows; Sway + X11 bounds di Linux).
- `src/ui/desktop_clock.rs`, `Cargo.toml`: Memperbaiki ekstraksi warna Wallpaper di Windows (`TranscodedWallpaper` + fitur `bmp`) dan Linux (`hyprpaper`, `swww`, `xfconf-query`, `fehbg`, KDE, GNOME + URL-decode `file://`), serta mencegah color source `Wallpaper` tertimpa warna album musik.

### Notes (RAM Budget v0.6.2)
- Pengukuran live `--demo` di Linux (`WAYLAND_DISPLAY=wayland-1`) menunjukkan `VmRSS = 27,476 KB` (~26.8 MB). Target `< 10 MB` ([[AGENTS.md]] §7) belum tercapai karena alokasi shared memory EGL/Wayland, font Poppins, dan buffer `egui`/`SoftCanvas`; tetap dicatat sebagai utang teknis.

### Added (v0.6.1)
- `src/config.rs`, `src/ui/desktop_clock.rs`: Menambahkan mode **Word by Word (Pop)** (`WidgetLyricLayout::WordByWordPop`) pada Widget Lyric serta memperbaiki perataan teks terbungkus (`LayoutJob` centered) dan memperlebar ukuran kartu lirik.
- `src/ui/dock.rs`, `src/ui/mod.rs`: Menambahkan popup **Calendar & Activities** saat mengklik tanggal/jam di Dock, serta **Power & System Menu** tunggal pada modal All Application (`Shutdown`, `Restart`, `Sleep`, `Lock`, `Settings`, `Device Manager`, `Task Manager`, `Explorer/File Manager`, `Command Prompt/Terminal`, `PowerShell`) dengan tombol Power yang selalu tampil.
- `src/dock.rs`, `src/ui/dock.rs`: Menampilkan aplikasi tray latar belakang (`StatusNotifierWatcher` di Linux / tray apps di Windows) pada popup Tray (`^`).
- `src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/settings.rs`: Menambahkan **Widget Color Source** (`Settings`, `Wallpaper`, `Media Player`) (`NEW`) dan **Context Menu klik kanan** pada semua widget desktop (Add Widget, Size `-/+`, Color Source, Lock Position, Remove).
- `src/ui/fonts.rs`, `src/ui/dock.rs`: Menambahkan feedback tekan tombol global (`active.expansion = -1.5`) serta efek bouncy spring pada ikon Dock.

### Fixed (v0.6.1)
- `src/dock.rs`, `src/ui/dock.rs`: Menjaga urutan ikon Dock tetap stabil saat berpindah aplikasi aktif, memperbaiki deteksi aplikasi Windows/Linux, merestore window yang di-minimize saat diklik, memperbaiki tombol Close (`×`) pada Dock Overview yang sebelumnya tertutup hit-box kartu, serta meningkatkan responsivitas hover saat Dock tersembunyi.
- `src/dock.rs`, `src/ui/dock.rs`: Memperbaiki posisi & fungsi tombol **Show Desktop** di Linux dan Windows, serta menjadikan desain **Media Player di Dock** minimalis tanpa border.
- `src/ui/icons.rs`, `src/ui/fonts.rs`: Memperbaiki ikon **Bluetooth** di seluruh UI serta memastikan **Poppins** menjadi default di `ClockCustomFont` tanpa glyph kotak (`□□□`).

### Added (v0.6.0)
- `src/ui/dock.rs`, `src/dock.rs`: Redesign Dock, Media Wing, All Application, Tray, Wifi, dan Sounds popup berdasarkan referensi `assets/Dock-*.png` dengan palet `#040404` / `#141414` / `#242424` / `#F2F2F2` / `#8A8A8A` serta animasi spring & morph.
- `src/ui/dock.rs`, `src/dock.rs`: Menambahkan context menu aplikasi di Dock & All Application (`Open / Run`, `Run as Administrator`, `Focus Window`, `Pin / Unpin`, `Open File Location`, `Close Window`, `Force Close`), tombol **Show Desktop**, serta trigger global tombol Windows/Super (`poll_super_key_tap`) yang langsung memfokuskan search box.
- `src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`: Menambahkan 10 custom layout Dock tambahan (total 20 layout) dan opsi `reduced_motion` (`NEW`) di Settings untuk Windows & Linux.
- `src/ui/mod.rs`: Menambahkan **Hover Anticipation** dan dukungan **Reduced Motion Mode** (120 ms cross-fade) pada Dynamic Island.
- `assets/fonts/`, `src/ui/fonts.rs`, `installer/windows/installer.nsi`, `scripts/build-appimage.sh`, `scripts/build-linux-release.sh`, `packaging/aur/PKGBUILD`: Menjadikan **Poppins** sebagai font default bawaan dan menyertakannya ke dalam installer Windows & Linux.

### Changed (v0.6.0)
- `src/ui/dock.rs`, `src/platform/windows_overlay.rs`, `src/platform/wayland_layer.rs`, `src/ui/mod.rs`: Menyatukan eksekusi `DockUiAction` melalui helper `apply_dock_ui_action` di seluruh backend.

## 2026-12-06

### Added (v0.5.9)
- `src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Menambahkan **15 animasi perpindahan antar baris lirik** (`LyricLineTransition`) beserta pilihan di Settings (`NEW`) untuk Windows & Linux.
- `src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/settings.rs`: Menambahkan kustomisasi **background color independen** untuk setiap widget (Clock, Visualizer, Calendar, Lyric, Controls) (`NEW`).
- `src/ui/dock.rs`: Menambahkan animasi ease-in/ease-out pada context menu klik kanan Dock dan aplikasi.

### Changed (v0.5.9)
- `src/ui/dock.rs`, `src/ui/desktop_clock.rs`, `src/ui/mod.rs`: Redesign (`/unslop`) untuk Dock, Media Wing di Dock, Widget Visualizer, Widget Controls, Widget Clock, dan tab Game Guide di mode Expanded dengan 4px grid, hairline border, ikon vektor, dan tipografi rapi.
- `src/ui/desktop_clock.rs`: Menampilkan Romaji, Translate, dan Karaoke pada seluruh style Widget Lyric dengan word-wrapping agar teks panjang tidak terpotong.

### Fixed (v0.5.9)
- `src/platform/light.rs`, `src/ui/fonts.rs`, `src/ui/desktop_clock.rs`, `src/ui/dock.rs`: Memperbaiki teks/font kotak (`□□□`) di seluruh widget dan dock dengan memperluas fallback skrip ke `Proportional`, `Monospace`, `LyricsBold`, dan `ClockCustomFont` serta mengganti simbol teks UI dengan ikon vektor.
- `src/dock.rs`: Memperbaiki preview overview aplikasi dock (menambah capture Wayland Hyprland via `grim`, X11 root-translated `get_image`, serta fallback `screen_dc` saat `PrintWindow` Windows mengembalikan buffer kosong).
- `src/platform/windows_overlay.rs`, `src/platform/wayland_layer.rs`, `src/ui/desktop_clock.rs`: Memperbaiki drag-and-drop widget agar tidak aktif saat klik biasa dan hanya aktif setelah menekan tahan `>= 260ms` (Windows & Linux).

### Added (v0.5.8)
- `src/config.rs`, `src/ui/dock.rs`, `src/platform/{windows_overlay,wayland_layer}.rs`, `src/ui/settings.rs`: Menambahkan pilihan posisi Dock (`Bottom`, `Left`, `Right`) beserta slider margin tepi (`Y` untuk Bottom, `X` untuk Left/Right) di Windows dan Linux (`NEW`).
- `src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/settings.rs`: Menambahkan toggle background independen untuk masing-masing widget (`Visualizer`, `Calendar`, `Lyric`, `Controls`) di Windows dan Linux (`NEW`).
- `src/ui/desktop_clock.rs`, `src/ui/mod.rs`: Menambahkan lirik **Romaji**, **Translate**, serta animasi **Karaoke sweep** pada Widget Lyric agar selaras dengan tab Lyric di mode Expanded.
- `src/config.rs`, `src/ui/{mod,desktop_clock,dock,settings}.rs`: Menambahkan **Custom backdrop card color** (`custom_card_bg_enabled`, `custom_card_bg_color`) di Settings (`NEW`).

### Fixed (v0.5.8)
- `src/dock.rs`, `src/ui/dock.rs`: Memperbaiki preview overview aplikasi dock (deselect `dst_bmp` sebelum `GetDIBits` di Windows, menambah `capture_linux_preview_rgba` X11, menambah `SwitchToThisWindow` agar klik overview selalu fokus ke aplikasi), serta menambah animasi bouncy ala Dynamic Island (`preview_spring`).
- `src/ui/dock.rs`: Memuat fallback font non-Latin pada Widget Media di dock, menyinkronkan `effective_position_ms()`, dan membuat progress bar interaktif (klik/drag untuk seek).
- `src/dock.rs`: Menambahkan fallback `ExtractIconExW` di Windows dan memperluas ukuran ikon PNG Linux (`22x22`–`512x512`).

### Added (v0.5.7)
- `src/ui/desktop_clock.rs`, `src/ui/fonts.rs`, `src/config.rs`, `src/ui/settings.rs`: Desain ulang **Controls Widget** bergaya macOS/iOS Control Center lengkap dengan popup interaktif Wi-Fi, Bluetooth, & Audio Output; pembaruan **Clock, Calendar & Visualizer Widget** terinspirasi `.config/quickshell/end4-pC` (`AuroraWave`, `RingCover`, sinkronisasi `VisualizerEngineState` dengan `position_ms`, navigasi bulan kalender `<` Today `>`, serta custom subtitle text/font/color di bawah tanggal Clock); hold-to-drag `240 ms` dengan border menyala; serta slider ukuran independen per widget (`NEW`).
- `src/ui/dock.rs`, `src/config.rs`, `src/ui/icons.rs`, `src/ui/settings.rs`: Menambahkan **10 Dock Layout Themes** (`DockLayoutStyle`), **Dock Media Widget** (`dock_show_media`) dengan album cover + kontrol + progress bar (`NEW`), **Notification Pill** pada ikon aplikasi dock, **Dock Context Menu** klik kanan (Task Manager, Dock Settings, All Apps, Media, Auto-Hide) lengkap dengan ikon, gaya minimalist macOS Launchpad pada modal All Applications, ikon `IconKind::Power`, garis indikator dock bawah, dan animasi spring bouncy.
- `src/ui/mod.rs`, `src/config.rs`, `src/ui/settings.rs`: Mengubah indikator Mic & Camera pada mode Pill menjadi **bulat floating** terpisah dengan toggle `pill_show_privacy_indicators` (`NEW`).

### Fixed (v0.5.7)
- `src/platform/windows_overlay.rs`, `src/ui/dock.rs`: Memperbaiki bug ikon dock menjadi putih semua saat toggle on/off di Windows dengan membersihkan `icon_cache` saat `egui::Context` dibuat ulang.
- `src/dock.rs`, `src/ui/dock.rs`, `src/platform/wayland_layer.rs`: Memperbaiki deteksi aplikasi & ikon asli (Windows `UWP`/`DWMWA_CLOAKED`/`GetObjectW`/`WM_GETICON` + Linux `.desktop` `Icon=` & Sway), fokus jendela Windows (`AttachThreadInput`), anchor preview agar tidak melompat ke tengah saat pointer keluar area ikon, responsive bounds clipping, dan click-outside dismissal.
- `src/ui/desktop_clock.rs`, `src/ui/fonts.rs`: Memuat fallback font CJK/Thai/Emoji via `ensure_fallback_fonts_for_text` agar Widget Lyric bebas karakter kotak-kotak (`□□□`).
- `src/sysmon.rs`: Memperketat deteksi `game_active` agar aplikasi fullscreen non-game tidak memicu mode FPS pill di Windows maupun Linux.

### Fixed (v0.5.6)
- `src/ui/dock.rs`: Menambahkan `#[cfg_attr(not(target_os = "linux"), allow(dead_code))]` pada `dock_active_input_rects` agar clippy Windows (`-D warnings`) lolos bersih.

### Added (v0.5.5)
- `src/config.rs`, `src/ui/{dock,settings}.rs`: Menambahkan gaya dock **`Notch Pill`** (`DockTheme::NotchPill`) dan slider **`Auto-hide delay`** (`dock_auto_hide_delay_ms` `0–3000 ms`) di Settings Dock (`NEW`).
- `src/ui/mod.rs`, `src/platform/{windows_overlay,wayland_layer}.rs`: Menyembunyikan Dock otomatis saat ada aplikasi fullscreen aktif di Windows dan Linux.

### Fixed (v0.5.5)
- `src/config.rs`, `src/ui/settings.rs`: Menambahkan `Config::save_preserving_widget_positions` agar mengubah settingan widget di proses Settings tidak mereset posisi widget yang sudah di-drag di desktop.
- `src/ui/mod.rs`: Memanggil `sync_shared_widget_media` pada `logic()` setelah `PlatformEvent` sehingga Widget Lyric & Visualizer langsung mendeteksi media yang diputar di Windows, Wayland, dan X11.
- `src/platform/wayland_layer.rs`, `src/ui/dock.rs`: Menerapkan `wl_surface.set_input_region` pada `dock_bar` agar area transparan di atas dock tidak memblokir klik kanan desktop maupun hot-area Hyprland.
- `src/ui/dock.rs`, `src/dock.rs`, `Cargo.toml`: Menstabilkan tinggi jendela dock agar tidak berubah-ubah, menambahkan delay `350 ms` sebelum overview preview hilang, menggunakan `PrintWindow` (`PW_RENDERFULLCONTENT`) untuk thumbnail Windows yang akurat, dan mengoptimalkan scroll All Apps dengan `ui.is_rect_visible` culling + cache grup + cache 256 ikon.

### Added (v0.5.4)
- `src/ui/dock.rs`, `src/dock.rs`, `src/config.rs`, `src/ui/settings.rs`: Menambahkan tema **Modernize** (referensi `~/.config/quickshell`), `dock_auto_hide` (Windows & Linux), slider `dock_corner_radius`, tray terbuka di dock (`dock_show_tray`), 5 ikon kustom tombol All Apps (`DockLauncherIcon`), pengelompokan **By Function** & **A - Z**, footer Account + Power bergaya Windows, serta 12 posisi popup All Apps (`DockPopupPosition`).
- `src/ui/desktop_clock.rs`, `src/platform/{windows_overlay,wayland_layer}.rs`, `src/ui/mod.rs`: Memisahkan drag-and-drop tiap widget (`Clock`, `Visualizer`, `Calendar`, `Controls`, `Lyric`) secara independen, menambah **Lyric Widget** (4 layout), menyinkronkan **Visualizer Widget** dengan status musik aktif (`SharedWidgetMedia`), serta menambah opsi `widget_calendar_show_all_dates` untuk tampilan kalender penuh 6x7.
- `src/config.rs`, `src/ui/mod.rs`: Mengubah default `show_game_guide` menjadi `false` dan membuat grid pilihan game pada tab Game yang membuka panduan & browser inline saat diklik.

### Fixed (v0.5.4)
- `src/platform/windows_overlay.rs`, `src/ui/dock.rs`: Menambahkan `DockCfgSig` di `DockLayeredWindow` dan `AllAppsLayeredWindow` agar perubahan Settings dock langsung tampil real-time di Windows, dan memastikan hover preview langsung hilang saat kursor keluar.
- `src/ui/mod.rs`: Mengembalikan idle pill ke mode default/jam saat aplikasi yang dibuka bukan game pada Windows dan Linux.
- `src/ui/dock.rs`, `src/dock.rs`: Menghapus kloning `Vec<DockAppEntry>` per-frame saat scroll All Apps dan memperluas pencarian ikon PNG aplikasi Linux.

### Fixed (v0.5.3)
- `src/dock.rs`: Mengganti `rgba.chunks_exact_mut(4)` menjadi `rgba.as_chunks_mut::<4>().0` pada `load_windows_icon_rgba` dan `capture_windows_preview_rgba` untuk memenuhi lint `clippy::chunks_exact_to_as_chunks` (`-D warnings`) pada runner Windows CI.

### Added (v0.5.2)
- `src/dock.rs`, `src/ui/dock.rs`, `src/config.rs`: **macOS-style Desktop Dock**: menambahkan 10 tema (`DockTheme`), mode Dark/Light/Auto (`DockColorMode`), frosted blur + intensitas, animasi magnifikasi parabolik saat hover, opsi padding & margin antar aplikasi, sinkronisasi pinned apps dari Windows Taskbar (`User Pinned\TaskBar`), ikon aplikasi asli (Windows `SHGetFileInfoW`, Linux icon themes PNG dengan cache terbatas 48 tekstur), hover window preview (live thumbnail Windows + quick close), menu klik-kanan (`Open`, `Focus`, `Pin/Unpin`, `Close`, `Force Close`), serta pengelompokan kategori Grid/List pada popup All Applications.
- `src/ui/desktop_clock.rs`, `src/config.rs`, `src/controls.rs`, `src/platform/{wayland_layer,windows_overlay}.rs`, `src/ui/mod.rs`: **Desktop Widgets Suite**: menambahkan widget **Visualizer** (4 layout), **Calendar** (4 layout), dan **Controls** interaktif (4 layout, terhubung ke `ControlsHandle` tanpa thread tambahan), memperluas widget **Clock & Date** menjadi 8 layout (`DateFocus`, `GlassBanner`, `VerticalBadge`, dll.) + 6 `WidgetDateStyle`, serta menambahkan 10 tema widget (`WidgetTheme`), frosted blur, dan opsi `Remove widget border`.
- `src/ui/{icons,settings}.rs`: Memisahkan tab Settings **`Dock`** dan **`Widgets`** untuk Windows dan Linux lengkap dengan badge `NEW`.

### Fixed (v0.5.2)
- `src/updater.rs`: Memperbaiki error `Update check failed: http status 403` akibat rate limit REST API GitHub dengan fallback bebas rate-limit ke `releases/latest` redirect + `releases/expanded_assets/<tag>` pada `check_latest_release` dan `spawn_release_listener` (Windows & Linux).
- `src/ui/settings.rs`: Memperbaiki responsivitas bagian **Custom Idle Pill Mode** (`setting_row_inner`, chip modul aktif, dan grid pemilih modul) agar tidak overflow pada lebar jendela sempit di Windows dan Linux.

### Measured (v0.5.2)
- `cargo test` (**148 passed, 0 failed**) dan `cargo clippy --all-targets -- -D warnings` bersih di Linux; `Liebert_Dynamic_Island-0.5.2-x86_64.AppImage` (`5.6M`), `liebert-dynamic-island-linux-x86_64.tar.gz` (`5.3M`), `liebert-dynamic-island-aur-0.5.2.tar.gz` (`729 B`).
- Pengukuran memori overlay Wayland release: `Rss: 14,532 kB`, `Pss: 11,899 kB` (utang teknis ~1.9 MB PSS di atas target `< 10 MB`; Windows tidak dapat diukur langsung di host Linux).

### Added (v0.5.1 carry-over dari v0.4.9/v0.5.0)
- `src/config.rs`, `src/ui/{mod,settings}.rs`: **Modular Custom Idle Pill**: memperluas `IdleDisplayMode::Custom` dengan `IdlePillModule` (12 modul ringkas dari tab lain: `Mascot`, `Clock`, `Battery`, `Temperature`, `Usage`, `Fps`, `Network`, `Pomodoro`, `Music`, `NextEvent`, `Todo`, `CustomText`), lengkap dengan kontrol tambah/hapus/urut di Settings (`NEW`).
- `src/ui/desktop_clock.rs`, `src/config.rs`, `src/ui/settings.rs`, `src/platform/{wayland_layer,windows_overlay,linux}.rs`, `src/ui/mod.rs`: **Desktop Clock Widget** (default `false`): tampil di desktop (`Layer::Bottom` Wayland/Hyprland, `HWND_BOTTOM` Windows, viewport sekunder X11) dengan drag-and-drop koordinat, 5 tata letak (`Minimal`, `Stacked`, `SplitCard`, `Editorial`, `CompactPill`), scale, date/seconds/backdrop toggles, dan lock posisi (kontrol `NEW`).
- `src/dock.rs`, `src/ui/dock.rs`, `src/config.rs`, `src/ui/settings.rs`, `src/platform/{wayland_layer,windows_overlay}.rs`, `src/ui/mod.rs`: **Desktop Dock & All Apps Launcher** (default `false`): bar bawah berisi tombol **All Apps** di kiri, aplikasi ter-pin + jendela aktif (Hyprland `j/clients`, X11 `_NET_CLIENT_LIST`, Windows `EnumWindows`), tooltip, right-click pin/unpin, serta floating popup berisi pencarian aplikasi terinstal (`.desktop` / Start Menu `.lnk`) dan tombol **Sleep / Restart / Shutdown** dengan konfirmasi inline (kontrol `NEW`).
- `src/ui/{mod,icons}.rs`: **System Tab Temperature**: menampilkan suhu CPU & GPU di kartu KPI, ringkasan GPU, dan baris `Temperature` khusus (`IconKind::Thermometer`) di tab `System`.
- `src/ui/fonts.rs`: Mendaftarkan `FontFamily::Monospace` di `apply_taskbar_fonts_light` dengan memakai ulang blob UI yang sudah dimuat (tanpa tambahan konsumsi font).

### Changed (v0.5.1)
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Bump versi rilis **`0.4.8 -> 0.5.1`** (carry-over pasca-fix Windows CI).

### Fixed (v0.5.1)
- `src/platform/windows_overlay.rs`, `src/ui/desktop_clock.rs`: Memperbaiki error build/clippy Windows pada workflow GitHub Actions (`unused import: SW_HIDE`, `present_aux_layered` `impl FnMut(&mut egui::Ui)`, `DesktopClockCfgSig` untuk `clippy::type_complexity`, dan `#[cfg_attr(windows, allow(dead_code))]` pada `DesktopClockOutput`).
- `src/updater.rs`, `src/ui/settings.rs`, `src/platform/{wayland_settings,windows_settings}.rs`: Memperbaiki bug auto-updater menutup aplikasi tanpa update & error network path `//` dengan menyelesaikan unduhan sebelum `quit_for_update`, menormalisasi path `//`/`\\`, menjalankan updater PowerShell terpisah pada Windows (pengganti `cmd /C` ber-kutip), membersihkan env AppImage saat relaunch Linux, dan menangani `ViewportCommand::Close` di runner Settings mandiri.
- `src/ui/{mod,icons}.rs`, `src/platform/mod.rs`, `src/daemon.rs`, `src/sysmon.rs`: Memindahkan indikator privasi mic/kamera keluar pill di `Idle`/`Compact` (tersembunyi di `Expanded`), menambah glyph mic & kamera + tooltip hover, dan mempertahankan polling privasi saat tab System nonaktif.
- `src/ui/mod.rs`: Memperbaiki gestur swipe tab berbasis drag kursor (`tab_swipe_origin`).

### Measured (v0.5.1)
- `cargo fmt --all -- --check`, `cargo test` (**146 passed**), dan `cargo clippy --all-targets -- -D warnings` bersih di Linux; verifikasi target Windows berjalan di CI GitHub Actions (`windows-latest`).
- Biner `--release` Linux `12,230,952 B` (baseline `0.4.9`; `Liebert_Dynamic_Island-0.5.1-x86_64.AppImage`, `liebert-dynamic-island-linux-x86_64.tar.gz`, & `liebert-dynamic-island-aur-0.5.1.tar.gz`).
- Wayland `/proc/<pid>/smaps_rollup`: overlay `--demo` **`17,304 kB` RSS / `14,644 kB` PSS** (`3,308 kB` `Pss_Anon`), Settings `--settings` **`17,592 kB` RSS / `13,636 kB` PSS** (`2,668 kB` `Pss_Anon`). Target `< 10 MB` tetap utang teknis pada `Pss_File` halaman biner monolitik. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-056).

## 2026-12-05

### Added (v0.4.8)
- `src/config.rs`: Menambahkan `IdleDisplayMode::Custom`, `IdlePillIcon` (18 ikon), `idle_mascot_gap` (default `7.0`), `idle_custom_text`, dan `idle_custom_icon` beserta default/test round-trip.
- `src/clock.rs`: Menambahkan `format_clock_with_date(...)` (time/date/tz) untuk header tab Expanded.
- `src/ui/mod.rs`: Menambahkan render `Custom` idle pill, clock+date header pada tab non-[[01 - Arsitektur & Spesifikasi|Overview]], penghitungan lebar pill yang memasukkan `idle_mascot_gap`, serta indikator privasi mic/kamera ber-pulse.
- `src/ui/settings.rs`: Menambahkan kontrol Settings + badge `NEW` untuk ikon/label custom idle pill dan slider jarak mascot-clock.
- `src/ui/icons.rs`: Menambahkan ikon `Camera`, `Spark`, `Heart`, `Star`, `Bolt`, `Flame`, `Leaf`, `Crown`.
- `src/sysmon.rs`: Menambahkan field `mic_active`/`camera_active` dan deteksi best-effort (Windows ConsentStore, Linux `pactl`/scan `/proc/*/fd`) dengan cache ~1.8s.

### Changed (v0.4.8)
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Bump versi rilis **`0.4.7 -> 0.4.8`**.

### Fixed (v0.4.8)
- `src/ui/mod.rs`: Cache lebar clock kini di-invalidasi saat `idle_mascot_gap` berubah.

### Known Limitations (v0.4.8)
- **Inline browser Game Guide (iframe/WebView in-card) belum diimplementasikan**: stack saat ini tidak memiliki WebView2/WebKit renderer, dan Wayland layer-shell tidak dapat meng-host child webview/browser asing di dalam/atas surface secara aman. Path browser docked eksternal Chromium/Edge `--app=` tetap dipakai (`src/game_guide.rs`, `src/ui/mod.rs`). Verifikasi runtime Windows (touchpad/mic-camera/webview) dan pengukuran RSS `< 10 MB` masih tertunda/utang teknis. Lihat [[01 - Arsitektur & Spesifikasi]] / [[03 - Catatan Rapat & Keputusan]].

## 2026-12-04

### Added (v0.4.7)

- `src/updater.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: **Progress instalasi update**: tab **Settings → Updates** menampilkan bar progres dengan persen dan ukuran byte saat unduhan berjalan, lalu fase `Installing` sebelum installer platform dipanggil. Worker mengirim `UpdateWorkerMsg::InstallProgress` dari potongan unduhan `64 KiB`; Settings memasang update secara lokal dan meminta overlay keluar lewat `quit_for_update`, sementara tombol `Install update` di notifikasi overlay tetap memakai jalur worker yang ada. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-054).
- `src/ui/mod.rs`: **Pill Battery/charging live**: mode idle `Battery` memakai glyph baterai vektor yang mengisi sesuai persentase, label status pendek (`Charging`, `Full`, `Plugged`, `Battery`), sapuan energi saat mengisi, pulse halus saat daya rendah, dan petir vektor saat charging. Animasi dibatasi satu glyph kecil dengan repaint `40 ms` hanya saat pill Battery terlihat dan tidak di-pause; tidak ada tekstur atau dependensi baru. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-053).

### Changed (v0.4.7)

- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Menaikkan versi rilis **`0.4.6 → 0.4.7`** dan menyiapkan Release Notes dari bagian versi terkait.
- `Cargo.toml`: `ureq` mengaktifkan fitur `win-system-proxy` sehingga `winreg` ikut terhubung dan unduhan update dapat memakai konfigurasi proxy sistem Windows di samping penanganan proxy lingkungan yang sudah ada.
- `src/ui/mod.rs`: `sysmon_should_poll()` kini menyalakan worker sistem saat `IdleDisplayMode::Battery` aktif, sehingga persentase/status baterai pada idle pill tetap segar tanpa harus membuka tab Battery atau mengaktifkan taskbar monitor.

### Fixed (v0.4.7)

- `src/updater.rs`, `Cargo.toml`: **Error host auto-update Windows**: konfigurasi `ureq` default tidak menyertakan pencarian proxy sistem Windows, sehingga permintaan aset GitHub dapat gagal dengan bentuk error `host \"` saat host hanya terjangkau lewat proxy. Aktivasi `win-system-proxy` menutup jalur tersebut tanpa mengubah env proxy yang sudah didukung.
- `src/platform/windows_overlay.rs`, `src/ui/mod.rs`: **Swipe tab touchpad Windows**: `layered_wnd_proc` kini menerjemahkan `WM_MOUSEHWHEEL` menjadi `Event::MouseWheel` dengan `delta.x` ter-inversi seperti winit/egui, sehingga geser dua jari horizontal pada precision touchpad Windows sampai ke `smooth_scroll_delta` dan memicu swipe tab yang sudah ada. Sebelumnya hanya `WM_MOUSEWHEEL` vertikal yang diteruskan.

### Measured (v0.4.7)

- `cargo fmt --all`, `cargo test` **137 passed**, `cargo clippy --all-targets -- -D warnings` bersih di host Linux, dan `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` bersih di container `rust:1.100-slim` dengan `gcc-mingw-w64-x86-64`. Biner `--release` Linux `12,019,368 B` (`11,46 MiB`). Belum ada click-through GUI untuk progress bar; verifikasi runtime Windows masih bergantung pada CI dan perangkat nyata.
- Artefak rilis: AppImage `5,5 MB`, tar.gz `5,1 MB`, bundel AUR `727 B`; Windows NSIS installer `2,8 MB` dan zip portabel `3,5 MB` dibangun ulang untuk `v0.4.7`.
- Wayland `--release` (`/proc/<pid>/smaps_rollup`, default config, 22 s settled): overlay `--demo` **`16,968 kB` RSS / `13,642 kB` PSS** (`3,244 kB` `Pss_Anon`, `10,202 kB` `Pss_File`, `196 kB` `Pss_Shmem`) dan Settings `--settings` **`17,288 kB` RSS / `12,785 kB` PSS** (`2,400 kB` `Pss_Anon`, `8,433 kB` `Pss_File`, `1,952 kB` `Pss_Shmem`). Target total `< 10 MB` **belum tercapai** karena halaman biner/file dan shm Wayland masih dominan; RSS Windows tidak terukur dari host Linux. Lihat [[02 - Daftar Tugas & Backlog]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-054).

### Added (v0.4.6)

- `src/config.rs`, `src/state.rs`, `src/daemon.rs`, `src/ui/{mod,settings}.rs`: **Fullscreen peek strip** — opsi baru `fullscreen_peek` (default `false`) di bawah **Hide in fullscreen** dengan badge `NEW`. Saat fullscreen aktif, island tidak hilang total melainkan mengecil menjadi strip tipis `8 * scale` px yang menempel di tepi atas (`y = 0`) tanpa telinga notch. Hover pada strip atau trigger atas memunculkan pill idle normal lalu expand sesuai `hover_delay_ms`. Daemon tetap men-spawn overlay selama peek aktif, sementara `fullscreen_keep_visible_in_games` dan `fullscreen_excluded_apps` tetap menang. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-052).
- `src/ui/mod.rs`: **Navigasi tab swipe & drag** — di mode Expanded, geser horizontal touchpad (`smooth_scroll_delta`, ambang `70 * scale`, cooldown `260 ms`) atau drag kursor (ambang `56 * scale`, satu switch per drag) berpindah tab. Swipe kiri ke tab berikutnya, swipe kanan ke tab sebelumnya, keduanya lewat `switch_tab` agar transisi sama dengan keyboard dan panah samping; gesture diabaikan saat mengetik dan tidak merampas interaksi child widget.

### Changed (v0.4.6)

- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Menaikkan versi rilis **`0.4.5 → 0.4.6`** dan menyiapkan Release Notes dari bagian versi terkait.

### Measured (v0.4.6)

- `cargo fmt --all`, `cargo test` **134 passed**, dan `cargo clippy --offline --all-targets -- -D warnings` bersih. Biner `--release` Linux `12,005,800 B` (`11,45 MiB`). `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` juga bersih di container `rust:slim` + `gcc-mingw-w64-x86-64`.
- Artefak rilis: AppImage `5,5 MB`, tar.gz `5,1 MB`, bundel AUR `727 B`; Windows NSIS installer `2,8 MB` dan zip portabel `3,5 MB` dibangun via Docker (`makensis` + cross-compile GNU).
- Wayland `--release` (`/proc/<pid>/smaps_rollup`, default config, 22 s settled): overlay `--demo` **`17,252 kB` RSS / `13,930 kB` PSS** (`3,288 kB` `Pss_Anon`, `10,464 kB` `Pss_File`, `178 kB` `Pss_Shmem`) dan Settings `--settings` **`16,972 kB` RSS / `12,599 kB` PSS** (`2,428 kB` `Pss_Anon`, `8,283 kB` `Pss_File`, `1,888 kB` `Pss_Shmem`). Target total `< 10 MB` **belum tercapai** karena halaman biner/file dan shm Wayland masih dominan; RSS Windows tidak terukur dari host Linux. Lihat [[02 - Daftar Tugas & Backlog]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-052).

### Added (v0.4.5)

- `src/game_guide.rs`, `src/ui/mod.rs`, `src/platform/{mod,linux}.rs`: **Tab browser Game Guide menempel di Expanded Island** — peta Genshin dan hasil pencarian Valorant kini dibuka sebagai jendela Chromium/Edge `--app=` borderless yang diposisikan tepat di bawah header kartu Expanded, memakai profil terisolasi (`%LocalAppData%\LiebertDynamicIsland\guide-browser` / `~/.cache/liebert-dynamic-island/guide-browser`), mengunci kartu tetap Expanded selama tab aktif, menambah tombol `Close` di header, dan menutup otomatis saat pindah tab, kartu mengecil, atau `Escape`. Windows melacak HWND via `EnumWindows` + `SetWindowPos` topmost; X11 menaikkan jendela dengan EWMH `_NET_WM_STATE_ABOVE`; Hyprland mem-float/pin/move/resize klien lewat selector `pid:`. Wayland non-Hyprland tetap best-effort karena tidak ada protokol penempatan klien asing. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-051).

### Changed (v0.4.5)

- `src/lyrics.rs`, `src/ui/mod.rs`: **Translasi & romaji muncul lebih cepat (target <= 0,5 detik)** — permintaan `dt=t` dan `dt=rm` digabung per batch, batch dijalankan paralel dan diurutkan dari baris awal lagu, romanisasi Korea dihitung lokal sebelum jaringan, event `LyricsLoaded` parsial dikirim setiap batch selesai, cache fallback tanpa durasi dipakai saat player terlambat melaporkan panjang lagu, request UI/daemon yang identik dideduplikasi, dan cache layout lirik dipertahankan bila hanya field terjemahan/romaji yang berubah.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Menaikkan versi rilis **`0.4.4 → 0.4.5`** dan menyiapkan Release Notes dari bagian versi terkait.

### Fixed (v0.4.5)

- `src/platform/mod.rs`: **Gate clippy Windows** — facade `dock_guide_browser` dibatasi `#[cfg(target_os = "linux")]` karena hanya jalur Linux yang memanggilnya; runner Windows tidak lagi gagal `clippy -- -D warnings` pada helper yang tidak terjangkau.
- `src/lyrics.rs`: **Parser respons gabungan Google Translate** — `parse_google_translate_json` kini memahami bentuk bersarang saat `dt=t` dan `dt=rm` diminta bersamaan (blok terjemahan + blok transliterasi datar) sehingga romaji tidak lagi hilang, dilengkapi regression test dengan payload nyata.
- `src/ui/mod.rs`: **Flicker lirik progresif** — event enrichment parsial tidak lagi mengosongkan `lyric_height_cache`/`cjk_scanned_key` saat teks lirik sama, sehingga tidak ada pindah layout atau pemindaian font berulang di tengah gelombang batch.

### Measured (v0.4.5)

- `cargo fmt --all -- --check`, `cargo test` **133 passed**, dan `cargo clippy --offline --all-targets -- -D warnings` bersih. Biner `--release` Linux `12,070,032 B` (`11,51 MiB`). Clippy target Windows tidak dapat dijalankan lokal karena `x86_64-w64-mingw32-gcc` tidak terpasang; gate Windows tetap di `.github/workflows/release.yml`.
- Wayland `--release` (`/proc/<pid>/smaps_rollup`, 22 s settled): overlay `--demo` **`17,204 kB` RSS / `12,820 kB` PSS** (`3,220 kB` `Pss_Anon`, `9,396 kB` `Pss_File`) dan Settings `--settings` **`20,840 kB` RSS / `13,950 kB` PSS** (`2,404 kB` `Pss_Anon`, `3,728 kB` `Pss_Shmem`, `7,818 kB` `Pss_File`). Target total `< 10 MB` **belum tercapai** karena halaman biner/file dan shm Wayland masih dominan; RSS Windows tidak terukur dari host Linux. Lihat [[02 - Daftar Tugas & Backlog]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-051).

## 2026-12-03

### Added (v0.4.4)

- `src/game_guide.rs`, `src/net.rs`, `src/ui/mod.rs`, `src/ui/icons.rs`, `src/config.rs`, `src/ui/settings.rs`: **Tab `Game Guide` lintas Windows/Linux** — menambah tab baru dengan toggle **`Game Guide tab`** berbadge `NEW`, peta mini Teyvat Genshin Impact dengan filter region/marker, URL peta interaktif AppSample `https://genshin-impact-map.appsample.com/`, aksi buka jendela app/browser dan salin URL, serta pencarian lineup Valorant via YouTube/Web dengan filter agent/map dan fallback. Helper `http_agent()`/`url_encode()` dipakai bersama oleh kalender, Discord, lirik, controls, updater, dan fetch cover Linux. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-050).
- `src/sysmon.rs`, `src/ui/mod.rs`: **Ekspansi Storage seluruh disk** — klik metrik `Storage` pada tab System kini membuka daftar drive per mount (nama, used/total/free, persentase, bar pemakaian) plus agregat `All System Disks`, bukan hanya satu root drive.

### Changed (v0.4.4)

- `src/ui/mod.rs`: **Idle mengikuti tab aktif termasuk fullscreen** — `IslandTab::idle_mode_override()` memetakan `Music→Lyrics`, `Calendar→NextEvent`, `Timer→Pomodoro`, `System→System`, `Battery→Battery`; `Notifications`, `Controls`, `Screenshot`, `Todo`, `Game Guide`, dan `Discord` jatuh ke `Clock`. Auto-hide fullscreen hanya berlaku dari `Overview`, sehingga tab yang dibuka user tetap mempertahankan mode idle-nya saat game/video fullscreen.
- `src/net.rs`, `src/calendar.rs`, `src/controls.rs`, `src/discord.rs`, `src/lyrics.rs`, `src/updater.rs`, `src/platform/{linux,wayland_layer,wayland_settings}.rs`, `src/ui/fonts.rs`, `src/ui/soft_render.rs`: **Optimasi RAM lanjutan** — agent HTTP bersama, `trim_heap()` setelah kerja jaringan/decode sementara, inisialisasi font taskbar ringan, representasi tekstur alpha8/RGBA lebih ramping, serta penyesuaian `SlotPool`/repaint Wayland.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Menaikkan versi rilis **`0.4.3 → 0.4.4`** dan menyiapkan Release Notes dari bagian versi terkait.

### Fixed (v0.4.4)

- `src/platform/mod.rs`, `src/platform/windows.rs`, `src/sysmon.rs`, `src/ui/mod.rs`: **Deteksi FPS game `.exe` Windows** — perluasan `is_game_process()`/`NON_GAME_APPS`, pembacaan judul/kelas window foreground (mengabaikan window overlay sendiri), pemilihan sumber RTSS/DWM untuk game windowed/borderless, dan polling System pill pada kadensi game agar FPS/AVG/MIN-MAX/Frametime tampil, bukan hanya CPU/RAM.
- `src/platform/windows_overlay.rs`, `src/platform/windows_settings.rs`, `src/platform/wayland_layer.rs`, `src/platform/wayland_settings.rs`: **Clipboard & input lintas backend** — routing key/char/focus/`CopyText` lewat helper bersama, pelepasan fokus no-activate di Windows, serta penulisan clipboard via Win32/`wl-copy` untuk tautan guide dan teks Settings.
- `src/sysmon.rs`: **Gate clippy Windows** — menambah alias `DiskUsageSnapshot` untuk tuple agregat storage agar `clippy::type_complexity` tetap bersih di runner Windows (`-D warnings`).

### Measured (v0.4.4)

- `cargo fmt --all -- --check`, `cargo test` **130 passed**, dan `cargo clippy --offline --all-targets -- -D warnings` bersih. Biner `--release` Linux `12,035,216 B` (`11,48 MiB`). Clippy target Windows tidak dapat dijalankan lokal karena `x86_64-w64-mingw32-gcc` tidak terpasang; gate Windows tetap di `.github/workflows/release.yml`.
- Wayland `--release` (`/proc/<pid>/smaps_rollup`, `wayland-1`, 20–25s settled + sampel berulang): overlay `--demo` **`17,888–17,900 kB` RSS / `13,722–13,735 kB` PSS** (`4,312–4,324 kB` `Pss_Anon`, `9,224–9,225 kB` `Pss_File`) dan Settings `--settings` **`20,680 kB` RSS / `13,861–13,862 kB` PSS** (`2,436 kB` `Pss_Anon`, `3,722 kB` `Pss_Shmem`, `7,703–7,704 kB` `Pss_File`). Sampel warm-up bervariasi `15,240 kB` RSS / `11,735 kB` PSS hingga `21,884 kB` / `15,858 kB` saat font/tekstur lazy dan buffer compositor terisi. Target total `< 10 MB` **belum tercapai** karena halaman biner/file dan shm Wayland masih dominan; RSS Windows tidak terukur dari host Linux. Lihat [[02 - Daftar Tugas & Backlog]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-050).

## 2026-12-02

### Fixed

- `src/sysmon.rs`, `src/ui/mod.rs`: **Show FPS saat membuka game** — `effective_idle_mode()` otomatis menampilkan pill `System` saat `system_pill_show_fps_in_games && system_metrics.game_active`, `should_hide_for_fullscreen()` mempertahankan visibilitas island di game ketika `system_pill_show_fps_in_games` aktif, deteksi `game_active` diperluas ke game windowed/borderless dengan beban GPU `>= 12%`, dan worker polling dipercepat ke `500 ms` saat gaming.
- `src/lyrics.rs`: **Fetching lirik lebih cepat** — timeout HTTP diperketat (`3s` connect, `5s` global) dan worker kini mengirim lirik mentah/cache secara langsung (2-stage progressive emission) sebelum melakukan translasi/romanisasi di latar belakang.
- `src/sysmon.rs`, `src/ui/mod.rs`: **Status Processor & brand CPU akurat** — membaca dan men-cache `(cpu_brand, cpu_cores, cpu_threads)` sekali di `Sampler::new()` (Windows Registry `ProcessorNameString` + `GetLogicalProcessorInformationEx`; Linux `/proc/cpuinfo`) dan menampilkan `<brand> · <cores>C/<threads>T` pada tab System.
- `src/sysmon.rs`: **Total storage seluruh drive** — mengganti `read_system_drive_usage()` (drive `C:\` saja) menjadi `read_total_storage_usage()` yang menjumlahkan seluruh `DRIVE_FIXED` lewat `GetLogicalDrives()` + `GetDriveTypeW` + `GetDiskFreeSpaceExW`.
- `src/discord.rs`, `src/calendar.rs`, `src/ui/settings.rs`: **OAuth Discord & Google langsung** — menambah `resolve_discord_oauth_credentials` dan `resolve_google_oauth_credentials` (config → env `LIEBERT_*` → compile-time `option_env!`), menambah scope `userinfo.email` pada Google OAuth, serta tombol `Discord Portal` / `Google Console` borderless saat Client ID belum diisi.

### Added (v0.4.2)

- `src/config.rs`, `src/ui/settings.rs`: **Opsi `Redirect URI` Discord & Google OAuth (Badge `NEW`)** — menambah `discord_redirect_uri` (default `http://127.0.0.1:17420/callback` + Copy/Reset) dan `google_oauth_redirect_uri` opsional (untuk Google Web Client ID + `Copy Web Redirect URI`) dengan badge borderless `NEW` sesuai `AGENTS.md §9`.

### Changed (v0.4.2)

- `src/discord.rs`, `src/calendar.rs`, `src/ui/settings.rs`: **Pemusatan Helper OAuth Loopback & State Async** — berbagi `parse_loopback_redirect_uri`, `bind_loopback_listeners`, `wait_for_oauth_callback`, `generate_pkce_pair`, `extract_oauth_error`, dan `url_encode` lintas Discord & Google OAuth serta mengganti state OAuth UI ganda menjadi satu helper `OAuthBrowserState`.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Menaikkan versi rilis **`0.4.1 → 0.4.2`**. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-049).

### Fixed (v0.4.2)

- `src/lyrics.rs`: **Akurasi Romaji Mengikuti Bahasa Asli** — menghentikan fallback Chinese Pinyin `any_ascii` atas Kanji Jepang (`"YeniQukeru"`), menambah konverter Hangul **Revised Romanization** lokal (`convert_korean_romaji`), menambah `detect_song_source_lang`/`detect_line_source_lang` agar Kanji murni lagu Jepang memakai `sl=ja` (`"Unmei"` bukan Pinyin), dan memakai `fetch_romaji_slice` berindeks `⟪k⟫` untuk Jepang, Cina (`zh-CN`), Thai, Rusia, dan Arab.
- `src/discord.rs`, `src/ui/mod.rs`: **Fix Error `Invalid OAuth2 redirect_uri` & Worker OAuth Overlay** — menghapus port-hopping diam-diam ke `17421..17424`, melakukan bind tepat sesuai `discord_redirect_uri` (dual-stack `localhost`), timeout `120s` + skip `/favicon.ico`, memakai `scope=identify` universal di browser + fallback `AUTHORIZE` lokal IPC, `.http_status_as_error(false)`, dan menjalankan login overlay di background thread.
- `src/calendar.rs`, `src/calendar_types.rs`, `src/ui/settings.rs`: **Fix `"Sign in with Google"` Lintas Standalone & Inline Settings** — menghubungkan penuh `Sign in with Google` & `Disconnect` di `StandaloneSettingsApp` (sebelumnya `calendar_cmd_tx: None` membuat klik tidak melakukan apa-apa di Windows & Wayland `--settings`) maupun `DeferredSettingsState` via `run_google_oauth_flow` PKCE S256, pembacaan email `calendars/primary`, pesan error JSON Google yang jelas, serta sinkronisasi `cal_refresh`.

### Measured (v0.4.2)

- `cargo fmt --all -- --check`, `cargo test` **121 passed**, `cargo clippy --all-targets -- -D warnings` bersih; biner rilis `11,939,728 B` (`11.39 MiB`).
- Wayland `--release` (`/proc/<pid>/smaps_rollup`, `wayland-1`): overlay `--demo` **`19,160 kB` RSS / `13,004 kB` PSS** (`3,676 kB` `Pss_Anon`), Settings `--settings` **`20,804 kB` RSS / `13,745 kB` PSS** (`2,668 kB` `Pss_Anon`). Target total `< 10 MB` masih utang teknis pada `Pss_File` (`9,150 kB` / `7,355 kB`).

### Added (v0.4.1)

- `AGENTS.md`, `src/ui/settings.rs`: **Aturan & Komponen Badge `NEW` pada Settings Baru** — menambah `AGENTS.md` §9 (setiap settingan baru wajib memakai badge `NEW` di sampingnya) serta helper borderless `paint_new_badge`, `setting_toggle_row_new`, dan `setting_field_header_with_badge` mengikuti `readable_accent` pada fitur-fitur terbaru (`Lyrics stage layout (8 options)`, `Show live FPS & frametime in games`, `Keep island visible in fullscreen games`, `Excluded fullscreen apps`, `Auto-link Discord desktop client`).

### Changed (v0.4.1)

- `src/lyrics.rs`: Memanggil `crate::platform::light::trim_heap()` setelah worker mengirim `PlatformEvent::LyricsLoaded` untuk segera melepas buffer sementara TLS/HTTP/JSON ke OS.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Menaikkan versi rilis **`0.4.0 → 0.4.1`** dan memperbarui catatan rilis serta paket Linux. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-048).

### Fixed (v0.4.1)

- `src/ui/mod.rs`, `src/ui/settings.rs`: **Tinggi Penuh Lirik ke Bawah & Hapus Kotak Hitam Lirik** — menghapus gambar persegi `lyrics_backing`/`lyrics_backdrop_zone` beserta toggle `Black lyrics background` dari Settings (tetap menjaga field `Config` untuk kompatibilitas `config.toml`), menghapus wrapper `ui.horizontal` pada `draw_lyrics`, memasang `.min_scrolled_height(pane_h)` + `ui.set_min_height(pane_h)` di `render_music_lyrics_scroller`, menurunkan `dock_h` tab Music ke `16.0 * s`, memakai `ui.available_height()` di `StackedHero`/`CenteredStage`/`MinimalFocus`, dan memperkecil `pad_v` agar lirik memanjang penuh ke bawah kartu lintas 8 layout di Windows dan Linux.
- `src/lyrics.rs`, `src/daemon.rs`, `src/ui/{mod,settings}.rs`: **Perbaikan Total Terjemahan Lirik** — menambahkan batching berindeks `⟪k⟫` (`parse_indexed_translations`) + biseksi rekursif hingga kueri tunggal + retry, fallback endpoint `translate.googleapis.com` → `clients5.google.com`, User-Agent desktop, pemisahan kueri romaji `dt=rm`, dan proteksi agar `enriched_cache` tidak menyimpan hasil gagal; memperbaiki `daemon::request_lyrics_if_needed` (tidak mensyaratkan `show_pill_translation`), re-fetch pada `UiToDaemon::ConfigSaved`, `lyric_fetch_opts` terpusat, reset cache tinggi lirik saat `LyricsLoaded`/`apply_snapshot`, pemindaian font CJK/Thai untuk teks `translation`/`romaji`, deduplikasi subjudul pill, serta mengaktifkan `Target language` di Settings saat mode terjemahan dipilih.

### Measured (v0.4.1)

- `cargo fmt --all -- --check`, `cargo test` **120 passed**, `cargo clippy --all-targets -- -D warnings` bersih; biner rilis `11,903,760 B` (`11.35 MiB`).
- Wayland `--release` (`/proc/<pid>/smaps_rollup`, `wayland-1`): overlay `--demo` **`16,784 kB` RSS / `12,057 kB` PSS** (`3,308 kB` `Pss_Anon` vs `20,212 kB` RSS pada `v0.4.0`), Settings `--settings` **`17,320 kB` RSS / `12,099 kB` PSS** (`2,676 kB` `Pss_Anon` vs `21,348 kB` RSS pada `v0.4.0`). Target `< 10 MB` tetap utang teknis (`Pss_File` `8,571 kB` / `7,569 kB`).

### Fixed (v0.4.0)

- `src/sysmon.rs`: **CI `clippy::dead_code` Fix Windows (`FpsTracker::record_frame_dt`)** — menambah `#[cfg_attr(windows, allow(dead_code))]` pada `record_frame_dt` (khusus dipakai `LinuxDamageWatcher` di Linux sementara Windows memakai `record_sampled`) yang menggagalkan tag `v0.3.9` pada Windows `cargo clippy --all-targets -- -D warnings`. Versi dinaikkan dengan carry-over **`0.3.9 → 0.4.0`** (`Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`). Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-047).

### Added (v0.3.9)

- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: **8 Layout Lirik & Toggle Background Hitam Lirik** — menambah enum `LyricLayout` (8 opsi: `Default`, `Mirrored`, `StackedHero`, `CenteredStage`, `CinemaWide`, `MinimalFocus`, `VinylDeck` dengan piringan hitam berputar & artwork label melingkar ter-rotasi UV, serta `CompactCard`) lengkap dengan pemilih wireframe 2×4 dan toggle **`Black lyrics background`** (`lyrics_black_background`, panel `#000000` dengan kontras teks putih tajam termasuk di mode tema Terang).
- `src/sysmon.rs`, `src/platform/{mod,light,linux,windows}.rs`, `src/config.rs`, `src/ui/{mod,settings}.rs`, `src/ipc.rs`, `src/daemon.rs`: **Idle Pill Mode System & Game FPS Monitor + Exclude Fullscreen Apps** — menambah `IdleDisplayMode::System` (menampilkan `CPU% · RAM%` di desktop dan otomatis mengembang ke `FPS`, `AVG`, `MIN-MAX`, dan `Frametime ms` saat game aktif melalui RTSS/DWM di Windows serta `x11rb` XDamage di Linux), `FullscreenState`, toggle `Keep island visible in fullscreen games`, serta daftar `Excluded fullscreen apps` lengkap dengan tombol `Scan apps` lintas OS (`EnumWindows` Windows; Hyprland/X11 Linux).
- `src/ui/mod.rs`: **Redesign Tab `Tasks` (Todo) 2-Kolom & Grouping Notifikasi** — merombak tab `Tasks` menjadi HUD borderless 2 kolom (kiri: donut ring progres + input quick-add inline + filter `All`/`Active`/`Done` + aksi; kanan: daftar tugas interaktif), serta mengelompokkan riwayat tab `Notifications` per aplikasi (`group_notifications`) ke kartu tumpuk ringkas yang bisa di-expand (`notif_expanded_groups`), di-collapse, di-clear per grup, dan tetap swipe-to-dismiss per item.
- `src/discord.rs`, `src/config.rs`, `src/ui/{settings,mod}.rs`: **Discord Auto-Link & OAuth2 PKCE Login** — menambah `discord_auto_link`, deteksi pipa IPC desktop (Windows named pipes & Linux Standard/Flatpak/Snap/Vesktop), flow OAuth2 PKCE SHA-256 pure-Rust (`127.0.0.1:17420..17424/callback`), tombol `Sign in w/ Discord` / `Logout`, status `@username`, serta kontrol suara nyata (`Mic On`/`Audio`/`Leave`) dan indikator muted/deafened/speaking anggota voice.
- `src/tz.rs`, `src/lyrics.rs`: **Reader TZif Pure-Rust & Romanisasi Kana Hepburn Lokal** — menggantikan crate `chrono-tz` dan `kakasi` dengan pembaca `/usr/share/zoneinfo` pure-Rust (`src/tz.rs`) serta konverter Kana Hepburn lokal + fallback Kanji via Google Translate `dt=rm`.

### Changed (v0.3.9)

- `Cargo.toml`, `src/platform/light.rs`, `src/ui/mod.rs`: **Optimasi Memori & Ukuran Binary** — menghapus crate `chrono-tz`, `kakasi`, dan codec `bmp`/`gif` di `image`, menunda pemuatan font `Emoji`/`Symbols`/`Thai` lewat `extra_fallback_fonts_for`, memangkas resolusi/cache `album_art_blur_tex` saat idle (`trim_heap()`), serta memastikan CJK fallback termuat otomatis saat lirik dirender (`ensure_cjk_fonts_for_lyrics`).
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.3.8 → 0.3.9`**; AppImage (`5,5M`), tar.gz (`5,0M`), dan bundel AUR (`768 B`) dibangun ulang. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-046).

### Fixed (v0.3.9)

- `src/ui/mod.rs`: **Kontras Chevron Samping pada Background Lirik Hitam & Tombol Panel Tasks** — menjaga tombol `<`/`>` di `draw_side_nav` tetap terang terbaca di atas zona lirik `#000000` saat tema Terang, menyelaraskan margin `lyrics_backdrop_zone`, menambah garis vertikal aksen grup notifikasi expanded, dan mencegah text wrap di tombol panel kiri tab Tasks.
- `src/discord.rs`, `src/platform/{light,linux,windows}.rs`, `src/sysmon.rs`: **Stabilisasi Peek Socket Unix & Kompatibilitas Lint/Cross-Compile Windows** — mengganti unstable `UnixStream::peek` dengan `libc::recv(..., MSG_PEEK | MSG_DONTWAIT)`, memperbaiki error konversi `x11rb` reply, serta menambah tanda kurung `let...else` pada `unsafe { OpenProcess(...) }` di Windows.

### Measured (v0.3.9)

- `cargo fmt --all -- --check`, `cargo test` **119 passed**, dan `cargo clippy --all-targets -- -D warnings` bersih; inspeksi visual tangkapan layar `SoftCanvas` (`2×` HiDPI) terverifikasi bebas clip/overlap across seluruh fitur baru.
- Binary release `target/release/liebert-dynamic-island` turun dari **`15,27 MB → 11,86 MB`** (`11.863.056` B; AppImage **`6,5M → 5,5M`**, tar.gz **`6,2M → 5,0M`**). Pengukuran RAM Wayland `--release` (`/proc/<pid>/smaps_rollup`, `wayland-1`): overlay `--demo` (8s) **`20,212 kB` RSS / `14,198 kB` PSS** (`4,832 kB` `Pss_Anon` vs `12,060 kB` pada AppImage `v0.3.8` aktif, `9,144 kB` `Pss_File`), dan Settings `--settings` **`21,348 kB` RSS / `13,822 kB` PSS** (`2,660 kB` `Pss_Anon` turun `49%` vs `5,220 kB` pada `v0.3.8`, `4,050 kB` `Pss_Shmem` tiled `1864×1022`). Target `< 10 MB` total masih belum tercapai karena `Pss_File` halaman kode/rodata binary monolitik (`7,11–9,14 MB`) + SHM permukaan dan dicatat sebagai utang teknis ADR-046. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[02 - Daftar Tugas & Backlog]].

### Added (v0.3.8)

- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: **Customizable Lyrics Album Blur & Dim Scrim** — menambah pengaturan `lyrics_album_blur` (`0–40 px`) dan `lyrics_album_dim` (`0–85%`) di Settings → Lyrics saat full album cover aktif, cache tekstur blur GPU/CPU (`blur_album_cover_rgba`, `album_art_blur_tex`), serta scrim kontras kolom lirik kanan di bawah header `MUSIC`.
- `src/controls.rs`, `src/pomodoro.rs`, `src/ui/mod.rs`: **Controls Wi-Fi Secured Modal Parity & Pomodoro Phase/Adjust Helpers** — menambah `ConnectWifiSecured` (Windows `WlanSetProfile` + `WlanScan` + `Radio::GetRadiosAsync`; Linux `nmcli` `apply_saved_wifi_profiles`), `render_controls_modal` beranimasi (`180 ms` cubic-out open / `130 ms` smoothstep-in close) menutupi penuh `card_rect`, serta `PomodoroTimer::set_phase` dan `add_minutes`.
- `PRODUCT.md`, `DESIGN.md`, `.impeccable/`: Mempersiapkan sistem desain `Asymmetric Precision HUD` (`schemaVersion: 2`) sesuai build akhir v0.3.8.

### Changed (v0.3.8)

- `src/ui/mod.rs`, `src/ui/icons.rs`: **Redesign Notifikasi Hero Split, Tab Overlay & Music Playbar** — mendesain ulang layout notifikasi `Compact` (`372×76`) & `Expanded` (`142` height) dengan Asymmetric Hero Split, melengkapi ke-16 varian `SliderShape` di `paint_shaped_progress_bar` (termasuk `Bolt` bebas miter spike & thumb backing mengikuti `bg_color`), deduplikasi subtitle `resolve_lyric_line_texts`, desain ulang layout & hierarchy tab `Calendar`, `Timer` (ring donut utuh & `"Start Focus"` terpusat), `Controls` (3 tingkat + slider vertikal matte), `Screenshot` (ikon `Crop`/`Record` berbeda & `"Saves to Pictures/Screenshots"`), dan `Discord` (kontrol suara nonaktif tenang saat idle); serta memperbarui vektor `Volume`/`Muted`, crescent `Moon` mesh, `Microphone`, `Headphones`, `Discord`, `Wifi`, dan `Refresh`.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.3.7 → 0.3.8`**; AppImage (`6,5M`), tar.gz (`6,2M`), dan bundel AUR dibangun ulang. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-045).

### Fixed (v0.3.8)

- `src/ui/soft_render.rs`: **Eliminasi Seam Chord Bawah `1 px`** — mengevaluasi ulang `edge_fn` di awal tiap scanline pada `SoftCanvas::rasterize_triangle` sehingga floating-point accumulation drift tidak lagi men-double-blend garis horizontal bawah pill/tile transparan (`translucent_rounded_rect_has_no_double_blended_bottom_seam`).
- `src/controls.rs`: **Fix Night Light Non-GNOME & BlueZ Adapter Auto-Power** — memakai `is_gnome_desktop_env` (`XDG_CURRENT_DESKTOP`) agar Wayland Hyprland/Sway menggunakan `hyprsunset`/`wlsunset`, otomatis menyalakan adapter BlueZ pada `ConnectBluetooth`, serta meng-escape tanda petik pada PowerShell capture fullscreen Windows.

### Measured (v0.3.8)

- `cargo fmt --all`, `cargo test` **111 passed**, `cargo clippy --all-targets -- -D warnings` bersih; Verifikasi Finish Reviewer Verdict Pass menyatakan **`disposition: ship`**. Pengukuran RAM Wayland `--release` (`/proc/<pid>/smaps_rollup`, `wayland-1`): overlay `--demo` **`18,960 kB` RSS / `15,371 kB` PSS** (`4,300 kB` Anonymous/Private_Dirty) dan Settings `--settings` **`22,960 kB` RSS / `16,335 kB` PSS** (`3,728 kB` Anonymous/Private_Dirty). Target `< 10 MB` tetap utang teknis; build & installer Windows diverifikasi oleh GitHub Actions. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[02 - Daftar Tugas & Backlog]].

### Changed (v0.3.7)

- `src/ui/icons.rs`, `src/platform/{windows_settings,wayland_settings}.rs`: **Unified Token & Icon Family** — menambah konstanta ritme spasial 4px (`SP_1..SP_6`), `NeutralRamp::of(is_light)`, serta varian `IconKind::{Sliders, Clock, Minimize, Maximize, Restore}` dengan bobot stroke seragam (`clamp(1.35, 1.75)`) dan perbaikan pasangan ikon (`SettingsTab::Appearance -> Monitor`, `SettingsTab::Features -> Sliders`); tombol CSD Windows (`"_"`, `"[ ]"`, `"X"`) dan Wayland (`"X"`) diganti tombol vektor `icon_button`.
- `src/ui/settings.rs`: **Redesign UI Settings Penuh** — mengganti grid kartu bento tinggi-tetap, kartu header ganda, jam pojok sidebar, efek stipple/blob kaca `paint_settings_material_backdrop`, chip `"NEW"`, serta lencana `"DONE"`/`"ACTIVE"` dengan rel kiri `164 px`, komponen `settings_section`, `setting_row`, `settings_switch`, slider matte kustom + readout tabular `monospace`, serta `segmented_bar` left-to-right di seluruh 9 tab Settings sambil menjaga UI 100% borderless (`Stroke::NONE`) serta mode Light/Dark + 50 preset + Custom Presets.
- `src/ui/mod.rs`, `src/config.rs`: **Redesign Notifikasi Pill/Expanded, Tabs Non-Excluded & Ease-Out Motion** — merapikan popup notifikasi `render_compact`, `render_expanded`, dan `render_notifications_tab` (menghapus pill badge warna aplikasi `app_brand_color` dan frame bertingkat agar tipografi pesan bersih); menata ulang tab `Overview` (hero Clock + Media/Jadwal asimetris + strip utilitas bawah bebas ALL-CAPS), `Todo`, `Calendar`, `Controls` (satu aksen tema aktif), `Screenshot`, `Discord` (`Voice members` + dot vektor pengganti `"●"`), dan `Battery`; serta menyetel transisi `step_spring` (`zeta = 1.0`) tanpa overshoot bounce dan menghapus glow idle maskot di luar pemutaran media. Tab overlay **`Music` (Lyric)**, **`Pomodoro` (Timer)**, dan **`System`** (+ `src/ui/taskbar.rs`) dibiarkan utuh sesuai permintaan.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.3.6 → 0.3.7`**; AppImage, tar.gz, dan bundel AUR dibangun ulang. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-044).

### Measured (v0.3.7)

- `cargo test` **103 passed** (`cargo fmt --all` dan `cargo clippy --all-targets -- -D warnings` bersih; inspeksi visual screenshot `--settings` dan `--demo` di `wayland-1` tanpa overflow/pembalikan RTL). Pengukuran RAM Wayland `--release` (`/proc/<pid>/smaps_rollup`, 4 sampel): Settings `--settings` **`19,020 kB` RSS / `13,800 kB` PSS** (`11,548 kB` Private_Dirty — turun dari `19,940 kB` RSS / `14,775 kB` PSS pada `v0.3.5`), overlay `--demo` **`19,504 kB` RSS / `15,237 kB` PSS** (`14,280 kB` Private_Dirty). Target `< 10 MB` tetap belum tercapai (halaman biner + `Private_Dirty`) dan tercatat sebagai utang teknis; build & installer Windows diverifikasi oleh GitHub Actions. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[02 - Daftar Tugas & Backlog]].

## 2026-12-01

### Fixed (v0.3.6)

- `src/ui/mod.rs`: **CI `clippy::needless_range_loop` Fix (Rust 1.100 Windows & Linux)** — mengganti loop indeks baris di `apply_karaoke_galley_fx` menjadi `gm_lit.rows.iter_mut().enumerate()` yang menyebabkan tag `v0.3.5` gagal di GitHub Actions `Run tests & clippy`. Versi dinaikkan **`0.3.5 → 0.3.6`** untuk rilis ulang ke `main`/`v0.3.6` serta publikasi aset Linux/Windows + Release Notes. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-043).

### Added (v0.3.5)

- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`, `src/platform/{windows_settings,wayland_settings}.rs`: **Light & Dark Mode + 50 Tema Game & ColorHunt** — menambah `ThemeMode::Light` / `ThemeMode::Dark` lintas overlay/expanded/Settings beserta bar CSD Windows & Wayland (`SettingsPalette`, `apply_overlay_visuals`), serta memperluas `THEME_PRESETS` ke 50 palet terkoordinasi (bg, aksen, teks) dari palet game dan ColorHunt.
- `src/config.rs`, `src/ui/settings.rs`: **Custom Presets Theme** — menambah penyimpanan/preview swatch + mode (`CustomTheme { name, mode, bg_color, accent_color, text_color }`), terapkan, dan hapus preset buatan pengguna di Settings.
- `src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: **10 Animasi Karaoke Kustom** — mengimplementasikan `KaraokeAnimation` (`Classic`, `NeonPulse`, `Rainbow`, `Bounce`, `Wave`, `Shake`, `Fire`, `Ice`, `Gold`, `Ghost`) lewat `apply_karaoke_galley_fx` di lirik pill maupun tab Lyrics expanded lintas renderer GPU dan `SoftCanvas`.
- `AGENTS.md`, `.github/workflows/release.yml`: **Aturan Release Notes GitHub** — menambah `AGENTS.md` §6 poin 5 (setiap GitHub Release wajib menyertakan Release Notes terstruktur) dan mengekstrak bagian versi dari `CHANGELOG.md` ke `body_path` di job `publish-release`. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-043).

### Changed (v0.3.5)

- `src/ui/mod.rs`, `src/ui/settings.rs`, `src/ui/taskbar.rs`, `src/platform/{windows_settings,wayland_settings}.rs`: **UI Borderless Menyeluruh** — menghapus seluruh stroke border kartu, tombol, chip toggle, avatar notifikasi, kalender, todo, dan window outline (`rect_stroke`, `window_stroke`, `selection.stroke`, `bg_stroke`, `border_alpha`) di Settings, Expanded/Overlay, dan Taskbar Windows/Linux.
- `src/ui/mod.rs`: **Album Cover Penuh di Tab Lirik** — saat `expanded_lyrics_album_background` aktif, cover mengisi penuh seluruh `card_rect` tab Music/Lyrics (termasuk telinga notch atas lewat `build_notch_surface_mesh_uv`, tetap aktif saat jeda) dengan scrim adaptif gelap/terang.
- `src/ui/settings.rs`: **Tinggi Changelog & Optimasi Header/Backdrop Settings** — memperbesar tinggi kartu & scroll area `Changelogs` Settings → About (`460–480 px`), mengganti `Image::from_bytes` PNG header dengan `paint_mascot` vektor, dan menjarangkan grain Acrylic (`step = 48.0`).
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.3.4 → 0.3.5`**; AppImage, tar.gz, dan bundel AUR dibangun ulang.

### Fixed (v0.3.5)

- `src/ui/mod.rs`: **Warna Background Mode Notch** — memperbaiki konversi `to_srgba_unmultiplied()` di `material_surface_colors` (mencegah double-premultiplication alpha yang menggelapkan `bg_color`), menghapus muddying gelap material & gradasi paksa tab Music agar background Top Notch dan pill selalu mengikuti `bg_color`.
- `src/platform/windows_settings.rs`: **Bug Fullscreen / Maximize Settings Windows** — memperbaiki GDI `HDC` use-after-free di `DibSurface::ensure` (mutasi in-place tanpa men-drop `mem_dc`), mengaktifkan `SetProcessDPIAware()`, mengubah `DWMWA_WINDOW_CORNER_PREFERENCE` (`DWMWCP_DONOTROUND` saat maximize), memakai `ScreenToClient`/`GetClientRect`/`MONITOR_DEFAULTTOPRIMARY` `ptMaxTrackSize`, dan menghapus loop `WM_PAINT` → `InvalidateRect`.

### Measured (v0.3.5)

- `cargo test` **104 passed**; `cargo fmt --all` dan `cargo clippy --all-targets -- -D warnings` bersih. Wayland `--release` (`wayland-1`, `/proc/<pid>/smaps_rollup`, 4s settle, 4 sampel): overlay `--demo` **`18,508–18,512 kB` RSS / `14,171–14,175 kB` PSS** (`13,364–13,368 kB` Private_Dirty), Settings `--settings` **`19,940 kB` RSS / `14,775 kB` PSS** (`12,268 kB` Private_Dirty). Target `< 10 MB` masih belum tercapai dan tercatat sebagai utang teknis; RSS Windows & NSIS diverifikasi lewat CI. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[02 - Daftar Tugas & Backlog]].

## 2026-11-30

### Added (v0.3.4)

- `src/ui/settings.rs`: **Setting Discord Client ID** — kartu `Discord Integration` di tab Features memuat field `Client ID` dan toggle `Show Discord voice tab`; nilainya disimpan ke `config.discord_client_id` dan dipakai worker `src/discord.rs`.
- `src/ui/icons.rs`, `src/ui/settings.rs`: **Tab `Updates` terpisah** — kartu `Updates & Auto Update` dipindah dari Features ke tab Settings baru (`SettingsTab::Updates`) beserta tombol `Check Updates`, `Update to vX`, `Releases Page`, dan kartu `Manual Install`. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-042).

### Fixed (v0.3.4)

- `src/ui/mod.rs`: **Discord kosong** — tombol mic/audio/screen/camera/leave tidak dirender sebelum Client ID diisi; ditampilkan empty state + tombol `Open Settings`, dan worker disinkronkan lewat `UpdateConfig` saat ID berubah.
- `src/ui/mod.rs`: **Latar cover di tab Lyrics** — cover di-center-crop sesuai rasio (tidak lagi melar), opacity dinaikkan, dan diberi scrim gelap agar teks lirik putih tetap terbaca di atas cover terang.
- `src/platform/light.rs`: **Font emoji/Thai** — fallback dasar kini mendaftarkan Segoe UI Emoji/Symbol + Leelawadee UI (Windows) dan Noto Color Emoji + Noto Sans Symbols2 + Noto Sans Thai (Linux); sebelumnya `FontDefinitions::empty()` menghapus coverage emoji bawaan egui sehingga muncul kotak-kotak.

### Changed (v0.3.4)

- `src/ui/mod.rs`: **Animasi popup Controls** — modal Wi-Fi/Bluetooth/Output muncul dengan fade + scale + lift, clip ke permukaannya, nama perangkat panjang di-truncate, dan state modal direset saat pindah tab agar konten tidak keluar dari kartu.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.3.3 → 0.3.4`**; AppImage, tar.gz, dan bundel AUR dibangun ulang.

### Changed (v0.3.3)

- `src/platform/windows_settings.rs`, `src/ui/settings.rs`: Settings Windows maximize/fullscreen fix, ukuran awal `860×580`, sidebar scroll vertikal, dan judul di atas tiap kontrol.
- `src/ui/mod.rs`, `src/controls.rs`, `src/sysmon.rs`, `src/discord.rs`, `src/ui/icons.rs`: Redesign Controls/System/Discord, screenshot auto-hide + auto-download recorder, kartu System 5-card, dan Discord voice tab berbasis IPC lokal.
- `src/ui/mod.rs`: Tombol volume lirik `[-]` / `[Vol %]` / `[+]` sejajar dengan `Progress Slider Shape`.
- `src/updater.rs`, `src/calendar.rs`, `src/calendar_types.rs`, `src/config.rs`, `src/ui/settings.rs`: GitHub Release listener periodik (ETag) dan Google Calendar OAuth 2.0 loopback.

### Measured (v0.3.4)

- `cargo test --offline` **103 passed**; `cargo fmt --all` dan `cargo clippy --offline --all-targets -- -D warnings` bersih. Wayland `--release` (6s settle, 4 sampel): overlay `--demo` **`22,82–23,19 MB` RSS / `17,15–17,58 MB` PSS**, Settings `--settings` **`19,77–19,86 MB` RSS / `14,17–14,24 MB` PSS**. Target total `< 10 MB` masih belum tercapai (halaman executable/rodata mmap tetap dominan); RSS Windows dan NSIS tidak terukur dari host Linux. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[02 - Daftar Tugas & Backlog]].

### Changed (v0.3.2)

- `src/sound.rs`, `assets/new-notification.mp3`, `src/ui/settings.rs`: **Suara notifikasi baru** — bunyi bawaan kini memakai `assets/new-notification.mp3` di Windows (`mciSendStringW`) dan Linux (`pw-play`/`paplay`/fallback). Cache runtime otomatis diganti karena ukuran aset berbeda; teks Settings mengikuti path baru.
- `src/ui/mod.rs`: **Volume slider mengambang di kartu Music** — slider panjang diganti tombol pill; klik membuka slider mengambang di atas tombol, klik tombol lagi atau area luar menutup, dan pindah tab mereset popup. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-041).
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.3.1 → 0.3.2`**.

### Measured (v0.3.2)

- `cargo test --offline` **101 passed**; `fmt`/`clippy` bersih. Wayland `--release` (6s settle, 4 sampel): overlay **`19,33–20,82 MB` RSS / `15,46–17,23 MB` PSS**, Settings **`22,94–23,25 MB` RSS / `16,21–16,52 MB` PSS**. Target total `< 10 MB` masih belum tercapai; RSS Settings lebih tinggi dari sampel v0.3.1 di host ini meski aset suara lebih kecil. Windows RSS/NSIS tetap tidak terukur dari host Linux. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[02 - Daftar Tugas & Backlog]].

### Added (v0.3.1)

- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: **Toggle warna & gambar cover dipisah** — field baru `pill_album_cover_color` mengatur gradient warna pill lirik, sementara `expanded_lyrics_album_background` kini hanya gambar cover di kartu Music expanded. Config lama yang menyalakan toggle gabungan otomatis menyalakan keduanya. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-040).
- `src/ui/settings.rs`: **Badge `NEW` inline** — chip `NEW` kini berada di samping baris setting terkait, bukan di judul kartu.

### Changed (v0.3.1)

- `src/ui/mod.rs`: **Auto width pill-only** — `auto_width` tidak lagi mengubah lebar kartu expanded; Windows permanent canvas tidak lagi dipaksa `720` saat toggle aktif.
- `src/ui/mod.rs`: **Progress bar berbentuk penuh** — `slider_shape` kini di-tile di seluruh playbar lagu (bagian terisi dan belum terisi), bukan hanya knob saat hover.
- `Cargo.toml`, `src/platform/wayland_settings.rs`, `src/platform/windows_settings.rs`, `src/ui/settings.rs`: **Optimasi RAM** — profil release memakai `opt-level = "z"` dan ukuran awal Settings `600×400` di Windows/Wayland/eframe. Biner turun dari `17 MB` ke `15 MB`.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.3.0 → 0.3.1`**; artefak AppImage/tar.gz/AUR dibangun ulang.

### Measured (v0.3.1)

- `cargo test --offline` **100 passed**; `fmt`/`clippy` bersih. Wayland `--release`: overlay **`20,76 MB` RSS / `16,49 MB` PSS**, Settings **`19,24 MB` RSS / `14,25 MB` PSS**. Target total `< 10 MB` masih belum tercapai dan tetap menjadi utang teknis; Windows RSS/NSIS tidak terukur dari host Linux. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[02 - Daftar Tugas & Backlog]].

### Added (v0.3.0)

- `src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: **Swap maskot/cover di pill** — field `swap_pill_mascot_cover` default `false` memindahkan maskot/equalizer ke slot badge dan cover ke ujung seberang pada `IdleDisplayMode::Lyrics`, lintas Windows/Linux. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-039).
- `installer/windows/installer.nsi`: **Checkbox "Launch LIDI"** — halaman akhir MUI2 menambahkan opsi run yang default tidak dicentang (`MUI_FINISHPAGE_RUN_NOTCHECKED`).
- `src/ui/settings.rs`, `assets/liebert-dynamic-island.png`: **Overview maskot tunggal** — seluruh header tab Settings memakai satu thumbnail PNG 256px turunan `assets/maskot-lidi.jpeg` alih-alih enam screenshot; `README.md`, AppImage, AUR, ICO, dan NSIS tetap memakai turunan maskot yang sama.

### Changed (v0.3.0)

- `src/ui/mod.rs`, `src/ui/settings.rs`: **Cover color & image scope** — toggle `expanded_lyrics_album_background` kini juga mewarnai gradient pill lirik dengan `dominant_rgb` cover; gambar cover tetap hanya di separuh kanan kartu Music expanded. `auto_width` pill diperlonggar ke `180–420` logical px agar lirik pendek/panjang benar-benar diikuti.
- `src/ui/mod.rs`, `src/ui/settings.rs`: **Progress slider shape** — `slider_shape` sekarang membentuk knob playbar lagu; dot dock bawah kembali memakai lingkaran biasa dan kartu Settings berganti nama menjadi `Progress Slider Shape`.
- `src/ui/mod.rs`, `src/ui/icons.rs`: **Controls & Screenshot bento** — dua panel besar dengan slider brightness vertikal, popup volume vertikal yang dibuka dari ikon speaker, dan grid ikon capture/record minimalis; state popup ditutup saat pindah tab.
- `src/ui/settings.rs`: **Header kartu title/subtitle** — badge kanan dipindah jadi subtitle di bawah judul, chip `NEW` untuk opsi yang baru diubah, dan deskripsi tiap kontrol tetap dipertahankan.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.2.9 → 0.3.0`**; AppImage, tar.gz, dan bundel AUR dibangun ulang.

### Fixed (v0.3.0)

- `src/platform/windows.rs`: Thumbnail SMTC yang datang setelah poll pertama kini memicu `PlatformEvent::Media` baru; cache tidak menyimpan `None`, jadi cover tidak hilang sampai ganti lagu. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-039).

### Measured (v0.3.0)

- `cargo test --offline` **98 passed**; `cargo fmt --all -- --check` dan `cargo clippy --offline --all-targets -- -D warnings` bersih. Wayland `--release`: overlay `--demo` **`22,07 MB` RSS / `17,53 MB` PSS** (`4,50 MB` Private_Dirty, `12,44 MB` Private_Clean) dan Settings **`18,56 MB` RSS / `14,09 MB` PSS** (`4,04 MB` Private_Dirty, `8,62 MB` Private_Clean). Target total `< 10 MB` masih belum tercapai dan masih tercatat sebagai utang teknis; Windows RSS/NSIS tidak dapat diverifikasi dari host Linux. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[02 - Daftar Tugas & Backlog]].

## 2026-11-29

### Added (v0.2.9)

- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: **Automatic width** — checkbox Settings → Display dengan `auto_width` default `false`; saat aktif, pill musik dan kartu Music mengukur lirik/judul/artist aktif lalu lebar dianimasikan oleh spring yang sudah ada (batas `255–340` pill, `468–720` kartu). `permanent_canvas_size` Windows mengikuti batas `720` agar tidak clipping. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-038).
- `assets/liebert-dynamic-island.png`, `assets/liebert-dynamic-island.ico`, `src/tray.rs`, `src/ui/mod.rs`, `src/main.rs`, `src/ui/settings.rs`, `src/ui/settings_eframe.rs`, `src/platform/windows_settings.rs`, `installer/windows/installer.nsi`, `.github/workflows/release.yml`: **Ikon maskot lintas OS** — JPEG sumber dikonversi jadi PNG 256px untuk tray/viewport/AppImage/AUR dan ICO multi-resolusi untuk NSIS, shortcut, file terpasang, dan Settings native Windows. Ikon viewport di-decode sekali via `OnceLock`. Lihat [[01 - Arsitektur & Spesifikasi]].

### Changed (v0.2.9)

- `src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: **Album cover hanya expanded Music** — toggle `show_pill_album_cover`, `compact_lyrics_album_background`, dan `compact_album_gradient` diganti satu `expanded_lyrics_album_background`; gradient/thumbnail pill dihapus dan cover texture hanya digambar di separuh kanan kartu Music expanded saat playing.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.2.8 → 0.2.9`**; AppImage (`7,9M`), tar.gz, dan bundel AUR `0.2.9` dibangun ulang.

### Fixed (v0.2.9)

- `src/ui/mod.rs`: **Rekam saat fullscreen** — `should_hide_for_fullscreen` kini memeriksa `!controls.recording`, sehingga auto-hide fullscreen tidak memaksa island tetap collapse saat aplikasi yang direkam menjadi foreground. Dua unit test ditambahkan untuk jalur exclusive dan windowed.

### Measured (v0.2.9)

- `cargo test --offline` **98 passed**; `cargo fmt --all -- --check` dan `cargo clippy --offline --all-targets -- -D warnings` bersih. Wayland `--release`: overlay `--demo` **`25,20 MB` RSS / `20,39 MB` PSS** (`18,84 MB` Private_Dirty), Settings **`17,66 MB` RSS / `13,63 MB` PSS** (`3,97 MB` Private_Dirty). Target `< 10 MB` total masih belum tercapai; Windows RSS tidak dapat diukur dari host Linux, dan build NSIS diserahkan ke CI. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[02 - Daftar Tugas & Backlog]].

### Fixed (v0.2.8)

- `src/controls.rs`: Helper `parse_percent_token` kini memakai `#[cfg_attr(not(target_os = "linux"), allow(dead_code))]` sehingga Windows `cargo test --all-targets -- -D warnings` tidak gagal lagi. Job Windows pada run CI `v0.2.7` (`https://github.com/Zahwan316/liebert-dynamic-island/actions/runs/46279373034`) gagal hanya karena `dead_code` ini; Linux sudah bersih. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-037).
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.2.7 → 0.2.8`**; AppImage (`7,8M`), tar.gz (`7,7M`), dan bundel AUR `0.2.8` dibangun ulang.

### Measured (v0.2.8)

- `cargo test --offline` **96 passed**; `cargo fmt --all -- --check` dan `cargo clippy --offline --all-targets -- -D warnings` bersih. Wayland `--release`: overlay `--demo` **`25,61 MB` RSS / `21,60 MB` PSS** (`4,90 MB` Private_Dirty, `15,72 MB` Private_Clean), Settings `--settings` **`17,96 MB` RSS / `14,18 MB` PSS** (`3,94 MB` Private_Dirty, `8,95 MB` Private_Clean). Target `< 10 MB` total masih tertahan `Private_Clean`; Windows RSS tidak dapat diukur dari host Linux. Lihat [[01 - Arsitektur & Spesifikasi]].

### Added (v0.2.7)

- `src/controls.rs`, `src/ui/mod.rs`, `src/ui/icons.rs`: **Quick Controls & Screenshot Tabs (Windows & Linux)** — worker OS-controls asinkron (`256 KiB` stack, polling hanya saat tab aktif) dengan volume/mute, brightness slider pill besar bergaya Android control panel, night light, daftar Wi‑Fi/Bluetooth/audio output yang terbuka saat diklik, capture area/fullscreen, serta rekam area/fullscreen dengan toggle mic/audio-output. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-037).
- `src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: **16 Slider Shape & Opsi Album Art** — `SliderShape` (`Pixel`, `Google`, `Heart`, `Comet`, `Hearts`, `Wave`, `Star`, `Diamond`, `Bolt`, `Circle`, `Ring`, `Spark`, `Bubble`, `Flame`, `Leaf`, `Crown`) dipakai dot dock dan pemilih Settings; toggle album cover di pill, album art sebagai background lirik Compact/Idle, dan slider volume di tab Music.
- `src/ui/settings.rs`, `assets/ui-*.jpg/png`: **Overview Images & Contributors Names-Only** — header tiap tab Settings menampilkan gambar overview sambil mempertahankan teks deskripsi; About mengembalikan daftar kontributor statis `Zahwan316` dan `Gjenius20 / Zjen` **tanpa jumlah commit**.

### Changed (v0.2.7)

- `src/ui/mod.rs`: Timer Pomodoro kini memakai **donut chart berlubang** dengan waktu/phase di kiri dan tombol Start/Pause, Reset, Skip di kanan; panel Controls/Screenshot memakai `ScrollArea` agar tidak terpotong.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.2.6 → 0.2.7`**; artefak AppImage (`7,8M`), tar.gz (`7,7M`), dan bundel AUR `0.2.7` dibangun lokal.

### Measured (v0.2.7)

- `cargo test --offline` **96 passed**; `cargo fmt --all -- --check` dan `cargo clippy --offline --all-targets -- -D warnings` bersih. Pengukuran Wayland `--release`: overlay `--demo` **`25,40 MB` RSS / `21,05 MB` PSS** (`4,99 MB` Private_Dirty), Settings `--settings` **`17,71 MB` RSS / `13,86 MB` PSS** (`3,94 MB` Private_Dirty). Target `< 10 MB` total RSS masih tertahan halaman `Private_Clean` binary/font; pengukuran Windows tidak tersedia di host Linux. Lihat utang teknis ADR-033/034/035/037.

### Fixed (v0.2.6)

- `src/updater.rs`, `src/platform/light.rs`, `src/platform/windows_settings.rs`: **Perbaikan error build Windows pada GitHub Release CI (#9 `v0.2.5`)** — membatasi import `PathBuf` ke `#[cfg(target_os = "linux")]`, melewatkan `HEAP_FLAGS(0)` ke `HeapCompact`, mengganti `egui::Id::new` deprecated menjadi `egui::Id::unique`, memakai `std::ptr::from_ref(&corner).cast::<c_void>()` untuk `DwmSetWindowAttribute`, dan `u64` + range contains pada handler resize `WM_NCHITTEST`/`WM_SIZE`. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-036).

### Changed (v0.2.6)

- `AGENTS.md`: Menambahkan aturan **`§8. GitHub Release CI Error Gate`** (periksa status run `.github/workflows/release.yml` dan perbaiki kegagalan build CI terlebih dahulu sebelum menjalankan request baru).
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.2.5 → 0.2.6`** dan artefak Linux `0.2.6` dibangun.

### Changed (v0.2.5)

- `src/ui/settings.rs`, `src/ui/icons.rs`, `CHANGELOG.md`: **Settings About Diganti Menjadi Changelogs (Windows & Linux)** — bagian daftar commit di tab About dihapus dan diganti tampilan **Changelogs** yang mem-parsing `CHANGELOG.md` terbundel secara malas (`AboutChangelogState`) dengan filter **Latest**, **All Versions**, dropdown lompat versi, dan badge warna per bagian (`Added`, `Changed`, `Fixed`, `Measured`). Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-035).
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Versi dinaikkan **`0.2.4 → 0.2.5`**, AppImage/tar.gz Linux & bundel AUR `0.2.5` dibangun.

### Removed (v0.2.5)

- `build.rs`, `src/git_info.rs`, `src/main.rs`, `.github/workflows/release.yml`: Menghapus build script pembuat indeks commit Git (`git_commits.rs`) serta sinkronisasi branch/commit API GitHub agar build lebih sederhana dan jejak memori/ukuran artefak turun.

### Measured (v0.2.5)

- `cargo fmt --all -- --check` bersih, `cargo test --offline` **90 passed (0 failed)**, `cargo clippy --all-targets -- -D warnings` bersih, `cargo build --release --locked` sukses (`AppImage 7,5M`, `.tar.gz 7,3M` — turun `0,1M` dibanding `v0.2.4`).
- Wayland (`wayland-1`) `--release` (`/proc/<pid>/smaps_rollup`):
  - Overlay `--demo`: aktif **`23,024 kB` (`22,48 MB`) RSS / `18,290 kB` (`17,86 MB`) PSS** (`4,652 kB` Private_Dirty); idle **`23,164 kB` (`22,62 MB`) RSS / `18,446 kB` (`18,01 MB`) PSS** (`4,792 kB` Private_Dirty).
  - Settings `--settings`: **`19,316 kB` (`18,86 MB`) RSS / `14,232 kB` (`13,90 MB`) PSS** (`3,836 kB` Private_Dirty).
  - **Status target `< 10 MB`:** `Private_Dirty` turun ke `4,68 MB` (overlay) & `3,75 MB` (Settings), namun total RSS/PSS masih `> 10 MB` akibat halaman `Private_Clean` binary monolitik/font mmap (`13,05 MB` overlay / `8,39 MB` Settings). Build & runtime Windows tidak diuji lokal karena host Linux tidak memiliki `makensis`, `x86_64-w64-mingw32-gcc`, atau daemon Docker aktif.

### Added (v0.2.4)

- `src/sound.rs`, `assets/notification.mp3`, `src/config.rs`, `src/ui/mod.rs`: **Suara Notifikasi Lintas OS** — aset `assets/notification.mp3` dibundel dan diputar di thread background `128 KiB` ketika notifikasi baru masuk (`notification_sound` default `true`; Win32 `mciSendStringW` di Windows, fallback `pw-play`/`paplay`/`mpg123`/`ffplay`/`mpv`/`gst-play-1.0` di Linux).
- `src/updater.rs`, `src/config.rs`, `src/ui/{mod,settings}.rs`, `src/platform/{wayland_layer,windows_overlay}.rs`: **Auto-Update GitHub Releases & Toggle Settings** — pengecekan rilis `Zahwan316/liebert-dynamic-island`, notifikasi update interaktif di pill/expanded + tombol **Update**, toggle `auto_update`, serta pengunduh/pemasang aset platform (`.AppImage`/`.tar.gz` Linux, `-setup.exe`/`.zip` Windows). Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-034).
- `src/ui/mod.rs`, `src/config.rs`, `src/state.rs`: **Animasi Gooey Drop Notifikasi, Bottom Slider Dots, Hover Dwell & Tab Switch Delay** — `build_gooey_drop_surface_mesh` merender tarikan drop cair untuk notifikasi masuk; `draw_bottom_slider_dots` menampilkan deretan dot bawah saat Expanded yang memunculkan ikon klik tiap tab saat hover; `hover_delay_ms` (`0..=3000 ms`, default `200 ms`) & `tab_switch_delay_ms` (`0..=600 ms`, default `120 ms`) dapat diatur di Settings.
- `build.rs`, `src/git_info.rs`, `.github/workflows/release.yml`, `src/ui/settings.rs`: **Overview Semua Settings & Riwayat Commit Multi-Branch di About** — helper `setting_overview` menjelaskan fungsi setiap kontrol pada semua tab Settings; tab About menampilkan seluruh commit `Zahwan316` (Owner) dan `Gjenius20 / Zjen` (Contributor) dari **semua branch** (`git log --all`, CI `fetch-depth: 0`, plus tombol opsional `Sync GitHub`).

### Changed (v0.2.4)

- `src/ui/icons.rs`, `src/ui/mod.rs`: **Animasi Maskot Saat Play (Hanya Mata Berotasi + Jeda Diam)** — `mascot_music_motion` menahan pose diam `1,25 s` di awal pemutaran dan antar-frasa sebelum patah kiri-kanan; pada `paint_mascot_inner` hanya mata kiri/kanan yang berputar mengelilingi `eye_pivot`, sementara bar equalizer tetap tegak.
- `src/platform/{windows_settings,wayland_settings}.rs`, `src/ui/{settings,settings_eframe}.rs`: **Window Settings Borderless & Responsif** — header/border OS Windows dimatikan (`WS_POPUP | WS_THICKFRAME`, `WM_NCCALCSIZE`, `WM_NCACTIVATE`, `WM_NCHITTEST`, `DWMWA_BORDER_COLOR = DWMWA_COLOR_NONE`, rounded DWM, drag/resize custom bar `32 pt`), batas minimum `380×340`, sidebar berubah menjadi bilah pill horizontal di bawah `580 px`, kolom bento stack di bawah `480 px`, serta slider/baris tombol dibungkus responsif lintas Windows dan Linux.
- `src/platform/{light,wayland_layer,windows_overlay}.rs`: Penambahan `trim_heap()` Windows (`SetProcessWorkingSetSize` + `HeapCompact`) saat hide/shrink serta pembersihan tekstur/cache saat media berhenti atau island collapse (mengembalikan `max_texture_side = 1024` setelah verifikasi runtime Wayland menemukan `512` memicu panic `epaint::TextureAtlas::new` `"Tiny texture atlas"`).
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan **`0.2.3 → 0.2.4`**, AppImage/tar.gz Linux & bundel AUR `0.2.4` dibangun.

### Fixed (v0.2.4)

- `src/ui/mod.rs`: **Centering Header vs Konten** — judul header Expanded dipusatkan penuh terhadap `content_rect`, grid Home memusatkan sisa lebar (`grid_x_offset`), donut & tombol aksi System/Battery/Music judul-artis ikut terpusat konsisten.
- `src/ui/mod.rs`: **Keterbacaan & Layout Notifikasi** — warna badge brand diangkat lewat `readable_brand_color`, teks body memakai `notif_body_color32` ber-kontras tinggi, popup compact diperbesar (`316*s` min lebar, 2 baris wrap), dan kartu tab Notifications (`62*s`) tidak lagi memotong baris deskripsi.

### Measured (v0.2.4)

- `cargo fmt --all -- --check` bersih, `cargo test --offline` **90 passed (0 failed)**, `cargo clippy --all-targets -- -D warnings` bersih, `cargo build --release --locked` sukses.
- Wayland (`wayland-1`) `--release` (`/proc/<pid>/smaps_rollup`):
  - Overlay `--demo`: aktif **`24,016 kB` (`23,45 MB`) RSS / `19,758 kB` (`19,30 MB`) PSS** (`4,732 kB` Private_Dirty); settled idle **`24,164 kB` (`23,60 MB`) RSS / `19,929 kB` (`19,46 MB`) PSS** (`4,880 kB` Private_Dirty).
  - Settings `--settings`: **`19,504 kB` (`19,05 MB`) RSS / `14,906 kB` (`14,56 MB`) PSS** (`3,872 kB` Private_Dirty).
  - **Status target `< 10 MB`:** `Private_Dirty` heap sudah `< 5 MB`, namun total RSS/PSS tetap `> 10 MB` akibat halaman `Private_Clean` binary monolitik/font mmap (`13,8 MB` overlay / `8,85 MB` settings). Build/pengukuran runtime Windows `.exe`/NSIS belum bisa dijalankan lokal di host Linux (tanpa `makensis`/`mingw-w64`/Docker aktif); ditangani workflow CI `.github/workflows/release.yml`.

### Fixed (v0.2.3)

- `src/platform/windows_overlay.rs`, `src/ui/soft_render.rs`, `src/ui/mod.rs`: **Perbaikan lag saat hover di Dynamic Island Windows** — `WM_MOUSEMOVE` kini di-throttle ke `16 ms` (`pointer_dirty` terpisah dari `urgent_redraw`), `UpdateLayeredWindow` melewati update `pt_dst`/`sz` saat geometri tidak berubah, `SoftCanvas::rasterize_aa_quad` menangani quad axis-aligned (solid, gradien vertikal 1D per-baris, dan sampling 2D row-hoisted untuk glyph/album art), `blend_premul_over` melewati blending saat `dst[3] == 0`, dan `acrylic_grain_tile` memakai `TextureOptions::NEAREST`.

### Changed (v0.2.3)

- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: `[profile.release]` memakai `opt-level = 2` untuk vektorisasi loop rasterizer, dan versi dinaikkan ke **`0.2.3`**. `cargo test` **72 passed**, `cargo clippy --all-targets -- -D warnings` bersih, dan `cargo build --release` berhasil.

### Measured (v0.2.3)

- Windows release (`Get-Process`): overlay `--demo` **`39,04 MB` WorkingSet / `13,78 MB` Private**; `--settings` **`17,82 MB` WorkingSet / `5,74 MB` Private**. Target `< 10 MB` tercapai pada Private Bytes Settings, belum tercapai pada WorkingSet maupun Private Bytes overlay.

### Fixed (v0.2.2)

- `src/platform/windows_overlay.rs`, `src/ui/soft_render.rs`: **Perbaikan stuttering saat hover membuka Dynamic Island di Windows** — animasi aktif kini disinkronkan via `DwmFlush()` (bukan `SetTimer(8)` terkuantisasi), `WM_MOUSEMOVE` di-coalesce, `LayeredDib::ensure_capacity` menggunakan ulang DIB tanpa realokasi per-frame selama animasi, dan `SoftCanvas` memakai incremental edge stepping, scanline early-exit, fast path solid opaque, serta fast path tekstur vertikal 1D. Lihat [[01 - Arsitektur & Spesifikasi]].
- `src/ui/mod.rs`: **Perbaikan font lirik musik berbayang** — `render_blurred_aligned_text` kini merender satu pass faded yang tajam tanpa overdraw horizontal `±spread`.
- `src/ui/mod.rs`, `src/ui/icons.rs`: **Perbaikan alignment tombol kontrol media** (`Shuffle`, `Previous`, `Play/Pause`, `Next`, `Repeat`) — memakai `allocate_ui_with_layout(..., Layout::left_to_right(Align::Center))` dengan `item_spacing.x = 0.0` dan jarak eksplisit yang simetris, serta `IconKind::Shuffle` dibuat simetris terhadap pusat.

### Changed (v0.2.2)

- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi dinaikkan ke **`0.2.2`**. `cargo test` **71 passed**, `cargo clippy --all-targets -- -D warnings` bersih, dan `cargo build --release` berhasil.

### Measured (v0.2.2)

- Windows release (`Get-Process`): overlay `--demo` **`45,25 MB` WorkingSet / `13,89 MB` Private**; `--settings` **`24,83 MB` WorkingSet / `5,89 MB` Private**. Target `< 10 MB` tercapai pada Private Bytes Settings, belum tercapai pada WorkingSet maupun Private Bytes overlay.

## 2026-11-28

### Added (v0.2.1)

- `src/ui/icons.rs`, `src/ui/mod.rs`: **Angguk rotate-X ala "neck crack" saat musik diputar** (Windows & Linux) — `MascotMusicMotion` kini membawa sinyal `nod_x`/`pitch_x` yang menggerakkan kepala maskot beberapa derajat pada sumbu X disertai sedikit drop vertikal Around neck pivot, sementara 3-bar EQ, eye-tracking, dan kedip tetap aktif. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-033).
- `src/config.rs`, `src/ui/settings.rs`: **11 preset tema dengan dropdown `select` di Settings** — `ThemePreset` + `THEME_PRESETS` dipilih lewat `egui::ComboBox` (`theme_preset_select`) dengan pratinjau swatch dinamis dan fallback `Custom`.
- `src/sysmon.rs`, `src/ui/settings.rs`, `src/ui/taskbar.rs`: **Telemetri CPU/GPU diperluas** — suhu CPU, suhu GPU, utilisasi GPU, serta VRAM used/total terbaca dari sysfs/`nvidia-smi` (Linux) dan PDH/DXGI/WMI (Windows), dengan cache interval terikat.
- `src/ui/settings.rs`, `src/ui/icons.rs`: **Visualisasi Tasks lebih kaya** — progress bar completion, stripe status aksen/selesai, badge `ACTIVE`/`DONE`, tombol hapus berikon, dan ringkasan `pending · done` di header kartu.

### Changed (v0.2.1)

- `Cargo.toml`, `src/calendar_types.rs`, `src/clock_light.rs`, `src/platform/light.rs`, `src/ui/fonts.rs`, `src/ui/settings_eframe.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Pemisahan modul ringan untuk RAM — `egui`/`epaint` jadi dependensi global langsung, `eframe`/`egui_glow` hanya untuk fallback X11/Linux, tipe kalender/jam dan helper font dipindah ke modul khusus, font perangkat dipindai malas saat picker dibuka, dan worker lirik memakai stack `256 KiB`. `src/main.rs` memanggil `configure_low_ram_allocator()` saat startup.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`, `CHANGELOG.md`: Versi naik ke **`0.2.1`**; AppImage + `.tar.gz` Linux, `.zip` + NSIS Windows, dan bundel AUR dibangun ulang. `cargo fmt --all -- --check`, `cargo test --offline` **83 passed**, `cargo clippy --offline --all-targets -- -D warnings`, dan `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` bersih.

### Fixed (v0.2.1)

- `src/sysmon.rs`: **Deteksi penggunaan disk Linux** — kapasitas diagregasi dari mount nyata via parsing gaya `df` (pseudo filesystem dilewati) dan di-cache terlepas dari toggle aktivitas disk, sehingga used/total tetap dilaporkan meski `taskbar_show_disk` nonaktif.

### Measured (v0.2.1)

- Overlay `--demo` (Xvfb, Docker `rust:slim`, release): **`10,52 MB` RSS (`10516 kB`), `5,80 MB` PSS (`5798 kB`)**; anon/private `1,71 MB`, `RssFile` `8,81 MB`.
- Settings Wayland (`--settings`, Weston headless): **`15,15 MB` RSS (`15152 kB`), `12,32 MB` PSS (`12324 kB`)**; anon/private `2,85 MB`, `RssFile` `10,76 MB`. Settings X11/eframe-Glow masih **`124,34 MB` RSS**.
- **Status target `< 10 MB`:** Belum tercapai pada total RSS untuk Settings dan sedikit di atas ambang pada overlay X11 (`10,52 MB`), meski Pss overlay `5,80 MB` berada di bawah target. Penghalang tetap halaman kode/rodata binary monolitik (`RssFile` ~`8,8–10,8 MB`) dan jalur eframe/Glow X11; Windows RSS belum dapat diukur dari host Linux. Utang teknis tercatat di [[02 - Daftar Tugas & Backlog]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-033).

## 2026-11-27

### Added (v0.2.0)

- `src/ui/icons.rs`, `src/ui/mod.rs`: **Animasi maskot memutar musik (`paint_mascot_music`, `MascotMusicMotion`)** (Windows & Linux) — saat musik aktif diputar, mulut maskot berubah menjadi **3 bar equalizer animasi** (+ kapsul vertikal kanan), mengangguk ke kiri-kanan (`nod_x`), dan melakukan lonjakan pop pembesaran **"yepii"** berkala (`~2,2 s`), sambil tetap menjaga **pelacakan kursor mata** (`eye_offset`) dan **kedip alami** (`eye_open`) di pill musik idle, mode `Mascot`/`Clock`, serta tile Jam tab Home. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-032).
- `src/state.rs`, `src/ui/mod.rs`: **Countdown bar notifikasi mengecil ke tengah** (`IslandState::collapse_remaining_frac` + `render_compact`) — saat popup notifikasi tampil (`Compact`), bar berwarna brand aplikasi di tepi bawah menyusut simetris ke tengah seiring sisa waktu auto-dismiss (dan tertahan penuh saat hover/Expanded).
- `src/ui/mod.rs`: **Slide-to-dismiss pada tab `Notifications`** (`render_notifications_tab` + `notif_swipe`) — geser horizontal kartu notifikasi ke kiri atau kanan melewati ambang batas (`max(48px, 28%)`) menampilkan latar hapus merah + ikon `Close` lalu menghapus notifikasi dari riwayat maupun antrean aktif.
- `src/config.rs`, `src/ui/{mod,settings}.rs`: **Material `Glassmorphism` & peningkatan keterbacaan seluruh mode kaca** (Windows & Linux) — menambah varian kelima `BackgroundMaterial::Glassmorphism` (`theme` bloom dual-orb + specular highlight + border kaca crisp) di Settings (`Theme, Colors & Glass`) maupun pill/expanded overlay; menaikkan floor alpha scrim gelap (`178–224`) serta kecerahan `text_color32`/`muted_color32` pada semua mode kaca (`Acrylic`, `FrostedGlass`, `LiquidGlass`, `Glassmorphism`) agar teks tetap mudah terbaca di wallpaper terang.
- `src/ui/settings.rs`: **Daftar kontributor GitHub pada tab `About`** — menampilkan `Zahwan316` (Creator · 34 commits) dan `Gjenius20` / `Zjen` (Contributor · 8 commits) sesuai riwayat repositori GitHub.

### Changed (v0.2.0)

- `AGENTS.md`, `CHANGELOG.md`, `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Versi dirilis ke **`0.2.0`** dengan aturan carry-over semver dan alur rilis `dev-main` → `main` → changelog + upload GitHub Releases di `AGENTS.md` §6; `CHANGELOG.md` di root dibuat dan aset `AppImage`, `.tar.gz`, Windows `.zip`, NSIS `.exe`, serta `liebert-dynamic-island-aur-0.2.0.tar.gz` disiapkan. `cargo fmt --all -- --check`, `cargo test --offline` **80 passed**, `cargo clippy --offline --all-targets -- -D warnings`, dan `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` bersih.

### Fixed (v0.2.0)

- `src/lyrics.rs`, `src/ui/mod.rs`: **Perbaikan bug lirik tidak sesuai lagu yang diputar** — menyertakan bucket durasi 5 detik ke kunci `raw_cache`/`enriched_cache` (agar pencarian awal saat `duration = 0` tidak mengunci hasil salah ketika durasi asli tiba), memperketat validasi hasil `/api/search` dan fallback `/api/get` (`lrc_candidate_matches`, `titles_match`, toleransi durasi ±25s, kecocokan artis), serta mereset & memvalidasi kecocokan track `(artist, title)` secara case-insensitive saat `PlatformEvent::Media`, `LyricsLoaded`, dan `apply_snapshot`.
- `src/state.rs`, `src/platform/windows.rs`: **Penyembunyian nama website/domain pada notifikasi browser Brave** (`is_brave_app`, `is_web_origin_line`, `strip_brave_origin_from_text`) — membuang origin web seperti `web.whatsapp.com`, `via chat.openai.com`, `youtube.com`, dan akhiran `(<domain>)`/`— <domain>` di jalur Linux D-Bus maupun Windows WinRT sebelum teks diringkas.

### Measured (v0.2.0)

- **Settings Wayland CPU (`--settings`, host Hyprland Linux):** **`18,21 MB` RSS (`18652 kB`), `13,47 MB` PSS (`13792 kB`)**; anon/heap private **`3,33 MB`** (`3412 kB`), binary `RssFile` `8,33 MB` PSS (`8526 kB`), shmem `1,81 MB` PSS, driver GPU `0 kB`.
- **Demo + Overlay Wayland (`--demo`, host Linux saat media CJK aktif):** **`20,01 MB` RSS (`20488 kB`), `16,25 MB` PSS (`16641 kB`)**; anon/heap private **`5,08 MB`** (`5200 kB`, turun dari `5,12 MB`), `NotoSansCJK-Bold`/`Regular` via mmap masing-masing hanya `537 kB` + `375 kB` PSS.
- **Status target `< 10 MB`:** **Belum tercapai pada total RSS/PSS** (meski anon/private `3,33 MB` & `5,08 MB`) karena halaman kode binary monolitik `RssFile` (`9,2–10,7 MB`) masih memuat `eframe`/`egui_glow`/`winit`/`rustls`/`zbus` dalam satu executable. Host Windows RSS belum dapat diukur pada host Linux. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-032) dan [[02 - Daftar Tugas & Backlog]].

### Added (v0.1.13)

- `src/ui/icons.rs`, `src/ui/mod.rs`: **Animasi kedip & glow maskot idle** (Windows & Linux) — `paint_mascot_fx()` menambah dua pass halo cahaya di belakang kapsul maskot putih serta kelenturan kedip alami ~170 ms setiap ~3,6–5,2 detik yang dikendalikan `step_logic` secara event-driven pada pill idle (`IdleDisplayMode::Mascot`/`Clock`/`Minimal`) maupun tile Jam di Home. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-031).
- `src/platform/{mod,linux,windows}.rs`, `src/ui/mod.rs`: **Ikon aplikasi notifikasi & tab `Notifications` independen alignment** (Windows & Linux) — ekstraksi ikon 28×28 RGBA di Linux (`hints["image-data"]`/`"icon_data"`/`"image-path"`/`app_icon`/lookup `.desktop`/tema `hicolor` dengan cache terikat 32 entri) dan Windows (`AppInfo().DisplayInfo().GetLogo` + shared `read_stream_ref_bytes`); tab **`NOTIFICATIONS`** (`IslandTab::Notifications`, `notification_history` max 30 entri) menampilkan riwayat lengkap notifikasi beserta kontrol inline (`Popups`, `DND`, `Test`, `Clear`, `Settings`). Baik Compact, Expanded aktif, maupun tab `Notifications` dipaksa rata kiri (`egui::Align::Min`) dan **tidak** terpengaruh `Config::text_align`.
- `src/ui/mod.rs`: **Komponen Kalender bulanan interaktif di tab Calendar** (`render_calendar_tab`) — tampilan 2 kolom dengan grid bulan 7-kolom `< Month Year >` (cincin hari ini, pill tanggal terpilih, titik indikator tanggal ber-event, klik untuk memfilter event di panel kanan) yang tetap tampil meski URL `.ics` belum diisi.
- `src/ui/icons.rs`, `src/ui/mod.rs`: **Ikon vektor di tab System Monitor** — menambah `IconKind::{Cpu, Memory, Disk, ArrowDown, ArrowUp, Bell, Info}` serta menempelkan ikon ke ring CPU/RAM/Disk dan baris kecepatan Network.
- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: **Material background `Acrylic`, `Frosted Glass`, dan `Liquid Glass` + tab `About`** — menambah enum `BackgroundMaterial::{Solid, Acrylic, FrostedGlass, LiquidGlass}` dengan pemilih pill chip di Settings → Display (`Theme, Colors & Glass`) yang mewarnai latar pill/expanded (berikut tekstur grain 32×32 repeat untuk Acrylic, mist es untuk Frosted Glass, dan kilau Fresnel/meniskus atas-bawah untuk Liquid Glass termasuk pada mode Notch) serta latar dashboard Settings; ditambah tab **`About`** (`SettingsTab::About`) berisi info pembuat (`Zahwan316`), versi (`env!("CARGO_PKG_VERSION")`), URL repo (`Copy URL`), lisensi `GPL-3.0-or-later`, dan profil runtime aktif.

### Changed (v0.1.13)

- `src/ui/mod.rs`: **Perbaikan total layout tab Home Gallery Grid (`render_overview_tab`, tinggi expanded `208*s`), header expanded Bold tanpa garis pemisah, & jam font Bold**:
  - Mengganti widget nested `ui.horizontal`/`right_to_left` di dalam tiap tile Home dengan tata letak `Rect` eksplisit (`gallery_grid_layout` hingga 4×2 / baris akhir rata penuh + `paint_gallery_header_in_rect`) sehingga tidak ada tumpang-tindih atau clipping di Linux maupun Windows.
  - Menghilangkan `ui.separator()` di antara header dan konten saat mode Expanded, memakai `ui_bold_font()` pada judul header expanded (`HOME`, `NOTIFICATIONS`, dll.), judul notifikasi, serta jam (`build_clock_layout_job` & tile Jam Home) — dengan memuat 1 font Bold Latin ringan (~300 KB mmap) pada `apply_configured_fonts_light` tanpa membebani heap dengan font CJK Bold 20 MB.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Versi naik ke **`0.1.13`**; AppImage (`6,4 MB`) + `.tar.gz` (`6,2 MB`) Linux serta `.zip` (`4,2 MB`) + NSIS installer `liebert-dynamic-island-windows-x86_64-setup.exe` (`3,4 MB`) dibangun dan diverifikasi. `cargo fmt --all -- --check`, `cargo test --offline` **77 passed**, `cargo clippy --offline --all-targets -- -D warnings`, dan `cargo clippy --offline --target x86_64-pc-windows-gnu --all-targets -- -D warnings` (Docker `rust:slim` + `gcc-mingw-w64-x86-64` + `nsis`) bersih.

### Measured (v0.1.13)

- **Settings Wayland CPU (`--settings`, host Hyprland Linux):** **`19,58 MB` RSS (`20052 kB`), `13,83 MB` PSS (`14165 kB`)**; anon/heap private tetap rendah **`3,31 MB`** (`3392 kB`), binary `RssFile` `7,97 MB` PSS (`8163 kB`), shmem compositor `2,55 MB` PSS (`2610 kB`), `NotoSans-Regular.ttf` via mmap hanya `38 kB` PSS, dan driver GPU/LLVM **`0 kB`**.
- **Demo + Overlay Wayland (`--demo` settled idle + glow/blink maskot, host Linux):** **`18,95 MB` RSS (`19408 kB`), `15,07 MB` PSS (`15434 kB`)**; anon/heap private **`5,12 MB`** (`5248 kB`), binary `RssFile` `9,80 MB` PSS (`10032 kB`), shmem `0,15 MB` PSS, font Bold `NotoSans-Bold.ttf` via mmap hanya menambah **`71 kB` PSS**.
- **Status target `< 10 MB`:** **Belum tercapai pada total RSS/PSS** (meski private anon/heap sudah `3,31 MB` dan `5,12 MB`). Penghalang struktural tetap pada halaman kode/rodata executable tunggal `RssFile` (`~9,2–10,7 MB`) karena seluruh stack GUI, `eframe`/`egui_glow`/`winit`/`zbus`/`tray-icon`/`rustls` berada di satu binary; pemisahan daemon vs UI binary atau penghapusan jalur `eframe`/GL tetap menjadi syarat untuk menembus `< 10 MB` total RSS. Host Windows RSS belum diukur pada host Linux. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-031) dan [[02 - Daftar Tugas & Backlog]].

### Added (v0.1.12)

- `src/state.rs`: **Sanitasi notifikasi web/markup (`sanitize_notification_text`, `sanitized_notification_item`)** lintas OS untuk menghapus tag HTML/XML (seperti `<a href="...">...</a>`, `<b>`, `<i>`, `<br/>`, tag terpotong `<a href="...`) dan men-decode entitas HTML (`&amp;`, `&lt;`, `&quot;`, `&#x27;`, `&nbsp;`, numerik dec/hex) termasuk markup ter-escape ganda (`&lt;a href=...&gt;`) sambil mempertahankan teks non-HTML seperti `1 < 2`, `<3`, dan alamat `<user@example.com>`. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-030).

### Changed (v0.1.12)

- `src/ui/mod.rs`: **Desain ulang tab Home bergaya Gallery Grid** (`render_overview_tab`, tinggi expanded `Overview` `196*s`) menjadi grid simetris kartu berukuran seragam (`cols = 1/2/3`, 3×2 saat semua modul aktif) dengan `render_gallery_tile_header`, tile visual `Clock` (berikut hero maskot `paint_mascot`), `Music` (artwork thumbnail + lyric + pill bar), `System` (pill meter CPU/RAM/Disk), `Tasks`, `Focus`, `Events`, dan `Battery` opsional untuk melengkapi grid.
- `Cargo.toml`, `src/platform/wayland_settings.rs`: **Task RAM `< 10 MB`** — profile rilis memakai `lto = "fat"` + `opt-level = "z"` (ukuran binary Linux turun `17 MB → 15 MB`, installer NSIS payload turun ke ~9,8 MB uncompressed / ~3,29 MB LZMA) serta inisialisasi SHM `SlotPool` `wayland_settings.rs` dipangkas ke 1× buffer (`byte_len`) dan tumbuh sesuai kebutuhan compositor. Lihat **Measured (v0.1.12)**.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Versi naik ke **`0.1.12`**; AppImage (`6,4 MB`) + `.tar.gz` (`6,1 MB`) Linux serta installer NSIS + zip Windows dibangun ulang. `cargo fmt --all -- --check`, `cargo test` **76 passed**, `cargo clippy --all-targets -- -D warnings`, dan clippy `x86_64-pc-windows-gnu` (Docker `rust:slim`) bersih.

### Fixed (v0.1.12)

- `src/state.rs`, `src/platform/linux.rs`, `src/platform/windows.rs`: Notifikasi WhatsApp Web dan browser (Windows WinRT `ToastGeneric` + Linux D-Bus `Notify` & passive monitor `BecomeMonitor`) kini selalu disanitasi sebelum masuk `IslandState::push_notification`, sehingga tag `<a href=...>` maupun entitas HTML tidak lagi bocor ke UI.

### Measured (v0.1.12)

- **Settings Wayland CPU (`--settings`, host Hyprland Linux):** turun lagi dari `17,63 MB RSS` (`13,05 MB PSS`) → **`16,94 MB` RSS (`17348 kB`), `12,82 MB` PSS (`13124 kB`)**; anon/heap private hanya **`3,30 MB`** (`3380 kB`), binary `RssFile` turun ke `8,90 MB` PSS (`9116 kB`), shmem `1,27 MB` PSS.
- **Demo + Overlay Wayland (`--demo` settled idle + maskot, host Linux):** turun dari `24,63 MB RSS` (`19,36 MB PSS`) → **`18,85 MB` RSS (`19304 kB`), `15,08 MB` PSS (`15447 kB`)**; anon/heap private turun di bawah 5 MB (**`4,98 MB`** / `5096 kB`), binary `RssFile` turun dari `14024 → 10600 kB`.
- **Status target `< 10 MB`:** **Belum tercapai pada total RSS/PSS** (meski anon/private RAM sudah `3,30 MB` dan `4,98 MB`). Penghalang tersisa adalah `RssFile` kode/rodata dari satu executable monolitik (`eframe`/`egui_glow`/`winit`/`rustls`/`zbus`/`tray-icon`); menembus `< 10 MB` total membutuhkan pemisahan executable ringan atau menghapus fallback `eframe`/OpenGL. Host Windows RSS belum dapat diukur dari Linux. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-030) dan [[02 - Daftar Tugas & Backlog]].

### Added (v0.1.11)

- `src/config.rs`, `src/platform/{mod,linux,windows}.rs`, `src/ui/{icons,mod,settings}.rs`, `src/main.rs`: **Maskot idle pelacak kursor** (Windows & Linux). Ditambahkan mode `IdleDisplayMode::Mascot` dan toggle `Config::show_idle_mascot` (default `true`); `icons::paint_mascot()` menggambar wajah kapsul putih minimal (`L` + `I` mata bergerak mengikuti posisi kursor ternormalisasi via Hyprland/X11 `cursor_screen_info` di Linux dan `GetCursorPos` + DPI di Windows, serta mulut kapsul berlubang + kapsul vertikal kecil di kanan). Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-029).
- `src/platform/wayland_settings.rs`, `src/platform/windows_settings.rs`, `src/platform/mod.rs`, `src/ui/settings.rs`: **Renderer Settings CPU murni (`SoftCanvas`)** pada Linux Wayland (`wl_shm` + `xdg_shell` CSD/SSD) dan Windows Win32 (`CreateDIBSection` + `BitBlt`), mempertahankan `eframe` hanya untuk fallback X11 sehingga driver OpenGL/EGL/LLVM tidak lagi dimuat pada proses Settings utama.

### Changed (v0.1.11)

- `src/ui/mod.rs`, `src/ui/icons.rs`: **Tab Home bergaya Bento Grid** (Windows & Linux) dengan kartu metrik membulat dan `paint_pill_bar` chart (CPU, RAM, Disk, Tasks, Calendar/Timer) serta status ringkas bebas teks/ikon berlebih.
- `src/ui/settings.rs`: **Desain ulang dashboard Bento Grid** (Windows & Linux) dengan sidebar ikon + mini-maskot live di kiri, kartu 2 kolom adaptif (`bento_2col` / `bento_card`), pill toggle chip, pill chart indikator baterai/konfigurasi, dan pemindaian font terinstal secara lazy.
- `Cargo.toml`, `Cargo.lock`, `src/ui/mod.rs`, `src/ui/taskbar.rs`, `src/platform/{wayland_layer,windows_overlay}.rs`, `src/main.rs`: **Task RAM `< 10 MB`** — `memmap2::Mmap` (`load_font_blob`) memetakan font sistem secara shareable tanpa menumpuk blob `NotoSansCJK` 19–20 MB ke heap, fitur `default_fonts` `eframe` dinonaktifkan (`apply_configured_fonts_light` menunda pemuatan `LyricsBold` dan taskbar memakai label ASCII `CPU`/`RAM`/`DSK`), batas `max_texture_side` diturunkan dari `2048` ke `1024`, `SlotPool` Wayland menyusut ke 512 KB setelah collapse, dan Settings dipindah ke CPU rasterizer. Lihat **Measured (v0.1.11)**.
- `Cargo.toml`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Versi naik ke **`0.1.11`**; `Liebert_Dynamic_Island-0.1.11-x86_64.AppImage` + `.tar.gz` Linux dan `liebert-dynamic-island-windows-x86_64-setup.exe` + `.zip` Windows (via Docker `rust:slim` + `gcc-mingw-w64-x86-64` + `nsis`) dibangun ulang. `cargo test` **75 passed**, `cargo fmt --all -- --check` bersih, `cargo clippy --all-targets -- -D warnings` bersih, dan `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` bersih.

### Fixed (v0.1.11)

- `src/ui/mod.rs`, `src/platform/linux.rs`: **Perbaikan bug putih lirik karaoke nge-blink** (Windows & Linux) — `paint_karaoke_in_rect` dan `render_wrapped_karaoke` kini memisahkan region clip kiri (putih) dan kanan (redup) secara saling lepas agar tepi anti-aliased tidak double-blend/pop di `p >= 0.999`; `scroll_x` menggunakan lebar galai utuh (bukan `.min(avail_w)`); `PillLyricTransition` melacak `prev_progress` alih-alih melompat ke `1.0`; mundur waktu media `< 750 ms` pada `PlatformEvent::Media` dan `periodic_lock` MPRIS2 disaring agar garis progress tidak berkedip mundur setiap 2,5 detik.
- Live Wayland smoke test & fix `epaint`: batas `max_texture_side` dinaikkan dari `512` ke `1024` karena `epaint::TextureAtlas::new` meng-assert `size[0] >= 1024`.

### Measured (v0.1.11)

- **Settings Wayland CPU (`--settings`, host Hyprland Linux):** turun drastis dari `VmRSS 90,2 MB` / `Pss 78,2 MB` → **`Rss 17,63 MB` (`18052 kB`), `Pss 13,05 MB` (`13363 kB`)**; heap + anon private (`Pss_Anon`/`Private_Dirty`) hanya **`3,51 MB`** (`[heap] 1240 kB` + `[anon] 576 kB`), shmem `memfd` **`1,27 MB` PSS**, dan `libnvidia`/`libLLVM` **0 KB**.
- **Demo + Overlay Wayland (`--demo` settled idle + mascot, host Linux):** turun dari `VmRSS 63,1 MB` / `Pss 59,0 MB` → **`Rss 24,63 MB` (`25220 kB`), `Pss 19,36 MB` (`19824 kB`)**; `Pss_Anon`/`Private_Dirty` hanya **`5,75 MB`**, `NotoSansCJK` via `mmap` hanya memetakan `428 kB` PSS (`Regular`) + `340 kB` PSS (`Bold`) halaman font terpakai.
- **Status target `< 10 MB`:** **Belum tercapai pada total RSS/PSS** (walaupun memori private anon/heap sudah `3,51 MB` dan `5,75 MB`). Penghalang utama kini adalah **halaman kode/rodata binary monolitik** (`RssFile` binary sendiri `9,60 MB` PSS di `--settings` dan `13,70 MB` PSS di `--demo`) karena `eframe`/`egui_glow`/`winit`/`rustls`/`zbus`/`tray-icon` masih dikompilasi ke satu executable 17 MB. RSS Windows belum terukur dari host Linux (Settings Win32 kini juga CPU `BitBlt` bebas GL). Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-029) dan [[02 - Daftar Tugas & Backlog]].

### Added (v0.1.10)

- `src/ui/mod.rs`: **Animasi pergantian tab** (both) untuk next/prev via arrow keyboard, chevron samping, dan click-through Home/tombol Battery. `TabSwitch` menyimpan arah + `Instant`; konten baru masuk dengan fade (180 ms) dan sedikit slide dari sisi navigasi. Hanya meminta repaint cepat selama transisi—idle tidak berubah. Test `tab_transition_slides_in_from_nav_side_and_finishes`. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-028).

### Changed (v0.1.10)

- `src/ui/mod.rs`: Expanded card memakai **satu lebar untuk semua tab** (`468*s`) sehingga perpindahan tab tidak menggeser kartu; header label tab kini benar-benar terpusat di kolomnya, spacer horizontal header dan jam Home dinolkan agar perhitungan centering presisi. Kolom Music kiri/kanan disamakan, lebar wrap lirik dipatok ke kolom agar scrollbar tidak menggeser teks, dan grup transport menghitung gap kelima. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-028).
- `src/ui/settings.rs`: Settings dibuat lebih minimalis (both): judul tab duplikat dihapus, `settings_group()` kini flat tanpa kartu bertingkat, margin panel `14 → 10`, rail tab `120 → 104`, spacing item `8×6 → 6×4`, serta hint/teks penjelas yang berulang dipangkas tanpa menghapus satu pun kontrol.
- `src/ui/mod.rs`: Palet gradient lebih lembut (both): `soft_accent_rgb()` menarik warna album/aksen ke abu netral dan membatasi kecerahan (`≤190`), wash dimulai lebih awal dengan kekuatan `0,55` (dulu `0,85`), rose glow dipaksa diganti highlight netral dingin, dan base pill/dock jadi abu gelap `[10,10,13]` / `[14,15,19]`. Warna donut/status neon juga diredupkan. Test `soft_accent_mutes_loud_colors_without_losing_hue`.
- `src/ui/mod.rs`, `src/ui/settings.rs`: Task RAM — blob font kini di-`Arc`-kan dan dibagikan antarface (menghapus salinan heap byte font), fallback `user_selected_regular_fallback` tidak lagi menyimpan `Vec<u8>` yang tak terpakai, dan launcher Settings Unix memakai `exec` untuk percobaan hardware GL sehingga tidak ada proses launcher tambahan ~7 MB. Lihat **Measured** di bawah.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Versi naik ke **`0.1.10`**; AppImage + tar.gz Linux dan installer + zip Windows dibangun ulang. `cargo test` **74 passed**, `cargo fmt --all -- --check` bersih, `cargo clippy --all-targets -- -D warnings` bersih, clippy Windows-target bersih (Docker `rust:slim` + `gcc-mingw-w64-x86-64`).

### Fixed (v0.1.10)

- `src/ui/mod.rs`: Ruang kosong di atas expanded hilang (both)—inset atas `9*s → 2*s` (kartu musik `10*s → 2*s`) dan separator dipadatkan; ambang `expand_alpha` diturunkan agar konten muncul lebih awal saat kartu membuka. Gutter arrow dan chevron tengah tidak berubah.
- `src/ui/mod.rs`: Jam Home kini menampilkan label zona waktu sebaris (menggantikan placeholder "No music playing" yang memakan satu baris), sehingga info tetap lengkap tanpa baris tambahan.

### Measured (v0.1.10)

- Overlay Wayland/`--demo` (host Linux): `VmRSS 63,1 MB` (63.100 kB), `Pss 59,0 MB`, `RssAnon 46,1 MB`, `RssFile 16,7 MB` — praktis sama dengan baseline sebelum perubahan. Dedup byte font tidak terlihat pada skala ini karena font sistem merupakan `RssFile`/blok heap kecil; Investigasi menunjukkan ~52 MB region anonymous private-dirty milik dependency di luar egui.
- Jendela Settings (host NVIDIA, `VmRSS 90,2 MB`, `Pss 78,2 MB`, `RssFile 67,8 MB`) — turun dari `102,8 MB` terutama karena proses launcher diganti `exec`; tetap didominasi `libnvidia-gpucomp`/`libnvidia-eglcore`/`libLLVM`. RSS Windows tidak terukur dari host Linux.
- **Target `< 10 MB` belum tercapai** untuk overlay maupun Settings. Rincian penghalang dan utang teknis dicatat di [[03 - Catatan Rapat & Keputusan]] (ADR-028) dan [[02 - Daftar Tugas & Backlog]].

### Added (v0.1.9)

- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: Menambah opsi idle **`Battery`** pada `IdleDisplayMode` (Settings → Idle Display & Clock) untuk menampilkan persentase/status baterai di pill saat idle pada Linux dan Windows; jika tidak ada baterai terdeteksi, pill menampilkan `No battery`. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-027).

### Changed (v0.1.9)

- `src/ui/mod.rs`: Layout expanded diberi gutter kiri/kanan mengikuti lebar tombol arrow side-nav sehingga konten tidak lagi tertutup panah; header tab dirapikan (label + settings), dan tab **Home** dibuat lebih minimalis (jam ringkas, baris info lebih padat). Lihat [[01 - Arsitektur & Spesifikasi]].

### Fixed (v0.1.9)

- `src/ui/mod.rs`: Memperbaiki ruang kosong atas pada konten expanded dengan menyelaraskan inset konten ke rect kartu dan gutter arrow (both).

### Added (v0.1.8)

- `src/config.rs`, `src/platform/mod.rs`, `src/platform/windows.rs`, `src/platform/linux.rs`, `src/ui/settings.rs`, `src/daemon.rs`, `src/ui/mod.rs`: **Autostart "Start with OS"** untuk Windows **dan** Linux, tanpa Administrator/root. Windows menulis/ Menghapus nilai HKCU `...\CurrentVersion\Run\LiebertDynamicIsland` memakai API registry `windows 0.62` (`Win32_System_Registry` ditambahkan ke `Cargo.toml`); Linux menulis/menghapus `~/.config/autostart/liebert-dynamic-island.desktop` dengan `Exec` sadar `APPIMAGE` (path AppImage persisten, bukan mount AppDir sementara). Toggle ada di Settings → System → **Startup** dan hanya diterapkan saat nilainya berubah (jalur Settings mandiri, Settings inline, dan `UiToDaemon::ConfigSaved`). `installer/windows/installer.nsi`: uninstaller kini menghapus nilai Run tersebut agar tidak ada entri autostart yatim. Test murni: `windows_autostart_command_quotes_paths_with_spaces`, `desktop_autostart_entry_has_required_keys`, `desktop_exec_escapes_shell_metacharacters`. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-026).
- `src/ui/mod.rs`, `src/ui/settings.rs`, `src/config.rs`: **Tab Battery** baru (both), muncul saat `show_battery = true`, menampilkan donut persentase, status (Charging/Discharging/Full), sisa waktu, dan animasi charging berupa segmen berjalan + titik orbit (`request_repaint_after(33 ms)` hanya saat tab Battery aktif dan sedang charge/full). PC tanpa baterai menampilkan **`No battery detected`** sesuai preferensi pengguna. Settings kini punya 7 tab dengan grup **Battery Tab**, **Device Status**, dan **Low Battery Alerts**.
- `src/platform/linux.rs`: **Fallback notifikasi pasif** untuk Linux. Bila `org.freedesktop.Notifications` sudah dipegang daemon lain (dalam pengujian: quickshell), aplikasi tidak gagal—`BecomeMonitor` (`org.freedesktop.DBus.Monitoring`) memantau method call `Notify`/`CloseNotification` dan meneruskannya ke antrean yang sama dengan listener langsung. `--spike-notifications` kini melaporkan pemilik nama dan mode monitor; status listener tetap `Listening` bila fallback aktif, atau `Error` yang menjelaskan kedua kegagalan bila keduanya tidak tersedia. Test baru `monitored_notify_message_decodes_into_notification` membuktikan dekode method call `Notify` menjadi `NotificationItem`. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-026).

### Changed (v0.1.8)

- `src/ui/mod.rs`: Chart CPU/RAM/Disk di tab System kini **donut chart vektor** (`paint_donut` + `render_stat_donut`) menggantikan progress bar horizontal (both); label disk Linux menjadi `Disk /` dan Windows `Disk C:`. Baris baterai di tab System dipangkas—baterai kini punya tab sendiri dengan tombol lompat cepat.
- `src/ui/mod.rs`: **Ruang arrow kiri/kanan** di expanded disediakan dengan inset konten tengah (`draw_side_nav` tetap menggambar chevron di tengah tepi kartu), sehingga tombol tidak menimpa teks. Tab **Home** lebih rapi: separator + jarak antarbaris yang konsisten, dan tab **Tasks** kini menampilkan `{pending} pending • {done} done`, progress bar, baris kartu dengan latar halus, serta area scroll lebih tinggi (both).
- `src/ui/settings.rs`: Isi panel kanan dikelompokkan—judul tab di atas, lalu `settings_group()` (judul grup → isi) untuk **Startup**, **Taskbar System Monitor**, **Battery Tab**, **Device Status**, dan **Low Battery Alerts**; grup System/Battery lama dirapikan (both).
- `src/sysmon.rs`: Deteksi penyimpanan Linux kini mengagregasi **seluruh filesystem mount nyata** dari `df -P -k` (root + `/home` + `/var`, dll.), bukan hanya `/`; filesystem pseudo (`tmpfs`, `cgroup`, `sysfs`, …) dilewati agar tidak mengacaukan persentase. Cache kapasitas 10 detik dipertahankan. Test: `linux_df_capacity_aggregates_system_mounts_and_skips_pseudo_filesystems`.
- `src/ui/mod.rs`, `src/ui/settings.rs`: Optimasi RAM lanjutan—hash album art dihitung sekali per sidik jari pointer+byte tepi (`album_art_fingerprint`/`album_art_hash`) alih-alih setiap repaint, dan lebar idle clock di-cache per detik tampilan (`clock_width_cache`) agar tidak layout ulang glyph tiap frame. Lihat **Measured** di bawah untuk hasil sebenarnya.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Versi naik ke **`0.1.8`**; AppImage + tar.gz Linux dan installer + zip Windows dibangun ulang. `cargo test` **72 passed**, `cargo clippy --all-targets -- -D warnings` bersih, clippy Windows-target (container Docker) bersih.

### Fixed (v0.1.8)

- `src/platform/linux.rs`: Notifikasi Linux yang "tidak masuk ke Dynamic Island" kini tersampaikan lewat mode monitor pasif tanpa perlu menghentikan daemon notifikasi pengguna; `--spike-notifications` tidak lagi salah melaporkan "free to claim" ketika ada incumbent.
- `README.md`: Catatan troubleshooting Linux diperbarui—cukup pastikan sesi D-Bus tersedia; bila nama dipegang daemon lain, aplikasi otomatis memakai mode monitor (sebelumnya pengguna disuruh menghentikan daemon).

### Measured (v0.1.8)

- Overlay Wayland/`--demo`: `VmRSS 63,1 MB`, `Pss 59,0 MB`, `RssAnon 46,1 MB`, `RssFile 16,6 MB` (proses yang sama, setelah fitur baru). Target **`< 10 MB` belum tercapai**—didominasi halaman kode/font `egui` dan pustaka grafis host yang tersentuh saat startup, bukan oleh alokasi per-frame; cache baru menghapus pekerjaan berulang tetapi tidak mengecilkan resident set secara drastis.
- Jendela Settings pada host NVIDIA tidak diukur ulang pada rilis ini; nilai v0.1.6 (`VmRSS 102,8 MB` / `Pss 69,0 MB`) tetap menjadi rujukan. RSS Windows tidak dapat diukur dari host Linux. Utang teknis target `< 10 MB` tetap terbuka (lihat ADR-023/024/026).

### Added (v0.1.7) — Windows Installer

- `installer/windows/installer.nsi`, `README.md`, `dist/liebert-dynamic-island-windows-x86_64-setup.exe`, `dist/liebert-dynamic-island-windows-x86_64.zip`: Installer Windows **berhasil dibangun di host Linux** memakai container Docker `rust:slim` + `nsis` + `gcc-mingw-w64-x86-64`. Binary di-cross-compile ke `x86_64-pc-windows-gnu`, lalu `makensis -DAPP_VERSION=0.1.7 -DSTAGING_DIR=... -DOUT_FILE=...` menghasilkan installer NSIS per-user (Start Menu + uninstaller). Catatan: di Linux opsi `makensis` memakai `-D`, bukan `/D`; perintah lengkap ditambahkan ke `README.md`.
- Artefak terverifikasi: `dist/liebert-dynamic-island-windows-x86_64-setup.exe` **`4,06 MB`** (SHA256 `204b41f7508d3e591882fd96edd318b8ca252a73ffb18649ee4ba514ddf19b00`), `dist/liebert-dynamic-island-windows-x86_64.zip` **`5,0 MB`**. `file` mengenali installer sebagai `Nullsoft Installer self-extracting archive`, dan `7z l` menunjukkan payload `liebert-dynamic-island.exe`, `LICENSE.md`, `README.md`, serta `uninstall.exe`. Tidak ada perubahan kode Rust pada request ini; keduanya berada di `dist/` yang di-gitignore.

### Changed (v0.1.7)

- `src/ui/mod.rs`: Header mode Expanded kini **hanya** menampilkan tulisan tab aktif dan tombol Settings; strip tab, chevron header, dan toggle Notch/Island dihapus (toggle tetap tersedia di Settings → Display). Navigasi Left/Right sudah tersedia lewat keyboard, dan tombol chevron vektor dipindah ke **tengah tepi kiri/kanan kartu expanded** (`draw_side_nav`, `ui.interact` + `paint_icon`) sehingga tidak mengganggu baris header. Berlaku untuk Linux **dan** Windows karena keduanya memakai `render_island_ui`.
- `src/ui/mod.rs`, `src/ui/settings.rs`: Panel System/Battery menampilkan teks eksplisit **`No battery detected`** bila `/sys/class/power_supply` tidak memiliki baterai (PC desktop), baik di tab System overlay maupun di Settings → System. Bila baterai ada, persentase/status/estimasi waktu tetap ditampilkan seperti sebelumnya.
- `src/sysmon.rs`: Menambah test integrasi ringan `linux_sampler_reads_live_proc_metrics` yang memanggil sampler `/proc` nyata dan memastikan RAM/CPU terbaca, sebagai bukti system monitor Linux bekerja.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Versi naik ke **`0.1.7`**; AppImage + tar.gz Linux dibangun ulang. `cargo test` **67 passed**, clippy Linux + Windows-target bersih. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-025).

### Added (v0.1.6)

- `src/ui/icons.rs`, `src/ui/mod.rs`: Ikon panah kiri/kanan digambar sebagai **vektor** (`ChevronLeft`/`ChevronRight`) dan keduanya menjadi tombol klik yang benar-benar mengganti tab. Sebelumnya teks Unicode `◀ ▶` sering hilang pada instalasi Linux tanpa font yang mencakup U+25C0/U+25B6, sehingga indikator arrow tidak terlihat; tombol vektor juga memberi fallback bagi overlay click-through yang tidak bisa menerima fokus keyboard. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-024).
- `src/platform/mod.rs`: Unit test `decode_album_art_accepts_common_large_cover_resolutions` mendekode cover JPEG `1280×720` (resolusi `maxresdefault` YouTube Music) dan memastikan hasil resize `128×72`, mencegah regresi batas decode.

### Changed (v0.1.6)

- `src/ui/mod.rs`: Layout tab **Music** expanded dikembalikan ke versi sebelum v0.1.5 (kolom cover/now-playing + lirik seperti semula, termasuk thumbnail `≈118 px`) pada Linux **dan** Windows; perubahan lyrics-full-width v0.1.5 dibatalkan.
- `src/ui/mod.rs`: Cache tekstur album art tidak lagi memakai `Arc::as_ptr` sebagai kunci. Kini memakai hash konten (`width`, `height`, `rgba`, `dominant_rgb`) sehingga `Arc` baru dari IPC tidak memicu `tex.set()` berlebih, sekaligus mencegah alamat allocator yang dipakai ulang menyisakan cover lama saat piksel berubah.
- `src/ui/settings.rs`, `Cargo.toml`, `Cargo.lock`: Jendela Settings tetap memakai `eframe` + `Renderer::Glow` (grup kiri/konten kanan dipertahankan), tetapi kini **mencoba software GL lebih dulu** (`egui_glow::HardwareAcceleration::Off`) sebelum jatuh ke `Preferred`. Upaya ini dapat menghindari pemuatan tumpakan driver GPU/LLVM ratusan MB bila konfigurasi EGL software tersedia; bila tidak, launcher secara otomatis memulai ulang dengan GL normal agar UI tetap berfungsi.

### Fixed (v0.1.6)

- `src/platform/mod.rs`: Batas decode album art dikembalikan ke `2048 px` / `16 MiB` (dari `1024 px` / `8 MiB` di v0.1.5). Batas v0.1.5 menolak cover populer `1280×720`/`1400×1400`, dan kegagalan decode tersebut dikunci oleh `ArtCacheState` sehingga cover tidak pernah muncul. Penghematan RAM tetap dipertahankan lewat output `128×128`, bukan dengan menolak sumber gambar yang valid.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Versi dinaikkan ke **`0.1.6`**; AppImage + tar.gz Linux dibangun ulang. `cargo test` **66 passed**, clippy Linux + Windows-target bersih. Installer NSIS final tetap diproduksi CI Windows (`makensis` tidak tersedia di host Linux).

### Measured (v0.1.6)

- Jendela Settings (host Linux dengan driver NVIDIA): `VmRSS 102,8 MB`, `Pss 69,0 MB`; `RssFile ≈80 MB` didominasi `libnvidia-gpucomp`, `libnvidia-eglcore`, dan `libLLVM`. Launcher sendiri hanya `VmRSS 7,3 MB`. Percobaan software GL ditolak glutin pada host ini (`failed to find a matching configuration`, juga dengan `LIBGL_ALWAYS_SOFTWARE=1`/`EGL_PLATFORM=x11|wayland|surfaceless`), sehingga fallback hardware dipakai. **Target `< 10 MB` belum tercapai** untuk jendela Settings; lihat ADR-024.
- Overlay Wayland/Windows tidak berubah dari pengukuran v0.1.5 (`VmRSS ≈23,2 MB`); RSS Windows tidak dapat diukur dari host Linux.

### Added

- `src/sysmon.rs`, `src/battery.rs`, `src/main.rs`, `src/platform/wayland_layer.rs`, `src/platform/windows_overlay.rs`: Mengaktifkan tab **System** di Linux dengan sampler asli tanpa crate baru — CPU dari `/proc/stat`, RAM dari `/proc/meminfo`, disk dari `/proc/diskstats` + `df -P -k /`, jaringan dari `/proc/net/dev`, dan baterai dari `/sys/class/power_supply`. Worker sysmon kini di-spawn pada jalur Wayland layer-shell, klien `--ui` X11/eframe, dan klien overlay Windows; perubahan config diteruskan lewat `SysmonCommand::SetConfig`. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-023).
- `src/ui/mod.rs`, `src/ui/settings.rs`, `src/platform/windows_overlay.rs`, `src/platform/wayland_layer.rs`: Navigasi tab memakai **Left/Right** (wrap mengikuti modul aktif) di Linux dan Windows. Header strip tab atas dihapus — tersisa label tab aktif, tombol ganti Notch/Island, dan tombol Settings. Windows mendaftarkan hotkey `VK_LEFT`/`VK_RIGHT` hanya saat overlay tampil; Wayland memakai `KeyboardInteractivity::OnDemand` + `KeyboardHandler` (`// shortcut: ...`) karena winit/eframe belum memiliki keyboard grab `wlr-layer-shell`.

### Changed

- `src/ui/mod.rs`: Layout Home dipangkas (baris lebih rapat, timezoneBadge benar-benar terpusat), tab Music expanded kini **lyrics-first** (strip now-playing + playbar + kontrol transport, lalu lirik full-width), dan Settings memakai panel kiri bergrup (`Display`, `Lyrics`, `Features`, `System`, `Tasks`, `Calendar`) + panel kanan scrollable alih-alih strip horizontal.
- `src/ui/soft_render.rs`, `src/platform/mod.rs`, `src/platform/linux.rs`, `Cargo.toml`: Optimasi RAM — delta tekstur `egui` dipindahkan (`Arc::get_mut`/`mem::take`) alih-alih di-clone, batas decode album art diturunkan ke `1024 px` / `8 MiB` dengan resize `128×128`, serta fitur `xkbcommon` ditambahkan ke `smithay-client-toolkit` agar keyboard Wayland bekerja.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Versi dinaikkan ke **`0.1.5`**; AppImage + tar.gz Linux dibangun ulang. `cargo test` **65 passed**, `cargo clippy --all-targets -- -D warnings` bersih, dan cross-check `x86_64-pc-windows-gnu` bersih. Installer NSIS final tidak dibangun di host Linux (tanpa `makensis`); workflow CI Windows yang memproduksinya. Lihat [[00 - Dashboard Proyek]].

### Fixed

- `src/sysmon.rs`, `src/battery.rs`: Mengoreksi kalkulasi CPU Linux agar total jiffies mencakup idle (sebelum ini idle dikurangi dua kali) dan konversi satuan baterai sysfs (`time_to_empty_now` µs → detik; `energy_now / power_now` jam → detik), dengan unit test baru.
- `src/ui/soft_render.rs`, `src/platform/wayland_layer.rs`, `src/platform/windows_overlay.rs`: Membuat `full_output` mutable agar delta tekstur dapat dikonsumsi tanpa duplikasi, termasuk jalur taskbar Windows.

### Measured

- Overlay Wayland **`--demo`**: `VmRSS 23,2 MB`, `Pss 19,8 MB`, `RssAnon 7,6 MB` (proses overlay tunggal). Target batas maksimal `30 MB` tercapai, tetapi target idle `< 10 MB` **belum** tercapai karena halaman kode/font `egui` yang tetap tersentuh.
- Fallback X11/eframe: daemon `VmRSS 15,6 MB` + child UI `VmRSS 83,8 MB` (`Pss` gabungan ≈ `84,4 MB`). Jalur ini **belum** memenuhi batas `30 MB`; belum ada overlay X11 berbasis `SoftCanvas` yang setara dengan Wayland/Windows. RSS Windows tidak dapat diukur dari host Linux; penghematan alokasi diterapkan tetapi tidak diklaim terverifikasi.

### Fixed

- `.github/workflows/release.yml`, `installer/windows/installer.nsi`: Memperbaiki kegagalan berulang job Windows pada langkah **Build Windows release binary, zip & installer**. Penyebabnya: NSIS me-resolve path relatif terhadap file skrip (`installer/windows/`), sehingga `File "dist\staging\..."` tidak menemukan binary yang sudah disalin di `dist\staging\` repository root. Workflow kini meneruskan `STAGING_DIR`/`OUT_FILE` **absolut** ke `makensis`, dan default skrip diubah menjadi `..\..\dist\staging` / `..\..\dist\...-setup.exe`. Skrip divalidasi dengan `makensis` (payload dummy) di container Docker; installer asli tetap dibangun CI Windows. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-022).
- `src/platform/mod.rs`, `src/platform/windows.rs`, `src/platform/windows_overlay.rs`, `src/main.rs`: Membersihkan error `clippy` khusus target Windows yang muncul setelah refactor overlay berlapis: helper eframe lama (`overlay_resizable`, `prepare_overlay_rules`, `set_overlay_visible`) ditandai `dead_code` untuk Windows, inisialisasi `BITMAPINFOHEADER` memakai struct literal alih-alih assignment `Default::default()`, parser `--ipc-addr`/`--ipc-sock` memakai `Option::or`, dan `return` berlebih di cabang layered client dihapus. `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` kini bersih.
- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`: Menaikkan versi menjadi **`0.1.4`** sesuai alur rilis standar dan membangun ulang `dist/Liebert_Dynamic_Island-0.1.4-x86_64.AppImage` (7,0 MB) + `dist/liebert-dynamic-island-linux-x86_64.tar.gz` (6,8 MB). `cargo test` 62 passed dan `cargo clippy --all-targets -- -D warnings` bersih.

### Added

- `src/platform/{mod,linux,windows}.rs`, `src/ui/mod.rs`: Menambahkan dukungan huruf **Bold** untuk lirik utama dan daftar lirik lengkap dengan efek blur di mode expanded (**v0.1.3**):
  - Menambahkan keluarga font khusus `LyricsBold` (`apply_configured_fonts`, `platform::bold_fallback_fonts`) dengan penemuan otomatis varian Bold font sistem (`NotoSans-Bold.ttf`/`DejaVuSans-Bold.ttf`/`fc-match sans-serif:bold` di Linux; `segoeuib.ttf`/`arialbd.ttf` + `malgunbd.ttf` di Windows) serta fallback CJK `FontFamilyTarget::All` (`Bold` + `Proportional` + `Monospace`) agar lirik utama di pill maupun kartu Music selalu tampil tebal lintas aksara.
  - Memperbarui kolom kanan `render_music_tab` di mode **Expanded** agar otomatis memicu fetch lirik lagu berjalan (`ensure_lyrics_requested_for_media`), menampilkan **seluruh baris lirik** (`LyricsData::Synced` dan `LyricsData::Plain`) dalam `ScrollArea`, melakukan auto-scroll halus baris aktif ke tengah viewport, serta merender baris **sebelum dan sesudah** baris aktif dengan blur isotropik multi-pass + peluruhan opasitas berbasis jarak (`render_blurred_aligned_text`) yang identik pada `SoftCanvas` (Windows/Wayland) dan OpenGL.

### Fixed

- `src/ui/mod.rs`, `src/battery.rs`, `src/sysmon.rs`, `src/ui/taskbar.rs`, `src/platform/mod.rs`: Memperbaiki tampilan **Idle Clock** dan perataan **`TextAlign::Center`** pada Linux/Windows (**v0.1.3**):
  - Mengganti kalkulasi lebar jam tetap di `target_size` dengan pengukuran lebar aktual `LayoutJob` (`render_island_ui` + estimator awal `estimate_clock_pill_width` dengan digit stabil `stabilized_clock_measure_text`), sehingga lebar pill otomatis menyesuaikan format `12h`/`24h`, detik, dan zona waktu, sementara konten `[dot + jam + tz]` dipusatkan presisi via `render_dot_label(..., Align::Center)` dan monitor width `eframe` membaca `viewport().monitor_size`.
  - Memperbaiki penerapan **`TextAlign::Center`** (serta `Left`/`Right`) di pill mode (`IdleDisplayMode::Lyrics` karaoke & fallback non-karaoke + terjemahan, `NextEvent`, `Minimal`, `render_compact` badge+judul+body) dan mode expanded (`render_expanded` notifikasi multi-baris, `render_overview_tab`, `render_todo_tab`, `render_calendar_tab`, `render_music_tab`, dan `render_wrapped_karaoke` via `LayoutJob::halign` + `galley_draw_pos` beserta 3 unit test baru `clock_width_scales_automatically_and_stabilizes_digits`, `galley_draw_pos_centers_single_and_wrapped_lines_in_column`, dan `apply_configured_fonts_registers_bold_lyrics_family_and_line_resolution`).
  - Memperbaiki warning `clippy` Linux (`question_mark`, `UiControlEvent::ConfigUpdated(Box<Config>)`, dan `#[cfg_attr(not(windows), allow(dead_code))]` pada kode khusus Windows).

### Changed

- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `src/ui/mod.rs`, `README.md`: Menaikkan versi rilis menjadi **`0.1.3`** dan membangun ulang paket Linux (`AppImage` & `.tar.gz`). Lihat [[00 - Dashboard Proyek]], [[01 - Arsitektur & Spesifikasi]], dan [[03 - Catatan Rapat & Keputusan]] (ADR-021).

## 2026-11-26

### Fixed

- `src/platform/linux.rs`, `src/ui/mod.rs`: Memperbaiki bug album cover yang gagal ter-fetch atau gagal tampil pada pemutar musik Linux (**v0.1.2**):
  - Memperbaiki kunci cache album (`ArtCacheState` di `src/platform/linux.rs`) yang sebelumnya mengunci `(title, artist)` walau `mpris:artUrl` masih kosong di poll awal; kini perubahan `art_url` (`None -> Some` atau URL baru) langsung diproses dan kegagalan sementara di-retry otomatis (backoff 2 s / 4 s, hingga 3 percobaan) memakai satu `ureq::Agent` bersama (timeout 6 s).
  - Menambahkan dekoder URI `data:image/...;base64,...` (`decode_data_image_uri`, `decode_base64`) untuk cover inline dari Chromium/Firefox/Electron, dukungan `file://localhost/...` dan path lokal polos `/...` (plus fallback strip `?`/`#`), serta fallback URL Spotify `open.spotify.com/image/*` → `i.scdn.co/image/*` dan header `User-Agent`/`Accept` gambar (+1 unit test di `src/platform/linux.rs`).
  - Memperbaiki `IslandApp::sync_album_art_texture` di `src/ui/mod.rs` agar perubahan `album_art` (`None -> Some` atau `Arc` baru) untuk lagu yang sama selalu memperbarui tekstur UI alih-alih terkunci oleh cache `(artist, title)`.

### Changed

- `AGENTS.md`, `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `src/ui/mod.rs`, `README.md`: Menambahkan fitur decoder `bmp` + `gif` pada crate `image`, mencatat preferensi alur rilis pengguna di `AGENTS.md` (auto bump versi, AppImage/installer, sync docs, auto-push branch aktif), serta menaikkan versi ke **`0.1.2`**. Lihat [[00 - Dashboard Proyek]], [[01 - Arsitektur & Spesifikasi]], dan [[03 - Catatan Rapat & Keputusan]].

### Fixed

- `src/platform/linux.rs`, `src/lyrics.rs`, `src/daemon.rs`, `src/ui/mod.rs`: Memperbaiki bug lirik gagal di-fetch dan gagal tersinkronisasi dengan pemutar musik di Linux (**v0.1.1**):
  - **Pemilihan Player & Parsing Metadata MPRIS2 (`src/platform/linux.rs`):** Memilih bus `org.mpris.MediaPlayer2.*` yang benar-benar sedang `Playing` (atau `Paused` ber-judul, dengan preferensi non-browser / `playerctld` dibanding tab browser menganggur), membaca `mpris:length` dan `Position` untuk varian `i64`/`u64`/`i32`/`u32`/`f64`, mendukung `xesam:artist` bertipe `String` maupun `Array` (plus fallback `xesam:albumArtist`/`xesam:creator` & stem `xesam:url`), serta men-decode percent-encoding `%XX` pada `mpris:artUrl` (`file://`).
  - **Sinkronisasi Timeline & Seeking (`src/platform/linux.rs`, `src/ui/mod.rs`):** Memanggil `org.freedesktop.DBus.Properties.Get(..., "Position")` secara eksplisit setiap `350 ms` saat playback, mencatat `updated_at` sebelum fetch `album_art` HTTP (dan mengambil ulang `Position` bila download cover memakan waktu `> 40 ms`), memakai tracker drift `evaluate_mpris_sync` dengan konfirmasi 2-poll untuk mencegah lompatan mundur pada player step 1 detik sekaligus mengoreksi seek maju/mundur/pause secara langsung, serta memakai `SetPosition(mpris:trackid, target_us)` (fallback `Seek` memakai posisi live terbaru). Posisi interpolasi di `current_playback_ms` turut di-clamp ke `duration_ms`.
  - **Fetch & Ranking LRCLIB (`src/lyrics.rs`, `src/daemon.rs`, `src/ui/mod.rs`):** Menambahkan normalisasi `strip_bracket_noise`/`clean_artist_name`/`primary_artist`/`split_artist_and_title` (kasus YouTube `- Topic`, tag `(Official Video)`/`(feat. ...)`/`| ...`, & multi-artis), mengutamakan hasil `synced_lyrics` bahkan ketika durasi awal `0`, menaikkan timeout HTTP ke `10 s`, memicu ulang request otomatis saat `duration_ms` baru terisi dari `0`, serta menambah tombol **Retry Fetch** pada tab Music saat status `NotFound`.

### Changed

- `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `src/platform/linux.rs`, `src/lyrics.rs`, `src/ui/mod.rs`, `README.md`: Menaikkan versi paket & metadata rilis dari `0.1.0` ke **`0.1.1`** dan memperbarui bundel Linux `Liebert_Dynamic_Island-0.1.1-x86_64.AppImage`. Lihat [[00 - Dashboard Proyek]], [[01 - Arsitektur & Spesifikasi]], dan [[03 - Catatan Rapat & Keputusan]].

### Added

- `src/ui/soft_render.rs`, `src/ui/mod.rs`: Menambahkan rasterizer CPU pure-Rust (`SoftCanvas`, dengan 4 unit test untuk blending premultiplied alpha BGRA/RGBA, aturan diagonal top-left anti-seam, clip-rect HiDPI, dan delta tekstur parsial/free) untuk menghilangkan kebutuhan inisialisasi OpenGL/EGL/WGL dari proses overlay utama. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-018).
- `src/platform/windows_overlay.rs`, `src/platform/mod.rs`, `src/main.rs`: Menambahkan backend overlay native Win32 berbasis `UpdateLayeredWindow` + DIB section top-down 32-bit BGRA (`try_run_layered_direct` & `run_layered_ipc_client`) yang bekerja langsung tanpa `eframe`/OpenGL GPU driver, sementara jendela Settings (`--settings --ipc-addr`) diluncurkan on-demand sebagai child process terpisah yang membebaskan seluruh memorinya saat ditutup. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-018).

### Fixed

- `src/state.rs`, `src/lyrics.rs`, `src/platform/linux.rs`, `src/daemon.rs`, `src/main.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: Memperbaiki seluruh error kompilasi & regresi akibat merge PR #15 (`0c9daa4`):
  - Memindahkan atribut `#[derive(...)]` kembali ke `NotificationItem` dan `LyricWord`; menyatukan batas antrean `MAX_QUEUED_NOTIFICATIONS` serta memulihkan `BoundedCache` (kapasitas 8/8 tanpa cache `NotFound`).
  - Memulihkan `TrayController::new(auto_hide, notch_dock_mode)`, `TrayAction::ToggleDockMode`, `sync_tray`, tanda tangan `is_cursor_in_top_trigger`, dan `detect_fullscreen_state` (`(exclusive, windowed)`).
  - Menyatukan `installed_fonts` (`Option<Vec<InstalledFont>>`) dan `applied_font_name` pada `StandaloneSettingsApp`, mengembalikan `TextAlign`, `PillLyricTransition`, `allow_close` pada `IslandApp::ui` (mencegah deadlock `CancelClose` saat `--ui` menutup diri), serta menghapus kode duplikat hasil merge di `src/ui/mod.rs` & `src/main.rs`.
- `src/platform/wayland_layer.rs`, `src/platform/linux.rs`: Memperbaiki crash dan bug Dynamic Island menghilang pada **Linux Hyprland** sementara ikon tray masih hidup:
  - Mengganti `glutin`/`glow`/`egui_glow` dengan `smithay-client-toolkit` `wl_shm` (`SlotPool` `Argb8888`) + `SoftCanvas`, sehingga kegagalan EGL/NVIDIA `egl-wayland` dan error `wl_surface::invalid_size` akibat commit `set_buffer_scale` sebelum buffer baru hilang total.
  - Menambahkan pemulihan `LayerSurface` otomatis (`WaylandState::create_layer_surface` dengan backoff dan `new_output` wake) ketika compositor mengirim `ZwlrLayerSurfaceV1::Closed` (mis. DPMS sleep, monitor hotplug, atau `hyprctl reload`) alih-alih jatuh ke fallback `eframe` `xdg_toplevel`.
  - Memasang `platform::spawn_fullscreen_watcher` serta `ui::apply_configured_fonts` agar fitur auto-hide fullscreen dan font pilihan ikut berjalan penuh di Wayland.

### Changed

- `Cargo.toml`, `Cargo.lock`, `src/platform/{linux,mod,windows}.rs`, `src/ui/{mod,settings}.rs`: Mengoptimalkan penggunaan RAM & D-Bus di Linux maupun Windows:
  - Menghapus dependensi langsung Linux `glutin`, `egui_glow`, `glow`, dan `raw-window-handle`; binary `--release` (`17 MB`) kini bebas link langsung `libGL`/`libEGL` (`ldd` hanya `libc`/`libm`/`libgcc_s`).
  - Memangkas font eager Linux ke sans + mono (`linux_sans`, `linux_mono`), memuat tepat satu face TTC per `CjkScript` (`[0]` untuk Han/JP, `[1]` untuk Korea), serta meniadakan muatan eager `seguisym.ttf` di Windows dan melepaskan `album_art_tex`/`gradient_tex`/`installed_fonts` ketika musik berhenti / Settings ditutup.
  - Menggunakan ulang proxy D-Bus MPRIS dengan `zbus::proxy::Builder` + `CacheProperties::No` di `spawn_media_listener` dan memanjangkan jeda poll saat pause/tanpa player (`900 ms`/`1200 ms`).
  - Terverifikasi dengan `cargo test` (`48 passed; 0 failed`), `cargo clippy --all-targets -- -D warnings`, headless daemon Linux (`VmRSS: 11.2 MB`, `Pss: 8.5 MB`, `RssAnon: 2.0 MB`), dan packaging Linux (`dist/Liebert_Dynamic_Island-0.1.0-x86_64.AppImage` `7.0 MB` + `.tar.gz` `6.7 MB`). Lihat [[00 - Dashboard Proyek]], [[01 - Arsitektur & Spesifikasi]], dan [[03 - Catatan Rapat & Keputusan]].

### Changed

- `src/main.rs`, `src/daemon.rs`, `src/ipc.rs`, `src/ui/mod.rs`, `src/platform/{mod,windows}.rs`, `src/platform/wayland_layer.rs`, `src/state.rs`, `src/lyrics.rs`, `src/calendar.rs`, `src/pomodoro.rs`: Merefaktor arsitektur menjadi **Daemon + UI On-Demand** — proses utama kini berjalan sebagai daemon headless ringan (`src/daemon.rs`, hanya `TrayController`, listener OS, worker lirik/kalender, `PomodoroTimer`, dan server IPC TCP loopback `127.0.0.1:0` di `src/ipc.rs`) tanpa memuat `eframe`/OpenGL saat idle/tersembunyi. Proses `--ui --ipc-addr <addr>` hanya di-spawn saat dibutuhkan (notifikasi masuk, hover area atas layar, menu tray Settings/Test, atau `auto_hide_when_idle = false`), dan otomatis keluar setelah 1,5 detik tersembunyi untuk membebaskan RAM GPU/OpenGL sepenuhnya.
- `README.md`, `assets/*`: Memperbarui dokumentasi fitur dan menyematkan seluruh galeri preview UI terbaru (`ui-notch-clock.png`, `ui-island-clock.png`, `ui-notch-music.png`, `ui-island-music.png`, `ui-home.jpg` [diperbarui], `ui-music-lyrics.jpg`, `ui-todo.jpg`, `ui-calendar.jpg`, `ui-timer.jpg`, `ui-settings.png`).
- `src/ui/mod.rs`, `src/ui/settings.rs`: Mengoptimalkan frame pacing dan alokasi memori UI — menaikkan refresh karaoke lirik ke `16 ms` (~60 FPS) dan visualizer idle ke `33 ms` (~30 FPS) saat terlihat, menurunkan repaint saat overlay tersembunyi ke `250 ms`, serta menghindari kloning ulang `installed_fonts` dan `calendar_events` setiap frame pada `DeferredSettingsState`.
### Fixed
- `src/ui/settings.rs`, `src/platform/mod.rs`: Memperbaiki kegagalan `clippy` khusus target Windows yang menggagalkan job CI `Build Windows (zip + NSIS installer)`: import `PathBuf` untuk `run_standalone_settings` kini hanya dikompilasi di Linux, varian `FontFamilyTarget` dan field `HoverPollInput::animating` yang memang tidak dipakai di Windows diberi `#[cfg_attr(windows, allow(dead_code))]`, dan `apply_overlay_window_setup` memakai blok ekspresi `#[cfg]` tanpa `return` yang berlebih. `cargo test` (41 passed), `cargo clippy --all-targets -- -D warnings`, serta cross-check `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` semuanya bersih. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]].

### Added
- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: Menambahkan preferensi **`TextAlign`** (`Left` / `Center` / `Right`, default `Left`) dengan tombol pilihan **Text Alignment** di tab **Appearance** Settings. Alignment diterapkan pada lirik idle/kartu musik (termasuk karaoke, romaji, dan terjemahan yang digambar manual), judul/body notifikasi compact & expanded, judul/artis lagu, clock/minimal dot, serta daftar todo/kalendar. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]].
- `packaging/aur/PKGBUILD`, `packaging/aur/.SRCINFO`, `installer/windows/installer.nsi`, `assets/`, `scripts/build-linux-release.sh`: Menambahkan paket AUR (build dari tag `v0.1.0`, pasang binary + `.desktop` + ikon), installer NSIS Windows (shortcut Start Menu & uninstaller), aset desktop/icon bersama, dan skrip kemasan Linux yang menghasilkan `.tar.gz` alongside AppImage. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]] (ADR-017).

### Fixed
- `src/ui/mod.rs`, `src/platform/wayland_layer.rs`: Memperbaiki bug Linux yang membuat aplikasi terasa selalu **force-close**:
  - Root viewport kini membatalkan `close_requested()` dari window manager (`ViewportCommand::CancelClose`); keluar hanya lewat menu **Exit** di tray (`TrayAction::Exit` → `ViewportCommand::Close` di mode eframe, `want_exit` di layer-shell).
  - Saat auto-hide/fullscreen di Linux, jendela tidak lagi disembunyikan (`Visible(false)`) melainkan dikecilkan ke `1×1` seperti layer-shell, sehingga proses tetap hidup dan bisa muncul kembali lewat hover.
  - Compositor yang menutup `wl_surface` layer-shell kini memicu **fallback eframe** (`Err` → `main.rs`) alih-alih dianggap sukses dan menghentikan proses. Lihat [[03 - Catatan Rapat & Keputusan]] (ADR-016).
- `src/platform/wayland_layer.rs`: Mengatasi kebocoran tekstur GPU dengan selalu meneruskan `textures_delta` ke `painter.paint_and_update_textures` walau pill sedang tersembunyi (sebelumnya delta `free` dibuang, sehingga tekstur GL tidak pernah dilepaskan sampai proses mati). Loop Wayland juga kini melewati tessellation/GL saat tidak ada redraw/animasi.
- `src/state.rs`, `src/lyrics.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Membatasi pertumbuhan RAM jangka panjang: antrean notifikasi dibatasi 32 item (FIFO, `MAX_QUEUED_NOTIFICATIONS`), cache lirik mentah/enriched memakai `BoundedCache` (32/64 entri, kunci tanpa `duration_secs` yang sering berubah), key alert kalender dipangkas ke 1 hari, gradient texture cache dikuantisasi, dan pemindaian font hanya dilakukan sekali (sentinel `Option`) agar tidak mengulang walk direktori tiap frame.

### Changed
- `docs/02 - Daftar Tugas & Backlog.md`, `docs/00 - Dashboard Proyek.md`, `docs/01 - Arsitektur & Spesifikasi.md`, `docs/03 - Catatan Rapat & Keputusan.md`: Mencatat fitur alignment, perbaikan daur hidup Linux, dan pembatasan cache. `cargo test` 41 passed & `cargo clippy --all-targets -- -D warnings` bersih.
- `.github/workflows/release.yml`, `scripts/build-appimage.sh`, `README.md`: Job Linux kini memakai `build-linux-release.sh` (AppImage + tar.gz), job Windows memasang NSIS dan menghasilkan `*-setup.exe` di samping `.zip`, serta release mencakup bundel AUR. Tabel instalasi prebuilt dan opsi `text_align` ditambahkan ke README. AppImage & tar.gz dibangun dan diverifikasi lokal; installer Windows dibangun oleh CI.

### Added
- `LICENSE.md`, `Cargo.toml`: Menambahkan berkas lisensi resmi **GNU General Public License v3.0** (`GPL-3.0-or-later`, selaras dengan dependensi `kakasi 0.1`).
- `src/lyrics.rs`, `src/ui/mod.rs`: Menambahkan animasi transisi **fade-up / fade-down** (`240 ms`, cubic ease-out, terklip di dalam baris pill) saat berganti baris lirik dan terjemahan di pill mode (`IdleDisplayMode::Lyrics`: naik ke atas saat maju ke baris berikutnya dan turun ke bawah saat mundur/seek ke baris sebelumnya) beserta unit test `lyric_transition_fades_up_and_down_and_finishes`.
- `.github/workflows/release.yml`: Menambahkan workflow CI/CD GitHub Actions untuk membangun dan menerbitkan release Windows (`x86_64-pc-windows-msvc` `.zip`) dan Linux (`AppImage` + `.tar.gz`) saat push tag `v*` atau `workflow_dispatch`.

### Fixed
- `src/main.rs`, `src/tray.rs`, `src/platform/mod.rs`, `src/platform/linux.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`, `src/ui/icons.rs`: Memperbaiki seluruh error kompilasi, kurung kurawal hilang, dan duplikasi blok hasil merge PR (`#10` & `#12`):
  - `src/platform/mod.rs`, `src/platform/linux.rs`: Menutup blok `pin_window_top_y` & `list_installed_fonts`, memisahkan `detect_overlay_hover` & `is_cursor_in_top_trigger` dari `is_cursor_over_window`, menghapus referensi `linux::position_overlay_window` yang tidak ada, serta menambahkan `spawn_fullscreen_watcher` di Linux (Hyprland IPC).
  - `src/main.rs`, `src/tray.rs`: Memulihkan `TrayAction::ToggleDockMode` & `update_dock_mode` di `TrayController`, menyatukan signature `TrayController::new`, membersihkan channel duplikat di `main()`, serta memilih kanvas permanen di Windows (`permanent_canvas_size`) dan ukuran dinamis di Linux.
  - `src/ui/mod.rs`, `src/ui/icons.rs`: Menutup `apply_configured_fonts`, membersihkan duplikasi kode di `step_logic`, `render_island_ui`, `render_idle`, `render_expanded`, `render_overview_tab`, `render_music_tab`, `render_todo_tab`, `paint_island_surface`, `render_pill_tab`, dan `render_playbar`, menambahkan `IconKind::Timer`, serta menjaga `SETTINGS_WINDOW_TITLE` tersedia di Windows dan Linux.
  - `src/ui/settings.rs`: Menghapus blok tab duplikat tak tertutup di `render_settings_viewport`, meneruskan `installed_fonts` & `font_search` ke `SettingsBodyState` agar pemilih font juga berfungsi di `run_standalone_settings`, serta meneruskan `self.config.accent_color` ke `apply_settings_theme`. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]].

### Changed
- `src/ui/mod.rs`, `src/platform/wayland_layer.rs`: Mengganti interpolasi ukuran linier-eksponensial dengan fisika pegas harmonik teredam ala Dynamic Island macOS (`step_spring`, 4 sub-langkah per frame, kekakuan/redaman X & Y sedikit bertahap untuk efek elastis saat expand/collapse/reveal serta `notch_morph`, clip rect konten saat pantulan, dan interval repaint `6 ms` pada `wlr-layer-shell`). Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]].

### Added

- `src/ui/mod.rs`, `src/platform/windows_overlay.rs`: Menambahkan tab **Sys** (`IslandTab::System`) dan ringkasan CPU/RAM/Battery di tab **Home** pada panel Dynamic Island, memindahkan sinkronisasi `SysmonCommand::SetConfig` ke `sync_runtime_config` agar perubahan dari Settings langsung aktif, serta menjaga overlay taskbar tetap `HWND_TOPMOST`.
- `src/battery.rs`, `src/sysmon.rs`, `src/ui/taskbar.rs`, `src/config.rs`, `src/ui/settings.rs`, `src/platform/windows.rs`, `src/platform/windows_overlay.rs`, `src/platform/mod.rs`, `src/ui/mod.rs`, `src/main.rs`: Menambahkan **Taskbar System Monitor** (CPU via `GetSystemTimes`, RAM via `GlobalMemoryStatusEx`, Disk via `GetDiskFreeSpaceExW` + PDH, Network via `GetIfTable2`) dan **Laptop Battery Support** (`GetSystemPowerStatus` dengan deteksi desktop tanpa baterai, 4 status pengisian, estimasi sisa waktu, serta notifikasi low-battery) lengkap dengan tab **System** di Settings.
- `src/ui/mod.rs`: Menambahkan animasi transisi `visibility_anim` (slide vertikal + fade opacity halus) saat fitur **Auto-hide island when idle** menyembunyikan atau memunculkan kembali pill/notch.
- `src/config.rs`, `src/platform/windows.rs`, `src/platform/mod.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Menambahkan opsi **`hide_in_windowed_fullscreen`** (_"Also hide on windowed fullscreen / maximized apps"_) di Settings di bawah `Hide when a fullscreen app/game is active`, dengan klasifikasi `detect_fullscreen_state` (`exclusive` vs `windowed`) melalui `PlatformEvent::Fullscreen(bool, bool)`.
- `Cargo.toml`: Menambahkan blok `[package.metadata.packager]` (`product-name`, `identifier`, `version`, `out-dir`, `formats = ["nsis", "wix"]`, `resources = ["README.md"]`) untuk packaging installer Windows `.exe` (NSIS) dan `.msi` (WiX) dengan uninstaller bawaan.
- `installer/windows/liebert-dynamic-island.iss`, `installer/windows/install.ps1`, `installer/windows/build-setup.ps1`: Menambahkan skrip setup Windows per-user (`%LOCALAPPDATA%\Programs\Liebert Dynamic Island`, tanpa hak Administrator) berupa konfigurasi Inno Setup 6 (`.iss`), builder `build-setup.ps1`, dan installer/uninstaller PowerShell mandiri `install.ps1` (shortcut Start Menu, opsi Desktop & Autostart `HKCU\...\Run`).
- `src/pomodoro.rs`, `src/config.rs`, `src/main.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Menambahkan fitur **Pomodoro Timer** (`Focus` / `Short Break` / `Long Break`, siklus 4 sesi, countdown di pill idle `IdleDisplayMode::Pomodoro` & otomatis saat `Auto` berjalan, tab `⏱ Timer`, ringkasan di `Overview`, notifikasi selesai fase, serta slider durasi di Settings) beserta 2 unit test di `src/pomodoro.rs`.
- `src/platform/mod.rs`, `src/platform/windows.rs`, `src/platform/linux.rs`, `src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Menambahkan pilihan **Font** di Settings Appearance (`font_name`) yang memindai font terinstal pada perangkat (`list_installed_fonts`, filter pencarian, dan `apply_configured_fonts`).
- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: Menambahkan opsi **`KaraokeLyricMode::Translate`** di Settings sehingga lirik terjemahan dapat dipilih sebagai teks karaoke utama pada idle notch maupun Music Card.

### Fixed

- `src/calendar.rs`: Menambahkan ekspansi event berulang (`RRULE` untuk `DAILY`, `WEEKLY` + `BYDAY`, `MONTHLY`, `YEARLY`, `INTERVAL`, `COUNT`, `UNTIL`, `EXDATE`, `RECURRENCE-ID`, serta dukungan `TZID`) pada `parse_ics_in_range` sehingga jadwal mingguan berulang dari Google Calendar ikut tampil, dan membatasi `upcoming_events` ke **minggu berjalan ini saja** (`current_week_end_utc`).
- `Cargo.toml`, `src/ui/settings.rs`: Mengaktifkan fitur `"clipboard"` pada `eframe` (agar `Ctrl+C`/`Ctrl+V`/`Ctrl+X` di `egui::TextEdit` terhubung ke clipboard OS) serta menambahkan tombol **Copy** pada tab **Google Calendar** di Settings.
- `src/ui/settings.rs`, `src/ui/mod.rs`: Memperbaiki panic `egui` (`egui backend is implemented incorrectly - the user callback was never called`) dan Dynamic Island yang tidak muncul kembali setelah masuk windowed-fullscreen/auto-hide — mengganti `show_viewport_immediate` Settings menjadi `show_viewport_deferred` dengan state bersama `Arc<Mutex<...>>`, mengeluarkan pemanggilan `render_settings_viewport` dari early-return `vis <= 0.005`, dan menjaga jendela `eframe` tetap aktif (`SW_SHOWNOACTIVATE` + transparan & click-through `WS_EX_TRANSPARENT`) alih-alih `SW_HIDE` yang menekan `WM_PAINT`/`RedrawRequested`.
- `src/platform/windows.rs`: Memperbaiki `is_foreground_fullscreen` dan `is_rect_covering_monitor_as_fullscreen` agar jendela **windowed-fullscreen / maximized** (`IsZoomed(hwnd)` atau menutupi penuh `rcWork`/`rcMonitor`, termasuk browser/aplikasi saat taskbar auto-hide) ikut menyembunyikan Dynamic Island ketika `hide_in_fullscreen` aktif.
- `src/ui/mod.rs`: Memperbaiki layout baris lirik idle dari `Layout::top_down` ke `Layout::left_to_right(Align::Center)` agar teks lirik/judul lagu tampil sejajar di samping ikon `♪` dan tidak terpotong di bawah clip-rect.
- `src/ui/mod.rs`: Menghapus blok `paint_island_surface` duplikat pada `render_island_ui` yang sebelumnya menggambar kotak latar penuh di atas kanvas permanen transparan di belakang notch/pill.
- `src/platform/mod.rs`, `src/main.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`, `src/ui/icons.rs`: Merapikan seluruh sisa konflik merge pasca-PR #11 (`pin_window_top_y`, `detect_overlay_hover`, `is_cursor_in_top_trigger`, `apply_configured_fonts`, `paint_island_surface`, serta `render_settings_viewport`) sehingga kompilasi, 32 unit test, dan Clippy bersih kembali.
- `src/ui/mod.rs`, `src/ui/settings.rs`: Memperbaiki pengaturan **Accent** & **Colors** agar `config.bg_color` diterapkan langsung pada state `Idle` maupun `Music Card` (menghapus warna hardcode pada mode notch), memisahkan **Background RGB** (`color_edit_button_srgb`) dengan slider **Background Opacity** agar tidak terdampak premultiplied alpha `Color32`, menyinkronkan tema Settings (`apply_settings_theme` & tombol `Display Mode`) dengan `config.accent_color`, serta menambahkan catatan ketika `dynamic_album_color` aktif saat musik diputar.
- `src/pomodoro.rs`, `src/ui/mod.rs`: Memperbaiki tombol **Reset** Pomodoro agar mengembalikan fase ke `Focus` dengan `completed_focus = 0`, memicu `request_repaint()` langsung saat diklik, serta meratakan posisi baris tombol `Start`/`Reset`/`Skip` tepat di tengah (`allocate_ui_with_layout`).
- `src/ui/mod.rs`: Menambahkan `seam_overlap = 0.75 px` dan meningkatkan segmen kurva pada telinga cekung kiri/kanan di `paint_island_surface` untuk menghilangkan celah subpixel tipis antara telinga notch dan badan pill.
- `src/platform/windows.rs`, `src/state.rs`: Memperbaiki deteksi aplikasi **windowed-fullscreen** & **fullscreen** (`covers_autohide_edge` di `is_rect_covering_monitor_as_fullscreen` untuk aplikasi fullscreen ber-`WS_CAPTION` pada auto-hide taskbar), serta me-reset `idle_since` pada `IslandState::set_fullscreen_active` agar saat keluar fullscreen notch/island muncul mengikuti `auto_hide_delay_secs` di Settings (+1 unit test baru di `src/state.rs`).
- `src/ui/mod.rs`, `src/main.rs`, `src/platform/windows.rs`, `src/platform/mod.rs`: Menghilangkan flicker saat membuka/menutup **Floating Island** dan **Top Notch** dengan kanvas permanen tetap (`permanent_canvas_size` pada `y = 0` tanpa `ViewportCommand::InnerSize`/`OuterPosition` saat animasi) serta toggle click-through Win32 dinamis (`set_overlay_click_through` yang mengatur `WS_EX_LAYERED | WS_EX_TRANSPARENT` di luar area pill).
- `src/platform/windows.rs`, `src/platform/mod.rs`, `src/ui/mod.rs`: Memperbaiki auto-hide fullscreen agar tidak menghapus style `WS_EX_NOACTIVATE`/`WS_POPUP` dan tidak mencuri fokus foreground (`set_overlay_visible` memanggil `ShowWindow(SW_HIDE / SW_SHOWNOACTIVATE)` langsung, menggantikan `ViewportCommand::Visible`), serta menambahkan `DWMWA_EXTENDED_FRAME_BOUNDS` dan ambang batas taskbar `>= 20 px` (`is_rect_covering_monitor_as_fullscreen`) agar jendela maximized dengan auto-hide taskbar Windows 11 tidak salah terdeteksi sebagai fullscreen.
- `src/ui/settings.rs`, `src/ui/mod.rs`: Memperbaiki perataan UI dan alur pengetesan: menyamakan lebar penuh tombol `Display Mode` di Settings, memperpendek label checkbox notifikasi agar tombol `"Send Test Notification"` tidak terpotong di lebar jendela `450 px`, serta auto-unpause di `push_test_notification` agar tes popup selalu tampil.

### Changed

- `src/platform/mod.rs`, `src/platform/windows.rs`, `src/ui/mod.rs`, `src/lyrics.rs`, `src/calendar.rs`, `src/state.rs`, `src/main.rs`, `Cargo.toml`: Optimasi RAM & performa — pemuatan font CJK per-script (`CjkScript::JapaneseOrHan` vs `Korean`, hemat ~10–13 MB saat lagu JP/KR), `LyricsData` berbasis `Arc<[T]>` + cache FIFO terikat `8` entri tanpa cache `NotFound` + batas HTTP `512 KiB`, batas decode `AlbumArt` (`2048×2048` / `16 MiB` + `into_rgba8()`), batas ICS `2 MiB` + retensi `[-1d..+90d]` + `upcoming_events` tanpa kloning, batas antrean notifikasi `32` item & `body <= 2000` byte, `panic = "abort"` di `[profile.release]`, serta perbaikan argumen `TrayController::new` pada cabang Wayland Linux.
- `README.md`: Menyusun ulang dokumentasi lengkap proyek menggunakan skill `readme` (Table of Contents, Tech Stack, Prerequisites, Getting Started, Architecture & Data Flow, tabel lengkap `config.toml`, Commands, Testing, Packaging, dan Troubleshooting) sambil mempertahankan preview gambar UI & Settings.
- `README.md`: Menambahkan bagian preview gambar **UI** dan **Settings** di bagian atas README.
- `README.md`: Memperbarui tabel konfigurasi (`hide_in_windowed_fullscreen`), struktur modul (`src/ui/icons.rs`), profil release (`codegen-units = 1`), dan instruksi packaging installer Windows via `cargo-packager`.
- `Cargo.toml`, `src/platform/mod.rs`, `src/platform/windows.rs`, `src/platform/linux.rs`, `src/ui/mod.rs`: Mengoptimalkan alokasi heap & hot-path rendering dengan berbagi buffer `AlbumArt` via `Arc<AlbumArt>` (zero-copy 102 KB antar thread & frame), menghapus `self.media.clone()` / `self.state.active.clone()` / `ui.painter().clone()` per-frame di `render_idle`, `render_expanded`, `render_music_tab`, dan `render_centered_truncated_text`, serta menambahkan `codegen-units = 1` pada `[profile.release]`.
- `README.md`: Memperbarui dokumentasi utama proyek agar mencerminkan arsitektur, dependensi, fitur (Notch/Floating Island, Karaoke/Romaji/Translate, Pomodoro, Font Picker, Todo, Google Calendar), konfigurasi `config.toml`, CLI flags, dan perintah test/lint aktual.
- `src/ui/mod.rs`: Mengganti ikon karakter dengan ikon vektor geometris presisi (`paint_vector_icon` untuk `⚙`, `▶`, `⏸`, `⏮`, `⏭`), menyamakan tinggi tombol/tab header (`24 * scale`), menambahkan `render_dot_label` (dot geometris + centerline teks) untuk mode idle Clock/Minimal, meratakan kotak `♪` pada mode idle Lyrics, serta memusatkan dan memangkas judul/artis Music Card dengan `render_centered_truncated_text` / `truncate_with_ellipsis` (+2 unit test baru di `src/ui/mod.rs` & `src/platform/windows.rs`).
- `src/ui/settings.rs`: Memindahkan dan mempertegas tombol pilihan **Display Mode** (**Top Notch (Seamless Top)** vs **Floating Dynamic Island**) + `Top Offset (px)` ke paling atas tab Appearance Settings dengan frame aksen aktif agar langsung terlihat dan mudah diakses.

### Fixed

- `src/platform/windows.rs`: Menambahkan Win32 subclass `overlay_wndproc` (`GWLP_WNDPROC`) yang memotong `WM_NCCALCSIZE` untuk menghilangkan garis tipis `1 px` di atas window borderless `winit`.
- `Cargo.toml`, `src/platform/windows.rs`, `src/platform/mod.rs`, `src/main.rs`, `src/ui/mod.rs`: Mengaktifkan `Win32_UI_Shell` (`SHQueryUserNotificationState`), `GetAncestor(GA_ROOT)`, serta background thread `spawn_fullscreen_watcher` (`250 ms` + `PlatformEvent::Fullscreen` + `on_wake()`) agar auto-hide/restore saat fullscreen selalu bereaksi meski overlay sedang `Visible(false)`.

### Changed (Earlier)

- `src/tray.rs`, `src/main.rs`, `src/ui/mod.rs`: Membatasi pergantian mode tampilan (**Top Notch** ↔ **Floating Island**) hanya melalui menu **Settings** (`Display Mode`), menghapus tombol switch mode di header expanded island dan menu system tray.
- `src/ui/mod.rs`: Merapikan seluruh perataan ikon & elemen antarmuka dengan helper `render_icon_button` (ikon terpusat secara matematis pada `Align2::CENTER_CENTER` untuk `⚙`, kontrol transport musik `🔀`/`⏮`/`▶`/`⏭`/`🔁`, & tombol `×`), `LayoutJob` terpusat untuk clock/minimal idle notch, vertical centering di `render_karaoke_line`, kolom ikon tetap `render_overview_summary_row`, timestamp simetris `render_playbar`, serta baris seragam pada tab Todo dan Calendar.

### Fixed

- `src/state.rs`, `src/platform/windows.rs`, `src/platform/mod.rs`, `src/ui/mod.rs`: Memperbaiki mode `hide_in_fullscreen` agar menyembunyikan island saat `Idle`, namun tetap memunculkan popup notifikasi ke atas layar (`should_be_visible` mengecek `self.active.is_none()`, `raise_overlay_topmost` memanggil `SetWindowPos(HWND_TOPMOST)` saat tampil, serta toleransi `2 px` pada deteksi fullscreen borderless), lalu kembali bersembunyi setelah notifikasi ditutup.

## 2026-11-25

### Fixed

- `Cargo.toml`, `Cargo.lock`: Mengganti `tray-icon` ke `default-features = false, features = ["ksni"]` untuk mengatasi panic startup di Linux/Hyprland (`GTK has not been initialized. Call gtk::init first`) sekaligus menghilangkan ketergantungan runtime GTK3/libappindicator. Lihat [[03 - Catatan Rapat & Keputusan]].
- `src/main.rs`, `src/platform/mod.rs`, `src/platform/linux.rs`, `src/ui/mod.rs`: Menambahkan integrasi Hyprland UNIX IPC socket (`.socket.sock`, mendukung `eval` Lua Hyprland `>= 0.57` dan fallback `keyword`/`dispatch` klasik) untuk `prepare_overlay_rules` (`float`, `pin`, `no_initial_focus`, `no_blur`, `no_shadow`, `border_size=0`, `no_anim`, `move`), sinkronisasi `resize` + `move` via `position_overlay_window`, deteksi fullscreen (`j/activewindow`), serta pelacakan kursor (`is_cursor_over_window`, `is_cursor_in_top_trigger`); sekaligus mengaktifkan `.with_resizable(cfg!(target_os = "linux"))` agar `xdg_toplevel` Wayland tidak mengunci ukuran awal `140×30`. Terverifikasi live di Hyprland 0.57.2 (`Idle [890, 10] 140×30` → `Compact [790, 10] 340×58`, `floating: true`, `pinned: true`, tanpa mencuri fokus). Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]].
- `src/platform/linux.rs`: Menyesuaikan listener notifikasi, kontrol MPRIS2 (`Shuffle`/`LoopStatus` memakai `zbus::Variant`), pembacaan `mpris:artUrl` (`dict.get::<&str, &str>`), dan pembaca MPRIS2 (`read_mpris_track`) dengan API `zbus 6.5` (`Builder::session()`, `name()`, dan `serve_at()` mengembalikan `Self`, bukan `Result`; mengganti `OwnedValue`, `Value`, dan `zvariant::Dict` dengan `OwnedVariant`, `Variant`, dan `Dict`). `cargo test` (23 tests), `cargo clippy --all-targets -- -D warnings`, dan `cargo build --release` lolos di Linux. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]].
- `src/state.rs`: `ListenerStatus::AccessDenied` ditandai `allow(dead_code)` di luar Windows agar `cargo clippy --all-targets -- -D warnings` bersih (varian hanya diproduksi backend WinRT; kegagalan D-Bus Linux dipetakan ke `Error`). Lihat [[01 - Arsitektur & Spesifikasi]].

### Changed

- `.gitignore`: Menambahkan `dist/` dan `*.AppImage` untuk output kemasan AppImage Linux.
- `docs/00 - Dashboard Proyek.md`, `docs/01 - Arsitektur & Spesifikasi.md`, `docs/02 - Daftar Tugas & Backlog.md`, `docs/03 - Catatan Rapat & Keputusan.md`: Menyelesaikan konflik merge dengan `origin/main` (`ad1cd2d`), mencatat integrasi `image 0.25` + MPRIS2 Shuffle/Loop/Seek/`mpris:artUrl` dan verifikasi build Linux (`zbus 6.5` + `rustc 1.98.1`), serta mempertahankan `ADR-004`–`ADR-007`. Lihat [[04 - Changelog & Dev Log]].

### Added

- `dist/Liebert_Dynamic_Island-0.1.0-x86_64.AppImage` (gitignored): Memaketkan binary release Linux (`x86_64`) menjadi AppImage menggunakan `appimagetool` + `type2-runtime` beserta `.desktop` entry tervalidasi dan ikon `.DirIcon`.

### Added

- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: Menambahkan opsi **`KaraokeLyricMode`** (`Original` vs `Romaji`) di Settings (`Music & Lyrics`) sehingga pengguna bisa memilih Romaji sebagai teks karaoke utama baik di idle notch maupun Music Card expanded.
- `src/config.rs`, `src/tray.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: Menambahkan dukungan popup notifikasi kaya warna brand aplikasi (`WhatsApp`, `Discord`, `Gmail`, `Chrome`, `Edge`, `Firefox`, `Telegram`, `Slack`, `Spotify`), toggle `show_notifications` di Settings, serta aksi `Test Notification Popup` (via tombol Settings & menu tray).
- `src/ui/mod.rs`, `src/ui/settings.rs`, `src/tray.rs`: Menambahkan transisi morphing halus **`notch_morph`** (`Top Notch` ↔ `Floating Island`) yang menginterpolasi `top_y`, lebar telinga cekung, corner radius atas/bawah, dan opacity border, dilengkapi tombol ganti mode cepat di header expanded island, segmented selector di Settings, dan menu tray.

### Fixed

- `src/platform/windows.rs`, `src/main.rs`: Menghapus panggilan `DWMWA_NCRENDERING_POLICY = DWMNCRP_DISABLED` (penyebab berkedipnya tombol minimize/maximize/close Win32 saat hover/resize), menghapus `WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX` pada `GWL_STYLE`, serta menonaktifkan tombol caption via `with_minimize_button(false).with_maximize_button(false).with_close_button(false)` di `main.rs`.
- `src/platform/windows.rs`, `src/lyrics.rs`, `src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Memperbaiki sinkronisasi lirik & karaoke Romaji dengan ekstrapolasi `LastUpdatedTime` pada SMTC Windows (`current_filetime_ticks`), pencocokan `duration` di LRCLIB (`/api/get` & sort `/api/search`), pencatatan `end_ms` pada jeda instrumental LRC kosong (`parse_lrc`), `lyric_offset_ms` (`-5000..=5000` ms) di Settings, serta `render_wrapped_karaoke` dual-galley per baris tanpa jeda tengah kata.
- `src/ui/mod.rs`: Menghilangkan tumpang-tindih elemen UI saat transisi expand (`height < 95 * scale`), badge & judul `render_compact`, pemisahan slot kiri/kanan ber-clip pada header notifikasi & dashboard (`Home`, `♪ Music`, `☑ N`, `Cal`), serta membungkus kolom lirik kanan dengan `ScrollArea::vertical()`.
- `src/platform/windows.rs`, `src/platform/mod.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Memperbaiki tombol **Settings** (`⚙`) yang sulit diakses / jendela Settings terbuka di belakang window lain dengan memberi ruang klik dedicated `24×22`, menjaga root viewport tetap visible saat Settings terbuka, serta memanggil `bring_window_to_front` (`HWND_TOPMOST` -> `HWND_NOTOPMOST` + `SetForegroundWindow`).

### Fixed (Earlier)

- `Cargo.toml`, `src/platform/windows.rs`, `src/platform/mod.rs`, `src/ui/mod.rs`: Menghapus garis/border bawaan Windows 11 DWM & celah `1–2 px` di tepi atas monitor dengan fitur `Win32_Graphics_Dwm` (`DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND`, `DWMWA_BORDER_COLOR = DWMWA_COLOR_NONE`), pembersihan `WS_CAPTION | WS_THICKFRAME | WS_BORDER | WS_DLGFRAME` pada `GWL_STYLE`, serta `pin_window_top_y(..., 0)` + overlap `top_y = rect.top() - 1.0` saat `notch_dock_mode` aktif agar menyatu seamless dengan bezel atas.
- `src/platform/windows.rs`: Memperbaiki listener notifikasi Windows (`UserNotificationListener`) untuk `.exe` unpackaged dengan fallback polling `500 ms` (`recv_timeout`) dan pembacaan `visual.Bindings()` bila `ToastGeneric` kosong, sehingga popup notifikasi dari WhatsApp, Discord, browser, Gmail, dll. selalu tertangkap meski event `NotificationChanged` tidak dipicu oleh WinRT.

### Changed

- `README.md`, `assets/*`: Memperbarui dokumentasi fitur dan menyematkan seluruh galeri preview UI terbaru (`ui-notch-clock.png`, `ui-island-clock.png`, `ui-notch-music.png`, `ui-island-music.png`, `ui-home.jpg` [diperbarui], `ui-music-lyrics.jpg`, `ui-todo.jpg`, `ui-calendar.jpg`, `ui-timer.jpg`, `ui-settings.png`).
- `src/ui/mod.rs`, `src/ui/settings.rs`: Mengoptimalkan frame pacing dan alokasi memori UI — menaikkan refresh karaoke lirik ke `16 ms` (~60 FPS) dan visualizer idle ke `33 ms` (~30 FPS) saat terlihat, menurunkan repaint saat overlay tersembunyi ke `250 ms`, serta menghindari kloning ulang `installed_fonts` dan `calendar_events` setiap frame pada `DeferredSettingsState`. (Earlier)
- `src/ui/mod.rs`, `src/config.rs`, `src/main.rs`: Menambahkan **Notch Dock Mode** (`notch_dock_mode`, default `true`) yang menempel pada tepi atas layar (`y = 0`) dengan telinga cekung atas (`paint_island_surface` + `egui::Mesh`), mini cover/disc badge + live lyric + 3-bar equalizer animasi saat idle musik, serta tetap otomatis tersembunyi saat aplikasi fullscreen aktif.
- `src/platform/mod.rs`, `src/platform/windows.rs`, `src/platform/linux.rs`: Menambahkan ekstraksi cover album (`Storage_Streams::DataReader` pada WinRT SMTC & `mpris:artUrl` pada MPRIS2 Linux, cache per lagu, decode `image 0.25`) serta `extract_dominant_accent()` untuk mengekstrak warna aksen dominan album.
- `src/ui/mod.rs`, `src/ui/settings.rs`, `src/config.rs`: Mendesain ulang Music & Lyrics card mengikuti referensi visual 2-kolom (cover album membulat + title/artist + playbar + transport di kiri, multi-line wrapped `LayoutJob` karaoke original & romaji + terjemahan + upcoming preview redup di kanan, gradient wash atmosferik di bagian bawah, tombol pill `Translate` & `Romaji` di bawah, opsi `dynamic_album_color`, serta preset `"Crimson"`).
- `src/lyrics.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Menambahkan **Karaoke progressive highlight** (dukungan LRC baris & word-level `<mm:ss.xx>` via painter clip-rect), **Romaji / romanisasi** untuk lirik non-abjad (Jepang, Cina, Korea, Arab, dll. dengan fallback Kana offline), **Terjemahan lirik** ke bahasa pilihan (`id`, `en`, `ja`, `ko`, `zh-CN`, `ar`, `es`), serta lazy fallback font sistem (CJK & simbol media).
- `src/platform/mod.rs`, `src/platform/windows.rs`, `src/platform/linux.rs`, `src/ui/mod.rs`: Menambahkan **Playbar interaktif** (seek posisi playback) beserta tombol transport lengkap (**Shuffle**, **Previous**, **Play/Pause**, **Next**, dan **Repeat** `Off`/`All`/`One`) melalui WinRT SMTC & D-Bus MPRIS2.
- `src/platform/windows.rs`, `src/platform/mod.rs`, `src/platform/linux.rs`, `src/state.rs`: Menambahkan deteksi aplikasi/game fullscreen di monitor utama (`GetForegroundWindow` + `GetMonitorInfoW`) dan otomatis menyembunyikan Dynamic Island (serta menonaktifkan top-edge hover reveal) selama fullscreen aktif; Linux saat ini menggunakan shortcut `false`.
- `src/clock.rs`: Menambahkan modul jam digital dengan dukungan zona waktu IANA (`chrono-tz 0.10`), daftar zona waktu umum (`Local`, `UTC`, `Asia/Jakarta`, `Asia/Tokyo`, dll.), format 12h/24h, opsi detik, serta 2 unit test.
- `src/state.rs`, `src/platform/mod.rs`, `src/platform/windows.rs`: Menambahkan delayed auto-hide (`auto_hide_delay_secs`, `idle_since`) dan `is_cursor_in_top_trigger` untuk memunculkan kembali notch saat kursor diarahkan ke tepi atas tengah layar.
- `src/lyrics.rs`: Menambahkan parser LRC (`[mm:ss.xx]`), sinkronisasi baris lirik aktif/berikutnya terhadap posisi playback, dan worker background (`ureq 3.5` + `serde_json`) ke `lrclib.net` dengan cache per lagu.
- `src/todo.rs`: Menambahkan `TodoStore` dan persistensi lokal `todos.toml` (add, toggle, remove, clear completed) beserta unit test.
- `src/calendar.rs`: Menambahkan parser `.ics` RFC 5545 (`parse_ics`), filter jadwal terdekat (`upcoming_events`), countdown, worker sinkronisasi berkala 5 menit untuk Google Calendar Secret iCal URL, dan alert 5 menit sebelum acara.
- `src/ui/settings.rs`: Menambahkan window sekunder yang bisa menerima focus keyboard (`show_viewport_immediate`) dengan tab **Appearance** (preset warna, scale, lebar idle/expanded, corner radius, offset, toggle modul), **Todo List**, dan **Google Calendar**.
- `src/platform/windows.rs`, `src/platform/linux.rs`: Menambahkan pembacaan media & kontrol playback (`Play/Pause`, `Next`, `Previous`) via WinRT SMTC (`Media_Control`) di Windows dan D-Bus MPRIS2 di Linux.
- `AGENTS.md`: Menambahkan panduan kolaborasi agent/developer (perintah build/test, batas modul, standar kualitas, API gotchas, dan aturan wajib sinkronisasi Obsidian `/docs`). Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]].

### Changed

- `Cargo.toml`, `src/lyrics.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`: Mengganti romanisasi jaringan/manual dengan `kakasi 0.1` (Kanji+Kana Jepang) + `any_ascii 0.3` (Cina, Korea, Arab, Cyrillic, dll.) secara 100% offline; memindahkan seluruh kontrol Karaoke, Romaji, dan Translate khusus ke popup Settings; serta memperhalus tampilan pill tab, avatar notifikasi, tombol Dismiss, dan tema gelap Settings.
- `Cargo.toml`, `src/lyrics.rs`: Menambahkan `image 0.25` (`png`, `jpeg`, `webp`) & fitur WinRT `Storage_Streams` pada `windows 0.62`, serta memperluas `ActiveKaraoke` dengan `next_romaji` dan `next_translation`.
- `Cargo.toml`, `src/config.rs`, `src/main.rs`: Menambahkan fitur WinRT `Media` pada `windows 0.62`, opsi `karaoke_lyrics`, `romaji_lyrics`, `translate_lyrics`, dan `lyric_translate_lang` di `Config` & Settings, serta inisialisasi fallback font dasar di `main.rs`.
- `Cargo.toml`, `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`: Menambahkan fitur `Win32_Graphics_Gdi` pada `windows 0.62`, opsi `hide_in_fullscreen` (default `true`) di `Config` & Settings, serta polling fullscreen tiap `250 ms`.
- `Cargo.toml`: Menambahkan `chrono-tz 0.10` untuk resolusi zona waktu IANA.
- `src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`, `src/tray.rs`, `src/main.rs`: Menambahkan `IdleDisplayMode` (`Auto`, `Clock`, `Lyrics`, `NextEvent`, `Minimal`), pengaturan zona waktu/format jam, slider `auto_hide_delay_secs`, sinkronisasi checkmark tray, koreksi lebar monitor berbasis `pixels_per_point()`, serta logika tampil-kembali saat hover di tepi atas layar.
- `Cargo.toml`: Menambahkan `ureq 3.5`, `serde_json 1.0`, `chrono 0.4`, dan fitur WinRT `Media_Control` pada `windows 0.62`.
- `src/config.rs`: Memperluas `Config` dengan pengaturan ukuran, warna, corner radius, toggle fitur, URL `.ics`, serta 4 tema preset (`obsidian`, `midnight`, `amoled`, `slate`) dengan backward-compatible `#[serde(default)]`.
- `src/tray.rs`, `src/ui/mod.rs`, `src/main.rs`: Menambahkan menu tray `Settings...`, hub tab expanded (`Overview`, `Lyrics`, `Todo`, `Cal`), tampilan lirik ringkas di state idle saat musik diputar, serta wiring seluruh background worker.

### Fixed

- `src/state.rs`, `src/platform/windows.rs`, `src/ui/mod.rs`: Memperbaiki bug di mana Dynamic Island tidak membesar saat di-hover — `set_hovered(true)` kini memicu `IslandVisualState::Expanded` meski sedang `Idle`, `dismiss_active` menjaga state `Expanded` selama kursor masih hover, dan deteksi hover di Windows memakai Win32 `GetCursorPos` + `GetWindowRect` agar tidak gagal pada window `WS_EX_NOACTIVATE`.

### Changed

- `README.md`, `assets/*`: Memperbarui dokumentasi fitur dan menyematkan seluruh galeri preview UI terbaru (`ui-notch-clock.png`, `ui-island-clock.png`, `ui-notch-music.png`, `ui-island-music.png`, `ui-home.jpg` [diperbarui], `ui-music-lyrics.jpg`, `ui-todo.jpg`, `ui-calendar.jpg`, `ui-timer.jpg`, `ui-settings.png`).
- `src/ui/mod.rs`, `src/ui/settings.rs`: Mengoptimalkan frame pacing dan alokasi memori UI — menaikkan refresh karaoke lirik ke `16 ms` (~60 FPS) dan visualizer idle ke `33 ms` (~30 FPS) saat terlihat, menurunkan repaint saat overlay tersembunyi ke `250 ms`, serta menghindari kloning ulang `installed_fonts` dan `calendar_events` setiap frame pada `DeferredSettingsState`. (Initial Bootstrap)
- `Cargo.toml`: Inisialisasi manifest proyek Rust (`edition = "2024"`) dengan dependensi `eframe 0.37` (`glow`), `windows 0.62`, `zbus 6.5` (target Linux), `tray-icon 0.27`, `serde`, `toml`, dan `directories`, serta profil release hemat ukuran (`lto = "thin"`, `strip = true`, `opt-level = "s"`).
- `src/config.rs`: Menambahkan loader/saver konfigurasi lokal `config.toml` (`auto_hide_when_idle`, `top_offset_px`, `collapse_timeout_secs`) beserta 3 unit test fallback & round-trip TOML.
- `src/state.rs`: Menambahkan model `NotificationItem`, state machine `IslandState` (`Idle`, `Compact`, `Expanded`), queue notifikasi dengan deduplikasi ID, timer auto-collapse, pause/auto-hide logic, serta 4 unit test alur state.
- `src/platform/mod.rs`, `src/platform/windows.rs`, `src/platform/linux.rs`: Menambahkan platform bridge untuk Windows WinRT `UserNotificationListener` + Win32 `WS_EX_NOACTIVATE`/`WS_EX_TOOLWINDOW` dan backend D-Bus `org.freedesktop.Notifications` (`zbus`) untuk Linux, beserta mode CLI `--spike-notifications`.
- `src/tray.rs`: Menambahkan `TrayController` (ikon pill RGBA in-memory dan menu `Status`, `Pause/Resume`, `Auto-hide when idle`, `Exit`).
- `src/ui/mod.rs`, `src/main.rs`: Mengimplementasikan overlay window transparan top-center berbasis `eframe 0.37`, animasi lerp ukuran pill (`Idle` ↔ `Compact` ↔ `Expanded`), hover expand/pause timer, tombol `Dismiss`, serta flag `--demo` dan `--spike-notifications`. Lihat [[01 - Arsitektur & Spesifikasi]] dan [[03 - Catatan Rapat & Keputusan]].
- `docs/PRD-LiebertDynamicIsland-MVP.md`: Menyusun PRD MVP v1.0 untuk target Windows 10/11 dan Linux (X11/Wayland) dengan cakupan P0 System Notifications.
- `docs/00 - Dashboard Proyek.md`, `docs/01 - Arsitektur & Spesifikasi.md`, `docs/02 - Daftar Tugas & Backlog.md`, `docs/03 - Catatan Rapat & Keputusan.md`, `docs/04 - Changelog & Dev Log.md`: Inisialisasi struktur dokumentasi standar Obsidian Markdown.
- `.gitignore`: Menambahkan `.obsidian/`, `.obsidian/workspace.json`, dan `target/` agar konfigurasi lokal Obsidian serta artifact build Rust tidak masuk ke repository.

### Changed

- `docs/00 - Dashboard Proyek.md`: Menyelaraskan frontmatter `tags` (`project`, `liebert-dynamic-island`, `mvp`) sesuai standar workspace Obsidian proyek.
- `docs/01 - Arsitektur & Spesifikasi.md`: Menambahkan tautan eksplisit ke [[PRD-LiebertDynamicIsland-MVP]], rincian state machine overlay (`Idle` ↔ `Compact` ↔ `Expanded`), alur komponen, dan target non-fungsional (`< 500 ms` startup, `< 150 ms` latency, `< 25 MB` RAM idle, `>= 60 FPS`).
- `docs/02 - Daftar Tugas & Backlog.md`: Menyusun ulang tugas P0 ke dalam 4 fase pengerjaan (Setup Proyek & Technical Spike, Core Features, UI & Animation, Testing & Release).
- `docs/03 - Catatan Rapat & Keputusan.md`: Menambahkan `ADR-003` terkait 3 technical spike wajib di Fase 1 (WinRT identity, Linux D-Bus mode, dan pemilihan renderer Rust).
