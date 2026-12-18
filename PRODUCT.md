# Product

<!-- impeccable:product-schema 1 -->

## Platform

Native Windows desktop (Windows 11). Not web, iOS or Android: the schema's values do not fit, so this line records the real platform.

## Stack
Rust. The overlay is a native Win32 layered window drawn with Direct2D/DirectWrite. The settings window is Slint, run as a separate process (`glance.exe --settings`) that exits when closed. Sensors: NVML (NVIDIA), Windows PDH counters, storage IOCTLs, and the PawnIO driver for CPU, motherboard and DDR5 temperatures.

## Users
One person: the owner, a PC gamer, using it on their own machine. While playing they want to check the load and temperature of their components at a glance, without leaving the game and without losing performance.

## Product Purpose
Glance shows a small, always-on-top overlay with the current usage and temperature of chosen components (CPU, GPU, RAM, motherboard, each SSD/HDD), plus optional clocks, memory used, power and fans. It succeeds when the numbers can be read in under a second mid-game and the app costs effectively nothing in performance.

## Positioning
A single-purpose, extremely light alternative to MSI Afterburner/RivaTuner or HWiNFO overlays. There is no injection into games, so it is safe with every anti-cheat, and there is nothing to learn. Hardware is detected automatically and the app adapts when parts are swapped.

## Operating Context
- **Usage:** the overlay is read in two situations: (a) in a corner of the main screen, over a borderless game, where it must stay legible on any scene and stay discreet; (b) on the second monitor, where it can be larger and always in view. Both must work well.
- **Settings:** the settings window is opened rarely, from the tray icon or with the hotkey, to configure things, then closed.
- **Hardware now:** Ryzen 7 5800X, RTX 3060 Ti, 16 GB DDR4, ASUS TUF B450-Plus II, Lexar EQ790 NVMe + SATA SSD + 1 TB HDD.
- **Hardware after the upgrade:** Ryzen 7 7800X3D, 32 GB DDR5-6000, ASRock B650.

## Capabilities and Constraints
- **Components:** CPU, GPU, RAM, MOBO and each disk, each one toggled separately, with usage % and temperature. Optional extras per component: clock, memory GB, power W, fan.
- **Lightness:** sensors that are turned off are never polled.
- **Overlay layout:**
  - Layout: vertical list or horizontal bar.
  - Placement: choice of monitor, an 8-position grid with margin, or a free position by dragging.
  - Look: scale 80–200%, background opacity, dark/light theme, accent color.
- **Alerts:** temperature thresholds configurable per component (warning / critical).
- **Behavior:**
  - Refresh rate: 250 ms, 500 ms, 1 s (default) or 2 s.
  - Global hotkey to show/hide the overlay, plus a tray icon.
  - Optional start at Windows login with admin rights, through Task Scheduler.
  - Portable single `.exe`, config in `%APPDATA%\Glance`.
- **PawnIO:** CPU, motherboard and RAM temperatures need the PawnIO driver installed. Until it is, those values are unavailable and the UI must say so plainly. DDR4 has no temperature sensor.
- **Not offered:** no game injection, and no exclusive-fullscreen support. The answer to exclusive fullscreen is borderless mode or the second monitor.

## Brand Commitments
- **Name:** Glance.
- **Brief:** minimal, beautiful to look at, simple and intuitive.
- **Language:** UI copy in Italian.

## Evidence on Hand
Real sensor values from the owner's PC (measured 2026-12-18): GPU 46 °C idle, NVMe 56 °C, SATA SSD/HDD 33 °C, RAM 51%. There are no screenshots, logos or brand assets beyond the generated app icon in `resources/`.

## Product Principles
1. **Legible in a second:** every pixel of the overlay serves a fast read during play.
2. **Costs nothing:** never trade performance for features; idle features do no work.
3. **Honest data:** show "—" or explain why, rather than a fake or stale value.
4. **Set and forget:** configure once, then it stays out of the way.
