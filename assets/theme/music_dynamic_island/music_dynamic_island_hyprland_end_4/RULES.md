# Aturan Desain — `music_dynamic_island_hyprland_end_4`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `music_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Hyprland end-4** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Music Dynamic Island (Hyprland · end-4)
- **Font Mockup Web:** `Instrument Sans`, `Red Hat Text`, `Spline Sans Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. Compact Live-Lyric Notch (end-4 Quickshell)`, `2. Expanded Music & Lyrics Dynamic Island Notch (end-4)`, `Sensor Pill`, `Header`, `Main Body`, `Left Player Column`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `116px`, `190px`, `440px`, `540px`, `600px` |
| **Gap** | `gap-1.5`, `gap-3`, `gap-2`, `gap-5`, `gap-[2.5px]`, `gap-2.5` |
| **Padding** | `pt-0`, `pb-4`, `pr-1`, `px-5`, `py-1`, `px-8`, `px-4`, `py-2.5`, `pb-5`, `pt-2.5` |
| **Radius** | `rounded-full`, `rounded-[9px]`, `rounded-[10px]`, `rounded-[20px]`, `rounded-b-[20px]`, `rounded-b-[24px]`, `rounded-[18px]`, `rounded-[14px]` |
| **Border** | `border`, `border-[#2A2F3D]`, `border-2`, `border-[#1B1F2A]` |
| **Warna (Hex)** | `#08090D`, `#151A28`, `#111318`, `#E2E2E9`, `#F3EFEA`, `#DDD6CE`, `#BAC8FF`, `#8E95A8`, `#DCE3FF`, `#1B1F2A`, `#2A2F3D`, `#A9B0C4`, `#F4F0EB`, `#EAE4DC` |
| **`box-shadow` / `shadow`** | `shadow-[0_14px_32px_rgba(0,0,0,0.62)]`, `shadow-[0_24px_54px_rgba(0,0,0,0.7)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#2A2F3D`, radius `18px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
