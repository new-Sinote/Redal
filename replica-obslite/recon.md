# Recon map: ObsLite (Windows desktop)

Scope: Full Windows app — every documented screen and state of the Windows build (record, replay buffer, sources, mixer, settings, hotkeys, tray, files, screenshots, updates). Linux/macOS builds and the `--selftest` CLI are out of the chosen slice. Redal-only additions (library, trim, ≤10 MB export) are marked as such in `features.csv`; they are not ObsLite features.
For: Redal v1 (own Windows clipper; recon is a clean-room UX/functional map, not a code adoption)
Date: 2026-12-14

Terms check: Obs Lite is free and open source (MIT), has no account, and states it is independent of and not affiliated with the OBS Project / OBS Studio, whose names are trademarks of their owners (#1, #2). No account terms were found that would restrict studying public descriptions; per skill rules this recon uses public sources only regardless.

Method: public sources only, read at human speed. No source code read for this recon (no `src/`, no decompilation, no network-call logging), no login (none exists), no scraping/bulk download. Reference screenshots were not captured this pass — `screens/` is reserved for them (never shipped); screen layouts below are as described in the public docs, and every unobserved picker/dialog layout is flagged as a gap rather than invented.

## Sources

| # | source | URL | notes |
| --- | --- | --- | --- |
| 1 | Marketing site (features, positioning, FAQ, download) | https://25dark25.github.io/ObsLite/ | Core loop in their words; feature cards (replay 5–600 s, per-app audio, crash-safe MP4, hotkeys, tray, 11 languages); vendor perf claims treated as marketing, not spec |
| 2 | Public README (rendered docs page: Interface, Features, Configuration, Known limitations, Privacy) | https://github.com/25Dark25/ObsLite | Most complete feature list; defaults (20 s replay, 60 fps, medium quality, Ctrl+Alt+R/P, Videos folder); settings file described as `%APPDATA%\obs-lite\settings.json` |
| 3 | Changelog (public doc) 0.9.0–0.9.10 + Unreleased | https://github.com/25Dark25/ObsLite/blob/main/CHANGELOG.md | Behavior edges: second hotkey combo, push-to-talk, preview FPS, notifications/flash notice, single-instance, stretch-to-16:9, quality presets, failure handling. Unreleased items flagged where used |
| 4 | Releases / download assets | https://github.com/25Dark25/ObsLite/releases | Installer (MSI) + portable zip, PGP signature + SHA-256 verification flow; status 0.9.10 "early", tested mainly on the author's machines (#2) |
| 5 | Author's public posts | https://www.reddit.com/r/madeinrust/comments/1yc2k9g/obs_lite_a_7_mb_screen_recorder_for_windows_and/ · https://www.reddit.com/r/coolgithubprojects/comments/1y69tep/obs_lite_my_rust_screen_recorder_with_an_obsstyle/ | Author's own summaries; corroborates feature list, no new screens |
| 6 | AlternativeTo listing (secondary) | https://alternativeto.net/software/obs-lite/about | Independent listing; feature summary only |
| 7 | itch.io mirror note (secondary) | https://25dark.itch.io/obs-lite | "Moved to GitHub" pointer; no features |
| 8 | Stringers analysis (secondary, low weight) | https://stringers.io/en/news/github-25Dark25_ObsLite.html | Positioning analysis; not used for screen facts |

Gaps (honest): no help center, no pricing page (free, no tiers), no app-store listing, and no public walkthrough video was found in search — so picker layouts (display/window/app/camera choosers) and exact Settings field order/types are **not observed**; only their existence and contents are documented. The user's own copy was not run in this pass, so live states (empty, error dialogs) beyond what the docs describe are marked inferred where listed.

## Core loop

Open Obs Lite, press Start Recording (or Ctrl+Alt+R) — it records the main display and desktop audio at 60 fps to MP4 in the Videos folder with no setup — and, for moments that already happened, run the replay buffer in the background and press Save Replay to keep the last seconds. Evidence: #1 "Recording in under a minute" (Install → Record → Done), #2 Quick start and Features. Redal's difference: it wraps this loop in a library with trim/≤10 MB export (Redal additions, not in ObsLite).

## Screens

States column: only states actually seen in, or explicitly described by, the public docs are listed; "inferred" = plausibly implied, not documented.

| ID | screen | route / how to reach | purpose | key components | states seen |
| --- | --- | --- | --- | --- | --- |
| S01 | Main window (idle) | Launch the app | Preview + sources + mixer + controls in one window (OBS-style layout) | Preview pane; Sources dock; Audio Mixer dock; Controls dock; File menu; status bar | filled (default display + desktop audio configured); preview on/off (Enable Preview untick stops drawing, ~⅓ less CPU); window covered/minimized → meters and preview rest |
| S02 | Main window (recording) | Start Recording button or Ctrl+Alt+R | Shows recording in progress | Stop Recording + Pause button; red recording indicator + elapsed timer in status bar; dropped-frame counter | preparing (encoder start 0.2–1 s, that span not recorded, status shows preparing); recording; finishing (closing during save waits for the write to complete) |
| S03 | Main window (replay buffer running) | Start Replay Buffer button or its hotkey | Buffer keeps last seconds encoded in memory | Start/Stop Replay Buffer toggle; Save Replay button appears beside it; tray half-transparent | replay alone; replay + recording together (recording starts at once on a forced keyframe; pausing a recording does not pause the buffer) |
| S04 | Minimized to tray / hidden window | Minimize with "minimize to tray" on; or covered by a game window | Keep capture/hotkeys alive with no window | Tray icon (S14); window keeps no taskbar button but stays in Alt+Tab | minimized-to-tray; covered-by-other-window (preview/meter drawing rests, resumes when visible) |
| S05 | Sources dock + Add (+) menu and source pickers | Sources dock "+" button | Choose the one video source (plus optional webcam / app-audio) | Source rows with labels (e.g. "Display 1 (1920×1080)"); "+": Display Capture, Window Capture, Application Audio Capture, Video Capture Device; per-type picker (layout unobserved — gap) | display source; window source; app-audio source (adds mixer channel); webcam source; long titles truncated with "…" + hover tooltip |
| S06 | Source right-click options | Right-click a source row | Per-source behavior | Capture Cursor toggle; Stretch to 16:9; Select Region…; Remove (app-audio/webcam only) | cursor on/off; stretch on (does nothing when a region is selected); region selected |
| S07 | Region selection on preview | S06 → Select Region…, then drag on preview | Record/screenshot only part of a display or window | Drag rectangle over preview; GPU-cropped output | region set; region no longer fits after source resize → recording/screenshot stops with a message instead of recording the whole source |
| S08 | Audio Mixer dock | Always visible in main window | Mix desktop + mic (+ optional one app) live | Per-channel stereo meter with peak hold; volume slider (100% at centre, up to +12 dB, moves only by its handle, double-click returns to 100%); dB readout; mute button; limiter notice when channels together would clip | active; silent; muted (also mid-recording); push-to-talk waiting (meter grey, respected mute); device unplugged → meter drops to silence / default device substituted |
| S09 | Settings — General | Controls → Settings → General | Language, window behavior, notifications, update check | Language choice (system or one of 11); minimize-to-tray toggle; show-notifications toggle; hide-from-capture toggle; update-check toggle | OK applies / Cancel discards; save failure → status-bar message, choices apply in memory and retry until writable |
| S10 | Settings — Output | Settings → Output | Where files go and at what quality | Recording path field + Browse folder picker; quality preset list (presets incl. 6/9/12/18/24 Mbit/s at 1080p60, default medium); maximum replay time (5–600 s, default 20) | empty/relative path refused; picker owned by main window (stays in front) |
| S11 | Settings — Audio | Settings → Audio | Devices and mic processing | Desktop-audio device (Default or specific); microphone device; noise-suppression toggle (RNNoise) | default devices; specific device; chosen device unplugged at start stays chosen (default used until it returns); PTT registration failure → mic heard as before + status message |
| S12 | Settings — Video | Settings → Video | Output size and frame rates | Scaled output resolution (native / 1440p / 1080p / 720p, downscale-only, aspect preserved); capture FPS 30/60; Preview FPS 5/10/15/30 (default 5) | native; scaled down; preview rate independent of recording rate |
| S13 | Settings — Hotkeys | Settings → Hotkeys | Global hotkeys for 7 actions | One capture field per action (Start/Stop Recording, Pause/Resume, Start/Stop Replay Buffer, Save Replay, Screenshot, Mute Mic/Aux, Push-to-talk); "+" adds a second combination, "×" removes it; click field then press keys; Esc cancels only the field | waiting-for-keys; conflict → combination taken from the other action; Super/Win key not accepted (keeps waiting); clearing first combo promotes the second. Defaults documented only for Ctrl+Alt+R and Ctrl+Alt+P |
| S14 | System tray icon + menu | Minimized to tray or always-present icon; right-click icon | Control without the window; shows state at a glance | Icon (grey idle / colour recording / half-transparent replay-only); menu: start/stop + pause recording, start/stop replay buffer, save replay, screenshot, show window, exit; left-click shows window | idle; recording; replay-only; while Settings open the tray refuses to start recording/replay ("close Settings first" — documented in changelog) |
| S15 | File menu | Menu bar → File | File-level actions | Take Screenshot; Show Recordings (opens output folder); Export Settings (save dialog; a `settings.json` next to the portable exe makes it fully portable); Check for updates… | folder picker owned by main window; export over the in-use settings file reports failure honestly |
| S16 | Update notice dialog | Startup check finds a newer release; or S15 → Check for updates…; or status-bar update link | Tell the user a new version exists | Message + Web / Download (or Update now for installer copies) / Don't remind me; up-to-date and check-failed outcomes reported too | new version; up to date; check failed; skipped version still reachable via status-bar link. Update-now blocked while recording/replay runs |
| S17 | Hotkey flash notice | Hotkey starts/stops recording or replay buffer (notifications on) | Confirm from inside a game that the hotkey worked | Small notice at top-centre of screen, ~2 s, no clicks/focus, excluded from every capture | shown 2 s then gone; replaces itself if hotkeys repeat quickly |

## Flows

```
F01 Record a clip and stop
    S01 -> (Start Recording / Ctrl+Alt+R) -> S02 preparing -> S02 recording -> S02 finishing -> file in Videos folder ("2026-10-16 13-45-02.mp4")
    happy path clicks: 1 from launched idle window (or 1 hotkey)
    edge: encoder start 0.2–1 s not recorded; unwritable folder/full disk/encoder failure stops at once, keeps what was recorded, says why; close during save waits for finish

F02 Save the last moments from the replay buffer
    S01 -> Start Replay Buffer (S03) -> ...play... -> Save Replay -> "Replay 2026-10-18 17-43-13.mp4"
    happy path clicks: 2 (start buffer once, then save each time: 1)
    edge: replay starts on a keyframe (every 2 s) so file can be up to 2 s longer than the buffer maximum; identical-second saves get " (2)", " (3)" suffixes

F03 Record while the buffer runs (either order)
    S03 running -> Start Recording -> S02+S03 together, recording begins on a forced keyframe
    happy path clicks: 2 total to have both running
    edge: pausing the recording does not pause the buffer; resume goes on at a newly requested keyframe

F04 Pause / resume a recording without gaps
    S02 -> Pause (button or hotkey) -> S02 paused -> Resume
    happy path clicks: 1 per toggle
    edge: paused time never reaches the file in video or audio; timer shows file length, not wall-clock since start

F05 Add or change the video source
    S01 -> Sources "+" -> source type -> picker choice -> S01 with new source row
    happy path clicks: 3
    edge: window source follows a game switching windowed/fullscreen and is re-found at start-up even if its title changed (single-window fallback); a window that stops being capturable says so and suggests Display Capture; exclusive-fullscreen window falls back to duplicating its screen

F06 Record only a region
    S01 -> right-click source -> Select Region… -> drag rectangle on preview (S07) -> record or screenshot
    happy path clicks: 3 + 1 drag
    edge: region that no longer fits its source stops the recording/screenshot with a message; Stretch to 16:9 does nothing while a region is selected

F07 Add and place a webcam overlay
    S01 -> Sources "+" -> Video Capture Device -> pick camera -> drag picture on preview to move, drag corner to resize (also while recording)
    happy path clicks: 3 + drags
    edge: position/size persist to next start; unplugged camera ends with a message instead of a frozen last frame; preview follows preview FPS, recording gets every camera frame

F08 Capture one app's sound only
    S01 -> Sources "+" -> Application Audio Capture -> pick app -> S08 gains its channel
    happy path clicks: 3
    edge: picked app's sound is removed from desktop audio so it is heard once — except with a specific (non-Default) desktop output device, where it is heard twice (documented limitation); windowless/hidden apps are not offered; an app started after Obs Lite is picked up when recording starts

F09 Mix audio live (volume, mute, push-to-talk)
    S08 -> drag slider handle / double-click for 100% / mute button (works mid-recording); or hold the Mic/Aux push-to-talk hotkey
    happy path clicks: 1 per change
    edge: combined channels over maximum engage a limiter and the mixer says so; PTT key-alone modes exist on Windows (Ctrl/Alt/Shift/Caps Lock alone, each keeping its normal Windows meaning); released-key-missed case is re-checked while held

F10 Take a screenshot
    S15 Take Screenshot / preview right-click / screenshot hotkey -> full-resolution PNG ("Screenshot 2026-10-16 13-45-02.png"), region + webcam applied
    happy path clicks: 1
    edge: name taken by a save from after the name was chosen → error instead of overwrite; waiting for an in-flight screenshot write on exit

F11 Change settings
    S01 -> Controls Settings -> page (S09–S13) -> change -> OK (applies) / Cancel (discards)
    happy path clicks: 3–4
    edge: hotkeys are off while Settings is open (button/tray still work documented for recording-stop paths); write failure retries every second in background and says so in the status bar; unreadable settings at start → defaults in memory, file never overwritten, retried; unparseable file preserved as settings.json.bad

F12 Tray control and showing the window
    S04 -> tray right-click -> menu action; or tray left-click -> S01 shown
    happy path clicks: 2 (icon + item), 1 to show
    edge: relaunching while tray-hidden brings the existing window forward instead of a second copy (a portable copy with its own settings.json is the exception)

F13 Open recordings / export settings
    S15 -> Show Recordings (output folder opens) | Export Settings -> save dialog -> copy elsewhere
    happy path clicks: 1 / 2
    edge: folder names containing commas open correctly; portable mode = settings.json beside the exe, folder must be writable

F14 Crash, then relaunch repairs the recording
    S02 recording -> crash/power loss -> next launch -> last recording repaired from fragmented MP4 to a regular MP4
    happy path clicks: 0 (automatic at start)
    edge: until repaired the file plays but some players show no duration; only the last recording is repaired; a repair that itself crashes is forgotten before retry so start-up cannot loop; locked Windows session delivers no frames

F15 Check for and apply an update
    S16 (startup) or S15 Check for updates… -> Web/Download, or Update now (installer copies: download, SHA-256 check, close, install behind a progress bar, reopen)
    happy path clicks: 2
    edge: nothing downloads unless asked; Update now unavailable while recording or buffer runs and for portable copies; "Don't remind me" silences until the next release; check failure and up-to-date are both reported
```

## Components

| component | variants | states | used on |
| --- | --- | --- | --- |
| Preview pane | on / off; 5/10/15/30 fps | live, still (last frame repeated at CFR), rest (covered/minimized), off | S01–S04, S07 |
| Source row | Display, Window, Application Audio, Webcam | selected source, truncated name + tooltip | S05 |
| Source right-click menu | Capture Cursor, Stretch 16:9, Select Region…, Remove | toggles; region active disables stretch effect | S06 |
| Region rectangle overlay | drawn by drag on preview | set, invalid-after-resize | S07 |
| Webcam PiP overlay | any position/size | drag-move, corner-drag resize (live while recording) | S01, S07-adjacent |
| Audio channel strip | Desktop, Mic/Aux, App (optional) | active, silent, muted, PTT-waiting (grey meter), limiter-notice, device-lost | S08 |
| Volume slider | −∞…+12 dB around 100% centre mark | handle-drag only; double-click resets to 100% | S08 |
| Controls buttons | Start/Stop Recording, Pause/Resume, Start/Stop Replay Buffer, Save Replay, Settings, Exit | idle, preparing, recording, paused, saving, replay-only, replay+recording | S01–S03 |
| Status bar | message text, CPU %, dropped frames, record indicator + timer, update link | idle, preparing, recording, error/message (paths truncated to fit), update-available | S01, S02, S16 |
| Settings dialog | 5 pages: General, Output, Audio, Video, Hotkeys | OK-apply / Cancel-discard; capture-key waiting on S13 | S09–S13 |
| Hotkey field | primary combo, optional second combo ("+" / "×") | waiting, set, conflict-stolen, Esc-cancelled | S13 |
| Folder picker dialog | output path, export-settings save | owned by main window | S10, S15 |
| Tray icon + menu | grey / colour / half-transparent | idle, recording, replay-only; start-refused while Settings open | S04, S14 |
| Flash notice | top-centre text notice | 2 s, capture-excluded, click-through | S17 |
| Desktop notification | Windows toast (opt-in) | saved recording / replay / screenshot | S09 setting, F01/F02/F10 |
| Update dialog | Web, Download, Update now, Don't remind me | available, up-to-date, failed, skipped | S16 |
| File menu | Take Screenshot, Show Recordings, Export Settings, Check for updates… | — | S15 |

## Inferred data model

```
Settings  language, minimize_to_tray, show_notifications, hide_from_capture, update_check,
          recording_path (default: Videos folder), quality_preset (default: medium),
          max_replay_seconds (default 20, range 5–600), desktop_device, mic_device,
          noise_suppression, output_scale (native default), fps (default 60),
          preview_fps (default 5), enable_preview, window {pos, size, maximized}
          evidence: #2 Configuration defaults list; S09–S13 fields; window restore #3 (0.9.9)
          confidence: high for documented defaults; medium for stored window geometry
          note: persisted as one JSON settings file; portable beside-exe file overrides location

Source    kind (display | window | application_audio | webcam), display_index/name,
          window_title, application (executable/window), camera_device,
          capture_cursor, stretch_16x9, region {x,y,w,h}?, webcam_rect {x,y,w,h}?
          evidence: S05/S06; #2 Interface + Features; re-find rules #3 (0.9.9/0.9.10)
          confidence: high for kinds/options; medium for exact identity fields (guess)

AudioChannel  kind (desktop | mic | application), device_ref, volume_db (+12 max),
              muted, push_to_talk_gated (mic only)
              evidence: S08 mixer description #2; PTT #3 (0.9.8–0.9.9)
              confidence: high

HotkeyBinding  action (record_toggle, pause_toggle, replay_toggle, save_replay,
               screenshot, mute_mic, push_to_talk), combos[1..2] (key-alone allowed for PTT on Windows)
               evidence: S13; defaults Ctrl+Alt+R / Ctrl+Alt+P documented #2, others not stated
               confidence: high for actions; medium for defaults beyond the two documented (guess)

Recording  state (idle | preparing | recording | paused | finishing | error),
           started_at, file_path, elapsed_file_time, frames {captured, dropped},
           encoder (hardware NVENC/QuickSync/AMF | software fallback), format H.264+AAC MP4 CFR 30/60
           evidence: S02 status bar; #2 Features/How-it-works prose; failure behavior #3
           confidence: high

ReplayBuffer  running, max_seconds, keyframe_interval (2 s), buffered_encoded_packets (in memory)
              evidence: #1/#2 replay description and memory note (~30 MB for 20 s 1080p60 medium)
              confidence: high

MediaFile  kind (recording | replay | screenshot), path, naming (start-time stamp;
           collision suffix " (2)"…), container_state (fragmented-pending-repair | regular | png)
           evidence: #2 Configuration naming; #3 repair/collision entries
           confidence: high

UpdateInfo  latest_version, skipped_version?, check_outcome (available | up_to_date | failed)
            evidence: S16; #2 update-notice description
            confidence: medium
```

Relationships: Settings 1—1 persisted settings file; Settings 1—n Source (exactly one display/window video source in use at a time per #2 limitations, plus at most one Application-Audio source and at most one Webcam); Source(application) 1—1 AudioChannel(application), plus fixed AudioChannel(desktop) and AudioChannel(mic); Settings 1—n HotkeyBinding (1–2 combos each); Recording uses the active video Source + optional Webcam + all AudioChannels and may coexist with ReplayBuffer; ReplayBuffer saves MediaFile(kind=replay) independently; Settings 1—0..1 UpdateInfo.

## Feature matrix

See `features.csv`. Must: 21, should: 18, could: 10, skip: 5. (4 should rows appended 2026-12-14 from `fixes.md` entrepreneur fix plan, original=no.)

## Out of scope (cannot or should not be cloned)

- Obs Lite name, logo/icon art, and any OBS / OBS Studio trademark wording or trade dress — Redal uses its own brand (handled later by replica-brand, not here).
- Their release-signing identity (PGP key, SignPath publisher) and GitHub release/attestation/SBOM infrastructure — a clone picks its own signing and hosting.
- Their 11 translated text files and site/marketing copy as shipped text — retranslate/rewrite in Redal's own words (clean-room).
- Their published performance numbers as a specification — claims vary 7× between their own pages/laptops; Redal measures on its own rig (same rule as the development plan's measurement gate).
- Linux Flatpak and experimental macOS builds, and the `--selftest` CLI — outside the user-confirmed Windows slice.
- Hardware itself: no GPU encoder is "cloned"; availability varies by machine, so the software-encoder fallback is a must-have behavior, not a skip.
- No licensed content (music/stock/codecs catalogs) is bundled by Obs Lite — nothing to skip there; nothing to inherit either.

## Size

Screens 17, flows 15, entities 8. Hard parts: (1) GPU-resident constant-frame-rate capture→encode pipeline incl. exclusive-fullscreen duplication vs window capture, dropped/duplicate frame handling and encoder fallback; (2) crash-safe fragmented MP4 writing with repair-on-next-start and defrag-on-normal-stop; (3) clock-paced WASAPI mixing incl. per-app loopback identity, limiter, and global hotkeys incl. key-alone push-to-talk. Size: L (a quarter) clean-room from scratch — the already-built Redal library/trim/export assets cut the file-management slice, but the recorder engine itself is the L.

The MIT-licensed adoption path in the development plan is a separate decision outside this recon: this map deliberately used no source code, so it stands whether Redal vendors the engine or rebuilds the flows.
