# Aturan Desain Varian Layout — `toast_layout_variant`

Daftar aturan untuk seluruh subfolder varian layout di dalam `toast_dynamic_island/toast_layout_variant/`. Lihat aturan kategori di [RULES.md kategori](../RULES.md) dan aturan induk di [RULES.md induk](../../RULES.md).

## 1. Standar Wajib (Web → Dynamic Island Native)
- **Default Font:** **`Poppins`** (`assets/fonts/Poppins-{Regular,SemiBold,Bold}.ttf`); angka/jam/timer wajib `tabular-nums`.
- **Render Nyata `SoftCanvas` / `src/ui/`:** Setiap rilis yang memakai varian di folder ini wajib merender `gap`, `padding`, `border`, `radius`, `depth` (`L0–L4`), dan `box-shadow` khusus gayanya secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux).
- **Semua Tombol Wajib Berfungsi:** Seluruh kontrol, navigasi, toggle, dan aksi pada setiap varian wajib berfungsi penuh di **Windows dan Linux** (tanpa *dead button*).
- **Isolasi Struktur:** Varian layout baru menggunakan tema netral `minimalism_dark` agar fokus evaluasi tetap pada hierarki & proporsi.

## 2. Daftar Subfolder Varian
- [`toast_layout_1_top_progress_action_grid_minimalism_dark/RULES.md`](toast_layout_1_top_progress_action_grid_minimalism_dark/RULES.md)
- [`toast_layout_2_vertical_timer_side_actions_minimalism_dark/RULES.md`](toast_layout_2_vertical_timer_side_actions_minimalism_dark/RULES.md)
- [`toast_layout_3_segmented_bar_two_tile_bento_minimalism_dark/RULES.md`](toast_layout_3_segmented_bar_two_tile_bento_minimalism_dark/RULES.md)
- [`toast_layout_4_circular_timer_quote_block_minimalism_dark/RULES.md`](toast_layout_4_circular_timer_quote_block_minimalism_dark/RULES.md)
- [`toast_layout_5_squircle_badge_action_column_minimalism_dark/RULES.md`](toast_layout_5_squircle_badge_action_column_minimalism_dark/RULES.md)
