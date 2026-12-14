# Medal QoL / editor research for Redal

Date: 2026-12-14. Researcher note: no direct workspace-write tool was exposed in this
session (only glob/grep/read/webfetch/websearch/execute; automation shell denied;
Obsidian write is vault-contained). This file was therefore written to the vault at
`20-Research/medal-qol-research.md` — parent: move/copy it to
`C:\RustyMedal\replica\medal-qol-research.md`. That is the only file written.

## 1. Sample table

Total user/official evidence items actually read: **19** (11 pages fetched in full +
8 Reddit threads seen only as search-result snippets, because reddit.com/old.reddit.com
fetches returned empty). Local files (4 screenshots, trim.rs, thumb.rs, app.rs editor,
shell spec) are inventoried separately and are not counted in the 19.

| source | URL | items read | date range |
|---|---|---|---|
| Medal editor page (official) | https://medal.tv/editor | 1 page | current (©2026) |
| Medal changelog 2025 (official) | https://medal.tv/blog/posts/medal-changelog-updates-2025 | 1 page (Jan–Nov 2025 entries) | Feb–Nov 2025 |
| Medal auto-clipping page (official) | https://medal.tv/auto-clipping | 1 page | updated 2026-11-16 |
| Medal support: GIFs & stickers | https://support.medal.tv/support/solutions/articles/48001185259-how-to-add-gifs-stickers-to-your-clips | 1 article | modified 2024-07-19 |
| Medal support: long-recording clips/bookmarks | https://support.medal.tv/support/solutions/articles/48001159728-how-to-create-clips-from-a-long-recording | 1 article | modified 2025-12-10 |
| Medal Feedback (feedback.medal.tv) | /3299 GIF export; /3516 audio editing; /3911 volume >100%; /3664 subtitle timing; /4584 per-track volume sliders; /3390 new-editor regression report | 6 posts fetched in full | c.2024–2026 ("a year ago", "7 months ago", "2 months ago" per page) |
| Reddit r/MedalTV (search snippets only; full fetch empty) | /comments/1kw3c4c, /1pgdfm2, /1igju77, /1jjlv29, /1u9v4ke, /1vnnk42, /1eho2x7, /1w7tb72 | 8 threads (snippets) | mostly 2024–2026 by thread id/date context in results |
| Hacker News | https://news.ycombinator.com (search) | 0 relevant items (searched, none about Medal.tv) | — |
| Trustpilot | https://www.trustpilot.com/review/medal.tv | **unreachable: HTTP 403** on fetch; only a search-result snippet seen | — |

Local evidence: replica/screens/medal-editor-3k-timeline.png,
medal-clip-detail-ace.png, medal-clip-detail-3k-spike-planted.png (+ README),
crates/redal-clips/src/trim.rs, crates/redal-clips/src/thumb.rs,
ObsLite/src/app.rs editor_page/trim_timeline (lines 3043–3094, 3936–3989),
docs/superpowers/specs/2026-12-14-medal-shell-design.md (non-goal, lines 27–34).

## 2. Ranked lists

Counts = distinct items (posts/pages) in the sample above mentioning the theme.
**Thin = fewer than 3 mentions or a single source.** Quotes are verbatim.

### What they hate (ranked)

1. **New editor (Nov 2025) removed/regressed core tools** — 3 items (Feedback ×2, Reddit ×1).
   - "this update removed too many core tools we rely on, and unless legacy features return, a lot of us will have to migrate to other editors" — https://feedback.medal.tv/3390
   - "You can hardly edit images and gifs, there's no audio, all my downloads were removed, and the new \"layers\" in the editor suck." — https://www.reddit.com/r/MedalTV/comments/1pgdfm2/new_medal_editor_just_sucks/
