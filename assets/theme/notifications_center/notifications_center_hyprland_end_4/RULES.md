# Aturan Desain — `notifications_center_hyprland_end_4`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `notifications_center`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Hyprland end-4** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Notifications Center (Hyprland end-4 · Dynamic Island)
- **Font Mockup Web:** `Instrument Sans`, `Red Hat Text`, `Spline Sans Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Desktop / Waybar Top Edge Preview Frame`, `Top Screen Bezel Strip`, `Dynamic Island Notch Wrapper`, `Left Concave Notch Ear`, `Right Concave Notch Ear`, `Notch Body (Hyprland end-4 Quickshell)`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `500px`, `560px` |
| **Gap** | `gap-2`, `gap-3`, `gap-1.5`, `gap-1` |
| **Padding** | `px-2.5`, `px-1`, `px-3`, `py-1`, `p-3.5`, `pt-0`, `px-5`, `pb-5`, `px-4`, `pt-2.5` |
| **Radius** | `rounded-full`, `rounded-[10px]`, `rounded-[16px]`, `rounded-[11px]`, `rounded-[20px]`, `rounded-b-[24px]`, `rounded-[8px]` |
| **Border** | `border`, `border-[#2A2F3D]`, `border-x`, `border-b` |
| **Warna (Hex)** | `#08090D`, `#151A28`, `#111318`, `#E2E2E9`, `#2A2F3D`, `#1B1F2A`, `#BAC8FF`, `#8E95A8`, `#2B3759`, `#DCE3FF`, `#34426A`, `#A9B0C4`, `#232836`, `#222736` |
| **`box-shadow` / `shadow`** | `shadow-[0_22px_50px_rgba(0,0,0,0.68)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#2A2F3D`, radius `18px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
