# Aturan Desain — `music_dynamic_island_cozy`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `music_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Cozy** (`Light`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Music Dynamic Island (Cozy)
- **Font Mockup Web:** `Nunito`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. Compact Live-Lyric Notch`, `2. Expanded Music & Lyrics Dynamic Island Notch`, `Header`, `Main Body`, `Left Player Column`, `Progress`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `116px`, `190px`, `440px`, `540px`, `600px` |
| **Gap** | `gap-3`, `gap-1.5`, `gap-2`, `gap-5`, `gap-[2.5px]`, `gap-2.5` |
| **Padding** | `px-5`, `pb-4`, `pt-0`, `py-1`, `px-4`, `py-2.5`, `pr-1`, `pt-2.5`, `px-1`, `p-3.5` |
| **Radius** | `rounded-full`, `rounded-[18px]`, `rounded-[24px]`, `rounded-b-[20px]`, `rounded-b-[24px]` |
| **Border** | `border`, `border-[#E2D3C1]`, `border-black/10`, `border-2` |
| **Warna (Hex)** | `#EAE0D2`, `#FAF4EB`, `#3D2F28`, `#1E1E24`, `#34343E`, `#D97757`, `#6B8E6E`, `#E2D3C1`, `#F3E9DC`, `#E8DAC8`, `#FFFDF9`, `#7D685C` |
| **`box-shadow` / `shadow`** | `shadow-[0_14px_32px_rgba(92,68,51,0.12)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Soft warm shadow `0 14px 32px rgba(92,68,51,0.12)`.
- **Border Native:** Border hangat `1px` `#E2D3C1`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
