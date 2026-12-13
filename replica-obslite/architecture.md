# Architecture: Redal (a rebuild of ObsLite's core features, Windows desktop)

Scope: Full Windows app from `recon.md` (S01–S17, F01–F15), for Redal v1. Redal additions (library/thumbnails/trim/≤10 MB export, F16) are included as must-haves and marked as additions. Linux/macOS/`--selftest` are out (recon skip row).
Date: 2026-12-14 · Inputs: `replica-obslite/recon.md`, `replica-obslite/features.csv` (must 21 / should 14 / could 10 / skip 5)

## Stack

The web defaults in the skill (Next.js, Postgres, Stripe, Resend, Vercel) are replaced wholesale: this is a single-user local desktop app, and the user already has a proven native stack. No accounts, payments, email, or hosting backend exist in the recon — inventing them would be scope the original does not have.

| layer | choice | why |
| --- | --- | --- |
| app / UI | Rust 1.100.1 (MSVC, edition 2024), single binary; eframe/egui on glow; Segoe UI loaded at runtime | Already proven in Redal's Step 7 UI; native window, no bundled browser/webview payload; runtime system font avoids bundled-font licence cost |
| video capture | Windows APIs via the `windows` crate: DXGI Desktop Duplication for displays (incl. exclusive fullscreen), Windows Graphics Capture for windows | The two documented capture behaviors (F05); frames stay GPU-resident, no CPU readback on the hot path (AGENTS rule) |
| GPU composite | D3D11 (one immediate context per thread): canvas does region crop, stretch-to-16:9, webcam PiP, output scaling, NV12 conversion | Region/webcam/scale are documented live/while-recording operations (F06/F07); GPU work keeps idle + recording CPU near zero |
| encode | Media Foundation MFTs: hardware H.264 (NVENC / Quick Sync / AMF, probed, order logged) with software fallback; AAC; keyframe requested every 2 s and on record/replay starts | H.264+AAC MP4 "plays everywhere" (recon #2); clips start on IDR; FFmpeg is dev/verification only, never runtime |
| audio | WASAPI via the `windows` crate: system loopback (Default or specific device), microphone, per-app loopback (Windows 10 2004+) | Covers all three documented mixer channels (F08/F09); per-app loopback is Redal's Step 5 blocker, so it is a spike-verified item, not an assumption |
| mux / files | In-process MP4 writer: fragmented while recording, finalized to a regular MP4 on normal stop, last recording repaired at next start; atomic settings writes | Crash-safety is a must-have feature (F14), not a library afterthought |
| persistence | One settings **document** (JSON; beside-the-exe portable override) + the clips folder itself. No database server, no accounts | Folder-as-source-of-truth is Redal's existing Step 7 decision; the document matches every documented settings behavior (defaults, `.bad` preservation, portable copy, export) |
| tray / hotkeys / notices | Win32 tray icon; global hotkeys via Win32 registration (key-alone push-to-talk needs raw-input watching, a documented behavior); opt-in Windows toast; 2 s capture-excluded flash window | All are documented Windows-only surfaces (S14/S17, F09/F12) |
| background work | Internal threads only: capture/CFR producer, audio mixer, bounded encode queue, preview producer (rests when covered/minimized/off), settings-retry, startup repair | No cron, queues-as-a-service, or webhooks exist in a desktop recorder; bounded queue + dropped-frame reporting are the documented backpressure behavior |
| updates | Interface only in v1 architecture: startup/manual check → available/up-to-date/failed → user-initiated download with hash verification before any install | Recon F15 behavior without adopting their release/signing infrastructure (skip row); hosting/signing is a ship-time decision |
| build / verify | Windows MSVC release builds; MSI + portable zip later; `cargo fmt/clippy -D warnings/nextest/deny/machete` gates; existing `tools/probe` CLI as oracle + ffprobe/ffmpeg **dev-only** decode checks | Same measurement discipline as the development plan: no gate pass, no next phase |

Crate seam: the recorder engine (capture/composite/encode/audio/mux — screens S01–S08, S14) sits behind narrow interfaces (video source, audio channel, encoded-packet sink); the file layer (`redal-clips`: library/trim/thumbnail/export, F16) depends only on files in the clips folder. UI depends on both. That seam is what lets library/trim work identically on files the recorder wrote yesterday or years ago.

## Schema

Tables: 7 logical tables in `schema.sql` (SQLite dialect — embedded, local; Postgres types from the skill template are swapped because there is no server). **Physical v1 mapping:** `settings`, `sources`, `audio_channels`, `hotkey_bindings`, `update_info`, and the pending-repair pointer persist inside the settings document (that is the documented, portable, hand-editable form); `media_files` is a rebuildable index over a folder scan — delete it anytime and the scan recreates it, the folder is truth. The SQL is the contract both forms must uphold.

Access rules: **data-layer checks.** Single local profile (`profile_id = 'local'`); every read/write is scoped to it in the data layer. No RLS, no auth, no network identity — there is no second user to protect data from, and pretending otherwise would add a login the original does not have.

Hard constraints carried from the recon (these are the point of the schema):

- Exactly one active video source per profile (partial unique index on `sources`), but at most one app-audio source and one webcam — enforced by the app layer when adding (video source replaces, app/webcam are singletons).
- One audio channel per kind (`desktop`/`mic`/`application`) — unique index; the application channel cascades with its source.
- A hotkey combination belongs to at most one action at a time (unique on `hotkey_bindings.combo`); setting a taken combo *steals* it in one transaction, matching S13.
- `media_files.path` is unique and name allocation is create-new with ` (2)` suffixes — never overwrite (F02/F10 edges).
- Only one `pending_repairs` row can exist (singleton PK) — repairs only the last recording (F14).
- `max_replay_seconds` 5–600, `fps` ∈ {30,60}, `preview_fps` ∈ {5,10,15,30}, quality preset and output scale are closed enums (checks), matching S10–S12.
- Region/webcam rectangles must have positive size when present; a region that no longer fits its source stops the recording (app-layer check at use time, F06 edge).

## API

No HTTP API exists or is needed. "Routes" are the app's internal commands — every entry point that can trigger a flow (button, tray menu, hotkey, menu item, file layer) maps to one command handled by a single recorder state owner. Who = the local user in all rows (no other caller exists).

| method path | does | who | input | output | flow |
| --- | --- | --- | --- | --- | --- |
| `record.toggle` | Start (preparing→recording) or stop+finalize a recording | UI / hotkey / tray | — | state + saved file path or error | F01, F03 |
| `record.pause_toggle` | Pause/resume the recording gaplessly | UI / hotkey / tray | — | paused state; timer shows file time | F04 |
| `replay.toggle` | Start/stop the replay buffer | UI / hotkey / tray | — | buffer state; tray visual state | F02, F03 |
| `replay.save` | Write buffered seconds to a new keyframe-first MP4 | UI / hotkey / tray | — | replay file path | F02 |
| `source.add` | Add/replace a source of a kind from its picker | UI | kind + picker reference (display/window/app/camera) | source row; app kind adds a mixer channel | F05, F07, F08 |
| `source.select` | Confirm picker choice / set active video source | UI | source id | active source label | F05 |
| `source.remove` | Remove app-audio or webcam source | UI (right-click) | source id | source + its channel gone | F05–F08 |
| `source.set_region` | Set/clear the crop rectangle | UI (drag on preview) | rect or null | cropped output geometry | F06 |
| `webcam.set_rect` | Move/resize the webcam overlay (live) | UI (drag / corner drag) | rect | persisted rect | F07 |
| `audio.set_volume` | Set a channel's live volume | UI (slider) | channel, dB (−∞…+12) | meter/limiter state | F09 |
| `audio.set_muted` | Mute/unmute a channel (even mid-recording) | UI / hotkey (mic) | channel, bool | effective gain 0 or set | F09 |
| `audio.push_to_talk` | Gate mic audibility while held | hotkey held/released events | held bool | mic gated state (grey meter) | F09 |
| `screenshot.take` | Write a full-res PNG (region + webcam applied) | UI / hotkey / tray / preview menu | — | PNG path or name-taken/write error | F10 |
| `settings.apply` | Apply the edited draft (OK) and persist atomically with retry | UI | full settings draft | applied settings or save-failed status (retry queued) | F11 |
| `tray.action` | Any tray-menu control action | tray menu | action enum | same result as the UI equivalent | F12 |
| `window.show` | Show/raise the main window (tray click, relaunch) | tray / second launch | — | window visible; no second instance | F12 |
| `files.show_recordings` | Open the output folder in Explorer | UI (File menu) | — | folder os-opened | F13 |
| `settings.export` | Write a settings copy to a chosen path | UI (File menu) | destination path | exported file or honest failure | F13 |
| `startup.repair_pending` | Repair the last fragmented recording, once, before UI settles | automatic at launch | pending-repair pointer | regular MP4 + pointer cleared (cleared *before* repair so a failing repair cannot loop) | F14 |
| `update.check` | Ask the (own) release endpoint for the latest version | startup if enabled / File menu | — | available / up-to-date / failed outcome | F15 |
| `update.skip` | Silence this version until the next release | UI dialog | version | skipped version stored | F15 |
| `update.apply` | Download + hash-verify + install + reopen (installer copies only) | UI dialog | version | installed; blocked while recording/buffer runs | F15 |
| `library.list` | Scan the clips folder (newest first, probed durations) | UI / CLI oracle | folder | media file entries | F16 (Redal) |
| `library.rename` | Rename a clip by bare filename, refusing traversal/overwrite | UI / CLI oracle | old name, new name | renamed entry or error | F16 (Redal) |
| `library.delete` | Delete a clip by bare filename (two-step in UI) | UI / CLI oracle | name | removed entry or error | F16 (Redal) |
| `library.thumbnail` | Decode one frame as the clip's thumbnail | UI | media file, timestamp | NV12 frame | F16 (Redal) |
| `trim.lossless` | Keyframe-snapped lossless trim to a new file | UI / CLI oracle | file, start, end | trimmed MP4 (decode-verified in tests) | F16 (Redal) |
| `export.under_limit` | Trim + re-encode to ≤10 MB with honest over-target reporting | UI / CLI oracle | file, start, end, target bytes | export file + over_target flag | F16 (Redal) |

Webhooks in: none. Webhooks out: none. Network surface total: the opt-in update check (once at startup or on demand) and a user-initiated update download; no telemetry (recon Privacy).

Jobs: capture/CFR producer (continuous while recording or buffer runs; repeats last frame when still, counts dropped slots); audio mixer pacing (continuous, fills silence, limiter); encode/mux writer (drains the bounded queue; a write/full-disk/encoder error stops the recording immediately, keeps and finalizes what exists, and reports why); preview producer (preview-fps ticks, rests when window is off/covered/minimized); settings persistence retry (every 1 s while a save is failing, status shown); startup repair (once, F14); update check (startup if enabled, F15).

## The parts that bite

- time zones / DST: filenames are local wall-clock stamps (`2026-10-16 13-45-02.mp4`); a fall-back DST hour can repeat a stamp — collision suffixes (` (2)`) are the mechanism, already documented. Media time is *not* wall-clock: one QPC origin in `i64` 100 ns units, never milliseconds, never local time (AGENTS). `started_at` in the index is stored UTC ISO-8601; the filename stays local.
- idempotency: hotkey, tray, and button can all fire the same toggle — every command serializes through one recorder state machine, and toggles are state-based, not edge-based, so a doubled event is a no-op the second time. File creation is create-new; settings writes are whole-document atomic replaces, safe to retry.
- races: pause vs save-replay vs stop vs quit-during-save (quit waits for the write); window/source resize invalidating a region mid-recording (stop + message, F06); device unplug mid-recording (meter to silence, default substitution, channel stays chosen); encoder stall (bounded queue, slots dropped and counted, never unbounded buffering).
- rate limits: none applicable — no API growth; the only network call is the update check, at most once per start plus manual.
- file size limits: recording length is bounded only by disk; a full disk or unwritable folder stops the recording at once (kept + finalized + message), never discovered at Stop. The replay buffer is duration-bounded (5–600 s) but needs the byte cap from the development plan (H1) on top, or a 600 s buffer at high bitrate is gigabytes.
- search: library is a folder scan with per-file duration probing — fine at clip-library scale; no index/search engine until a folder gets big enough to measure pain.
- realtime: preview is a sampled view (5 fps default, up to 30, off switch) decoupled from the recording clock; preview rests when covered/minimized (documented CPU behavior). A/V sync rides one recording clock; drift over long clips is measured in the proof phase, not assumed.
- offline: fully offline by design; update check failure is a reported outcome, never a blocker.
- email deliverability: N/A — no email exists.
- multi-tenancy: N/A — one local profile. "Portable beside-exe settings" is the profile-switching mechanism (F13), not multi-tenancy.
- GDPR / deletion: no accounts, no telemetry, nothing leaves the machine except the update check. Deletion = the local files/settings; uninstall-keeps-settings is their documented behavior — Redal decides its own at ship time.
- platform edges that bite: exclusive-fullscreen games need the duplication path even when a *window* source is chosen (F05); a locked Windows session delivers no frames; without a GPU driver Windows recording cannot start at all (distinct from the software-encoder fallback); first-run SmartScreen on an unsigned binary; hotkeys can be stolen by other apps (registration failure must surface in the status bar, F09/F11); while Settings is open, global hotkeys are off.

## Build order

1. **Vertical slice** — ugly, end-to-end, proves the stack on real files:
   Screens S01 (minimal), S02, S03. Tables: `settings` (document, defaults only), `media_files` (scan index), `pending_repairs`. Routes: `record.toggle`, `replay.toggle`, `replay.save`, `startup.repair_pending`.
   Flow: launch → Start Recording → playable MP4 (ffprobe keyframe-first + ffmpeg decode clean via the oracle); buffer on → Save Replay → playable MP4; kill mid-recording → relaunch repairs it. No library UI, no settings UI, no tray yet — defaults hardcoded from the recon, files verified by script.
2. **Must-haves** (features.csv must ×21, by area):
   - capture: window source + picker + fullscreen fallback (S05, `source.add/select`), software-encoder fallback, CFR dropped-frame counting (S02 status).
   - audio: desktop + mic channels with devices/meters/mute (S08), then per-app audio (highest-risk must — spike first), live volume (F08, F09).
   - recording: pause/resume (F04), quality presets + output naming (S10 fields without the page yet), crash-repair hardening (F14).
   - shell: tray + minimize-to-tray (S14, F12), global hotkeys for the 7 actions (`tray.action` equivalents), settings dialog all 5 pages (S09–S13, `settings.apply`).
   - Redal musts: library scan/rename/delete, lossless trim, ≤10 MB export behind the file seam (F16 routes), still CLI-oracle-driven before any library screen exists.
3. **Should-haves** (×14): region + stretch + cursor (F06), webcam PiP (F07), screenshot (F10), preview FPS + Enable-Preview off, hide-from-capture, scaled output resolutions, limiter notice, RNNoise, settings-file safety (`.bad`/never-overwrite), Show Recordings, status-bar completeness, library thumbnails. Screens S06, S07, S15 join here.
4. **Could-haves** (×10), then entrepreneur fixes: push-to-talk + second hotkey combos, flash notice (S17), opt-in notifications, export/portable settings, window-geometry restore, single-instance bring-forward, update check/apply (S16, F15), 11-language UI in Redal's own words. Then `/replica-entrepreneur` findings land here once it has run — not before.
