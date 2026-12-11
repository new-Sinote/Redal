# Step 3 gate report — ring buffer, save path, hotkey, tray, idle behaviour

**Status:** implementation complete, measured in **release and debug**, **awaiting approval** to start
Step 4. Scope was the single-process recorder: encoded-packet ring buffer, hotkey save, tray,
start-with-Windows, single instance, idle behaviour, frozen-screen test, measurement.

Labels: **Verified** = measured on this machine, numbers quoted. **Reported** = a third party says so,
not reproduced. **Unverified** = not tested and not claimed.

Every number is from `target\release\probe.exe` unless the row says *debug*. Debug numbers exist only
to show the difference and are marked **debug, not for comparison**.

## Decision request (non-interactive; recommended default in each line)

1. **Approve Step 4** (audio + trigger path per SuperPrompt §9). Recommended: yes; nothing in Step 3
   blocks it.
2. **Accept RAM-only buffering** (30 s ≈ 46 MB, 60 s ≈ 113 MB, 120 s ≈ 226 MB at 12 Mbit/s).
   Recommended: RAM only, no spill implementation. Evidence in "RAM vs disk spill".
3. **Accept "the front is always an IDR"**, enforced at push time. Recommended: yes.
4. **Keep `Ctrl+Alt+C` with `MOD_NOREPEAT`, and keep a hotkey collision non-fatal.** Recommended: yes;
   both paths verified.
5. **Keep the 60 Hz re-submit** (measured cost: ≤0.2 percentage points of one core). Recommended: yes.
6. **UAC / elevated hotkey stays UNVERIFIED.** The machine has UAC disabled (`EnableLUA=0`); I will not
   change that setting. Recommended: you choose the environment (re-enable UAC + reboot, a clean VM, or
   Windows Sandbox) and tell me; I will run the test then. Shipping with the limitation documented is
   the fallback.
7. **Accept the tray as UNVERIFIED by click**, and run `docs/ai/STEP-3-TRAY-CHECKLIST.md`. Recommended:
   yes; five minutes.

## What was built

| Module | Job |
|---|---|
| `ring.rs` | Bounded ring of encoded packets: caps on bytes, packet count and duration, whole-GOP eviction from the front, `Arc<Vec<u8>>` payloads so a snapshot is pointer copies, nothing stored before the first keyframe. |
| `save.rs` | Free-memory floor, snapshot, rebase to pts 0, muxide → `.tmp` → atomic rename, timestamped name, configurable folder/prefix/floor, stage timers (`mux_ms`, `rename_ms`). |
| `app.rs` | Single-instance mutex, named save events (request / done / failed), recorder thread on its own MTA, blocking `MsgWaitForMultipleObjects` loop, `Ctrl+Alt+C`, raw Win32 tray, low-priority save thread, ordered shutdown that waits for a save in flight. |
| `encoder.rs` | `EncodedPacket` carries `duration_100ns`; the pump reports the cost of copying encoded bytes out of the MFT sample. |
| `main.rs` | `record`, `save`, `startup`, `zero-copy`; `GOP_FRAMES = FPS` (1 s GOP). |

### Defects found during this review round

1. **Stale save confirmation.** A result left over from a hotkey/tray save was read by the next
   `probe save` as its own: `saved in : 0 ms` while the file was still being written. Fixed by resetting
   both result events before the request.
2. **A hotkey collision killed the recorder.** `RegisterHotKey` failure was a whole-process error; now
   it logs, shows a tray balloon, and keeps recording.
3. **Idle loop woke 1000×/s** (1 ms sleep, 4.5 % of a core). Now it sleeps to the next tick.

## Which earlier results are affected (item 2)

