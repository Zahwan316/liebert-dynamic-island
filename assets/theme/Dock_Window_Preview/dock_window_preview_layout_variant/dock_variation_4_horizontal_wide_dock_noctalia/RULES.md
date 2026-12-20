# Aturan Desain — `dock_variation_4_horizontal_wide_dock_noctalia`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `Dock_Window_Preview`.
Lihat juga [RULES.md kategori](../../RULES.md) dan [RULES.md induk](../../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Hyprland Noctalia** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Aturan Parent:** [RULES.md](../RULES.md)
- **Font Mockup Web:** `Poppins`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Fresh Horizontal Dock: Center-Stage App Bar + Media Deck + Telemetry Capsule (Hyprland Noctalia)`, `Window Preview Popover (Anchored directly above Discord in Center Stage)`, `Fresh 3-Module Horizontal Dock Row (1280px)`, `Left Module: Compact Media Deck`, `Center Module: Hero App Stage`, `Prominent All Applications Launcher`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `260px`, `348px`, `1280px` |
| **Gap** | `gap-1`, `gap-1.5`, `gap-3`, `gap-2.5`, `gap-2`, `gap-4` |
| **Padding** | `px-3.5`, `py-2.5`, `pl-[488px]`, `p-3`, `px-3`, `py-2`, `px-1` |
| **Radius** | `rounded-full`, `rounded-[14px]`, `rounded-[24px]`, `rounded-2xl`, `rounded-xl`, `rounded-[12px]`, `rounded-[26px]` |
| **Border** | *(tidak ada)* |
| **Warna (Hex)** | `#0D111A`, `#E6ECF8`, `#8AB4F8`, `#9AA5BD`, `#182235`, `#3A2029`, `#FFB4AB`, `#131926`, `#23324D`, `#1E2638`, `#141B29` |
| **`box-shadow` / `shadow`** | `shadow-[0_20px_48px_rgba(0,0,0,0.52)]`, `shadow-[0_16px_36px_rgba(0,0,0,0.52)]`, `shadow-[0_2px_10px_rgba(138,180,248,0.28)]`, `shadow-[0_0_20px_rgba(138,180,248,0.32)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#24283B`, radius `14px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Dock**
- **Field / Enum Config:** `config.dock_layout_style` (`DockLayoutStyle` / `dock_layout_style_combo`)
- **Aturan Varian:** Varian `dock_variation_4_horizontal_wide_dock_noctalia` wajib terekspos dan dapat dipilih pengguna di tab **Dock** pada Settings (persist `config.toml`, live Windows & Linux, serta badge `NEW` pada rilis saat ditambahkan sesuai `AGENTS.md §9`).
