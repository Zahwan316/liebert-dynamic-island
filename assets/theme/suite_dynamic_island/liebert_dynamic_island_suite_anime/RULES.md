# Aturan Desain — `liebert_dynamic_island_suite_anime`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `suite_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Anime** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Liebert Dynamic Island Suite (Anime)
- **Font Mockup Web:** `M PLUS Rounded 1c`, `Space Grotesk`, `JetBrains Mono`, `Material Symbols Outlined`, `"sans-serif" font-weight="800" font-size="11" fill="#FF5C8D">LI</text>
    <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#FF5C8D"/>
    <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#5EEAD4"/>
    <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#FF5C8D"/>
    <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#5EEAD4"/>
  </svg>
          <span class="font-mono-num text-[17px] font-bold tabular-nums">01` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. COMPACT NOTCHES ROW`, `2. EXPANDED DYNAMIC ISLAND PAGES GRID`, `HOME`, `SYSTEM`, `CONTROLS`, `TIMER`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `104px`, `220px`, `240px`, `420px`, `560px`, `960px` |
| **Gap** | `gap-2`, `gap-2.5`, `gap-1.5`, `gap-4`, `gap-1`, `gap-5`, `gap-3` |
| **Padding** | `px-2.5`, `py-1`, `px-4`, `p-2.5`, `py-1.5`, `pt-0`, `pb-4`, `pt-2.5`, `pb-3.5`, `py-0.5` |
| **Radius** | `rounded-full`, `rounded-[18px]`, `rounded-[24px]`, `rounded-b-[22px]`, `rounded-b-[18px]`, `rounded-b-[24px]` |
| **Border** | `border-2`, `border`, `border-[5px]`, `border-r`, `border-black/10` |
| **Warna (Hex)** | `#170F24`, `#28183D`, `#1A1328`, `#FFF5FA`, `#FF5C8D`, `#5EEAD4`, `#FF7EB6`, `#2D2044`, `#FFFFFF`, `#231936`, `#D4B8D8`, `#9D174D` |
| **`box-shadow` / `shadow`** | `shadow-[0_16px_36px_rgba(255,92,141,0.2)]`, `shadow-[0_3px_0_#9D174D]`, `shadow-[0_16px_36px_rgba(255,92,141,0.22)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Ambient glow pink `0 16px 36px rgba(255,92,141,0.20)`.
- **Border Native:** Stroke `1px` `#2D2044` / aksen `#FF5C8D`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
