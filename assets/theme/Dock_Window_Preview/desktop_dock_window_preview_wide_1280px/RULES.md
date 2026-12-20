# Aturan Desain — `desktop_dock_window_preview_wide_1280px`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `Dock_Window_Preview`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Custom / Reference Variant** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Desktop Dock &amp; Window Preview (Wide 1280px)
- **Font Mockup Web:** `Poppins`, `Spline Sans Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Window Preview Popover (Anchored above Discord Icon)`, `Wide Bottom Dock (1280px Full-Width Desktop Bar)`, `Left: All Apps (Prominent) + Pinned & Running Apps`, `All Applications Icon (Visually Prominent)`, `Empty Breathing Space between App Icons and Music Player`, `Right-Center: Overhauled Inline Media Player (No dot underneath, no borders)`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `260px`, `376px`, `1280px` |
| **Gap** | `gap-1`, `gap-3`, `gap-2.5`, `gap-1.5`, `gap-2`, `gap-6` |
| **Padding** | `py-2`, `px-3`, `pl-[68px]`, `p-3`, `px-4`, `px-1.5` |
| **Radius** | `rounded-full`, `rounded-[12px]`, `rounded-2xl`, `rounded-xl`, `rounded-[24px]`, `rounded-[16px]`, `rounded-[10px]`, `rounded-[14px]` |
| **Border** | *(tidak ada)* |
| **Warna (Hex)** | `#111114`, `#F4F4F5`, `#A1A1AA`, `#23232A`, `#18181D`, `#E4E4E7`, `#FFFFFF`, `#09090B`, `#2A2A32`, `#2E2E38`, `#1D1D24`, `#27272E` |
| **`box-shadow` / `shadow`** | `shadow-[0_16px_36px_rgba(0,0,0,0.55)]`, `shadow-[0_20px_48px_rgba(0,0,0,0.55)]`, `shadow-[0_0_18px_rgba(255,255,255,0.22)]`, `shadow-[0_2px_10px_rgba(255,255,255,0.18)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Soft drop shadow mengikuti tema aktif.
- **Border Native:** Hairline `1px` mengikuti token tema.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
