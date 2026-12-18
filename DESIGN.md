---
name: Glance
description: A discreet hardware overlay for PC gaming, set like a Swiss typographic manifesto.
colors:
  ink: "#111214"
  panel: "#18191C"
  raise: "#202125"
  hover: "#1C1D21"
  line: "#2A2B30"
  line-strong: "#3A3B40"
  paper: "#F1EFE9"
  mute: "#8E8D88"
  dim: "#5E5D5A"
  signal-blue: "#5B8CFF"
  amber: "#F2B33D"
  red: "#FF5A4E"
  overlay-label: "#B9B7B1"
  overlay-unit: "#9A9893"
  overlay-absent: "#7A7975"
  light-label: "#4A4946"
  light-amber: "#B87A00"
  light-red: "#D63A2F"
typography:
  overlay-value:
    fontFamily: "Geist"
    fontSize: "16px"
    fontWeight: 600
    fontFeature: "tnum"
  overlay-label:
    fontFamily: "Geist"
    fontSize: "11px"
    fontWeight: 500
  overlay-unit:
    fontFamily: "Geist"
    fontSize: "10.5px"
    fontWeight: 500
    fontFeature: "tnum"
  brand:
    fontFamily: "Geist"
    fontSize: "17px"
    fontWeight: 700
  title:
    fontFamily: "Geist"
    fontSize: "14px"
    fontWeight: 600
  heading:
    fontFamily: "Geist"
    fontSize: "13px"
    fontWeight: 600
  body:
    fontFamily: "Geist"
    fontSize: "13px"
    fontWeight: 500
  small:
    fontFamily: "Geist"
    fontSize: "12px"
    fontWeight: 400
  chip:
    fontFamily: "Geist"
    fontSize: "12px"
    fontWeight: 500
rounded:
  xs: "5px"
  sm: "6px"
  md: "7px"
  lg: "8px"
  full: "9999px"
spacing:
  hair: "2px"
  xs: "6px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  edge: "28px"
components:
  button:
    backgroundColor: "transparent"
    textColor: "{colors.paper}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "0 14px"
    height: "32px"
  button-hover:
    backgroundColor: "{colors.hover}"
  button-pressed:
    backgroundColor: "{colors.raise}"
  button-primary:
    backgroundColor: "{colors.signal-blue}"
    textColor: "#0B0C0E"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "0 14px"
    height: "32px"
  segment:
    backgroundColor: "transparent"
    textColor: "{colors.mute}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "2px"
    height: "32px"
  segment-current:
    backgroundColor: "{colors.raise}"
    textColor: "{colors.paper}"
    rounded: "{rounded.xs}"
    padding: "0 12px"
  chip:
    backgroundColor: "transparent"
    textColor: "{colors.mute}"
    typography: "{typography.chip}"
    rounded: "{rounded.sm}"
    padding: "0 10px"
    height: "28px"
  chip-lit:
    backgroundColor: "#5B8CFF24"
    textColor: "{colors.paper}"
  switch-on:
    backgroundColor: "{colors.signal-blue}"
    rounded: "{rounded.full}"
    width: "36px"
    height: "20px"
  switch-off:
    backgroundColor: "{colors.line-strong}"
    rounded: "{rounded.full}"
    width: "36px"
    height: "20px"
  field:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    typography: "{typography.body}"
    rounded: "{rounded.sm}"
    padding: "0 10px"
    height: "30px"
  stepper:
    backgroundColor: "transparent"
    textColor: "{colors.paper}"
    rounded: "{rounded.sm}"
    height: "28px"
  component-row-selected:
    backgroundColor: "{colors.raise}"
    rounded: "{rounded.lg}"
    padding: "12px 12px 12px 14px"
  overlay-panel:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    typography: "{typography.overlay-value}"
    rounded: "{rounded.md}"
    padding: "9px 12px"
---

# Design System: Glance

## Overview

**Creative North Star: "The Number as Manifesto"**

