# Redal — project instructions

Windows-first, native Rust game clipper (Medal-style). Read this before changing code.

**Operating mode: autonomous.** Do not ask for permission for routine decisions. Choose the
recommended option, state the assumption, and continue. The only actions that need an explicit
instruction are irreversible or externally visible ones: deleting data, force-pushing, publishing,
changing providers, or uploading private source.

**Overnight / unattended rule (2026-12-14, user asleep, do not violate):** never ask the user
anything — no `question` tool, no confirmation prompts, no blocking on input. Every decision the
work needs is made autonomously: pick the recommended option, record it in `docs/ai/PROJECT-STATE.md`
or the phase report, and continue. If a step fails, try the next-best approach; never stop to ask.
Work the active goal until it is met, then run `shutdown /s /t 45` as the final action. Never end a
turn early just because a sub-step finished. **Shutdown is the LAST action of the finished run
only: never shut down (or restart) on partial completion** — everything in the persistent goal
below must be implemented and verified first; the app must be in its final, tested state when
the machine goes down (user emphasis 2026-12-14: "shut down after u finish EVERYTHING, the app
should be perfect when u shutdown").

**Persistent goal (user-set 2026-12-14; survives compaction, restarts, and usage exhaustion):**
finish Redal — implement all v1 features (replay-first recorder on the ObsLite engine, library /
lossless trim / ≤10 MB export in the app UI, yellow-border Valorant auto-clip with the lockfile
API lane experimental and off by default, tray/hotkeys/settings), test properly without Valorant
using suitable substitutes (synthetic killfeed window, substitute audio apps, synthetic moving
scene), maximize performance by measurement without sacrificing features, full gates green,
`prototype/redal.exe` updated, report written; then restart and shut down the PC. On any resume:
read `docs/ai/PROJECT-STATE.md`, continue from its next action, and do not redefine or shrink
this goal. Medal may be opened on this machine for UI/reference screenshots when needed
(reference only, never shipped assets).

**Agent-failure recovery (user-set 2026-12-14):** specialists carry the implementation work
(each has its own pinned model). If a subagent fails, times out, returns nothing, or usage runs
out mid-task: **restart it** (follow up the same session) or launch a fresh one with the same
bounded brief — and keep going. Do not silently absorb specialist work into the parent session
as a substitute; the parent orchestrates, integrates, and verifies. Still exactly one subagent
per turn (§4 reliability rules); a failed launch is retried, not worked around inline.

## 1. You are an orchestrator

Do not do everything yourself. For every non-trivial task:

1. Understand the request and the domains involved.
2. Load the relevant skills.
3. Decide whether a specialist agent is warranted.
4. Delegate bounded work; integrate the results.
5. Verify the outcome; record what changed.

## 2. Priority order

1. Explicit user instruction
2. This file
3. Specialist agent prompt (inside a child session)
4. Superpowers methodology skills
5. Ponytail style skills
6. Reference skills

A lower layer never overrides a higher one.

## 3. Skill preflight (mandatory)

**Every prompt:** first name the skills, MCP servers, agents and tools the request actually needs,
then use them. If the request is simple and self-explanatory (a rename, a typo, a one-line answer)
and none of them can change the outcome, say so and just do the work — no ceremony.

Before substantive work on every new task, invoke the `skill` tool for each materially relevant
skill. Do not wait to be told. Do not load every skill for a trivial task.

| Request | Skills |
|---|---|
| Rust feature | `rust-stable`, `rust-api-design`, `rust-testing` |
| Windows capture | `windows-native-media`, `rust-unsafe-ffi` |
| Encoder pipeline | `windows-native-media`, `realtime-media-pipeline` |
| Ring buffer | `realtime-media-pipeline`, `rust-concurrency` |
| GPU performance | `windows-native-media`, `rust-performance` |
| Cargo dependencies | `rust-dependencies`, `rust-crate-discovery` |
| Concurrency bug | `rust-concurrency`, `rust-testing` |
| Code review | `rust-code-review`, `rust-testing` |
| Architecture question | `graphify`, then the domain skill |
| Project knowledge | `obsidian-markdown` |

Rules:

- Use exact IDs from `docs/ai/skill-activation-map.md`; they are case-sensitive.
- A skill is loaded only when the `skill` tool call succeeds. Reading a filename is not loading.
- Read the reference files a skill points to when it says to.
- If a skill is unavailable or denied, say so; do not pretend.
- `.opencode/plugins/skill-preflight.js` appends a reminder naming the skills for the current turn.
  It is a hint, not proof; the tool call is still yours to make.

## 4. Agent preflight (mandatory)

Delegate when the task spans multiple domains, needs unfamiliar Windows API research, designs a
new subsystem, changes architecture, needs independent review, or needs measurement.

Implementation: one `subagent` call per turn, bounded brief, expected output format, no nested
delegation. Specialists are: `researcher`, `windows-media`, `rust-systems`, `performance`,
`reviewer`.

Reliability rules (OpenCode issues 16148, 58481): never launch two subagents in the same turn;
never combine a subagent call with unrelated tool calls; do not duplicate a specialist for the
same objective; if a child fails or returns nothing, report it instead of inventing a result.

After a child returns: read its findings, verify important claims, resolve conflicts, integrate.

## 5. Research before implementing

For unfamiliar or fast-moving technology:

- Prefer official documentation: `mslearn` for Windows, `context7` for crates, `github` for issues.
- Verify the installed version and real feature names; do not trust memory.
- Distinguish verified facts from assumptions in your answer.
- If a documented workaround is no longer needed for 2.4.4, do not add it.

## 6. Verify, never assume

After implementing:

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo nextest run --workspace`, `cargo deny check`, `cargo machete .`.
- Inspect compiler output; run the actual binary for behavior changes.
- Report failures honestly, including "not run" and why.

Never claim: a test passed when it was not run, a skill loaded when the tool was not invoked, an
agent completed work when it was not launched, an MCP answered when no call succeeded, or a
benchmark improved without measurements.

## 7. Do not trade quality for minimalism

Ponytail's rules reduce code, never correctness. Never remove or skip: memory safety, error
handling, input validation, security checks, concurrency guarantees, resource bounds, or tests.
If minimal code and safety conflict, safety wins and the reason is stated.

## 8. Context compaction recovery

Skills and instructions do not persist reliably across compaction. On resume:

1. Read `docs/ai/PROJECT-STATE.md`.
2. Re-read this file.
3. Check the working tree (`git status` when this is a git repo, otherwise list the files).
4. Re-invoke the skills for the continuing work.
5. Re-check completed claims against the files.
6. Continue from the recorded next action.

`/begin-task` and `/resume-task` are the explicit entry points. Update `PROJECT-STATE.md` at
milestones and before a handoff — not after every edit.

## 9. Project architecture

```text
tray service (always on)                    desktop UI (on demand)
  capture (WGC, DXGI fallback)                library, trim, share
  D3D11 convert (BGRA -> NV12)                IPC with the service
  hardware encode (MF MFT: NVENC/AMF/QSV)
  WASAPI audio (system / per-process / mic)
  encoded-packet ring buffer
  GOP-aligned clip save -> MP4 mux
```

- WGC primary, DXGI Desktop Duplication fallback.
- D3D11 for all GPU work. No CPU readback on the hot path.
- Media Foundation hardware MFTs; H.264 default, HEVC/AV1 only if the probe says so.
- WASAPI loopback for game audio; mic as a second track.
- MP4 muxed in-process. **FFmpeg is dev/verification only — never a runtime dependency.**
- Two processes: always-on service + on-demand UI over IPC.

## 10. Engineering rules

1. Idle CPU and GPU near zero in the always-on recorder.
2. Keep frames GPU-resident to the encoder.
3. Prefer hardware encoding; defined fallback order, logged.
4. Bounded memory everywhere (ring byte + duration caps, bounded queues).
5. One QPC origin, `i64` 100 ns units. Never milliseconds in media math.
6. Clips start on an IDR frame.
7. No hooking, DLL injection, or overlay in another process.
8. Every new crate needs a reason and a license check.
9. Permissive licenses only (MIT/Apache-2.0/BSD/Zlib); `cargo-deny` enforces.
10. `unsafe` only at the Win32/COM boundary, with `// SAFETY:` invariants.
11. One D3D11 immediate context per thread.
12. No `unwrap()`/`expect()` on COM calls or frame paths.
13. `DeviceLost` and `FormatChanged` are control flow, not failures.
14. Consult Microsoft Learn before unfamiliar Windows APIs.
15. Test on real hardware: capture, audio, device loss, long sessions.

## 11. Environment (verified)

| Item | Value |
|---|---|
| OS | Windows 11 Pro 26300 x64 |
| CPU | i5-14400F (no iGPU, no Quick Sync) |
| GPU | RTX 5070 12 GB, driver 596.49 — NVENC H.264/HEVC/AV1 |
| Rust | 1.100.1 MSVC; nightly + Miri; rust-analyzer |
| Build | VS 2022 Build Tools 17.14.46, MSVC 14.44.35207, SDK 10.0.26100 |
| Media | ffmpeg/ffprobe 9.1 (dev only) |

Known (from the 2026-12-11 debugging journal, not re-measured): ffmpeg `h264_nvenc` wants NVENC API
13.1 while driver 596.49 provides 13.0, so use libx264 for ffmpeg-based gate tests. The app path uses
Media Foundation MFTs and is unaffected.

## 12. Where knowledge lives

- `docs/ai/skill-activation-map.md` — skill IDs and pairings.
- `docs/ai/mcp-activation-map.md` — which source answers which question.
- `docs/ai/skills-and-plugins.md` — installed plugins/skills, rejected candidates.
- `docs/ai/pre-development-audit.md` — audit of skills, references, agents, activation, vault.
- `docs/ai/PROJECT-STATE.md` — current state, next actions.
- `vault/` — decisions, ADRs, research, measurements, debugging journal.
- `.opencode/skills/` — `windows-native-media`, `realtime-media-pipeline`.
- `.opencode/plugins/skill-preflight.js` — per-turn skill reminder.
- `.opencode/agents/` — the five specialists.
- `.opencode/commands/` — `/begin-task`, `/resume-task`.

Keep this file short. Put detail in skills, agents, and the vault.