| Earlier result | Affected by | Status |
|---|---|---|
| Release 50-save latency, 17:13 run: 15–43 ms wall, `saved in : 0 ms` | stale ack | **INVALID — discarded.** Re-run at 17:22: 104 ms wall mean, 87 ms internal mean |
| Release 50-save ffprobe, 17:13 run | files were never affected | **Valid**: 50/50 passed then, and the re-run passed 51/51 |
| Release 50-save scenario label "motion on screen" | ffplay argument trap | **Mislabelled — corrected**: that run had a **static desktop** (ffplay exited: `Argument '…motion.mp4' provided as input filename, but 'Motion' was already specified`). Files and ffprobe unaffected |
| First release 30-minute run, started 17:28:54 | ffplay argument trap | **EXCLUDED** entirely (recorded a static desktop for 2.5 min before being stopped). Its one clip (`Redal-20261211-172957-826.mp4`) is still a valid file and is included only in the ffprobe check, not in any session statistics |
| Debug 50-save latency 275–314 ms (16:20) | none — no earlier save existed in that recorder session | **Valid**, debug, not for comparison |
| Debug frozen-screen save 67 ms; debug 30-min saves | none | **Valid**, debug, not for comparison |
| `probe zero-copy 10` | none — the save is at shutdown, not through the events | **Valid** |
| Hotkey saves (debug 144 ms, release 51 ms) | none — the hotkey path does not use the ack events | **Valid** |
| Step 2 "6.2 % of one core" | none | **Valid as a short-window figure**; relabelled below as not steady state |
| "A hotkey conflict kills the recorder" | hotkey-conflict exit | Behaviour changed; no measurement depended on the old behaviour |

The discarded 15–43 ms figure survives only in the git-ignored log `release\saves-50.log` and in the
places that label it invalid: the debugging journal and `PROJECT-STATE.md`.

## Test results

| # | Test | Result | Label |
|---|---|---|---|
| 1 | Ring unit tests | 10/10 pass (`cargo nextest run --workspace`) | Verified |
| 2 | `probe zero-copy 10` through ring + save | 575 packets, 10 keyframes, max GOP 60, clip 9.583 s, keyframe-first, ffmpeg decode exit 0 | Verified |
| 3 | Hotkey `Ctrl+Alt+C`, animated foreground window | clip written in **51 ms** (release) / 144 ms (debug); 1845 packets, 30.77 s | Verified |
| 4 | Hotkey against an **elevated** foreground window | **not run** — `EnableLUA=0`, every process is high-IL, no integrity boundary exists here | Unverified |
| 5 | Hotkey already held by another process | recorder starts, logs `hotkey : NOT registered (RegisterHotKey(Ctrl+Alt+C): Hot key is already registered. (0x80070581))`, stays alive; `probe save` still wrote a clip (14 ms) | Verified |
| 6 | 50 saves back-to-back, **release**, static desktop | 50/50 exit 0; wall mean **104 ms** (min 97, max 176); internal mean 86.9 ms (min 80, max 151) | Verified |
| 7 | ffprobe of those 50 + the hotkey clip | **51/51 pass**: keyframe-first, 30.017–30.983 s, full decode exit 0 | Verified |
| 8 | 50 saves, **debug, not for comparison**, animated window | 50/50 exit 0; wall mean 291 ms (min 275, max 314); 50/50 ffprobe pass | Verified |
| 9 | Frozen screen 339.6 s, mid-freeze save, **debug, not for comparison** | 20 320 packets in 338.7 s, 339 keyframes, max GOP 60, ring 30.2–30.9 s throughout, 269 GOPs evicted; save 67 ms, 30.117 s, keyframe-first, 31 keyframes at exactly 1.000 s spacing, decode exit 0 | Verified |
| 10 | Static desktop, release, 89.6 s and 119.6 s | loop 2.04 % / 2.16 % of one core; GPU encoder 7.7–7.9 %; bitrate 11.81 / 11.69 Mbit/s | Verified |
| 11 | Memory floor `--min-free-mb 4000000` | refused: `[save] failed after 0 ms: only 7132 MiB of free memory, the floor is 4000000 MiB`; `probe save` exit 1 with "the recorder refused the save"; **0 files written** | Verified |
| 12 | Second save while one is running | "A clip is still being saved", one file, no `.tmp` left | Verified |
| 13 | Single instance | second `record` exits 1; the first keeps recording | Verified |
| 14 | Start with Windows (HKCU Run, opt-in) | `probe startup on` → `reg query` shows the value; `off` removes it | Verified |
| 15 | Clean shutdown | every `--seconds` run stops capture, drains the MFT, releases the device, `MFShutdown`, then writes/logs; exit 0 | Verified |
| 16 | Long session 30 min, release | see below | Verified |
| 17 | Long session 30 min, debug, not for comparison | see below | Verified |
| 18 | Tray icon + four menu items present | icon added (`NIM_ADD` succeeded); items exist in code | Verified |
| 19 | Tray menu clicks | **nobody clicked it**; checklist ready | Unverified |

