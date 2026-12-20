# Theme Assets Rules (`assets/theme`)

Aturan induk untuk seluruh referensi desain HTML (`code.html`) di dalam `assets/theme/` dan kontrak penerjemahannya ke aplikasi native **Liebert Dynamic Island** (`src/ui/`, `eframe 0.37`, CPU renderer `SoftCanvas`).

## 1. Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema maupun varian layout mana pun ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** pada subfolder tema/varian terkait terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
- **Default Font UI:** **`Poppins`** (`400` Regular, `600` SemiBold, `700` Bold) — sudah dibundel lokal di `assets/fonts/Poppins-{Regular,SemiBold,Bold}.ttf` dan dipakai sebagai font default aplikasi (`src/ui/fonts.rs`).
- **Angka & Telemetri:** Jam, durasi, timer, FPS, persentase, dan tanggal tabular wajib memakai **`tabular-nums`** (`JetBrains Mono` / `Spline Sans Mono` di mockup web; fallback monospace/Poppins tabular di native).
- **Ikon:** Mockup web memakai `Material Symbols Outlined` (`wght 300`, `opsz 20`); aplikasi native memakai ikon vektor di `src/ui/icons.rs`. **Jangan** mengambil font/ikon dari CDN saat runtime Rust.

## 2. Peran, Performa & Fungsi Tombol
- File `code.html` adalah **referensi visual** — implementasi runtime tetap native Rust tanpa WebView/Electron.
- Target performa: RAM `< 10 MB` (standing budget), CPU idle `< 0.5%`, animasi `>= 60 FPS`, repaint event-driven (`request_repaint_after`).
- **Semua Tombol Wajib Berfungsi (Windows & Linux):** Setiap tombol, ikon aksi, toggle, dropdown, slider, tab navigasi, dan chip pada overlay Dynamic Island, widget desktop, dock, launcher, notifications center, toast, context menu, dan jendela Settings wajib terhubung ke handler/aksi nyata di **Windows dan Linux**. Tidak boleh ada *dead button*.
- **Render Nyata `box-shadow`, Border & Depth per Gaya di `SoftCanvas` / `src/ui/` (Wajib Tiap Rilis):** Efek `box-shadow` (soft drop shadow, hard offset shadow `neo_brutalism`, dual highlight/shade `neumorphism`, inner bevel + tinted shadow `claymorphism`, ambient glow `anime`/`cyberpunk_2077`, top sheen + translucency `glassmorphism`, zero-shadow `flat`), ketebalan/warna border (`1px` hairline, `2px` solid hitam, `0px` borderless), radius, serta level depth (`L0–L4`) **tidak boleh hanya berupa dokumentasi** — semuanya wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux) pada setiap rilis tema/UI, menggunakan font default **`Poppins`**.

## 3. Struktur Folder & Tautan Aturan
| Folder | Fokus UI | Aturan Spesifik | Tema Langsung | Varian Layout |
|---|---|---|---:|---:|
| `Dock_Window_Preview/` | Bottom dock & window preview popover | [RULES.md](Dock_Window_Preview/RULES.md) | 15 | 6 |
| `application_launcher/` | Panel peluncur aplikasi | [RULES.md](application_launcher/RULES.md) | 16 | 5 |
| `battery_dynamic_island/` | Notch & halaman baterai | [RULES.md](battery_dynamic_island/RULES.md) | 16 | 5 |
| `music_dynamic_island/` | Live-lyric notch & player musik | [RULES.md](music_dynamic_island/RULES.md) | 16 | 0 |
| `notifications_center/` | Inbox & feed notifikasi | [RULES.md](notifications_center/RULES.md) | 16 | 5 |
| `suite_dynamic_island/` | Suite 2 compact + 7 halaman + Settings | [RULES.md](suite_dynamic_island/RULES.md) | 14 | 6 |
| `toast_dynamic_island/` | Toast notifikasi compact & expanded | [RULES.md](toast_dynamic_island/RULES.md) | 16 | 5 |

