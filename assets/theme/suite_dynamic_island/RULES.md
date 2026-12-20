# Aturan Desain & Style Tokens — `suite_dynamic_island`

Referensi visual **Suite Menyeluruh** Liebert Dynamic Island: 2 compact notches, 7 halaman expanded, dan pratinjau Settings (`src/ui/mod.rs`, `src/ui/settings.rs`). Lihat aturan induk & matriks 16 tema di [../RULES.md](../RULES.md).

## 1. Tipografi Default
- **Wajib Baca `code.html` Terlebih Dahulu:** Sebelum mengimplementasikan atau mengubah tema/varian di folder ini ke `SoftCanvas` / `src/ui/`, model **wajib membaca file `code.html`** di dalam subfolder yang relevan terlebih dahulu agar memahami gambaran nyata layout, hierarki, spacing, warna, border, depth, dan `box-shadow`.
- **Default Font UI:** **`Poppins`** (`400` / `600` / `700`) pada Dynamic Island native (`assets/fonts/Poppins-*.ttf`). Saat menerjemahkan tema mana pun dari suite ke `src/ui/`, normalkan font UI utama ke **`Poppins`**.
- **Angka Jam, CPU/RAM, Timer & Kalender:** Wajib `tabular-nums` (`JetBrains Mono` / `Spline Sans Mono` di web).

## 2. Token Gap, Padding, Border & Radius
| Elemen | Gap | Padding | Border & Radius | Ukuran Referensi |
|---|---|---|---|---|
| Kanvas Suite | `gap-5` (`20px`) | `pt-0 px-4 pb-4` | `rounded-[16px]`, top strip `3px` + corner ears `14×14px` | `w-[960px]`, grid 2 kolom |
| Compact Notches Row | `gap-3` (`12px`) / `gap-2.5` | `px-4 pt-2.5 pb-3.5` | `rounded-b-[18px]` | jam `220px`, telemetri `240px` |
| Expanded Pages (7 halaman) | `gap-2` (`8px`) bento, `gap-2.5` vertikal | `px-4 pt-2.5 pb-3.5` | `rounded-b-[22px]` (alt `12–20px` per tema) | `w-[420px]` |
| Kartu Bento Dalam | `gap-2` (`8px`) | `p-2.5` (`10px`) / `p-2` (`8px`) | `1px` (`2px` Neo Brutalism, `0` borderless), `rounded-[10px]`–`rounded-[12px]` | `grid-cols-12` |
| Pill & Kontrol Kompak | `gap-1.5` (`6px`) | `px-2.5 py-1` / `py-0.5` | `rounded-full` / `rounded-[6px]` | tombol ikon `24×24px` |
| Navigasi Bawah (`data-island-nav="true"`) | `gap-2` (`8px`), dots `gap-1.5` | `px-2.5 py-1` | `rounded-full`, `1px` | chevron `20×20px`, dot aktif `12×6px` |
| Liebert Settings Preview | `gap-2.5` (`10px`) | `p-4` (`16px`) | `1px`, `rounded-[16px]` | `w-[560px]` |

## 3. Warna, Depth & `box-shadow` (Web → Dynamic Island)
- **Token Warna Suite:** Mengikuti tepat 16 tema pada tabel matriks di [../RULES.md](../RULES.md). Seluruh 7 halaman (`HOME`, `SYSTEM`, `CONTROLS`, `TIMER`, `CALENDAR`, `TASKS`, `SCREENSHOT`), 2 compact notch, dan Settings wajib memakai satu set token konsisten.
- **Border Paling Sering:** `#27272A` / `#3F3F46` (Minimalism Dark), `#312B42` (Caelestia), `#2A2F3D` (end-4), `#24283B` (Noctalia), `#2E2E37` (macOS), `#E2D3C1` (Cozy), `#E4E4E7` (Minimalism), `#000000` `border-2` (Neo Brutalism), `border-0` (flat borderless).
- **Depth Stack:** L1 Notch/Settings Shell → L2 Bento Cards → L3 Pill/Chip/Toggle/Input → L4 Dropdown/Context Menu (`Order::Foreground`).
- **`box-shadow` Web → Native:**
  - Dark suites (macOS, Windows 11, M3, Hyprland): `0 20px 44px rgba(0,0,0,0.68)` → deep soft drop shadow.
  - Minimalism Dark: `0 14px 34px rgba(0,0,0,0.65)`.
  - Neo Brutalism: `3px 3px 0 #000000` / `2px 2px 0 #000000` / `6px 6px 0 #000000` hard offset hitam tanpa blur.
  - Neumorphism: `inset 3px 3px 6px #b8c2d1, inset -3px -3px 6px #ffffff` (inset well) & `8px 8px 16px #b8c2d1, -8px -8px 16px #ffffff` (shell).
  - Claymorphism: inner bevel + `0 4px 10px rgba(125,112,178,0.16)` / `8px 12px 24px rgba(125,112,178,0.25)`.
