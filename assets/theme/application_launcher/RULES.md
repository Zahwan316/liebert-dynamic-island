# Aturan Desain & Style Tokens — `application_launcher`

Referensi visual untuk panel **Application Launcher** (`src/dock.rs`, `src/ui/dock.rs`). Lihat aturan induk & matriks 16 tema di [../RULES.md](../RULES.md).

## 1. Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700`) pada Dynamic Island native (`assets/fonts/Poppins-*.ttf`). Mockup web memakai `Inter`, `Plus Jakarta Sans`, atau `Space Grotesk` sesuai gaya tema — saat diterapkan ke aplikasi, normalkan ke **`Poppins`**.
- **Metadata Jumlah App:** `tabular-nums` (`JetBrains Mono` di web).

## 2. Token Gap, Padding, Border & Radius
| Elemen | Gap | Padding | Border & Radius | Ukuran Referensi |
|---|---|---|---|---|
| Kanvas & Shell Sheet | `gap-3` (`12px`) | luar `p-3`, panel `p-4` (`16px`) | `1px` (`2px` Neo Brutalism, `0` borderless), `rounded-[16px]`–`rounded-[22px]` | `w-[540px]` (varian `500–580px`) |
| Header & View Toggle | `gap-1.5` (`6px`) | pill `px-2.5 py-1` (`10px 4px`) | `rounded-full` | judul `15px` bold, toggle `10px` |
| Search Input | `gap-2` (`8px`) | `px-3 py-2` (`12px 8px`) | `1px`, `rounded-[12px]` (well `#18181B`) | teks `12px`, ikon `16px` |
| Filter Kategori | `gap-1.5` (`6px`), `flex-wrap` | aktif `px-3 py-1`, lain `px-2.5 py-1` | `rounded-full`, `1px` pada non-aktif | teks `11px` |
| Grid Kartu Aplikasi | `gap-2` (`8px`) | `p-2.5` (`10px`) | `1px`, `rounded-[10px]`–`rounded-[12px]` | 2 kolom, avatar `32×32px` (`rounded-[12px]`) |
| Tombol `Open` | — | `px-2 py-0.5` (`8px 2px`) | `rounded-full`, `1px` | teks `10px`, `shrink-0` |
| Footer Akun & Power | `gap-2` (`8px`) | `pt-2` (`8px`) | `border-t` hairline, avatar & Power `rounded-full` | `32×32px` |

## 3. Warna, Depth & `box-shadow` (Web → Dynamic Island)
- **Palet Default (`minimalism_dark`):** canvas `#09090B`, shell `#141416`, search well `#18181B`, card `#1E1E22`, control `#27272A`, border `#27272A` / `#3F3F46`, text `#FAFAFA`, muted `#A1A1AA`.
- **Border Tema Lain:** `#E2D3C1` (Cozy), `#E4E4E7` (Minimalism), `#1E2638` (dark blue), `#000000` `border-2` (Neo Brutalism), `border-0` (flat borderless).
- **Depth Stack:** L1 Sheet → L2 Search Well (inset) & App Cards (elevated) → L3 Active Pill/Button → L4 Context Menu & Power Menu (`Order::Foreground`).
- **`box-shadow` Web → Native:**
  - Dark default / macOS / Hyprland: `0 22px 50px rgba(0,0,0,0.68)` → deep soft drop shadow di sekeliling modal.
  - Claymorphism: `inset -2px -2px 5px rgba(180,170,220,0.3), inset 2px 2px 5px rgba(255,255,255,0.9), 0 4px 10px rgba(125,112,178,0.16)` → bevel terang+shade + soft purple shadow.
  - Neo Brutalism: `2px 2px 0 #000000` (kartu) / `3px 3px 0 #000000` (shell) → hard offset hitam tanpa blur.
  - Neumorphism: `4px 4px 8px #b8c2d1, -4px -4px 8px #ffffff` (kartu) & `inset 3px 3px 6px #b8c2d1, inset -3px -3px 6px #ffffff` (search input).
- **Penerapan di Dynamic Island:** `All Applications` mengikuti tema aktif (`DockTheme::Auto`), pencarian selalu di bagian atas tanpa scroll, dan context menu memakai `ScrollArea::vertical()` + `Escape`.

## 4. Aturan Interaksi & Daftar Subfolder
- **Fungsi Tombol (Windows & Linux):** Kontrol tampilan (`Grid`/`List`/`A - Z`), search input, filter kategori, tombol `Open`, context menu aplikasi, dan tombol `Power` (11 aksi) wajib berfungsi penuh di Windows dan Linux.
- **Anti-Overflow:** Nama app wajib `truncate` di dalam `min-w-0` agar tombol `Open` tidak terpotong.
- **Tema langsung (16):** `app_launcher_minimalism_dark`, `application_launcher_google_material`, `application_launcher_hyprland_caelestia`, `application_launcher_hyprland_end_4`, `application_launcher_hyprland_noctalia`, `application_launcher_macos_style`, `application_launcher_windows_11_fluent`, `applications_launcher_anime`, `applications_launcher_claymorphism`, `applications_launcher_cozy`, `applications_launcher_cyberpunk_2077`, `applications_launcher_flat`, `applications_launcher_glassmorphism`, `applications_launcher_minimalism`, `applications_launcher_neo_brutalism`, `applications_launcher_neumorphism`.
- **Varian layout (`application_launcher_layout_variant/`, 5):**
  1. `launcher_layout_1_pinned_grid_all_apps_list_minimalism_dark` (`540px`)
  2. `launcher_layout_2_two_pane_split_minimalism_dark` (`580px`, sidebar `176px`)
  3. `launcher_layout_3_bento_command_palette_minimalism_dark` (`540px`)
  4. `launcher_layout_4_spotlight_command_list_minimalism_dark` (`500px`)
  5. `launcher_layout_5_launchpad_squircle_grid_minimalism_dark` (`560px`)
- **Penamaan Baru:** Gunakan `application_launcher_<nama_tema>`.
- **Paritas `SoftCanvas` / `src/ui/` (`AGENTS.md` §11):** `box-shadow`, border, depth (`L0–L4`), radius, gap, dan padding masing-masing gaya wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux) pada tiap rilis.

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Dock**
- **Field / Enum Config:** `config.dock_all_apps_layout` (`DockAllAppsLayout`)
- **Aturan:** Setiap tema dan varian layout pada `application_launcher` wajib dapat dipilih langsung di Settings, disimpan ke `config.toml`, diterapkan live di **Windows & Linux**, serta diberi badge `NEW` (`AGENTS.md §9`) pada rilis saat opsi baru ditambahkan. Pastikan seluruh 5 varian launcher (termasuk varian ke-5) tersedia sebagai opsi di tab **Dock** pada Settings (badge `NEW` saat ditambahkan).
