# Aturan Desain — `battery_dynamic_island`

Referensi visual untuk **Battery Dynamic Island** (compact notch & expanded page) (`src/battery.rs`, `src/ui/mod.rs`). Lihat juga aturan induk di [../RULES.md](../RULES.md).

## 1. Struktur Dua Status Wajib
Setiap `code.html` tema menggunakan kanvas `w-[540px]` berisi dua frame vertikal:
1. **Compact Battery Notch** (`w-[210px]`, top strip `3px`, dua inverted corner ears SVG `16x16px`):
   - Ikon baterai SVG vektor (`24x14px`) dengan isi proporsional terhadap persentase.
   - Persentase (`tabular-nums`, bold) + label `Battery` (`muted`).
2. **Expanded Battery Notch** (`w-[504px]`, top strip `3px`, corner ears SVG `16x16px`, `rounded-b-[24px]`):
   - **Top Bar:** jam monospace `tabular-nums` + tanggal di kiri, judul `BATTERY` uppercase (`tracking-[0.08em]`) di tengah, tombol ikon `settings` (`28x28px`) di kanan.
   - **Body 3 Kolom:** tombol navigasi `chevron_left` (`28x36px`) di kiri, ring/indikator persentase utama (`76x76px` SVG `stroke-dasharray`) + status (`Discharging`/`Charging`) + estimasi waktu (`43m left`) + tombol pill `Battery settings` di tengah, dan `chevron_right` di kanan.
   - **Pagination:** kapsul pill indikator 12 dot di bagian bawah dengan dot aktif kontras tinggi.

## 2. Daftar Subfolder
- **Tema langsung (16):** `battery_dynamic_island_anime`, `battery_dynamic_island_claymorphism`, `battery_dynamic_island_cozy`, `battery_dynamic_island_cyberpunk_2077`, `battery_dynamic_island_flat`, `battery_dynamic_island_glassmorphism`, `battery_dynamic_island_google_material_3`, `battery_dynamic_island_hyprland_caelestia`, `battery_dynamic_island_hyprland_end_4`, `battery_dynamic_island_hyprland_noctalia`, `battery_dynamic_island_macos_style`, `battery_dynamic_island_minimalism`, `battery_dynamic_island_minimalism_dark`, `battery_dynamic_island_neo_brutalism`, `battery_dynamic_island_neumorphism`, `battery_dynamic_island_windows_11_fluent`.
- **Varian layout (`battery_dynamic_island_layout_variant/`, 5):**
  1. `battery_dynamic_island_minimalism_dark_layout_1_horizontal_split`
  2. `battery_dynamic_island_minimalism_dark_layout_2_bento_telemetry` (menambahkan label power profile, mis. `Balanced`)
  3. `battery_dynamic_island_minimalism_dark_layout_3_linear_bar`
  4. `battery_dynamic_island_minimalism_dark_layout_4_header_nav_stack` (notch compact `220px`)
  5. `battery_dynamic_island_minimalism_dark_layout_5_dual_ring_cells`

## 3. Aturan Khusus
- **Konsistensi Geometri:** Pertahankan lebar kanvas `540px`, compact `210px` (atau `220px` bila perlu ruang ikon charging), dan expanded `504px` agar perbandingan antar tema/layout konsisten.
- **Angka & Telemetri:** Persentase, jam, dan estimasi waktu wajib `tabular-nums` agar lebar teks tidak bergeser saat angka berubah.
- **Status Baterai Jelas:** Warna dan bentuk ikon wajib tetap membedakan kondisi normal, low battery, dan charging pada tema monokrom maupun tema berwarna.
- **Aksesibilitas:** Tombol `Settings`, `Previous`, dan `Next` wajib memiliki `aria-label`.
- **Penamaan:** Gunakan `battery_dynamic_island_<tema>` untuk tema baru dan `battery_dynamic_island_minimalism_dark_layout_<N>_<deskripsi>` untuk varian struktur.
- **Fungsi Tombol (Windows & Linux):** Tombol `Settings`, `Previous`, `Next`, dan `Battery settings` wajib berfungsi sebagaimana fungsinya di Windows dan Linux.
