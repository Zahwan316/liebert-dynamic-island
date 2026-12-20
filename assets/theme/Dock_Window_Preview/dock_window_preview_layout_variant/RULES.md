# Aturan Desain Varian Layout — `dock_window_preview_layout_variant`

Daftar aturan untuk seluruh subfolder varian layout di dalam `Dock_Window_Preview/dock_window_preview_layout_variant/`. Lihat aturan kategori di [RULES.md kategori](../RULES.md) dan aturan induk di [RULES.md induk](../../RULES.md).

## 1. Standar Wajib (Web → Dynamic Island Native)
- **Default Font:** **`Poppins`** (`assets/fonts/Poppins-{Regular,SemiBold,Bold}.ttf`); angka/jam/timer wajib `tabular-nums`.
- **Render Nyata `SoftCanvas` / `src/ui/`:** Setiap rilis yang memakai varian di folder ini wajib merender `gap`, `padding`, `border`, `radius`, `depth` (`L0–L4`), dan `box-shadow` khusus gayanya secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux).
- **Semua Tombol Wajib Berfungsi:** Seluruh kontrol, navigasi, toggle, dan aksi pada setiap varian wajib berfungsi penuh di **Windows dan Linux** (tanpa *dead button*).
- **Isolasi Struktur:** Varian layout baru menggunakan tema netral `minimalism_dark` agar fokus evaluasi tetap pada hierarki & proporsi.

## 2. Daftar Subfolder Varian
- [`dock_variation_1_split_floating_islands_end_4/RULES.md`](dock_variation_1_split_floating_islands_end_4/RULES.md)
- [`dock_variation_2_edge_to_edge_taskbar_windows_11/RULES.md`](dock_variation_2_edge_to_edge_taskbar_windows_11/RULES.md)
- [`dock_variation_3_two_row_stacked_dock_material_3/RULES.md`](dock_variation_3_two_row_stacked_dock_material_3/RULES.md)
- [`dock_variation_4_horizontal_wide_dock_noctalia/RULES.md`](dock_variation_4_horizontal_wide_dock_noctalia/RULES.md)
- [`dock_variation_5_pure_icon_dock_utility_capsule_macos/RULES.md`](dock_variation_5_pure_icon_dock_utility_capsule_macos/RULES.md)
- [`dock_variation_6_center_capsule_side_wings_caelestia/RULES.md`](dock_variation_6_center_capsule_side_wings_caelestia/RULES.md)
