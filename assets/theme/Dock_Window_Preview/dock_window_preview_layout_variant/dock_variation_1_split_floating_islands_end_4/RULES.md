# Aturan Desain — `dock_variation_1_split_floating_islands_end_4`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `Dock_Window_Preview`.
Lihat juga [RULES.md kategori](../../RULES.md) dan [RULES.md induk](../../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Hyprland end-4** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Aturan Parent:** [RULES.md](../RULES.md)
- **Font Mockup Web:** `Poppins`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Window Preview Popover (Aligned over Discord in Left App Island)`, `Layout 1: Three Split Floating Islands (Hyprland end-4 Style)`, `Island 1: Launcher & Pinned Apps`, `Island 2: Center Media Pill`, `Island 3: System Tray, Clock & Show Desktop`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `260px`, `780px` |
| **Gap** | `gap-1`, `gap-2`, `gap-1.5`, `gap-2.5`, `gap-3`, `gap-0.5` |
| **Padding** | `py-2`, `px-2.5`, `px-3`, `pl-[44px]`, `p-3` |
| **Radius** | `rounded-full`, `rounded-[12px]`, `rounded-md`, `rounded-[20px]`, `rounded-xl`, `rounded-[18px]`, `rounded-[10px]` |
| **Border** | `border`, `border-[#232736]`, `border-[#2D3348]` |
| **Warna (Hex)** | `#0F1117`, `#E6E9F2`, `#232736`, `#B4C5FF`, `#8F96AB`, `#1B1F2C`, `#3A2029`, `#FFB4AB`, `#161923`, `#2D3348`, `#9BA3B8` |
| **`box-shadow` / `shadow`** | `shadow-[0_12px_28px_rgba(0,0,0,0.45)]`, `shadow-[0_14px_32px_rgba(0,0,0,0.48)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#2A2F3D`, radius `18px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Dock**
- **Field / Enum Config:** `config.dock_layout_style` (`DockLayoutStyle` / `dock_layout_style_combo`)
- **Aturan Varian:** Varian `dock_variation_1_split_floating_islands_end_4` wajib terekspos dan dapat dipilih pengguna di tab **Dock** pada Settings (persist `config.toml`, live Windows & Linux, serta badge `NEW` pada rilis saat ditambahkan sesuai `AGENTS.md §9`).
