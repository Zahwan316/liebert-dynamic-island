# Aturan Desain — `notifications_center_hyprland_noctalia`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `notifications_center`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Hyprland Noctalia** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Notifications Center (Hyprland noctalia-os · Dynamic Island)
- **Font Mockup Web:** `Instrument Sans`, `Red Hat Text`, `Spline Sans Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Desktop / Top Edge Preview Frame`, `Top Screen Bezel Strip`, `Dynamic Island Notch Wrapper`, `Left Concave Notch Ear`, `Right Concave Notch Ear`, `Notch Body (noctalia-os TokyoNight nocturnal)`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `500px`, `560px` |
| **Gap** | `gap-2`, `gap-3`, `gap-1.5`, `gap-1` |
| **Padding** | `px-2.5`, `p-3.5`, `pt-0`, `px-5`, `pb-5`, `px-4`, `pt-2.5`, `pb-4`, `pr-1`, `pb-2.5` |
| **Radius** | `rounded-[2px]`, `rounded-[7px]`, `rounded-full`, `rounded-[11px]`, `rounded-[8px]`, `rounded-[20px]`, `rounded-b-[18px]`, `rounded-[5px]` |
| **Border** | `border`, `border-[#24283B]`, `border-b`, `border-x`, `border-[#1E2233]` |
| **Warna (Hex)** | `#06070A`, `#131726`, `#0D0F14`, `#C0CAF5`, `#24283B`, `#151822`, `#7AA2F7`, `#1E2233`, `#E0E6FF`, `#787C99`, `#1F2742`, `#263052`, `#BB9AF7`, `#9AB9FF` |
| **`box-shadow` / `shadow`** | `shadow-[0_24px_54px_rgba(0,0,0,0.75)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#24283B`, radius `14px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
