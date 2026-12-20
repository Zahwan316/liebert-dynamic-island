# Aturan Desain & Style Tokens — `notifications_center`

Referensi visual untuk **Notifications Center / Inbox** (`src/state.rs`, `src/ui/mod.rs`). Lihat aturan induk & matriks 16 tema di [../RULES.md](../RULES.md).

## 1. Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700`) pada Dynamic Island native (`assets/fonts/Poppins-*.ttf`).
- **Jam & Timestamp Notifikasi:** `tabular-nums` (`JetBrains Mono` / `Spline Sans Mono` di web).

## 2. Token Gap, Padding, Border & Radius
| Elemen | Gap | Padding | Border & Radius | Ukuran Referensi |
|---|---|---|---|---|
| Kanvas & Notch Shell | `gap-2.5` (`10px`) | luar `pb-4`/`pb-5`, notch `px-4 pt-2 pb-3.5` | `rounded-b-[24px]`, top strip `3px` + corner ears `16–18px` | kanvas `520–560px`, notch `476–504px` |
| Top Sensor Pill | — | `pr-1` (`4px`) | `rounded-full` | `56×6px` (`w-14 h-1.5`), dot `4px` |
| Header & Action Pills | `gap-1.5` (`6px`) | aktif `px-2.5`, sekunder `px-2` | `rounded-full`, `1px` pada non-aktif | tinggi `28px`, settings `28×28px` |
| Subheader Filter | `gap-0.5` (`2px`) | — | — | teks `11px`, ikon `14px` |
| Notification Card | `gap-2.5` (`10px`) antar item | `p-2.5` (`10px`) | `1px` (`border-[#27272A]`), `rounded-[12px]` | avatar `32×32px` (`rounded-[12px]`) |
| List Container | `gap-2` (`8px`) | — | — | vertikal |
| Bottom Page Indicator | `gap-1.5` (`6px`) | `px-3 py-1` (`12px 4px`) | `rounded-full`, `1px` | dot `6px`, aktif `14×6px` |

## 3. Warna, Depth & `box-shadow` (Web → Dynamic Island)
- **Palet Default (`minimalism_dark`):** canvas `#09090B`, notch `#141416`, card/indicator `#1E1E22`, controls/sensor `#27272A`, border `#27272A` / `#3F3F46`, text/aktif `#FAFAFA`, muted `#A1A1AA`.
- **Border Tema Lain:** `#312B42` (Caelestia), `#2A2F3D` (end-4), `#24283B` (Noctalia), `#E2D3C1` (Cozy), `#000000` `border-2` (Neo Brutalism), `border-b`/`border-x` pada varian layout.
- **Depth Stack:** L1 Notch Shell → L2 Notification Cards → L3 Active Toggle Pill (`Popups On`) & Indicator Capsule.
- **`box-shadow` Web → Native:**
  - Dark default: `0 14px 34px rgba(0,0,0,0.65)` → `0 22px 50px rgba(0,0,0,0.68)` → soft outer drop shadow gelap.
  - Claymorphism: inner bevel + `0 4px 10px rgba(125,112,178,0.16)`.
  - Neo Brutalism: `2px 2px 0 #000000` / `3px 3px 0 #000000` hard offset hitam.
  - Neumorphism: `4px 4px 8px #b8c2d1, -4px -4px 8px #ffffff`.
- **Privasi:** Mockup memakai teks contoh fiktif; aplikasi Rust tidak boleh menyimpan isi notifikasi secara persisten ke disk.

## 4. Aturan Interaksi & Daftar Subfolder
- **Fungsi Tombol (Windows & Linux):** Toggle `Popups On`, `DND`, `Clear`, `Settings`, filter aplikasi, klik/hapus kartu notifikasi, dan navigasi halaman wajib berfungsi penuh di Windows dan Linux.
- **Anti-Overflow:** Pengirim dan cuplikan isi wajib `truncate` (`min-w-0`); `<app> · <waktu>` wajib `shrink-0`.
- **Tema langsung (16):** `notifications_center_anime`, `notifications_center_claymorphism`, `notifications_center_cozy`, `notifications_center_cyberpunk_2077`, `notifications_center_flat`, `notifications_center_glassmorphism`, `notifications_center_google_material_3`, `notifications_center_hyprland_caelestia`, `notifications_center_hyprland_end_4`, `notifications_center_hyprland_noctalia`, `notifications_center_macos_style`, `notifications_center_minimalism`, `notifications_center_minimalism_dark`, `notifications_center_neo_brutalism`, `notifications_center_neumorphism`, `notifications_center_windows_11_fluent`.
- **Varian layout (`notification_layout_variant/`, 5):**
  1. `notifications_center_minimalism_dark_layout_1_compact_header_split_meta`
  2. `notifications_center_minimalism_dark_layout_2_two_column_notification_grid`
  3. `notifications_center_minimalism_dark_layout_3_left_control_rail_feed`
  4. `notifications_center_minimalism_dark_layout_4_grouped_app_stack_inline_actions`
  5. `notifications_center_minimalism_dark_layout_5_minimal_feed_bottom_action_bar`
- **Paritas `SoftCanvas` / `src/ui/` (`AGENTS.md` §11):** `box-shadow`, border, depth (`L0–L4`), radius, gap, dan padding masing-masing gaya wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux) pada tiap rilis.

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Notifications**
- **Field / Enum Config:** `config.notification_center_layout` *(enum baru perlu ditambahkan di `src/config.rs`)*
- **Aturan:** Setiap tema dan varian layout pada `notifications_center` wajib dapat dipilih langsung di Settings, disimpan ke `config.toml`, diterapkan live di **Windows & Linux**, serta diberi badge `NEW` (`AGENTS.md §9`) pada rilis saat opsi baru ditambahkan. Wajib tambahkan pemilih layout Notifications Center berisi 5 varian ini di tab **Notifications** Settings (badge `NEW` sesuai `AGENTS.md §9`, berlaku live Windows & Linux).
