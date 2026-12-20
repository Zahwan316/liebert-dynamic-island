# Aturan Desain Varian Layout — `toast_layout_variant`

Daftar aturan untuk seluruh subfolder varian layout di dalam `toast_dynamic_island/toast_layout_variant/`. Lihat aturan kategori di [RULES.md kategori](../RULES.md) dan aturan induk di [RULES.md induk](../../RULES.md).

## 1. Standar Wajib (Web → Dynamic Island Native)
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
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

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings Wajib:** **Notifications**
- **Field / Enum Config:** `config.toast_layout` *(enum baru perlu ditambahkan di `src/config.rs`)*
- **Checklist Integrasi Rilis:**
  1. Daftarkan setiap subfolder varian di bawah ini sebagai opsi yang dapat dipilih di tab **Notifications** pada `src/ui/settings.rs`.
  2. Persist pilihan ke `config.toml` dengan fallback `Default` aman saat config lama dibaca.
  3. Pastikan perubahan langsung memengaruhi tampilan live di **Windows dan Linux** (dengan render nyata `SoftCanvas` / `src/ui/` sesuai `AGENTS.md §11` dan font default **`Poppins`**).
  4. Tambahkan badge `NEW` (`setting_row_new` / `setting_toggle_row_new`) hanya pada rilis saat varian baru masuk Settings, lalu matikan pada rilis berikutnya (`AGENTS.md §9`).
  5. Wajib tambahkan pemilih layout Toast Notification berisi 5 varian ini di tab **Notifications** Settings (badge `NEW` sesuai `AGENTS.md §9`, berlaku live Windows & Linux).
