# Aturan Desain — `liebert_dynamic_island_suite_flat`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `suite_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Flat** (`Dark`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Liebert Dynamic Island Suite (Flat)
- **Font Mockup Web:** `Plus Jakarta Sans`, `JetBrains Mono`, `Material Symbols Outlined`, `"sans-serif" font-weight="800" font-size="11" fill="#38BDF8">LI</text>
    <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#38BDF8"/>
    <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#10B981"/>
    <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#38BDF8"/>
    <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#10B981"/>
  </svg>
          <span class="font-mono-num text-[17px] font-bold tabular-nums">01`, `"sans-serif" font-weight="800" font-size="11" fill="#38BDF8">LI</text>
    <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#38BDF8"/>
    <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#10B981"/>
    <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#38BDF8"/>
    <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#10B981"/>
  </svg>
            </div>
          </div>
          <div class="col-span-7 rounded-[10px] border-0 p-2.5 flex items-center justify-between gap-2" style="background` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. COMPACT NOTCHES ROW`, `2. EXPANDED DYNAMIC ISLAND PAGES GRID`, `HOME`, `SYSTEM`, `CONTROLS`, `TIMER`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `104px`, `220px`, `240px`, `420px`, `560px`, `960px` |
| **Gap** | `gap-2`, `gap-2.5`, `gap-1.5`, `gap-4`, `gap-1`, `gap-5`, `gap-3` |
| **Padding** | `px-2.5`, `py-1`, `px-4`, `p-2.5`, `py-1.5`, `pt-0`, `pb-4`, `pt-2.5`, `pb-3.5`, `py-0.5` |
| **Radius** | `rounded-[8px]`, `rounded-full`, `rounded-[10px]`, `rounded-[14px]`, `rounded-b-[22px]`, `rounded-b-[18px]`, `rounded-b-[24px]` |
| **Border** | `border-0`, `border-[5px]`, `border-2`, `border-r`, `border-black/10` |
| **Warna (Hex)** | `#0F172A`, `#1E293B`, `#F8FAFC`, `#38BDF8`, `#10B981`, `#273549`, `#334155`, `#94A3B8` |
| **`box-shadow` / `shadow`** | *(zero-shadow / flat)* |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Tanpa shadow (`0px` — flat separation via fill delta).
- **Border Native:** Minimal `0–1px` tonal `#273549`/`#334155`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
