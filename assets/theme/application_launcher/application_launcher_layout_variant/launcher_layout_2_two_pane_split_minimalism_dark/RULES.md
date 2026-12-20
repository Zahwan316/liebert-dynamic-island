# Aturan Desain — `launcher_layout_2_two_pane_split_minimalism_dark`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `application_launcher`.
Lihat juga [RULES.md kategori](../../RULES.md) dan [RULES.md induk](../../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Minimalism Dark (Default)** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Aturan Parent:** [RULES.md](../RULES.md)
- **Font Mockup Web:** `Inter`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Launcher Layout 2 (Minimalism Dark): Two-Pane Master-Detail Split`, `Left Category & Account Sidebar`, `User + Power at Bottom-Left`, `Right Main Search & Clean List`, `Search + View Controls`, `Mode Chips`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `176px`, `580px` |
| **Gap** | `gap-2`, `gap-1`, `gap-2.5`, `gap-3`, `gap-4`, `gap-1.5` |
| **Padding** | `px-2.5`, `py-1.5`, `px-2`, `py-1`, `py-0.5`, `p-3.5`, `px-1.5`, `pb-0.5`, `pt-3`, `px-3` |
| **Radius** | `rounded-[8px]`, `rounded-[10px]`, `rounded-md`, `rounded-full`, `rounded-[22px]`, `rounded-[12px]` |
| **Border** | `border-[#27272A]`, `border`, `border-r`, `border-t` |
| **Warna (Hex)** | `#141416`, `#FAFAFA`, `#27272A`, `#09090B`, `#71717A`, `#A1A1AA`, `#1E1E22`, `#E85D75`, `#1D2D3E`, `#8AB4F8`, `#2D2218`, `#F59E0B`, `#331B16`, `#FB7185` |
| **`box-shadow` / `shadow`** | `shadow-[0_22px_50px_rgba(0,0,0,0.68)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Soft drop shadow `0 14px 34px rgba(0,0,0,0.65)`.
- **Border Native:** Hairline `1px` `#27272A`/`#3F3F46`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Dock**
- **Field / Enum Config:** `config.dock_all_apps_layout` (`DockAllAppsLayout`)
- **Aturan Varian:** Varian `launcher_layout_2_two_pane_split_minimalism_dark` wajib terekspos dan dapat dipilih pengguna di tab **Dock** pada Settings (persist `config.toml`, live Windows & Linux, serta badge `NEW` pada rilis saat ditambahkan sesuai `AGENTS.md §9`).
