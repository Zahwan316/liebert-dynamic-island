# Aturan Desain — `toast_dynamic_island`

Referensi visual untuk **Toast Notification Notch** (status compact & expanded) (`src/state.rs`, `src/ui/mod.rs`). Lihat juga aturan induk di [../RULES.md](../RULES.md).

## 1. Struktur Dua Status Wajib
Setiap `code.html` menggunakan kanvas `w-[540px]` berisi dua frame vertikal dengan top strip `3px` dan inverted corner ears SVG `18x18px`:
1. **Compact Toast** (`w-[460px]`, `rounded-b-[24px]`):
   - Avatar/ikon aplikasi `40x40px` (`rounded-[14px]`, `shrink-0`) dengan dot status kecil di sudut kanan bawah.
   - Judul/pengirim (`truncate`) + pill nama app + satu baris isi pesan (`truncate`).
   - Timestamp ringkas (`now`, `shrink-0`) + tombol `Dismiss` bulat `28x28px` (`aria-label="Dismiss"`).
   - Progress bar timer auto-dismiss tipis (`h-[3px]`) di tepi bawah.
2. **Expanded Toast** (`w-[480px]`, `rounded-b-[26px]`):
   - Baris header: pill nama aplikasi + timestamp di kiri; tombol `Inbox` + ikon `settings` (`28x28px`, `aria-label="Settings"`) di kanan.
   - Kartu konten pesan (`rounded-[18px]`, `p-3`): avatar `44x44px`, judul (`truncate`), dan isi pesan penuh tanpa dipotong agresif.
   - Footer: progress bar timer auto-dismiss (`h-[3px]`, `flex-1`) + tombol utama `Dismiss` (`rounded-full`, kontras tinggi).

## 2. Daftar Subfolder
- **Tema langsung (16):** `toast_notch_anime`, `toast_notch_claymorphism`, `toast_notch_cozy`, `toast_notch_cyberpunk_2077`, `toast_notch_flat`, `toast_notch_glassmorphism`, `toast_notch_minimalism`, `toast_notch_minimalism_dark`, `toast_notch_neo_brutalism`, `toast_notch_neumorphism`, `toast_notch_variation_1_google_material_3`, `toast_notch_variation_2_windows_11_fluent`, `toast_notch_variation_3_hyprland_end_4`, `toast_notch_variation_4_hyprland_noctalia`, `toast_notch_variation_5_hyprland_caelestia`, `toast_notch_variation_6_macos_style`.
- **Varian layout (`toast_layout_variant/`, 5):**
  1. `toast_layout_1_top_progress_action_grid_minimalism_dark` (progress accent di tepi atas + grid aksi 2 kolom setara)
  2. `toast_layout_2_vertical_timer_side_actions_minimalism_dark` (bar timer vertikal kiri + kolom aksi vertikal kanan)
  3. `toast_layout_3_segmented_bar_two_tile_bento_minimalism_dark` (bar timer 4 segmen + bento 2 tile di dalam notch)
  4. `toast_layout_4_circular_timer_quote_block_minimalism_dark` (ring countdown melingkar di kanan + blok kutipan pesan)
  5. `toast_layout_5_squircle_badge_action_column_minimalism_dark` (badge squircle + kolom aksi bertumpuk dengan divider vertikal)

## 3. Aturan Khusus
- **Timer Auto-Dismiss Wajib Terlihat:** Baik compact maupun expanded wajib menampilkan indikator sisa waktu (bar horizontal, bar vertikal, segmen, atau ring melingkar) agar pengguna tahu kapan toast menutup otomatis.
- **Teks & Truncation:** Mode compact membatasi pesan ke satu baris (`truncate`, `min-w-0`); mode expanded memberi ruang membaca pesan penuh sebelum pengguna memilih `Dismiss` atau `Inbox`.
- **Aksi Utama Tunggal:** Tombol `Dismiss` wajib menjadi aksi paling kontras di footer/baris aksi; `Inbox` dan `Settings` bersifat sekunder.
- **Aksesibilitas:** Semua tombol ikon (`Dismiss`, `Settings`) wajib memiliki `aria-label`.
- **Penamaan:** Untuk gaya tema baru, gunakan `toast_notch_<nama_tema>`; untuk varian struktur baru di `toast_layout_variant/`, gunakan `toast_layout_<N>_<deskripsi>_minimalism_dark`.
- **Fungsi Tombol (Windows & Linux):** Tombol `Dismiss`, `Inbox`, `Settings`, dan aksi cepat toast wajib berfungsi sebagaimana fungsinya di Windows dan Linux.