2. **Audio volume workflow: detach-to-adjust, resets, 100% ceiling** — 5 items (Feedback ×3 fetched, Reddit ×2 snippets; more in search snippets not counted).
   - "I also can no longer increase volume past 100% and the setting to let me seperate Discord audio appears to be missing." — https://feedback.medal.tv/3516
   - "Since audio only has a volume range of 0-100 in the editor, if for example my microphone is too quiet, i have to lower everything else so it's audible, meaning the entire clip itself is quiet." — https://feedback.medal.tv/3911
   - "Trimming a clip in the preview window resets the per-track audio volumes back to 100%, so whatever you'd turned down comes back at full" — https://www.reddit.com/r/MedalTV/comments/1w7tb72/how_to_stop_medal_from_increasing_the_game_volume (staff-acknowledged bug, per snippet)
3. **Paywalling / watermark / lock-in / cloud-upload changes** — 2 items. **Thin.**
   - "we've used a software for years that locks us in by watermarking clips, paywalling previously free" — https://www.reddit.com/r/MedalTV/comments/1kw3c4c/medal_please_change_your_ways_feedback_from_a/
   - "from what I remember you used to be able to upload them and medal would just store them on the cloud, but now you ..." — https://www.reddit.com/r/MedalTV/comments/1u9v4ke/alternative_to_medal/
4. **Performance/crash/stability (grey screen, render crashes, editor lag)** — 2 items. **Thin.**
   - "Medal on the other hand is extremely crappy. I tried using it again after a few months, literally a gray screen popping up randomly" — https://www.reddit.com/r/MedalTV/comments/1jjlv29/medal_alternatives/
   - "limitations such as music/soundbyte length as well as its tendency to crash when rendering" — https://www.reddit.com/r/MedalTV/comments/1igju77/looking_for_an_editing_software_similar_to_medals/
5. **File corruption when moving files** — 1 item. **Thin.**
   - "Medal also corrupt files when moving file locations." — https://reddit.com/r/MedalTV/comments/1vnnk42/alternatives_to_medal

### What users love (for balance)

- **In-app editor, easy trim + effects, no extra software** — official page + 1 Reddit snippet.
  - "So I personally love Medal's editor, however limitations such as music/soundbyte length as well as its tendency to crash when rendering ..." — https://www.reddit.com/r/MedalTV/comments/1igju77/looking_for_an_editing_software_similar_to_medals/
  - "Edit your gameplay clips in the same app that you captured with—no extra software needed." — https://medal.tv/editor
- **Auto-clips named by event (Ace/3K) + bookmarks in long recordings** — official pages + local screenshots showing Ace/3K badges.
  - "The instant the game reports a kill, ace, goal, or win, Medal saves the seconds around that moment as a clip." — https://medal.tv/auto-clipping
  - "you can utilize bookmarks to quickly navigate to key moments within the session" — https://support.medal.tv/support/solutions/articles/48001159728-how-to-create-clips-from-a-long-recording

### What is missing (requested by name, ranked)

1. **Per-track volume sliders without detaching audio; >100% gain** — 3 fetched Feedback items (3516, 3911, 4584).
   - "Sometimes I do not want to completely detach the audio when tweaking the volume, as it can make the timeline really messy" — https://feedback.medal.tv/4584
   - "I would love if you guys made it like 0-300 or something." — https://feedback.medal.tv/3911
2. **Export clip as GIF** — 1 item. **Thin** (but explicit and unanswered: Medal exports MP4 only).
   - "\"Save as GIF\" or \"Export as GIF\" option for clips." — https://feedback.medal.tv/3299
   - "You'd need to use external software after downloading your Medal clip, since Medal exports as video format only." — https://feedback.medal.tv/3299
3. **Draggable subtitle/caption timing (sub-second), independent lines/colours** — 1 item. **Thin.**
   - "Subtitle time is \"fixed\" it should be something dragable, so i mean not is the seconds timeframe but it should be dragable so we have it in milleseconds." — https://feedback.medal.tv/3664
4. **Restore legacy meme/SoundBit/opacity/animation controls** — 1 long item. **Thin as a count, rich as a list.**
   - "No visibility sliders for text, GIFs, stickers, or overlays." — https://feedback.medal.tv/3390 (section "No opacity/transparency controls")
   - "Impact: This was one of Medal's most unique features. Meme-layer editing was a core reason many of us chose Medal over CapCut." — https://feedback.medal.tv/3390

