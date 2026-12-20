# Aturan Desain — `toast_notch_variation_1_google_material_3`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `toast_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Google Material 3** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Font Mockup Web:** `Plus Jakarta Sans`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. COMPACT TOAST (Google Material 3 — Split Pill Header + Centered Timer)`, `2. EXPANDED TOAST (Google Material 3 — Top App Bar + Full-Width Tonal Action Pill)`, `Top Bar`, `Message Body`, `Progress + Primary Dismiss Pill`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `460px`, `480px`, `540px` |
| **Gap** | `gap-3`, `gap-2`, `gap-5`, `gap-2.5`, `gap-1.5` |
| **Padding** | `pb-5`, `px-4`, `pt-2.5`, `py-0.5`, `px-2.5`, `pb-3`, `px-2`, `pb-3.5`, `py-1`, `p-3` |
| **Radius** | `rounded-full`, `rounded-2xl`, `rounded-[14px]`, `rounded-b-[24px]`, `rounded-b-[26px]`, `rounded-[18px]` |
| **Border** | *(tidak ada)* |
| **Warna (Hex)** | `#0C0B10`, `#171520`, `#141218`, `#E6E0E9`, `#2B2930`, `#D0BCFF`, `#381E72`, `#CAC4D0`, `#938F99`, `#36343B`, `#211F26`, `#4F378B`, `#6750A4`, `#EADDFF` |
| **`box-shadow` / `shadow`** | `shadow-[0_14px_32px_rgba(0,0,0,0.45)]`, `shadow-[0_18px_40px_rgba(0,0,0,0.5)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#49454F`, radius `20px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
