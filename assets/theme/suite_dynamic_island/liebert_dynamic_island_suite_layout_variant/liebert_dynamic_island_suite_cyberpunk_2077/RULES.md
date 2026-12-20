# Aturan Desain — `liebert_dynamic_island_suite_cyberpunk_2077`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `suite_dynamic_island`.
Lihat juga [RULES.md kategori](../../RULES.md) dan [RULES.md induk](../../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Cyberpunk 2077** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Aturan Parent:** [RULES.md](../RULES.md)
- **Judul Mockup:** Liebert Dynamic Island Suite (Cyberpunk 2077)
- **Font Mockup Web:** `Chakra Petch`, `JetBrains Mono`, `Material Symbols Outlined`, `"sans-serif" font-weight="800" font-size="11" fill="#FCEE0A">LI</text>
    <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#FCEE0A"/>
    <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#00F0FF"/>
    <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#FCEE0A"/>
    <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#00F0FF"/>
  </svg>
          <span class="font-mono-num text-[17px] font-bold tabular-nums">01`, `"sans-serif" font-weight="800" font-size="11" fill="#FCEE0A">LI</text>
    <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#FCEE0A"/>
    <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#00F0FF"/>
    <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#FCEE0A"/>
    <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#00F0FF"/>
  </svg>
            </div>
          </div>
          <div class="col-span-7 rounded-[4px] border border-[#00F0FF]/45 p-2.5 flex items-center justify-between gap-2" style="background` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. COMPACT NOTCHES ROW`, `2. EXPANDED DYNAMIC ISLAND PAGES GRID`, `HOME`, `SYSTEM`, `CONTROLS`, `TIMER`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `104px`, `220px`, `240px`, `420px`, `560px`, `960px` |
| **Gap** | `gap-2`, `gap-2.5`, `gap-1.5`, `gap-4`, `gap-1`, `gap-5`, `gap-3` |
| **Padding** | `px-2.5`, `py-1`, `px-4`, `p-2.5`, `py-1.5`, `pt-0`, `pb-4`, `pt-2.5`, `pb-3.5`, `py-0.5` |
| **Radius** | `rounded-[4px]`, `rounded-[2px]`, `rounded-b-[22px]`, `rounded-full`, `rounded-b-[18px]`, `rounded-b-[24px]` |
| **Border** | `border`, `border-2`, `border-[5px]`, `border-[#FCEE0A]`, `border-r`, `border-black/10` |
| **Warna (Hex)** | `#07080D`, `#121624`, `#0B0C12`, `#F4F6FF`, `#FCEE0A`, `#00F0FF`, `#171B28`, `#12151F`, `#7AD7E6`, `#1F2437` |
| **`box-shadow` / `shadow`** | `shadow-[0_14px_32px_rgba(0,240,255,0.14)]`, `shadow-[0_0_24px_rgba(252,238,10,0.18)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Ambient glow cyan `0 14px 32px rgba(0,240,255,0.14)`.
- **Border Native:** Stroke tegas `1px` `#1F2437` / aksen `#FCEE0A`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Expanded & Home / Theme & Fonts**
- **Field / Enum Config:** `config.island_layout_variant` *(enum baru untuk child layout 1–5)* & `THEME_PRESETS` (`cyberpunk_2077`)
- **Aturan Varian:** Varian `liebert_dynamic_island_suite_cyberpunk_2077` wajib terekspos dan dapat dipilih pengguna di tab **Expanded & Home / Theme & Fonts** pada Settings (persist `config.toml`, live Windows & Linux, serta badge `NEW` pada rilis saat ditambahkan sesuai `AGENTS.md §9`).
