# Aturan Desain — `liebert_dynamic_island_suite_neumorphism`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `suite_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Neumorphism** (`Light`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Liebert Dynamic Island Suite (Neumorphism)
- **Font Mockup Web:** `Inter`, `JetBrains Mono`, `Material Symbols Outlined`, `"sans-serif" font-weight="800" font-size="11" fill="#4F46E5">LI</text>
    <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#4F46E5"/>
    <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#2D3748"/>
    <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#4F46E5"/>
    <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#2D3748"/>
  </svg>
          <span class="font-mono-num text-[17px] font-bold tabular-nums">01`, `"sans-serif" font-weight="800" font-size="11" fill="#4F46E5">LI</text>
    <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#4F46E5"/>
    <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#2D3748"/>
    <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#4F46E5"/>
    <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#2D3748"/>
  </svg>
            </div>
          </div>
          <div class="col-span-7 rounded-[18px] shadow-[inset_3px_3px_6px_#b8c2d1,inset_-3px_-3px_6px_#ffffff] p-2.5 flex items-center justify-between gap-2" style="background` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. COMPACT NOTCHES ROW`, `2. EXPANDED DYNAMIC ISLAND PAGES GRID`, `HOME`, `SYSTEM`, `CONTROLS`, `TIMER`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `104px`, `220px`, `240px`, `420px`, `560px`, `960px` |
| **Gap** | `gap-2`, `gap-2.5`, `gap-1.5`, `gap-4`, `gap-1`, `gap-5`, `gap-3` |
| **Padding** | `px-2.5`, `py-1`, `px-4`, `p-2.5`, `py-1.5`, `pt-0`, `pb-4`, `pt-2.5`, `pb-3.5`, `py-0.5` |
| **Radius** | `rounded-full`, `rounded-[18px]`, `rounded-[24px]`, `rounded-b-[22px]`, `rounded-b-[18px]`, `rounded-b-[24px]` |
| **Border** | `border-[5px]`, `border-2`, `border-r`, `border-black/10` |
| **Warna (Hex)** | `#E0E5EC`, `#2D3748`, `#B8C2D1`, `#FFFFFF`, `#4F46E5`, `#64748B`, `#CBD5E1`, `#0EA5E9` |
| **`box-shadow` / `shadow`** | `shadow-[inset_3px_3px_6px_#b8c2d1,inset_-3px_-3px_6px_#ffffff]`, `shadow-[4px_4px_8px_#b8c2d1,-4px_-4px_8px_#ffffff]`, `shadow-[8px_8px_16px_#b8c2d1,-8px_-8px_16px_#ffffff]`, `shadow-[4px_4px_10px_#b8c2d1,-4px_-4px_10px_#ffffff]`, `shadow-[10px_10px_20px_#b8c2d1,-10px_-10px_20px_#ffffff]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Dual shadow (`+8px #b8c2d1` & `-8px #ffffff`), inset pada input/well.
- **Border Native:** Tanpa stroke keras; depth lewat dual shadow.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
