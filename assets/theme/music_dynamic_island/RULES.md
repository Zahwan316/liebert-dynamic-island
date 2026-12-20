# Aturan Desain & Style Tokens — `music_dynamic_island`

Referensi visual untuk **Music & Live Lyrics Dynamic Island** (`src/lyrics.rs`, `src/ui/mod.rs`). Lihat aturan induk & matriks 16 tema di [../RULES.md](../RULES.md).

## 1. Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
- **Default Font UI & Lirik:** **`Poppins`** (`400` / `600` / `700`) pada Dynamic Island native (`assets/fonts/Poppins-*.ttf`).
- **Durasi, Volume & Jam:** Wajib `tabular-nums` (`JetBrains Mono` / `Spline Sans Mono` di web).

## 2. Token Gap, Padding, Border & Radius
| Elemen | Gap | Padding | Border & Radius | Ukuran Referensi |
|---|---|---|---|---|
| Kanvas Dual-State | `gap-5` (`20px`) | `px-5 pb-4 pt-0` | `rounded-[16px]`, top strip `3px` + corner ears `16×16px` | `w-[600px]` |
| Compact Live-Lyric Notch | `gap-3` (`12px`) | `px-4 py-2.5` (`16px 10px`) | `rounded-b-[20px]` | `w-[440px]`, art `32×32px` (`rounded-[12px]`) |
| Equalizer 4 Bar | `gap-[2.5px]` | `pr-1` (`4px`) | `rounded-full` | bar lebar `2.5px`, tinggi `8–16px` |
| Expanded Music Notch | `gap-3` (`12px`) | `px-5 pt-2.5 pb-4` | `rounded-b-[24px]` | `w-[540px]` |
| Left Player Column | `gap-2.5` (`10px`) | `p-3.5` (`14px`) | `1px`, `rounded-[12px]` (card `#1E1E22`) | `w-[190px]`, cover `116×116px` (`rounded-[12px]`) |
| Playback Controls | `gap-1.5` (`6px`) | — | `rounded-full`, `1px` pada prev/next | prev/next/shuffle/repeat `28px`, play/pause `32px` |
| Progress & Volume Bar | `gap-2` / `gap-1.5` | — | progress `h-1.5 rounded-full`, knob `10px`; volume `h-7 rounded-[12px]` | tombol `-/+` `28×28px` |
| Right Lyrics Column | `gap-2` (`8px`) | `px-2 py-1` | `min-w-0 flex-1` | baris aktif paling kontras |

## 3. Warna, Depth & `box-shadow` (Web → Dynamic Island)
- **Palet Default (`minimalism_dark`):** canvas `#09090B`, notch `#141416`, player card `#1E1E22`, track/volume `#18181B` / `#27272A`, border `#27272A` / `#3F3F46`, text/active `#FAFAFA`, muted `#A1A1AA`.
- **Border Tema Lain:** `#312B42` (Caelestia), `#2A2F3D` (end-4), `#24283B` (Noctalia), `#2E2E37` (macOS), `#E2D3C1` (Cozy), `#E4E4E7` (Minimalism), `#000000` `border-2` (Neo Brutalism), `border-0` (flat borderless).
- **Depth Stack:** L1 Notch (`3px` strip + SVG ears) → L2 Left Player Card & Lyrics Panel → L3 Progress/Volume/Controls → L4 Ambient Word-Pop Glow (khusus widget lirik `WordByWordPop`).
- **`box-shadow` Web → Native:**
  - Dark default: `0 14px 32px rgba(0,0,0,0.62)` → soft shadow gelap di bawah notch.
  - Claymorphism: inner bevel + `0 4px 10px rgba(125,112,178,0.16)`.
  - Neo Brutalism: `2px 2px 0 #000000` / `3px 3px 0 #000000` hard offset hitam.
  - Neumorphism: `4px 4px 8px #b8c2d1, -4px -4px 8px #ffffff` (elevated) & `inset 3px 3px 6px #b8c2d1, inset -3px -3px 6px #ffffff` (progress/volume well).
- **Penerapan di Dynamic Island:** Hormati sumber lirik baru (`BetterLyrics`, `Unison`, `BiniLyrics`, `LrcLib`, `QQMusic` + auto-fallback), cache artwork terbatas (`RAM < 10 MB`), dan widget lirik `WordByWordPop` memakai kurva elastic overshoot + shockwave glow (hormati `reduced_motion`).

## 4. Aturan Interaksi & Daftar Subfolder
- **Fungsi Tombol (Windows & Linux):** Seluruh tombol (`Music settings`, navigasi panel, `shuffle`, `skip_previous`, `play/pause`, `skip_next`, `repeat`, volume `-`/`+`) wajib berfungsi penuh di Windows dan Linux.
- **Anti-Overflow:** Dua baris lirik compact wajib `truncate` (`min-w-0`) agar equalizer 4 bar tetap di dalam notch.
- **Tema langsung (16):** `music_dynamic_island_anime`, `music_dynamic_island_claymorphism`, `music_dynamic_island_cozy`, `music_dynamic_island_cyberpunk_2077`, `music_dynamic_island_flat`, `music_dynamic_island_glassmorphism`, `music_dynamic_island_google_material_3`, `music_dynamic_island_hyprland_caelestia`, `music_dynamic_island_hyprland_end_4`, `music_dynamic_island_hyprland_noctalia`, `music_dynamic_island_macos_style`, `music_dynamic_island_minimalism`, `music_dynamic_island_minimalism_dark`, `music_dynamic_island_neo_brutalism`, `music_dynamic_island_neumorphism`, `music_dynamic_island_windows_11_fluent`.
- **Varian layout:** *Belum ada* folder `music_dynamic_island_layout_variant/`.
- **Paritas `SoftCanvas` / `src/ui/` (`AGENTS.md` §11):** `box-shadow`, border, depth (`L0–L4`), radius, gap, dan padding masing-masing gaya wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux) pada tiap rilis.

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Lyrics / Widgets → Lyric**
- **Field / Enum Config:** `config.lyric_layout` (`LyricLayout`) & `config.widget_lyric_layout` (`WidgetLyricLayout`)
- **Aturan:** Setiap tema dan varian layout pada `music_dynamic_island` wajib dapat dipilih langsung di Settings, disimpan ke `config.toml`, diterapkan live di **Windows & Linux**, serta diberi badge `NEW` (`AGENTS.md §9`) pada rilis saat opsi baru ditambahkan. Jika folder `music_dynamic_island_layout_variant/` ditambahkan nanti, setiap variannya wajib didaftarkan ke tab **Lyrics** / **Widgets** di Settings (badge `NEW`).
