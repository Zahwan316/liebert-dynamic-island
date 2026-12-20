# Aturan Desain — `application_launcher`

Referensi visual untuk panel **Application Launcher** (`src/dock.rs`, `src/ui/dock.rs`). Lihat juga aturan induk di [../RULES.md](../RULES.md).

## 1. Komponen Wajib dalam Mockup
Kanvas default `w-[540px]` (varian layout `500px`–`580px`) dengan struktur hierarki:
1. **Header:** judul `Applications` + kontrol tampilan/urut (`Grid`, `List`, `A - Z`) berbentuk pill kompak.
2. **Search Input:** ikon `search`, placeholder pencarian (`applications, commands, or categories...`), `truncate`.
3. **Filter Kategori:** deret pill `flex-wrap` (`All`, `Web`, `Dev`, `Media`, `Games`, `Sys`); item aktif kontras penuh (`#FAFAFA` / `#09090B` pada `minimalism_dark`).
4. **Area Daftar Aplikasi:** grid 2 kolom (atau variasi sesuai layout variant). Setiap kartu berisi avatar/ikon squircle `32x32px` (`rounded-[12px]`), nama aplikasi (`truncate`), dan aksi `Open` (`shrink-0`).
5. **Footer Akun:** avatar user `32x32px` bulat, nama akun + metadata jumlah aplikasi, serta tombol `Power` bulat `32x32px` dengan `aria-label="Power"`.

## 2. Daftar Subfolder
- **Tema langsung (16):** `app_launcher_minimalism_dark`, `application_launcher_google_material`, `application_launcher_hyprland_caelestia`, `application_launcher_hyprland_end_4`, `application_launcher_hyprland_noctalia`, `application_launcher_macos_style`, `application_launcher_windows_11_fluent`, `applications_launcher_anime`, `applications_launcher_claymorphism`, `applications_launcher_cozy`, `applications_launcher_cyberpunk_2077`, `applications_launcher_flat`, `applications_launcher_glassmorphism`, `applications_launcher_minimalism`, `applications_launcher_neo_brutalism`, `applications_launcher_neumorphism`.
- **Varian layout (`application_launcher_layout_variant/`, 5):**
  1. `launcher_layout_1_pinned_grid_all_apps_list_minimalism_dark` (`540px` — Pinned grid 4 kolom + daftar semua aplikasi + footer)
  2. `launcher_layout_2_two_pane_split_minimalism_dark` (`580px` — sidebar kategori/akun `176px` di kiri + pencarian & daftar utama di kanan)
  3. `launcher_layout_3_bento_command_palette_minimalism_dark` (`540px` — baris ringkasan bento + pill kategori + grid tile 3 kolom)
  4. `launcher_layout_4_spotlight_command_list_minimalism_dark` (`500px` — pill pencarian spotlight + daftar satu kolom dengan baris aktif tersorot + status strip)
  5. `launcher_layout_5_launchpad_squircle_grid_minimalism_dark` (`560px` — header + spotlight search + grid squircle 4 kolom)

## 3. Aturan Khusus & Penamaan
- **Font:** Sans UI sesuai tema (`Inter`, `Plus Jakarta Sans`, `Space Grotesk`, atau font khas tema), `JetBrains Mono` untuk metadata angka, `Material Symbols Outlined` untuk ikon mockup.
- **Anti-Overflow:** Nama aplikasi yang panjang wajib `truncate` di dalam container `min-w-0` agar tombol `Open` tidak terpotong atau terdorong keluar kartu.
- **Pencarian Fokus Utama:** Kolom pencarian harus tetap berada di bagian atas (tanpa perlu scroll) pada setiap varian layout.
- **Catatan Penamaan:** Folder lama memakai prefiks campuran (`app_launcher_*`, `application_launcher_*`, `applications_launcher_*`). Untuk subfolder baru, gunakan pola `application_launcher_<nama_tema>`.
- **Fungsi Tombol (Windows & Linux):** Kontrol tampilan (`Grid`/`List`/`A - Z`), search input, filter kategori, tombol `Open`, context menu aplikasi, dan tombol `Power` wajib berfungsi penuh di Windows dan Linux.