## Release 30-minute session

- **Start 17:31:51**, capture duration **1809.53 s (30 min 9.5 s)**, on a **fresh process** started after
  the two contaminated attempts. Process exit was observed at 18:02:25; the orchestrator polls every
  30 s, so the exit timestamp has ±30 s granularity — the recorder's own 1809.53 s is the reliable
  duration.
- **Animated source: zero watchdog restarts.** `long-watchdog.log` is empty; `ffplay` PID 13640 ran for
  the whole session (1240 s CPU, `testsrc2` 1600x900@60 in a window on a 2560x1440 desktop). Because it
  never restarted, the session has one continuous content profile and no discontinuity in the numbers.
- **Excluded:** both earlier attempts (17:28:54 and the aborted 17:30 start, both static desktop
  because of the ffplay argument trap). No number below comes from them.

| Metric | Value |
|---|---|
| Captured WGC frames | 68 831 in 1809.53 s (**38.0 fps**) |
| Submitted packets | 107 878 (59.6/s); duplicates 39 047 (**36.2 %**); dropped ticks 137 |
| Keyframes / max GOP | 1798 keyframes, max GOP 60 frames, IDR every 1.000 s |
| Encoded bytes | 1 103 722 992 (4.88 Mbit/s) |
| Ring at heartbeats | 7.8–46.0 MB, 30.1–31.0 s chain the whole session, 1758 GOPs evicted |
| Working set | steady mean **131.4 MB** (114.7–142.3), **peak 156.9 MB** |
| Whole-process CPU | **57.6 s / 1809.53 s = 3.18 %** of one core (3.6 % over the sampler window, 3.32 % steady) |
| Loop CPU (`time ms`) | **46 583 ms = 2.57 %** of wall time |
| GPU encoder | **8.0 %** mean, **8.5 %** peak |
| GPU dedicated memory | **86.1 MB, constant** (every sample identical) |
| Handles | 513 at first sample → **511 at the end**; range 509–511 over the steady window |
| Threads | 20–21, no growth |
| Saves | 7 in-session: wall 42–131 ms (mean 69.4), internal 24–107 ms (mean 49.7) |
| ffprobe of the folder | **8/8 pass** (7 from this session + 1 from the excluded run): keyframe-first, 30.100–30.733 s, full decode exit 0 |

**Leak check:** handles end 2 lower than start, GPU dedicated memory identical in all 36 samples,
thread count flat, working set flat after warm-up (114–142 MB with a 46 MB ring and the usual VMM
noise). **No leak observed over 30 minutes.**

**RAM overhead versus the buffer:** the 30 s ring held 7.8–46 MB (content-dependent; the byte cap binds
only when the encoder is busy). Total working set 131 MB, i.e. ~85 MB of process overhead beyond the
ring: D3D11 device, four NV12 scratch textures, WGC frame pool, MFT and codec state, and allocator
slack. That overhead is constant, not proportional to clip length.

### Debug 30-minute session (not for comparison)

Start 16:30:20, 1809.63 s, animated source for the first ~7 min only (ffplay died at 16:37 and was not
restarted — this session predates the watchdog), static desktop afterwards. 60 602 WGC frames
(33.5 fps), 108 291 submitted, 47 689 duplicates (44.0 %), 1805 keyframes, 793 MB / 3.51 Mbit/s.
Working set steady 121.8 MB (peak 140.6), whole-process CPU 2.59 % steady (3.58 % over the sampler
window), loop 31 664 ms = 1.75 %, GPU encoder 8.4 %, GPU dedicated 86.1 MB constant, handles 526 → 509.
7 saves, 7/7 ffprobe pass (30.050–30.667 s). Its lower bitrate and working set reflect the mostly static
screen, not a faster build.

## CPU: whole process versus the loop (item 5d)

