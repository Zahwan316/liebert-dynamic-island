# Aturan Desain — `notifications_center`

Referensi visual untuk halaman **Notifications Center / Inbox** pada Dynamic Island (`src/state.rs`, `src/ui/mod.rs`). Lihat juga aturan induk di [../RULES.md](../RULES.md).

## 1. Komponen Wajib dalam Mockup
Kanvas `w-[520px]`–`w-[560px]` dengan notch top-center (`w-[476px]`–`w-[504px]`, top strip `3px`, inverted corner ears SVG `16x16px`–`18x18px`, `rounded-b-[24px]`):
1. **Top Sensor Pill:** kapsul kamera/indikator kecil di tengah atas (`w-14 h-1.5`) dengan dot status.
2. **Header:**
   - Kiri: judul `Notifications` + jam & tanggal monospace `tabular-nums`.
   - Kanan: toggle `Popups On` (pill aktif dengan dot indikator), tombol `DND`, `Clear`, dan ikon `settings` (`28x28px`, `aria-label="Settings"`).
3. **Subheader Filter:** jumlah notifikasi (`2 recent`) di kiri + dropdown filter aplikasi (`All apps` + `expand_more`) di kanan.
4. **Notification Cards:** daftar vertikal (`gap-2`). Setiap kartu (`rounded-[12px]`, `p-2.5`) berisi ikon/avatar app `32x32px` (`shrink-0`), judul/pengirim (`truncate`), meta `<app> · <waktu>` (`shrink-0`), dan cuplikan isi (`truncate`, 1–2 baris).
5. **Bottom Page Indicator:** pill indikator halaman dengan dot aktif memanjang (`w-3.5 h-1.5`).

## 2. Daftar Subfolder
- **Tema langsung (16):** `notifications_center_anime`, `notifications_center_claymorphism`, `notifications_center_cozy`, `notifications_center_cyberpunk_2077`, `notifications_center_flat`, `notifications_center_glassmorphism`, `notifications_center_google_material_3`, `notifications_center_hyprland_caelestia`, `notifications_center_hyprland_end_4`, `notifications_center_hyprland_noctalia`, `notifications_center_macos_style`, `notifications_center_minimalism`, `notifications_center_minimalism_dark`, `notifications_center_neo_brutalism`, `notifications_center_neumorphism`, `notifications_center_windows_11_fluent`.
- **Varian layout (`notification_layout_variant/`, 5):**
  1. `notifications_center_minimalism_dark_layout_1_compact_header_split_meta` (header satu baris kompak & metadata terpisah)
  2. `notifications_center_minimalism_dark_layout_2_two_column_notification_grid` (grid notifikasi 2 kolom)
  3. `notifications_center_minimalism_dark_layout_3_left_control_rail_feed` (rel kontrol di kiri + feed notifikasi di kanan)
  4. `notifications_center_minimalism_dark_layout_4_grouped_app_stack_inline_actions` (tumpukan grup per aplikasi + aksi cepat inline)
  5. `notifications_center_minimalism_dark_layout_5_minimal_feed_bottom_action_bar` (feed minimal + action bar bawah di atas slider halaman)

## 3. Aturan Khusus
- **Privasi & Keamanan:** Mockup memakai pesan contoh fiktif; implementasi Rust tidak boleh menulis isi notifikasi persisten ke disk (sesuai `AGENTS.md`).
- **Teks Panjang:** Judul pengirim dan isi pesan wajib `truncate` di dalam flex item `min-w-0`; timestamp dan nama app wajib `shrink-0` agar tidak terjepit.
- **Hierarki Aksi:** Status aktif `Popups On` / `DND` harus dibedakan jelas secara kontras dari tombol sekunder (`Clear`, `Settings`).
- **Penamaan:** Gunakan `notifications_center_<tema>` untuk gaya tema baru dan `notifications_center_minimalism_dark_layout_<N>_<deskripsi>` di dalam `notification_layout_variant/`.
- **Fungsi Tombol (Windows & Linux):** Toggle `Popups On`, `DND`, `Clear`, `Settings`, filter aplikasi, klik/hapus kartu notifikasi, dan navigasi halaman wajib berfungsi penuh di Windows dan Linux.
