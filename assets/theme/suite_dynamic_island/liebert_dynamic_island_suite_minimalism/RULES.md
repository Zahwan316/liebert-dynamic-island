# Aturan Desain — `liebert_dynamic_island_suite_minimalism`

Spesifikasi gaya untuk mockup [`code.html`](code.html) pada kategori `suite_dynamic_island`.
Lihat juga [RULES.md kategori](../RULES.md) dan [RULES.md induk](../../RULES.md).

## 1. Identitas Gaya & Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum merancang, mengubah, atau mengimplementasikan tema/layout ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca [`code.html`](code.html) terlebih dahulu** agar memahami gambaran visual, struktur layout, proporsi, warna, border, depth, dan `box-shadow` yang sebenarnya (bukan menebak dari ringkasan saja).
- **Gaya / Tema:** **Minimalism** (`Light`)
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700` dari `assets/fonts/Poppins-*.ttf`). Angka jam/durasi/timer/persentase wajib `tabular-nums`.
- **Judul Mockup:** Liebert Dynamic Island Suite (Minimalism)
- **Font Mockup Web:** `Inter`, `JetBrains Mono`, `Material Symbols Outlined`, `"sans-serif" font-weight="800" font-size="11" fill="#111111">LI</text>
    <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#111111"/>
    <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#71717A"/>
    <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#111111"/>
    <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#71717A"/>
  </svg>
          <span class="font-mono-num text-[17px] font-bold tabular-nums">01`, `"sans-serif" font-weight="800" font-size="11" fill="#111111">LI</text>
    <rect x="6" y="16" width="2.5" height="7" rx="1.2" fill="#111111"/>
    <rect x="10.5" y="18" width="2.5" height="5" rx="1.2" fill="#71717A"/>
    <rect x="15" y="15" width="2.5" height="8" rx="1.2" fill="#111111"/>
    <rect x="19.5" y="17" width="2.5" height="6" rx="1.2" fill="#71717A"/>
  </svg>
            </div>
          </div>
          <div class="col-span-7 rounded-[12px] border border-[#E4E4E7] p-2.5 flex items-center justify-between gap-2" style="background` *(dinormalkan ke **`Poppins`** pada aplikasi native)*
- **Struktur Bagian:** `1. COMPACT NOTCHES ROW`, `2. EXPANDED DYNAMIC ISLAND PAGES GRID`, `HOME`, `SYSTEM`, `CONTROLS`, `TIMER`

## 2. Token Aktual dari `code.html`
| Properti | Nilai Aktual (`code.html`) |
|---|---|
| **Lebar (`w-[px]`)** | `104px`, `220px`, `240px`, `420px`, `560px`, `960px` |
| **Gap** | `gap-2`, `gap-2.5`, `gap-1.5`, `gap-4`, `gap-1`, `gap-5`, `gap-3` |
| **Padding** | `px-2.5`, `py-1`, `px-4`, `p-2.5`, `py-1.5`, `pt-0`, `pb-4`, `pt-2.5`, `pb-3.5`, `py-0.5` |
| **Radius** | `rounded-full`, `rounded-[12px]`, `rounded-[16px]`, `rounded-b-[22px]`, `rounded-b-[18px]`, `rounded-b-[24px]` |
| **Border** | `border`, `border-[#E4E4E7]`, `border-[5px]`, `border-2`, `border-r`, `border-black/10` |
| **Warna (Hex)** | `#EAEAE6`, `#FFFFFF`, `#111111`, `#71717A`, `#E4E4E7`, `#F4F4F5`, `#F7F7F5` |
| **`box-shadow` / `shadow`** | `shadow-[0_8px_24px_rgba(0,0,0,0.06)]` |
| **Backdrop Blur** | *(tidak ada)* |

## 3. Penerapan Nyata di Dynamic Island (`SoftCanvas` / `src/ui/`)
- **Depth & Layering:** Ikuti hierarki `L0` (canvas transparan) → `L1` (shell notch/dock/launcher) → `L2` (card/well) → `L3` (pill/tombol/chip) → `L4` (popover/context menu `Order::Foreground`).
- **`box-shadow` / Shadow Native:** Soft drop shadow `0 8px 24px rgba(0,0,0,0.06)`.
- **Border Native:** Hairline `1px` `#E4E4E7`.
- **Paritas Tiap Rilis (`AGENTS.md` §11):** `box-shadow`, border, depth, radius, gap, dan padding varian ini wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux), bukan hanya dokumentasi.
- **Semua Tombol Wajib Berfungsi:** Setiap tombol, ikon, toggle, filter, navigasi, dan aksi context menu wajib berjalan sebagaimana fungsinya di **Windows dan Linux**.
- **Target RAM:** Hormati anggaran `< 10 MB` (tanpa WebView/CDN runtime; ikon memakai `src/ui/icons.rs`).
