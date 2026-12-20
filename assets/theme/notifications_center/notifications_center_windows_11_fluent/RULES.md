# Aturan Desain — `notifications_center_windows_11_fluent`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `notifications_center`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Windows 11 Fluent** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Notifications Center (Windows 11 Fluent · Dynamic Island)
- **Font Mockup Web:** `Instrument Sans`, `Red Hat Text`, `Spline Sans Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Desktop / Screen Top Edge Preview Frame`, `Top Screen Bezel Strip`, `Dynamic Island Notch Wrapper`, `Left Concave Notch Ear`, `Right Concave Notch Ear`, `Notch Body (Windows 11 Fluent Dark)`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `500px`, `560px` |
| **Gap** | `gap-1.5`, `gap-2`, `gap-3`, `gap-1` |
| **Padding** | `px-4`, `px-2.5`, `p-3.5`, `pt-0`, `px-5`, `pb-5`, `pt-2`, `pr-1`, `pt-2.5`, `pb-3` |
| **Radius** | `rounded-[4px]`, `rounded-[1px]`, `rounded-full`, `rounded-[6px]`, `rounded-[20px]`, `rounded-b-[14px]` |
| **Border** | `border`, `border-[#383838]`, `border-[#3D3D3D]`, `border-b`, `border-x`, `border-[#2D2D2D]`, `border-[#323232]` |
| **Warna (Hex)** | `#0A0E14`, `#132238`, `#202020`, `#FFFFFF`, `#383838`, `#333333`, `#60CDFF`, `#2D2D2D`, `#A0A0A0`, `#001F2E`, `#77D4FF`, `#3D3D3D`, `#E0E0E0`, `#353535` |
| **`box-shadow` / `shadow`** | `shadow-[0_22px_50px_rgba(0,0,0,0.68)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Stroke Mica `1px` `#383838`, radius `12px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
