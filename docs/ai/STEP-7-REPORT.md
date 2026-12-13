# Step 7 report — tray service + UI, library, trim, export

**Status: IMPLEMENTED except the runtime gate measurement, which waits for the
Step 6 soak to finish (UI cannot take the foreground mid-soak).**

## What landed

- **Library data layer** (`library.rs`, shared by lib + both binaries):
  folder scan (newest first), `mvhd` duration probing by box-seeking,
  rename/delete by bare file name with traversal + overwrite refusal.
  CLI: `probe library [list|rename|delete|trim|export]`.
- **UI process** (`src/bin/redal-ui.rs`, eframe/egui glow): separate binary,
  clip grid (name/duration/size columns), decoded-frame thumbnail preview,
  rename, two-step delete, recorder status (mutex probe) + Save clip via the
  existing named events, lossless trim controls, ≤10 MB export button.
  Unslop light pass: even 4px-rhythm spacing, recorder status dot, aligned
  numeric columns. Segoe UI loaded from system fonts (eframe built without
  bundled fonts for the license allow-list; `BSL-1.0` allowed for egui's
  hard-wired clipboard stack, reason recorded in `deny.toml`).
- **Lossless trim** (`trim.rs`): full MP4 sample-table parser (stsz/stco/co64/
  stsc/stts/ctts/stss/avcC/esds), keyframe-snapped cuts, AVCC→Annex-B with
  SPS/PPS re-insertion, ADTS re-wrap for AAC, muxide re-mux. Verified on a
  real recorder clip (clean decode, zero warnings) and on a foreign B-frame
  ffmpeg clip (decode clean; presentation approximated by decode time —
  muxide's `write_video_with_dts` desyncs sample tables on reorder streams,
  verified twice, so it is deliberately not used).
- **Export** (`trim.rs::export_under` + `mf.rs::encode_frames_h264`):
  lossless trim → MF SourceReader decode → hardware H.264 encode at a
  target-derived bitrate (zero-B codecapi requested; this MFT reports the
  property unsupported and may still emit B-frames, handled by decode-order
  feeding as above) → mux with the original AAC packets. Verified: a
  17.3 s segment exported to 9.5 MiB (target 10 MB), decode exit 0.
- **Architecture** (`replica/architecture.md`): native service + UI over the
  folder/named-events IPC; clips folder is the source of truth, no DB in v1.

## Verification (Verified)

- `cargo clippy --workspace --all-targets -- -D warnings` clean.
- `cargo nextest run --workspace`: 44 passed (library, trim synthetic,
  thumbnail + export on the recorder fixture, UI state flow, ring/audio).
- `cargo deny check`: ok (advisories/bans/licenses/sources).
- Real-file checks via ffprobe/ffmpeg (dev only): recorder-clip trim and
  B-frame trim decode exit 0; export 9.5 MiB ≤ target, decode exit 0.

## Gate measurement still owed (Unverified until soak ends)

Step 7 gate: "closing the UI frees nearly all of its memory and leaves the
service unaffected." Protocol once the soak finishes: launch `redal-ui`
against the soak recorder's folder, sample UI process working set, close it,
confirm recorder pid survived and its WS/handles are unchanged. The
separation is by construction (separate binary, folder+events only), but
the gate number is not yet measured — do not report it as passed until run.

## Known limits

- Trim/export run synchronously on the UI thread (large clips will freeze
  the window briefly); no thumbnails in the grid itself (preview only).
- Foreign B-frame sources: trim/export presentation timing approximated by
  decode time (≤2 frames); Redal's own zero-B recordings are exact.
- Export bitrate is one-shot CBR; `over_target` is reported, not retried.
