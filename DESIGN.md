---
name: "Liebert Dynamic Island"
description: "Borderless matte native Rust desktop HUD for top-center notifications, synced lyrics, media playback, and hardware controls across Windows and Linux."
colors:
  primary: "#6ec3ff"
  primary-ink-light: "#1d4ed8"
  obsidian-base: "#101014"
  obsidian-surface: "#14151a"
  obsidian-surface-elevated: "#1c1e24"
  obsidian-text: "#f5f5f8"
  obsidian-muted: "#8e94a0"
  paper-base: "#f7f5f0"
  porcelain-surface: "#ffffff"
  porcelain-surface-elevated: "#eceff4"
  ink-strong: "#111318"
  ink-muted: "#646b78"
  amber-night: "#f0a848"
  crimson-alert: "#e2444c"
  emerald-break: "#56bc94"
typography:
  display:
    fontFamily: "Monospace, JetBrains Mono, ui-monospace"
    fontSize: "19.5pt"
    fontWeight: 600
    lineHeight: 1.1
  headline:
    fontFamily: "Inter, Segoe UI, Noto Sans, sans-serif"
    fontSize: "14.5pt"
    fontWeight: 700
    lineHeight: 1.25
  title:
    fontFamily: "Inter, Segoe UI, Noto Sans, sans-serif"
    fontSize: "11.5pt"
    fontWeight: 700
    lineHeight: 1.25
  body:
    fontFamily: "Inter, Segoe UI, Noto Sans, sans-serif"
    fontSize: "10.5pt"
    fontWeight: 400
    lineHeight: 1.35
  mono-label:
    fontFamily: "Monospace, JetBrains Mono, ui-monospace"
    fontSize: "9.2pt"
    fontWeight: 500
    lineHeight: 1.2
rounded:
  sm: "7px"
  md: "10px"
  lg: "14px"
  card: "22px"
  pill: "999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "20px"
  xxl: "24px"
components:
  pill-compact:
    backgroundColor: "{colors.obsidian-base}"
    textColor: "{colors.obsidian-text}"
    typography: "{typography.body}"
    rounded: "{rounded.pill}"
    width: "372px"
    height: "76px"
    padding: "7px 13px"
  card-expanded:
    backgroundColor: "{colors.obsidian-base}"
    textColor: "{colors.obsidian-text}"
    rounded: "{rounded.card}"
    width: "468px"
    padding: "2px 13px"
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.ink-strong}"
    typography: "{typography.title}"
    rounded: "{rounded.md}"
    height: "29px"
    padding: "6px 14px"
  button-secondary:
    backgroundColor: "{colors.obsidian-surface-elevated}"
    textColor: "{colors.obsidian-text}"
    typography: "{typography.body}"
    rounded: "{rounded.sm}"
    height: "24px"
    padding: "4px 12px"
  action-tile:
    backgroundColor: "{colors.obsidian-surface}"
    textColor: "{colors.obsidian-text}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "8px 10px"
  input-field:
    backgroundColor: "{colors.porcelain-surface-elevated}"
    textColor: "{colors.ink-strong}"
    typography: "{typography.body}"
    rounded: "{rounded.sm}"
    padding: "5px 8px"
  modal-sheet:
    backgroundColor: "{colors.obsidian-surface}"
    textColor: "{colors.obsidian-text}"
    rounded: "{rounded.lg}"
    padding: "10px"
---

# Design System: Liebert Dynamic Island

## Overview

**Creative North Star: "Asymmetric Precision HUD"**

Liebert Dynamic Island operates as a hardware-native micro-instrument anchored top-center above Windows 10/11 and Linux (X11/Wayland) desktops. Every surface obeys strict tonal discipline: zero decorative box outlines (`Stroke::NONE`), calibrated luminosity steps over dark obsidian and crisp porcelain neutrals, tabular monospace telemetry, and compact asymmetric split layouts where a focal left anchor (artwork, circular dial, notification emblem, vertical slider bank, month matrix, or hero capture pair) pairs with an interactive right control workspace.

