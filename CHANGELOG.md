# Changelog

All notable changes to **Liebert Dynamic Island** are documented in this file.
Versioning follows `X.Y.Z` with automatic carry-over at `10` (`Z >= 10` → `Y += 1, Z = 0`; `Y >= 10` → `X += 1, Y = 0`).

---

## [0.6.5] - 2026-12-21

### Added
- **Native Per-Theme Surface Parity (`box-shadow`, Border, Depth, Bevel, Glow & Radius) (`src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/dock.rs`):** Added `ThemeSurfaceStyle`, `Config::surface_style()`, `Config::style_radius_u8()`, `contrast_fg()`, `theme_border_spec()`, and `paint_styled_surface()` so every theme style from `assets/theme/RULES.md` (`Minimalism Dark`, `Minimalism`, `Flat`, `Glassmorphism`, `Claymorphism`, `Neo Brutalism`, `Neumorphism`, `Cozy`, `Anime`, `Cyberpunk 2077`, `macOS Style`, `Windows 11 Fluent`, `Google Material 3`, `Hyprland Caelestia/end-4/Noctalia`, and `Liebert`) renders authentic shadows, borders, inner bevels/sheens, dual shadows, ambient glows, or zero-shadow flat surfaces natively on `SoftCanvas` / `egui` (Windows & Linux) with default font **`Poppins`**.
- **Minimalism Dark Dock Layout (`DockLayoutStyle::MinimalDark`) (`src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`):** Added and set **`0. Minimalism Dark`** as the default Dock layout matching `assets/theme/Dock_Window_Preview/dock_window_preview_minimalism_dark/code.html` (rounded-`12px` bordered app tiles, inverted high-contrast launcher tile with round active dot, round `4px` running dots, inline bordered Media Pill without a dot underneath, tabular right-aligned clock/date, and rounded-square **Show Desktop** button).

### Changed
- **Minimalism Dark Application Launcher Default (`DockAllAppsLayout::MinimalBento`) (`src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`):** Set **`MinimalBento`** as default and aligned the All Applications drawer with `assets/theme/application_launcher/app_launcher_minimalism_dark/code.html` (`rounded-[16px]` theme-styled shell, bordered `rounded-[12px]` search well, bordered 2-column app cards, luminance-aware active chip contrast).
- **Settings `NEW` Badge Lifecycle (`src/ui/settings.rs`):** Removed `v0.6.4` `NEW` badges from `Preset` and `Lyric source` per `AGENTS.md §9` and added `NEW` badges to **`Layout structure`** (Dock) and **`All Apps modal layout`**.
- **Theme Rules & Documentation (`AGENTS.md`, `assets/theme/**/RULES.md`):** Added `RULES.md` across all 155 directories in `assets/theme/` specifying actual `gap`, `padding`, `border`, colors, `depth`, `box-shadow`, default font `Poppins`, mandatory `code.html` read-first rule, mandatory Settings wiring for layout variants, mandatory native `SoftCanvas` rendering parity (`AGENTS.md §11`), and functional buttons across Windows & Linux.

### Fixed
- **Dock App Right-Click Context Menu on Windows & Linux (`src/ui/dock.rs`):** Fixed missing/invisible/clipped right-click context menus on Dock apps by adding `context_menu` / `ctx_menu_anim` / `closing_context_menu` to `DockRuntimeState::needs_animation_tick()`, raising `popup_headroom` to `232 px` while open, guarding `bar_bg_resp.secondary_clicked()` and outside-click close with `opened_item_ctx_this_frame`, expanding icon hitboxes to capture slightly off-center/magnified clicks, setting `ctx_menu_anim = 1.0` on open for immediate visibility, and supporting vertical (`Left`/`Right`) Dock context menu positioning.

## [0.6.4] - 2026-12-20

### Added
- **16 Asset Themes + `Liebert` Legacy Collection (`src/config.rs`, `src/ui/settings.rs`, `assets/theme/*/RULES.md`):** Extracted all 16 theme palettes from `assets/theme/` (`Minimalism Dark`, `Minimalism`, `Flat`, `Glassmorphism`, `Claymorphism`, `Neo Brutalism`, `Neumorphism`, `Cozy`, `Anime`, `Cyberpunk 2077 (Asset)`, `macOS Style`, `Windows 11 Fluent`, `Google Material 3`, `Hyprland Caelestia`, `Hyprland end-4`, `Hyprland Noctalia`), set **`Minimalism Dark`** as the new default theme, grouped all 49 prior built-in presets under the **`Liebert`** collection (`ThemeCollection`), and automatically synchronized `widget_theme` and `dock_theme` (`Auto`) with every selected preset.
- **Better Lyrics, Unison, BiniLyrics (`lrc.red`) & QQMusic Lyric Sources with Auto-Fallback (`src/config.rs`, `src/lyrics.rs`, `src/daemon.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`):** Added `LyricSource` (`Auto`, `BetterLyrics`, `Unison`, `BiniLyrics`, `LrcLib`, `QQMusic`) with a pure-Rust TTML parser (word-level `<span begin="...">` timings & XML entity decoding), pure-Rust base64 decoder for QQMusic LRC, and automatic cross-source fallback on failure across Windows and Linux.
- **Theme Rules (`assets/theme/RULES.md`, `assets/theme/*/RULES.md`):** Added `RULES.md` to the `assets/theme/` root and all 7 UI categories including the standing rule that every button/control must function properly on Windows and Linux.

### Changed
- **Explosive Word-by-Word Pop Lyric Animation (`src/ui/desktop_clock.rs`):** Upgraded `WidgetLyricLayout::WordByWordPop` with an elastic `0.58x -> 1.44x -> 0.95x -> 1.08x` overshoot curve, vertical bounce kick, radiant glow & expanding shockwave border, micro-burst impact sparks, expanding kinetic underline flash, white-hot/ink impact color blend, subtle depth shadow, `16 ms` active frame scheduling, and `reduced_motion` support on Windows and Linux.
- **Settings `NEW` Badge Lifecycle (`src/ui/settings.rs`):** Cleared the `v0.6.3` `NEW` badge from `Dock color source` per `AGENTS.md §9` and added `NEW` badges to the grouped **`Preset`** selector and **`Lyric source`** selector.
- **Lyric Cache RAM Tightening (`src/lyrics.rs`):** Reduced `MAX_RAW_LYRICS_CACHE` and `MAX_ENRICHED_LYRICS_CACHE` from `8` to `6` and called `shrink_to_fit()` on TTML-parsed word vectors/text strings.

### Fixed
- **Responsive Widget & Dock Right-Click Context Menus (`src/ui/desktop_clock.rs`, `src/ui/dock.rs`):** Fixed clipping and overflow on right-click context menus across all desktop widgets (adaptive 2-column Bento vs 1-column stacked layout below `256 px`, proportional chip/button widths, `ScrollArea::vertical()`, theme-matched surface colors, luminance-aware chip text contrast, expanded `estimate_single_widget_size` room) and added viewport clamping + `ScrollArea::vertical()` + `Escape` handling to Dock and All Applications context menus on Windows and Linux.

## [0.6.3] - 2026-12-13

### Added
- **Dock Color Source (`src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`):** Added `Dock color source` (`NEW`) supporting **Settings**, **Desktop Wallpaper**, and **Media Player** accent/surface tinting on the Dock bar and popups via `derive_tinted_surface_rgb`.
- **Additional Minimalist All Applications Layouts & Complete Tooltips (`src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`):** Added `CompactGrid` and `MinimalBento` layouts to All Applications (alongside `GroupedGrid` and `GroupedList`), redesigned the All Applications launcher as a borderless macOS-style sheet with Spotlight search capsule, category filter pills, quick OS action shortcuts, unified 11-item Power Menu, and hover tooltips on every icon and control.
- **Modular Settings Sidebar & Category Cards (`src/ui/icons.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`):** Separated Settings into dedicated bordered sidebar groups (`ISLAND`, `MODULES`, `WORKSPACE`, `SYSTEM`) and granular tabs (`General`, `Theme & Fonts`, `Pill Mode`, `Expanded & Home`, `Notifications`, `Lyrics`, `Widgets`, `Dock`, `Discord`, `Tasks`, `Calendar`, `System Monitor`, `Battery`, `Updates`, `About`) with crisp bordered category cards.

### Changed
- **Minimalist Desktop Widgets & Bento Grid Right-Click Menu (`src/ui/desktop_clock.rs`):** Redesigned the right-click widget context menu as a borderless Bento Grid rendered in `Order::Foreground` with tooltips on every action, and refined Clock, Visualizer, Media/Lyric, Calendar, and Controls widgets with consistent spacing and tooltips.
- **Settings `NEW` Badge Lifecycle (`src/ui/settings.rs`):** Removed `v0.6.2` `NEW` badges per `AGENTS.md §9` so only the `v0.6.3` `Dock color source` control carries the `NEW` badge.

### Fixed
- **Widget Right-Click Settings Persistence Across Windows, Wayland & Settings (`src/ui/desktop_clock.rs`, `src/platform/windows_overlay.rs`, `src/platform/wayland_layer.rs`, `src/ui/settings.rs`):** Fixed right-click menu action persistence and live redraw (`Foreground` layer hit-testing, `DesktopClockCfgSig` completeness, immediate Windows HWND cadence on menu open, Wayland `send_config_to_daemon` + `needs_redraw` sync, and external `config.toml` mtime reload in `StandaloneSettingsApp`).
- **Wallpaper Color Detection on Windows & Linux Compositors (`src/ui/desktop_clock.rs`):** Fixed extensionless Windows `TranscodedWallpaper` decoding (`ImageReader::with_guessed_format`) and prioritized `awww`/`swww`/`hyprpaper`/`xfconf`/`fehbg`/KDE wallpaper queries over `gsettings` on non-GNOME desktops so Hyprland/Wayland wallpapers are detected accurately and visibly tint widget surfaces.

## [0.6.2] - 2026-12-13

### Added
- **Lyric Widget Alignment Options (`src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/settings.rs`):** Added 3 lyric text alignment options (`Left`, `Center`, `Right` via `WidgetTextAlign` / `Lyric text align` `NEW`), plus true `galley.rect` origin centering and non-overlapping dynamic spacing across all 5 Lyric widget layouts including `WordByWordPop`.
- **Dock All Applications Categories, Shortcuts & Complete Power Menu (`src/dock.rs`, `src/ui/dock.rs`):** Added category filter pills (`All`, `Web`, `Dev`, `Media`, `Sys`), quick launcher shortcuts, app counters, `Logout` power action, and a unified 11-item foreground Power Menu (`Shutdown`, `Restart`, `Sleep`, `Logout`, `Lock`, `Settings`, `Device Manager`, `Task Manager`, `File Explorer`, `Command Prompt`, `PowerShell`).
- **Dock Background Tray App Context Menu & OS Settings Actions (`src/dock.rs`, `src/ui/dock.rs`):** Right-clicking background tray apps inside Dock Tray (`^`) opens a context menu (`Open`, `Menu`, `Close`), and clicking the Wifi/Sounds settings gear opens native Windows (`ms-settings:*`) or Linux (`gnome-control-center` / `systemsettings` / `pavucontrol`) settings directly.
- **LIDI Motion & Physics Polish (`src/ui/mod.rs`, `src/ui/icons.rs`, `src/ui/desktop_clock.rs`):** Added floating spring-bounce widget right-click context menu anchored at cursor with full per-widget settings, Dual-Activity Pomodoro + Music split mini-pill, Volume/Brightness System OSD Morph pill + Idle scroll-wheel volume control, WebView Safe-Sync + top loading shimmer bar, blur-scale & staggered expanded transitions, album art Play/Pause spring scale (`0.88x` / `1.0x`), mascot alert micro-bounce, smooth marquee song titles, button press micro-scale, 130ms hover surface color lerp, and Play/Mute icon morphing.

### Changed
- **Settings `NEW` Badge Lifecycle & Widget Menu Overhaul (`AGENTS.md`, `src/ui/settings.rs`, `src/ui/desktop_clock.rs`, `src/ui/dock.rs`):** Enforced per-release `NEW` badge lifecycle rules (`AGENTS.md §9`) stripping prior `0.6.0`/`0.6.1` badges and keeping `NEW` solely on `0.6.2` options; redesigned Dock app tiles with minimalist dark-surface badges, made Dock Media Wing & Overview cleaner with stronger context menu hover contrast.

### Fixed
- **Lyric Widget Centering & Word Overlap (`src/ui/desktop_clock.rs`):** Fixed off-center left-shifted lyric rendering by positioning galleys relative to `galley.rect.center()`/`left()`/`right()` rather than assuming `rect.left() == 0`, preventing line collisions and widening cards.
- **Dock Overview Thumbnails, Minimized Previews, Auto-Hide & Fullscreen Detection (`src/dock.rs`, `src/ui/dock.rs`, `src/platform/linux.rs`, `src/platform/windows.rs`):** Retained per-window thumbnail caches across hover/minimize so previews stay visible even for minimized windows, fixed Overview `×` close hit-testing, restricted auto-hide pointer checks to real bar/popup/menu rects instead of the 256px canvas, locked All Apps footer Y coordinates when opening context/power popups, added `.svg` icon rasterization (`rsvg-convert`/`magick`) on Linux and `IsIconic` uncloaking on Windows, and strengthened fullscreen detection (`SHQueryUserNotificationState` on Windows; `swaymsg` + X11 screen-covering bounds on Linux).
- **Wallpaper Widget Color Extraction (`src/ui/desktop_clock.rs`, `Cargo.toml`):** Added `TranscodedWallpaper` + `.bmp` decoding on Windows and URL-decoded `file://` URIs plus `hyprpaper`, `swww`, `xfconf-query`, `fehbg`, KDE, and GNOME wallpaper lookup on Linux, ensuring Wallpaper color mode is not overridden by playing media accent colors.

## [0.6.1] - 2026-12-13

### Added
- **Lyric Widget Word-by-Word Pop Mode (`src/config.rs`, `src/ui/desktop_clock.rs`):** Added `WidgetLyricLayout::WordByWordPop` displaying lyrics word by word with a smooth pop-in scale curve, plus centered `LayoutJob` alignment and widened lyric widget cards so wrapped text never misaligns or clips.
- **Dock Calendar & Activities Popup (`src/ui/dock.rs`, `src/ui/mod.rs`):** Clicking the Date/Time on the Dock opens a floating monthly calendar and upcoming activities popup.
- **Unified Power & System Menu (`src/dock.rs`, `src/ui/dock.rs`):** Fixed the All Application footer Power button visibility and consolidated all actions into one Power button menu (`Shutdown`, `Restart`, `Sleep`, `Lock`, `Settings`, `Device Manager`, `Task Manager`, `File Explorer`, `Command Prompt`, `PowerShell`).
- **Live Background Tray Apps (`src/dock.rs`, `src/ui/dock.rs`):** Dock Tray (`^`) now lists running background tray apps (`StatusNotifierWatcher` on Linux, running tray apps on Windows) alongside quick toggles.
- **Widget Color Source & Right-Click Menu (`src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/settings.rs`):** Added `WidgetColorSource` (`Settings`, `Wallpaper`, `Media Player`) (`NEW`) and a right-click context menu on all desktop widgets (Add/Toggle Widget, Size `-`/`+`, Color Source, Lock/Unlock Position, Remove).
- **Global Tactile Button Feedback (`src/ui/fonts.rs`, `src/ui/dock.rs`):** Added shrink-on-press (`-1.5px` active expansion) globally across all egui buttons and bouncy spring press feedback on Dock app icons.

