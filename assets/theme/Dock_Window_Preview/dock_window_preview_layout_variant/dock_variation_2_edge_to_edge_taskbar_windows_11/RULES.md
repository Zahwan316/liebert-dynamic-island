# Aturan Desain — `dock_variation_2_edge_to_edge_taskbar_windows_11`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `Dock_Window_Preview`.
Lihat juga [RULES.md kategori](../../RULES.md) dan [RULES.md induk](../../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Windows 11 Fluent** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Aturan Parent:** [RULES.md](../RULES.md)
- **Font Mockup Web:** `Poppins`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Window Preview Popover (Centered above Discord Icon in Taskbar)`, `Layout 2: Full-Width Edge-to-Edge Taskbar (Windows 11 Fluent Style)`, `Left: Compact Media Widget`, `Center: Start & Pinned Apps`, `Right: System Tray, Clock & Edge Show Desktop`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `230px`, `260px`, `820px` |
| **Gap** | `gap-1.5`, `gap-2.5`, `gap-2`, `gap-0.5`, `gap-1`, `gap-3` |
| **Padding** | `py-1.5`, `pr-[56px]`, `p-2.5`, `px-0.5`, `px-3`, `px-2.5`, `px-2`, `px-1.5`, `py-1` |
| **Radius** | `rounded-[8px]`, `rounded-full`, `rounded-[12px]`, `rounded-lg`, `rounded-b-[12px]`, `rounded-[6px]` |
| **Border** | `border`, `border-[#32343B]`, `border-t`, `border-[#2C4D63]`, `border-[#3B3D45]` |
| **Warna (Hex)** | `#1F2024`, `#F3F4F6`, `#32343B`, `#4CC2FF`, `#A1A7B3`, `#2D2F36`, `#C42B1C`, `#16171A`, `#E4E7EC`, `#1C1C1F`, `#25262B`, `#182935`, `#2C4D63`, `#9CA3AF` |
| **`box-shadow` / `shadow`** | `shadow-[0_14px_32px_rgba(0,0,0,0.5)]`, `shadow-[0_-4px_24px_rgba(0,0,0,0.4)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Stroke Mica `1px` `#383838`, radius `12px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Dock**
- **Field / Enum Config:** `config.dock_layout_style` (`DockLayoutStyle` / `dock_layout_style_combo`)
- **Aturan Varian:** Varian `dock_variation_2_edge_to_edge_taskbar_windows_11` wajib terekspos dan dapat dipilih pengguna di tab **Dock** pada Settings (persist `config.toml`, live Windows & Linux, serta badge `NEW` pada rilis saat ditambahkan sesuai `AGENTS.md §9`).
