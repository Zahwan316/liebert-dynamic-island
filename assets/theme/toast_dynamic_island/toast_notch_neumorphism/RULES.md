# Aturan Desain — `toast_notch_neumorphism`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `toast_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Neumorphism** (`Light`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Font Mockup Web:** `Inter`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. COMPACT TOAST (Neumorphism — Layout Variation 1)`, `2. EXPANDED TOAST (Neumorphism — Layout Variation 1)`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `460px`, `480px`, `540px` |
| **Gap** | `gap-3`, `gap-2`, `gap-5`, `gap-2.5`, `gap-1.5` |
| **Padding** | `pb-5`, `px-4`, `pt-2.5`, `py-0.5`, `px-2.5`, `pb-3`, `px-2`, `pb-3.5`, `py-1`, `p-3` |
| **Radius** | `rounded-full`, `rounded-[24px]`, `rounded-[14px]`, `rounded-b-[24px]`, `rounded-b-[26px]`, `rounded-[18px]` |
| **Border** | *(tidak ada)* |
| **Warna (Hex)** | `#E0E5EC`, `#2D3748`, `#B8C2D1`, `#FFFFFF`, `#4F46E5`, `#4A5568`, `#718096`, `#CBD5E1` |
| **`box-shadow` / `shadow`** | `shadow-[8px_8px_16px_#b8c2d1,-8px_-8px_16px_#ffffff]`, `shadow-[2px_2px_4px_#b8c2d1,-2px_-2px_4px_#ffffff]`, `shadow-[3px_3px_6px_#b8c2d1,-3px_-3px_6px_#ffffff]`, `shadow-[4px_4px_8px_#b8c2d1,-4px_-4px_8px_#ffffff]`, `shadow-[inset_3px_3px_6px_#b8c2d1,inset_-3px_-3px_6px_#ffffff]`, `shadow-[inset_4px_4px_8px_#b8c2d1,inset_-4px_-4px_8px_#ffffff]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Dual shadow (`+8px #b8c2d1` & `-8px #ffffff`), inset pada input/well.
- **Border Native:** Tanpa stroke keras; depth lewat dual shadow.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
