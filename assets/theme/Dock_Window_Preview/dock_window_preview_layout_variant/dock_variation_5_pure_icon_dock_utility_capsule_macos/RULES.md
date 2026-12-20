# Aturan Desain — `dock_variation_5_pure_icon_dock_utility_capsule_macos`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `Dock_Window_Preview`.
Lihat juga [RULES.md kategori](../../RULES.md) dan [RULES.md induk](../../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **macOS Style** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Aturan Parent:** [RULES.md](../RULES.md)
- **Font Mockup Web:** `Poppins`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Top Row: Window Preview Popover (Anchored above Discord in Left Dock)`, `Bottom Row: Dock on Left + Utility Capsule on Right (Equal 64px Height)`, `Left: Pure macOS App Dock + Minimized Window Thumbnail`, `Slight magnification lift on hovered/active Discord`, `Minimized Window Genie Thumbnail + Show Desktop`, `Right: Utility & Now Playing Capsule (Equal 64px Height)`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `104px`, `256px`, `760px` |
| **Gap** | `gap-1`, `gap-2`, `gap-1.5`, `gap-3`, `gap-2.5`, `gap-4`, `gap-0.5` |
| **Padding** | `pt-0.5`, `pl-[44px]`, `p-3`, `px-3`, `px-4` |
| **Radius** | `rounded-full`, `rounded-[12px]`, `rounded-[18px]`, `rounded-xl`, `rounded-[24px]`, `rounded-[13px]`, `rounded-[11px]` |
| **Border** | `border`, `border-[#2E2E32]`, `border-[#3A3A40]` |
| **Warna (Hex)** | `#161618`, `#F5F5F7`, `#2E2E32`, `#98989D`, `#2C2C30`, `#FF453A`, `#1F1F23`, `#0A84FF`, `#2C2C32`, `#1E1E22`, `#3A3A40`, `#1F3A5F`, `#162740`, `#E5E5EA` |
| **`box-shadow` / `shadow`** | `shadow-[0_18px_40px_rgba(0,0,0,0.55)]`, `shadow-[0_20px_44px_rgba(0,0,0,0.6)]`, `shadow-[0_8px_16px_rgba(10,132,255,0.22)]`, `shadow-[0_20px_44px_rgba(0,0,0,0.55)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Hairline `1px` `#2E2E37`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Dock**
- **Field / Enum Config:** `config.dock_layout_style` (`DockLayoutStyle` / `dock_layout_style_combo`)
- **Aturan Varian:** Varian `dock_variation_5_pure_icon_dock_utility_capsule_macos` wajib terekspos dan dapat dipilih pengguna di tab **Dock** pada Settings (persist `config.toml`, live Windows & Linux, serta badge `NEW` pada rilis saat ditambahkan sesuai `AGENTS.md §9`).
