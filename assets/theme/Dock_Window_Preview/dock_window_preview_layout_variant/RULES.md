# Aturan Desain Varian Layout — `dock_window_preview_layout_variant`

Daftar aturan untuk seluruh subfolder varian layout di dalam `Dock_Window_Preview/dock_window_preview_layout_variant/`. Lihat aturan kategori di [RULES.md kategori](../RULES.md) dan aturan induk di [RULES.md induk](../../RULES.md).

## 1. Standar Wajib (Web → Dynamic Island Native)
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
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

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings Wajib:** **Dock**
- **Field / Enum Config:** `config.dock_layout_style` (`DockLayoutStyle` / `dock_layout_style_combo`)
- **Checklist Integrasi Rilis:**
  1. Daftarkan setiap subfolder varian di bawah ini sebagai opsi yang dapat dipilih di tab **Dock** pada `src/ui/settings.rs`.
  2. Persist pilihan ke `config.toml` dengan fallback `Default` aman saat config lama dibaca.
  3. Pastikan perubahan langsung memengaruhi tampilan live di **Windows dan Linux** (dengan render nyata `SoftCanvas` / `src/ui/` sesuai `AGENTS.md §11` dan font default **`Poppins`**).
  4. Tambahkan badge `NEW` (`setting_row_new` / `setting_toggle_row_new`) hanya pada rilis saat varian baru masuk Settings, lalu matikan pada rilis berikutnya (`AGENTS.md §9`).
  5. Selaraskan keenam varian layout dengan dropdown **Dock** di Settings (persist `config.toml`, live Windows & Linux).
