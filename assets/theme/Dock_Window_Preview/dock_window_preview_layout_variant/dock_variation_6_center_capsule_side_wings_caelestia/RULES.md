# Aturan Desain — `dock_variation_6_center_capsule_side_wings_caelestia`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `Dock_Window_Preview`.
Lihat juga [RULES.md kategori](../../RULES.md) dan [RULES.md induk](../../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Hyprland Caelestia** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Aturan Parent:** [RULES.md](../RULES.md)
- **Font Mockup Web:** `Poppins`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Window Preview Popover (Anchored above Center App Capsule)`, `Layout 6: Center App Capsule + Symmetrical Side Utility Wings (Hyprland Caelestia Style)`, `Left Wing: Media Pill`, `Center Capsule: App Launcher & Running Apps`, `Right Wing: Tray + Clock + Show Desktop`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `238px`, `258px`, `260px`, `780px` |
| **Gap** | `gap-1.5`, `gap-2.5`, `gap-3`, `gap-2`, `gap-0.5`, `gap-1` |
| **Padding** | `py-2`, `px-3`, `p-3`, `px-3.5`, `pl-1` |
| **Radius** | `rounded-full`, `rounded-[22px]`, `rounded-[14px]` |
| **Border** | `border`, `border-[#2A2336]`, `border-[#3B3050]` |
| **Warna (Hex)** | `#110E16`, `#EDE7F6`, `#2A2336`, `#CBA6F7`, `#A89BB9`, `#231C30`, `#3A2029`, `#F38BA8`, `#191522`, `#3B3050` |
| **`box-shadow` / `shadow`** | `shadow-[0_12px_28px_rgba(0,0,0,0.48)]`, `shadow-[0_16px_36px_rgba(0,0,0,0.55)]`, `shadow-[0_14px_34px_rgba(0,0,0,0.52)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#312B42`, radius `20px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Dock**
- **Field / Enum Config:** `config.dock_layout_style` (`DockLayoutStyle` / `dock_layout_style_combo`)
- **Aturan Varian:** Varian `dock_variation_6_center_capsule_side_wings_caelestia` wajib terekspos dan dapat dipilih pengguna di tab **Dock** pada Settings (persist `config.toml`, live Windows & Linux, serta badge `NEW` pada rilis saat ditambahkan sesuai `AGENTS.md §9`).