## 4. Sistem Depth, Layering & Pemetaan `box-shadow` Web → Dynamic Island Native
| Level Depth | Peran Layer | Web (`code.html`) | Dynamic Island Native (`egui` / `SoftCanvas`) |
|---|---|---|---|
| **L0 — Canvas** | Latar belakang pratinjau | `bg-[#09090B]` / transparan | Transparan OS (`wl_shm` / `UpdateLayeredWindow`) |
| **L1 — Shell** | Notch / Dock / Launcher utama | Top strip `3px` + corner ears SVG + `rounded-b-[12..26px]` + outer shadow | `rect_filled` + outer drop shadow rect + `Stroke` 1px/2px + top sheen `1px` |
| **L2 — Card / Well** | Kartu konten, kolom player, input | `#1E1E22` / `#18181B`, `rounded-[10..18px]`, `border 1px` | `pal.well` / card fill + stroke halus (atau `Stroke::NONE` pada gaya flat/borderless) |
| **L3 — Control** | Tombol, chip, pill, progress bar | `#27272A`, `rounded-full` / `rounded-[6..12px]`, hover lerp | Chip fill + micro-scale saat tekan + `readable_accent` / luminansi kontras |
| **L4 — Overlay** | Popover, context menu, power menu | Elevation tertinggi + shadow lebih dalam | `egui::Order::Foreground` + shadow gelap `rgba(0,0,0,0.38)` + `ScrollArea` adaptif |

## 5. Matriks Token Gaya 16 Tema (Web → Dynamic Island)
| Tema | Mode | Surface (`bg`) | Radius Bawah | `box-shadow` / `shadow` Web | Pemetaan Shadow & Gaya ke Native |
|---|---|---|---|---|---|
| `minimalism_dark` *(default)* | Dark | `#141416` | `24px` | `0 14px 34px rgba(0,0,0,0.65)` | Soft shadow gelap bawah, border hairline `#27272A`/`#3F3F46`, teks `#FAFAFA`, muted `#A1A1AA` |
| `minimalism` | Light | `#FFFFFF` | `18px` | `0 8px 24px rgba(0,0,0,0.06)` | Shadow sangat halus, border tipis `#E4E4E7`, kontras tajam `#111111` |
| `flat` | Dark | `#1E293B` | `18px` | *none* | Tanpa shadow (`0px`), pemisahan depth murni lewat beda warna (`#0F172A` / `#1E293B` / `#273549`) |
| `glassmorphism` | Dark | `white/15` (`#1E1B4B` base) | `18px` | `inset 0 1px 0 rgba(255,255,255,0.3), 0 16px 36px rgba(0,0,0,0.28)` | Transparan ter-tint + top highlight `1px` putih (`sheen`) + border putih tipis + soft outer shadow |
| `claymorphism` | Light | `#F7F5FF` | `18px` | `inset -4px -4px 10px rgba(162,149,214,0.3), inset 4px 4px 10px rgba(255,255,255,0.95), 8px 12px 24px rgba(125,112,178,0.25)` | Sudut ekstra bulat + top-left bevel terang + bottom-right inner shade ungu + soft tinted shadow |
| `neo_brutalism` | Light | `#FFE500` | `18px` | `6px 6px 0 #000000` (kartu `2–3px 2–3px 0 #000`) | **Hard offset shadow** tanpa blur (rect hitam `#000000` digeser `(+dx, +dy)`) + `Stroke` `2px` hitam solid |
| `neumorphism` | Light | `#E0E5EC` | `18px` | `8px 8px 16px #b8c2d1, -8px -8px 16px #ffffff` (inset pada input/well) | Dual shadow terang kiri-atas + gelap kanan-bawah; kartu/well tenggelam memakai shade dalam |
| `cozy` | Light | `#FAF4EB` | `18px` | `0 14px 32px rgba(92,68,51,0.12)` | Shadow hangat kecokelatan lembut, border `#E2D3C1`, aksen terracotta `#D97757` / sage `#6B8E6E` |
| `anime` | Dark | `#1A1328` | `18px` | `0 16px 36px rgba(255,92,141,0.20)` | Glow ambient pink `#FF5C8D` / mint `#5EEAD4`, border `#2D2044` |
| `cyberpunk_2077` | Dark | `#0B0C12` | `18px` | `0 14px 32px rgba(0,240,255,0.14)` | Glow cyan `#00F0FF`, aksen kuning `#FCEE0A`, border tegas `#1F2437` |
| `macos_style` | Dark | `#141418` | `18px` | `0 20px 44px rgba(0,0,0,0.68)` | Deep soft drop shadow, hairline border `#2E2E37`, aksen biru `#0A84FF` |
| `windows_11_fluent` | Dark | `#202020` | `12px` | `0 20px 44px rgba(0,0,0,0.68)` | Sudut lebih tegas (`12px`), surface Mica `#202020` / `#2B2B2B`, stroke `#383838`, aksen `#60CDFF` |
| `google_material_3` | Dark | `#141218` | `20px` | `0 20px 44px rgba(0,0,0,0.68)` | Tonal elevation (`#141218` → `#211F26` → `#2B2930`), border `#49454F`, aksen lavender `#D0BCFF` |
| `hyprland_caelestia` | Dark | `#16131D` | `20px` | `0 20px 44px rgba(0,0,0,0.68)` | Elevasi tonal ungu lembut (`#16131D` → `#211D2B`), border `#312B42`, aksen `#CBA6F7` |
| `hyprland_end_4` | Dark | `#111318` | `18px` | `0 20px 44px rgba(0,0,0,0.68)` | Tonal slate-blue (`#111318` → `#171A23`), border `#2A2F3D`, aksen `#BAC8FF` |
| `hyprland_noctalia` | Dark | `#0D0F14` | `14px` | `0 20px 44px rgba(0,0,0,0.68)` | Sudut tajam modern (`14px`), Tokyo Night surface (`#0D0F14` → `#11141D`), border `#24283B`, aksen `#7AA2F7` |

