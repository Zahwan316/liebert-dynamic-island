# Aturan Desain Varian Layout — `battery_dynamic_island_layout_variant`

Daftar aturan untuk seluruh subfolder varian layout di dalam `battery_dynamic_island/battery_dynamic_island_layout_variant/`. Lihat aturan kategori di [RULES.md kategori](../RULES.md) dan aturan induk di [RULES.md induk](../../RULES.md).

## 1. Standar Wajib (Web → Dynamic Island Native)
- **Default Font:** **`Poppins`** (`assets/fonts/Poppins-{Regular,SemiBold,Bold}.ttf`); angka/jam/timer wajib `tabular-nums`.
- **Render Nyata `SoftCanvas` / `src/ui/`:** Setiap rilis yang memakai varian di folder ini wajib merender `gap`, `padding`, `border`, `radius`, `depth` (`L0–L4`), dan `box-shadow` khusus gayanya secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux).
- **Semua Tombol Wajib Berfungsi:** Seluruh kontrol, navigasi, toggle, dan aksi pada setiap varian wajib berfungsi penuh di **Windows dan Linux** (tanpa *dead button*).
- **Isolasi Struktur:** Varian layout baru menggunakan tema netral `minimalism_dark` agar fokus evaluasi tetap pada hierarki & proporsi.

## 2. Daftar Subfolder Varian
- [`battery_dynamic_island_minimalism_dark_layout_1_horizontal_split/RULES.md`](battery_dynamic_island_minimalism_dark_layout_1_horizontal_split/RULES.md)
- [`battery_dynamic_island_minimalism_dark_layout_2_bento_telemetry/RULES.md`](battery_dynamic_island_minimalism_dark_layout_2_bento_telemetry/RULES.md)
- [`battery_dynamic_island_minimalism_dark_layout_3_linear_bar/RULES.md`](battery_dynamic_island_minimalism_dark_layout_3_linear_bar/RULES.md)
- [`battery_dynamic_island_minimalism_dark_layout_4_header_nav_stack/RULES.md`](battery_dynamic_island_minimalism_dark_layout_4_header_nav_stack/RULES.md)
- [`battery_dynamic_island_minimalism_dark_layout_5_dual_ring_cells/RULES.md`](battery_dynamic_island_minimalism_dark_layout_5_dual_ring_cells/RULES.md)
