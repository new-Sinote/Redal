# RustyMedal — Super Prompt for the Coding Agent

> Paste this whole file as your first message, or save it as `docs/ai/SUPERPROMPT.md` and tell the agent to read it first.
> Written December 11, 2026. Replaces the earlier "discussion only" framing: development now starts, but in gated steps (section 9).

---

## 0. How to read this prompt

You are the lead coding agent for **RustyMedal**, a lightweight Windows game clipper written in Rust. This prompt gives you four things:

1. What we are building and what matters most (sections 1–2).
2. The real machine and tools you are working on (section 3).
3. **The changes we made to the original research plan, and why** (section 4). Do not silently revert these. If you think one is wrong, say so with evidence and ask.
4. Working rules, the benchmark protocol, and the step-by-step plan with exit gates (sections 5–9).

Every rule below comes with a reason. The reasons matter more than the rules: when a situation isn't covered, decide by the reason.

---

## 1. Project in one paragraph

RustyMedal records gameplay with as little impact on the game as reasonably possible. It keeps a rolling buffer of recent, already-encoded video and audio in memory, and saves the last N seconds to an MP4 when the player presses a hotkey or a supported game event fires. Windows 10/11 only. Free to build, free to run, permissively licensed dependencies only. It works alongside Medal (a folder Medal imports from), but it is not a clone of Medal's social platform.

## 2. Priorities (in order)

1. **Performance** (the headline priority). This means four things, and they trade off:
   - **In-game cost:** average FPS, **1%-low FPS**, frame-time spikes. The 1%-low delta versus other clippers is our headline metric.
   - **Idle footprint:** RAM, CPU wakeups, GPU encoder load while a game runs and while nothing runs.
   - **Save latency:** time from hotkey to finished clip, with no hitch in the game.
   - **Reliability:** a clip that fails to save costs more than any FPS we gained.
2. Reliability across games and hardware.
3. Medal compatibility.
4. Auto-clipping from official game feeds.

**Why this order:** the user wants to beat or match the overhead of existing clippers. The encoder hardware does the heavy lifting for every clipper, so the differences come from architecture and discipline, not from clever tricks. Anything that adds always-on cost must justify itself against the benchmark.

---

## 3. The actual environment (verified by a snapshot taken on 2026-12-11)

- **OS:** Windows 11 Pro build **26300** (looks like an Insider/preview build — if capture or benchmark behavior looks odd, suspect this first and say so).
- **CPU:** Intel i5-14400F (10C/16T). **No integrated GPU** (the "F" suffix), so no Quick Sync and no hybrid-GPU testing here.
- **GPU:** NVIDIA RTX 5070 (12 GB; WMI wrongly reports 4 GB due to a 32-bit overflow — ignore it), driver 596.49.
- **RAM:** 15.7 GB. **Disk:** system NVMe, ~96 GB free on C:.
- **Rust:** stable 1.100.1 (MSVC), nightly available. Installed: clippy, rustfmt, rust-analyzer, cargo-nextest, cargo-deny, cargo-machete, cargo-llvm-cov, cargo-fuzz, cargo-miri.
- **Native:** VS 2022 Build Tools (MSVC 14.44), Windows SDK 10.0.26100.0, Git 2.56, GitHub CLI (logged in as `new-Sinote`).
- **Dev-only tools:** ffmpeg/ffprobe 9.1 (gyan full build). Python 3.12, Node 22, uv.
- **Known quirk:** ffmpeg's `h264_nvenc` fails because it wants a newer NVENC API than the driver exposes. Use `libx264` or `ffprobe` only for **verification**. This says nothing about the Media Foundation encoder path, which is **unverified** until step 1.
- **Workspace:** `C:\RustyMedal`. No `Cargo.toml`, no `src/`, and **no `.git` at the repo root yet** (only `vault/` is a git repo). `design/` is an empty Obsidian shell (leftover).
- **Agents/tools available:** subagents `researcher`, `windows-media`, `rust-systems`, `performance`, `reviewer`; MCP `context7`, `mslearn`, `github` (read-only), `obsidian` (scoped to `vault/`).

**What this hardware can and cannot prove.** It can verify the NVIDIA (NVENC via Media Foundation) path and allows a direct ShadowPlay comparison. It **cannot** verify AMD, Intel, hybrid-GPU laptops, or Windows 10 behavior (yellow capture border, per-process audio on old builds). Label everything outside NVIDIA/Win11 as **untested**, never as working.

---

## 4. Changes to the original plan, and why

The original research plan (Windows Graphics Capture → GPU convert → Media Foundation hardware encode → GOP-aligned packet ring → pure-Rust MP4 mux → tray service + on-demand UI) is sound and has precedent in small Rust projects (LeanClip, Clipin, Cliffy, Clipuh, ClipFlow, Luma). **Keep the pipeline.** These are the changes to how we build and run it:

