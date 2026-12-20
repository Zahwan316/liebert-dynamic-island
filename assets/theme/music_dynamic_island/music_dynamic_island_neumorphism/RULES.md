# Aturan Desain — `music_dynamic_island_neumorphism`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `music_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Neumorphism** (`Light`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Music Dynamic Island (Neumorphism)
- **Font Mockup Web:** `Inter`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. Compact Live-Lyric Notch`, `2. Expanded Music & Lyrics Dynamic Island Notch`, `Header`, `Main Body`, `Left Player Column`, `Progress`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `116px`, `190px`, `440px`, `540px`, `600px` |
| **Gap** | `gap-3`, `gap-1.5`, `gap-2`, `gap-5`, `gap-[2.5px]`, `gap-2.5` |
| **Padding** | `px-5`, `pb-4`, `pt-0`, `py-1`, `px-4`, `py-2.5`, `pr-1`, `pt-2.5`, `px-1`, `p-3.5` |
| **Radius** | `rounded-full`, `rounded-[18px]`, `rounded-[24px]`, `rounded-b-[20px]`, `rounded-b-[24px]` |
| **Border** | `border`, `border-black/10`, `border-2` |
| **Warna (Hex)** | `#E0E5EC`, `#2D3748`, `#B8C2D1`, `#FFFFFF`, `#1E1E24`, `#34343E`, `#4F46E5`, `#0EA5E9`, `#CBD5E1`, `#64748B` |
| **`box-shadow` / `shadow`** | `shadow-[4px_4px_8px_#b8c2d1,-4px_-4px_8px_#ffffff]`, `shadow-[inset_3px_3px_6px_#b8c2d1,inset_-3px_-3px_6px_#ffffff]`, `shadow-[8px_8px_16px_#b8c2d1,-8px_-8px_16px_#ffffff]`, `shadow-[4px_4px_10px_#b8c2d1,-4px_-4px_10px_#ffffff]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Dual shadow (`+8px #b8c2d1` & `-8px #ffffff`), inset pada input/well.
- **Border Native:** Tanpa stroke keras; depth lewat dual shadow.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
