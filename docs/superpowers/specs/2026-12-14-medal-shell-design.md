# Medal shell extension — recording UI, pages, clip detail, editor

Date: 2026-12-14. User asked for the two scopes deferred in the reskin design:
the Recording UI and Medal's full shell (sidebar/pages, clip detail, editor).

## Intent

Redal already records, keeps a replay buffer, auto-clips and manages a clip
library. Its shell is still the OBS-style stack of docks around a preview. Medal
solves the same job with a left sidebar and full pages. Finish that shape in
egui so every feature has a place, while keeping the recorder untouched.

## Goals

- A persistent left sidebar: Home, Library, Record, with Settings at the bottom.
- Home: replay-buffer hero card and a strip of recent clips, no screen mirror
  (the preview stays a menu toggle and takes over Home while it is on).
- Library page: the existing medal-style card grid as a full page (no modal),
  with a name filter and refresh; click a card to open it.
- Clip detail page: large picture, name, duration, size, rename, two-step
  delete, open folder, open in editor.
- Editor page: picture, a draggable trim range over the clip's duration,
  Trim (lossless) and Export (≤10 MB) using the existing redal-clips paths.
- Record page: the existing Sources / Audio Mixer / Controls docks as a page,
  with the recording and replay-buffer controls unchanged.

## Non-goals (explicit)

- No video playback or audio scrubbing in the editor: egui has no video
  pipeline, and building one is a separate project. The editor trims by time
  with a frame still (first frame) for context. Playback is a later request.
- No captions, effects, transitions, uploads, accounts, cloud, or Medal copy,
  logo, icons, fonts. No capture/encoder/ring changes.
- No new dependencies.

## Approaches considered

- A. Sidebar + pages (Medal's own shell). One navigation state, pages own their
  content, docks reused inside Record. **Chosen** — matches the reference and
  keeps every surface reachable.
- B. Top tab bar. Smaller, but Medal's shell is a sidebar and the window is
  wide; a tab bar leaves the left side dead.
- C. Keep the modal Library and add separate windows. Rejected: multi-window
  egui state, and it avoids the shell rather than finishing it.

## Page map

| Page | Content |
|---|---|
| Home | buffer hero (state, Save/Start, Library), recent clips (4 cards) |
| Library | search + refresh + full grid; click opens detail |
| Detail | picture, metadata, rename, delete, open folder, open in editor |
| Editor | picture, trim timeline (start/end handles + numeric fields), Trim/Export |
| Record | heading + Sources, Audio Mixer, Controls docks |

Settings stays a modal dialog (its width/keys are covered by tests). The menu
bar stays for screenshot, recordings folder, updates and exit. The status bar
stays at the bottom of the window, under every page.

## State and data

- `page: Page` replaces `library_open: bool`; `Page` is Home, Library, Record,
  Detail, Editor. `REDAL_OPEN_LIBRARY=1` still opens Library at launch.
- Detail/editor act on `library_selected`; scans that drop the selection send
  the page back to Library.
- Trim range becomes numeric `trim_start`/`trim_end` (seconds) instead of two
  text fields, so the timeline handles and the buttons share one value.
  Switching to the editor initializes 0..duration.
- Timeline is a small painted widget: track, selected span, two handles,
  second ticks. Drag picks the nearer handle; start/end are clamped to
  0..duration with a 0.1 s minimum gap. Time<->x mapping is a pure function
  with unit tests.
- Thumbnails reuse the existing cache and background decode; no new decode
  paths. The library scans once at launch so Home has recents.

## Verification

- Headless egui tests: the shell opens on Home; nav selects pages; editor
  initializes/clamps the trim range; existing card, texture and settings tests
  keep passing.
- Gates: `cargo test --release`, `cargo clippy --all-targets -D warnings`,
  release build, screenshots of Home, Library, Detail, Editor and Record.
- i18n: new strings added to all nine tables (the table test enforces it).
- `prototype\redal.exe` refreshed; docs/state/report updated.

## Risks

- Editor has no playback: the user may expect Medal's playback. Stated here
  and in the report; it is the one intentional gap versus Medal's editor.
- Full-page library keeps the 240 px thumbnails; a very large library scrolls
  the same way the modal did.
- Drag interactions are covered by the pure mapping test plus a headless
  initialization test, not by synthetic mouse injection (which stopped
  reaching windows in this session).

## Status (2026-12-14, implemented)

Built in the ObsLite clone: `Page` shell (Home/Library/Record/Detail/Editor)
with a 210px sidebar, full-page library grid with search, detail page
(rename/two-step delete/folder/editor), trim-timeline editor (lossless Trim,
≤10 MB Export, non-colliding output names), second ticks, preview texture
upload gated to Home, name-keyed selection across rescans, and Home recent
clips rescanning after a save. Six new headless tests; gates green
(276 passed / 0 failed / 5 ignored, clippy `-D warnings` clean). Screenshots
of all five pages in `bench/shell/`; `prototype\redal.exe` refreshed
(SHA-256 `8536E755EFB65C22FBA177CE7020E096F81C79F3432A032DF285E6BF470C8069`).

Independent review (unslop-anything, code-only — its detector scans no Rust):
15/24, one Critical open finding (sidebar nav is mouse-only; keyboard focus
is future work, see `.unslop-anything/visits/2026-12-14-1046-home-library.md`).
Parent-driven native Medal captures (library/hover/context menu/detail/
editor panels) are in `bench/medal-native/` + `replica/medal-native-captures.md`.

Editor scope locked by the user (2026-12-14): cut to parts, remove excess,
add audio — nothing else. No Text/VFX/Subtitles/Transitions panels will be
built. Remaining vs the design: the 1-to-1 library slices in
`replica/medal-library-1to1.md` (rail+panel chrome, panoramic cards, day
groups, overlay detail) and playback (still a non-goal).
