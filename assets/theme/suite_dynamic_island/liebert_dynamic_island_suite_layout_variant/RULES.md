# Aturan Desain Varian Layout — `liebert_dynamic_island_suite_layout_variant`

Daftar aturan untuk seluruh subfolder varian layout di dalam `suite_dynamic_island/liebert_dynamic_island_suite_layout_variant/`. Lihat aturan kategori di [RULES.md kategori](../RULES.md) dan aturan induk di [RULES.md induk](../../RULES.md).

## 1. Standar Wajib (Web → Dynamic Island Native)
- **Default Font:** **`Poppins`** (`assets/fonts/Poppins-{Regular,SemiBold,Bold}.ttf`); angka/jam/timer wajib `tabular-nums`.
- **Render Nyata `SoftCanvas` / `src/ui/`:** Setiap rilis yang memakai varian di folder ini wajib merender `gap`, `padding`, `border`, `radius`, `depth` (`L0–L4`), dan `box-shadow` khusus gayanya secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux).
- **Semua Tombol Wajib Berfungsi:** Seluruh kontrol, navigasi, toggle, dan aksi pada setiap varian wajib berfungsi penuh di **Windows dan Linux** (tanpa *dead button*).
- **Isolasi Struktur:** Varian layout baru menggunakan tema netral `minimalism_dark` agar fokus evaluasi tetap pada hierarki & proporsi.

## 2. Daftar Subfolder Varian
- [`liebert_dynamic_island_suite_cyberpunk_2077/RULES.md`](liebert_dynamic_island_suite_cyberpunk_2077/RULES.md)
- [`liebert_dynamic_island_suite_minimalism_dark_child_layout_1/RULES.md`](liebert_dynamic_island_suite_minimalism_dark_child_layout_1/RULES.md)
- [`liebert_dynamic_island_suite_minimalism_dark_child_layout_2/RULES.md`](liebert_dynamic_island_suite_minimalism_dark_child_layout_2/RULES.md)
- [`liebert_dynamic_island_suite_minimalism_dark_child_layout_3/RULES.md`](liebert_dynamic_island_suite_minimalism_dark_child_layout_3/RULES.md)
- [`liebert_dynamic_island_suite_minimalism_dark_child_layout_4/RULES.md`](liebert_dynamic_island_suite_minimalism_dark_child_layout_4/RULES.md)
- [`liebert_dynamic_island_suite_minimalism_dark_child_layout_5/RULES.md`](liebert_dynamic_island_suite_minimalism_dark_child_layout_5/RULES.md)
