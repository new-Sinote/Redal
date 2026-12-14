# PROJECT-STATE

Keep this file short and current. Update at milestones, before a handoff, and before a session
end — not after every edit. Exact paths, commands, versions, and error text only.

## Current objective

**Collaborative mode (user present, 2026-12-14; the overnight autonomous rule and its shutdown
were removed at the user's request). Active goal: a working, stable prototype with the
Medal-style UI reskin.** Direction changed by user decision: adopt the ObsLite engine (MIT, pinned
`93d96d8` in `ObsLite/`) as Redal's base instead of the probe recorder; development plan v4 at
`C:\Users\Me\.opencode\plan\redal-development-plan.md`; replica decode (recon/architect/design/
brand/entrepreneur) in `replica-obslite/`. Pre-adoption snapshot committed + tagged
`pre-adoption` = `402ba9b` (probe recorder + Step 7 library/UI/trim/export).
**Step 6 gate SUPERSEDED** (not passed): the 3 h soak was stopped early on 2026-12-14 at user
direction (275 samples, 8,980 s, WS 57→338.5 MB, handles flat 565; `bench/step6soak/samples.csv`
preserved as baseline evidence; probe pid 20080 killed). Baseline numbers: `docs/ai/BASELINE.md`.
Step 7's close-frees-memory gate is superseded by the single-process design (ADR-0005 to write).
**Prototype delivered overnight 2026-12-14:** `prototype\redal.exe` (ObsLite pin `93d96d8` +
patch commit `3df2693` on clone branch `redal-prototype`): replay-on-at-launch, Ring byte cap,
webcam frame-1 seed, Ctrl+Alt+B default save. Verified: upstream tests 237 pass; selftest replay
keyframe-first decode-clean; probe trim/export decode-clean on their files; GUI hotkey save wrote
an 11.4 s keyframe-first `Replay *.mp4` to Videos. **Not verified:** per-app audio runtime,
webcam frame-1 on hardware, exclusive-fullscreen game, force-killed-fragment trim, long soak.
Buffer-running CPU at 1440p60 busy screen ≈9.6 % core (perf gate not met). Full evidence:
`docs/ai/PROTOTYPE-REPORT.md`. PC shut down at end of that run per overnight rule.
**Auto-clip research (2026-12-14, user-requested, not in v1 scope):**
`docs/ai/AUTOCLIP-VALORANT-RESEARCH.md` — recommendation: killfeed/HUD vision on existing
preview frames fused with per-app audio cues → range-save from the Ring; Riot has no Valorant
Live Client Data API or timeline endpoint, memory access blocked Oct 2026, internal-client
endpoints rejected. Spike in range first when scheduled (goal-queue after stability gates).
Deep-research v2 (same day, Weizhena research skill + Agent Reach 1.6.2 installed):
`valorant-auto-clipping/report.md` (13 items incl. WatchDog local-API lane, validator 13/13). Corrections: Segra detector
compiled-out at HEAD; Clipit/OwnClips/Aditor converge on 4 fps yellow-border killfeed +
round-end save; Reddit reachable via Agent Reach public-web search (direct reads 403).
**Finish-the-app run (2026-12-14, user away, autonomous):** implement all v1 features into the
ObsLite-based Redal (library/trim/export UI over clips folder, yellow-border auto-clip +
experimental lockfile lane off by default), test without Valorant using substitutes (synthetic
killfeed window, substitute audio apps, synthetic moving scene), maximize performance with
A/B measurements (baseline: buffer-running 9.6% core at 1440p60 busy screen, `BASELINE.md`),
full gates, then restart + shutdown at completion per overnight rule. Work order: workspace
integration (`redal-clips` seam) → library/trim/export in engine UI → auto-clip detector →
per-app audio substitute test → crash-repair test → perf A/B + defaults → soak → final report.
**Deviation logged 2026-12-14 ~02:35:** Flint specialist quota exhausted (windows-media detector
task failed on original session, same-session restart, and one fresh session - all
"Free usage limit reached"). Per goal priority (finish app), parent (Ember) implements the
detector inline; re-delegate to specialists when quota resets. Library integration itself was
completed by windows-media (clone de16acb+e022595, 242 tests green) before the quota wall.
Earlier history: Steps 0–3.5, Step 4 (audio) and Step 5 (detection/sessions/recovery/DXGI)
implemented (`7a5bbff`; per-process loopback BLOCKED in our probe — `STEP-5-GATE-REPORT.md`);
Step 7 library + `redal-ui` + lossless trim + ≤10 MB export implemented (`STEP-7-REPORT.md`).
Step 2's gate passed (Verified) on
2026-12-11: the NVIDIA Media Foundation H.264 MFT reads an NV12 `ID3D11Texture2D` directly,
zero-copy, and muxide writes the clip. Evidence:
`docs/ai/STEP-2-GATE-REPORT.md` and `docs/ai/STEP-3-GATE-REPORT.md`.

## Active constraints

- Windows 11 26300 x64; RTX 5070; driver 596.49; i5-14400F (no iGPU).
- FFmpeg is dev-only; never a runtime dependency.
- No code injection into games.
- Ponytail style must never remove error handling, security, concurrency guards, or tests.
- Model routing (set 2026-12-14): primary `opencode/muse-ember-1.1-free`; researcher Ember#high;
  rust-systems/windows-media/performance Flint 1.1; reviewer DeepSeek V4.1 Flash#high
  (`opencode.json` + `.opencode/agents/*.md` `model:` lines).
- Collaborative mode (2026-12-14): ask when blocked or when the decision is the user's; never
  shut down or restart unless the user asks in the current session (AGENTS.md).

## Architecture decisions

- Two processes: always-on recorder service + on-demand UI over IPC.
- D3D11 for all GPU work; WGC primary, DXGI duplication fallback.
- Media Foundation hardware MFTs; runtime `MFTEnumEx` discovery.
- Single QPC origin, 100 ns units.
- Memory files: `AGENTS.md` (rules) + `docs/ai/PROJECT-STATE.md` (state) + `vault/` (knowledge).

## Completed work

- Rust 1.100.1 stable + nightly/Miri; MSVC 14.44.35207; Windows SDK 10.0.26100.
- cargo-nextest, deny, llvm-cov, machete, fuzz installed and executed.
- 17 Rust skills, 2 custom multimedia skills, 3 official Obsidian skills.
- MCP: mslearn + context7 connected; github connected read-only via the GitHub CLI token; obsidian
  project-scoped to `C:\RustyMedal\vault`.
- Graphify 0.9.129 installed, OpenCode skill + hook installed.
- Ponytail 5.3.3 and Superpowers 7.0.2 registered as project plugins.
- 5 specialist agents + `/begin-task` + `/resume-task`.
- Environment probe proved D3D11 11.0, NVENC H.264/HEVC/AV1, WASAPI 48 kHz stereo.
- Step 0: repo initialized at the root (`baf1c76`), workspace skeleton, pinned toolchain,
  `deny.toml`, secret scan clean.
- Step 1: MF hardware H.264 encode verified by ffprobe/ffmpeg; WGC window and monitor capture
  verified as GPU textures with pacing measured; muxide H.264 MP4 verified by full decode.
  Report: `docs/ai/STEP-1-GATE-REPORT.md`.
- Vault is a **local git repo** (no remote): 19 notes committed; overwrite→`git restore` tested.
- Rust on `PATH` — **verified in-session after restart**: `cargo 1.100.1 (3acc79c0c 2026-11-05)`,
  `rustc 1.100.1 (20ddd0171 2026-11-25)`, `rustup 1.29.3 (edbc831ce 2026-11-02)`;
  `Get-Command cargo` → `C:\Users\Me\.cargo\bin\cargo.exe`; `%USERPROFILE%\.cargo\bin` present in
  the process `Path`. The `/begin-task` cargo gates are runnable; they activate once a `Cargo.toml`
  exists (none yet).
- Pre-development audit complete: `docs/ai/pre-development-audit.md`.
- Removed the unrelated 25-skill Roblox/Blender kit (`fwjelaa*`, `make-*`, `quality-score`,
  `council-method`) by dropping its root from the global config; live probe 29 → 4 skills.

## Current implementation state

Steps 0, 1, 2 complete; Step 3 implemented. One workspace crate, `crates/probe`, with the commands
`encoders`, `encode`, `mux`, `capture`, `d3d-input`, `zero-copy` (Step 2 regression), and the Step 3
set: `record` (the recorder), `save` (external save trigger over named events), `startup` (HKCU Run).

Step 2 built `gpu.rs` (shared D3D11 device, video-processor BGRA→NV12 with 4 rotating outputs) and
`encoder.rs` (`GpuEncoder`: DXGI device manager, offered-type input, DXGI surface buffers, async
pump). `capture.rs` takes a caller-owned device, so capture and encode share one device.

Step 3 added `ring.rs` (bounded GOP-aligned packet ring: byte, packet and duration caps, whole-GOP
eviction, `Arc` payloads, snapshots that never hold the lock during a mux), `save.rs` (free-memory
floor, rebase to pts 0, muxide → `.tmp` → atomic rename, folder and prefix configurable), and
`app.rs` (single-instance mutex, recorder thread on its own MTA, blocking `MsgWaitForMultipleObjects`
loop, `Ctrl+Alt+C` via `RegisterHotKey`, raw-Win32 tray with save / open folder / start with Windows
/ quit, low-priority save thread, save-result events, ordered shutdown).

**Step 3 measurements (Verified, 2026-12-11)** — full table in `docs/ai/STEP-3-GATE-REPORT.md`:

- Release, 30-minute session (1809.53 s, start 17:31:51): whole process **3.18 %** of one core, loop
  timers 2.57 %, GPU encoder 8.0 % mean / 8.5 % peak, GPU dedicated memory 86.1 MB constant, working
  set 131.4 MB steady / 156.9 MB peak, handles 513 → 511, threads flat — **no leak**.
- Release saves: 50 back-to-back, wall mean **104 ms** (86.9 ms client ack, mux 40–58 ms, rename
  0–2 ms); hotkey path 51 ms. **51/51 clips** ffprobe-verified (keyframe-first, 30.017–30.983 s, decode
  exit 0); the 30-minute folder 8/8.
- Debug, not for comparison: 50 saves at 275–314 ms; a 339.6 s frozen screen kept 1.000 s keyframe
  spacing, a 30.2–30.9 s ring and a playable mid-freeze save.
- **Invalidated:** a release 50-save run at 17:13 reported 15–43 ms per save because of the stale save
  ack (see "Bugs fixed in Step 3"). Those timings are void and were re-run; the files from that run were
  always valid. The first release 30-minute attempt was excluded (static desktop, ffplay argument trap).

The Step 1 system-memory path is unchanged (180 frames → 180 packets, 52,898 B).

**Gate result (Verified, 2026-12-11):** the earlier `0xC00D6D76` refusals were caused by our own
missing `MFStartup(MF_VERSION, MFSTARTUP_FULL)`. With it, `ProcessInput` accepts the NV12 texture on
every wiring variant. `probe zero-copy 10` on a 2560x1440 monitor: 552 real captures → 600 packets,
10 keyframes, max GOP 60, 9.983 s of timestamps, 11.97 Mbit/s, `target/probe-zero.mp4` =
`h264/1920x1080/60-1`, 600 frames, 9.999956 s, decode exit 0 with zero errors. The submitted
texture was proved by pointer to be the object inside the sample's DXGI buffer.

Two bugs found and fixed on the way: a 10x clock error in the tick
(`10_000_000_000 / FPS` ns = 166.7 ms instead of `1_000_000_000 / FPS`), and the idle branch
draining the WGC pool and discarding frames (546 of 600 frames duplicated).

**Bugs fixed in Step 3's release pass** (all three found by measuring, not by reading):

1. **Stale save ack.** After any hotkey/tray save, the next `probe save` consumed the *previous*
   save's `RedalSaveDone` and printed `saved in : 0 ms` before its own file existed. Fixed by
   `ResetEvent` on the done and failed events before `SetEvent(request)`. Every latency number
   measured before that fix is void (the files were always valid).
2. **A hotkey collision killed the recorder.** `RegisterHotKey` failure aborted `run`. Now the
   failure is non-fatal: logged, tray balloon, recording continues, tray save still works.
3. **The idle loop woke 1000×/s** (1 ms sleep, ~4.5 % of a core). It now sleeps to the next tick.

Bench-only trap: `Start-Process -ArgumentList '-window_title','Redal Motion'` splits the title, so
ffplay exits (a second input file "Motion"). The first release 30-minute attempt therefore recorded a
static desktop and is excluded; the title now has no space.

Recorder cost: the Step 2 `bench/harness.ps1` figure of **6.2 % of one CPU core** (peak 11.7 %),
**90.3 MB** working set, **7.1 % GPU encoder** (peak 8 %) is a **short, startup-inclusive** window and
not the steady-state cost. Step 3 release steady state is **3.18 %** whole process (2.57 % loop
timers) with a 131 MB working set — full table in `docs/ai/STEP-3-GATE-REPORT.md`.

The Step 1 system-memory path is unchanged (180 frames → 180 packets, 52,898 B).

No recording service or UI yet: one process owns capture, encode, ring, hotkey, tray and saves.
Step 4 added `audio.rs`: WASAPI system loopback + microphone (mixed, QPC-anchored, pull-age
corrected), MF AAC encode (PCM16 input, ADTS), audio ring, single-track mux. Device loss,
resolution change, DXGI fallback, per-process loopback and game detection are Step 5+.

## Files changed

- `AGENTS.md`, `opencode.json`
- `.opencode/agents/{researcher,windows-media,rust-systems,performance,reviewer}.md`
- `.opencode/commands/{begin-task,resume-task}.md`
- `docs/ai/{skill-activation-map,mcp-activation-map,skills-and-plugins,PROJECT-STATE,pre-development-audit}.md`
- `docs/ai/{STEP-1-GATE-REPORT,STEP-2-GATE-REPORT,STEP-3-GATE-REPORT,SUPERPROMPT}.md`
- `crates/probe/src/{main,capture,gpu,encoder,mf,ring,save,app}.rs`, `crates/probe/Cargo.toml`
- `bench/harness.ps1`, `bench/verify-clips.ps1`, `bench/sample-session.ps1`,
  `bench/send-hotkey.ps1`, `bench/check-elevation.ps1` (dev tooling; `bench/results/` is git-ignored)
- `.opencode/plugins/skill-preflight.js`
- `.opencode/skills/**` (6 corrections), `.agents/skills/**` (7 corrections)
- `~/.config/opencode/opencode.json` (Roblox/Blender skills root removed)
- `vault/**` (19 notes, git repo)

## Tests and verification

### Ecosystem (this repo, 2026-12-11)

| Check | Evidence |
|---|---|
| Plugins load | `opencode plugin list` → `ponytail 5.3.3`, `superpowers local`, `graphify-7ab307b1` |
| Agents discovered | `opencode debug agents` → `researcher`, `windows-media`, `rust-systems`, `performance`, `reviewer` (all `mode: subagent`) |
| Skills discovered | live session listed **70+** skill IDs incl. `ponytail*`, superpowers set, `graphify`, `obsidian-*`, 17 `rust-*`, `windows-native-media`, `realtime-media-pipeline` (the count moves by ±1 with the conditionally-available `browser` skill) |
| Commands discovered | same session: `/begin-task`, `/resume-task` |
| Skill preflight plugin | live session received `Skill preflight (AGENTS.md section 3): … load windows-native-media, rust-unsafe-ffi` for a WGC prompt |
| Delegation | `reviewer` was launched for real and returned findings; its edit/shell/webfetch/automation denies are last-match |
| Obsidian MCP | scoped to `C:\RustyMedal\vault` (listed the 5 project dirs); write worked; `delete_note` returned "Unknown tool" (denied) |
| Graphify | `graphify update --no-cluster` on the probe crate: 50 nodes / 60 edges, real Rust symbols (`ComGuard`, `enumerate_encoders`, `probe_d3d11`, impl methods, tests) |
| Auto-activation | 4 realistic prompts: DXGI→`windows-native-media`+`rust-unsafe-ffi`; ring buffer→`realtime-media-pipeline`+`rust-concurrency`; workspace→3 skills + delegation; trivial rename→**no** skills |
| Custom-skill facts | `LastPresentTime` unit and `D3D11CreateDevice` adapter/driver rule checked on Learn; WASAPI 100 ns formula confirmed; NV12 plane view corrected |
| Rust snippets | `rustc 1.100.1` reproduced E0499 (`rust-stdlib`) and `extern blocks must be unsafe` (`rust-by-example`); corrected versions compile, exit 0 |
| Vault backup | commit → overwrite → `git restore .` → original content restored; `delete_note` still denied |

### Probe crate (this repo, 2026-12-11)

| Check | Evidence |
|---|---|
| Workspace builds | `cargo check -p probe` exit 0 |
| Lint/format | `cargo fmt --all` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0 |
| Unit tests | `cargo nextest run --workspace` 2 passed (IDR parsing, attribute packing) |
| Dependencies | `cargo deny check licenses bans sources` → ok; `cargo machete .` clean |
| Probe A1 | 3 hardware MFTs (AV1/H.264/HEVC), all activate |
| Probe A2 | 180 frames → 180 Annex-B packets; ffprobe `h264/Main/4.2/1920x1080/180`; decode exit 0 |
| Probe B | WGC window 1219×832 and monitor 2560×1440 as `ID3D11Texture2D`; 54.1 fps monitor mean gap 18.5 ms; static window = 1 frame (content-driven) |
| Probe C | muxide MP4 `60/1 fps`, `duration=3.000000`, 180 read frames, keyframes 0/1/2 s, decode exit 0 |
| Step 2 / `d3d-input` | MFT `MF_SA_D3D11_AWARE=TRUE`, manager + `SetInputType` accepted; `ProcessInput` = `0xC00D6D76` **before** the `MFStartup` fix |
| Step 2 / `zero-copy` (gate) | After the fix: 552 captures → 600 packets, 10 keyframes, max GOP 60, pts span 9.983 s, 11.97 Mbit/s; `verify: input buffer wraps our NV12 texture = true` |
| Step 2 / MP4 | `target/probe-zero.mp4` = `h264/1920x1080/60-1`, `nb_read_frames=600`, `duration=9.999956`; full decode exit 0, zero error lines; luma varies frame to frame |
| Step 2 / control | `wcap` (Unlicense, `tools/wcap`, outside the repo) records 572 frames at ~59.97 fps through NVENC; `probe sink-path` accepted our textures in 4/4 device/bind combos |
| Step 2 / cost | `bench/harness.ps1`: 6.2 % of one core mean (11.7 % peak), 90.3 MB peak working set, 7.1 % GPU encoder (8 % peak) |
| Step 2 / pacing 5(a) | `probe capture 5 --monitor` on animated 164 Hz source: 330 frames / 5.982 s = 55.0 fps, gap min = mean = max = 18.2 ms → quantisation, not content |
| Step 2 / regression | system-memory `encode` unchanged: 180 frames → 180 packets, 52,898 B |
| Step 3 / ring unit tests | `cargo nextest run --workspace`: 8 ring tests (byte/packet/duration caps, whole-GOP eviction, `min_gops`, snapshot immunity, pre-keyframe packets ignored, 10,000-push fuzz) + 2 `mf` tests, all pass |
| Step 3 / integration | `probe zero-copy 10` through ring + save: 575 packets, 10 keyframes, max GOP 60, clip 9.583 s keyframe-first; ffprobe 575 frames, decode exit 0 |
| Step 3 / hotkey | Release: `Ctrl+Alt+C` with an animated foreground window → clip saved in **51 ms** (1845 packets, 30.77 s). Debug, not for comparison: 144 ms. Elevated-window case **UNVERIFIED** (`EnableLUA=0`, no integrity boundary on this machine) |
| Step 3 / hotkey collision | `bench/hold-hotkey.ps1` holds the chord: recorder logs `hotkey : NOT registered (... 0x80070581)`, stays alive, `probe save` writes a clip (14 ms) |
| Step 3 / 50 saves (release) | 50/50 exit 0, wall mean **104 ms** (97-176), client ack mean 86.9 ms (80-151); post stale-ack fix. ffprobe 51/51 pass, keyframe-first, 30.017-30.983 s, full decode exit 0 |
| Step 3 / 50 saves (debug) | **debug, not for comparison**: 50/50 files, 275-314 ms each; ffprobe 50/50 pass |
| Step 3 / release 30 min | 1809.53 s, animated window: whole process 3.18 % of one core, GPU encoder 8.0 % (8.5 peak), GPU dedicated 86.1 MB constant, WS 131.4 MB steady / 156.9 peak, handles 513→511, 7 in-session saves 42-131 ms; clips 8/8 ffprobe pass |
| Step 3 / memory floor | `--min-free-mb 4000000` → save refused with the actual free MiB, failure event, `probe save` exit 1, 0 files |
| Step 3 / frozen screen | **debug, not for comparison**: 339.6 s static, 339 keyframes, max GOP 60, ring 30.2-30.9 s throughout, mid-freeze save 30.117 s playable, keyframe spacing 1.000 s |
| Step 3 / single instance | second `record` exits 1, first keeps recording |
| Step 3 / start with Windows | `probe startup on/off` verified with `reg query` on the HKCU Run key |
| Step 3 / loop cost | Release 30 min: loop timers **2.57 %** of one core (46 583 ms / 1809.53 s) for event pump, pull, convert, submit, copy, ring; `ProcessInput` is the throttle |
| Benchmark harness | `bench/harness.ps1` validated: 416 PresentMon frame rows in 5 s against `ffplay`, 5 sampler rows, per-run CSVs in `bench/results/` |

Encoder throughput is now measured end to end (see the Step 2 rows above): 600 frames in 10 s of
wall clock with 449 ms of in-loop CPU.

ffmpeg `h264_nvenc` fails on driver 596.49 (wants NVENC API 13.1, has 13.0); use libx264 for gate tests.

## Errors and debugging history

- **Step 2 gate — RESOLVED 2026-12-11: missing `MFStartup`.** `GpuEncoder::new` and `probe
  zero-copy` never called `MFStartup`, so the DXGI device manager could not hand the device to the
  MFT and the first `ProcessInput` returned `MF_E_UNSUPPORTED_D3D_TYPE` (`0xC00D6D76`).
  `SetInputType` still returned `S_OK`, which is why it looked like a driver limit. Everything
  previously "ruled out" by measurement (bind flags, misc flags, offered vs built types, message
  order, `ResetDevice` argument, buffer length, codec, input format) was indeed irrelevant.
  `IMFSinkWriter` hides the same fault until `Finalize`, so `WriteSample` `S_OK` is never proof.
  The earlier negative finding is retracted in `docs/ai/STEP-2-GATE-REPORT.md`.
- **10x clock error** in `zero_copy`: `Duration::from_nanos(10_000_000_000 / FPS)` is 166.7 ms, not
  16.7 ms, so the "fixed 60 Hz cadence" ran at 6 Hz and produced 10x-slow clips. Fixed to
  `1_000_000_000 / FPS`.
- **WGC pool drained in the idle branch** of `zero_copy`: frames were pulled and dropped between
  ticks, so each tick found nothing and re-submitted the last texture (546/600 duplicates). The
  pool is now left alone between ticks (48/600 duplicates remain, matching 55 Hz source vs 60 Hz tick).
- `bench/harness.ps1`: `$PSScriptRoot` is not reliable in a parameter default (resolved as
  `\..\tools\...`); `Get-Process .Threads` is a collection, so `Measure-Object -Property Threads`
  throws. Both fixed; CPU % now uses the real inter-sample interval.
- `#[allow(unsafe_op_in_unsafe_fn)]` module-wide in `capture.rs`, `gpu.rs`, `encoder.rs`: those files
  are entirely Win32/COM boundary code. Stated rationale, not a suppression of logic errors.
- `cargo` is not on this shell's `PATH`; prefix with `$env:USERPROFILE\.cargo\bin`.
- PowerShell 5.1 has no `utf8NoBOM` encoding name; use `New-Object Text.UTF8Encoding($false)`.
- HEVC MFT GUID was wrong (`H564`); fixed to `HEVC`; hardware encoder count 2 -> 3.
- OpenCode issue 62787: `subagent` model param must not be set; no model routing.
- OpenCode issues 16148/58481: subagent hangs and parallel tool-call stalls; one subagent per turn.

## Unresolved questions

- **Elevated-window hotkey is UNVERIFIED**: this machine has UAC disabled (`EnableLUA=0`), so every
  process is high-IL and the medium→high integrity boundary does not exist here. `RegisterHotKey`
  (no keyboard hook) is implemented and works against an animated foreground window. Recommended:
  re-run the elevated case on a UAC-enabled machine before Step 6.
- **Tray menu commands are UNVERIFIED by click** (save / open folder / start with Windows / quit).
  The same code paths were exercised through `probe save` and `probe startup`.
- All Step 3 numbers are now from **release** unless marked "debug, not for comparison"; the release
  build is ~3.5× faster at the save path (45 MB clip: 82–86 ms vs ~290 ms debug).
- **WGC's delivery rate falls over a long session** in release too: 38.0 fps average over 30 minutes vs
  54.9 fps in short runs, so 36.2 % of encoded frames were re-submitted duplicates. Keyframe spacing
  stayed 1.000 s and the ring stayed 30.1–31.0 s, so correctness is unaffected. Cause not established.
- Default codec beyond H.264: H.264 is the clip default; HEVC/AV1 enumerate but are UNTESTED.
- PresentMon 2.6.1 portable is in `tools/presentmon` (git-ignored), SHA-256
  `809C3396…42845A`. `bench/harness.ps1` produces CSVs but there is still no baseline in
  `bench/results/` for a real source, so no §6 comparison exists yet.
- muxide with `default-features = false` resolves ~10 crates (serde, serde_json, thiserror, …);
  acceptable, revisit if a smaller muxer earns its place.
- Project license is **GPL-2.0-only** (decided 2026-12-11, ADR-0003): Redal ports WatchDog
  product logic. `LICENSE`/`NOTICE`/`deny.toml`/README updated in `3844df3`.
- Per-process audio loopback minimum build unverified.
- Invented `C-*` guideline citations remain in 6 Rust skills (advice is sound; IDs are not).
- Four Rust-skill description pairs overlap; a workspace prompt loads 5 skills at once.

## Next actions

1. **Await approval for Step 6** (performance gate: PresentMon baseline, no clipper vs
   Redal). Do not start it. Carry-overs: per-process loopback blocked (activation
   fail-fast, evidence in STEP-5 report); 10-minute drift <20 ms not cleanly verified
   end-to-end (playback rig skew); residual WS slope decelerating but unproven zero.
2. After approval: run `graphify update .` so the ring/save/app modules are in the graph.
3. Keep `bench/sample-session.ps1` and `bench/verify-clips.ps1` as the regression pair for every
   later media change.
4. GitHub MCP is authenticated (GitHub CLI token); refresh the token file after rotation.

## Relevant skill IDs

`windows-native-media`, `realtime-media-pipeline`, `rust-stable`, `rust-unsafe-ffi`,
`rust-concurrency`, `rust-performance`, `rust-testing`, `rust-code-review`, `graphify`.

## Specialist agent findings

- `researcher` — audited all 17 Rust skills on 2026-12-11 (a second run after a quota error).
  Findings: 15 needed a fix, 0 to drop; dead `rust-semver` ID in 4 descriptions, stale Criterion,
  two samples that do not compile, fabricated `C-*` citations. The 7 mechanical defects are fixed
  and the two code samples were re-checked with `rustc`; the rest are recorded in
  `docs/ai/pre-development-audit.md`.
- `reviewer` — reviewed the whole ecosystem config on 2026-12-11. Verdict: approve with changes.  Fixed: removed `general`/`explore` from the delegation allowlist; added `subagent: deny` to all
  five agents (no nested delegation); removed `researcher`'s `shell`/`gh` grants; added
  `automation: deny` to `researcher` and `reviewer`; scoped the probe-crate test results; added a
  no-`Cargo.toml` escape to `/begin-task`; documented that `write_note` can overwrite notes.
  Open item: inherited global MCP servers are now `disabled` for this project — confirm with
  `opencode mcp list` after a restart.
## ObsLite clone work (2026-12-14)

In the ObsLite clone (branch `redal-prototype`, commit `de16acb`): `redal-clips` path dependency;
`Outputs::replay_range` (start snapped back to the last video keyframe = start; video packets in
[start,end]; audio trimmed to the window; error when no video in range) with 5 unit tests;
Library window over the clips folder (scan via `redal_clips::library::scan` of `config.output_dir`,
select + thumbnail via `redal_clips::thumb::first_frame`, rename, two-step delete, trim and
export via `redal_clips::trim`, one job at a time, background via `spawn_job`); 20 new i18n
strings in all 9 language tables. Verified: ObsLite release tests 240 passed / 2 failed (both
pre-existing hotkey tests, fail on clean baseline too); clippy `-D warnings` clean;
redal-clips 11 tests pass; `prototype\redal.exe` hash-matched the fresh build; GUI smoke: window
titled Redal, screenshot `bench\spike\engine-lib-smoke.png`. Pre-existing, not fixed:
`cargo fmt --check` drift across the codebase.

## Auto-clip v1 milestone (ObsLite clone, redal-prototype)

Implemented: killfeed vision lane (`src/autoclip.rs`: yellow-border parser, entry tracker with
4-poll confirm, round machine; detector thread polls the newest preview frame ~5 Hz), event→save
wiring (Kill/FirstBlood/Death windows [at-12 s, at+4 s] with 5 s cooldown; Ace / "{n}K"
milestones once per round), experimental lockfile lane (`src/lockfile.rs`: lockfile parse,
schema probe, counter-diff events, WebSocket upgrade client + GET /chat/v4/presences poll).
Config toggles `auto_clip_enabled` (true), `auto_clip_death` (true), `experimental_lockfile`
(false). Gates: `cargo test --release` 267 passed / 0 failed / 5 ignored; clippy -D warnings
clean; build ok; `prototype\redal.exe` redeployed (SHA-256 EC79834F4CCEFED41C3E55FBED2E549C74CE9D5A4039D6BEB1D9C057C703FFBC).
Full report: `docs/ai/AUTOCLIP-V1-REPORT.md`. Not verified: live Valorant killfeed, Riot Client
lockfile runtime, GUI smoke screenshot.

## Synthetic auto-clip verification (2026-12-14, clone commit `b0f863d`)

End-to-end substitute test PASSED: `bench/sim-killfeed.ps1` (topmost window, Segra geometry)
against Redal display capture produced First Blood (14.8 s), 3K (14.0 s), Kill ×2, Death (13.8 s)
and Ace (39.9 s) MP4s in Videos — all ffmpeg decode exit 0, first video packet keyframe (`K__`).
Two root causes found by env-gated diagnostics (`REDAL_AUTOCLIP_LOG=1` → `%TEMP%\redal-autoclip.log`):
(1) the detector polls the UI preview frame, which at window size 871×489 averaged the thin yellow
borders away — fixed by flooring preview width at a 1080p-tall picture while the lane is on;
(2) sim yellow (238,222,96) fails the published `g>=r-15` predicate by one unit — detector widened
to `r-25` (regression test in `feed_yellow_thresholds`). One Kill fell inside the 5 s event
cooldown (by design). 30-min soak on the new build running (`bench/redal-soak/samples.csv`).
Remaining queue: per-app audio substitute test, crash-repair test, perf A/B + defaults,
library thumbnail white-box diagnosis, final gates + report, then restart + shutdown.

## Finish-the-app run complete (2026-12-14)

All queue items done and verified; full evidence in `docs/ai/REDAL-V1-FINAL-REPORT.md`.
Clone HEAD `b5ec98d` (thumbnail allocated-rect fix, GUI-verified); `prototype\redal.exe`
SHA-256 `4113E777…4409B5`. Soak: no leak (WS plateau ~278 MB, handles flat), steady CPU
12.5 % of one core at 1440p60 busy desktop. Crash-repair PASS, per-app audio PASS
(−24.1 dB ffplay tone, system audio off). Perf A/B (`bench/ab-perf.ps1`) was
desktop-noise-dominated — defaults unchanged. Workspace gates all green
(fmt/clippy/nextest 33/33/deny/machete). Restart+shutdown completed and verified in the
event log (boot 06:52:12 → shutdown 06:52:19); 07:29 boot was manual power-on.

**Post-restart verification round complete (2026-12-14):** webcam frame-1 seeding PASS via
synthetic magenta selftest seed (clone `781b263`, frame-1 == frame-180 magenta count);
fullscreen capture PASS via ffplay testsrc2 borderless-fullscreen substitute (luma 125.1,
stdev 63.5, keyframe-first, decode 0); controlled-scene A/B (`bench/ab-controlled.ps1`,
sandwich repeats) shows defaults ~6 % core and fps30 saving only ~0.4 % — defaults kept.
`prototype\redal.exe` refreshed to `781b263` (SHA-256 `4B53111F…AB082CE`). Evidence addendum
in `docs/ai/REDAL-V1-FINAL-REPORT.md`. Remaining honestly-unverified: live Valorant, Riot
lockfile runtime, true DXGI exclusive fullscreen, physical webcam. Medal-style UI: reskin B
(theme + library grid) done — see below; the full Medal shell (approach C) remains out of scope.

## Medal UI reskin (2026-12-14, approach B, user-approved; pass 2 same day)

Pass 1 (clone `b5310fe`): near-black Medal ramp, Library card grid with background
thumbnail decode. Pass 2 (clone `c2a8443`, user decision): **fully black-and-white
chrome, no amber** — white `#F2F2F2` primary fills with near-black `#161617` text,
Medal's `#313131` selected-row grey, `#E6E6E6` links/outlines; semantic red/yellow/
green remain only where they carry status (record, errors, audio meter). Medaller
padding/softness: 16 px page margins, 12 px gaps, 14 px card padding, 8 px widget
radii, 12 px modals, 10–14 px cards. **The screen mirror is gone from the main
window** (it is a clipper, not a recorder): a replay-buffer card (state, Save/Start,
Library, hotkey hint) is the home view; "Preview" in the menu bar shows the capture
again, region picking forces it, and the auto-clip detector still gets 1080p-reference
frames while no preview is drawn. Library modal keeps the 3-column grid (rounded
thumbnails, duration badge, name, size; background MF thread with per-thread COM init),
pruned on rescan, detail row below.
Gates: 270 tests pass, clippy `-D warnings` clean. GUI evidence in `bench/reskin/`:
`main.png` (monochrome home, no capture mirror), `library.png` (rounded card grid).
Home, card click and texture upload are covered by headless egui tests
(`the_main_window_opens_without_the_capture_preview`,
`a_click_on_a_library_card_is_reported`, `a_decoded_thumb_becomes_a_card_texture`);
live GUI clicks could not be injected in this session (synthetic input stopped
reaching windows mid-session), so click-through was verified headlessly.
`prototype\redal.exe` refreshed (SHA-256 `8ECF094F3E51B3F5C44D8511311EE85E66B1E85C09AAE0B81EF88AAE639390B9`).
Design doc: `docs/superpowers/specs/2026-12-14-medal-reskin-design.md`.

## Medal shell + research pack (2026-12-14, after reskin pass 2)

Shell implemented (clone `b5a20ce`): `Page` enum (Home/Library/Record/Detail/
Editor) behind a 210 px sidebar (logo block, Home/Library/Record, Settings +
Open clips folder pinned bottom); Home = replay-buffer hero + recent clips
(rescans after any save via `recording_finished`); Library is a full page
(name search, refresh, responsive card grid, click opens Detail); Detail =
large still, metadata, rename, two-step delete, Show in folder, Open in
Editor; Editor = still + trim timeline (second ticks, draggable handles,
numeric DragValues, clamped 0.1 s gap) with lossless Trim and ≤10 MB Export
(non-colliding output names); Record = heading + existing Sources/Mixer/
Controls docks. Preview texture upload is gated to Home (capture still runs
for auto-clip); selection follows the clip **by name** across rescans (scan
re-sorts newest-first, so index-keyed state showed the wrong picture after
delete/rename — reviewer finding, fixed). Review fixes also applied:
delete-arm reset leaving Detail, dead `No clips` entries removed from all
nine i18n tables, de/pl copy corrections, Home test uses a temp dir.
Gates: **276 passed / 0 failed / 5 ignored**, clippy `-D warnings` clean.
GUI evidence in `bench/shell/` (`home/library/record/detail/editor.png`,
captured from a temp portable copy with `hide_from_capture=false`; the real
config was not touched). `prototype\redal.exe` refreshed (SHA-256
`8536E755EFB65C22FBA177CE7020E096F81C79F3432A032DF285E6BF470C8069`).
Exit-code note: PowerShell shows exit 1 on cargo stderr streams; the
`Finished`/`test result: ok` lines are the pass evidence. Design doc:
`docs/superpowers/specs/2026-12-14-medal-shell-design.md` (status appended).

Research pack in `replica/`: `medal-breakdown.md` (26 screens, 17 flows,
21 entities, feature matrix vs Redal), `medal-library-1to1.md` (measured
layout spec, 15-row delta list, 7 build slices, 18-shot acceptance list),
`medal-qol-research.md` (user complaints ranked; audio-volume workflow is
Medal's top editor pain), `medal-ui-references.md` (53 web pictures + 13
replication attempts — two Rust/egui Medal-like attempts exist: Lapse
(GPL-3.0) and Replay Manager; lessons only, no code reuse),
`medal-ui-captures.md` + `medal-native-captures.md` with `bench/medal-native/`
(11 PNGs: library, hover, context menu, detail, editor + Text/Transitions/
Record/Audio/Subtitles/VFX panels — parent drove the installed Medal app
view-only because the research agent had no GUI tools; Medal minimized back
to tray, nothing changed in it). **Editor scope locked by user 2026-12-14:
cut video to parts, remove excess, add audio — that's it.** No
Text/VFX/Subtitles/Transitions panels will be built; playback remains a
non-goal.

unslop-anything (MIT, github.com/erkamyaman/unslop-anything) installed at
`.opencode/skills/unslop-anything/`; chart at `.unslop-anything/chart.md`
(monochrome style, egui desktop scope). First review visit (code-only; its
detector scans 0 Rust files so detector = Not checked, performance Not
profiled): **15/24 Admitted** — `.unslop-anything/visits/2026-12-14-1046-home-library.md`.
One Critical open: `nav_row` is click-only, keyboard-unreachable.

Next: 1-to-1 library slices in `medal-library-1to1.md` order (chrome
rail+panel → panoramic cards → day groups/header → detail overlay → editor
proportions), keyboard-focusable nav rows, sample PNGs before the card slice
(2.4:1 crop ±0.15 unverified). Verification-only remainder unchanged (live
Valorant, Riot lockfile, DXGI exclusive fullscreen, physical webcam, tray
clicks, elevated hotkey, generator-bound A/V offset).

## GUI tooling installed (2026-12-14)

Project `opencode.json` MCP servers (all verified live this session):
- `windows` — CursorTouch/Windows-MCP (MIT) via `uvx windows-mcp serve`,
  telemetry off, startup timeout 120 s. Verified: `DisplayInventory`
  returns the 2560×1440 primary display. Exposes PowerShell/FileSystem/
  Registry/Process tools — treat with shell-level care.
- `axuse` — ctoldigital/axuse (PolyForm Noncommercial 1.0; local personal
  use only, never shipped), clone at `%LOCALAPPDATA%\axuse`, zero-dep Node.
  Verified: `ax_desktop_windows` lists live windows. AX-tree-first,
  background-by-default — the subagent-friendly desktop driver.
- `playwright` — microsoft/playwright-mcp via `npx @playwright/mcp@latest`;
  Chrome installed with `npx playwright install chrome`. Verified:
  example.com navigate + snapshot.
Skills in `.opencode/skills/`: `usecomputer` (remorses/usecomputer; CLI
`npm i -g usecomputer` v0.1.11 MIT, Zig backend — screenshot smoke OK) and
`axuse` (upstream SKILL.md + frontmatter added). Rationale: the Medal
captures agent had no GUI tools; sessions with execute access now have
desktop + browser control. Skipped: MCPControl (archived), Windows-MCP.Net /
nuphus / winremote-mcp (duplicates of Windows-MCP), awesome-opencode and
wshobson/agents bundles (lists/huge multi-harness sets — config bloat).

Design skillset installed 2026-12-14 (details + rejected list in
`UI_UX_TOOLKIT.md`): `ui-ux-pro-max` (nextlevelbuilder, MIT — searchable
styles/palettes/fonts/UX data), `designing-user-experience` (osmontero —
flows/states/wording), `frontend-ui-engineering` +
`accessibility-engineering` (addyosmani, MIT), `egui` + `egui-ui-design`
(gregorycarnegie/egui-agent-skills, MIT/BSD — the only egui-native pair;
egui skill is 0.36-based with a Cargo.lock version-check step, project is
0.38). `redal-ui` skill committed here too (GREEN-tested vs no-skill
baseline: cites measured spec, locks, GUI verification loop). Official
Figma MCP (`https://mcp.figma.com/mcp`) added to project `opencode.json`
**disabled** — enable by removing `disabled` + `/mcps` OAuth sign-in.
No application code changed by this install.

## UI wave 2 implemented (2026-12-14; parent-integrated after specialist quota failure)

Four slices landed in the clone: **Library** (measured grid: 15px gap, min
300px cards, `card_h = w/2.4 + 85`, hidden scrollbar; unified GREY7 cards
r8 with panoramic 2.4:1 center-cropped thumbs, dark `m:ss` badges, meta with
date, hairline + footer [Show in folder / ⋯ menu]; header without title,
underline search; split empty/no-results states + 3 i18n strings ×9 tables).
**Chrome** (48px rail with painted H/L/R/S round buttons over real focusable
Buttons + 240px panel; nav rows repainted left-aligned over invisible
focusable Buttons, h30 r6, Library count — the keyboard Critical from the
unslop review is fixed). **Detail** (`Page::Detail` removed; Modal overlay:
picture left, 340px inspector right with rename/meta/Open in Editor/Show in
folder/two-step Delete, Esc/backdrop/× close, editor Back reopens it).
**Editor** (full-width player capped at 520px height, ruler labels (every
2s + ends) over second ticks, duration at trim-row right). Process note:
four specialist agents were launched in parallel, hit the free usage limit
(multiple restarts failed), and two later landed concurrent variants of the
same regions — parent froze all writers, repaired clobbered chunks
(`CardOutcome`→`ClipCardAction` enum merge, nav label alignment, glyph and
clippy fixes), and re-ran gates on the frozen merged file. Gates: clippy
`-D warnings` clean, **278 passed / 0 failed / 5 ignored**, release built.
`prototype\redal.exe` refreshed (SHA-256
`24A21211D6A9AA442BFC30E16D2AFFB7588CC6002F5A870908A345DEB5CDF03E`).
Screenshots refreshed in `bench/shell/` (all five pages, verified on screen).
Remaining vs the 1-to-1 spec (`replica/medal-library-1to1.md`): rail glyphs
are letters not icons; panel 240px vs measured ~282; no day-group headers,
filters, sort, or PC-storage bar; detail prev/next chevrons and pinned
footer not done; editor transport/filmstrip/playback intentionally not
built (scope lock: trim + audio). These are next slices, not regressions.
