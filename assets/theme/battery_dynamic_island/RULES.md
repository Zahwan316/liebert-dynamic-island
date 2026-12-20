# Aturan Desain & Style Tokens — `battery_dynamic_island`

Referensi visual untuk **Battery Dynamic Island** (`src/battery.rs`, `src/ui/mod.rs`). Lihat aturan induk & matriks 16 tema di [../RULES.md](../RULES.md).

## 1. Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700`) pada Dynamic Island native (`assets/fonts/Poppins-*.ttf`).
- **Persentase, Jam & Estimasi Waktu:** Wajib `tabular-nums` (`JetBrains Mono` di web) agar lebar angka stabil saat berubah.

## 2. Token Gap, Padding, Border & Radius
| Elemen | Gap | Padding | Border & Radius | Ukuran Referensi |
|---|---|---|---|---|
| Kanvas Dual-State | `gap-4` (`16px`) | `pb-5` (`20px`) | `rounded-[16px]`, top strip `3px` + corner ears `16×16px` | `w-[540px]` |
| Compact Battery Notch | `gap-2.5` (`10px`) | `px-5 py-2` (`20px 8px`) | `rounded-b-[20px]` | `w-[210px]` (alt `220px`), SVG baterai `24×14px` |
| Expanded Battery Notch | `gap-2.5` (`10px`) | `px-4 pt-2.5 pb-3.5` | `rounded-b-[24px]` | `w-[504px]` |
| Top Bar | `gap-2` (`8px`) | — | tombol `Settings`: `1px`, `rounded-[10px]` | `28×28px`, judul `BATTERY` `tracking-[0.08em]` |
| Body 3 Kolom | `gap-3` (`12px`) | `py-1` (`4px`) | tombol prev/next: `1px`, `rounded-[10px]` | tombol `28×36px`, ring SVG `76×76px` (`stroke-width: 6`) |
| Tombol `Battery settings` | — | `px-3.5 py-1` (`14px 4px`) | `rounded-full`, `1px` | teks `11px` |
| Bottom 12-Dot Pagination | `gap-1.5` (`6px`) | `px-3 py-1.5` (`12px 6px`) | `rounded-full`, `1px` | dot `6×6px` |

## 3. Warna, Depth & `box-shadow` (Web → Dynamic Island)
- **Palet Default (`minimalism_dark`):** canvas `#09090B`, notch `#141416`, controls/track `#27272A`, border `#3F3F46`, text/arc `#FAFAFA`, muted `#A1A1AA`.
- **Border Tema Lain:** `#312B42` (Caelestia), `#2A2F3D` (end-4), `#24283B` (Noctalia), `#2E2E37` (macOS), `#E2D3C1` (Cozy), `#E4E4E7` (Minimalism), `#000000` `border-2` (Neo Brutalism).
- **Depth Stack:** L1 Notch (`3px` top strip + SVG inverted ears) → L2 Progress Ring & Pagination Pill → L3 Icon Buttons & Action Pill.
- **`box-shadow` Web → Native:**
  - Dark default: `0 14px 34px rgba(0,0,0,0.65)` → `0 16px 36px rgba(0,0,0,0.55)` → soft shadow bawah.
  - Claymorphism: inner bevel + soft purple shadow (`0 4px 10px rgba(125,112,178,0.16)`).
  - Neo Brutalism: `2px 2px 0 #000000` hard offset hitam tanpa blur.
  - Neumorphism: `4px 4px 8px #b8c2d1, -4px -4px 8px #ffffff`.
  - Anime: ambient glow `0 16px 36px rgba(255,92,141,0.22)`.
- **Status Warna:** Normal, low battery, dan charging wajib tetap jelas secara warna maupun ikon di tema monokrom maupun berwarna.

## 4. Aturan Interaksi & Daftar Subfolder
- **Fungsi Tombol (Windows & Linux):** Tombol `Settings`, `Previous`, `Next`, dan `Battery settings` wajib berfungsi sebagaimana fungsinya di Windows dan Linux.
- **Tema langsung (16):** `battery_dynamic_island_anime`, `battery_dynamic_island_claymorphism`, `battery_dynamic_island_cozy`, `battery_dynamic_island_cyberpunk_2077`, `battery_dynamic_island_flat`, `battery_dynamic_island_glassmorphism`, `battery_dynamic_island_google_material_3`, `battery_dynamic_island_hyprland_caelestia`, `battery_dynamic_island_hyprland_end_4`, `battery_dynamic_island_hyprland_noctalia`, `battery_dynamic_island_macos_style`, `battery_dynamic_island_minimalism`, `battery_dynamic_island_minimalism_dark`, `battery_dynamic_island_neo_brutalism`, `battery_dynamic_island_neumorphism`, `battery_dynamic_island_windows_11_fluent`.
- **Varian layout (`battery_dynamic_island_layout_variant/`, 5):**
  1. `battery_dynamic_island_minimalism_dark_layout_1_horizontal_split`
  2. `battery_dynamic_island_minimalism_dark_layout_2_bento_telemetry`
  3. `battery_dynamic_island_minimalism_dark_layout_3_linear_bar`
  4. `battery_dynamic_island_minimalism_dark_layout_4_header_nav_stack`
  5. `battery_dynamic_island_minimalism_dark_layout_5_dual_ring_cells`
- **Paritas `SoftCanvas` / `src/ui/` (`AGENTS.md` §11):** `box-shadow`, border, depth (`L0–L4`), radius, gap, dan padding masing-masing gaya wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux) pada tiap rilis.

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Battery**
- **Field / Enum Config:** `config.battery_layout` *(enum baru perlu ditambahkan di `src/config.rs`)*
- **Aturan:** Setiap tema dan varian layout pada `battery_dynamic_island` wajib dapat dipilih langsung di Settings, disimpan ke `config.toml`, diterapkan live di **Windows & Linux**, serta diberi badge `NEW` (`AGENTS.md §9`) pada rilis saat opsi baru ditambahkan. Wajib tambahkan pemilih layout baterai berisi 5 varian ini di tab **Battery** Settings (badge `NEW` sesuai `AGENTS.md §9`, berlaku live Windows & Linux).
