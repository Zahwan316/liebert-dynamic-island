# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Users

- **Primary:** Windows 10/11 and Linux (X11/Wayland) developers, power users, and minimalist desktop enthusiasts running multi-window or fullscreen workflows who want instant situational awareness without corner toast distraction or Electron bloat.
- **Secondary:** Casual desktop users seeking an unobtrusive top-center Dynamic Island overlay for notifications, media/lyrics, quick system controls, timers, calendar, screenshots, and Discord voice controls.

## Product Purpose

Deliver an ultra-lightweight, native Rust top-center Dynamic Island HUD and companion native Settings window across Windows and Linux, keeping system notifications, playback/karaoke lyrics, schedules, system controls, capture tools, and voice controls immediately accessible without stealing active focus or consuming heavyweight RAM.

## Positioning

True cross-platform native Rust execution (`eframe`/`egui` + platform GDI/`wl_shm`/WinRT/D-Bus) targeting sub-10 MB runtime memory and sub-150 ms notification latency with borderless matte surfaces, per-OS hardware controls, and dual Dark/Light theming (50 presets + user custom themes), free of WebView/Electron overhead or telemetry.

## Operating Context

- Desktop overlay anchored top-center (`Idle` pill/notch -> `Compact` alert -> `Expanded` multi-tab surface) hovering or morphing seamlessly without taskbar clutter or focus theft.
- Local-first configuration (`config.toml`), manual OS listeners (`IUserNotificationListener` / `org.freedesktop.Notifications` / MPRIS / BlueZ / PipeWire / `nmcli` / Win32 WLAN), and zero persistent notification logging.

## Capabilities and Constraints

- **Overlay & Windowing:** Windows 10/11 (`WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`, Win32 `UpdateLayeredWindow` / GDI Settings) and Linux X11/Wayland (`wl_shm` + native Settings), DPI scaling, fullscreen/idle auto-hide, notch dock mode.
- **Interactive Modules:** System notifications (`Compact` + `Expanded` + Inbox), Music & synchronized karaoke lyrics (keeping the two-column artwork/transport + lyrics layout, adding configurable album cover blur when album art background is enabled and faithful `SliderShape` progress bar styling), Calendar (`.ics`/Google Calendar), Pomodoro Timer, System Controls (Brightness, Volume, Mute, Night Light, Wi-Fi modal, Bluetooth modal, Audio Output modal), Screenshot & Screen Recording, Discord RPC voice HUD, Todo, Battery, and System monitor.
- **Hard Constraints:** Zero component borders (`Stroke::NONE` matte depth hierarchy), preserve existing user Dark/Light & custom preset system, keep Settings Overview/Todo/System/Battery intact apart from the new Lyrics blur setting, maintain strict `< 10 MB` RAM budget goal and zero clippy warnings.

## Brand Commitments

- **Liebert Dynamic Island:** Borderless matte pill and card architecture honoring user-selected `bg_color`, `accent_color`, `text_color`, `theme_mode` (Light/Dark), and optional `album_art` ambiance.
- **Motion Discipline:** Critically damped/smooth easing springs and crisp 150–260 ms sheet/modal transitions without bouncy overshoot clutter.

## Evidence on Hand

- Product requirements in `docs/PRD-LiebertDynamicIsland-MVP.md`
- Architecture, backlog, decisions, and dev logs in `docs/00..04`
- Native Rust implementation in `src/{main,config,controls,lyrics,media,discord,calendar,platform/*,ui/*}.rs`

## Product Principles

1. **Speed and lightness first:** Native compilation, minimal allocations, tight RAM discipline under 10 MB target.
2. **Focus preservation:** Top-center ergonomic glanceability; dismiss or act without losing window focus.
3. **Borderless tonal hierarchy:** Separation comes from calibrated surface luminosity steps, padding, and alignment rather than stroke outlines.
4. **Honest hardware integration:** Every control button reflects real Windows/Linux OS state and executes directly without dead stubs.
5. **User palette sovereignty:** Every redesigned screen adapts gracefully across Light mode, Dark mode, 50 curated presets, custom themes, and album-art tinting.
