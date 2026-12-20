# Aturan Desain Varian Layout — `application_launcher_layout_variant`

Daftar aturan untuk seluruh subfolder varian layout di dalam `application_launcher/application_launcher_layout_variant/`. Lihat aturan kategori di [RULES.md kategori](../RULES.md) dan aturan induk di [RULES.md induk](../../RULES.md).

## 1. Standar Wajib (Web → Dynamic Island Native)
- **Default Font:** **`Poppins`** (`assets/fonts/Poppins-{Regular,SemiBold,Bold}.ttf`); angka/jam/timer wajib `tabular-nums`.
- **Render Nyata `SoftCanvas` / `src/ui/`:** Setiap rilis yang memakai varian di folder ini wajib merender `gap`, `padding`, `border`, `radius`, `depth` (`L0–L4`), dan `box-shadow` khusus gayanya secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux).
- **Semua Tombol Wajib Berfungsi:** Seluruh kontrol, navigasi, toggle, dan aksi pada setiap varian wajib berfungsi penuh di **Windows dan Linux** (tanpa *dead button*).
- **Isolasi Struktur:** Varian layout baru menggunakan tema netral `minimalism_dark` agar fokus evaluasi tetap pada hierarki & proporsi.

## 2. Daftar Subfolder Varian
- [`launcher_layout_1_pinned_grid_all_apps_list_minimalism_dark/RULES.md`](launcher_layout_1_pinned_grid_all_apps_list_minimalism_dark/RULES.md)
- [`launcher_layout_2_two_pane_split_minimalism_dark/RULES.md`](launcher_layout_2_two_pane_split_minimalism_dark/RULES.md)
- [`launcher_layout_3_bento_command_palette_minimalism_dark/RULES.md`](launcher_layout_3_bento_command_palette_minimalism_dark/RULES.md)
- [`launcher_layout_4_spotlight_command_list_minimalism_dark/RULES.md`](launcher_layout_4_spotlight_command_list_minimalism_dark/RULES.md)
- [`launcher_layout_5_launchpad_squircle_grid_minimalism_dark/RULES.md`](launcher_layout_5_launchpad_squircle_grid_minimalism_dark/RULES.md)
