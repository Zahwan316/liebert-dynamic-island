# Aturan Desain — `dock_window_preview_cyberpunk_2077`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `Dock_Window_Preview`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Cyberpunk 2077** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Dock & Window Preview (Cyberpunk 2077)
- **Font Mockup Web:** `Poppins`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Window Preview Popover`, `Bottom Dock`, `App Icons (44x44 + 4px Active Dots, gap-2.5)`, `Inline Media Pill (No dot underneath)`, `System Tray, Clock & Show Desktop`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `260px`, `376px`, `1280px` |
| **Gap** | `gap-1`, `gap-2.5`, `gap-1.5`, `gap-3`, `gap-2`, `gap-0.5` |
| **Padding** | `px-3`, `py-2`, `p-4`, `p-3` |
| **Radius** | `rounded-[4px]`, `rounded-full` |
| **Border** | `border`, `border-2`, `border-[#FCEE0A]` |
| **Warna (Hex)** | `#07080D`, `#121624`, `#0B0C12`, `#FCEE0A`, `#00F0FF`, `#171B28` |
| **`box-shadow` / `shadow`** | `shadow-[0_0_24px_rgba(252,238,10,0.18)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Ambient glow cyan `0 14px 32px rgba(0,240,255,0.14)`.
- **Border Native:** Stroke tegas `1px` `#1F2437` / aksen `#FCEE0A`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
