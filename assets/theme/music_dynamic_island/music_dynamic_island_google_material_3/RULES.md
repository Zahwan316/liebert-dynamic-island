# Aturan Desain — `music_dynamic_island_google_material_3`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `music_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Google Material 3** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Music Dynamic Island (Google Material 3)
- **Font Mockup Web:** `Instrument Sans`, `Red Hat Text`, `Spline Sans Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. Compact Live-Lyric Notch`, `2. Expanded Music & Lyrics Dynamic Island Notch`, `Sensor Pill`, `Header`, `Main Body`, `Left Carousel Arrow`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `116px`, `190px`, `440px`, `540px`, `600px` |
| **Gap** | `gap-1.5`, `gap-3`, `gap-2`, `gap-5`, `gap-[2.5px]`, `gap-3.5`, `gap-2.5` |
| **Padding** | `pt-0`, `pb-4`, `pr-1`, `px-5`, `py-1`, `px-8`, `px-4`, `py-2.5`, `pb-5`, `pt-2.5` |
| **Radius** | `rounded-full`, `rounded-[20px]`, `rounded-b-[24px]`, `rounded-[10px]`, `rounded-b-[28px]`, `rounded-[22px]`, `rounded-[18px]` |
| **Border** | `border`, `border-2`, `border-[#141218]` |
| **Warna (Hex)** | `#09080C`, `#1B1726`, `#141218`, `#E6E0E9`, `#F3EFEA`, `#DDD6CE`, `#1D1B20`, `#CAC4D0`, `#49454F`, `#D0BCFF`, `#A8C7FA`, `#2B2930`, `#938F99`, `#36343B` |
| **`box-shadow` / `shadow`** | `shadow-[0_14px_32px_rgba(0,0,0,0.55)]`, `shadow-[0_24px_54px_rgba(0,0,0,0.68)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#49454F`, radius `20px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