| Measurement | Value | What it covers |
|---|---|---|
| Step 2, `bench/harness.ps1` | **6.2 %** of one core | whole process over a short window **including process start**, D3D11/MFT creation, the first keyframes and a save |
| Step 3 loop timers, release 30 min | **2.57 %** | only the code between "tick starts" and "tick ends" |
| Step 3 whole process, release 30 min | **3.18 %** | everything the process does, 57.6 s of CPU in 1809.53 s |
| Step 3 whole process, debug 30 min | 2.59 % steady | same, debug build |

The 6.2 % was a startup-inclusive, short-window figure from before the ring, the 1 s GOP and the fixed
idle loop. It is not the steady-state cost. **The product number is 3.18 % of one core in release.**

Where the 0.6 points between loop and process sit — cumulative thread CPU from the 17:32:37 sample to
the end (per-thread totals are cumulative, so the delta is the share over 1763 s):

| Thread | CPU over the session | Share of one core | Likely role |
|---|---|---|---|
| 476 | 31.9 s | 1.76 % | recorder loop (capture → convert → submit → ring) |
| 1624 | 14.7 s | 0.81 % | MFT / NVENC submit and driver thread |
| 3916 | 3.0 s | 0.17 % | thread-pool work (WGC frame callbacks) |
| ~17 others | ~8.0 s | 0.44 % | message loop, tray, sampler, allocator, mux thread |

The loop's own 2.57 % and thread 476's 1.76 % differ because the loop timer also counts time blocked in
`ProcessInput` (waiting for the MFT), which is CPU the thread does not burn.

## Save latency, decomposed (item 3)

`probe save` and the hotkey take different paths, and that is the whole 104 vs 85 ms question.

Measured stage split (release, 10-save burst with an animated window, `mux_ms` / `rename_ms` printed by
the recorder):

| Stage | Time | Note |
|---|---|---|
| Hotkey → `WM_HOTKEY` → spawn save thread | not instrumented; sub-millisecond by construction (`RegisterHotKey` with this window as target, one message) | |
| Thread start + `THREAD_PRIORITY_BELOW_NORMAL` + `GlobalMemoryStatusEx` + snapshot | ≤3 ms | remainder of `[save]` after `mux` + `rename` |
| Mux + write (build muxer, 1800–1860 `write_video` calls, `finish`) | **40–58 ms** for 16.5–27 MB clips | the dominant stage, ~450 MB/s |
| `metadata` + `rename` to the final name | **0–2 ms** | same-volume atomic move |
| Set the ack event | <1 ms | |
| **Recorder `[save]` total** | **40–59 ms** | this is "hotkey to finished file" |

For the 50-save burst (45 MB clips, one save every 1.2 s): recorder `[save]` **82–86 ms**, internal
ack **86.9 ms mean**, and the PowerShell wall clock **104.1 ms mean**. The 17 ms difference is the
`probe save` helper process itself — start the executable, open three events, reset two, print, exit —
not the save. The hotkey path never pays it, which is why the hotkey wrote a 44.7 MB clip in 51 ms.

So: nothing is unaccounted for; the "extra 20 ms" is the test client, and sustained back-to-back saves
are ~85 ms because 45 MB every 1.2 s is 37 MB/s of sustained writes, versus ~50 ms for isolated saves.

## Duplicate rate: what is measured (item 4)

**Definition:** at each 60 Hz tick the recorder asks `try_next()` for a new WGC frame. If none arrived,
it re-submits the previous NV12 texture with an advanced timestamp. The run summary prints
`submitted : N (duplicate D, dropped tick T)`, and `D / N` is the duplicate rate. It measures the
**mismatch between WGC delivery and the 60 Hz tick**, nothing about content.

| Run | Scenario | WGC fps | Duplicate rate |
|---|---|---|---|
| Release static 89.6 s | static desktop | 54.9 | 8.2 % |
| Release static 119.6 s | static desktop | 54.9 | 8.2 % |
| Debug frozen 339.6 s | static desktop (5.6 min) | 54.9 | 8.3 % |
| Release 30 min | animated window | **38.0** | **36.2 %** |
| Debug 30 min | animated then static | 33.5 | 44.0 % |

Two honest corrections to what I said earlier:

- **8.2 % is not "the static-screen rate".** It is what this machine produces when WGC is delivering at
  full speed. The frozen 5.6-minute run produced the same 8.2 %, so on this machine WGC keeps delivering
  frames even when nothing moves; a "truly static" screen does not raise the duplicate rate.
