# Medal UI reskin (approach B, phased) — design

Date: 2026-12-14. Approved by user ("Lets do B") after research comparing
A (theme only), B (theme + library grid), C (full Medal shell).

## Intent

Make Redal look like Medal where it matters: near-black neutral chrome,
amber accent, and a thumbnail-grid library — without touching the recorder,
capture, or tray flows. C (full shell rebuild: sidebar pages, clip detail,
editor) was rejected as disproportionate risk/time for egui.

## Measured Medal tokens (from `replica/screens/medal-library-auto-clips.png` @2560×1440)

- Page bg `#161617`; sidebar surface `#1F1F20`; selected row `#313131`
- Library cards are borderless: thumbnail + text directly on page bg
- Medal accent is chartreuse; Redal keeps its own brand amber `#F2A93B`
  (on-accent `#1C1204`) from `replica-obslite/design/tokens.json`

## Phase 1 — theme (`ObsLite/src/app.rs`, `apply_theme` + GREY/PRIMARY consts)

- GREY ramp → warm-neutral near-blacks: GREY8 `#161617` (page/extreme),
  GREY7 `#1F1F20` (panels/windows), GREY6 `#242426`, GREY4 `#2A2A2D` (strokes),
  GREY3 `#3D3D40` (hover/open fill), GREY1 `#707074` (hover border).
- PRIMARY `#284CB8` (blue) → amber `#F2A93B`; PRIMARY_LIGHT → `#FFB84D`.
- Selection fill → dark amber surface `#5C3D12` (white text stays AA);
  selection stroke → amber. POD: active-widget stroke stays PRIMARY.
- Widget corner radius 4 → 6.
- Spacing unchanged (settings-dialog width-invariance test at `app.rs:4902`).

## Phase 2 — library grid (`library_window` in `app.rs`)

- Modal widens; clip list becomes a scrolling 3-column card grid on the page bg.
- Card: 16:9 thumbnail (rounded via painter), duration badge bottom-right,
  name (truncated) + muted meta `duration · size`. Click selects.
- Thumbnails decode lazily in the background (one job per clip, existing
  `spawn_job` pattern), cached `HashMap<index, TextureHandle>`; placeholders
  until ready. Never decode on the UI thread (measured ≲0.3 s/decode).
- Selected clip keeps today's detail row below the grid: large thumbnail,
  rename, two-step delete, trim start/end, Trim/Export buttons.

## Non-goals

- No sidebar shell, clip-detail page, or editor timeline (approach C).
- No text/copy changes except where the grid needs labels; i18n keys reused.
- No spacing changes in dialogs (test safety).

## Verification

- Clone gates: `cargo test --release` (incl. settings width test), clippy `-D warnings`.
- GUI screenshots: main window vs Medal reference; Library grid with real clips.
- `prototype/redal.exe` refreshed; state + final report updated.

## Status: implemented (2026-12-14, clone `b5310fe`)

- Phase 1 shipped: measured Medal-like ramp (`#161617` page, `#1F1F20` panels, `#2A2A2D`
  borders, `#F2F2F2`/`#A3A3A3` text), amber `#F2A93B` accent with `#1C1204` on-accent text
  (AA on every primary fill: buttons, selected settings page, hotkey field, selected dock
  row, checked icon), dark-amber `#5C3D12` selection fill, 6 px widget radii. Spacing unchanged.
- Phase 2 shipped: Library modal 760 px wide, 3-column card grid inside a 300 px scroll area;
  cards draw a 16:9 picture with a bottom-right duration badge, name (extension stripped,
  truncated) and `N.N MB` meta on the page background, amber outline when selected, grey on
  hover. Thumbnails decode at 240 px on one background thread (explicit MTA COM init; MFStartup
  alone is process-wide), arrive over an mpsc channel, become textures on the UI thread, cache
  by clip name and are pruned on rescan (stale results ignored). The selected clip keeps the
  existing detail row (large picture, rename, two-step delete, trim range, Trim/Export).
- Dev hook `REDAL_OPEN_LIBRARY=1` opens the Library at launch for screenshots (shipped, like
  `REDAL_AUTOCLIP_LOG`; no effect unless set).
- Verified: 269 tests / 0 failed / 5 ignored, clippy `-D warnings` clean, release build;
  screenshots in `bench/reskin/`; headless click + texture tests. Live mouse injection stopped
  reaching windows in this session (OS-level), so GUI click-through was not re-captured.
