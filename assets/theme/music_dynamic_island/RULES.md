# Aturan Desain — `music_dynamic_island`

Referensi visual untuk **Music & Live Lyrics Dynamic Island** (`src/lyrics.rs`, `src/ui/mod.rs`). Lihat juga aturan induk di [../RULES.md](../RULES.md).

## 1. Struktur Dua Status Wajib
Setiap `code.html` memakai kanvas `w-[600px]` berisi dua frame:
1. **Compact Live-Lyric Notch** (`w-[440px]`, top strip `3px`, inverted corner ears SVG `16x16px`, `rounded-b-[20px]`):
   - Artwork thumbnail `32x32px` (`rounded-[12px]`, `shrink-0`).
   - Dua baris lirik (`truncate`, `min-w-0`): baris aktif di atas (highlight kata saat ini vs kata berikutnya) + baris terjemahan/subjudul di bawah (`opacity-70`).
   - Equalizer 4 bar vertikal (`w-[2.5px]`, `shrink-0`) di sisi kanan.
2. **Expanded Music & Lyrics Notch** (`w-[540px]`, top strip `3px`, inverted corner ears SVG `16x16px`, `rounded-b-[24px]`):
   - **Header:** jam & tanggal `tabular-nums` di kiri, label `MUSIC` uppercase (`tracking-[0.08em]`) di tengah, tombol `Music settings` (`28x28px`) di kanan.
   - **Main Body:** tombol navigasi panel `chevron_left` / `chevron_right` + dua kolom:
     - **Left Player Column (`w-[190px]`, `shrink-0`):** cover album `116x116px` (`rounded-[12px]`), judul & artis, progress bar dengan knob & waktu `tabular-nums`, tombol playback (`shuffle`, `skip_previous`, `pause`/`play`, `skip_next`, `repeat`), dan kontrol volume (`-` / bar `Vol 60%` / `+`).
     - **Right Lyrics Column (`flex-1`, `min-w-0`):** daftar lirik tersinkronisasi dengan baris aktif paling jelas dan baris sekitar lebih redup.
   - **Bottom Page Indicator:** indikator navigasi halaman Dynamic Island di bagian bawah.

## 2. Daftar Subfolder
- **Tema langsung (16):** `music_dynamic_island_anime`, `music_dynamic_island_claymorphism`, `music_dynamic_island_cozy`, `music_dynamic_island_cyberpunk_2077`, `music_dynamic_island_flat`, `music_dynamic_island_glassmorphism`, `music_dynamic_island_google_material_3`, `music_dynamic_island_hyprland_caelestia`, `music_dynamic_island_hyprland_end_4`, `music_dynamic_island_hyprland_noctalia`, `music_dynamic_island_macos_style`, `music_dynamic_island_minimalism`, `music_dynamic_island_minimalism_dark`, `music_dynamic_island_neo_brutalism`, `music_dynamic_island_neumorphism`, `music_dynamic_island_windows_11_fluent`.
- **Varian layout:** *Belum ada* folder `music_dynamic_island_layout_variant/`. Jika nanti ditambahkan, gunakan tema `minimalism_dark` di dalamnya sesuai aturan induk.

## 3. Aturan Khusus
- **Proporsi Tetap:** Pertahankan `w-[190px]` untuk kolom player kiri dan `116x116px` untuk artwork agar kolom lirik kanan mendapat ruang baca yang stabil.
- **Anti-Overflow Lirik & Metadata:** Gunakan `min-w-0` + `truncate` pada compact notch agar lirik panjang tidak menggeser equalizer 4 bar keluar batas notch.
- **Kontras Lirik Tersinkronisasi:** Kata/baris aktif wajib terbaca jelas terhadap latar kartu; terjemahan dan baris non-aktif memakai opacity/tone sekunder yang tetap memenuhi keterbacaan.
- **Tipografi Waktu:** Waktu mulai, durasi total, persentase volume, dan jam header wajib `tabular-nums` monospace (`JetBrains Mono` / `Spline Sans Mono`).
- **Aksesibilitas:** Seluruh tombol ikon (`Music settings`, `Previous panel`, `Shuffle`, `Previous`, `Pause`, `Next`, `Repeat`) wajib menyertakan `aria-label`.
- **Implementasi Native:** Cache cover artwork di Rust harus dibatasi ukurannya dan dilepas saat lagu berganti agar penggunaan RAM tetap rendah (`< 10 MB`).
- **Fungsi Tombol (Windows & Linux):** Seluruh tombol (`Music settings`, navigasi panel, `shuffle`, `skip_previous`, `play/pause`, `skip_next`, `repeat`, volume `-`/`+`) wajib berfungsi penuh di Windows dan Linux.
