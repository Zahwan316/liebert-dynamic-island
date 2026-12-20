# Aturan Desain — `applications_launcher_flat`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `application_launcher`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Flat** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Font Mockup Web:** `Plus Jakarta Sans`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `540px` |
| **Gap** | `gap-2`, `gap-1.5`, `gap-3` |
| **Padding** | `py-1`, `px-2.5`, `p-2.5`, `px-2`, `py-0.5`, `px-3`, `p-3`, `p-4`, `py-2`, `pt-2` |
| **Radius** | `rounded-[8px]`, `rounded-[10px]`, `rounded-[14px]` |
| **Border** | `border-0`, `border-t`, `border-black/10` |
| **Warna (Hex)** | `#0F172A`, `#1E293B`, `#F8FAFC`, `#38BDF8`, `#334155`, `#273549`, `#E85D75`, `#3B82F6`, `#F59E0B`, `#FB7185`, `#F43F5E`, `#FB923C` |
| **`box-shadow` / `shadow`** | *(zero-shadow / flat)* |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Tanpa shadow (`0px` — flat separation via fill delta).
- **Border Native:** Minimal `0–1px` tonal `#273549`/`#334155`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