### What is unsolved

1. **Trim resets per-track volumes to 100%** — staff-acknowledged bug (Reddit snippet above, 1w7tb72). 1 item. **Thin.**
2. **New-editor regressions still open** (no opacity sliders, single-step animations, no snapping guides) — Feedback 3390 author lists them as requests; staff replies promise some (music/SFX library, speed 0.25x–4x) in-thread. 1 item. **Thin.**
3. **Render crash tendency / music-soundbyte length limits** — Reddit 1igju77 snippet. 1 item. **Thin.**
4. **No GIF export** — Feedback 3299 confirms external software required. 1 item. **Thin.**

Honesty note: beyond the fetched items, search surfaced more snippets in the same
themes (e.g. Feedback /1233, /3365, /3413, /712, /3484 on volume). They were not
fetched in full and are **not counted** above; the real volume-theme count is likely
higher, which only strengthens ranking #1–2.

## 3. Medal editor feature inventory

Evidence: local screenshots (2026-12-14, user's own Medal) + official pages above.
Redal today = ObsLite editor_page: painted trim_timeline (start/end handles,
0.1 s min gap), numeric DragValues, first-frame thumbnail (thumb::first_frame,
240/320 px), Trim (lossless, keyframe-snapped) and Export ≤10 MB
(trim::export_under). No playback — explicit non-goal in the shell spec.

| feature | evidence | in Redal today? | notes |
|---|---|---|---|
| Trim by timeline drag + numeric | editor screenshot filmstrip; medal.tv/editor "Quickly trim clips" | **Yes** | Redal snaps start down to keyframe (trim.rs:92-99); Medal trim in preview had a quality bug fixed 2025-11-06 |
| Filmstrip thumbnails along timeline | both clip-detail screenshots; editor screenshot bottom strip | No (first frame only) | Biggest visual gap vs screenshots |
| Playback / playhead / transport | editor screenshot (play button, 00:00.0/00:29.2, split/loop icons) | No (non-goal) | Spec: "No video playback or audio scrubbing in the editor" |
| Text / captions / subtitles | editor screenshot left rail Text, Subtitles; changelog "Animated captions" (2025-11-20); support text article | No | Subtitle timing complaints: Feedback 3664 |
| Elements: stickers/GIFs/mem­es overlays | rail Elements; support GIF article (opacity, entrance/exit, drag/resize/rotate, timeline bar) | No | GIF *import as overlay* exists in Medal; GIF *export* does not (Feedback 3299) |
| VFX / effects / filters, zoom, speed, chroma | rail VFX; changelog 2025-11-20 (filters, playback speeds, zoom, chroma key) | No | New-editor regressions: Feedback 3390 |
| Transitions | rail Transitions; changelog multi-track + scene transitions | No | — |
| Audio: music/SFX import, multi-track balance, detachable tracks, per-track volume | rail Audio; medal.tv/editor "Multi-track audio balancing"; changelog "Detachable audio tracks" | No (recorder mixer only) | Top user complaint theme (above) |
| Record (voiceover?) in editor | rail Record | No | Screenshot rail item; semantics unverified beyond label |
| Import own media | rail Import; support import article; changelog upload music/images/SFX | No | Redal editor opens one local clip only |
| Multi-clip / montage, multi-track timeline | medal.tv/editor "Create multi-clip edits"; changelog multi-track editing | No | Redal: single-clip trim/export only |
| Render/export video, quality settings | editor screenshot "Render video"; changelog adjustable quality | Partial | Redal Export = re-encode to ≤10 MB target (over_target reported honestly, trim.rs:308-313) |
| Landscape/portrait project | editor screenshot top "Landscape" dropdown | No | — |
| Bookmarks / moments markers | support long-recording article (F8/bookmark key, Add Bookmark, click to navigate); changelog 2025-07-11 bookmark types in trimmer | No (auto-clip naming exists in recorder, no timeline markers in editor) | Medal drops bookmarks on full-session timeline instead of clips |
| Auto-clips / highlights (Ace, 3K, clutch) | screenshots (badges, "Auto Clip" tag); medal.tv/auto-clipping (updated 2026-11-16) | Partial (recorder-side auto-clip per project docs; editor shows no badge/filter) | Editor-side: no Auto-Clips filter in Redal library |
| Audio button / mute toggle on clip detail | clip-detail screenshots "Audio" button | No | Detail page has no audio control |
| Share links / Post / Copy Link, cloud sync, albums, people tags, hashtags, comments | clip-detail + library screenshots; changelog Discord bot etc. | **No — out of scope (§6)** | Local-first Redal: folder is the library |
| Session grouping, file location (On Device/Link), storage meter | screenshots + README | Partial | Redal has file size/duration; no sessions/cloud state |

## 4. Implementation notes per candidate (verified vs assumed)

Verified APIs used: Microsoft Learn via mslearn MCP (IMFSourceReader::SetCurrentPosition,
ReadSample, audio decode tutorial, WIC GIF overview, Sink Writer); Context7 for egui
(load_texture / ColorImage::from_rgba_unmultiplied / Painter — note: Context7 served
latest egui docs, **no 0.38-indexed docs**; APIs below verified against latest, and
the subset used already compiles in Redal at 0.38: Image::paint_at, TextureHandle,
Painter::rect_filled/text — see app.rs usage); local code read directly.

Perf bounds for all: editor decode is **offline/CPU, cancellable, bounded** — run on
the existing background-job pattern (spawn_job + ComThread per thread, app.rs:4052+),
never on the capture hot path; cap decoded frames/thumbnails/audio peaks; drop stale
results when clip/range changes. GPU-resident capture→encode path untouched.

### 4.1 Frame-accurate seek / preview-at-time-T (still) — effort S–M
- **Verified:** IMFSourceReader::SetCurrentPosition(GUID_NULL, VT_I8 100ns) — "does not
  guarantee exact seeking... typically seeks to the nearest key frame before the desired
  position" (learn.microsoft.com/windows/win32/api/mfreadwrite/nf-mfreadwrite-imfsourcereader-setcurrentposition).
  Recipe: seek, then ReadSample and discard until timestamp >= target ("Generally, the
  actual position will not be later than the requested position, so you can discard
  samples until you reach the desired point").
- **Verified (local):** thumb.rs FrameDecoder already does SourceReader→NV12→RGBA
  (BT.601 limited-range, nearest-neighbour downscale) for first_frame; export path
  already decodes sequentially. Extending: add seek+discard to FrameDecoder, reuse
  the NV12→RGBA conversion (extract from first_frame), cache by (path, t_100ns).
- Playhead still updates when trim handles move / user clicks timeline. Bounded:
  one in-flight decode, cancel token, max ~2 frames cached. Risk: seek cost on
  long-GOP files; mitigate with keyframe-index from trim.rs Sample table
  (pts/keyframe already parsed) to estimate seek target.

### 4.2 Thumbnail strip along timeline — effort S (on top of 4.1)
- **Verified:** same seek+decode; egui Painter/Image paint_at per strip cell
  (already used in clip_card, app.rs:4016-4019). Generate N=max_width/cell_width
  thumbs (cap e.g. 64), lazily left→right on background job, placeholder until ready.
- Medal screenshots show exactly this filmstrip under the scrub bar. Replaces the
  flat track rect in trim_timeline with cells; handles/span paint unchanged.
- Risk: memory — 64 × (160×90×4) ≈ 3.7 MB RGBA, fine. Cancel on clip change.

### 4.3 Video playback in egui — effort L
- **Verified:** egui has no video pipeline (shell spec non-goal; Context7 egui docs
  show only texture/image display). Mechanism would be: background decoder thread
  (SourceReader NV12, seekable as in 4.1) → RGBA ColorImage → ctx.load_texture per
  frame (load_texture warns: call once per texture, not per frame in GUI code) →
  Image::paint_at, paced by egui repaint requests. Audio via separate decoded-PCM
  path + WASAPI output — **assumed complexity, not verified end-to-end here.**
- **Not recommended as first slice:** per-frame texture upload churn, A/V sync,
  scrub responsiveness. The still-preview (4.1) + filmstrip (4.2) cover trim
  decisions at a fraction of the cost. Revisit only if playback is demanded.
- egui-video crate exists (docs.rs egui-video 0.5.2) but backend/license/ffmpeg
  dependence **unverified** — do not adopt without license + runtime-FFmpeg audit;
  Redal rule: FFmpeg is dev-only. Flagged, not recommended.

### 4.4 Audio waveform rendering — effort S–M
- **Verified:** IMFSourceReader audio decode (learn "Tutorial: Decoding Audio":
  MF_SOURCE_READER_FIRST_AUDIO_STREAM, SetCurrentMediaType to PCM, ReadSample loop,
  ConvertToContiguousBuffer+Lock). Compute per-pixel-column min/max peaks from PCM
  on a background thread; draw with Painter::line_segment/rect_filled (verified in
  Context7 egui Painter docs; line_segment already a standard egui API).
- Bounded: peaks array = timeline width × 2 floats; decode cancellable; skip video
  stream selection for speed (tutorial step 1). Redal clips have a single AAC track
  (trim.rs Track/soun) — waveform is mixdown only; per-track (game/mic) waveform
  needs separate track decode (**assumed** feasible only if recorder stores separate
  tracks — check save path; trim.rs currently sees one audio track).
- Medal screenshots do not clearly show a waveform (editor screenshot lower area is
  dark/empty at this zoom) — evidence for waveform is user-expectation, not Medal
  screenshot. Label: requested-by-analogy, thin direct evidence.

### 4.5 Volume trim (gain/mute per clip, export-time) — effort M
- **Verified:** trim.rs export_inner already decode→re-encode video via MF MFT and
  carries AAC packets across unchanged (ADTS-wrapped). Gain requires decoding audio
  (4.4 recipe), scaling PCM samples, re-encoding AAC, then muxing — i.e. extend
  export_under with an audio gain stage; lossless trim() stays packet-copy and
  **cannot** change volume (by design — label in UI).
- UI: Slider/DragValue 0–300% (addresses Feedback 3911/4584 head-on; egui Slider +
  DragValue verified via Context7). Persist gain per export, not per clip (no DB).
- Risks: AAC re-encode generation loss; priming-delay sync (realtime-media-pipeline
  skill: AAC priming). Keep gain=100% path byte-identical to today.

### 4.6 Caption/text burn-in — effort L
- **Verified:** drawing text overlay per frame is possible in the export decode loop
  (CPU RGBA manipulation, like thumb.rs conversion), then encode via existing
  mf::encode_frames_h264. egui Painter text is UI-only — **not** reusable for burn-in.
- Needs: text layout/wrap/position, font loading (system fonts via Windows APIs —
  **assumed**, unverified here), timed caption list with ms timing (Feedback 3664 asks
  exactly this). No new crate assumed; fontdue/ab_glyph would need license check
  (MIT/Apache-2.0 candidates exist but **unverified** for this project — check first).
- Defer: highest effort, thinnest evidence (1 Feedback item). Still-preview (4.1)
  is prerequisite to even place captions visually.

### 4.7 GIF export — effort M
- **Evidence:** Feedback 3299 (Medal cannot; external software needed). Redal can
  differentiate cheaply.
- **Verified options:** (a) WIC GIF encoder (learn "GIF Format Overview": WIC encoding
  API, encoder ignores basic options) via windows crate — no new crate, Windows-only
  (Redal is Windows-first; Linux/macOS ports would need fallback). (b) Rust gif crate:
  crates.io shows "License: MIT OR ..." / lib.rs "MIT/Apache" — **license verified as
  permissive-family via search snippet; exact SPDX must be re-checked in Cargo.toml
  before adoption.** Avoid zengif (default features pull AGPL zenquant — search result).
- Pipeline: decode range (existing FrameDecoder), downscale + frame-skip to ≤15 fps,
  cap dimensions (e.g. 480p) and frames (e.g. ≤300) — bounded, cancellable, background.
  Reuses export_under range/budget UX. Note GIF has no audio — say so in UI.

### 4.8 Bookmarks / moment markers on editor timeline — effort S
- **Verified (Medal):** support article — bookmarks on long-recording timeline,
  click to navigate, Add Bookmark button; auto-clip events drop bookmarks in
  full-session mode (auto-clipping page).
- **Redal:** store markers as sidecar JSON next to clip (path + t_100ns list) — no DB,
  folder-is-truth preserved; paint triangles in trim_timeline (Painter, trivial);
  click marker → seek preview (4.1) / snap trim start. Recorder auto-clip events
  (Ace/3K naming already exists recorder-side per project docs) can seed markers.
- Cheapest feature in this list; pairs with 4.1/4.2.

## 5. Fix plan — top QoL additions (evidence × cheapness)

1. **Preview-at-playhead still + clickable timeline** — S–M. Evidence: Medal detail/
   editor screenshots (scrub filmstrip + frame), spec non-goal explicitly calls this
   gap out. First slice: seek+discard in FrameDecoder, still updates on handle drag
   end / click; click sets nearest handle's time. No playback.
2. **Filmstrip thumbnail strip** — S (after #1). Evidence: every Medal screenshot.
   First slice: 32-thumb background generation, painted cells in trim_timeline.
3. **Bookmarks/moment markers (sidecar)** — S. Evidence: Medal support + auto-clipping
   pages; local Ace/3K badges. First slice: manual add at playhead, click-to-seek,
   persisted sidecar; seed from auto-clip event time if recorder exposes it.
4. **Export-time volume slider 0–300% + mute** — M. Evidence: strongest user theme
   (5 counted items; Feedback 3516/3911/4584). First slice: gain stage in
   export_under only (trim stays lossless), default 100%.
5. **GIF export (bounded)** — M. Evidence: Feedback 3299 (thin count, zero competition
   from Medal). First slice: ≤480p, ≤15 fps, ≤10 s from current trim range, WIC or
   gif-crate (license re-check), background job.
6. **Audio waveform under timeline** — S–M. Evidence: thin/analogical (not clearly in
   screenshots) but directly supports #4 and trim-by-loudness. First slice: mixdown
   peaks, cancellable decode, painted min/max columns.
7. **(Later) Caption burn-in with ms timing** — L, thin evidence (Feedback 3664).
   Only after #1; scope to single-line bottom captions first.
8. **(Later/only if demanded) Real playback** — L. See §4.3; stills first.

Explicitly not planned: multi-track timeline, transitions/VFX/memes/stickers,
multi-clip montages — evidence is Medal-feature parity, not user pain (new-editor
regression complaints are about Medal removing them; Redal never had them).

## 6. Out of scope for Redal

- Uploads/share links/Post — cloud service; Redal is local-first, folder is truth.
- Accounts/login/profiles/follows — no server identity in v1 architecture.
- Cloud sync/backup/mobile companion — Medal Premium surface; contradicts local-first.
- Social: comments, likes, albums, people tags, hashtags, quests, Discord bot — product surface, not recorder QoL.
- Watermark/premium gating — the complaint theme itself (§2); Redal exports are clean files.

## Verified vs unverified

- verified: local Redal capabilities (trim.rs/thumb.rs/app.rs read directly);
  Medal editor inventory (screenshots + official pages fetched);
  IMFSourceReader seek semantics + audio decode recipe (Microsoft Learn);
  egui load_texture/ColorImage/Painter APIs (Context7, latest docs — 0.38 not indexed);
  WIC GIF encoder existence (Microsoft Learn); gif crate permissive license family (crates.io/lib.rs snippet).
- unverified: egui-video crate license/backend (do not adopt unchecked);
  per-track (game vs mic) waveform feasibility (depends on recorder track layout);
  font crate choice for burn-in; exact egui 0.38 API deltas vs latest docs;
  Reddit quotes beyond search snippets (full pages returned empty — snippets only);
  Trustpilot content (403 unreachable).