Unlike floating dashboard widgets or web views, the island adapts seamlessly across user-chosen Dark and Light themes (`50` curated presets plus custom saved themes), optional top-screen notch docking, and configurable album-cover atmospheric blur (`0–40 px`) without losing crisp text contrast or blowing the sub-10 MB runtime memory budget.

**Key Characteristics:**
- Borderless matte elevation hierarchy separated by tonal tinting (`surface_tint`) rather than hairline strokes
- Asymmetric two-zone geometry in Notifications, Music/Lyrics, Timer, Calendar, Screenshot, Discord, and Controls
- Dual-polarity Dark Obsidian (`#101014`) and Light Porcelain (`#f7f5f0` / `#ffffff`) calibration with adaptive accent legibility (`readable_brand_color_for_bg`)
- Tactile custom vector iconography (`paint_icon`) drawn cleanly via smooth geometric curves and polygons without icon-font fallback drift
- Fluidly damped 150–260 ms spring/cubic transitions for pill expansion, tab switching, karaoke vocal wipe, and interactive device modal sheets

## Colors

The system pairs deep matte Obsidian and warm/porcelain Paper neutrals with a single user-configurable semantic accent (`#6ec3ff` default sky cyan) and restrained functional state colors.

### Primary
- **Sky Telemetry Cyan** (#6ec3ff): Primary active focus indicator across dark obsidian controls, active tab dots, focused media scrubbers, and primary CTAs; automatically steps down to rich ink-safe blue (**Cobalt Ink**, #1d4ed8) when rendered as accent text or iconography over Light Porcelain backgrounds via `readable_brand_color_for_bg`.

### Neutral
- **Obsidian Void** (#101014): Default dark island shell fill (`240` base alpha in pill/expanded modes) providing low-glare contrast against any wallpaper.
- **Obsidian Well** (#14151a): Recessed dark module surface for calendar month matrices, Discord member drawers, and inactive option wells (`surface_tint(false, 10..14)`).
- **Obsidian Lift** (#1c1e24): Hover and interactive secondary button fill (`surface_tint(false, 18..22)`).
- **Snow Crisp** (#f5f5f8): Primary headline and lyric ink on dark cards (`notif_body_color32` brightens body copy toward crisp readable white).
- **Slate Quiet** (#8e94a0): Muted metadata, timestamps, secondary subtitles, and disabled Discord voice states.
- **Paper Porcelain** (#f7f5f0): Warm porcelain ground for Light mode islands, paired with **Pure Surface** (#ffffff) Settings/modal lifts and **Porcelain Tint** (#eceff4) interactive tiles and password inputs.
- **Charcoal Ink** (#111318) & **Steel Muted** (#646b78): High-contrast Light mode typography and secondary metadata.

### Semantic Accents
- **Night Light Amber** (#f0a848): Warm screen-temperature toggle state in System Controls.
- **Record / Mute Crimson** (#e2444c): Audio mute toggle, screen recording active badge, and active Discord voice disconnection danger actions.
- **Break Emerald** (#56bc94) & **Long Break Cobalt** (#849ce0): Distinct Pomodoro break phase feedback and charging battery indicator (`#4cc476`).

### Named Rules
**The Zero-Stroke Layering Rule.** Never add `Stroke` borders around cards, buttons, pills, or Settings tiles. Establish separation solely through calibrated alpha-blended surface steps (`surface_tint(is_light, 10..28)`), spatial gaps (`4px`–`12px`), and subtle scrim contrast panels.
**The Adaptive Accent Contrast Rule.** Raw user accent colors (`#6ec3ff`, pastel presets, or sampled album art RGB) are approved for large fills, badges with `contrast_fg`, and active scrub trails, but text and small icons over light surfaces MUST pass through `readable_brand_color_for_bg`.

## Typography

**Display & Numeric Font:** `Monospace` (`JetBrains Mono` / platform system monospace fallback)
**Primary UI & Lyric Font:** System proportional UI stack (`Inter`, `Segoe UI`, `Noto Sans`) registered into both standard proportional and dedicated `"lyrics_bold"` families

**Character:** Compact geometric UI sans with tabular monospaced figures for timecodes (`MM:SS`), percentages, signal levels, and countdown pills so numbers never jitter horizontally during live ticking.

### Hierarchy
- **Display Timer** (`600`, `19.5pt`, line-height `1.1`): Centered countdown readout (`25:00`) inside the Pomodoro donut ring and Settings header titles (`17pt`).
- **Headline / Active Lyric** (`700`, `13.2pt`–`14.5pt`, line-height `1.25`): Active karaoke lyric line, Expanded notification headline, and active media track title.
- **Title / Section** (`700`, `10.5pt`–`11.5pt`, line-height `1.25`): Tab titles (`CONTROLS`, `MUSIC`, `TIMER`, `CALENDAR`, `SCREENSHOT`, `DISCORD`), modal headings, primary CTA label (`Start Focus`), and row titles.
- **Body** (`400`, `10pt`–`12pt`, line-height `1.35`): Compact and Expanded notification message copy, lyric translations (`10pt`–`10.5pt`), and instructional empty states.
- **Mono Label** (`500`, `8.6pt`–`9.8pt`, line-height `1.2`): Queue count pills (`+3 queued`), calendar countdown badges (`In 15m`), percentages (`78%`, `64%`), Wi-Fi percentages, and age stamps (`now`, `2m`).

### Named Rules
**The Tabular Lock Rule.** All dynamic numerical readouts (timer clock, media scrubber timestamps, calendar times, percentages, and completion counters) use monospace layout so ticking updates never cause sibling labels or buttons to shift sideways.

## Layout

Overlay chrome locks horizontally centered at the top edge of the primary display using a shared `4px` spatial rhythm (`SP_1 = 4px`, `SP_2 = 8px`, `SP_3 = 12px`, `SP_4 = 16px`, `SP_5 = 20px`, `SP_6 = 24px`).

- **Idle Mode:** Variable auto-sized pill (`92px`–`420px` width × `30px`–`44px` height depending on Clock, NextEvent, Mascot, or Lyrics preview mode).
- **Compact Notification:** Single horizontal split pill (`372px × 76px`) pairing a `38px` app emblem squircle on the left, 2-line wrapped message block (`31px` height cap preserving descenders) + single-line title/badge/age meta row in the middle, right queue count badge (`+N`), and full-width bottom timeout rail (`2.4px` tall).
- **Expanded Uniform Shell:** Every non-notification expanded tab shares one constant card width (`~468px` base scaled by `config.scale`) and outer padding (`13px` horizontal excluding notch ears, `2px` top inset) with `26px` left/right swipe-chevron gutters and a `22px` bottom dot dock so switching tabs never jumps sideways. Height adapts smoothly per tab (`142px` Active Notification, `208px` Screenshot, `220px` Timer, `224px` Calendar / Controls / Discord, `340px` Music & Lyrics).
- **Asymmetric Two-Zone Panels:**
  - **Expanded Alert:** `82px` hero icon + app/age/queue column left vs scrolling body + progress rail + `Inbox` / `Settings` / `Dismiss` dock right.
  - **Controls:** `29%` vertical dual slider column (`Brightness` + `Volume`) left vs 3-tier asymmetric right deck (`Wi-Fi` | `Bluetooth` split pills -> full-width `Audio Output` switcher bar -> 3-col `Night` / `Sound` / `Focus` utility pills).
  - **Screenshot:** `46%` `Capture` hero pair left (`Capture Area` accented primary + `Full Screen` secondary) vs `Recorder` 2×2 utility matrix right (`Rec Area`, `Rec Screen`, `Mic On`, `System Off`).
  - **Timer:** `40%` circular countdown donut dial left vs segmented `Focus`/`Break`/`Long` selector, cycle pips, full-width primary CTA button, and 3 utility actions (`Reset`, `Skip`, `+1m`) right.
  - **Calendar:** `45%` 7-column month matrix left vs chronological `Upcoming` agenda timetable with `[Sync]` action right.
  - **Discord:** `58%` active channel card + 2-row voice transport grid left vs `In Voice` live member drawer right.
  - **Music & Lyrics:** Preserved two-column split (`left_w ~ 43%` rounded artwork + title/artist + shaped scrub bar + transport + volume capsule, `right_w` scrollable karaoke lyrics inside a frosted/dimmed contrast zone positioned cleanly below the card header).

## Elevation & Depth

Surfaces rely primarily on matte tonal layering over hardware compositing (`RGBA` premultiplied `wl_shm` / `UpdateLayeredWindow` / `Glow`).

- **Recessed Wells (`surface_tint` 10–14):** Group secondary matrices (calendar grid, Discord member roster, slider tracks, unselected action rows).
- **Elevated Interactive Pills (`surface_tint` 16–28):** Indicate hover response and clickable buttons cleanly without outlines.
- **Blurred Atmospheric Media Layer (`is_music_card`):** When full-card album background is active, the raw artwork is bilinearly downsampled dynamically (`224px` down to `112px`), smoothed via a 3-pass clamped separable box blur (`0–40 px`), dimmed by a user-tuned contrast scrim (`0–85%`), and layered under a column-local right-side contrast backing (`68` dark / `110` light alpha) starting below the `MUSIC` header (`+32px` top inset) for crisp lyric readability.
- **Full-Card Modal Sheet (`render_controls_modal`):** Covers the full outer `card_rect` (honoring pill or concave notch ear paths) with a dark scrim (`118` light / `166` dark alpha modulated by `ease`) and elevates an opaque (`255` alpha) modal dialog tinted smoothly with the card's base hue over a soft ambient drop (`rgba(0,0,0,0.33)`). Opening animates via cubic ease-out (`180 ms`, scale `0.93 -> 1.0`, slide `+12px -> 0`), closing via smoothstep ease-in (`130 ms`).

## Shapes

- **Pill Ends (`999px` / half-height):** Idle clock/lyrics pills, timer focus switch thumbs, slider dot container, and progress track capsules.
- **Notch Concave Ears:** When `notch_dock_mode` is enabled, upper ears curve smoothly out of the top screen edge via `build_notch_surface_mesh` while lower corners retain configurable card rounding (`22px` default, `14px` in compact notch state).
- **Module Squircle (`14px`):** Notification hero emblem well and vertical Controls brightness/volume sliders (`tall_pill_slider` clip fill inside rounded track).
- **Interactive Action Row (`10px`–`11px`):** Screenshot rows, Audio Output bar, Utility pills, Primary `Start Focus` CTA, and Calendar event cards.
- **Compact Chips (`6px`–`8px`):** Countdown pills (`In 15m`), queue chips (`+2`), Wi-Fi password `Join`/`Cancel`, `Connect`/`Disconnect`, and Discord controls.
- **Shaped Media Progress Rails (`SliderShape::ALL`):** All 16 slider variants (`Pixel`, `Google`, `Heart`, `Comet`, `Hearts`, `Wave`, `Star`, `Diamond`, `Bolt`, `Circle`, `Ring`, `Spark`, `Flame`, `Leaf`, `Crown`) pair custom rail tracks (blocks, traveling sine wave, four-hue dots, heart stamps, rising bubbles, comet tail, lightning zig-zag, star glints, faceted diamonds, tapered flame) with a contrast-backed active thumb matching the card's true background color.

## Components

### Notification Pill & Expanded Hero Alert
Leading app emblem inside a single-fill tinted squircle with semantic status dot; zero nested semi-transparent halo layers.
- **Compact Shape:** Capsule (`999px` pill or `14px` notch), `372px × 76px`, `38px` well, `31px` max 2-line body clip.
- **Expanded Shape:** Card (`22px`), `468px × 142px`, `82px` hero left column + scrolling right body + `2.2px` progress rail + `Inbox` / `Settings` / `Dismiss` dock.

### Primary & Secondary Buttons
- **Shape:** `10px` radius for primary hero CTAs (`29px` height), `7px`–`8px` for compact inline buttons (`20px`–`27px` height).
- **Primary:** Full accent fill (`#6ec3ff` or user accent) paired with luminance-checked `contrast_fg(accent)`.
- **Disabled Voice State:** When Discord RPC is disconnected or idle outside a voice channel, transport buttons (`Mic On`, `Audio`, `Leave`, `Share Screen`, `Camera`) render non-interactive (`add_enabled(false)`) with calm neutral fill (`surface_tint 10`) and muted ink rather than active danger fills.

### Vertical Pill Sliders (`tall_pill_slider`)
- **Shape:** `14px` vertical rounded well (`48px–60px` wide × full panel height).
- **Fill:** Clipped inner fill harmonized with `bg_color` + `accent` (`24%`–`28%` mix), integrated subtle top grip bar inside the liquid level (no detached floating dash), clear top monospace readout (`78%`), and bottom vector `Sun` / `Volume` / `Muted` glyph.

### Animated Controls Sheet Modal (`Wi-Fi`, `Bluetooth`, `Audio Output`)
- **Backdrop:** Full `card_rect` dim scrim (`118–166` alpha, matching notch mesh when docked), blocking background hover/clicks cleanly (`ui.disable()`).
- **Sheet:** Opaque `255` alpha card (`14px` radius) containing header badge, On/Off toggle, Refresh spin action, Escape/Close button, inline secured-network password row (`TextEdit::singleline` styled with `surface_tint 16` fill for Light mode separation + `Join`/`Cancel`), and scrollable device rows.

### Custom Vector Iconography (`paint_icon`)
Uniform stroke/fill primitives in `src/ui/icons.rs`: trapezoidal acoustic `Volume` / `Muted` speaker with curved sound arcs, exact intersection-math crescent `Moon` mesh, U-cradle capsule `Microphone`, curved overhead `Headphones` arch, notched-crown `Discord` controller silhouette, smooth dual-arc `Wifi`, and crisp `Crop`, `Monitor`, `Record`, `Refresh`, `Settings`, `Timer`, `MusicNote`, `ChevronRight` glyphs.

## Do's and Don'ts

### Do:
- **Do** isolate all rounded card/pill depth via `surface_tint` matte luminosity steps (`10`–`28` alpha) and clean `4px`–`12px` spacing without borders.
- **Do** pass light-mode accent text, small icons, `+queued` counters, calendar countdowns, and `+1m` badges through `readable_brand_color_for_bg`.
- **Do** cover the entire outer `card_rect` (including notch ears when docked) with modal backdrop scrims and disable interactive background views underneath.
- **Do** synchronize Linux and Windows feature behavior honestly (saved-profile matching on Linux `nmcli` mirroring Windows WLAN profiles, Wayland `hyprsunset`/`wlsunset` Night Light).
- **Do** keep `SliderShape::Bolt` polygons free of slender acute miter triangles and sample `SoftCanvas` scanlines cleanly per row to prevent bottom-chord double-blending.

### Don't:
- **Don't** add `Stroke` outlines around panels, inputs, buttons, or tiles anywhere in overlay or Settings UI.
- **Don't** stack semi-transparent expanded halos behind rounded squircle emblems on `SoftCanvas` or place duplicate `[⚙]` Settings gears inside tab sub-headers alongside the global header gear.
- **Don't** leave destructive red button states (`Leave`, `Muted`, `Deaf`) visually enabled when Discord is not in an active voice channel.
- **Don't** paint identical icons on neighboring Screenshot actions (`Rec Area` uses `Crop`, `Rec Screen` uses `Record`) or place Settings/Lyric contrast scrims across centered tab headings.
- **Don't** hardcode dark `#14161c` or white `#f8fafe` thumb backings inside `render_playbar`; derive thumb cutout contrast directly from active `config.bg_color`.
