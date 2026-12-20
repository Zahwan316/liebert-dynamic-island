# Aturan Desain — `music_dynamic_island_hyprland_noctalia`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `music_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Hyprland Noctalia** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Music Dynamic Island (Hyprland · Noctalia)
- **Font Mockup Web:** `Instrument Sans`, `Red Hat Text`, `Spline Sans Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. Compact Live-Lyric Notch (noctalia-os)`, `2. Expanded Music & Lyrics Dynamic Island Notch (noctalia-os)`, `Sensor Pill`, `Header`, `Main Body`, `Left Player Column`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `116px`, `190px`, `440px`, `540px`, `600px` |
| **Gap** | `gap-3`, `gap-1.5`, `gap-2`, `gap-5`, `gap-[2.5px]`, `gap-2.5` |
| **Padding** | `pt-0`, `pb-4`, `pr-1`, `px-5`, `py-1`, `px-8`, `px-4`, `py-2.5`, `pb-5`, `pt-2.5` |
| **Radius** | `rounded-[6px]`, `rounded-[2px]`, `rounded-[7px]`, `rounded-full`, `rounded-[1px]`, `rounded-[20px]`, `rounded-b-[14px]`, `rounded-b-[18px]`, `rounded-[12px]`, `rounded-[9px]` |
| **Border** | `border`, `border-[#24283B]`, `border-b`, `border-[#1E2233]`, `border-2`, `border-[#0D0F14]` |
| **Warna (Hex)** | `#06070A`, `#131726`, `#0D0F14`, `#C0CAF5`, `#F3EFEA`, `#DDD6CE`, `#7AA2F7`, `#E0E6FF`, `#787C99`, `#BB9AF7`, `#151822`, `#1E2233`, `#24283B`, `#F4F0EB` |
| **`box-shadow` / `shadow`** | `shadow-[0_16px_36px_rgba(0,0,0,0.72)]`, `shadow-[0_24px_56px_rgba(0,0,0,0.78)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#24283B`, radius `14px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
