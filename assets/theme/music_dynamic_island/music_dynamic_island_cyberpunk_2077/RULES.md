# Aturan Desain — `music_dynamic_island_cyberpunk_2077`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `music_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Cyberpunk 2077** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Music Dynamic Island (Cyberpunk 2077)
- **Font Mockup Web:** `Chakra Petch`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. Compact Live-Lyric Notch`, `2. Expanded Music & Lyrics Dynamic Island Notch`, `Header`, `Main Body`, `Left Player Column`, `Progress`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `116px`, `190px`, `440px`, `540px`, `600px` |
| **Gap** | `gap-3`, `gap-1.5`, `gap-2`, `gap-5`, `gap-[2.5px]`, `gap-2.5` |
| **Padding** | `px-5`, `pb-4`, `pt-0`, `py-1`, `px-4`, `py-2.5`, `pr-1`, `pt-2.5`, `px-1`, `p-3.5` |
| **Radius** | `rounded-[4px]`, `rounded-[2px]`, `rounded-full`, `rounded-b-[20px]`, `rounded-b-[24px]` |
| **Border** | `border`, `border-black/10`, `border-2` |
| **Warna (Hex)** | `#07080D`, `#121624`, `#0B0C12`, `#F4F6FF`, `#F4F0EB`, `#EAE4DC`, `#D9D1C7`, `#141418`, `#FCEE0A`, `#00F0FF`, `#171B28`, `#1F2437`, `#12151F`, `#7AD7E6` |
| **`box-shadow` / `shadow`** | `shadow-[0_14px_32px_rgba(0,240,255,0.14)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Ambient glow cyan `0 14px 32px rgba(0,240,255,0.14)`.
- **Border Native:** Stroke tegas `1px` `#1F2437` / aksen `#FCEE0A`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
