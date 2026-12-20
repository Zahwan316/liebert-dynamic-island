# Aturan Desain — `suite_dynamic_island`

Referensi visual **Suite Menyeluruh** Liebert Dynamic Island yang menyatukan notch ringkas, seluruh halaman expanded, dan pratinjau tema Settings dalam satu kanvas (`src/ui/mod.rs`, `src/ui/settings.rs`). Lihat juga aturan induk di [../RULES.md](../RULES.md).

## 1. Struktur Tiga Bagian Wajib
Setiap `code.html` menggunakan kanvas lebar `w-[960px]` dengan inverted corner ears SVG `14x14px` dan urutan tiga blok:
1. **Compact Notches Row (`grid-cols-2`, 2 notch):**
   - Notch jam/brand (`w-[220px]`): logo `LI` + equalizer mini + jam monospace `tabular-nums`.
   - Notch telemetri (`w-[240px]`): dot status + `CPU %` + `RAM %`.
2. **Expanded Dynamic Island Pages Grid (`grid-cols-2`, kartu `w-[420px]`):**
   Wajib mencakup seluruh 7 halaman inti dengan header `tracking-[0.08em]` uppercase dan navigasi bawah `data-island-nav="true"` (tombol `chevron_left` / `chevron_right` + indikator dot):
   - `HOME` (bento jam, kartu musik aktif, kalender, ringkasan Alerts / Tasks / Focus / System)
   - `SYSTEM`
   - `CONTROLS`
   - `TIMER`
   - `CALENDAR`
   - `TASKS`
   - `SCREENSHOT` (notch screenshot)
3. **Liebert Settings — Theme & Fonts (`w-[560px]`):**
   Pratinjau panel pengaturan tema dan font yang merepresentasikan token warna, radius, dan tipografi tema aktif.

## 2. Daftar Subfolder
- **Tema langsung (14):** `liebert_dynamic_island_suite_anime`, `liebert_dynamic_island_suite_claymorphism`, `liebert_dynamic_island_suite_cozy`, `liebert_dynamic_island_suite_flat`, `liebert_dynamic_island_suite_glassmorphism`, `liebert_dynamic_island_suite_google_material_3`, `liebert_dynamic_island_suite_hyprland_caelestia`, `liebert_dynamic_island_suite_hyprland_end_4`, `liebert_dynamic_island_suite_hyprland_noctalia`, `liebert_dynamic_island_suite_macos_style`, `liebert_dynamic_island_suite_minimalism`, `liebert_dynamic_island_suite_neo_brutalism`, `liebert_dynamic_island_suite_neumorphism`, `liebert_dynamic_island_suite_windows_11_fluent`.
- **Varian layout (`liebert_dynamic_island_suite_layout_variant/`, 6):**
  - `liebert_dynamic_island_suite_cyberpunk_2077` *(catatan: tema penuh yang sementara tersimpan di subfolder layout variant)*
  - `liebert_dynamic_island_suite_minimalism_dark_child_layout_1`
  - `liebert_dynamic_island_suite_minimalism_dark_child_layout_2`
  - `liebert_dynamic_island_suite_minimalism_dark_child_layout_3`
  - `liebert_dynamic_island_suite_minimalism_dark_child_layout_4`
  - `liebert_dynamic_island_suite_minimalism_dark_child_layout_5`

## 3. Aturan Khusus
- **Konsistensi Lintas Halaman:** Seluruh 7 halaman expanded, 2 compact notch, dan blok Settings dalam satu `code.html` wajib memakai sistem token yang identik (warna, radius kartu, border, dan font).
- **Navigasi Seragam:** Pertahankan atribut `data-island-nav="true"` pada baris navigasi bawah tiap halaman expanded agar urutan dan posisi dot halaman konsisten.
- **Konvensi Settings (`AGENTS.md` §9):** Saat menerjemahkan opsi baru dari mockup Settings ke `src/ui/settings.rs`, tambahkan badge `NEW` hanya untuk opsi yang baru rilis pada versi aktif, dan bersihkan badge versi sebelumnya saat naik versi.
- **Catatan Kelengkapan:** Folder tema langsung `minimalism_dark` belum tersedia (hanya 5 `child_layout` di `liebert_dynamic_island_suite_layout_variant/`), dan `cyberpunk_2077` belum dipindahkan ke level root kategori.
- **Fungsi Tombol (Windows & Linux):** Seluruh kontrol pada 7 halaman expanded (`HOME`, `SYSTEM`, `CONTROLS`, `TIMER`, `CALENDAR`, `TASKS`, `SCREENSHOT`), navigasi `chevron_left`/`chevron_right`, dan panel Settings wajib berfungsi sebagaimana fungsinya di Windows dan Linux.