### Fixed
- **Dock Window Detection, Stable Order, Overview Close & Minimized Restore (`src/dock.rs`, `src/ui/dock.rs`):** Preserved first-seen Dock icon order so focusing an app never moves its icon; fixed `EnumWindows` cloaked/appwindow filtering on Windows and `_NET_WM_STATE_HIDDEN` unminimize on X11; fixed Dock Overview close (`×`) button hit-testing overlap; improved auto-hide edge hover responsiveness.
- **Show Desktop Button & Minimalist Borderless Media Player (`src/dock.rs`, `src/ui/dock.rs`):** Guaranteed Show Desktop button visibility on Linux/Windows and reliable `SendInput` Win+D / X11 `_NET_SHOWING_DESKTOP` toggling; removed the border around the Dock Media Player for a minimalist look.
- **Bluetooth Icon & Poppins Font Consistency (`src/ui/icons.rs`, `src/ui/fonts.rs`):** Fixed the missing half of the `IconKind::Bluetooth` vector rune and ensured `"Poppins"` resolves cleanly in `ClockCustomFont` with fallback fonts preventing `□□□` glyphs.

## [0.6.0] - 2026-12-13

### Added
- **Dock Redesign & Popups (`src/ui/dock.rs`, `src/dock.rs`):** Redesigned the Dock bar, Media Wing, All Application launcher, Tray, Wifi, and Sounds popups based on the `assets/Dock-*.png` references (`#040404` pill, `#141414` surface, `#242424` border, `#F2F2F2` / `#8A8A8A` WCAG-compliant text).
- **App Context Menu & Show Desktop (`src/ui/dock.rs`, `src/dock.rs`):** Added right-click context menu on Dock & All Applications items (`Open / Run`, `Run as Administrator`, `Focus Window`, `Pin / Unpin`, `Open File Location`, `Close Window`, `Force Close`), plus a dedicated **Show Desktop** button on the Dock.
- **Super / Windows Key Global Trigger (`src/dock.rs`, `src/platform/windows_overlay.rs`, `src/platform/wayland_layer.rs`, `src/ui/mod.rs`):** Tapping the Windows / Super key automatically reveals the Dock and opens All Application with the search bar focused and `Enter`-to-launch.
- **10 Additional Custom Dock Layouts (`src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`):** Expanded `DockLayoutStyle` from 10 to 20 distinct layouts (`IslandGroups`, `MediaFocus`, `TrayCluster`, `IconGarden`, `NotchRibbon`, `ActiveLedge`, `QuietCapsule`, `SignalRail`, `Workbench`, `CompactStack`) available on Windows and Linux.
- **LIDI Motion & Reduced Motion Mode (`src/config.rs`, `src/ui/mod.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`):** Added `reduced_motion` (`NEW`) for 120 ms cross-fade fallback, hover anticipation (`+4.5%` width / `+2px` height), spring-morphing Dock width & popups, album cover play/pause spring scale (`0.88x` / `1.0x`), smooth marquee text, and tactile press feedback.
- **Poppins Default Font & Installer Packaging (`assets/fonts/`, `src/ui/fonts.rs`, `installer/windows/installer.nsi`, `scripts/build-appimage.sh`, `scripts/build-linux-release.sh`, `packaging/aur/PKGBUILD`):** Bundled `Poppins-Regular.ttf`, `Poppins-SemiBold.ttf`, and `Poppins-Bold.ttf` as the default UI font and included them in Windows NSIS, Linux AppImage, Linux tarball, and AUR packages.

### Changed
- **Unified Dock Action Dispatch (`src/ui/dock.rs`, `src/platform/windows_overlay.rs`, `src/platform/wayland_layer.rs`, `src/ui/mod.rs`):** Extracted `apply_dock_ui_action` and `trigger_super_all_apps` so all three overlay backends handle Dock actions identically.

## [0.5.9] - 2026-12-06

### Added
- **15 Custom Lyric Line Transitions (`src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`):** Added `LyricLineTransition` with 15 transition animations (`SlideUp`, `SlideDown`, `SlideLeft`, `SlideRight`, `CrossFade`, `ZoomIn`, `ZoomOut`, `BlurPop`, `FlipVertical`, `ElasticDrop`, `CascadeWave`, `TypeReveal`, `CenterSplit`, `TiltRise`, `Instant`) selectable in Settings (`NEW`) for Windows and Linux.
- **Per-Widget Custom Background Colors (`src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/settings.rs`):** Added independent custom background color toggles & RGBA pickers for Clock, Visualizer, Calendar, Lyric, and Controls widgets (`NEW`).
- **Dock Context Menu Ease-In / Ease-Out Animation (`src/ui/dock.rs`):** Added smooth cubic ease-in/out fade + rise animations when opening or closing the dock and app right-click context menus.

### Changed
- **Unslop Craft Redesign (`src/ui/dock.rs`, `src/ui/desktop_clock.rs`, `src/ui/mod.rs`):** Refined Dock, Dock Media Wing, Visualizer, Controls, Clock, and Expanded Game Guide tab (`render_game_guide_tab`) with 4px-grid alignment, quiet hairline borders, vector icons replacing Unicode text symbols, and clean hierarchy.
- **Lyric Widget Wrapping & Multi-Style Romaji/Translation (`src/ui/desktop_clock.rs`):** Enabled Romaji, Translation, and Karaoke rendering across all 4 `WidgetLyricLayout` styles with `galley` text wrapping and expanded card dimensions so long lyrics never clip.

### Fixed
- **Missing Non-Latin & Symbol Glyphs (`src/platform/light.rs`, `src/ui/fonts.rs`, `src/ui/desktop_clock.rs`, `src/ui/dock.rs`):** Expanded `ensure_fallback_fonts_for_text` to cover Arabic, Cyrillic/Greek/Latin-Extended, Thai, Korean, CJK+Fullwidth, Emoji, and Symbols across `Proportional`, `Monospace`, `LyricsBold`, and `ClockCustomFont`, and wired it into Dock Overview, Media Wing, and Controls popups.
- **Dock Overview Live Window Previews (`src/dock.rs`):** Added Wayland Hyprland (`grim`) live window preview capture, root-translated X11 capture (`translate_coordinates` + `get_image`), and Windows `PrintWindow` all-zero fallback to `screen_dc` `StretchBlt`.
- **Hold-to-Drag Widget Threshold (`src/platform/windows_overlay.rs`, `src/platform/wayland_layer.rs`, `src/ui/desktop_clock.rs`):** Fixed immediate drag-on-click at the Windows Win32 (`layered_wnd_proc`) and Wayland (`WaylandState`) layers so widgets require a ~260ms hold before dragging engages.

## [0.5.8] - 2026-12-06

### Added
- **Dock Position (`Bottom`, `Left`, `Right`) & Edge Margin (`src/config.rs`, `src/ui/dock.rs`, `src/platform/{windows_overlay,wayland_layer}.rs`, `src/ui/settings.rs`):** Added `DockPosition` (`Bottom`, `Left`, `Right`) and `dock_edge_margin` slider (Y margin for Bottom, X margin for Left/Right) across Windows and Linux (`NEW`).
- **Per-Widget Background Toggles (`src/config.rs`, `src/ui/desktop_clock.rs`, `src/ui/settings.rs`):** Added independent background on/off toggles (`widget_visualizer_show_background`, `widget_calendar_show_background`, `widget_lyric_show_background`, `widget_controls_show_background`) for Windows and Linux (`NEW`).
- **Lyric Widget Translation, Romaji & Karaoke Sweep Animation (`src/ui/desktop_clock.rs`, `src/ui/mod.rs`):** Added romaji, translation, and synced karaoke sweep/highlight animation matching the Expanded Lyric tab (`active_karaoke`) with automatic non-Latin fallback font loading.
- **Custom Backdrop Card Color (`src/config.rs`, `src/ui/{mod,desktop_clock,dock,settings}.rs`):** Added `custom_card_bg_enabled` and `custom_card_bg_color` (color + opacity) in Settings (`NEW`) for Windows and Linux.

### Fixed
- **Dock Hover Overview Preview, Click Focus & Bouncy Dynamic Island Animation (`src/dock.rs`, `src/ui/dock.rs`):** Fixed Windows `GetDIBits` bitmap deselection before capture in `capture_windows_preview_rgba`, added X11 live window preview capture (`capture_linux_preview_rgba`), added `SwitchToThisWindow` for reliable Windows focus, kept overview alive while pointer is pressed so clicks reliably focus the running window, and added bouncy spring opening animation (`preview_spring`).
- **Dock Media Widget Non-Latin Fonts & Interactive Seek Bar (`src/ui/dock.rs`):** Loaded CJK/Thai/Emoji fallback fonts in `render_dock_media_wing`, synced `effective_position_ms()` in real time, and made the progress bar clickable/draggable to seek (`MediaCommand::SeekMs`).
- **Cross-OS App Icon Detection (`src/dock.rs`):** Added `ExtractIconExW` fallback on Windows and expanded Linux icon size discovery (`22x22`..`512x512`).

## [0.5.7] - 2026-12-06

### Added
- **macOS/iOS Control Center Widget & Interactive Popups (`src/ui/desktop_clock.rs`, `src/config.rs`, `src/ui/settings.rs`):** Redesigned Controls widget with a 2x2 circular connectivity cluster, capsule Volume/Display sliders, and interactive inline popups for Wi-Fi networks, Bluetooth devices, and Audio output routing.
- **end4-pC Inspired Clock, Calendar & Song-Synced Visualizer (`src/ui/desktop_clock.rs`, `src/ui/mod.rs`, `src/config.rs`, `src/ui/settings.rs`):** Added `AuroraWave` & `RingCover` visualizer layouts with smoothed `VisualizerEngineState` attack/release/peak-hold synced to interpolated `position_ms`, interactive `<` Today `>` Calendar month navigation, and customizable Clock subtitle text/font/color (`desktop_clock_custom_text`, `desktop_clock_custom_font`, `desktop_clock_custom_color`) (`NEW`).
- **Hold-to-Drag Widgets & Per-Widget Sizing (`src/ui/desktop_clock.rs`, `src/config.rs`, `src/ui/settings.rs`):** Added a `240 ms` hold-to-drag threshold with glowing accent border & `MOVE` badge so clicks never shift widgets accidentally, plus independent per-widget scale sliders (`widget_visualizer_scale`, `widget_calendar_scale`, `widget_lyric_scale`, `widget_controls_scale`) (`NEW`).
- **10 Structural Dock Layout Themes (`src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`):** Added `DockLayoutStyle` with 10 distinct layout structures (`MacOsFloating`, `Windows11Taskbar`, `SplitIsland`, `UbuntuEdge`, `MinimalCapsule`, `CommandDeck`, `NotchBay`, `BentoTiles`, `CyberRail`, `CompactShelf`) (`NEW`).
- **Dock Media Widget, Notification Pills & Windows-Style Context Menu (`src/ui/dock.rs`, `src/dock.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`):** Added toggleable Dock Media Wing (`dock_show_media`) with album cover, Prev/Play-Pause/Next controls & progress bar (`NEW`); per-app notification count pill badges; and right-click Dock Context Menu with Task Manager (`open_task_manager`), Dock Settings, All Apps, Media toggle & Auto-Hide, plus icons on all context menu items.
- **Floating Circular Mic & Camera Pill Indicators (`src/ui/mod.rs`, `src/config.rs`, `src/ui/settings.rs`):** Changed Pill Mode Mic/Camera indicators to separate zero-stroke floating circles with a `pill_show_privacy_indicators` toggle in Settings (`NEW`).

### Changed
- **Minimalist macOS Launchpad All-Apps Modal (`src/ui/dock.rs`, `src/ui/icons.rs`):** Restyled All Applications modal into a minimalist macOS Launchpad layout and replaced Sleep/Restart/Shutdown with crisp vector icons (including new IEC `IconKind::Power`).
- **Improved Lyric Widget & Fallback Fonts (`src/ui/desktop_clock.rs`, `src/ui/fonts.rs`):** Styled Lyric widget after the Lyric tab (album art, tinted backdrop, prev/active/next lines, tabular progress scrubber) and added `ensure_fallback_fonts_for_text` so CJK/Thai/Emoji lyrics never render tofu `□□□`.

### Fixed
- **Windows Dock Toggle White-Icons Bug (`src/platform/windows_overlay.rs`, `src/ui/dock.rs`):** Cleared `DockRuntimeState::icon_cache` whenever `DockLayeredWindow` destroys/recreates its `egui::Context` so toggling Dock off/on never leaves white placeholder quads.
- **Dock App Detection, Real Icons, Click Focus, Spring Physics & Bounds (`src/dock.rs`, `src/ui/dock.rs`, `src/platform/wayland_layer.rs`):** Improved Windows UWP/`DWMWA_CLOAKED` filtering, `AttachThreadInput` window focusing, `HICON` `GetObjectW` resizing & `WM_GETICON` fallback, Linux `.desktop` `Icon=` resolution & Sway support, responsive dock fitting & clipping, bottom dock indicator line, `hovered_anchor_x` preview anchoring, bouncy spring hover animations, and click-outside dismissal.
- **Strict Game-Only FPS Pill Gating (`src/sysmon.rs`):** Prevented non-game fullscreen apps (browsers, video players, editors) from triggering FPS pill mode on Windows and Linux.

## [0.5.6] - 2026-12-06

### Fixed
- **Windows Clippy CI Gate (`src/ui/dock.rs`):** Annotated `dock_active_input_rects` (used by Linux Wayland input masking) with `#[cfg_attr(not(target_os = "linux"), allow(dead_code))]` so Windows `-D warnings` passes cleanly.

## [0.5.5] - 2026-12-06

### Added
- **Notch Pill Dock Style & Configurable Auto-Hide Delay (`src/config.rs`, `src/ui/dock.rs`, `src/ui/settings.rs`):** Added `DockTheme::NotchPill` matching the Dynamic Island's matte obsidian pill silhouette, plus `dock_auto_hide_delay_ms` (`0–3000 ms`) slider in Dock Settings (`NEW`).
- **Auto-Hide Dock in Fullscreen (`src/ui/mod.rs`, `src/platform/{windows_overlay,wayland_layer}.rs`):** Automatically hides the Dock and All Apps popup whenever any fullscreen application is active on Windows and Linux.

### Fixed
- **Widget Position Preservation Across Settings Edits (`src/config.rs`, `src/ui/settings.rs`):** Added `Config::save_preserving_widget_positions` so changing any widget setting in the separate Settings process no longer overwrites dragged desktop widget coordinates.
- **Media Detection for Lyric & Visualizer Widgets (`src/ui/mod.rs`):** Wired `sync_shared_widget_media` directly into `PlatformEvent::MediaUpdated` / `LyricsLoaded` handling in `logic()` so Windows, Wayland, and X11 all detect live media playback immediately.
- **Hyprland Desktop Right-Click & Hot-Area Input Mask (`src/platform/wayland_layer.rs`, `src/ui/dock.rs`):** Applied `wl_surface.set_input_region` on `dock_bar` using `dock_active_input_rects` so transparent headroom above the dock passes clicks and hot-corner triggers through cleanly.
- **Dock Height Stability, Hover Overview Delay & Windows Thumbnails (`src/ui/dock.rs`, `src/dock.rs`, `Cargo.toml`):** Stabilized dock window height when revealed, added a `350 ms` hover-leave bridge delay before closing window overview previews, switched Windows window capture to `PrintWindow` (`PW_RENDERFULLCONTENT`) for hardware-accelerated apps, and virtualized/throttled All Apps icon loading (`256`-entry cache, `ui.is_rect_visible` culling, cached groups) for smooth 60 FPS scrolling.

## [0.5.4] - 2026-12-06

