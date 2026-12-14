# Chart

Stack: Rust (egui/eframe 0.38, ObsLite engine clone), Windows-first native desktop app, no web/mobile builds
Platforms: Windows 11 x64 desktop only (scope recorded 2026-12-14; unslop-anything detector targets mobile/web source and scans 0 Rust files here)
Visits: on

## Top tasks
1. Save the last moments: start the replay buffer or save a replay (Home hero card, hotkey Ctrl+Alt+B)
2. Find and open a clip (Library grid -> clip detail)
3. Trim or export a clip under 10 MB (Editor page timeline + Trim/Export)

## Users and context
Gamers at a desk, keyboard and mouse, often mid-game: the app is driven by global hotkeys and checked between matches, not studied.

## Brand
- Color: monochrome ramp, no brand hue. Page #161617 (GREY8), cards #1F1F20 (GREY7), selected #313131, primary fill #F2F2F2 with #161617 text. Semantic red/green only where they carry status (record, errors, meter). User decision 2026-12-14: fully black-and-white chrome, no amber.
- Type: egui built-in font only; no brand font licensed or shipped. Sizes: 19-20px headings, 14px nav/body, 11px meta, weights regular + strong.
- Keep: black-and-white chrome (wins over any palette tell); no live capture mirror on Home (clipper, not a recorder); never Medal's logo, icons, fonts or copy — Medal is a layout reference only.
- Style: monochrome since 2026-12-14 (user decision during the Medal reskin; matches unslop-anything's monochrome style tokens)

## Accepted
- Monochrome palette tell: waived by the monochrome style itself — the ramp is the brand, status colors still carry meaning (user, 2026-12-14)
- Detector coverage: unslop-anything's detector reads mobile/web source only; on this Rust/egui codebase it scans 0 files, so reviews here are code-and-screenshot based and the detector is always listed under Not checked, never as a pass

## Off limits
- Capture/encoder/ring-buffer behavior: UI passes never change the recording pipeline
- Settings dialog geometry and hotkey flows: covered by width-invariance and behavior tests, change only with those tests in mind
- Copy in src/i18n/*.rs: any string change must land in all nine language tables in the same edit (enforced by test)
