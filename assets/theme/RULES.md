# Theme Assets Rules (`assets/theme`)

Aturan induk untuk seluruh referensi desain HTML (`code.html`) di dalam `assets/theme/` pada proyek **Liebert Dynamic Island**.

## 1. Peran & Batasan
- Seluruh file `code.html` di folder ini adalah **mockup referensi visual** (bukan runtime UI). Aplikasi tetap dirender native dengan Rust + `eframe 0.37` (`egui`, `Renderer::Glow`) tanpa WebView/Electron.
- Mockup boleh memakai Tailwind CDN, Google Fonts, dan Material Symbols Outlined untuk pratinjau browser, tetapi **implementasi Rust tidak boleh** mengambil font/ikon dari jaringan atau menambah dependensi berat.
- Setiap translasi tema/layout ke `src/ui/` wajib mematuhi target performa di `AGENTS.md`: RAM `< 10 MB` (standing budget), CPU idle `< 0.5%`, animasi `>= 60 FPS`, dan event-driven repaint (`request_repaint_after`).

## 2. Struktur Folder
| Folder | Fokus UI | File Aturan | Tema Langsung | Subfolder `*_layout_variant/` |
|---|---|---|---:|---:|
| `Dock_Window_Preview/` | Bottom dock & window preview popover | [RULES.md](Dock_Window_Preview/RULES.md) | 15 | 6 (`dock_window_preview_layout_variant/`) |
| `application_launcher/` | Panel peluncur aplikasi | [RULES.md](application_launcher/RULES.md) | 16 | 5 (`application_launcher_layout_variant/`) |
| `battery_dynamic_island/` | Notch & halaman baterai | [RULES.md](battery_dynamic_island/RULES.md) | 16 | 5 (`battery_dynamic_island_layout_variant/`) |
| `music_dynamic_island/` | Live-lyric notch & player musik | [RULES.md](music_dynamic_island/RULES.md) | 16 | 0 |
| `notifications_center/` | Inbox & feed notifikasi | [RULES.md](notifications_center/RULES.md) | 16 | 5 (`notification_layout_variant/`) |
| `suite_dynamic_island/` | Suite notch ringkas + 7 halaman + preview settings | [RULES.md](suite_dynamic_island/RULES.md) | 14 | 6 (`liebert_dynamic_island_suite_layout_variant/`) |
| `toast_dynamic_island/` | Toast notifikasi compact & expanded | [RULES.md](toast_dynamic_island/RULES.md) | 16 | 5 (`toast_layout_variant/`) |

## 3. Matriks Tema Standar (16 Gaya)
Setiap kategori idealnya memiliki 16 gaya tema berikut:
1. `minimalism` (light)
2. `minimalism_dark` (referensi utama token gelap & basis mayoritas `layout_variant`)
3. `flat`
4. `glassmorphism`
5. `claymorphism`
6. `neo_brutalism`
7. `neumorphism`
8. `cozy`
9. `anime`
10. `cyberpunk_2077`
11. `macos_style`
12. `windows_11_fluent`
13. `google_material_3`
14. `hyprland_caelestia`
15. `hyprland_end_4`
16. `hyprland_noctalia`

## 4. Kontrak Token Dasar (`minimalism_dark`)
Gunakan palet ini sebagai acuan kontras dasar untuk seluruh varian `minimalism_dark` dan turunannya:
- **Canvas preview / outer frame:** `#09090B`
- **Surface utama (notch / panel):** `#141416`
- **Surface sekunder (input / track):** `#18181B`
- **Card / elevated container:** `#1E1E22`
- **Control fill / subtle surface:** `#27272A`
- **Border / hairline divider:** `#27272A` dan `#3F3F46`
- **Teks utama / aktif:** `#FAFAFA`
- **Teks sekunder:** `#A1A1AA` (muted minor: `#71717A`)

## 5. Aturan Umum Mockup & Kontribusi
- **Geometri Notch (Top-Center):** Notch yang menempel ke tepi atas layar wajib memakai top strip `3px`, sudut bawah membulat (`rounded-b-[18px]` s.d. `rounded-b-[26px]`), serta dua *inverted corner ears* SVG di kiri/kanan atas dengan warna fill sama persis dengan surface notch.
- **Satu File per Varian:** Setiap subfolder tema atau layout wajib berisi minimal satu file `code.html` mandiri (`<meta charset="UTF-8">`, `background: transparent` pada `body`, tanpa dependensi aset lokal rusak).
- **Tipografi Angka:** Jam, durasi, persentase, dan timer wajib menggunakan `tabular-nums` dan font monospace (`JetBrains Mono` / `Spline Sans Mono`).
- **Aksesibilitas & Kontras:** Tombol ikon wajib menyertakan `aria-label`. Pastikan rasio kontras teks utama vs surface tetap terbaca di semua tema (termasuk `glassmorphism`, `neumorphism`, dan `cyberpunk_2077`).
- **Semua Tombol Wajib Berfungsi (Windows & Linux):** Setiap tombol, ikon aksi, toggle, dropdown, slider, tab navigasi, dan chip pada overlay Dynamic Island, widget desktop, dock, launcher, notifications center, toast, context menu, dan jendela Settings wajib terhubung ke handler/aksi nyata yang berjalan sebagaimana fungsinya di **Windows dan Linux**. Tidak boleh ada tombol dekoratif (*dead button*) atau aksi yang diam-diam diabaikan di salah satu OS.
- **Penamaan Folder Baru:** Gunakan `snake_case` konsisten dengan pola `<kategori>_<tema>` untuk gaya tema dan `<kategori>_layout_<N>_<deskripsi>_minimalism_dark` untuk varian struktur.
- **Isolasi Layout Variant:** Varian layout baru wajib memakai tema netral (`minimalism_dark`) agar evaluasi difokuskan pada struktur/hierarki, bukan warna.
- **Catatan Anomali Saat Ini:**
  - `Dock_Window_Preview` belum punya folder tema langsung untuk `google_material_3` dan `hyprland_noctalia` (saat ini hanya muncul pada `dock_window_preview_layout_variant/`).
  - `music_dynamic_island` belum punya folder `*_layout_variant/`.
  - `suite_dynamic_island` belum punya folder tema langsung `minimalism_dark`, dan `liebert_dynamic_island_suite_cyberpunk_2077` saat ini berada di dalam `liebert_dynamic_island_suite_layout_variant/`.
  - `application_launcher` mencampur prefiks `app_launcher_*`, `application_launcher_*`, dan `applications_launcher_*`; jangan mengubah nama folder lama tanpa memperbarui referensi terkait.
