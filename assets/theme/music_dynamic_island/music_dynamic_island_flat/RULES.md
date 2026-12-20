# Aturan Desain — `music_dynamic_island_flat`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `music_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Flat** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Music Dynamic Island (Flat)
- **Font Mockup Web:** `Plus Jakarta Sans`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. Compact Live-Lyric Notch`, `2. Expanded Music & Lyrics Dynamic Island Notch`, `Header`, `Main Body`, `Left Player Column`, `Progress`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `116px`, `190px`, `440px`, `540px`, `600px` |
| **Gap** | `gap-3`, `gap-1.5`, `gap-2`, `gap-5`, `gap-[2.5px]`, `gap-2.5` |
| **Padding** | `px-5`, `pb-4`, `pt-0`, `py-1`, `px-4`, `py-2.5`, `pr-1`, `pt-2.5`, `px-1`, `p-3.5` |
| **Radius** | `rounded-full`, `rounded-[8px]`, `rounded-[10px]`, `rounded-[14px]`, `rounded-b-[20px]`, `rounded-b-[24px]` |
| **Border** | `border-0`, `border`, `border-black/10`, `border-2` |
| **Warna (Hex)** | `#0F172A`, `#1E293B`, `#F8FAFC`, `#F4F0EB`, `#EAE4DC`, `#D9D1C7`, `#141418`, `#38BDF8`, `#10B981`, `#273549`, `#334155`, `#94A3B8` |
| **`box-shadow` / `shadow`** | *(zero-shadow / flat)* |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Tanpa shadow (`0px` — flat separation via fill delta).
- **Border Native:** Minimal `0–1px` tonal `#273549`/`#334155`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
