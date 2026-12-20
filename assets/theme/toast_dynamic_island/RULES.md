# Aturan Desain & Style Tokens — `toast_dynamic_island`

Referensi visual untuk **Toast Notification Notch** (compact & expanded) (`src/state.rs`, `src/ui/mod.rs`). Lihat aturan induk & matriks 16 tema di [../RULES.md](../RULES.md).

## 1. Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700`) pada Dynamic Island native (`assets/fonts/Poppins-*.ttf`).
- **Timestamp & Timer:** `tabular-nums` (`JetBrains Mono` di web).

## 2. Token Gap, Padding, Border & Radius
| Elemen | Gap | Padding | Border & Radius | Ukuran Referensi |
|---|---|---|---|---|
| Kanvas Dual-State | `gap-5` (`20px`) | `pb-5` (`20px`) | `rounded-[16px]`, top strip `3px` + corner ears `18×18px` | `w-[540px]` |
| Compact Toast | `gap-3` (`12px`) horizontal, `gap-2.5` vertikal | `px-4 pt-2.5 pb-3` | `rounded-b-[24px]` | `w-[460px]`, avatar `40×40px` (`rounded-[14px]`) |
| Expanded Toast | `gap-3` (`12px`) | `px-4 pt-2.5 pb-3.5` | `rounded-b-[26px]` | `w-[480px]`, avatar `44×44px` |
| Kartu Konten Expanded | `gap-3` (`12px`) | `p-3` (`12px`) | `rounded-[18px]`, `#1E1E22` | pesan penuh (tanpa potong agresif) |
| Pill App / Tombol `Inbox` | `gap-1.5`–`gap-2` | `px-2.5 py-0.5` / `py-1` | `rounded-full` | teks `11px`, settings/dismiss `28×28px` |
| Tombol Utama `Dismiss` | — | `px-5 py-1.5` (`20px 6px`) | `rounded-full` | kontras penuh (`#FAFAFA` / `#09090B`) |
| Progress Timer Bar | — | — | `rounded-full` | `h-[3px]` (atau bar vertikal `3px` / ring) |

## 3. Warna, Depth & `box-shadow` (Web → Dynamic Island)
- **Palet Default (`minimalism_dark`):** canvas `#09090B`, toast `#141416`, content card `#1E1E22`, pill/track `#27272A`, border tipis `#3F3F46`, text/progress/dismiss `#FAFAFA`, muted `#A1A1AA`, timestamp `#71717A`.
- **Border Tema Lain:** `#E2D3C1` (Cozy), `#000000` `border-2` / `border-x-2` / `border-b-2` (Neo Brutalism).
- **Depth Stack:** L1 Toast Shell (`3px` strip + `18px` inverted ears) → L2 Expanded Content Card → L3 App Pill / Timer Progress / `Dismiss` Primary Action.
- **`box-shadow` Web → Native:**
  - Dark default: compact `0 14px 34px rgba(0,0,0,0.65)`, expanded `0 18px 40px rgba(0,0,0,0.70)` → soft shadow dalam yang sedikit melebar saat expand.
  - Claymorphism: inner bevel + `0 4px 10px rgba(125,112,178,0.16)`.
  - Neo Brutalism: `2px 2px 0 #000000` hard offset hitam tanpa blur.
  - Neumorphism: dual shadow terang-gelap pada permukaan `#E0E5EC`.
- **Penerapan di Dynamic Island:** Indikator sisa waktu auto-dismiss wajib selalu tampil (bar horizontal/vertikal, segmen, atau ring). Compact membatasi 1 baris (`truncate`), expanded menampilkan pesan penuh.

## 4. Aturan Interaksi & Daftar Subfolder
- **Fungsi Tombol (Windows & Linux):** Tombol `Dismiss`, `Inbox`, `Settings`, dan aksi cepat toast wajib berfungsi sebagaimana fungsinya di Windows dan Linux.
- **Aksesibilitas:** Semua tombol ikon wajib memiliki `aria-label`.
- **Tema langsung (16):** `toast_notch_anime`, `toast_notch_claymorphism`, `toast_notch_cozy`, `toast_notch_cyberpunk_2077`, `toast_notch_flat`, `toast_notch_glassmorphism`, `toast_notch_minimalism`, `toast_notch_minimalism_dark`, `toast_notch_neo_brutalism`, `toast_notch_neumorphism`, `toast_notch_variation_1_google_material_3`, `toast_notch_variation_2_windows_11_fluent`, `toast_notch_variation_3_hyprland_end_4`, `toast_notch_variation_4_hyprland_noctalia`, `toast_notch_variation_5_hyprland_caelestia`, `toast_notch_variation_6_macos_style`.
- **Varian layout (`toast_layout_variant/`, 5):**
  1. `toast_layout_1_top_progress_action_grid_minimalism_dark`
  2. `toast_layout_2_vertical_timer_side_actions_minimalism_dark`
  3. `toast_layout_3_segmented_bar_two_tile_bento_minimalism_dark`
  4. `toast_layout_4_circular_timer_quote_block_minimalism_dark`
  5. `toast_layout_5_squircle_badge_action_column_minimalism_dark`
- **Paritas `SoftCanvas` / `src/ui/` (`AGENTS.md` §11):** `box-shadow`, border, depth (`L0–L4`), radius, gap, dan padding masing-masing gaya wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux) pada tiap rilis.

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Notifications**
- **Field / Enum Config:** `config.toast_layout` *(enum baru perlu ditambahkan di `src/config.rs`)*
- **Aturan:** Setiap tema dan varian layout pada `toast_dynamic_island` wajib dapat dipilih langsung di Settings, disimpan ke `config.toml`, diterapkan live di **Windows & Linux**, serta diberi badge `NEW` (`AGENTS.md §9`) pada rilis saat opsi baru ditambahkan. Wajib tambahkan pemilih layout Toast Notification berisi 5 varian ini di tab **Notifications** Settings (badge `NEW` sesuai `AGENTS.md §9`, berlaku live Windows & Linux).
