# Medal UI reskin (approach B, phased) — design

Date: 2026-12-14. Approved by user ("Lets do B") after research comparing
A (theme only), B (theme + library grid), C (full Medal shell).

## Intent

Make Redal look like Medal where it matters: near-black neutral chrome,
generous soft padding, rounded cards, and a thumbnail-grid library — without
touching the recorder, capture, or tray flows. C (full shell rebuild: sidebar
pages, clip detail, editor) was rejected as disproportionate risk/time for
egui.

## Measured Medal tokens (from `replica/screens/medal-library-auto-clips.png` @2560×1440)

- Page bg `#161617`; sidebar/card surface `#1F1F20`; selected row `#313131`
- Library cards are borderless: thumbnail + text directly on page bg
- Medal's chrome is black and white; the user chose the same for Redal:
  white primary fills `#F2F2F2` with near-black text `#161617`, no brand hue
  (semantic red/yellow/green only where they carry status, e.g. the audio meter)

## Phase 1 — theme (`ObsLite/src/app.rs`, `apply_theme` + GREY/PRIMARY consts)

- GREY ramp → neutral near-blacks: GREY8 `#161617` (page/extreme),
  GREY7 `#1F1F20` (cards/windows), GREY6 `#242426`, GREY4 `#2A2A2D` (strokes),
  GREY3 `#3D3D40` (hover/open fill), GREY1 `#707074` (hover border).
- PRIMARY `#284CB8` (blue) → white `#F2F2F2`; PRIMARY_LIGHT → `#E6E6E6`.
- Selection fill → Medal's selected-row grey `#313131` with white text;
  selection stroke → white. Selected source rows and settings tabs use the
  grey fill; primary buttons keep the white fill.
- Widget corner radius 4 → 8; window/modal radius 12; cards 10–14.
- Medal padding: 16 px page margins, 12 px gaps, 14 px card padding; button
  padding 10×6, interact height 28, vertical item spacing 6. Horizontal
  spacing stays 6 (settings width-invariance test).
- The capture preview leaves the main window: a clipper opens on its replay
  buffer card (Save/Start, Library) instead of a mirror of the screen. A
  "Preview" toggle in the menu bar brings it back; picking a region forces it.
  Preview frames are still produced for the auto-clip detector at its
  1080p-reference width.

## Phase 2 — library grid (`library_window` in `app.rs`)

- Modal widens; clip list becomes a scrolling 3-column card grid on the page bg.
- Card: 16:9 rounded thumbnail (egui `Image::corner_radius`), duration badge,
  name (truncated) + muted meta size. Click selects.
- Thumbnails decode lazily in the background (one job per clip, existing
  `spawn_job` pattern), cached by clip name; placeholders until ready. Never
  decode on the UI thread (measured ≲0.3 s/decode).
- Selected clip keeps today's detail row below the grid: large rounded
  thumbnail, rename, two-step delete, trim start/end, Trim/Export buttons.

## Non-goals

- No sidebar shell, clip-detail page, or editor timeline (approach C).
- No recorder feature work: the preview is hidden, not removed; recording
  still works and will get its own surface later.

## Verification

- Clone gates: `cargo test --release` (incl. settings width test), clippy `-D warnings`.
- GUI screenshots: main window vs Medal reference; Library grid with real clips.
- `prototype/redal.exe` refreshed; state + final report updated.

## Status: implemented (2026-12-14, clone `c2a8443`)

- Phase 1 shipped: Medal-like ramp (`#161617` page, `#1F1F20` cards, `#2A2A2D`
  borders, `#F2F2F2`/`#A3A3A3` text), fully black-and-white chrome: white `#F2F2F2`
  primary fills with `#161617` on-accent text, Medal's `#313131` selected-row grey,
  8 px widget radii, 12 px modals, 10–14 px cards, 16 px page margins.
- Clipper home (user decision 2026-12-14): the screen mirror is gone from the main
  window; a replay-buffer card (state, Save/Start, Library, hotkey hint) replaces it.
  "Preview" in the menu bar shows it again; region picking forces it. Auto-clip
  detector frames keep their 1080p-reference width while no preview is drawn.
- Phase 2 shipped: Library modal 760 px wide, 3-column card grid inside a 300 px scroll
  area, 20 px gaps, 24 px padding; cards draw a 16:9 rounded picture with a duration
  badge, name (extension stripped, truncated) and `N.N MB` meta on the page background,
  white outline when selected, grey on hover. Thumbnails decode at 240 px on one
  background thread (explicit MTA COM init; MFStartup alone is process-wide), arrive
  over an mpsc channel, become textures on the UI thread, cache by clip name and are
  pruned on rescan (stale results ignored). The selected clip keeps the existing detail
  row (large rounded picture, rename, two-step delete, trim range, Trim/Export).
- Dev hook `REDAL_OPEN_LIBRARY=1` opens the Library at launch for screenshots (shipped,
  like `REDAL_AUTOCLIP_LOG`; no effect unless set).
- Verified: 270 tests / 0 failed / 5 ignored, clippy `-D warnings` clean, release build;
  `bench/reskin/main.png` (monochrome home, no screen mirror) and
  `bench/reskin/library.png` (rounded card grid); headless home, click and texture tests.
  Live mouse injection stopped reaching windows in this session (OS-level), so GUI
  click-through was not re-captured.
