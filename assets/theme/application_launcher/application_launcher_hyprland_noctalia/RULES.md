# Aturan Desain — `application_launcher_hyprland_noctalia`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `application_launcher`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Hyprland Noctalia** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Font Mockup Web:** `Inter`, `JetBrains Mono`, `Material Symbols Outlined` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `Variation 4: Hyprland Noctalia (Layout Variation 1)`, `Top Search Hero`, `Category Pills + View Switcher`, `2-Column App Card Grid`, `Bottom User & Quick Actions`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `520px` |
| **Gap** | `gap-2`, `gap-2.5`, `gap-1.5`, `gap-3.5`, `gap-1` |
| **Padding** | `py-1`, `px-2.5`, `p-2.5`, `px-2`, `py-0.5`, `px-1`, `p-4`, `px-3.5`, `py-2.5`, `px-3` |
| **Radius** | `rounded-full`, `rounded-[16px]`, `rounded-[10px]`, `rounded-[24px]` |
| **Border** | `border-[#1E2638]`, `border`, `border-t` |
| **Warna (Hex)** | `#0D111A`, `#E6ECF8`, `#1E2638`, `#131926`, `#8AB4F8`, `#9AA5BD`, `#1A2233`, `#182235`, `#E85D75`, `#232E45`, `#1D2D3E`, `#2D2218`, `#F59E0B`, `#331B16` |
| **`box-shadow` / `shadow`** | `shadow-[0_22px_50px_rgba(0,0,0,0.6)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Deep soft drop shadow `0 20px 44px rgba(0,0,0,0.68)`.
- **Border Native:** Tonal border `1px` `#24283B`, radius `14px`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
