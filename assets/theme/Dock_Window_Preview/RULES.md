# Aturan Desain — `Dock_Window_Preview`

Referensi visual untuk **Bottom Dock** dan **Window Preview Popover** (`src/dock.rs`, `src/ui/dock.rs`). Lihat juga aturan induk di [../RULES.md](../RULES.md).

## 1. Komponen Wajib dalam Mockup
Setiap `code.html` tema standar menampilkan satu kanvas `1280px` berisi dua blok utama:
1. **Window Preview Popover** (`w-[260px]`, di atas ikon app aktif/hover):
   - Baris header: judul jendela (`truncate`) + 3 tombol kontrol (`minimize`, `crop_square`, `close`) masing-masing `20x20px` dengan `aria-label`.
   - Area thumbnail (`h-24`) dengan fallback ikon aplikasi + teks status (mis. `Click to Restore`) bila tidak ada frame preview.
2. **Bottom Dock Bar** (`w-full`, tinggi ringkas):
   - **Zona Kiri (App Icons):** ikon `44x44px` (`gap-2.5`) + titik indikator aktif `4px` di bawah ikon; ikon launcher (`apps`) dibedakan dengan kontras primer.
   - **Divider Vertikal** (`h-9 w-px`) pemisah zona.
   - **Inline Media Pill** (`w-[376px]`, **tanpa** dot indikator di bawahnya): thumbnail album `36x36px`, judul + artis (`truncate`), waktu `tabular-nums`, progress bar `h-1`, serta kontrol `skip_previous` / `pause` / `skip_next`.
   - **Zona Kanan (Utility):** ikon tray (`wifi`, `volume_up`), jam & tanggal rata kanan (`JetBrains Mono`, `tabular-nums`), divider `h-7`, dan tombol **Show Desktop** (`w-10 h-11`) dengan `aria-label` dan `title`.

## 2. Daftar Subfolder
- **Tema langsung (15):** `desktop_dock_window_preview_wide_1280px`, `dock_window_preview_anime`, `dock_window_preview_claymorphism`, `dock_window_preview_cozy`, `dock_window_preview_cyberpunk_2077`, `dock_window_preview_flat`, `dock_window_preview_glassmorphism`, `dock_window_preview_hyprland_caelestia`, `dock_window_preview_hyprland_end_4`, `dock_window_preview_macos_style`, `dock_window_preview_minimalism`, `dock_window_preview_minimalism_dark`, `dock_window_preview_neo_brutalism`, `dock_window_preview_neumorphism`, `dock_window_preview_windows_11_fluent`.
- **Varian layout (`dock_window_preview_layout_variant/`, 6):**
  1. `dock_variation_1_split_floating_islands_end_4` (`780px` — 3 pulau mengambang terpisah: app, media, tray/jam)
  2. `dock_variation_2_edge_to_edge_taskbar_windows_11` (`820px` — taskbar penuh: media kiri, app tengah, tray kanan)
  3. `dock_variation_3_two_row_stacked_dock_material_3` (`680px` — 2 tingkat: strip media+status atas, tonal app bar bawah)
  4. `dock_variation_4_horizontal_wide_dock_noctalia` (`1280px` — 3 modul lebar: media deck kiri, hero app stage tengah, telemetri kanan)
  5. `dock_variation_5_pure_icon_dock_utility_capsule_macos` (`760px` — dok ikon murni + thumbnail minimized di kiri, kapsul utilitas `64px` di kanan)
  6. `dock_variation_6_center_capsule_side_wings_caelestia` (`780px` — kapsul app tengah + dua sayap media/tray simetris)

## 3. Aturan Khusus & Tipografi
- **Font:** `Poppins` untuk UI, `JetBrains Mono` (`Spline Sans Mono` pada satu varian) untuk jam/durasi, `Material Symbols Outlined` untuk ikon mockup.
- **Aturan Popover:** Posisi Window Preview Popover wajib sejajar di atas ikon aplikasi target yang sedang aktif/di-hover, bukan mengambang acak.
- **Keterbacaan Media Pill:** Judul/artis wajib `truncate` dan waktu memakai `shrink-0 tabular-nums` agar layout tidak meluap saat judul lagu panjang.
- **Konsistensi Tema:** Bila menambah tema baru, sertakan pula padanan `google_material_3` dan `hyprland_noctalia` agar cakupan sejajar 16 tema.
- **Implementasi Native:** Thumbnail preview tidak boleh menahan bitmap besar saat popover tertutup agar tetap dalam anggaran RAM `< 10 MB`.
- **Fungsi Tombol (Windows & Linux):** Tombol `minimize`, `crop_square`, `close`, ikon app, kontrol media (`prev`/`play`/`next`), ikon tray, dan `Show Desktop` wajib berfungsi penuh di Windows dan Linux.
