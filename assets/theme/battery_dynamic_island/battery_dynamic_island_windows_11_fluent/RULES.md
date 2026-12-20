# Aturan Desain — `battery_dynamic_island_windows_11_fluent`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `battery_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Windows 11 Fluent** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Font Mockup Web:** `Plus Jakarta Sans`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Top Bar`, `Main 3-Column Body`, `Bottom 12-Dot Pagination`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `210px`, `504px`, `540px` |
| **Gap** | `gap-2.5`, `gap-1.5`, `gap-2`, `gap-4`, `gap-3` |
| **Padding** | `pb-5`, `py-1`, `px-5`, `py-2`, `px-4`, `pt-2.5`, `pb-3.5`, `px-3.5`, `pt-0.5`, `px-3` |
| **Radius** | `rounded-[1px]`, `rounded-[6px]`, `rounded-[12px]`, `rounded-b-[12px]`, `rounded-b-[14px]` |
| **Border** | `border`, `border-[#3D3D3D]`, `border-[#383838]`, `border-x`, `border-b` |
| **Warna (Hex)** | `#0A0E14`, `#132238`, `#202020`, `#FFFFFF`, `#383838`, `#B5B5B5`, `#60CDFF`, `#2D2D2D`, `#3D3D3D`, `#404040`, `#2B2B2B`, `#525252` |
| **`box-shadow` / `shadow`** | `shadow-[0_16px_36px_rgba(0,0,0,0.55)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Stroke Mica `1px` `#383838`, radius `12px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
