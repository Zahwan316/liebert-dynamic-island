# Aturan Desain — `battery_dynamic_island_glassmorphism`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `battery_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Glassmorphism** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Font Mockup Web:** `Plus Jakarta Sans`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Top Bar`, `Main 3-Column Body`, `Bottom 12-Dot Pagination`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `210px`, `504px`, `540px` |
| **Gap** | `gap-2.5`, `gap-1.5`, `gap-2`, `gap-4`, `gap-3` |
| **Padding** | `pb-5`, `py-1`, `px-5`, `py-2`, `px-4`, `pt-2.5`, `pb-3.5`, `px-3.5`, `pt-0.5`, `px-3` |
| **Radius** | `rounded-full`, `rounded-[12px]`, `rounded-[24px]`, `rounded-b-[20px]`, `rounded-b-[26px]` |
| **Border** | `border`, `border-white/25` |
| **Warna (Hex)** | `#1E1B4B`, `#312E81`, `#0F766E`, `#E2E8F0`, `#67E8F9`, `#FFFFFF` |
| **`box-shadow` / `shadow`** | `shadow-[inset_0_1px_0_rgba(255,255,255,0.3),0_16px_36px_rgba(0,0,0,0.28)]` |
| **Backdrop Blur** | `backdrop-blur-xl` |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Top inner sheen `1px` putih + soft outer shadow `0 16px 36px rgba(0,0,0,0.28)`.
- **Border Native:** Transparan `white/15` + stroke putih halus.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