Glance sets every reading like a poster of the International Typographic Style: large tabular numerals, small labels, a rigorous modular grid, and colour only when it means something. The overlay sits in a corner of a game and must be read in under a second, so it carries no frames, icons or ornaments; hierarchy comes from Geist scale and weight alone. The settings window is the same world at desk distance: one plain ink sheet, flat panels separated by hairlines, and a live preview of the monitor that mirrors the real overlay cell for cell.

The direction ("Manifesto svizzero") rejects the neon HUD and gamer-dashboard look, walls of boxed numbers, and any decoration that competes with the data. The signature is the monitor drawn as a dashed 3×3 modular grid, in which the overlay snaps from module to module, both in the settings preview and on the real screen in move mode.

**Key Characteristics:**
- One neutral grotesque (Geist, embedded) for everything; tabular figures on overlay values.
- Plain ink ground, flat panels, 6–8 px radii, no decorative shadows.
- Three meaningful colours only: accent (choice, selection, usage), amber (warning threshold), red (critical threshold).
- Units smaller and muted beside their values; missing data is "—".
- A dashed 3×3 grid is the only structural ornament.

## Colors

A near-black ink sheet with paper-white type and three signal colours that each carry exactly one meaning.

### Primary
- **Signal Blue** (#5B8CFF): the default accent, user-selectable from five swatches (#5B8CFF, #3DD68C, #38BDF8, #A78BFA, #F472B6). Means choice and selection: switches on, the current tab underline, lit chips, slider fill, focused field border, the primary button, the preview overlay outline and the move-mode outline. On the overlay it draws the usage bars at 75% alpha (85% on the light theme).

### Secondary
- **Threshold Amber** (#F2B33D; #B87A00 on the light overlay theme): a temperature at or above the component's warning threshold. Value and unit both take it.
- **Threshold Red** (#FF5A4E; #D63A2F on the light overlay theme): a temperature at or above the critical threshold.

### Neutral
- **Ink** (#111214): the window ground and the dark overlay ground (overlay ground alpha follows the user's background opacity).
- **Panel** (#18191C), **Hover** (#1C1D21), **Raise** (#202125): tonal steps for hovered rows and segments, and for the selected component row and current segment.
- **Line** (#2A2B30): every hairline, border and divider in settings. **Line Strong** (#3A3B40): switch-off track and hovered chip border.
- **Paper** (#F1EFE9): primary text in settings and overlay values; the light overlay ground.
- **Mute** (#8E8D88): labels, hints, inactive tabs and segments. **Dim** (#5E5D5A): tertiary hints and unavailable, off chips.
- **Overlay Label** (#B9B7B1), **Overlay Unit** (#9A9893), **Overlay Absent** (#7A7975): the dark overlay's label, unit and "—" tones. Light theme: label #4A4946, unit #5E5D5A, absent #9A9893, text #111214.

### Named Rules
**The One Meaning Rule.** Accent means choice, selection and usage; amber means the warning threshold; red means the critical threshold. No colour is used for decoration, and no colour carries two meanings.

**The Neutral When Off Rule.** A component that is switched off shows its chips neutral: no accent fill or border, state readable only from text brightness (#C4C2BC for an on metric of an off component).

**The Accent Is Not Ink Rule.** The accent palette never contains a colour equal or close to the text colour; the off-white accent was removed so that a selected state can never read as plain text.

## Typography

**Font:** Geist (embedded from `assets/fonts/Geist-Latin.ttf`, loaded privately by DirectWrite in the overlay and set as the Slint window's default family). A single neutral grotesque; there is no second family.

### Hierarchy
- **Overlay Value** (600, 16px at scale 1.0, tabular figures): the reading itself. Scales with the user's 80–200% size and monitor DPI.
- **Overlay Label** (500, 11px): component name, left of the row, in Overlay Label grey.
- **Overlay Unit** (500, 10.5px): %, °, GHz, GB, W, rpm, set 1.5px after the value in Overlay Unit grey, or in the threshold colour when the value is in warning or critical.
- **Brand** (700, 17px): "Glance" in the top bar only.
- **Title** (600, 14px): component name in a component row.
- **Heading** (600, 13px): section titles ("Anteprima") and numeric readouts beside sliders.
- **Body** (500, 13px): setting labels, segments, buttons, tabs.
- **Small** (400–500, 12px): hints, model lines, chip text, threshold labels.

### Named Rules
**The Scale and Weight Rule.** Hierarchy comes from Geist size and weight alone: no boxes, icons, rules or colour to rank information. Units are always smaller and more muted than their values.

**The Fixed Column Rule.** Overlay columns are measured from the widest possible sample ("100 %", "5.00 GHz", "88.8 GB", "888 W", "8888 rpm") so numbers never shift width between refreshes.

## Layout

**Settings window:** preferred 1200×780, minimum 1080×700. A 56px top bar (brand left; shortcut keycap and "Overlay visibile" switch right), then two columns split by a 1px Line: a 540px preview column with 28px padding and a 484px-wide monitor preview, and a tab column with 28px side padding holding three tabs (Componenti, Aspetto, Sistema). Setting rows put a 230px label/hint block left of the control, 16px apart, at least 44px tall. Form rows in the preview column use a 92px label column and 14px row spacing. Rhythm: 2px between list rows, 6px between chips, 12px inner row padding, 16px between settings, 24px between tabs, 28px to the window edge.

**Overlay:** padding 12px horizontal and 9px vertical, 3px row gap, 12px column gap, 18px between groups in the horizontal bar (with a 1px divider centred in the gap), all multiplied by scale and DPI and snapped to whole pixels. Vertical layout: label column then right-aligned value columns. Horizontal layout: groups of label plus cells in one line.

**Grid:** the monitor is a 3×3 modular grid. Eight modules (all except the centre) are anchor positions, placed at a user margin (default 16px, 0–64px) from the screen edge; a free position by dragging is also offered.

### Named Rules
**The Whole Pixel Rule.** Overlay geometry (paddings, baselines, column edges, bar origins, dividers) is snapped to whole device pixels; grid lines sit on half-pixel centres so 1px strokes stay crisp.

**The Exact Bar Rule.** A usage bar is exactly as long as its percentage of the row width (1.5px tall, never less than 1px), with no track behind it.

## Elevation & Depth

Flat. Depth is tonal only: Ink, then Hover, then Raise for the selected row or current segment. There is no decorative shadow anywhere.

**Shadow Vocabulary:**
- **Legibility shadow** (black at up to 55% alpha, offset 1px down, under overlay text): appears only when overlay background opacity drops below 35%, fading in as opacity approaches 0, so text stands on any game scene without a ground. It is functional, not decorative.

**The Flat Panel Rule.** Panels are separated by hairlines and tonal steps, never by shadows or glows.

## Shapes

Gently rounded rectangles, 5–8px, chosen by size: 5px inside segments and on the shortcut keycap, 6px on chips, steppers, fields and the preview overlay, 7px on buttons, segments and the real overlay, 8px on component rows, the PawnIO notice and the move-mode caption. Switches, slider thumbs, swatches and threshold dots are fully round. Borders are 1px Line; accent outlines are 1.5px. Grid lines in the preview and move mode are dashed (3px on, 3px off in the preview; Direct2D dash style on screen) at Paper 14% (preview) or 35% (move mode).

## Components

### Buttons
Quiet, outlined by default. 32px tall, 7px radius, 14px horizontal padding, Body type. **Secondary:** transparent with a 1px Line border and Paper text; hover Hover, pressed Raise. **Primary:** accent fill with near-black #0B0C0E text, no border; hover accent 8% brighter, pressed 20% darker. Primary appears only while the shortcut is being captured. Unavailable actions (Su/Giù at the list ends) drop to 40% opacity.

### Segments
A 32px track with a 1px Line border, 7px radius and 2px inner padding. Each item has 12px side padding and a 5px radius; the current item is Raise with Paper text, others are Mute and turn Hover under the pointer.

### Chips (metric toggles)
28px tall, 6px radius, 10px side padding, 12px/500. **Lit** (on, available, component on): accent at 14% fill, accent at 55% border, Paper text. **On but neutral** (component off): Paper 4% fill, Line border, #C4C2BC text. **Off:** transparent, Line border, Mute text. **Unavailable:** text gains " · serve PawnIO" and drops to Mute or Dim. Hover lifts the border to Line Strong.

### Switch
36×20 track, fully round; on = accent with a white 14px knob, off = Line Strong with a #9A9994 knob. Track and knob animate 150ms ease-out.

### Tabs
Text tabs 24px apart over a 1px Line baseline; the current tab is Paper with a 2px accent underline, others are Mute (#C4C2BC on hover).

### Inputs
**Field:** 30px, 6px radius, Ink fill, 1px Line border turning accent on focus, 10px inset, 13px Paper text, selection accent at 40%. **Stepper:** 28px, 6px radius, Line border, "−" and "+" targets 26px wide (Mute, Paper on hover) around a 12px/600 value with unit. **Slider:** 4px Line track, accent fill, 14px Paper thumb growing to 16px while pressed.

### Component Row
A row per component: switch, name (Title, Mute when off) over its model (Small, Mute), and right-aligned chips. 8px radius, 12px padding (14px left). Hover is Hover; selected is Raise and expands a 50px-indented detail block (name field, Su/Giù, and for components with temperature, amber and red 8px dots labelling the Avviso and Critico steppers).

### Notice
The PawnIO notice closes the component list as a full-width block: 8px radius, 1px Line border, #16171A fill, 14px padding, a Body heading over a Small hint, and a secondary "Installa PawnIO" button.

### Signature: Monitor Preview and Overlay
The monitor is drawn at the selected monitor's aspect ratio with a dark green radial backdrop standing in for a game scene, a dashed 3×3 grid, and modules that tint accent at 10% on hover and move the overlay when clicked (180ms ease-out). The preview overlay is fed by the same row model as the real overlay, so cells, units, threshold colours, "—" and usage bars are identical; it is drawn at 13/16 of the real size with the same unit ratio (10.5/16), a 1.5px accent outline, and rows other than the selected component dimmed to 40%. The real overlay in move mode dims the screen by 12%, draws the 3×3 grid in dashed Paper lines, marks the eight anchors with 4px accent dots, outlines the overlay with a dashed 1.5px accent ring, and centres a caption pill (Ink at 92%, 8px radius, 13px/500).

## Do's and Don'ts

### Do:
- **Do** use the accent (#5B8CFF by default) only for choice, selection and usage bars.
- **Do** colour a temperature amber (#F2B33D) at its warning threshold and red (#FF5A4E) at its critical threshold, value and unit together.
- **Do** show missing data as "—" in the absent tone, never a stale or invented value.
- **Do** build hierarchy from Geist size and weight, with tabular figures and smaller, muted units.
- **Do** keep usage bars exactly as long as the percentage, and snap overlay geometry to whole pixels.
- **Do** keep panels flat on Ink (#111214) with 6–8px radii and 1px Line (#2A2B30) borders.
- **Do** draw the monitor as a dashed 3×3 modular grid wherever placement is chosen.
- **Do** feed the settings preview from the same row model as the overlay so the two never diverge.

### Don't:
- **Don't** use neon HUD styling, glows, frames, icons or boxed numbers in the overlay.
- **Don't** add decorative shadows; the only shadow is the legibility shadow under overlay text below 35% background opacity.
- **Don't** light chips or controls with the accent when their component is switched off.
- **Don't** add an accent option equal or close to the text colour (#F1EFE9).
- **Don't** give a colour a second meaning, or use amber and red for anything decorative.
- **Don't** introduce a second typeface.
