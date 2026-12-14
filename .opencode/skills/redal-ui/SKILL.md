---
name: redal-ui
description: Use when changing Redal egui screens or visual design — sidebar, Home, Library grid/cards, clip detail, editor, settings, spacing, colors, typography, or copy — and when asked to make Redal look better, more polished, less generic, or more like Medal.
---

# Redal UI

## Overview

Reference-first, measurement-first UI work for Redal's egui shell. Values come
from this repo's measured references and the locked monochrome brand — never
from taste, trends, or "make it pop." Chrome stays quiet; the clip thumbnails
and live buffer state carry the richness. Every visual claim is verified on
screen with the GUI tools before it is reported.

## Required references (read before designing anything)

| Need | Source |
|---|---|
| Brand locks, top tasks, off-limits | `.unslop-anything/chart.md` |
| What Medal's app contains (26 screens, flows, components, data model) | `replica/medal-breakdown.md` |
| Measured layout values, 15-row delta list vs current code, 7 build slices, acceptance shots | `replica/medal-library-1to1.md` |
| Live Medal screens (library, hover, context menu, detail overlay, editor panels) | `bench/medal-native/*.png` + `replica/medal-native-captures.md` |
| Web pictures of Medal UI + others' replication attempts | `replica/medal-ui-references.md` |
| What Medal users actually complain about/request | `replica/medal-qol-research.md` |
| Shell decision record + implemented status | `docs/superpowers/specs/2026-12-14-medal-shell-design.md`, `2026-12-14-medal-reskin-design.md` |
| Current Redal screens (baseline for before/after) | `bench/shell/{home,library,record,detail,editor}.png` |
| Last scored review (15/24; Critical: sidebar nav is keyboard-unreachable) | `.unslop-anything/visits/2026-12-14-1046-home-library.md` |
| Generic slop diagnosis method | skill `unslop-anything` (`review`/`treat`/`style monochrome`) |
| Driving native apps / browser for captures | skills `windows` MCP, `axuse`, `usecomputer`, `browser` |

If a value you want is not in these references, measure it (screenshot +
pixel estimate) or mark it estimated. Do not import a value from memory of
"modern app design."

## Locked brand (from the chart — wins over any tell)

- Monochrome ramp only: page `#161617` (GREY8), cards `#1F1F20` (GREY7),
  selected `#313131`, primary fill `#F2F2F2` with `#161617` text. Semantic
  red/green only where they carry status (record, errors, audio meter).
  No hue gradients, gradient text, glows, colored shadows, or blobs.
- Type: egui built-in font, regular + strong only. Headings 19–20px, nav/body
  14px, meta 11px. Sentence case everywhere; no tracked capitals.
- Radii are a scale, not per-widget taste: controls/cards 8–12, modals 12,
  hero cards 14. Inner radius = outer radius − padding (never less than 4).
  Medal's measured card radius is 8 — see the 1-to-1 delta list before
  changing any radius.
- Duration badges are dark pills with `m:ss` text (Medal reference), sitting
  inside the thumbnail corner. Numeric figures (sizes, durations, CPU) are
  real data only — never invented stats.
- Copy: short labels, no exclamation marks, no trailing period on buttons or
  short labels. Any string change lands in **all nine** tables under
  `ObsLite/src/i18n/` in the same edit (Spanish + English source pair in
  `tr!`, tables enforce coverage by test).
- Never copy Medal's logo, icons, fonts, illustrations, or copy. Layout,
  metrics, states, and interactions are the reference; assets stay Redal's.
- Editor scope is user-locked: **trim/split + add audio only.** No text,
  VFX, transitions, subtitles, or elements panels. No video playback (egui
  has no video pipeline; still-frame preview is the current design).
- The settings dialog (660px fixed width, page/keys) is covered by
  width-invariance tests — global spacing changes must re-run those tests.

## Direction (state before editing UI)

One short block, derived from the references above, before the first edit:

- **Product:** a game clipper for gamers mid-match — save the last 20 s, browse clips, trim, export.
- **Character:** quiet, exact, fast. (Never: clean/modern/sleek/premium.)
- **World:** a night-shift instrument panel — dark glass, one bright needle.
- **Moments:** clip thumbnails and the filmstrip carry all the color; live states (buffer active, recording) get the one accent.
- **Signature:** the white primary action on near-black, the status dot, mono tabular durations.

## The pass order (adapted unslop passes for egui)

