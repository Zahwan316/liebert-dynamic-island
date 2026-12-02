---
version: 1
slug: "src-ui-mod-rs"
primary_target: "src/ui/mod.rs"
related_targets: ["src/ui/settings.rs","src/config.rs","src/controls.rs"]
---

# Surface Brief: Liebert Dynamic Island HUD & Controls

- **Mode:** Operate (primary utility overlay HUD across Pill notifications, Expanded alerts, Calendar, Timer, Controls + modal, Screenshot, Discord) + Atmospheric Media stage inside Music & Lyrics.
- **Target:** `src/ui/mod.rs`, `src/ui/settings.rs`, `src/config.rs`, `src/controls.rs`
- **Visitor / User:** Windows 10/11 & Linux (X11/Wayland) developers and desktop enthusiasts glancing at top-center HUD without leaving their active task.
- **User Confirmed Choices:**
  - Product scope & constraints saved in `PRODUCT.md` (`Overview`, `Todo`, `System`, `Battery`, and Settings tabs outside `Lyrics` blur control stay intact; Lyrics keeps its two-column player + lyrics layout).
  - Notifications: Asymmetric Hero Split (`Compact` pill + `Expanded` alert).
  - Lyrics blur, shaped progress slider & Controls modal: Crisp Layered HUD (0–40px blur slider + adaptive contrast scrim in Settings, multi-shape progress rail with glowing active thumb, scale+slide open/close Controls modal + fully functional Windows/Linux actions).

## Direction contract

THESIS: Every surface inside the top-center pill operates like a precision tactile hardware module rather than a web dashboard squeezed into a box—eschewing generic rounded-border boxes, uniform icon-heading cards, and decorative sidebars in favor of calibrated matte tonal steps, asymmetric hero anchors, and hardware-honest controls.

OWN-WORLD: Borderless matte obsidian and porcelain neutrals tinted by user theme (`Dark`/`Light`, 50 presets, custom themes) and single semantic accent, zero-stroke depth separation, tabular monospace readouts (`MM:SS`, countdowns, `%`), uniform stroke vector icons (`paint_icon`), and configurable blurred artwork backdrop on the Lyrics card.

STORY: Incoming alerts land gracefully inside a compact pill or split-column expanded notification with instant Queue/Inbox/Dismiss triage; Music pairs crisp blurred cover ambiance and tactile shaped playback scrubbing with focused karaoke lines; Calendar, Timer, Controls (plus animated device sheets), Screenshot, and Discord execute real OS actions cleanly on both Windows and Linux.

FIRST VIEWPORT: Top-center notch/pill anchored cleanly (`~358x68..372x72` Compact alert, `468px+` uniform Expanded card width), leading hero icon/clock/timer anchor on left with dense interactive action workspace on right, bottom pill dot rail for zero-shift tab navigation.

FORM: Asymmetric Precision HUD (user-confirmed alongside seeded grounded operate direction, seed:27a9d414cc7919a2).

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
