# Aturan Desain Varian Layout — `application_launcher_layout_variant`

Daftar aturan untuk seluruh subfolder varian layout di dalam `application_launcher/application_launcher_layout_variant/`. Lihat aturan kategori di [RULES.md kategori](../RULES.md) dan aturan induk di [RULES.md induk](../../RULES.md).

## 1. Standar Wajib (Web → Dynamic Island Native)
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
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

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings Wajib:** **Dock**
- **Field / Enum Config:** `config.dock_all_apps_layout` (`DockAllAppsLayout`)
- **Checklist Integrasi Rilis:**
  1. Daftarkan setiap subfolder varian di bawah ini sebagai opsi yang dapat dipilih di tab **Dock** pada `src/ui/settings.rs`.
  2. Persist pilihan ke `config.toml` dengan fallback `Default` aman saat config lama dibaca.
  3. Pastikan perubahan langsung memengaruhi tampilan live di **Windows dan Linux** (dengan render nyata `SoftCanvas` / `src/ui/` sesuai `AGENTS.md §11` dan font default **`Poppins`**).
  4. Tambahkan badge `NEW` (`setting_row_new` / `setting_toggle_row_new`) hanya pada rilis saat varian baru masuk Settings, lalu matikan pada rilis berikutnya (`AGENTS.md §9`).
  5. Pastikan seluruh 5 varian launcher (termasuk varian ke-5) tersedia sebagai opsi di tab **Dock** pada Settings (badge `NEW` saat ditambahkan).