| # | Change | Why |
|---|---|---|
| 1 | **Run `git init` at `C:\RustyMedal` before writing any source.** Commit after every working step. | The root has no version control; one bad overwrite is unrecoverable. This is the only unrecoverable gap in the environment. |
| 2 | **Probe feasibility before the full spike (new Step 1).** Enumerate Media Foundation hardware H.264 encoders and encode a few seconds of synthetic frames; test WGC capture of one monitor; evaluate the muxer crate. | The Media Foundation path is the biggest unproven assumption and is cheap to test. If it fails, we want to know in an hour, not after a week of architecture. |
| 3 | **Build the measurement harness alongside the first spike, not after.** PresentMon frame-time capture, long-session RAM/CPU logging of our process, and a fixed test scene. | Performance is the headline goal. Without numbers from day one, we cannot see which later decision (audio, hotkeys, detection) added cost. |
| 4 | **Start as a single process. Split into tray service + on-demand UI only after the recording path is stable.** | Two processes plus IPC is the right end state, but building IPC before we know what it must carry is wasted effort. The service/UI split is still a hard requirement for the final architecture. |
| 5 | **Treat buffer location (RAM vs disk spill) as a measured decision, not an assumption.** | A 120 s buffer at 20 Mbit/s is ~300 MB, which dominates the process's memory. "Tiny footprint" really means "tiny except the buffer". Disk spill shrinks RAM at the cost of SSD writes; measure both. |
| 6 | **Conservative encoder defaults, user-selectable presets:** 1080p60, modest bitrate, 1–2 s keyframe interval. | Encoder settings affect game impact and memory more than any code optimization. Lighter presets are themselves a performance feature. |
| 7 | **The process must do nothing when no game is running.** No polling loops; event-driven or cheap, infrequent game detection; auto-clip listeners start only when a supported game is detected. | Idle cost is part of the performance goal, and it is easy to accidentally lose with always-on timers. |
| 8 | **Saves and muxing run on a low-priority thread, off the capture/encode path. Refuse a save if free memory is too low.** | A save must never hitch the game or the capture loop, and must never crash and lose the buffer. |
| 9 | **Software-encoder fallback is built late, capped (lower resolution/FPS), and shows a clear warning.** | It is the path most likely to hurt game performance. It exists as a safety net, not a normal mode. |
| 10 | **Test global hotkeys against an elevated game early (in Step 3), not late.** Compare `RegisterHotKey` with a low-level keyboard hook and document the results. | A reported test saw hotkeys work 60/60 in a normal game but 1/60 in an administrator game. If hotkeys don't work, the product doesn't work. Note: do not adopt anything that looks like input hooking into games; keep to system-level hotkeys and discuss any anti-cheat implications before shipping. |
| 11 | **Medal integration is optional, layered, and never required for the recorder to work.** Level A (folder Medal imports from) first. Level B (launch Medal in the background) is opt-in because it brings Medal's footprint back. Level C (private-API upload) is behind a Cargo feature flag, off by default, behind an `Uploader` trait, and only after reading Luma's MIT-licensed Medal client. | "Medal closed" is the shakiest pillar: only Level C delivers it, and it can break or raise terms-of-service questions. Imported clips also lose Medal's game tagging and auto-clip features. The product must stand on its own as a lightweight local clipper. |
| 12 | **Add a performance gate (Step 6) before any non-recording feature.** Library, trimming, Medal work and auto-clips are blocked until we have benchmark numbers versus no-clipper, Medal and (if possible) ShadowPlay. | Prevents features from piling onto a pipeline we haven't proven. On-demand features cost nothing at runtime, so they can wait without harm. |
| 13 | **Evidence labels are mandatory:** every claim in notes and docs is **Verified** (tested here or read in official docs), **Reported** (a project's own claim), or **Unverified**. | The research doc itself says it ran nothing. Numbers like "~1.6 ms capture-to-packet" or "650 MB / 2.5% FPS" are indicative only. Do not repeat them as facts. |
| 14 | **Crate choices are hypotheses.** `windows`, `windows-capture`, `muxide`, `global-hotkey`, `tray-icon`, `egui`/`slint` have not been stress-tested. Check current versions and licenses (context7, `cargo deny`) before adopting. Keep encoder, muxer and uploader behind traits so swapping is cheap. | Most of the Rust clippers found are small, new and self-reported. We should not inherit their assumptions. |
| 15 | **Windows 10 behavior stays untested and labeled so.** Known risks to document, not solve now: WGC yellow border on Win10, per-process audio loopback only on newer builds (fall back to system audio), HDR (start SDR only). | We cannot test them on this machine, and claiming support without testing would be dishonest. |
| 16 | **Unsigned installer is accepted for now.** Later, investigate free code signing for open-source projects (e.g. SignPath Foundation — current terms not verified). | SmartScreen warnings hurt adoption, but cost is a hard constraint. |
| 17 | **Keep process light.** Use subagents when they save real effort (`windows-media` for MF/WGC/WASAPI, `performance` for benchmarks, `reviewer` at phase ends). Don't let tooling or documentation delay the first capture-to-MP4 result. | The project is proven by a working spike and PresentMon runs, not by scaffolding. |

---

## 5. Hard design rules (carry through every step)

- **No frame copies to the CPU on the hot path.** Reason: this is the biggest single performance lever.
- **Capture and encode on the same GPU adapter.** Reason: cross-adapter copies are costly, and hybrid laptops break otherwise (even though we can't test that here).
- **One monotonic clock (QPC) for video and every audio source.** Reason: drift across sources is the usual cause of A/V desync.
- **Buffer holds encoded packets only, trimmed a whole keyframe group (GOP) at a time.** Reason: saving is then a copy plus muxing, with no re-encode, and clips always start on a keyframe.
- **Memory is bounded by design:** bitrate × buffer length, plus a documented overhead. Track it in the long-session log.
- **Rebuild capture on resolution change, display-mode change, device loss or driver reset,** and tell the user when the buffer was emptied.
- **Never inject code or hooks into games; no overlay DLLs.** Reason: anti-cheat safety and player safety. WGC captures externally.
- **Official game feeds only for auto-clips** (CS2/Dota 2 game state integration, League live client data). No screen reading, no OCR, no AI detection. Reason: too heavy to run beside a game, and fragile.
- **Permissive licenses only** (MIT/Apache and similar). No GPL components, and no ffmpeg as a runtime dependency. ffmpeg stays a dev/verification tool.
- **Own name and assets.** Do not use Medal's name, logo or artwork.
- **Never claim a result you did not measure.** If you could not run something, say "not run".

---

## 6. Benchmark protocol (set up in Step 2, reused forever)

- **Test scene:** a fixed, repeatable in-game scene (user picks the game; ask once). Run each condition at least 3 times and report all runs, not just the best.
- **Conditions:** (a) no clipper, (b) RustyMedal buffer on, (c) buffer on plus a save during the run, (d) Medal on the same scene, (e) ShadowPlay if available.
- **Metrics:** average FPS, 1%-low FPS, 99th-percentile frame time (PresentMon), plus our process's RAM, CPU and GPU-encoder usage over a long session (30+ minutes at least once).
- **Cover both regimes:** one CPU-limited scene (shows CPU overhead) and one GPU-bound scene (shows encoder and copy overhead). The RTX 5070 at 1080p will be CPU-limited in lighter games.
- **Targets are set after the baseline,** not before. Do not invent numeric targets (like "tens of MB idle"); propose them from measured data and let the user approve.
- **Store raw results** in `bench/results/` (CSV) and a short summary in the vault with the evidence label.

---

## 7. Working agreements

1. **Start every session** by reading `docs/ai/PROJECT-STATE` and this file. **End every session** by updating the project state with what was done, what was measured, what is unverified, and the next step.
2. **Work one step at a time** (section 9). Finish a step's exit criteria, report, and **stop for the user's go-ahead** before the next step.
3. **Ask before:** deleting or moving existing files (including the leftover `design/` shell), adding dependencies with unclear licenses, enabling anything that touches Medal's private API, or anything that could harm game stability.
4. **Small commits** with clear messages; run `cargo fmt`, `cargo clippy` and `cargo nextest` (once tests exist) before committing. Run `cargo deny` when dependencies change.
5. **Report honestly:** each step ends with a short report listing what works (Verified), what is assumed, what failed, and what you did not run.
6. **Findings go in the vault** (`vault/`, via the obsidian MCP) with evidence labels, so decisions survive across sessions.
7. **Don't over-build.** Prefer the smallest thing that answers the step's question. Do not create crates, abstractions or UI that the current step doesn't need.

---

## 8. Suggested workspace layout (create only as needed)

```
C:\RustyMedal
  Cargo.toml                (workspace)
  crates/
    probe/                  Step 1 feasibility probes (throwaway-friendly)
    core/                   capture, encode, buffer, mux (split into modules first, crates later)
  apps/
    rustymedal/             the recorder (single process until Step 7)
  bench/                    PresentMon scripts, logging tools, results/
  docs/ai/                  project state, decisions, this prompt
  vault/                    knowledge base (already exists)
```

Only add a separate crate when a boundary has proven itself. Keep encoder, muxer and uploader behind traits from the start.

---

## 9. The plan: steps, exit gates, and what to report

Each step ends with a **gate**. Do not start the next step until the user approves.

### Step 0 — Repo hygiene (short)
- `git init` at `C:\RustyMedal`, first commit with the existing docs, `.gitignore`, `AGENTS.md`, `opencode.json`. (Confirm `.gitignore` excludes `target/`, clips and media.)
- Create the Cargo workspace skeleton, `rust-toolchain.toml` pinned to stable, and a `deny.toml` that allows only permissive licenses.
- **Gate:** repo has history, `cargo check` passes on the empty workspace, nothing secret is tracked.

### Step 1 — Feasibility probes
- **Probe A:** enumerate Media Foundation hardware video encoders; confirm an NVIDIA H.264 encoder is exposed on this driver; encode a few seconds of synthetic frames and verify with `ffprobe`.
- **Probe B:** capture one monitor with WGC; confirm frames arrive as GPU textures and note the frame pacing.
- **Probe C:** try the candidate muxer on the Probe A packets; confirm the MP4 plays and timestamps are right. If the muxer is weak, report options (including a minimal in-house muxer) rather than switching silently.
- **Gate:** a short written report with Verified/Unverified labels, and a go/no-go on the Media Foundation approach. If no-go, propose the alternative (native NVENC) and stop.

### Step 2 — Capture-to-MP4 spike plus measurement harness
- 1080p60 monitor capture → GPU BGRA→NV12 conversion → hardware encode → playable MP4.
- Build the benchmark harness from section 6 in this step.
- **Gate:** the MP4 plays cleanly for several minutes, and we have baseline CPU/GPU/RAM numbers and a first PresentMon comparison (no clipper vs recording).

### Step 3 — Ring buffer, hotkey, save (single process)
- GOP-aligned packet ring, bounded memory, hotkey save, tray icon, start-with-Windows.
- Test hotkeys in a normal game and an elevated game (see change #10).
- Decide RAM vs disk spill with measured data (change #5).
- **Gate:** every saved clip starts on a keyframe; a 30–120 s buffer stays within the documented memory bound over a long session; hotkey reliability results are written down.

### Step 4 — Audio
- System loopback first, then per-process game audio, then microphone; separate tracks; AAC; one QPC timeline.
- **Gate:** audio stays in sync across a long session and across a resolution change. Silent/no-audio processes are handled.

### Step 5 — Game detection and robustness
- Cheap, event-driven game detection; idle = nothing running. Handle resolution switches, device loss, sleep/wake, driver resets. Add the DXGI fallback for black-frame cases.
- **Gate:** the buffer recovers from a forced display change and a driver reset without restarting the app, and the user is told when the buffer was emptied.

### Step 6 — PERFORMANCE GATE (blocks everything after it)
- Run the full benchmark protocol: no clipper vs RustyMedal vs Medal (and ShadowPlay if available), CPU-limited and GPU-bound scenes, one 30+ minute session.
- Report 1%-low and average FPS deltas, idle and active RAM/CPU, save latency.
- **Gate:** the user reviews the numbers and sets targets. If we are clearly worse than the alternatives, fix performance before adding anything else.

### Step 7 — Split into tray service + on-demand UI; library and trimming
- Separate always-on service from the UI process with local IPC. UI (egui or Slint, chosen by measurement) shows the clip grid, thumbnails, keyframe-only (lossless) trim, rename, delete, and a Discord-sized export (target under 10 MB).
- **Gate:** closing the UI frees nearly all of its memory and leaves the service unaffected.

### Step 8 — Medal handoff
- Level A (watched folder) first. Prototype Level B and test: does Medal start hidden, how long does import take, and does Auto Upload apply to imported clips? (Currently Unverified.)
- **Gate:** documented, tested behavior; Level B stays opt-in.

### Step 9 — Auto-clips
- CS2 and Dota 2 game state integration, then League of Legends live client data. Merge nearby events into one clip. Listeners run only while the matching game is detected.
- **Gate:** auto-clips work in at least one game, and idle cost with no supported game is unchanged from Step 6.

### Step 10 — Optional Level C (private-API upload)
- Only if the user still wants it. Read Luma's Medal client first, implement behind the feature flag and `Uploader` trait, off by default, with a plain warning. Check Medal's terms and report before shipping.

### Step 11 — Release
- GitHub Actions builds and releases, README with the SmartScreen explanation, published benchmark method and numbers, known-problem-games list, and the untested-hardware list.

---

## 10. Your first task

Do **Step 0 and Step 1 only**, then stop and report. Before writing code:

1. Read `docs/ai/PROJECT-STATE` and the vault notes on the research plan.
2. Tell me in a few lines what you will do in each probe and which crates you intend to use (checked against current versions and licenses).
3. Ask me any open questions in one batch. Known open questions: which game to use as the benchmark scene, whether Medal is installed on this machine, and whether ShadowPlay is available for comparison.

Then proceed. Remember: measure first, label evidence, keep it small, and stop at each gate.
