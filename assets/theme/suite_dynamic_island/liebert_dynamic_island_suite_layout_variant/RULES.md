# Aturan Desain Varian Layout — `liebert_dynamic_island_suite_layout_variant`

Daftar aturan untuk seluruh subfolder varian layout di dalam `suite_dynamic_island/liebert_dynamic_island_suite_layout_variant/`. Lihat aturan kategori di [RULES.md kategori](../RULES.md) dan aturan induk di [RULES.md induk](../../RULES.md).

## 1. Standar Wajib (Web → Dynamic Island Native)
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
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

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings Wajib:** **Expanded & Home / Theme & Fonts**
- **Field / Enum Config:** `config.island_layout_variant` *(enum baru untuk child layout 1–5)* & `THEME_PRESETS` (`cyberpunk_2077`)
- **Checklist Integrasi Rilis:**
  1. Daftarkan setiap subfolder varian di bawah ini sebagai opsi yang dapat dipilih di tab **Expanded & Home / Theme & Fonts** pada `src/ui/settings.rs`.
  2. Persist pilihan ke `config.toml` dengan fallback `Default` aman saat config lama dibaca.
  3. Pastikan perubahan langsung memengaruhi tampilan live di **Windows dan Linux** (dengan render nyata `SoftCanvas` / `src/ui/` sesuai `AGENTS.md §11` dan font default **`Poppins`**).
  4. Tambahkan badge `NEW` (`setting_row_new` / `setting_toggle_row_new`) hanya pada rilis saat varian baru masuk Settings, lalu matikan pada rilis berikutnya (`AGENTS.md §9`).
  5. Wajib tambahkan pemilih 5 child layout di tab **Expanded & Home** Settings (badge `NEW` sesuai `AGENTS.md §9`) dan pastikan tema penuh seperti `cyberpunk_2077` terdaftar di **Preset** tab **Theme & Fonts**.