### Added
- **Modernize (Quickshell) Dock Theme, Auto-Hide, Tray & Custom Launcher (`src/ui/dock.rs`, `src/dock.rs`, `src/config.rs`, `src/ui/settings.rs`):** Added `DockTheme::Modernize` styled after the local `~/.config/quickshell` dock (`colLayer0` tonal matte capsule, pin toggle, active window dot groups), `dock_auto_hide` with smooth bottom-edge hover reveal, `dock_corner_radius` slider (`6–28px`), open system tray section on the dock (`dock_show_tray`), 5 custom All Apps button icons (`DockLauncherIcon`), `By Function` / `A - Z` All Apps grouping (`DockAllAppsGrouping`), Windows-style Account + Power footer, and 12 All Apps popup positions (`DockPopupPosition`).
- **Independent Per-Widget Dragging, Lyric Widget, Music-Synced Visualizer & Full Calendar (`src/ui/desktop_clock.rs`, `src/config.rs`, `src/platform/{windows_overlay,wayland_layer}.rs`, `src/ui/mod.rs`):** Separated each widget (`Clock`, `Visualizer`, `Calendar`, `Controls`, `Lyric`) into its own independent window/surface so dragging one widget moves only that widget; added the **Lyric** desktop widget (`KaraokeStage`, `DualLine`, `CompactLine`, `MinimalBar`), synced the **Visualizer** widget with live playing music state (`SharedWidgetMedia`), and added `widget_calendar_show_all_dates` for full 6x7 calendar grids.
- **Game Tab Grid & Default Off (`src/config.rs`, `src/ui/mod.rs`):** Set `show_game_guide` to `false` by default and replaced the direct game view with a 2-column game selection grid that opens each game's guide & docked inline browser inside the Expanded view on click.

### Fixed
- **Windows Real-Time Dock Settings & Hover Preview Dismissal (`src/platform/windows_overlay.rs`, `src/ui/dock.rs`):** Added `DockCfgSig` change detection to `DockLayeredWindow` and `AllAppsLayeredWindow` so Settings changes apply live without manual triggers, and tightened `last_preview_rect` pointer checks so window previews disappear immediately when unhovered.
- **Non-Game Idle Mode Fallback (`src/ui/mod.rs`):** When `IdleDisplayMode::System` with FPS-in-games is active and the focused app is not a game, the pill automatically falls back to default/clock idle mode on Windows and Linux.
- **All Apps Scroll Performance & Real App Icons (`src/ui/dock.rs`, `src/dock.rs`):** Eliminated per-frame `Vec<DockAppEntry>` cloning during All Apps scrolling and expanded Linux icon theme discovery across `Papirus`, `Adwaita`, `breeze`, `WhiteSur`, `Tela`, `Flatpak`, and `hicolor`.

## [0.5.3] - 2026-12-06

### Fixed
- **Windows Clippy CI Gate (`src/dock.rs`):** Replaced `rgba.chunks_exact_mut(4)` with `rgba.as_chunks_mut::<4>().0` in `load_windows_icon_rgba` and `capture_windows_preview_rgba` to satisfy `clippy::chunks_exact_to_as_chunks` (`-D warnings`) on Rust 1.100 Windows runner.

## [0.5.2] - 2026-12-06

### Added
- **macOS-Style Dock, Real App Icons, Previews & Context Menu (`src/dock.rs`, `src/ui/dock.rs`, `src/config.rs`):** Upgraded the desktop dock with macOS-inspired frosted glass design, 10 themes (`DockTheme`), independent Dark/Light/Auto mode (`DockColorMode`), frosted blur intensity, smooth parabolic hover magnification, configurable dock padding and app margin/spacing, real OS app icons (`SHGetFileInfoW` on Windows, icon theme PNG loader on Linux with bounded 48-icon texture cache), Windows Taskbar pinned app sync (`User Pinned\TaskBar`), hover window previews (with live Windows thumbnails and quick close), right-click context menu (`Open / New Window`, `Focus Window`, `Pin / Unpin`, `Close Window`, `Force Close`), and grouped category Grid/List views in the All Apps launcher.
- **Expanded Desktop Widgets (`src/ui/desktop_clock.rs`, `src/config.rs`, `src/controls.rs`, `src/platform/{wayland_layer,windows_overlay}.rs`, `src/ui/mod.rs`):** Added **Visualizer** (4 layouts: `BarsClassic`, `MirrorWave`, `OrbitalPulse`, `MinimalPill`), **Calendar** (4 layouts: `TodaySplit`, `MonthGrid`, `AgendaCompact`, `WeekStrip`), and interactive **Controls** (`ControlDeck`, `CompactToggles`, `SliderFocus`, `MinimalBar` sharing `ControlsHandle`) desktop widgets alongside **Clock & Date** (expanded to 8 layouts including `DateFocus`, `GlassBanner`, `VerticalBadge` + 6 `WidgetDateStyle` formats), unified across 10 `WidgetTheme` presets, frosted blur, and a `Remove widget border` toggle.
- **Dedicated `Dock` & `Widgets` Settings Tabs (`src/ui/icons.rs`, `src/ui/settings.rs`):** Separated Dock and Desktop Widgets into dedicated Settings tabs on both Windows and Linux with `NEW` badges on all newly added options.

### Fixed
- **Update Checker HTTP 403 Rate-Limit Error (`src/updater.rs`):** Added a rate-limit-free `github.com/<owner>/<repo>/releases/latest` + `releases/expanded_assets/<tag>` fallback in both `check_latest_release` and `spawn_release_listener` when `api.github.com` returns HTTP 403/429 on Windows and Linux.
- **Custom Idle Pill Responsiveness in Settings (`src/ui/settings.rs`):** Fixed layout overflow/clipping in `setting_row_inner`, the active `Custom pill modules` chip bar, and the module picker grid on narrow Settings windows across Windows and Linux.

### Measured
- `cargo test` (**148 passed, 0 failed**) and `cargo clippy --all-targets -- -D warnings` clean on Linux; Windows build/installer (`installer.nsi`) handled by `.github/workflows/release.yml` (`x86_64-w64-mingw32-gcc` and `makensis` not installed on this Linux host).
- Linux release binary `12M` (`Liebert_Dynamic_Island-0.5.2-x86_64.AppImage` `5.6M`, `liebert-dynamic-island-linux-x86_64.tar.gz` `5.3M`, `liebert-dynamic-island-aur-0.5.2.tar.gz` `729 B`); Wayland overlay runtime measured at `Rss: 14,532 kB` (`Pss: 11,899 kB` — above `< 10 MB` target by ~1.9 MB PSS).

## [0.5.1] - 2026-12-06

*(Carry-over release combining all unpublished v0.4.9/v0.5.0 fixes and features plus the Windows CI clippy fixes.)*

### Added
- **Modular Custom Idle Pill (`src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`):** Expanded `IdleDisplayMode::Custom` into a composable multi-module pill (`IdlePillModule`: `Mascot`, `Clock`, `Battery`, `Temperature`, `Usage`, `Fps`, `Network`, `Pomodoro`, `Music`, `NextEvent`, `Todo`, `CustomText`). Users can enable, disable, and reorder modules in Settings (`Appearance`) to summarize features from other tabs directly inside the idle pill.
- **Desktop Clock Widget (`src/ui/desktop_clock.rs`, `src/config.rs`, `src/ui/settings.rs`, `src/platform/wayland_layer.rs`, `src/platform/windows_overlay.rs`, `src/ui/mod.rs`):** Added a toggleable desktop clock widget (default `false`) rendered on the desktop (`Layer::Bottom` on Wayland/Hyprland, `HWND_BOTTOM` layered window on Windows, secondary viewport on X11) with cursor drag-and-drop repositioning and 5 selectable layouts (`Minimal`, `Stacked`, `SplitCard`, `Editorial`, `CompactPill`), scale, date/seconds/backdrop toggles, and position lock.
- **Desktop Dock, All Apps Launcher & Power Menu (`src/dock.rs`, `src/ui/dock.rs`, `src/config.rs`, `src/ui/settings.rs`, `src/platform/wayland_layer.rs`, `src/platform/windows_overlay.rs`, `src/ui/mod.rs`):** Added a toggleable desktop dock (default **`false`**) displaying pinned applications alongside live running windows (Hyprland IPC, X11 EWMH, Windows `EnumWindows`), right-click pin/unpin, hover tooltips, and a leftmost **All Apps** launcher button opening a floating search grid with installed app discovery and **Sleep / Restart / Shutdown** actions (with inline confirmation).
- **System Tab Temperature Details (`src/ui/mod.rs`, `src/ui/icons.rs`):** Added CPU and GPU temperature readouts across the CPU/GPU tiles, GPU summary line, and a dedicated **Temperature** breakdown row (`IconKind::Thermometer`) in the `System` expanded tab.
- **Settings `NEW` Badges (`src/ui/settings.rs`):** Marked all new controls for the custom idle modules, desktop clock widget, and desktop dock with high-contrast `NEW` pill badges.

### Changed
- **Version Bump & Packaging (`Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`):** Incremented release version **`0.4.8 -> 0.5.1`** via carry-over.

### Fixed
- **Windows CI Build & Clippy Gate (`src/platform/windows_overlay.rs`, `src/ui/desktop_clock.rs`):** Removed the unused `SW_HIDE` import (`-D warnings`), updated `present_aux_layered` to accept `impl FnMut(&mut egui::Ui)` required by `egui::Context::run_ui`, annotated `DesktopClockOutput` with `#[cfg_attr(windows, allow(dead_code))]` (since Windows drags via `GetCursorPos`), and factored `DesktopClockLayeredWindow::last_cfg_sig` into `DesktopClockCfgSig` (`clippy::type_complexity`).
- **Auto-Update Application Failure & Network Path Error (`src/updater.rs`, `src/ui/settings.rs`, `src/platform/wayland_settings.rs`, `src/platform/windows_settings.rs`):** Fixed the bug where clicking **Install update** closed the app without applying the new version and triggered a `//` / `\\` network path error. Settings now downloads/stages the update *before* signaling overlay exit and respects `ViewportCommand::Close`; Windows uses cleaned paths passed via a detached PowerShell updater (instead of quoted `cmd /C` strings) that waits for process exit and runs the NSIS installer or portable swap cleanly; Linux normalizes `//` executable prefixes, verifies target writability before exiting, and clears AppImage mount env vars before relaunching.
- **Mic & Camera Privacy Overlay Positioning, Icons & Tooltips (`src/ui/mod.rs`, `src/ui/icons.rs`, `src/platform/mod.rs`, `src/daemon.rs`, `src/sysmon.rs`):** Moved the active microphone/camera indicator **outside** the pill in `Idle`/`Compact` modes (hidden in `Expanded` so it never appears beside the Settings icon), rendered explicit microphone & camera glyphs, added hover tooltips, and kept privacy polling active in `sysmon` even when System tab metrics are disabled.
- **Cursor Swipe Tab Navigation (`src/ui/mod.rs`):** Fixed Expanded tab switching via horizontal cursor drag (`tab_swipe_origin`) when dragging anywhere across non-widget card areas.

### Measured
- `cargo fmt --all -- --check`, `cargo test` (**146 passed, 0 failed**), and `cargo clippy --all-targets -- -D warnings` clean on Linux; Windows compile/clippy verification delegated to GitHub Actions (`windows-latest`) since `x86_64-w64-mingw32-gcc`/`makensis` are absent on this host.
- Release binary `12,230,952 B` (`Liebert_Dynamic_Island-0.4.9-x86_64.AppImage` `5.6 MB`, `liebert-dynamic-island-linux-x86_64.tar.gz` `5.2 MB`).
- Wayland `--release` (`/proc/<pid>/smaps_rollup`): overlay `--demo` **`17,304 kB` RSS / `14,644 kB` PSS** (`3,308 kB` `Pss_Anon`), Settings `--settings` **`17,592 kB` RSS / `13,636 kB` PSS** (`2,668 kB` `Pss_Anon`). Total `< 10 MB` RSS/PSS target remains technical debt on monolithic binary `Pss_File`; Windows RSS not measured locally.

---

## [0.4.8] - 2026-12-05

### Added
- **Expanded Header Clock/Date (`src/ui/mod.rs`, `src/clock.rs`):** Non-Overview expanded tabs now show the current time and compact local date in the header (Overview keeps its existing layout), using the configured timezone/24h/seconds settings.
- **Custom Idle Pill (`src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`, `src/ui/icons.rs`):** Added `IdleDisplayMode::Custom` with selectable icon + custom label, plus new icon set (`Camera`, `Spark`, `Heart`, `Star`, `Bolt`, `Flame`, `Leaf`, `Crown`). New Settings controls are marked with `NEW` badges.
- **Configurable Mascot Gap (`src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`):** Added `idle_mascot_gap` (default `7px`) so clock/mascot spacing can be tuned; clock width measurement/cache now includes the gap. The slider is marked with a `NEW` badge.
- **Mic/Camera Privacy Indicator (`src/sysmon.rs`, `src/ui/mod.rs`):** Added best-effort `mic_active`/`camera_active` metrics (Windows ConsentStore; Linux `pactl`/`/proc` device fd scan, cached) and a pulsing outside-pill indicator when active.

### Changed
- **Version Bump & Packaging (`Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`):** Incremented release version **`0.4.7 -> 0.4.8`**.

### Fixed
- **Clock Width Cache Invalidation (`src/ui/mod.rs`):** Clock pill width cache now includes mascot gap to avoid stale layout when spacing changes.

### Known Limitations
- **Inline Game Guide Browser (Blocked):** True in-card iframe/WebView embedding is not implemented. Current stack has no WebView2/WebKit renderer and Wayland layer-shell cannot host a foreign browser child above/inside the surface without major architecture changes; existing docked external browser path remains.

### Measured
- `cargo fmt --all`, `cargo test` **139 passed**, and `cargo clippy --all-targets -- -D warnings` clean on Linux. Windows cross-target clippy/runtime verification and RSS `< 10 MB` measurement pending in this session.

---

## [0.4.7] - 2026-12-04

### Added
- **Update Install Progress (`src/updater.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`):** Settings → Updates now shows a download/install progress bar with percentage and compact byte counts while an update is being fetched and applied. The updater emits `UpdateWorkerMsg::InstallProgress` from the 64 KiB chunked download and sends an `Installing` phase before the platform installer runs. Starting an update from Settings now installs locally and asks the overlay to exit through `quit_for_update`, while the in-overlay `Install update` action keeps its existing worker path.
- **Live Battery Pill (`src/ui/mod.rs`):** The Battery idle pill uses a vector battery glyph that follows the current percentage, with a short `Charging`/`Full`/`Plugged`/`Battery` label, charging sweep, low-battery pulse, and a `40 ms` repaint only while the pill is visible and not paused. `sysmon_should_poll()` now includes `IdleDisplayMode::Battery` so the idle pill stays fresh without opening the Battery tab.

### Changed
- **Windows Proxy Support (`Cargo.toml`, `Cargo.lock`):** `ureq` now enables `win-system-proxy`, adding `winreg`, so update downloads can use Windows proxy configuration in addition to the existing environment proxy handling.
- **Version Bump & Packaging (`Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`):** Incremented release version **`0.4.6 -> 0.4.7`** across metadata, scripts, User-Agents, packaging, and documentation.

### Fixed
- **Windows Auto-Update Host Error (`src/updater.rs`, `Cargo.toml`):** The update worker previously relied on `ureq`'s default features, which do not include Windows system proxy lookup. This could surface as a `host \"` style failure when GitHub asset hosts were only reachable through a system proxy.
- **Windows Touchpad Tab Swipe (`src/platform/windows_overlay.rs`, `src/ui/mod.rs`):** `WM_MOUSEHWHEEL` is now translated into `Event::MouseWheel` with inverted `delta.x`, matching winit/egui horizontal wheel semantics, so two-finger horizontal swipes reach the existing `smooth_scroll_delta` tab navigation.

### Measured
- `cargo fmt --all`, `cargo test` **137 passed**, `cargo clippy --all-targets -- -D warnings` clean on Linux, and `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` clean in Docker with `gcc-mingw-w64-x86-64`. Linux `--release` binary size `12,019,368 B` (`11.46 MiB`).
- Release artifacts: AppImage `5.5 MB`, tar.gz `5.1 MB`, AUR bundle `727 B`; Windows NSIS installer `2.8 MB` and portable zip `3.5 MB`.
- Wayland `--release` (`/proc/<pid>/smaps_rollup`, 22 s settled, default config): overlay `--demo` **`16,968 kB` RSS / `13,642 kB` PSS** (`3,244 kB` `Pss_Anon`, `10,202 kB` `Pss_File`, `196 kB` `Pss_Shmem`) and Settings `--settings` **`17,288 kB` RSS / `12,785 kB` PSS** (`2,400 kB` `Pss_Anon`, `8,433 kB` `Pss_File`, `1,952 kB` `Pss_Shmem`). The `< 10 MB` total RSS/PSS target is still unmet because file-backed binary pages and Wayland shm buffers dominate; Windows RSS remains unmeasured locally.