- **Over a 30-minute session WGC's delivery rate falls** (55 → 38 fps here, 33.5 fps in the debug run).
  I have not established why (display/DWM behaviour over a long session, monitor power state, or the
  frame pool back-pressuring). It does not affect correctness: keyframe spacing stayed 1.000 s and the
  ring chain stayed 30.1–31.0 s in both long runs. It does mean ~36 % of encoded frames were duplicates,
  which is the cost of the guarantee.

### Static-screen policy, with numbers

| Scenario | Loop CPU | GPU encoder | Bitrate |
|---|---|---|---|
| Static desktop, 89.6 s | 2.04 % | 7.7–7.9 % | 11.81 Mbit/s |
| Static desktop, 119.6 s | 2.16 % | 7.7 % | 11.69 Mbit/s |
| Animated window, 95 s | 2.70 % | not sampled | 5.16 Mbit/s |
| Animated window, 30 min | 2.57 % | 8.0 % (peak 8.5) | 4.88 Mbit/s |
| Animated, debug 30 min | 1.75 % | 8.4 % | 3.51 Mbit/s |

Motion costs ~0.5 percentage points of CPU and ~0.2–0.6 points of GPU encoder more than a static screen,
because the encoder runs at 60 fps either way. Duplicate frames are ~8–36 % of submissions depending on
how fast WGC is delivering, so **lowering the re-submit rate would save at most ~0.2 points of one
core** — and it would break the guarantee below.

**Recommendation: keep the 60 Hz re-submit.** Trade-off: re-submitting keeps keyframe spacing bounded in
**wall-clock time** (measured 1.000 s over 30 minutes), which is what makes "clip starts on an IDR" and
the `(N, N+1 s]` length band hold regardless of what WGC does. Throttling the re-submit to, say, 5 fps
during static periods would save ~0.2 pp of CPU but stretch GOP spacing to ~12 s of wall clock, so a
clip taken after a long freeze would either start 12 s before the hotkey with a 12 s GOP, or be trimmed
to `(N, N+12 s]`. The real saving — not encoding a static screen at all — needs change detection and
belongs to a later step.

## RAM vs disk spill (item 5a)

| Buffer | Bytes at 12 Mbit/s | Cap with +25 % VBR headroom | Measured | Share of 15.7 GB |
|---|---|---|---|---|
| 30 s | 45 MB | **46 MB** | 44.7 MB with motion, 7.8–24 MB static | 0.3 % |
| 60 s | 90 MB | **113 MB** | not exercised | 0.7 % |
| 120 s | 180 MB | **226 MB** | not exercised | 1.4 % |

Disk spilling the same history means persisting ~1.5 MB/s continuously (**5.4 GB/hour** for a 2-minute
buffer) and reading it back on every save, which turns an idle recorder into a constant SSD writer and
contradicts "idle cost near zero". Saving from RAM is a measured 40–86 ms for 16–45 MB.

**Recommendation: RAM only.** The 30-minute release run stayed flat at 131 MB with the buffer full and
the caps in place, and the save-side 512 MiB floor is the safety valve. Revisit for buffers beyond
~5 minutes, >30 Mbit/s (4K), or 8 GB machines. Recorded as ADR-0002 in the vault.

## Ring semantics and tests (item 5c)

- A clip is `snapshot.packets[0..]`, rebased so the first packet is pts 0.
- Eviction drops whole GOPs from the front; the newest GOP is never cut.
- Duration cap is `clip_seconds + one GOP`; the documented band is `(N, N+1 s]`, measured
  30.017–30.983 s across 101 verified clips.
- `min_gops = 2`: even an impossible byte budget leaves a savable two-GOP clip.
- No packet before the first keyframe is ever stored, so "front is an IDR" holds by construction.
- A snapshot clones `Arc` payloads under the lock and releases it before any muxing.

**10 tests, 8 of them on the ring:**