- **Penerapan di Dynamic Island:** `src/config.rs` menyimpan 16 tema (`ThemeCollection::Assets`, default `minimalism_dark`) + 49 tema lama (`ThemeCollection::Liebert`), serta menyinkronkan warna widget & dock otomatis (`Auto`). Saat menambah opsi Settings baru, patuhi konvensi badge `NEW` (`AGENTS.md` §9).

## 4. Aturan Interaksi & Daftar Subfolder
- **Fungsi Tombol (Windows & Linux):** Seluruh kontrol pada 7 halaman expanded, navigasi `chevron_left`/`chevron_right`, dan panel Settings wajib berfungsi sebagaimana fungsinya di Windows dan Linux.
- **Tema langsung (14):** `liebert_dynamic_island_suite_anime`, `liebert_dynamic_island_suite_claymorphism`, `liebert_dynamic_island_suite_cozy`, `liebert_dynamic_island_suite_flat`, `liebert_dynamic_island_suite_glassmorphism`, `liebert_dynamic_island_suite_google_material_3`, `liebert_dynamic_island_suite_hyprland_caelestia`, `liebert_dynamic_island_suite_hyprland_end_4`, `liebert_dynamic_island_suite_hyprland_noctalia`, `liebert_dynamic_island_suite_macos_style`, `liebert_dynamic_island_suite_minimalism`, `liebert_dynamic_island_suite_neo_brutalism`, `liebert_dynamic_island_suite_neumorphism`, `liebert_dynamic_island_suite_windows_11_fluent`.
- **Varian layout (`liebert_dynamic_island_suite_layout_variant/`, 6):**
  - `liebert_dynamic_island_suite_cyberpunk_2077` *(tema penuh yang sementara tersimpan di sini)*
  - `liebert_dynamic_island_suite_minimalism_dark_child_layout_1` .. `child_layout_5`
- **Paritas `SoftCanvas` / `src/ui/` (`AGENTS.md` §11):** `box-shadow`, border, depth (`L0–L4`), radius, gap, dan padding masing-masing gaya wajib dirender secara nyata di `SoftCanvas` / `src/ui/` (Windows & Linux) pada tiap rilis.

## Integrasi Wajib ke Settings (`src/ui/settings.rs`)
- **Tab Settings:** **Expanded & Home / Theme & Fonts**
- **Field / Enum Config:** `config.island_layout_variant` *(enum baru untuk child layout 1–5)* & `THEME_PRESETS` (`cyberpunk_2077`)
- **Aturan:** Setiap tema dan varian layout pada `suite_dynamic_island` wajib dapat dipilih langsung di Settings, disimpan ke `config.toml`, diterapkan live di **Windows & Linux**, serta diberi badge `NEW` (`AGENTS.md §9`) pada rilis saat opsi baru ditambahkan. Wajib tambahkan pemilih 5 child layout di tab **Expanded & Home** Settings (badge `NEW` sesuai `AGENTS.md §9`) dan pastikan tema penuh seperti `cyberpunk_2077` terdaftar di **Preset** tab **Theme & Fonts**.
