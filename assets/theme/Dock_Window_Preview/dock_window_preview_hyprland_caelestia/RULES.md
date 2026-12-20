# Aturan Desain — `dock_window_preview_hyprland_caelestia`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `Dock_Window_Preview`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Hyprland Caelestia** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Dock & Window Preview (Hyprland · Caelestia)
- **Font Mockup Web:** `Poppins`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Window Preview Popover`, `Bottom Dock`, `App Icons (44x44 + 4px Active Dots, gap-2.5)`, `Inline Media Pill (No dot underneath)`, `System Tray, Clock & Show Desktop`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `260px`, `376px`, `1280px` |
| **Gap** | `gap-1`, `gap-2.5`, `gap-1.5`, `gap-3`, `gap-2`, `gap-0.5` |
| **Padding** | `px-3`, `py-2`, `p-3` |
| **Radius** | `rounded-full`, `rounded-[14px]`, `rounded-[22px]`, `rounded-[24px]`, `rounded-[16px]`, `rounded-[10px]` |
| **Border** | `border`, `border-[#2A2336]`, `border-[#3B3050]` |
| **Warna (Hex)** | `#110E16`, `#EDE7F6`, `#2A2336`, `#191522`, `#CBA6F7`, `#A89BB9`, `#231C30`, `#3B3050` |
| **`box-shadow` / `shadow`** | `shadow-[0_16px_36px_rgba(0,0,0,0.55)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#312B42`, radius `20px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