## 6. Kontrak Token Dasar (`minimalism_dark` — Default)
- **Skala Gap & Padding Global:** Gap dasar `4px` (micro), `6px` (chips/pills), `8px` (list/bento), `10px` (notch/card), `12px` (antar zona), `16–20px` (kanvas). Padding dasar `px-2.5 py-1` (pill), `p-2.5`/`p-3` (card), `px-4 pt-2.5 pb-3.5` (expanded notch), `px-5 py-2` (compact notch).
- **Canvas:** `#09090B` | **Surface Utama:** `#141416` | **Well / Input:** `#18181B` | **Card:** `#1E1E22`
- **Control Fill:** `#27272A` | **Border:** `#27272A` (subtle), `#3F3F46` (active/control)
- **Text:** `#FAFAFA` | **Muted:** `#A1A1AA` | **Minor Muted:** `#71717A`
- **Geometri Notch:** Top strip `3px`, dua inverted corner ears SVG (`14–18px`) dengan fill identik surface notch.
- **Koleksi Tema Lama:** Seluruh 49 preset sebelumnya tetap tersedia di bawah grup **`Liebert`** (`ThemeCollection::Liebert`) di Settings.
- **Catatan Anomali Folder:** `Dock_Window_Preview` belum punya folder tema langsung untuk `google_material_3`/`hyprland_noctalia`; `music_dynamic_island` belum punya `*_layout_variant/`; `suite_dynamic_island` belum punya folder langsung `minimalism_dark` dan `cyberpunk_2077` berada di `liebert_dynamic_island_suite_layout_variant/`; `application_launcher` mencampur prefiks `app_launcher_`/`application_launcher_`/`applications_launcher_`.

## 7. Integrasi Wajib Tema & Layout Variant ke Settings (`src/ui/settings.rs`)
Setiap tema dan setiap subfolder di dalam `*_layout_variant/` **wajib** bisa dipilih langsung dari **Settings** (persist di `config.toml`, berlaku live di **Windows & Linux**, dan diberi badge `NEW` sesuai `AGENTS.md §9` pada rilis saat ditambahkan):

| Folder Layout Variant / Kategori | Tab Settings | Field / Enum `src/config.rs` | Status Saat Ini |
|---|---|---|---|
| `Dock_Window_Preview/dock_window_preview_layout_variant/` (6 varian) | **Dock** | `dock_layout_style` (`DockLayoutStyle`) | Tersedia (`dock_layout_style_combo`) — wajib selaraskan 6 varian |
| `application_launcher/application_launcher_layout_variant/` (5 varian) | **Dock** | `dock_all_apps_layout` (`DockAllAppsLayout`) | Tersedia (4 mode) — wajib petakan varian ke-5 |
| `battery_dynamic_island/battery_dynamic_island_layout_variant/` (5 varian) | **Battery** | `battery_layout` *(perlu ditambah)* | Belum ada pemilih layout — wajib tambah di Settings (`NEW`) |
| `notifications_center/notification_layout_variant/` (5 varian) | **Notifications** | `notification_center_layout` *(perlu ditambah)* | Belum ada pemilih layout — wajib tambah di Settings (`NEW`) |
| `suite_dynamic_island/liebert_dynamic_island_suite_layout_variant/` (5 child + `cyberpunk_2077`) | **Expanded & Home** & **Theme & Fonts** | `island_layout_variant` *(perlu ditambah)* & `THEME_PRESETS` | Tema sudah di Preset; child layout wajib ditambah di Settings (`NEW`) |
| `toast_dynamic_island/toast_layout_variant/` (5 varian) | **Notifications** | `toast_layout` *(perlu ditambah)* | Belum ada pemilih layout — wajib tambah di Settings (`NEW`) |
| `music_dynamic_island/` (belum ada `*_layout_variant/`) | **Lyrics** & **Widgets → Lyric** | `lyric_layout` (`LyricLayout`) & `widget_lyric_layout` (`WidgetLyricLayout`) | Tersedia di Settings |