---

## [0.4.6] - 2026-12-04

### Added
- **Fullscreen Peek Strip (`src/config.rs`, `src/state.rs`, `src/daemon.rs`, `src/ui/{mod,settings}.rs`):** Added a new `fullscreen_peek` option (`false` by default) under **Hide in fullscreen**. When enabled, a fullscreen app no longer removes the Dynamic Island completely; the idle pill collapses into a slim `8 * scale` px strip pinned to the top edge (`y = 0`) with no notch ears. Hovering the strip or the top-center trigger reveals the normal idle pill, then expands after the configured hover delay. The daemon now keeps the overlay alive while peek is active, while fullscreen game visibility and app exclusions still take precedence. The Settings toggle carries a borderless `NEW` badge.
- **Swipe & Drag Tab Navigation (`src/ui/mod.rs`):** EXPANDED mode now switches tabs with horizontal touchpad swipes (`smooth_scroll_delta`, `70 * scale` threshold, `260 ms` cooldown) and cursor drags (`56 * scale` threshold, one switch per drag). Swiping left moves to the next tab and swiping right moves to the previous tab through the existing `switch_tab` transition path, so keyboard, side arrows, and gestures stay consistent. Gestures are ignored while typing and let child widgets keep their own interactions.

### Changed
- **Version Bump & Packaging (`Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`):** Incremented release version **`0.4.5 -> 0.4.6`** across metadata, scripts, User-Agents, packaging, and documentation.

### Measured
- `cargo fmt --all`, `cargo test` **134 passed**, and `cargo clippy --offline --all-targets -- -D warnings` clean on Linux. Linux `--release` binary size `12,005,800 B` (`11.45 MiB`). Windows-target `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` was also clean inside the `rust:slim` + `gcc-mingw-w64-x86-64` Docker setup, and the Windows portable `.zip` + NSIS installer were built there.
- Linux release artifacts: AppImage `5.5 MB`, tar.gz `5.1 MB`, AUR bundle `727 B`; Windows artifacts: NSIS installer `2.8 MB`, portable zip `3.5 MB`.
- Wayland `--release` (`/proc/<pid>/smaps_rollup`, 22 s settled, default config): overlay `--demo` **`17,252 kB` RSS / `13,930 kB` PSS** (`3,288 kB` `Pss_Anon`, `10,464 kB` `Pss_File`, `178 kB` `Pss_Shmem`) and Settings `--settings` **`16,972 kB` RSS / `12,599 kB` PSS** (`2,428 kB` `Pss_Anon`, `8,283 kB` `Pss_File`, `1,888 kB` `Pss_Shmem`). The `< 10 MB` total RSS/PSS target is still unmet because file-backed binary pages and Wayland shm buffers dominate; Windows RSS remains unmeasured locally.

---

## [0.4.5] - 2026-12-04

### Added
- **Docked Game Guide Browser Tab (`src/game_guide.rs`, `src/ui/mod.rs`):** Opening the Genshin map or a Valorant result now launches a borderless Chromium/Edge `--app=` window positioned under the expanded card header, so the page reads as a tab opened inside the Expanded Island instead of a free-floating window. The tab uses an isolated `--user-data-dir` profile (`%LocalAppData%\LiebertDynamicIsland\guide-browser` / `~/.cache/liebert-dynamic-island/guide-browser`), forces the Island to stay Expanded while it is open, adds a header `Close` control, and closes on tab switch, card collapse, or `Escape`. Windows tracks the browser HWND (`EnumWindows` + `SetWindowPos` topmost); X11 raises it with an EWMH `_NET_WM_STATE_ABOVE` request and restack; Wayland stays best-effort because no protocol can position or stack a foreign client above a layer-shell surface.

### Changed
- **Faster Translation & Romaji Enrichment (`src/lyrics.rs`, `src/ui/mod.rs`):** Translation and transliteration are now requested together in one `dt=t`+`dt=rm` Google call per batch, batches run in parallel waves ordered from the first lyric line, Korean romanization runs locally before any network request, and partial `LyricsLoaded` events are emitted as each batch lands instead of only after the whole song finishes. Enriched/raw cache lookup falls back to the duration-less key when the player reports its length late, and duplicate UI/daemon requests for the same track are dropped. The UI keeps its measured lyric layout when only translation/romaji fields change. This targets the requested `<= 0.5 s` first-line translation/romaji latency instead of the previous multi-second wait.
- **Version Bump & Packaging (`Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`):** Incremented release version **`0.4.4 -> 0.4.5`** across metadata, scripts, User-Agents, and packaging.

### Fixed
- **Windows Release Clippy Gate (`src/platform/mod.rs`):** Scoped the `dock_guide_browser` facade to `#[cfg(target_os = "linux")]` because only the Linux path calls it, so the Windows release runner no longer fails `clippy -D warnings` on an unreachable helper.
- **Combined Google Translate Response Parsing (`src/lyrics.rs`):** `parse_google_translate_json` now understands the nested shape returned when `dt=t` and `dt=rm` are requested together (translation block plus a flat transliteration block) instead of dropping the romaji, with a regression test covering the real payload.
- **Progressive Lyrics Layout Churn (`src/ui/mod.rs`):** Incremental enrichment events no longer clear `lyric_height_cache`/`cjk_scanned_key` when the lyric text itself is unchanged, avoiding flicker and repeated font scans during the batch wave.

### Measured
- `cargo fmt --all -- --check`, `cargo test` **133 passed**, and `cargo clippy --offline --all-targets -- -D warnings` clean on Linux. Linux `--release` binary size `12,070,032 B` (`11.51 MiB`). Windows-target compilation remains gated by `.github/workflows/release.yml` because `x86_64-w64-mingw32-gcc`/`makensis` are absent on this host.
- Wayland `--release` (`/proc/<pid>/smaps_rollup`, 22 s settled): overlay `--demo` **`17,204 kB` RSS / `12,820 kB` PSS** (`3,220 kB` `Pss_Anon`, `9,396 kB` `Pss_File`) and Settings `--settings` **`20,840 kB` RSS / `13,950 kB` PSS** (`2,404 kB` `Pss_Anon`, `3,728 kB` `Pss_Shmem`, `7,818 kB` `Pss_File`). The `< 10 MB` total RSS/PSS target is still unmet because file-backed binary pages and Wayland shm buffers dominate; Windows RSS remains unmeasured locally.

---

## [0.4.4] - 2026-12-03

### Added
- **`Game Guide` Tab with Genshin Map & Valorant Search (`src/game_guide.rs`, `src/net.rs`, `src/ui/mod.rs`, `src/ui/icons.rs`, `src/config.rs`, `src/ui/settings.rs`):** Added a new user-toggleable tab (`show_game_guide`, default on, with a borderless `NEW` badge) featuring a Genshin Impact Teyvat minimap with region/marker filters, a generated AppSample interactive-map URL (`https://genshin-impact-map.appsample.com/`), embedded-app/browser/copy actions, plus a Valorant source toggle (YouTube/Web), agent/map filters, live result parsing, and fallback search links. Windows and Linux share the new `http_agent()`/`url_encode()` helpers in `src/net.rs`.
- **All-Disk Storage Expansion (`src/sysmon.rs`, `src/ui/mod.rs`):** Clicking `Storage` in the System tab now expands a scrollable per-drive list (name, mount, used/total/free, percentage, usage bar) and an `All System Disks` aggregate across every fixed/mounted disk on Windows and Linux, with a `Scanning mounted disks...` loading state.

### Changed
- **Idle Pill Follows the Active Tab (`src/ui/mod.rs`):** `IslandTab::idle_mode_override()` maps `Music → Lyrics`, `Calendar → NextEvent`, `Timer → Pomodoro`, `System → System`, and `Battery → Battery`; `Notifications`, `Controls`, `Screenshot`, `Tasks`, `Game Guide`, and `Discord` fall back to `Clock`. The tab-specific idle mode remains in fullscreen because `should_hide_active_fullscreen()` only auto-hides from `Overview`, so a game/video opened while a tab is active no longer resets the pill to a generic clock.
- **Shared HTTP Agent & Heap Trims (`src/net.rs`, `src/calendar.rs`, `src/controls.rs`, `src/discord.rs`, `src/lyrics.rs`, `src/updater.rs`, `src/platform/{linux,wayland_layer,wayland_settings}.rs`):** centralized `ureq::Agent` reuse and called `trim_heap()` after transient network/decode work; added lightweight taskbar font setup (`src/ui/fonts.rs`), a leaner alpha8/RGBA texture representation (`src/ui/soft_render.rs`), and smaller Wayland `SlotPool`/repaint behavior. This reduced live RSS on Linux without changing visuals.
- **Version Bump & Packaging (`Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`):** Incremented release version **`0.4.3 -> 0.4.4`** across metadata, scripts, User-Agents, and packaging.

