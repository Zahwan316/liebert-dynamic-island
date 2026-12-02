---
version: 2
slug: "src-ui-mod-rs"
primary_target: "src/ui/mod.rs"
related_targets: ["src/ui/settings.rs","src/config.rs","src/controls.rs","src/discord.rs","src/sysmon.rs","src/tz.rs","src/lyrics.rs"]
---

# Surface Brief: Liebert Dynamic Island HUD & Controls

- **Mode:** Operate (primary utility overlay HUD across Pill notifications, System/FPS idle pill, Expanded alerts, Grouped Notifications, 2-column Tasks, Calendar, Timer, Controls + modal, Screenshot, Discord) + Atmospheric Media stage inside Music & Lyrics (8 configurable layouts + black lyrics background option).
- **Target:** `src/ui/mod.rs`, `src/ui/settings.rs`, `src/config.rs`, `src/controls.rs`, `src/discord.rs`, `src/sysmon.rs`
- **Visitor / User:** Windows 10/11 & Linux (X11/Wayland) developers, gamers, and desktop enthusiasts glancing at top-center HUD without leaving their active task.
- **User Confirmed Choices:**
  - Product scope & constraints preserved from `PRODUCT.md` and `DESIGN.md` (`Asymmetric Precision HUD`, zero-stroke depth separation, tabular monospace numbers, adaptive accent contrast).
  - System Idle Pill: compact `CPU · RAM` on desktop idle; automatically expands to live `FPS`, `AVG`, `MIN/MAX`, and `Frametime (ms)` HUD when playing a game.
  - Exclude Fullscreen Apps: per-app selection from running/detected apps + manual entry in Settings, plus quick `"Keep island visible in games"` toggle.
  - Task Tab Redesign: 2-column Operate layout with left progress ring + inline quick-add input + filters, and right interactive task deck.
  - Notification Tab: grouped expandable stacks by application with swipe-to-dismiss and per-group actions.
  - Lyrics Customization: 8 selectable layout options (including Default 2-column split) and dedicated black lyrics background toggle in Settings.
  - Discord Integration: bidirectional Local IPC + auto-link + OAuth2 Login (`Sign in with Discord`) across Windows & Linux.
  - RAM Optimization: target `< 10 MB` RSS/PSS by eliminating `chrono-tz` / `kakasi` binary bloat, lazy-loading heavy symbol/emoji/changelog assets, and shrinking idle SHM/canvas buffers.

## Direction contract

THESIS: Every surface inside the top-center pill operates like a precision tactile hardware module rather than a web dashboard squeezed into a box—eschewing generic rounded-border boxes, uniform icon-heading cards, and decorative sidebars in favor of calibrated matte tonal steps, asymmetric hero anchors, and hardware-honest controls.

OWN-WORLD: Borderless matte obsidian and porcelain neutrals tinted by user theme (`Dark`/`Light`, 50 presets, custom themes) and single semantic accent, zero-stroke depth separation, tabular monospace readouts (`MM:SS`, `FPS`, `ms`, countdowns, `%`), uniform stroke vector icons (`paint_icon`), configurable blurred/black lyrics backdrop across 8 Music layouts, and `<10 MB` low-memory engineering.

STORY: Incoming alerts land gracefully inside a compact pill or split-column expanded notification and stack cleanly by app in the Inbox; the idle pill transforms seamlessly into a live gaming FPS/Frametime strip when a game runs; Music adapts across 8 layouts with optional blur or pure-black lyric readability; Tasks offers immediate 2-column inline capture and progress tracking; Calendar, Timer, Controls, Screenshot, and Discord auto-link + OAuth2 execute real OS actions cleanly on Windows and Linux.

FIRST VIEWPORT: Top-center notch/pill anchored cleanly (`~140..180px` desktop idle pill, expanding dynamically to `~300px` FPS gaming telemetry pill, `372x76` Compact alert, uniform Expanded card width), leading hero anchor on left with dense interactive action workspace on right, bottom pill dot rail for zero-shift tab navigation.

FORM: Asymmetric Precision HUD (user-confirmed extension inside established surface, seed:27a9d414cc7919a2).

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md validation, and RAM benchmark reporting.
