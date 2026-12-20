# Aturan Desain — `toast_notch_claymorphism`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `toast_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Claymorphism** (`Light`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Font Mockup Web:** `Fredoka`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. COMPACT TOAST (Claymorphism — Layout Variation 1)`, `2. EXPANDED TOAST (Claymorphism — Layout Variation 1)`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `460px`, `480px`, `540px` |
| **Gap** | `gap-3`, `gap-2`, `gap-5`, `gap-2.5`, `gap-1.5` |
| **Padding** | `pb-5`, `px-4`, `pt-2.5`, `py-0.5`, `px-2.5`, `pb-3`, `px-2`, `pb-3.5`, `py-1`, `p-3` |
| **Radius** | `rounded-full`, `rounded-[28px]`, `rounded-[16px]`, `rounded-b-[26px]`, `rounded-b-[28px]`, `rounded-[20px]` |
| **Border** | *(tidak ada)* |
| **Warna (Hex)** | `#E6E1F9`, `#F7F5FF`, `#2D264B`, `#ECE8FC`, `#7C5DFA`, `#FFFFFF`, `#5C5380`, `#7B72A0`, `#E2DCF8` |
| **`box-shadow` / `shadow`** | `shadow-[inset_-2px_-2px_5px_rgba(180,170,220,0.3),inset_2px_2px_5px_rgba(255,255,255,0.9),0_4px_10px_rgba(125,112,178,0.16)]`, `shadow-[inset_-4px_-4px_10px_rgba(162,149,214,0.3),inset_4px_4px_10px_rgba(255,255,255,0.95),8px_12px_24px_rgba(125,112,178,0.25)]`, `shadow-[inset_-2px_-2px_5px_rgba(162,149,214,0.25),inset_2px_2px_5px_rgba(255,255,255,0.9)]`, `shadow-[inset_-2px_-2px_6px_rgba(162,149,214,0.25),inset_2px_2px_6px_rgba(255,255,255,0.85)]`, `shadow-[inset_-2px_-2px_6px_rgba(60,35,160,0.35),inset_2px_2px_6px_rgba(255,255,255,0.35),0_6px_14px_rgba(124,93,250,0.35)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Inner bevel terang kiri-atas + inner shade ungu kanan-bawah + tinted outer shadow.
- **Border Native:** Rounded penuh, tanpa stroke keras.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
