# Aturan Desain — `liebert_dynamic_island_suite_minimalism_dark_child_layout_2`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `suite_dynamic_island`.
Lihat juga [RULES.md kategori](../../RULES.md) dan [RULES.md induk](../../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Minimalism Dark (Default)** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Aturan Parent:** [RULES.md](../RULES.md)
- **Judul Mockup:** Liebert Dynamic Island Suite (Minimalism Dark · Child Layout 2)
- **Font Mockup Web:** `Inter`, `JetBrains Mono`, `Material Symbols Outlined`, `"sans-serif" font-weight="800" font-size="11" fill="#FAFAFA">LI</text>
  <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#FAFAFA"/>
  <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#A1A1AA"/>
  <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#FAFAFA"/>
  <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#A1A1AA"/>
</svg></div>
    </div>
  </div>
</div>
      
<div class="w-full rounded-[16px] bg-[#09090B] pt-0 px-4 pb-4 flex flex-col items-center overflow-hidden">
  <div class="w-full h-[3px]" style="background`, `"sans-serif" font-weight="800" font-size="11" fill="#FAFAFA">LI</text>
  <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#FAFAFA"/>
  <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#A1A1AA"/>
  <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#FAFAFA"/>
  <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#A1A1AA"/>
</svg></div>
       <div class="col-span-7 rounded-[12px] border border-[#27272A] p-2.5 flex items-center justify-between gap-2" style="background` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. COMPACT NOTCHES ROW`, `2. EXPANDED DYNAMIC ISLAND PAGES GRID`, `SCREENSHOT NOTCH`, `3. LIEBERT SETTINGS — THEME & FONTS`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `220px`, `240px`, `420px`, `560px`, `960px` |
| **Gap** | `gap-2`, `gap-1`, `gap-1.5`, `gap-2.5`, `gap-4`, `gap-5`, `gap-3` |
| **Padding** | `py-1`, `px-2.5`, `px-4`, `p-2`, `pt-0`, `pb-4`, `pt-2.5`, `pb-3.5`, `p-2.5`, `py-0.5` |
| **Radius** | `rounded-full`, `rounded-[12px]`, `rounded-[16px]`, `rounded-b-[22px]`, `rounded-[8px]`, `rounded-b-[18px]`, `rounded-[10px]`, `rounded-b-[24px]` |
| **Border** | `border`, `border-[#27272A]`, `border-[#3F3F46]`, `border-2`, `border-b` |
| **Warna (Hex)** | `#09090B`, `#141416`, `#FAFAFA`, `#A1A1AA`, `#27272A`, `#1E1E22`, `#3F3F46`, `#18181B` |
| **`box-shadow` / `shadow`** | `shadow-[0_14px_34px_rgba(0,0,0,0.65)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Soft drop shadow `0 14px 34px rgba(0,0,0,0.65)`.
- **Border Native:** Hairline `1px` `#27272A`/`#3F3F46`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Expanded & Home / Theme & Fonts**
- **Field / Enum Config:** `config.island_layout_variant` *(enum baru untuk child layout 1–5)* & `THEME_PRESETS` (`cyberpunk_2077`)
- **Aturan Varian:** Varian `liebert_dynamic_island_suite_minimalism_dark_child_layout_2` wajib terekspos dan dapat dipilih pengguna di tab **Expanded & Home / Theme & Fonts** pada Settings (persist `config.toml`, live Windows & Linux, serta badge `NEW` pada rilis saat ditambahkan sesuai `AGENTS.md §9`).
