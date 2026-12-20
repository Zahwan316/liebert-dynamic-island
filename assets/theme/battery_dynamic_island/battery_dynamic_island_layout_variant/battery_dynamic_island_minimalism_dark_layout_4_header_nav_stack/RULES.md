# Aturan Desain — `battery_dynamic_island_minimalism_dark_layout_4_header_nav_stack`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `battery_dynamic_island`.
Lihat juga [RULES.md kategori](../../RULES.md) dan [RULES.md induk](../../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Minimalism Dark (Default)** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Aturan Parent:** [RULES.md](../RULES.md)
- **Font Mockup Web:** `Inter`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `210px`, `220px`, `504px`, `540px` |
| **Gap** | `gap-2`, `gap-2.5`, `gap-1.5`, `gap-4` |
| **Padding** | `pb-5`, `py-1`, `px-3`, `py-1.5`, `px-5`, `py-2`, `px-4`, `pt-2.5`, `pb-3.5`, `pt-0.5` |
| **Radius** | `rounded-full`, `rounded-[16px]`, `rounded-[7px]`, `rounded-b-[20px]`, `rounded-b-[24px]`, `rounded-[10px]` |
| **Border** | `border`, `border-[#3F3F46]`, `border-[#2E2E34]` |
| **Warna (Hex)** | `#09090B`, `#141416`, `#FAFAFA`, `#A1A1AA`, `#27272A`, `#3F3F46`, `#1F1F23`, `#2E2E34`, `#71717A` |
| **`box-shadow` / `shadow`** | `shadow-[0_14px_34px_rgba(0,0,0,0.65)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Soft drop shadow `0 14px 34px rgba(0,0,0,0.65)`.
- **Border Native:** Hairline `1px` `#27272A`/`#3F3F46`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Battery**
- **Field / Enum Config:** `config.battery_layout` *(enum baru perlu ditambahkan di `src/config.rs`)*
- **Aturan Varian:** Varian `battery_dynamic_island_minimalism_dark_layout_4_header_nav_stack` wajib terekspos dan dapat dipilih pengguna di tab **Battery** pada Settings (persist `config.toml`, live Windows & Linux, serta badge `NEW` pada rilis saat ditambahkan sesuai `AGENTS.md §9`).
