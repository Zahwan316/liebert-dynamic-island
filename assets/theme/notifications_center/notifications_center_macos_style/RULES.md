# Aturan Desain — `notifications_center_macos_style`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `notifications_center`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **macOS Style** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Notifications Center (macOS Style · Dynamic Island)
- **Font Mockup Web:** `Instrument Sans`, `Red Hat Text`, `Spline Sans Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Sensor Pill`, `Header`, `Subheader`, `Cards`, `Bottom Page Indicator`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `476px`, `520px` |
| **Gap** | `gap-2`, `gap-2.5`, `gap-1`, `gap-1.5` |
| **Padding** | `py-1`, `px-2`, `px-4`, `p-2.5`, `pt-0`, `pb-4`, `pt-2`, `pb-3.5`, `pr-1`, `pb-1.5` |
| **Radius** | `rounded-full`, `rounded-lg`, `rounded-xl`, `rounded-[9px]`, `rounded-[20px]`, `rounded-b-[24px]` |
| **Border** | `border`, `border-[#2E2E37]`, `border-b`, `border-[#34343F]`, `border-x`, `border-[#2A2A32]`, `border-[#24242B]` |
| **Warna (Hex)** | `#09090B`, `#18181F`, `#141418`, `#F4F4F5`, `#2A2A32`, `#1C1C22`, `#0A84FF`, `#A1A1AA`, `#2E2E37`, `#D4D4D8`, `#24242B`, `#71717A`, `#34343F`, `#25252E` |
| **`box-shadow` / `shadow`** | `shadow-[0_22px_50px_rgba(0,0,0,0.68)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Hairline `1px` `#2E2E37`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