### Fixed
- **Windows `.exe` Game FPS Detection (`src/platform/mod.rs`, `src/platform/windows.rs`, `src/sysmon.rs`, `src/ui/mod.rs`):** Expanded `is_game_process()`/`NON_GAME_APPS`, captured foreground window title/class (ignoring the app's own `LiebertDynamicIslandLayered` window), matched RTSS/DWM FPS sources for windowed and borderless `.exe` games, and kept the `System` idle pill polling at game cadence so FPS/AVG/MIN-MAX/Frametime appear instead of only CPU/RAM.
- **Clipboard & Text Input Across Overlay Backends (`src/platform/windows_overlay.rs`, `src/platform/windows_settings.rs`, `src/platform/wayland_layer.rs`, `src/platform/wayland_settings.rs`):** Routed Win32/Wayland key, char, focus, and `CopyText` events through shared helpers, added no-activate focus release on Windows, and wired `wl-copy`/Win32 clipboard writes so guide links and settings text copy reliably.
- **Windows Release Clippy Gate (`src/sysmon.rs`):** Introduced the `DiskUsageSnapshot` type alias for the aggregate storage tuple so `clippy::type_complexity` stays clean under `-D warnings` on the Windows release runner.

### Measured
- `cargo fmt --all -- --check`, `cargo test` **130 passed**, and `cargo clippy --offline --all-targets -- -D warnings` clean. Linux `--release` binary size `12,035,216 B` (`11.48 MiB`). Windows-target clippy could not run locally because `x86_64-w64-mingw32-gcc` is absent on this Linux host; `.github/workflows/release.yml` remains the Windows gate.
- Wayland `--release` (`/proc/<pid>/smaps_rollup`, `wayland-1`, 20–25s settled + repeated samples): overlay `--demo` **`17,888–17,900 kB` RSS / `13,722–13,735 kB` PSS** (`4,312–4,324 kB` `Pss_Anon`, `9,224–9,225 kB` `Pss_File`) and Settings `--settings` **`20,680 kB` RSS / `13,861–13,862 kB` PSS** (`2,436 kB` `Pss_Anon`, `3,722 kB` `Pss_Shmem`, `7,703–7,704 kB` `Pss_File`). Warm-up samples varied from `15,240 kB` overlay RSS / `11,735 kB` PSS to `21,884 kB` / `15,858 kB` as lazy fonts/textures and compositor buffers were populated. The `< 10 MB` total RSS/PSS target is still unmet because file-backed binary pages and Wayland shm buffers dominate; Windows RSS remains unmeasured locally.

---

## [0.4.3] - 2026-12-03

### Fixed
- **Game FPS Pill & Fullscreen Visibility (`src/sysmon.rs`, `src/ui/mod.rs`):** `effective_idle_mode()` automatically switches to `IdleDisplayMode::System` when `system_pill_show_fps_in_games && system_metrics.game_active`, `should_hide_for_fullscreen()` keeps the island visible in games when `system_pill_show_fps_in_games` is enabled, `game_active` detection now covers windowed/borderless games with GPU load `>= 12%`, and `spawn_sysmon_worker` polls at `500 ms` while gaming.
- **Faster 2-Stage Lyrics Fetching (`src/lyrics.rs`):** Tightened HTTP timeouts (`3s` connect, `5s` global) and added 2-stage progressive emission so raw/cached lyrics appear immediately via `PlatformEvent::LyricsLoaded` before translation/romaji enrichment runs in the background.
- **Accurate Processor Status & CPU Brand (`src/sysmon.rs`, `src/ui/mod.rs`):** Cached `(cpu_brand, cpu_cores, cpu_threads)` once in `Sampler::new()` (Windows Registry `ProcessorNameString` + `GetLogicalProcessorInformationEx`; Linux `/proc/cpuinfo`) and rendered `<brand> · <cores>C/<threads>T` in the System tab.
- **Total Storage Across All Fixed Drives (`src/sysmon.rs`):** Replaced `C:\`-only `read_system_drive_usage()` with `read_total_storage_usage()`, summing all `DRIVE_FIXED` volumes via `GetLogicalDrives()` + `GetDriveTypeW` + `GetDiskFreeSpaceExW`.
- **Direct Discord & Google OAuth Login (`src/discord.rs`, `src/calendar.rs`, `src/ui/settings.rs`):** Added `resolve_discord_oauth_credentials` and `resolve_google_oauth_credentials` (config → runtime `LIEBERT_*` env → compile-time `option_env!`), added `userinfo.email` scope to Google OAuth, and added borderless `Discord Portal` / `Google Console` quick-link buttons when no Client ID is configured.

### Changed
- **Version Bump & Packaging (`Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`):** Incremented release version **`0.4.2 -> 0.4.3`**.

---

## [0.4.2] - 2026-12-02

### Added
- **Configurable Loopback Redirect URIs with `NEW` Badges (`src/config.rs`, `src/ui/settings.rs`):** Added `discord_redirect_uri` (default `http://127.0.0.1:17420/callback`, with Copy & Reset actions) under Discord Voice & OAuth and `google_oauth_redirect_uri` (optional override for Google Web Application OAuth client IDs) under Calendar → Google OAuth 2.0, each tagged with a borderless `NEW` badge.

### Changed
- **Unified Loopback OAuth Helpers & URL Encoding (`src/discord.rs`, `src/calendar.rs`, `src/ui/settings.rs`):** Shared `parse_loopback_redirect_uri`, `bind_loopback_listeners`, `wait_for_oauth_callback`, `generate_pkce_pair`, `extract_oauth_error`, and `url_encode` across Discord and Google OAuth, and replaced duplicated async OAuth polling state with a shared `OAuthBrowserState` helper.
- **Version Bump & Packaging (`Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`):** Incremented release version **`0.4.1 -> 0.4.2`** across metadata, scripts, User-Agents, and docs.

### Fixed
- **Source-Language-Accurate Romaji Across Japanese, Korean & Chinese (`src/lyrics.rs`):**
  - Stopped `convert_japanese_romaji` / `romanize_line` from feeding Japanese Kanji into Chinese `any_ascii` Pinyin (`"YeniQukeru"`), returning `None` offline for mixed Kanji+Kana so `enrich_lines` resolves true `sl=ja` Japanese readings cleanly via `dt=rm`.
  - Added pure-Rust Korean Hangul Revised Romanization (`convert_korean_romaji` with syllable liaison, liquid `ㄹ` `r`/`l` placement, and nasalization — `"사랑해요"` → `"saranghaeyo"`, `"감사합니다"` → `"gamsahamnida"`, `"보고 싶어"` → `"bogo sipeo"`, `"빨리"` → `"ppalli"`).
  - Added song/line source-language detection (`detect_song_source_lang`, `detect_line_source_lang`) so pure-Kanji lines inside Japanese songs keep `sl=ja` (`"運命"` → `"Unmei"`) instead of being misread as Chinese (`"Yùnmìng"`), and enabled `⟪k⟫`-indexed `fetch_romaji_slice` across Japanese, Chinese (`sl=zh-CN`), Thai, Russian, and Arabic tracks.
- **Discord Browser Login `Invalid OAuth2 redirect_uri` & IPC Non-Blocking Flow (`src/discord.rs`, `src/ui/mod.rs`):** Eliminated silent port-hopping from `:17420` to `:17421..17424` (always binds the exact configured `discord_redirect_uri` host/port across `127.0.0.1` + IPv6/IPv4 `localhost`), enforced a `120s` non-blocking callback timeout ignoring browser `/favicon.ico` preconnects, switched browser OAuth URL to universal `scope=identify` (with local IPC fallback when stored token lacks desktop RPC scopes), enabled `.http_status_as_error(false)` JSON error reporting, and offloaded Overlay `LoginWithDiscord` to a worker thread.
- **Google OAuth `"Sign in with Google"` Across Standalone & Inline Settings (`src/calendar.rs`, `src/calendar_types.rs`, `src/ui/settings.rs`):** Wired `Sign in with Google` and `Disconnect` directly in `StandaloneSettingsApp` (previously `calendar_cmd_tx: None` no-oped on Windows and Linux Wayland `--settings`) and `DeferredSettingsState` using `run_google_oauth_flow` with S256 PKCE, dual-stack loopback bind + `/favicon.ico` skip, primary calendar email lookup (`calendars/primary`), `.http_status_as_error(false)` error extraction, immediate config save + `cal_refresh` sync, and inline status display.

### Measured
- `cargo fmt --all -- --check`, `cargo test` **121 passed**, and `cargo clippy --all-targets -- -D warnings` clean.
- Linux `--release` binary size `11,939,728 B` (`11.39 MiB`). Wayland `--release` (`/proc/<pid>/smaps_rollup`, `wayland-1`): overlay `--demo` **`19,160 kB` RSS / `13,004 kB` PSS** (`3,676 kB` `Pss_Anon`), Settings `--settings` **`20,804 kB` RSS / `13,745 kB` PSS** (`2,668 kB` `Pss_Anon`) — `< 10 MB` total RSS/PSS remains technical debt due to `Pss_File` shared executable/system pages (`9,150 kB` / `7,355 kB`).

## [0.4.1] - 2026-12-02

### Added
- **`NEW` Badge Rule & Inline Badges in Settings (`AGENTS.md`, `src/ui/settings.rs`):** Added mandatory rule §9 requiring a borderless accent-matched `NEW` pill beside every newly added Settings option via shared helpers (`paint_new_badge`, `setting_toggle_row_new`, `setting_field_header_with_badge`), applied to the new features (`Lyrics stage layout (8 options)`, `Show live FPS & frametime in games`, `Keep island visible in fullscreen games`, `Excluded fullscreen apps`, `Auto-link Discord desktop client`).

### Changed
- **Version Bump & Packaging (`Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, `README.md`):** Incremented release version **`0.4.0 -> 0.4.1`** across metadata, internal User-Agent strings, packaging scripts, and `CHANGELOG.md`.
- **Lyrics Fetch Memory Trim (`src/lyrics.rs`):** Calls `trim_heap()` right after emitting `PlatformEvent::LyricsLoaded` so transient TLS/HTTP/JSON translation buffers return promptly to the OS.

### Fixed
- **Full-Height Lyrics Pane Without Black Box (`src/ui/mod.rs`, `src/ui/settings.rs`):** Removed the `lyrics_backing` / `lyrics_backdrop_zone` dark rectangular fill behind the lyrics column (and removed the `Black lyrics background` Settings toggle while preserving backwards-compatible `config.toml` deserialization), replaced the height-constraining `ui.horizontal` wrapper with explicit `Vec2::new(effective_w, pane_h)` layout allocation + `.min_scrolled_height(pane_h)` + `ui.available_height()` across all 8 `LyricLayout` modes, reduced `dock_h` on the expanded Music card (`16.0 * s`), and tightened excessive `pad_v` bottom void so lyrics extend cleanly down to the bottom of the card on Windows and Linux.
- **Reliable Multi-Line & Live Lyrics Translation (`src/lyrics.rs`, `src/daemon.rs`, `src/ui/{mod,settings}.rs`):**
  - Tagged translatable chunks with unambiguous `⟪k⟫` index markers (`parse_indexed_translations`) + recursive bisection down to single-line retry queries (`translate_indexed_slice`), dual Google Translate endpoint fallback (`translate.googleapis.com` → `clients5.google.com`) with desktop browser `User-Agent`, separated `dt=rm` kanji romaji requests so markers never pollute romaji, and prevented `enriched_cache` from caching failed translation fetches.
  - Fixed `daemon.rs::request_lyrics_if_needed` (no longer skips translation when `show_pill_translation` is off) and `UiToDaemon::ConfigSaved` (re-fetches lyrics immediately when translation/language/romaji options change).
  - Expanded UI option tracking (`lyric_fetch_opts`), `apply_snapshot` translation completeness checks, `ensure_cjk_fonts_for_lyrics` scanning over `translation`/`romaji` text, deduplicated compact pill subtitles (`current_pill_lyric_snapshot`), and enabled `Target language` in Settings whenever `KaraokeLyricMode::Translate` or `translate_lyrics` is active.

### Measured
- `cargo fmt --all -- --check`, `cargo test` **120 passed**, and `cargo clippy --all-targets -- -D warnings` clean.
- Linux `--release` binary size `11,903,760 B` (`11.35 MiB`). Wayland `--release` (`/proc/<pid>/smaps_rollup`, `wayland-1`): overlay `--demo` **`16,784 kB` RSS / `12,057 kB` PSS** (`3,308 kB` `Pss_Anon`, down from `20,212 kB` RSS / `14,198 kB` PSS in `v0.4.0`), Settings `--settings` **`17,320 kB` RSS / `12,099 kB` PSS** (`2,676 kB` `Pss_Anon`, down from `21,348 kB` RSS / `13,822 kB` PSS in `v0.4.0`) — `< 10 MB` total RSS/PSS remains technical debt due to `Pss_File` shared/mapped binary pages (`8,571 kB` / `7,569 kB`).

## [0.4.0] - 2026-12-02

*(Public release combining all v0.3.9 features, memory reductions & fixes plus the Windows CI `clippy::dead_code` fix.)*

### Added
- **8 Lyric Card Layouts & Pure-Black Lyrics Background (`src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`):** Added `LyricLayout` with 8 selectable presets (`Default`, `Mirrored`, `StackedHero`, `CenteredStage`, `CinemaWide`, `MinimalFocus`, `VinylDeck` with animated turntable platter + UV-rotated circular album art, and `CompactCard`) featuring a 2×4 wireframe selector in Settings → Lyrics, alongside a **`Black lyrics background`** (`lyrics_black_background`) toggle that renders `#000000` behind the lyrics pane with high-contrast white lyrics even under Light themes.
- **System & Live Gaming FPS Idle Pill + Fullscreen App Exclusions (`src/sysmon.rs`, `src/platform/{mod,light,linux,windows}.rs`, `src/config.rs`, `src/ui/{mod,settings}.rs`, `src/ipc.rs`, `src/daemon.rs`):** Added `IdleDisplayMode::System` (`CPU% · RAM%` on desktop, automatically expanding in games to live `FPS`, `AVG`, `MIN-MAX`, and `Frametime ms` via RTSS shared memory / DWM timing on Windows and `x11rb` XDamage frame tracking on Linux), `Keep island visible in fullscreen games` (`fullscreen_keep_visible_in_games`), and per-app `Excluded fullscreen apps` (`fullscreen_excluded_apps`) with live `Scan apps` process/window discovery across Windows (`EnumWindows`) and Linux (Hyprland / X11).
- **2-Column Tasks Tab Redesign (`src/ui/mod.rs`):** Redesigned the overlay `Tasks` tab as a borderless two-column HUD featuring a `paint_donut` progress ring, inline quick-add input + `+` button (`todos.save()`), `All`/`Active`/`Done` filters, and an interactive task deck on the right.
- **Discord Auto-Link & OAuth2 PKCE Login (`src/discord.rs`, `src/config.rs`, `src/ui/{settings,mod}.rs`):** Added automatic Discord Desktop IPC linking (`discord_auto_link` across Windows named pipes and Linux Standard/Flatpak/Snap/Vesktop sockets), pure-Rust SHA-256 PKCE browser OAuth2 login (`127.0.0.1:17420..17424/callback`), `Sign in w/ Discord` / `Logout`, live `@username` display, and real working `Mic On` / `Audio` / `Leave` voice channel controls + speaker mute/deafen indicators.
- **Grouped Expandable Notifications (`src/ui/mod.rs`):** Grouped same-app notifications inside the `Notifications` tab (`group_notifications`) into collapsible stacked preview cards with count badges and per-group `Clear`, expanding into a tree-spined list with individual swipe-to-dismiss.
- **Pure-Rust Timezone Reader & Hepburn Kana Transliteration (`src/tz.rs`, `src/lyrics.rs`):** Replaced heavy `chrono-tz` and `kakasi` crates with a zero-dependency TZif parser (`src/tz.rs`) and built-in Hepburn Kana-to-Romaji converter + Google Translate `dt=rm` enrichment.

### Changed
- **Idle Memory & Binary Size Optimization (`Cargo.toml`, `src/platform/light.rs`, `src/ui/mod.rs`):** Dropped `chrono-tz`, `kakasi`, and unused `bmp`/`gif` codecs from `image`, deferred `Emoji`/`Symbols`/`Thai` fallback fonts into lazy `extra_fallback_fonts_for(ExtraScript)`, resized/evicted idle blur cover textures (`blur_album_cover_rgba`) with `trim_heap()`, and ensured CJK fallback fonts load lazily when lyrics are rendered.
- **Release Metadata & Packaging:** Version bumped via semver carry-over **`0.3.8 -> 0.3.9 -> 0.4.0`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Fixed
- **Windows CI `clippy::dead_code` Gate (`src/sysmon.rs`):** Added `#[cfg_attr(windows, allow(dead_code))]` on `FpsTracker::record_frame_dt` (used by Linux `LinuxDamageWatcher` while Windows calls `record_sampled`) which blocked the unpublished `v0.3.9` Windows CI run.
- **Side-Nav Contrast on Dark/Black Lyrics Backdrop & Compact Card Layout (`src/ui/mod.rs`):** Aligned `lyrics_backdrop_zone` margins cleanly inside expanded chrome gutters, kept `<`/`>` side-nav controls legible over pure-black lyrics regions under Light themes, and ensured single-line crisp action buttons on the compact two-column Tasks panel.
- **Unix Discord IPC Frame Peeking & Windows Cross-Compile Safety (`src/discord.rs`, `src/platform/{light,linux,windows}.rs`, `src/sysmon.rs`):** Replaced unstable `UnixStream::peek` with `libc::recv(..., MSG_PEEK | MSG_DONTWAIT)`, fixed `x11rb` reply error mapping, and fixed Rust `let...else` precedence around `unsafe { OpenProcess(...) }` on Windows.

### Measured
- `cargo fmt --all -- --check`, `cargo test` **119 passed**, and `cargo clippy --all-targets -- -D warnings` clean.
- Release binary shrunk from `15.27 MB -> 11.86 MB` (AppImage `6.5M -> 5.5M`, Linux tarball `6.2M -> 5.0M`). Wayland `--release` (`/proc/<pid>/smaps_rollup`, `wayland-1`): overlay `--demo` `20,212 kB` RSS / `14,198 kB` PSS (`4,832 kB` `Pss_Anon` vs `12,060 kB` on running `v0.3.8` AppImage), Settings `--settings` `21,348 kB` RSS / `13,822 kB` PSS (`2,660 kB` `Pss_Anon`, down `49%` vs `5,220 kB` on `v0.3.8`) — total `< 10 MB` PSS/RSS remains unmet due to `Pss_File` binary page mappings and is tracked as technical debt.

## [0.3.8] - 2026-12-02

### Added
- **Customizable Lyrics Album Cover Blur & Scrim Dim (`src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`):** Added `lyrics_album_blur` (`0..=40 px`, default `16 px`) and `lyrics_album_dim` (`0..=85%`, default `48%`) in Settings → Lyrics when `Full-card album cover background` is enabled, powered by a dynamic cached CPU bilinear + separable box-blur texture (`blur_album_cover_rgba`, `album_art_blur_tex`) and column-scoped lyric contrast backing below the `MUSIC` header across Windows and Linux.
- **Impeccable Design System Specifications (`PRODUCT.md`, `DESIGN.md`, `.impeccable/design.json`, `.impeccable/surfaces/src-ui-mod-rs.md`):** Established product identity, canonical DESIGN.md token specification (`Sky Telemetry Cyan`, `Obsidian Void`, `Paper Porcelain`), and HTML/CSS component preview sidecar.
- **Interactive Controls Modal, Linux Wi-Fi Profiles & Pomodoro Helpers (`src/controls.rs`, `src/pomodoro.rs`, `src/ui/mod.rs`):** Added `ControlsCommand::ConnectWifiSecured` (Windows `WlanSetProfile` + `WlanScan` + `Radio::GetRadiosAsync`; Linux `nmcli` saved-profile matching via `apply_saved_wifi_profiles` and passphrase modal parity), animated open/close (`180 ms` cubic-out / `130 ms` smoothstep-in) device sheet modal covering the full outer `card_rect` (including notch ears), and `PomodoroTimer::set_phase` / `add_minutes`.

### Changed
- **Music Progress Slider Shapes & Lyrics Readability (`src/ui/mod.rs`):** Upgraded `paint_shaped_progress_bar` & `render_playbar` across all 16 `SliderShape` variants with card-background-harmonized thumb cutouts, bespoke rail paths (`Bolt` spike-free triangles, `Star`/`Spark` glints, `Diamond`/`Crown` nodes, tapered `Flame`/`Heart`/`Leaf`, clean `Ring`/`Circle`), deduplicated `romaji == primary` lines in `resolve_lyric_line_texts`, integrated pill volume bar in `render_music_tab`, and tightened `dim_white`/`pad_v` contrast.
- **Asymmetric Hero Split Notifications & Tab Redesigns (`src/ui/mod.rs`):** Redesigned Compact (`372×76`) and Expanded (`142` height) notifications around an Asymmetric Hero Split emblem + message/action layout; restructured `Controls` (dual tall tinted sliders + `Wi-Fi`/`Bluetooth` split strip + full-width `Audio Output` switcher + `Night`/`Sound`/`Focus` utility row), `Timer` (seamless closed-ring `paint_donut`, centered `"Start Focus"` CTA, `+1m` utility, `readable_brand_color_for_bg` labels), `Screenshot` (hero `Capture Area`, distinct `Crop`/`Record` recorder icons, full `screenshot_hide_until`, `"Saves to Pictures/Screenshots"` copy), `Calendar` (single header sync, raised digit spacing above event dots, uniform countdown pills), and `Discord` (voice-state-gated disabled transport styling and clear empty-state guidance).
- **Custom Vector Icons (`src/ui/icons.rs`):** Upgraded `Volume`/`Muted` trapezoid + curved acoustic arcs, true intersection-math crescent `Moon` mesh, U-cradle capsule `Microphone`, curved `Headphones` headband arch, notched-crown `Discord` controller silhouette, smooth `Wifi` arcs, and added `Refresh`.
- **Release Metadata & Packaging:** Version bumped **`0.3.7 -> 0.3.8`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Fixed
- **Software Renderer Bottom-Chord Seam (`src/ui/soft_render.rs`):** Recomputed `edge_fn` freshly per scanline in `SoftCanvas::rasterize_triangle` to eliminate `O(H)` floating-point accumulation drift along shared horizontal bottom chords of translucent rounded pills/tiles (`translucent_rounded_rect_has_no_double_blended_bottom_seam`).
- **Linux Night Light & Bluetooth Power Hardware Fixes (`src/controls.rs`):** Restricted GNOME `gsettings` Night Light probing via `is_gnome_desktop_env` (`XDG_CURRENT_DESKTOP`) so Hyprland/Sway use `hyprsunset`/`wlsunset`, ensured `ConnectBluetooth` powers the BlueZ adapter on, and escaped single quotes in Windows fullscreen PowerShell paths.

### Measured
- `cargo fmt --all`, `cargo test` **111 passed**, and `cargo clippy --all-targets -- -D warnings` clean. Wayland `--release` (`v0.3.8`, `wayland-1`, `/proc/<pid>/smaps_rollup`): overlay `--demo` `18,960 kB` RSS / `15,371 kB` PSS (`4,300 kB` Anonymous/Private_Dirty), Settings `--settings` `22,960 kB` RSS / `16,335 kB` PSS (`3,728 kB` Anonymous/Private_Dirty) — `< 10 MB` RAM target remains unmet and is tracked as technical debt.

## [0.3.7] - 2026-12-02

### Changed
- **Unified Settings Window & Form System (`src/ui/settings.rs`, `src/ui/icons.rs`, `src/platform/{windows_settings,wayland_settings}.rs`):** Replaced equal-height Bento card grids, duplicate header mascot card, sidebar clock sub-box, decorative glass blobs/stipples, `"NEW"` badges, and text-glyph CSD window buttons (`"_"`, `"[ ]"`, `"X"`) with a 4px spatial grid, `NeutralRamp` Dark/Light matte surfaces, left-to-right `segmented_bar` groups, custom matte sliders with tabular monospace readouts, borderless toggle switches, and unified single-weight vector icons across all 9 Settings tabs and native Windows/Wayland chrome.
- **Compact & Expanded Notification Hierarchy (`src/ui/mod.rs`):** Removed colored per-app pill badges (`app_brand_color`), rainbow stripes, congested top action rows, and nested notification frames in favor of direct-on-surface typography (`title · app_name` inline in Compact pill; quiet metadata strip + bottom action strip in Expanded) with single-accent countdown progress bars and clean swipe-to-dismiss rows in the Notifications inbox.
- **Overlay Utility Tabs & Ease-Out Motion (`src/ui/mod.rs`, `src/ui/icons.rs`, `src/config.rs`):** Redesigned Overview (`render_overview_tab`) into an asymmetric hero Clock/Media/Schedule layout + compact bottom utility strip; cleaned Todo (`render_todo_tab` without `"DONE"` pill badges), Calendar (`render_calendar_tab`), Controls (`render_controls_tab` unified to active theme accent), Screenshot, Discord (`Voice members`, vector speaking dot instead of `"●"`), and Battery (`monospace` donut) tabs; tightened non-excluded idle motion (`zeta = 1.0` critically damped ease-out) and removed persistent idle mascot glow outside active media playback. **Excluded tabs preserved intact:** Overlay `Music` (Lyric), `Pomodoro` (Timer), and `System` (+ `src/ui/taskbar.rs`).
- **Release Metadata & Packaging:** Version bumped **`0.3.6 -> 0.3.7`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Measured
- `cargo test` **103 passed**, `cargo fmt --all` and `cargo clippy --all-targets -- -D warnings` clean. Wayland `--release` (`v0.3.7`, `wayland-1`, `/proc/<pid>/smaps_rollup`): Settings `--settings` `19,020 kB` RSS / `13,800 kB` PSS (`11,548 kB` Private_Dirty), overlay `--demo` `19,504 kB` RSS / `15,237 kB` PSS (`14,280 kB` Private_Dirty) — `< 10 MB` RAM target remains unmet.

## [0.3.6] - 2026-12-01

*(Public release combining all v0.3.5 features & fixes plus the Rust 1.100 Clippy CI fix.)*

### Fixed
- **CI Lint Compatibility (`src/ui/mod.rs`):** Replaced indexed row iteration in `apply_karaoke_galley_fx` with `iter_mut().enumerate()` to satisfy `clippy::needless_range_loop` on Rust 1.100 across Windows and Linux CI runners.
- **Notch Mode Background Color (`src/ui/mod.rs`):** Fixed unmultiplied sRGBA extraction in `material_surface_colors` and removed dark material muddying and music wash overrides so Top Notch and pill surfaces strictly follow `bg_color`.
- **Windows Settings Maximize & Fullscreen Glitch (`src/platform/windows_settings.rs`):** Fixed GDI `HDC` use-after-free in `DibSurface::ensure`, added `SetProcessDPIAware()`, dynamic `DWMWA_WINDOW_CORNER_PREFERENCE`, `ScreenToClient` / `GetClientRect` / `MONITOR_DEFAULTTOPRIMARY` bounds, and eliminated `WM_PAINT` `InvalidateRect` loops.

### Added
- **Light & Dark Mode (`src/config.rs`, `src/ui/{mod,settings}.rs`, `src/platform/{windows_settings,wayland_settings}.rs`):** Full Light and Dark mode across Settings, overlay/expanded tabs, and Windows/Wayland titlebars.
- **50 Game & ColorHunt Theme Presets + Custom Presets (`src/config.rs`, `src/ui/settings.rs`):** Coordinated Dark & Light theme palettes from popular games and ColorHunt, plus saving, previewing swatches, applying, and deleting user custom presets.
- **10 Custom Karaoke Animations (`src/config.rs`, `src/ui/{mod,settings}.rs`):** `Classic`, `NeonPulse`, `Rainbow`, `Bounce`, `Wave`, `Shake`, `Fire`, `Ice`, `Gold`, and `Ghost` effects in pill and expanded lyrics.
- **Mandatory GitHub Release Notes (`AGENTS.md`, `.github/workflows/release.yml`):** Automated extraction of changelog release notes into every GitHub Release.

### Changed
- **Borderless Component Styling & Full-Card Lyric Album Cover & Taller Changelogs (`src/ui/{mod,settings,taskbar}.rs`):** Removed component/window borders across Settings, Overlay/Expand, and Taskbar; filled the entire Music/Lyrics card (including notch ears) when `Album cover image` is enabled; and enlarged the About → Changelogs panel (`460–480 px`).
- **Release Metadata & Packaging:** Version bumped **`0.3.5 -> 0.3.6`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Measured
- `cargo test` **104 passed**, `cargo fmt --all` and `cargo clippy --all-targets -- -D warnings` clean. Wayland `--release` (`v0.3.5`, `wayland-1`, `/proc/<pid>/smaps_rollup`): overlay `--demo` `18,508–18,512 kB` RSS / `14,171–14,175 kB` PSS, Settings `--settings` `19,940 kB` RSS / `14,775 kB` PSS (`< 10 MB` RAM target remains unmet).

## [0.3.5] - 2026-12-01

### Added
- **Light & Dark Mode Across UI & Settings** (`src/config.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`, `src/platform/{windows_settings,wayland_settings}.rs`): Added full `ThemeMode::Light` / `ThemeMode::Dark` support with adaptive palettes (`SettingsPalette`, `apply_overlay_visuals`), coordinated text/accent/surface contrast, and matching titlebar/CSD controls on Windows and Linux.
- **Game & ColorHunt Theme Presets** (`src/config.rs`): Expanded `THEME_PRESETS` to 50 curated Dark & Light palettes inspired by games (Cyberpunk 2077, Elden Ring, Hollow Knight, Zelda, Persona 5, Portal, Splatoon, Valorant, Hades, Doom, Pokemon, Animal Crossing, Minecraft, Stardew Valley) and ColorHunt palettes with matched background, accent, and text colors.
- **Custom Preset Themes in Settings** (`src/config.rs`, `src/ui/settings.rs`): Added Custom Presets management to save, preview color swatches + mode badges, apply (preserving `ThemeMode`), and delete user-defined themes in `config.toml`.
- **10 Custom Karaoke Animations** (`src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`): Implemented all 10 `KaraokeAnimation` styles (`Classic`, `NeonPulse`, `Rainbow`, `Bounce`, `Wave`, `Shake`, `Fire`, `Ice`, `Gold`, `Ghost`) for both expanded synced lyrics and idle pill lyrics across GPU and `SoftCanvas` renderers.
- **Mandatory GitHub Release Notes Workflow** (`AGENTS.md`, `.github/workflows/release.yml`): Added repository rule requiring structured Release Notes on every GitHub Release and configured `.github/workflows/release.yml` to extract version notes from `CHANGELOG.md`.

### Changed
- **Borderless Component Styling** (`src/ui/mod.rs`, `src/ui/settings.rs`, `src/ui/taskbar.rs`, `src/platform/{windows_settings,wayland_settings}.rs`): Removed card, popup, button, chip, avatar, calendar, todo, and window outline strokes (`rect_stroke`, `window_stroke`, `selection.stroke`, `bg_stroke`, `border_alpha: 0`) across Settings, Overlay/Expand, and Taskbar widgets on Windows and Linux.
- **Full-Card Lyric Album Cover Background** (`src/ui/mod.rs`): When `Album cover image` is enabled, cover artwork now fills the entire Music/Lyrics expanded card (including curved notch ears when docked, and when paused) with an adaptive light/dark readability scrim.
- **Taller Settings Changelogs Viewer & Vector Header Mascot** (`src/ui/settings.rs`): Increased the Settings → About Changelogs card and scroll height (`460–480 px`) on Windows and Linux, replaced the embedded PNG header thumbnail with vector `paint_mascot`, and reduced Acrylic backdrop stipple overdraw (`step = 48.0`).
- **Release Metadata & Packaging:** Version bumped **`0.3.4 -> 0.3.5`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Fixed
- **Notch Mode Background Color** (`src/ui/mod.rs`): Fixed unmultiplied sRGBA handling in `material_surface_colors` and removed dark material muddying and music bottom-wash overrides so docked Top Notch and floating pills strictly follow `bg_color`.
- **Windows Settings Maximize & Fullscreen Glitch** (`src/platform/windows_settings.rs`): Fixed a catastrophic GDI `HDC` use-after-free in `DibSurface::ensure` (mutating in-place instead of dropping the shared `mem_dc`), enabled `SetProcessDPIAware()`, dynamically toggled `DWMWA_WINDOW_CORNER_PREFERENCE` (`DWMWCP_DONOTROUND` when zoomed), used `ScreenToClient` / `GetClientRect` / `MONITOR_DEFAULTTOPRIMARY` `ptMaxTrackSize`, and eliminated `WM_PAINT` `InvalidateRect` loops and resize corruption.

### Measured
- `cargo test` **104 passed**, `cargo fmt --all` and `cargo clippy --all-targets -- -D warnings` clean. Wayland `--release` (`wayland-1`, `/proc/<pid>/smaps_rollup`, 4s settle, 4 samples): overlay `--demo` `18,508–18,512 kB` RSS / `14,171–14,175 kB` PSS, Settings `--settings` `19,940 kB` RSS / `14,775 kB` PSS. The `< 10 MB` RAM target remains unmet (`Private_Dirty` + mapped pages keep total RSS at `~18.5–19.9 MB`). Windows RSS and NSIS output cannot be validated from this Linux host and are handled by GitHub Actions.

## [0.3.4] - 2026-11-30

### Added
- **Discord Client ID Setting** (`src/ui/settings.rs`, `src/ui/mod.rs`): Settings → Features now has a Discord Integration card with a Client ID field and the voice-tab toggle. The island re-syncs the running Discord worker when the ID changes.
- **Separate Updates Tab** (`src/ui/icons.rs`, `src/ui/settings.rs`): Auto Update moved out of Features into its own Settings → Updates tab with the manual releases-page card.

### Fixed
- **Discord Empty State** (`src/ui/mod.rs`): Mic/audio/screen/camera/leave controls are no longer rendered until a Client ID is set; an inline prompt with an Open Settings button is shown instead.
- **Lyrics Album Background** (`src/ui/mod.rs`): The cover image is now center-cropped (no stretching), brighter, and topped with a dark scrim so white lyrics stay readable over any artwork.
- **Emoji & Thai Tofu** (`src/platform/light.rs`): Base fallbacks now register Segoe UI Emoji/Symbol and Leelawadee UI on Windows, plus Noto Color Emoji, Noto Sans Symbols2 and Noto Sans Thai on Linux. Previously `FontDefinitions::empty()` dropped egui's built-in emoji coverage.

### Changed
- **Controls Device Popup** (`src/ui/mod.rs`): The Wi-Fi/Bluetooth/Output modal now animates in (fade + scale + slight lift), clips to its surface, truncates long device names, and resets when switching tabs so content cannot spill outside the card.
- **Release Metadata & Packaging:** Version bumped **`0.3.3 -> 0.3.4`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Measured
- `cargo test --offline` **103 passed**, `cargo fmt --all` and `cargo clippy --offline --all-targets -- -D warnings` clean. Wayland release measurements (`/proc/<pid>/smaps_rollup`, 6s settle, 4 samples): overlay `--demo` `22,816–23,192 kB` RSS / `17,148–17,583 kB` PSS, Settings `--settings` `19,768–19,860 kB` RSS / `14,170–14,243 kB` PSS. The `< 10 MB` target remains unmet; mapped executable/rodata pages still dominate. Windows RSS and NSIS output cannot be validated from this Linux host.

## [0.3.3] - 2026-11-30

### Added & Changed
- **Windows Settings Fullscreen/Maximize & Responsive Sidebar** (`src/platform/windows_settings.rs`, `src/ui/settings.rs`): Fixed maximize glitch (`HeaderAction` handled in event loop, `WM_SIZE` invalidates only, `WM_GETMINMAXINFO` respects monitor work area), raised initial size to `860x580`, added vertical sidebar menu scroll, and placed setting titles above each control (`setting_field_header`).
- **Screenshot Island Hide & Auto-Download Recorder** (`src/ui/mod.rs`, `src/controls.rs`): Hides Dynamic Island during screenshots (`screenshot_hide_until` + `180 ms` delay) and auto-downloads static `ffmpeg` when no recorder backend is found.
- **Redesigned Controls, System & Discord Tabs** (`src/ui/mod.rs`, `src/sysmon.rs`, `src/discord.rs`, `src/ui/icons.rs`): Tall vertical Brightness/Volume pill sliders + 2×3 quick tiles + Wi-Fi/Bluetooth/Output device modals; 5-card System monitor + summary + info rows; new Discord tab with local IPC voice controls.
- **Lyrics Volume Buttons & Shaped Progress Bar** (`src/ui/mod.rs`): Replaced Lyrics volume slider with `[-]` `[Vol %]` `[+]` buttons and aligned the Lyrics playbar with `Progress Slider Shape`.
- **GitHub Release Listener & Google Calendar OAuth 2.0** (`src/updater.rs`, `src/calendar.rs`, `src/calendar_types.rs`, `src/config.rs`, `src/ui/settings.rs`): Added periodic ETag-cached GitHub Release polling (`spawn_release_listener`) and Google OAuth 2.0 loopback sign-in for Calendar.

---

## [0.3.2] - 2026-11-30

### Changed
- **Notification Sound:** The bundled alert tone is now `assets/new-notification.mp3` on Windows and Linux; Settings text points to the new file and the runtime cache refreshes automatically by asset size.
- **Lyrics Volume Control:** The volume slider in the expanded Music card is now a pill button; clicking it opens a floating volume slider anchored above the button. Clicking the button again or outside the popup closes it.

### Measured
- `cargo test --offline` **101 passed**, `cargo fmt --all -- --check` and `cargo clippy --offline --all-targets -- -D warnings` clean. Wayland release measurements (`/proc/<pid>/smaps_rollup`, 6s settle, `--release`, 4 samples): overlay `--demo` `19,328–20,816 kB` RSS / `15,460–17,230 kB` PSS, Settings `--settings` `22,944–23,248 kB` RSS / `16,206–16,518 kB` PSS. The `< 10 MB` total-RSS target remains unmet; Settings RSS is higher than v0.3.1 in this host sample despite a smaller embedded sound asset. Windows RSS/Pss and NSIS output cannot be validated from this Linux host.

## [0.3.1] - 2026-11-30

### Added
- **Split Album Cover Settings:** Settings → Lyrics now has separate `Album cover color` and `Album cover image` toggles; existing configs that had the combined option enabled keep both on.

### Changed
- **Pill-Only Auto Width:** `auto_width` now resizes only the idle lyrics pill; expanded cards stay at `expanded_width` on Windows and Linux.
- **Whole Shaped Progress:** `slider_shape` now tiles across the full song progress bar (played and unplayed cells) instead of styling only the hover knob.
- **Inline NEW Badges:** `NEW` chips now sit beside their individual setting rows instead of card titles.
- **Lower Memory Profile:** Release builds use `opt-level = "z"` and the native Settings window starts at `600×400` on Windows and Linux.

### Measured
- `cargo test --offline` **100 passed**, `cargo fmt --all -- --check` and `cargo clippy --offline --all-targets -- -D warnings` clean. Wayland release measurements (`/proc/<pid>/smaps_rollup`, 4s settle, `--release`): overlay `--demo` `20,764 kB` RSS / `16,489 kB` PSS (`10,564 kB` Private_Clean, `5,180 kB` Private_Dirty), Settings `--settings` `19,240 kB` RSS / `14,246 kB` PSS (`8,048 kB` Private_Clean, `4,148 kB` Private_Dirty). The `< 10 MB` total-RSS target remains unmet because mapped executable/rodata pages dominate; Windows RSS/Pss and NSIS output cannot be validated from this Linux host.

## [0.3.0] - 2026-11-30

### Added
- **Pill Layout Swap:** New Settings → Display toggle moves the animated mascot to the album-badge slot and the cover art to the opposite end of the lyrics pill on Windows and Linux.
- **Windows Launch Checkbox:** The NSIS finish page now offers an unchecked "Launch LIDI" option after installation.
- **Settings Overview Icon:** Every Settings tab preview now uses the mascot-derived 256px PNG instead of six unrelated screenshots, cutting embedded/decoded image weight.

### Changed
- **Album Cover Background:** The existing album-art option now tints the idle/lyrics pill with the cover's dominant color while keeping the cover image behind expanded lyrics.
- **Progress Slider Shape:** `slider_shape` now styles the song progress knob in the Music card; the bottom tab dot dock uses plain circles again.
- **Controls & Screenshot Tabs:** Rebuilt as minimalist bento galleries with two large controls panels, a vertical brightness slider, a tap-to-open vertical volume popup, and icon-only capture/record tiles.
- **Settings Card Headers:** Card badges moved under titles as subtitles, with compact `NEW` chips for newly reworked options; each card keeps its explanatory overview text.
- **Auto Width:** The idle lyrics pill now tracks lyric length more closely (180–420px instead of 255–340px) in addition to the expanded Music card.
- **Release Metadata & Packaging:** Version bumped **`0.2.9 -> 0.3.0`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Fixed
- **Late Windows Album Art:** SMTC thumbnails that arrive after the first poll now emit a fresh media event instead of staying hidden for the whole track.

### Measured
- `cargo test --offline` **98 passed**, `cargo fmt --all -- --check` and `cargo clippy --offline --all-targets -- -D warnings` clean. Wayland release measurements (`/proc/<pid>/smaps_rollup`): overlay `--demo` `22,068 kB` RSS / `17,531 kB` PSS (`12,436 kB` Private_Clean, `4,496 kB` Private_Dirty), Settings `--settings` `18,560 kB` RSS / `14,092 kB` PSS (`8,616 kB` Private_Clean, `4,036 kB` Private_Dirty). The `< 10 MB` total-RSS target remains unmet; Windows RSS/Pss and NSIS output cannot be validated from this Linux host.

## [0.2.9] - 2026-11-29

### Added
- **Automatic Width:** New Settings → Display toggle animates the island width to follow changing music titles and lyrics on Windows and Linux, bounded to keep the card usable and the Windows transparent canvas large enough.

### Changed
- **App Icon:** The bundled mascot PNG is now the tray, viewport, AppImage, and AUR icon; Windows NSIS installer/uninstaller, shortcuts, installed icon, and native Settings window use a generated ICO from the same artwork.
- **Album Art Scope:** Settings now offers a single "Album art as lyrics background" toggle for the expanded Music tab; compact/idle pill cover art and pill gradient options were removed.
- **Release Metadata & Packaging:** Version bumped **`0.2.8 -> 0.2.9`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Fixed
- **Recording in Fullscreen:** Active recording now bypasses the fullscreen auto-hide gate, so the island stays expandable while the recorded app is foregrounded on Windows and Linux.

### Measured
- `cargo test --offline` **98 passed**, `cargo fmt --all -- --check` and `cargo clippy --offline --all-targets -- -D warnings` clean. Wayland release measurements (`/proc/<pid>/smaps_rollup`): overlay `--demo` `25,204 kB` RSS / `20,386 kB` PSS (`18,844 kB` Private_Dirty), Settings `--settings` `17,664 kB` RSS / `13,634 kB` PSS (`3,968 kB` Private_Dirty). The `< 10 MB` total-RSS target remains unmet; Windows RSS/Pss cannot be measured from this Linux host.

## [0.2.8] - 2026-11-29

### Fixed
- **Windows Release Clippy Gate:** `src/controls.rs` now marks the Linux-only `parse_percent_token` helper as dead-code-allowed on every non-Linux build, including Windows `cargo test --all-targets`. The `v0.2.7` Windows job failed only on this `-D warnings` error; Linux tests and clippy were already clean.
- **Release Metadata & Packaging:** Version bumped **`0.2.7 -> 0.2.8`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Measured
- `cargo test --offline` **96 passed**, `cargo fmt --all -- --check` and `cargo clippy --offline --all-targets -- -D warnings` clean. Wayland release measurements (`/proc/<pid>/smaps_rollup`): overlay `--demo` `25,608 kB` RSS / `21,601 kB` PSS (`4,900 kB` Private_Dirty), Settings `--settings` `17,956 kB` RSS / `14,179 kB` PSS (`3,936 kB` Private_Dirty). The `< 10 MB` total-RSS target remains blocked by executable/font `Private_Clean` pages; Windows RSS/Pss cannot be measured from this Linux host.

## [0.2.7] - 2026-11-29

### Added
- **Quick Controls & Capture Tabs:** New `Controls` and `Screenshot` overlay tabs backed by the asynchronous `src/controls.rs` worker: system volume/mute, brightness with a large Android-style pill slider, Wi‑Fi / Bluetooth / audio-output lists that expand on click, night light, region/fullscreen screenshots, and fullscreen/area recording with microphone and output-audio toggles.
- **Slider Shapes:** Sixteen selectable bottom-slider dot shapes (`Pixel`, `Google`, `Heart`, `Comet`, `Hearts`, `Wave`, `Star`, `Diamond`, `Bolt`, `Circle`, `Ring`, `Spark`, `Bubble`, `Flame`, `Leaf`, `Crown`) rendered through one shared painter on Windows and Linux.
- **Album Art Options:** Settings toggles for showing album cover in the compact/idle pill and for using the current album image as the compact lyrics background; music tab now includes an inline volume slider.
- **Settings Polish:** Settings overview headers now show per-tab preview images while keeping the descriptive text, and Settings → About restores a static contributor-name list with no commit counts.

### Changed
- **Timer Layout:** Pomodoro tab now uses a hollow donut chart with time/phase on the left and Start/Pause, Reset, and Skip on the right.
- **Release Metadata & Packaging:** Version bumped **`0.2.6 -> 0.2.7`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Measured
- `cargo test --offline` **96 passed**, `cargo fmt --all -- --check` and `cargo clippy --offline --all-targets -- -D warnings` clean. Wayland release measurements (`/proc/<pid>/smaps_rollup`): overlay `--demo` `25,404 kB` RSS / `21,045 kB` PSS (`4,988 kB` Private_Dirty), Settings `--settings` `17,708 kB` RSS / `13,861 kB` PSS (`3,940 kB` Private_Dirty). The `< 10 MB` total-RSS target remains blocked by executable/font `Private_Clean` pages; Windows RSS/Pss cannot be measured from this Linux host.

### Known Limitations
- Windows area recording falls back to fullscreen `gdigrab` capture until the Graphics Capture API is wired in; Windows output-audio capture depends on a `Stereo Mix`/virtual-cable device. Both are marked as `shortcut:` comments in `src/controls.rs`.

## [0.2.6] - 2026-11-29

### Fixed
- **Windows GitHub Release Build Errors (`src/updater.rs`, `src/platform/light.rs`, `src/platform/windows_settings.rs`)**:
  - Guarded `std::path::PathBuf` import in `src/updater.rs` with `#[cfg(target_os = "linux")]` so Windows builds pass `-D unused-imports`.
  - Passed `HEAP_FLAGS(0)` to `HeapCompact` in `src/platform/light.rs`.
  - Replaced deprecated `egui::Id::new(...)` with `egui::Id::unique(...)`, replaced manual range checks with `(0..n).contains(...)` / `u64` area comparison, and used concrete `std::ptr::from_ref(&corner).cast::<c_void>()` in `src/platform/windows_settings.rs`.

### Changed
- **GitHub Release CI Error Gate (`AGENTS.md` §8)**: Added standing rule requiring checking `.github/workflows/release.yml` status before starting new requests and fixing any release CI failure before running new tasks.
- **Release Metadata & Packaging**: Version bumped **`0.2.5 -> 0.2.6`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

---

## [0.2.5] - 2026-11-29

### Changed
- **Settings About -> Changelogs Viewer (Windows & Linux)** (`src/ui/settings.rs`, `src/ui/icons.rs`): Replaced the multi-branch git commit history list in Settings → About with a dedicated **Changelogs** viewer showing embedded release notes with **Latest**, **All Versions**, and per-version selector filters plus color-coded section badges (`Added`, `Changed`, `Fixed`, `Measured`).
- **Release Metadata & Packaging**: Version bumped **`0.2.4 -> 0.2.5`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Removed
- **Git Commit Embedding Build Script** (`build.rs`, `src/git_info.rs`, `src/main.rs`): Removed `build.rs` git commit crawler, embedded commit arrays, and GitHub commit/branch sync code to simplify builds and reduce static binary/heap overhead.

### Measured
- `cargo fmt --all -- --check`: clean; `cargo test --offline`: **90 passed, 0 failed**; `cargo clippy --all-targets -- -D warnings`: clean; `cargo build --release --locked`: clean.
- Live Wayland (`wayland-1`) `--release` RAM (`/proc/<pid>/smaps_rollup`): overlay `--demo` idle **23,164 kB (`22.62 MB`) RSS / 18,446 kB (`18.01 MB`) PSS** (`4,792 kB` `Private_Dirty`); `--settings` **19,316 kB (`18.86 MB`) RSS / 14,232 kB (`13.90 MB`) PSS** (`3,836 kB` `Private_Dirty`). Target `< 10 MB` total RSS remains blocked on `Private_Clean` executable/font mmap pages while `Private_Dirty` stays `< 5 MB`. Windows build/RAM handled via CI (`.github/workflows/release.yml`).

---

## [0.2.4] - 2026-11-29

### Added
- **Notification Sound (`assets/notification.mp3`, `src/sound.rs`, `src/config.rs`, `src/ui/mod.rs`)**: Embedded notification chime with `notification_sound` toggle (Windows via Win32 `mciSendStringW`, Linux via `pw-play`/`paplay`/`mpg123`/`ffplay`/`mpv`/`gst-play-1.0` fallback on a `128 KiB` stack thread).
- **Auto-Update Checker & Installer via GitHub Releases (`src/updater.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`, `src/platform/{wayland_layer,windows_overlay}.rs`)**: Startup/manual update check against `Zahwan316/liebert-dynamic-island` GitHub Releases, interactive update alert banner inside Compact & Expanded notification views (`Update` / release notes / `auto_update` toggle in Settings), and platform asset downloader/launcher (`.AppImage`/`.tar.gz` on Linux; `-setup.exe`/`.zip` on Windows).
- **Gooey Drop Notification Animation (`src/ui/mod.rs`)**: Sculpted horizontal slice mesh (`build_gooey_drop_surface_mesh`) giving incoming notification popups a smooth liquid pinch-and-drop reveal inside the fixed surface bounds.
- **Interactive Bottom Slider Dots (`src/ui/mod.rs`)**: Centered bottom pill dot bar (`draw_bottom_slider_dots`) in Expanded mode that smoothly expands on hover into clickable tab icons across all enabled tabs.
- **Hover Dwell & Tab Switch Delays (`src/config.rs`, `src/state.rs`, `src/ui/mod.rs`)**: Configurable `hover_delay_ms` (default `200 ms`, `0..=3000 ms`) when dwelling on the pill and `tab_switch_delay_ms` (default `120 ms`, `0..=600 ms`) when switching expanded tabs.
- **Settings Overviews & All-Branch Commit History (`src/ui/settings.rs`, `build.rs`, `src/git_info.rs`, `.github/workflows/release.yml`)**: Concise inline overview descriptions under every control across all Settings tabs; About tab embeds commit history for Owner (`Zahwan316`) and Contributor (`Gjenius20 / Zjen`) across all branches (`git log --all` with `fetch-depth: 0` in CI) plus optional live `"Sync GitHub"` multi-branch refresh.

### Changed
- **Mascot Play Animation (`src/ui/icons.rs`, `src/ui/mod.rs`)**: `mascot_music_motion` holds calmly (`1.25 s`) when music starts playing and between phrases before snapping left/right, and **only the eyes** rotate (`paint_mascot_inner` around `eye_pivot`) while equalizer bars remain upright and unrotated.
- **Borderless Responsive Windows Settings & Cross-OS Responsive Layout (`src/platform/{windows_settings,wayland_settings}.rs`, `src/ui/{settings,settings_eframe}.rs`)**: Removed the native Windows titlebar and OS border (`WS_POPUP | WS_THICKFRAME`, `WM_NCCALCSIZE`, `WM_NCACTIVATE`, `WM_NCHITTEST` edges/drag, `DWMWA_WINDOW_CORNER_PREFERENCE`, `DWMWA_BORDER_COLOR = DWMWA_COLOR_NONE`, work-area centering, `WM_DPICHANGED`) with sleek custom Minimize/Maximize/Close controls (`32 pt` header), lowered minimum viewport to `380x340`, switched sidebar to a scrollable horizontal pill bar below `580 px`, wrapped bento columns below `480 px`, and constrained slider/button rows for narrow viewports.
- **Release Metadata & Packaging**: Version bumped **`0.2.3 -> 0.2.4`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}` (also synced AUR source tag to `v0.2.4`), `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Fixed
- **Center Alignment Between Headers & Content (`src/ui/mod.rs`)**: Centered Expanded headers across the full `content_rect` symmetric bounds, centered Home gallery grid slack (`grid_x_offset`), centered System donut row and bottom action buttons, centered Battery Settings button, and centered track Title/Artist beneath centered Album Art on the Music tab.
- **Notification Readability & Card Layout (`src/ui/mod.rs`)**: Added luminance-lifted `readable_brand_color` badges and high-contrast `notif_body_color32` body text, enlarged compact notification bounds (`316*s` min width, `70*s` height, 2-line wrapped body), enlarged Notifications tab cards (`62*s` height), and improved swipe-to-dismiss spacing.

### Measured
- `cargo fmt --all -- --check`: clean (`exit 0`).
- `cargo test --offline`: **90 passed, 0 failed**; `cargo clippy --all-targets -- -D warnings`: clean.
- Live Wayland (`wayland-1`) `--release` RAM (`/proc/<pid>/smaps_rollup`):
  - Overlay `--demo`: active `24,016 kB` RSS / `19,758 kB` PSS (`4,732 kB` Private_Dirty); settled idle `24,164 kB` RSS / `19,929 kB` PSS (`4,880 kB` Private_Dirty).
  - Settings `--settings`: `19,504 kB` RSS / `14,906 kB` PSS (`3,872 kB` Private_Dirty).
  - Target `< 10 MB` total RSS is **not yet met** on Linux total mapped RSS/PSS due to monolithic `Private_Clean` executable/font pages (`13.8 MB` overlay / `8.85 MB` settings), though `Private_Dirty` heap usage stays `< 5 MB`. Note: Windows `.exe`/NSIS installer and Windows runtime RAM were not built or measured locally because the Linux host lacks `makensis`, `x86_64-w64-mingw32-gcc`, and an active Docker daemon (built by `.github/workflows/release.yml` on tag push).

---

## [0.2.3] - 2026-11-29

### Fixed
- **Windows Hover Lag** (`src/platform/windows_overlay.rs`, `src/ui/soft_render.rs`, `src/ui/mod.rs`):
  - Throttled `WM_MOUSEMOVE` redraws to `16 ms` (~60 FPS) when settled (`pointer_dirty` vs `urgent_redraw`) and skipped redundant `pt_dst`/`sz` updates in `UpdateLayeredWindow` when window geometry has not changed.
  - Added `SoftCanvas::rasterize_aa_quad` for axis-aligned quads (solid fills, 1D vertical gradient row-sampling for `music_bg_grad`, and row-hoisted 2D sampling for font glyphs & album art), plus a `dst[3] == 0` fast path in `blend_premul_over`.
  - Switched `acrylic_grain_tile` to `TextureOptions::NEAREST` to avoid 4-tap bilinear filtering on noise grain.

### Changed
- Enabled `opt-level = 2` in `[profile.release]` (`Cargo.toml`) for LLVM loop vectorization in `SoftCanvas` pixel loops.
- Release metadata and User-Agent strings bumped to **`0.2.3`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Measured
- `cargo test` **72 passed**, `cargo clippy --all-targets -- -D warnings` clean, `cargo build --release` clean.
- Windows release RAM (`Get-Process`): overlay `--demo` **39.04 MB WorkingSet / 13.78 MB Private**; `--settings` **17.82 MB WorkingSet / 5.74 MB Private**. Target `< 10 MB` is met on Settings Private Bytes, not yet on WorkingSet or Overlay Private Bytes.

---

## [0.2.2] - 2026-11-29

### Fixed
- **Windows Hover Opening Stuttering** (`src/platform/windows_overlay.rs`, `src/ui/soft_render.rs`):
  - Replaced quantized `SetTimer(8)` + `GetMessageW` blocking during active animations with `DwmFlush()` VSync pacing (with `8 ms` sleep fallback) and coalesced consecutive `WM_MOUSEMOVE` events.
  - Added `LayeredDib::ensure_capacity` + `SoftCanvas::rasterize_with_stride` so the Win32 DIB buffer is reused across expanding/collapsing frames without per-frame `CreateDIBSection` reallocations.
  - Optimized `SoftCanvas` (`rasterize_triangle` incremental edge stepping, scanline early-exit, opaque solid-color fast path, and `SoftTexture::sample` 1D vertical gradient fast path).
- **Ghosted / Shadowed Music Lyrics Font** (`src/ui/mod.rs`): Removed the two-pass horizontal `±spread` overdraw in `render_blurred_aligned_text` so inactive lyric lines render as a single crisp faded pass without double-vision ghosting.
- **Media Transport Button Alignment** (`src/ui/mod.rs`, `src/ui/icons.rs`): Replaced `ui.horizontal` with `ui.allocate_ui_with_layout(..., Layout::left_to_right(Align::Center), ...)` and `item_spacing.x = 0.0` + explicit equal `gap` spacing across `Shuffle`, `Previous`, `Play/Pause`, `Next`, and `Repeat`, and made `IconKind::Shuffle` horizontally symmetric.

### Changed
- Release metadata and User-Agent strings bumped to **`0.2.2`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Measured
- `cargo test` **71 passed**, `cargo clippy --all-targets -- -D warnings` clean, `cargo build --release` clean.
- Windows release RAM (`Get-Process`): overlay `--demo` **45.25 MB WorkingSet / 13.89 MB Private**; `--settings` **24.83 MB WorkingSet / 5.89 MB Private**. Target `< 10 MB` is met on Settings Private Bytes, not yet on WorkingSet or Overlay Private Bytes.

---

## [0.2.1] - 2026-11-28

### Added
- **Neck-Crack Rotate-X Nodding Music Animation (Windows & Linux)** (`src/ui/icons.rs`, `src/ui/mod.rs`): `MascotMusicMotion` now carries a signed `nod_x`/`pitch_x` beat signal; the mascot head rotates about the X axis a few degrees with a small vertical drop around a neck pivot while keeping EQ bars, cursor tracking, and natural blinking.
- **Theme Preset Dropdown in Settings (Windows & Linux)** (`src/config.rs`, `src/ui/settings.rs`): Eleven curated `ThemePreset` entries are selectable from a native `egui::ComboBox`, with live accent/material/border preview and a `Custom` fallback for hand-tuned colors.
- **Extended System Telemetry (Windows & Linux)** (`src/sysmon.rs`, `src/ui/settings.rs`, `src/ui/taskbar.rs`): CPU temperature, GPU temperature, GPU utilization, and VRAM used/total are sampled from sysfs/`nvidia-smi` on Linux and PDH/DXGI/WMI on Windows, cached with bounded intervals, and rendered in the System monitor plus Settings toggles.
- **Richer Tasks Visualization (Windows & Linux)** (`src/ui/settings.rs`, `src/ui/icons.rs`): The Tasks tab now renders a completion progress bar, per-task accent/done status stripes, ACTIVE/DONE badges, icon-based remove buttons, and a `pending · done` header badge.

### Changed
- **Lightweight Cross-Platform Module Split for RAM** (`Cargo.toml`, `src/calendar_types.rs`, `src/clock_light.rs`, `src/platform/light.rs`, `src/ui/fonts.rs`, `src/ui/settings_eframe.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`): `egui`/`epaint` are direct global dependencies, while `eframe`/`egui_glow` are now Linux/X11-only. Heavy calendar/clock types and font helpers were moved into small dedicated modules, Settings lazily scans device fonts only when the picker opens, and the Lyrics worker uses a `256 KiB` stack instead of the default.
- **Allocator Tuning at Startup** (`src/main.rs`, `src/platform/light.rs`): `configure_low_ram_allocator()` caps glibc arenas at 2 and lowers the mmap threshold to reduce retained heap pages.
- Release metadata and User-Agent strings bumped to **`0.2.1`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.

### Fixed
- **Linux Disk Usage Detection** (`src/sysmon.rs`): Capacity is aggregated from real mounted filesystems via `df`-style parsing (skipping pseudo filesystems) and cached independently of disk-activity toggles, so used/total storage is reported even when `taskbar_show_disk` is off.

### Measured
- `cargo test --offline` **83 passed**; `cargo fmt --all -- --check`, `cargo clippy --offline --all-targets -- -D warnings`, and Windows-target `clippy` (Docker `rust:slim` + MinGW) are clean.
- Release artifacts rebuilt: `Liebert_Dynamic_Island-0.2.1-x86_64.AppImage`, `liebert-dynamic-island-linux-x86_64.tar.gz`, `liebert-dynamic-island-windows-x86_64.zip`, `liebert-dynamic-island-windows-x86_64-setup.exe`, and `liebert-dynamic-island-aur-0.2.1.tar.gz`.
- Linux RSS/Pss (Docker `rust:slim`, Xvfb/Weston, release build): overlay `--demo` **10.52 MB RSS / 5.80 MB Pss**; Wayland `--settings` **15.15 MB RSS / 12.32 MB Pss**; X11 `--settings` **124.34 MB RSS** on the eframe/Glow path. The `< 10 MB` total-process target is **not yet met**; Windows RSS cannot be measured from this Linux host. See `docs/03 - Catatan Rapat & Keputusan.md` (ADR-033).

---

## [0.2.0] - 2026-11-27

### Added
- **Music-Playing Mascot Animation (Windows & Linux)** (`src/ui/icons.rs`, `src/ui/mod.rs`): When media playback is active, the idle mascot transforms its mouth into **3 animated vertical equalizer bars** (+ right accent dot), sways/nods gently left and right, and performs periodic **"yepii"** upward bounce pulses (`1.0x → 1.16x`) while keeping cursor eye-tracking, blinking, and glow active across the music pill, Mascot/Clock idle modes, and Home Clock tile.
- **Notification Countdown Bar Shrinking Toward Center (Windows & Linux)** (`src/state.rs`, `src/ui/mod.rs`): Active notification popups (`Compact`) display a colored timer bar at the bottom edge whose width shrinks symmetrically toward the horizontal center as auto-dismiss approaches (and pauses at full width when hovered/expanded).
- **Swipe-to-Dismiss Notifications (Windows & Linux)** (`src/ui/mod.rs`): Dragging/sliding any notification card horizontally inside the `Notifications` tab reveals a red delete indicator and dismisses/removes the item cleanly.
- **`Glassmorphism` Material & Improved Glass Legibility (Windows & Linux)** (`src/config.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`): Added a 5th background material option (`Glassmorphism`) featuring ambient dual-orb bloom, dark contrast scrims, top specular sheen, and luminous rim borders. Raised glass opacity floors (`178–224`) and boosted `text_color32()` / `muted_color32()` brightness across `Acrylic`, `Frosted Glass`, `Liquid Glass`, and `Glassmorphism` so text remains sharp on light wallpapers.
- **GitHub Contributors in Settings → About** (`src/ui/settings.rs`): Listed repository contributors (`Zahwan316` · 34 commits, `Gjenius20` / `Zjen` · 8 commits).
- **Release Automation & Versioning Rules** (`AGENTS.md`, `CHANGELOG.md`): Added semver carry-over rule (`0.2.0`) and `dev-main` → `main` changelog + GitHub Releases workflow rule.

### Changed
- Bumped release metadata and User-Agent strings to **`0.2.0`** across `Cargo.toml`, `Cargo.lock`, `scripts/build-appimage.sh`, `installer/windows/installer.nsi`, `packaging/aur/{PKGBUILD,.SRCINFO}`, `src/platform/linux.rs`, `src/lyrics.rs`, and `README.md`.
- Rebuilt and verified release artifacts (`Liebert_Dynamic_Island-0.2.0-x86_64.AppImage`, `liebert-dynamic-island-linux-x86_64.tar.gz`, `liebert-dynamic-island-windows-x86_64.zip`, `liebert-dynamic-island-windows-x86_64-setup.exe`, `liebert-dynamic-island-aur-0.2.0.tar.gz`) with `cargo test --offline` **80 passed** and clean Linux + Windows-target `clippy`.

### Fixed
- **Wrong Lyrics Displayed on Track Playback / Tab Open (Windows & Linux)** (`src/lyrics.rs`, `src/ui/mod.rs`): Included 5-second duration buckets in `RawCacheKey` and `EnrichedCacheKey` so initial `duration = 0` lookups do not poison exact-duration matches; enforced strict title/artist/duration (`±25 s`) verification via `lrc_candidate_matches()` and `call_lrclib_get()`; immediately reset lyrics to `Loading` on track changes and validated case-insensitive `(artist, title)` match on `LyricsLoaded` and `apply_snapshot`.
- **Hide Website Names in Brave Notifications (Windows & Linux)** (`src/state.rs`, `src/platform/windows.rs`): Added `is_brave_app()`, `is_web_origin_line()`, and `strip_brave_origin_from_text()` to remove origin domains (such as `web.whatsapp.com`, `youtube.com`, `via chat.openai.com`) emitted by Brave on Linux D-Bus and Windows WinRT.

---

## [0.1.13] - 2026-11-27

### Added
- **Mascot Blink & Element Glow (Windows & Linux):** Added natural ~170 ms eye blink scheduling and dual-pass white glow halos (`paint_mascot_fx`).
- **App Icons & Independent Left-Aligned `Notifications` Tab:** Extracted 28×28 RGBA app icons on Linux D-Bus/desktop/hicolor themes and Windows WinRT `AppDisplayInfo::GetLogo`; added `NOTIFICATIONS` history tab (max 30 items) with inline `Popups`, `DND`, `Test`, `Clear`, and `Settings` actions, strictly left-aligned independent of `text_align`.
- **Interactive Month Calendar Component:** Split `CALENDAR` tab into a 7-column clickable month grid (today ring, selected day pill, event dots) and day/upcoming event list.
- **System Monitor Vector Icons & Settings `About` Tab:** Added `Cpu`, `Memory`, `Disk`, `ArrowDown`, and `ArrowUp` vector icons; added `SettingsTab::About`.
- **Glass Surface Materials (`Solid`, `Acrylic`, `Frosted Glass`, `Liquid Glass`):** Styled pill/expanded/notch surfaces and Settings backdrop.

### Changed
- Rewrote Home `Overview` tab using deterministic explicit-`Rect` geometry (`4×2` Gallery Grid) eliminating nested layout overlap.
- Removed the border line between expanded header and content, and switched expanded header labels and clocks to lightweight Latin Bold fonts (`mmap`).

---

## [0.1.12] - 2026-11-27

### Fixed & Changed
- Sanitized HTML/XML tags (`<a href=...>`, `<br/>`, escaped entities) from WhatsApp Web and browser notifications across Windows WinRT and Linux D-Bus.
- Redesigned Home tab into symmetric `Gallery Grid` tiles and enabled `lto = "fat"` + `opt-level = "z"` + 1× SHM Settings pool allocation (Linux Wayland RAM down to `16.94 MB RSS` Settings / `18.85 MB RSS` Demo).

---

## [0.1.11] - 2026-11-27

### Added & Fixed
- Added cursor-tracking idle Mascot (`IdleDisplayMode::Mascot` + `show_idle_mascot`), Bento Grid Home & Settings UI, pure-CPU `SoftCanvas` Settings windows (Wayland `wl_shm` + Windows `BitBlt`), `memmap2` font sharing, and fixed karaoke double-blend white flicker (`Paint` clip separation + MPRIS2 jitter suppression).

---

## [0.1.5] – [0.1.10] - 2026-11-27

### Highlights
- **v0.1.10:** Uniform expanded width, removed top gap, 180 ms tab slide/fade animations, softer gradient washes, font `Arc` sharing.
- **v0.1.9:** Added `IdleDisplayMode::Battery` and side-arrow content gutters.
- **v0.1.8:** Added per-user OS autostart (HKCU Run / XDG `.desktop`), animated `Battery` tab, donut CPU/RAM/Disk charts, cross-mount disk aggregation, and Linux D-Bus passive `BecomeMonitor` fallback.
- **v0.1.7:** Minimal expanded header, side chevron controls, explicit desktop battery status, and Linux Docker NSIS installer packaging.
- **v0.1.5 – v0.1.6:** Native `/proc` & sysfs System/Battery tabs, keyboard Left/Right navigation, restored 2-column Music card with hash-keyed 2048 px album art decoding.

---

## [0.1.1] – [0.1.4] - 2026-11-26

### Highlights
- **v0.1.4:** Fixed Windows NSIS staging paths and Windows `clippy` cleanliness in CI.
- **v0.1.3:** Auto-sizing centered idle clock, exact `TextAlign` alignment across pill/expanded layouts, `LyricsBold` font family, and blurred full-lyric context scroll.
- **v0.1.1 – v0.1.2:** Multi-player MPRIS2 tracking + `SetPosition` seek, LRCLIB duration calibration, offline Japanese/CJK/Arabic romanization (`kakasi` + `any_ascii`), and Spotify/data-URI/local cover fetching.

---

## [0.1.0] - 2026-11-25

### Initial Release Highlights
- Cross-platform Dynamic Island overlay for **Windows 10/11** and **Linux (Wayland `wlr-layer-shell` + X11 fallback)** built with Rust 2024 and CPU `SoftCanvas`.
- Real-time system notifications (WinRT `UserNotificationListener` & Linux D-Bus), `Idle ↔ Compact ↔ Expanded` spring animations, SMTC/MPRIS2 synced karaoke lyrics, Todo checklist, Pomodoro timer, Google Calendar `.ics`, IANA timezone clock, fullscreen auto-hide, and system tray controls.
