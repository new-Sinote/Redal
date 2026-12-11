# PROJECT-STATE

Keep this file short and current. Update at milestones, before a handoff, and before a session
end — not after every edit. Exact paths, commands, versions, and error text only.

## Current objective

Build the Redal Windows media clipper in gated steps. Steps 0 and 1 are complete. Step 2 is
**blocked at its first gate**: the NVIDIA Media Foundation encoder MFT refuses every D3D11 input
surface on this machine, so zero-copy through Media Foundation is unavailable. Evidence and options:
`docs/ai/STEP-2-GATE-REPORT.md`. Awaiting a decision on the encoder provider before continuing.

## Active constraints

- Windows 11 26300 x64; RTX 5070; driver 596.49; i5-14400F (no iGPU).
- FFmpeg is dev-only; never a runtime dependency.
- No code injection into games.
- Ponytail style must never remove error handling, security, concurrency guards, or tests.
- No model routing: specialists inherit the session model.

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

Step 0 and Step 1 complete. One workspace crate, `crates/probe`, with six commands:
`encoders` (MF hardware MFT enumeration), `encode` (async hardware H.264 of synthetic NV12),
`mux` (muxide MP4), `capture` (WGC window or `--monitor`), `zero-copy` (capture → GPU NV12 →
MFT), `d3d-input` (which D3D11 surface the MFT accepts).

Step 2 built `gpu.rs` (shared D3D11 device, video-processor BGRA→NV12 with 4 rotating outputs) and
`encoder.rs` (`GpuEncoder`: DXGI device manager, offered-type input, DXGI surface buffers, async
pump). Both are **Verified working up to `ProcessInput`**. `capture.rs` now takes a caller-owned
device, so capture and encode share one device.

**Gate result (Verified):** `ProcessInput` returns `0xC00D6D76` (`MF_E_UNSUPPORTED_D3D_TYPE`) for
every D3D11 surface tried — video-processor NV12, raw `D3D11_BIND_DECODER` NV12, and the WGC pool's
own BGRA with `ARGB32` — and for all three hardware MFTs (H.264, HEVC, AV1). The MFT reports
`MF_SA_D3D11_AWARE = TRUE` and accepts both `MFT_MESSAGE_SET_D3D_MANAGER` and `SetInputType`.
The Step 1 system-memory path is unchanged (180 frames → 180 packets, 52,898 B).

No recording service or UI yet. No MP4 recording path yet (blocked by the gate).

## Files changed

- `AGENTS.md`, `opencode.json`
- `.opencode/agents/{researcher,windows-media,rust-systems,performance,reviewer}.md`
- `.opencode/commands/{begin-task,resume-task}.md`
- `docs/ai/{skill-activation-map,mcp-activation-map,skills-and-plugins,PROJECT-STATE,pre-development-audit}.md`
- `docs/ai/{STEP-1-GATE-REPORT,STEP-2-GATE-REPORT,SUPERPROMPT}.md`
- `crates/probe/src/{main,capture,gpu,encoder,mf}.rs`, `crates/probe/Cargo.toml`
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
| Step 2 / `d3d-input` | MFT `MF_SA_D3D11_AWARE=TRUE`, manager + `SetInputType` accepted, **`ProcessInput` = `0xC00D6D76` for every D3D11 surface and all three MFTs** |
| Step 2 / regression | system-memory `encode` unchanged: 180 frames → 180 packets, 52,898 B |

Encoder throughput was not measured: the synthetic frame generator dominates the 6 s run.

ffmpeg `h264_nvenc` fails on driver 596.49 (wants NVENC API 13.1, has 13.0); use libx264 for gate tests.

## Errors and debugging history

- **Step 2 gate:** NVIDIA MF encoder MFTs return `MF_E_UNSUPPORTED_D3D_TYPE` (`0xC00D6D76`) from
  `ProcessInput` on every D3D11 texture. Ruled out by measurement: surface bind flags (7 combos),
  misc flags (shared / keyed-mutex), offered vs hand-built media type, device-manager message order,
  `ResetDevice` argument (`ID3D11Device` vs `IDXGIDevice`), buffer current length, codec
  (H.264/HEVC/AV1), input format (NV12 / ARGB32). NV12 + `RENDER_TARGET|DECODER` cannot even be
  created (`E_INVALIDARG`). Details: `docs/ai/STEP-2-GATE-REPORT.md`.
- `#[allow(unsafe_op_in_unsafe_fn)]` module-wide in `capture.rs`, `gpu.rs`, `encoder.rs`: those files
  are entirely Win32/COM boundary code. Stated rationale, not a suppression of logic errors.
- `cargo` is not on this shell's `PATH`; prefix with `$env:USERPROFILE\.cargo\bin`.
- PowerShell 5.1 has no `utf8NoBOM` encoding name; use `New-Object Text.UTF8Encoding($false)`.
- HEVC MFT GUID was wrong (`H564`); fixed to `HEVC`; hardware encoder count 2 -> 3.
- OpenCode issue 62787: `subagent` model param must not be set; no model routing.
- OpenCode issues 16148/58481: subagent hangs and parallel tool-call stalls; one subagent per turn.

## Unresolved questions

- **Encoder provider:** the MF MFT cannot read D3D11 surfaces here. Options: (A) native NVENC SDK,
  (B) D3D9/DXVA2 device manager for the MF MFT, (C) CPU readback (forbidden), (D) software encode
  (rejected). Recommendation A. Needs explicit approval — it changes the §9 architecture.
- Default codec: H.264 or AV1 (this GPU encodes H.264/HEVC/AV1).
- Whether the MF MFT stays behind the encoder trait as a fallback for other machines.
- 60 fps capture cap measured 54.1 fps; hypothesis = quantisation of the 16.67 ms `MinUpdateInterval`
  to 3 × 6.10 ms on the 164 Hz monitor. Not re-measured against a known animated source.
- PresentMon is **not installed**, so the §6 no-clipper baseline cannot run.
- muxide with `default-features = false` resolves ~10 crates (serde, serde_json, thiserror, …);
  acceptable for the spike, revisit at Step 3.
- Whether the project license stays `MIT OR Apache-2.0` (provisional, README wording).
- Per-process audio loopback minimum build unverified.
- Invented `C-*` guideline citations remain in 6 Rust skills (advice is sound; IDs are not).
- Four Rust-skill description pairs overlap; a workspace prompt loads 5 skills at once.

## Next actions

1. Await the encoder-provider decision, implement it behind the existing encoder path, and re-run
   the same acceptance probe. That is the new Step 2 gate.
2. Then: 1080p60 → muxide MP4, §6 baselines, PresentMon (needs approval to fetch), pacing
   re-measurement, static-scene policy test, licences.
3. Run `graphify update .` after the pipeline module lands; confirm symbol coverage.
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
