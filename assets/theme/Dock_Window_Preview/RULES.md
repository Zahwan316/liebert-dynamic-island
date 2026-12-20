# Aturan Desain & Style Tokens — `Dock_Window_Preview`

Referensi visual untuk **Bottom Dock** dan **Window Preview Popover** (`src/dock.rs`, `src/ui/dock.rs`). Lihat aturan induk & matriks 16 tema di [../RULES.md](../RULES.md).

## 1. Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
- **Default Font UI:** **`Poppins`** (`400` / `500` / `600` / `700`) — konsisten dengan seluruh mockup `Dock_Window_Preview` dan runtime `assets/fonts/Poppins-*.ttf`.
- **Jam, Tanggal & Durasi Media:** `tabular-nums` (`JetBrains Mono` di web; `Poppins` tabular / monospace di native).
- **Ikon:** `Material Symbols Outlined` (`18–22px`) di web → `src/ui/icons.rs` di native.

## 2. Token Gap, Padding, Border & Radius
| Elemen | Gap | Padding | Border & Radius | Ukuran Referensi |
|---|---|---|---|---|
| Kanvas Preview | `gap-3` (`12px`) | `p-4` (`16px`) | `rounded-[16px]`, `#09090B` | `w-[1280px]` |
| Window Preview Popover | `gap-2.5` (`10px`) | `p-3` (`12px`) | `1px` (`2px` Neo Brutalism), `rounded-[12px]`–`rounded-[14px]` | `w-[260px]`, thumb `h-24` (`96px`) |
| Bottom Dock Bar | `gap-3` (`12px`) antar zona | `px-3 py-2` (`12px 8px`) | `1px` (`2px` Neo Brutalism), `rounded-[16px]`–`rounded-[24px]` | `w-full`, divider `h-9 w-px` |
| Zona Ikon Aplikasi | `gap-2.5` (`10px`) | `gap-1` (`4px`) ikon→dot | `rounded-[12px]`, dot aktif `4×4px` `rounded-full` | ikon `44×44px` |
| Inline Media Pill | `gap-3` (`12px`) | `px-3 py-2` (`12px 8px`) | `1px`, `rounded-[12px]` (**tanpa dot indikator**) | `w-[376px]`, art `36×36px`, bar `h-1` |
| Tray, Clock & Show Desktop | `gap-2.5` (`10px`) / tray `gap-1.5` | `Show Desktop` icon-center | `rounded-[12px]`, divider `h-7 w-px` | `Show Desktop` `40×44px` |
| Tombol Kontrol Popover | `gap-1` (`4px`) | — | `rounded-[4px]` | `20×20px` |

## 3. Warna, Depth & `box-shadow` (Web → Dynamic Island)
- **Palet Default (`minimalism_dark`):** canvas `#09090B`, bar/popover `#141416`, well/media pill `#1E1E22`, thumb `#18181B`, control `#27272A`, border `#27272A` / `#3F3F46`, text `#FAFAFA`, muted `#A1A1AA`.
- **Border Tema Lain:** `#232736` (dark slate), `#2A2336` (violet), `#32343B` (neutral dark), `#2E2E32`/`#3A3A40` (macOS/Fluent), `#E2D3C1` (Cozy), `#E4E4E7` (Minimalism), `#000000` `border-2` (Neo Brutalism).
- **Depth Stack:** L1 Bottom Dock → L2 Media Pill & App Tiles → L4 Window Preview Popover & Context Menu (`Order::Foreground`, selalu sejajar di atas ikon aplikasi target).
- **`box-shadow` Web → Native:**
  - Dark default / macOS / Hyprland: `0 14px 32px rgba(0,0,0,0.48)` hingga `0 20px 48px rgba(0,0,0,0.52)` → soft outer shadow gelap di bawah bar & popover.
  - Neo Brutalism: `3px 3px 0 #000000` + `border-2 #000000` → hard offset rect hitam tanpa blur.
  - Neumorphism: `inset 3px 3px 6px #b8c2d1, inset -3px -3px 6px #ffffff` pada track/well + dual outer shadow pada dock.
  - Flat: tanpa shadow, beda fill antar zona.
- **Penerapan di Dynamic Island:** Seluruh tema & warna dari `src/config.rs` otomatis diteruskan ke Dock via `DockTheme::Auto` (`DockPalette::resolve`). Thumbnail preview dilepas saat popover tertutup agar RAM tetap rendah.

## 4. Aturan Interaksi & Daftar Subfolder
- **Fungsi Tombol (Windows & Linux):** Tombol `minimize`, `crop_square`, `close`, ikon app, kontrol media (`prev`/`play`/`next`), ikon tray, kalender/jam, context menu (responsif + `ScrollArea` + `Escape`), dan `Show Desktop` wajib berfungsi penuh di Windows dan Linux.
- **Anti-Overflow:** Judul/artis pada Media Pill dan judul jendela popover wajib `truncate` (`min-w-0`); waktu memakai `shrink-0 tabular-nums`.
- **Tema langsung (15):** `desktop_dock_window_preview_wide_1280px`, `dock_window_preview_anime`, `dock_window_preview_claymorphism`, `dock_window_preview_cozy`, `dock_window_preview_cyberpunk_2077`, `dock_window_preview_flat`, `dock_window_preview_glassmorphism`, `dock_window_preview_hyprland_caelestia`, `dock_window_preview_hyprland_end_4`, `dock_window_preview_macos_style`, `dock_window_preview_minimalism`, `dock_window_preview_minimalism_dark`, `dock_window_preview_neo_brutalism`, `dock_window_preview_neumorphism`, `dock_window_preview_windows_11_fluent`.
- **Varian layout (`dock_window_preview_layout_variant/`, 6):**
  1. `dock_variation_1_split_floating_islands_end_4` (`780px` — 3 pulau mengambang)
  2. `dock_variation_2_edge_to_edge_taskbar_windows_11` (`820px` — taskbar penuh)
  3. `dock_variation_3_two_row_stacked_dock_material_3` (`680px` — 2 baris bertumpuk)
  4. `dock_variation_4_horizontal_wide_dock_noctalia` (`1280px` — 3 modul lebar)
  5. `dock_variation_5_pure_icon_dock_utility_capsule_macos` (`760px` — dok ikon murni + kapsul utilitas `64px`)
  6. `dock_variation_6_center_capsule_side_wings_caelestia` (`780px` — kapsul tengah + dua sayap simetris)
- **Paritas `SoftCanvas` / `src/ui/` (`AGENTS.md` §11):** `box-shadow`, border, depth (`L0–L4`), radius, gap, dan padding masing-masing gaya wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux) pada tiap rilis.

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Dock**
- **Field / Enum Config:** `config.dock_layout_style` (`DockLayoutStyle` / `dock_layout_style_combo`)
- **Aturan:** Setiap tema dan varian layout pada `Dock_Window_Preview` wajib dapat dipilih langsung di Settings, disimpan ke `config.toml`, diterapkan live di **Windows & Linux**, serta diberi badge `NEW` (`AGENTS.md §9`) pada rilis saat opsi baru ditambahkan. Selaraskan keenam varian layout dengan dropdown **Dock** di Settings (persist `config.toml`, live Windows & Linux).