1. **Spacing** — everything on a 4px grid (`add_space`, margins, gaps, fixed
   heights). Same thing, same size: nav rows one height (34px today), cards in
   a row share padding. Space inside a group < space between groups. Sidebar
   is where spacing breaks — measure it after every shell change.
2. **Color** — tokens above only. Depth from surface steps (GREY8 → GREY7 →
   SELECTED), not shadows. Borders are hairlines; egui has no shadow language
   here, so do not fake elevation with extra fills.
3. **Icons** — egui paints text glyphs; one size, one color role (secondary/
   muted), fixed box width so labels align in one column. No emoji as icons.
4. **Copy** — before type. If a label changes length, re-check its layout.
   Numbers use one format screen-wide (`{:.1} MB`, `m:ss` where Medal does).
5. **Type** — hierarchy from size + color role, not weight. No italic
   emphasis, no negative tracking on small text.
6. **Layout** — keep sections and order. Shell = sidebar + fluid content.
   Current sidebar is one flat 210px panel; the measured Medal target is a
   48px icon rail + ~282px panel (slice 1 in the 1-to-1 doc) — navigation
   structure changes are user-approved per slice, never drive-by.
7. **Details** — nested radii add up; selected/hover/focus states distinct
   without color alone (weight/position must differ too); keyboard focus must
   be visible and reachable (the open Critical finding). Counts/meta are
   quiet muted text, not pills — except status badges that carry state.
8. **Visuals** — the product's own material is the visual: real thumbnails.
   No generated filler, blobs, or decorative images in app screens.
9. **Motion** — egui is immediate-mode; keep repaint requests only where
   state changes (meter decay, async thumbnail arrival). No decorative pulses.

## Verification loop (mandatory — GUI tools, not eyeballs)

Code-only verification cannot support a visual claim. For any UI change:

1. `cargo test --release` (headless egui tests live in `app.rs` `mod tests`;
   pure helpers like `time_at_x`/`move_trim` get unit tests) and
   `cargo clippy --release --all-targets -- -D warnings`. **Never run
   repo-wide `cargo fmt` in the ObsLite clone** — pre-existing drift in
   `build.rs`; format only files you touched if at all.
2. Build release, launch a **temp portable copy** with its own
   `settings.json` next to the exe (`"hide_from_capture": false`,
   `"check_updates": false`, `output_dir` at the clips folder). The default
   `hide_from_capture: true` makes every capture pure black; the temp copy
   leaves the user's real config untouched.
3. Drive it with the GUI tools, not hand-rolled PowerShell: `windows` MCP
   `Screenshot`/`Snapshot` (element ids, `WaitFor`), or `axuse`
   `ax_desktop_observe` (background, AX tree first), or `usecomputer`
   CLI screenshots with `--window` + `--coord-map` (never eyeball scaled
   coordinates — the coord-map exists because screenshot-space ≠ desktop
   pixels). Playwright MCP is for web references only, not egui.
4. Capture the same screens as `bench/shell/*.png` (same window size, same
   clips) and compare against the baseline and the Medal reference. Use
   `imgdiff` when a layout diff is the claim. Check hover/selected/empty/
   error states you touched, in the language the change affects.
5. Keyboard pass: Tab to the sidebar nav and the changed controls; Enter
   must activate. A control a pointer reaches but a keyboard cannot is
   Critical, whatever it looks like in a screenshot.

## Common mistakes (observed in practice)

| Mistake | Fix |
|---|---|
| Inventing "modern" radii/spacing (16px windows, +2px gaps) | Take the value from `medal-library-1to1.md` delta rows or keep the current token; note unmeasured values as estimated |
| White/light duration badge "to pop" | Dark pill, `m:ss`, inside the thumb corner — measured reference |
| Card surface guessed from "GREY7 looks raised" | Check the slice spec: unified GREY7 card, radius 8, panoramic ~2.4:1 crop (crop ratio still needs a pixel sample before slice 3) |
| Verifying by launching and eyeballing / `cargo fmt` as a gate | MCP screenshot loop above; fmt is not a gate in the clone |
| Copy change in one language | All nine i18n tables + `tr!` pair, same commit |
| Building Medal editor panels | Scope lock: trim + audio only |
| Reporting perf from screenshots | Performance is Not profiled unless measured; grid renders all rows per frame (known static lead) |

## Evidence rule

Cite `file:line` for every finding and change. Quote tool output as printed.
A skipped check is "not checked," never a pass. When the running app could
not be captured, say so in the report — the black-screenshot failure mode
(`hide_from_capture`) is known and has the temp-copy workaround above.
