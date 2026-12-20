# Aturan Desain — `notifications_center_neo_brutalism`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `notifications_center`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Neo Brutalism** (`Light`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Font Mockup Web:** `Space Grotesk`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Top Sensor Pill`, `Header`, `Subheader`, `Cards`, `Bottom Page Indicator`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `476px`, `520px` |
| **Gap** | `gap-2`, `gap-2.5`, `gap-1.5`, `gap-1`, `gap-0.5` |
| **Padding** | `px-2`, `p-2.5`, `pb-4`, `px-4`, `pt-2`, `pb-3.5`, `pr-1`, `px-2.5`, `pt-0.5`, `px-3` |
| **Radius** | `rounded-[4px]`, `rounded-[2px]`, `rounded-full`, `rounded-[6px]`, `rounded-b-[10px]` |
| **Border** | `border-2`, `border-[#000000]`, `border-x-[2px]`, `border-b-[2px]` |
| **Warna (Hex)** | `#FFFDF2`, `#FFE500`, `#000000`, `#18181B`, `#FF5A5F`, `#FFFFFF`, `#7DF9FF`, `#27272A` |
| **`box-shadow` / `shadow`** | `shadow-[2px_2px_0px_#000000]`, `shadow-[3px_3px_0px_#000000]`, `shadow-[5px_5px_0px_#000000]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Hard offset shadow hitam tanpa blur (`2–6px 2–6px 0 #000000`).
- **Border Native:** Solid `border-2` (`2px`) hitam `#000000`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