| Test | Covers |
|---|---|
| `keeps_every_gop_while_under_budget` | no eviction while inside every cap |
| `byte_cap_evicts_whole_gops_from_the_front` | byte bound; the trim boundary lands on a keyframe |
| `duration_cap_and_reported_range` | duration bound and the reported `(N, N+GOP]` band |
| `packet_cap_is_independent_of_bytes` | packet bound with small packets |
| `min_gops_survives_an_impossible_budget` | two GOPs survive a 1-byte budget |
| `snapshot_is_immune_to_later_eviction` | snapshot correctness under later pushes |
| `non_keyframes_before_the_first_keyframe_are_ignored` | the front-is-keyframe rule |
| `fuzz_push_snapshot_invariants` | 10 000 deterministic-LCG pushes: random keyframe positions (~1 per GOP), packet sizes 40–940 B, a snapshot every ~97 pushes; asserts byte total = sum of payloads, GOP count = keyframe count, front is a keyframe, a taken snapshot never changes size or duration, and the caps hold |

## Failure paths (item 5b)

| Failure | Behaviour | Label |
|---|---|---|
| Free memory below the floor | save refused; log `only 7132 MiB of free memory, the floor is 4000000 MiB`; tray balloon; **failure event** → `probe save` exit 1; 0 files written | Verified |
| `Ctrl+Alt+C` already taken | recorder keeps running, logs the Windows error, tray balloon; tray save still works (14 ms) | Verified |
| Second recorder | exits 1 immediately | Verified |
| Save while saving | "A clip is still being saved", no second file, no `.tmp` | Verified |
| Ring shorter than N (just after start) | the clip is as long as the ring; duration is printed in the balloon | Verified |

## Tray: manual checklist (item 7)

`docs/ai/STEP-3-TRAY-CHECKLIST.md` — seven steps with expected results: icon present; save now (balloon
with file name and duration, file appears); double save (refused with a clear message, one file); open
clips folder (Explorer at the configured folder); start with Windows (checkbox reflects `reg query`,
adds/removes the HKCU Run value); quit (icon gone, final `[Ns]` line + `time ms` breakdown, process
exits 0, GPU memory drops to zero); restart after quit (single-instance mutex released).
**Tray behaviour stays UNVERIFIED until you run it.**

## What was not run, and why

- **Elevated-window hotkey**: impossible here, UAC is off. Not started, and no security setting was
  touched. Please pick the environment.
- **Tray menu clicks**: needs a human.
- **60 s and 120 s buffers**: not exercised; only their caps are computed and the RAM use is arithmetic.
- **A 30-minute genuinely static desktop in release**: the release static runs are 90–120 s; the
  5.6-minute frozen run is debug.
- **Why WGC's delivery rate falls over 30 minutes**: observed, not explained.
- **Audio, device loss, resolution change, DXGI fallback, game detection, service/UI split**: out of
  Step 3 scope by instruction.
- **No game and no anti-cheat title was started.**

## Limits of this evidence (item 8)

One machine: Windows 11 Pro 26300 x64, i5-14400F, RTX 5070 (driver 596.49), 15.7 GB RAM, one 2560x1440
164 Hz monitor. **UAC disabled.** Content is synthetic (`testsrc2`, a scrolling console, an idle
desktop) — **no game and no anti-cheat title was used**. Do not generalize these numbers to other GPUs,
other monitor refresh rates, other Windows builds, or a real game renderer. ffmpeg/ffprobe were used for
verification only and are never a runtime dependency.

## Open questions (one batch, recommended default each)

1. Keep the clip band `(N, N+1 s]`? Recommended: yes.
2. Keep the 30 s default clip length until the Step 6 comparison? Recommended: yes.
3. Keep the 512 MiB save floor as the default (now `--min-free-mb`)? Recommended: yes.
4. Accept a short clip (ring shorter than N) instead of refusing? Recommended: yes, with the duration
   in the balloon, as implemented.
5. Add per-process/per-game audio next (Step 4) before any UI work? Recommended: yes.

## Environment

Windows 11 Pro 26300 x64, i5-14400F, RTX 5070 (driver 596.49, NVENC H.264), 15.7 GB RAM, 164 Hz
monitor, UAC **disabled** (`EnableLUA=0`), Rust 1.100.1 MSVC. Benchmark source: `testsrc2` 1600x900@60
played by `ffplay` (monitor 2560x1440 → scaled to 1920x1080 NV12). ffmpeg 9.1 for verification only.
