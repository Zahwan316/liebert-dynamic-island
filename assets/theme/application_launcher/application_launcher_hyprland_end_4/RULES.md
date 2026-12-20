# Aturan Desain — `application_launcher_hyprland_end_4`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `application_launcher`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Hyprland end-4** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Font Mockup Web:** `Space Grotesk`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Variation 3: Hyprland end-4 (Layout Variation 1)`, `Top Search Hero`, `Category Pills + View Switcher`, `2-Column App Card Grid`, `Bottom User & Quick Actions`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `520px` |
| **Gap** | `gap-2`, `gap-2.5`, `gap-1.5`, `gap-3.5`, `gap-1` |
| **Padding** | `py-1`, `px-2.5`, `p-2.5`, `px-2`, `py-0.5`, `px-1`, `p-4`, `px-3.5`, `py-2.5`, `px-3` |
| **Radius** | `rounded-[10px]`, `rounded-[8px]`, `rounded-[14px]`, `rounded-[12px]`, `rounded-[22px]`, `rounded-full` |
| **Border** | `border-[#232736]`, `border`, `border-t` |
| **Warna (Hex)** | `#0F1117`, `#E6E9F2`, `#232736`, `#161923`, `#B4C5FF`, `#8F96AB`, `#1B1F2C`, `#1E2436`, `#E85D75`, `#252B3D`, `#1D2D3E`, `#8AB4F8`, `#2D2218`, `#F59E0B` |
| **`box-shadow` / `shadow`** | `shadow-[0_22px_50px_rgba(0,0,0,0.6)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#2A2F3D`, radius `18px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
