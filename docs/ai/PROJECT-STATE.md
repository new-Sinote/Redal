# PROJECT-STATE

Keep this file short and current. Update at milestones, before a handoff, and before a session
end — not after every edit. Exact paths, commands, versions, and error text only.

## Current objective

Stand up a fully equipped AI development environment for the Redal Windows media clipper
(OpenCode agents, skills, plugins, MCP, knowledge base). Not the clipper itself.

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

Configuration only. No clipper source code has been written.

## Files changed

- `AGENTS.md`, `opencode.json`
- `.opencode/agents/{researcher,windows-media,rust-systems,performance,reviewer}.md`
- `.opencode/commands/{begin-task,resume-task}.md`
- `docs/ai/{skill-activation-map,mcp-activation-map,skills-and-plugins,PROJECT-STATE,pre-development-audit}.md`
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

### Probe crate (throwaway, not in this repo)

`cargo nextest run` 3 passed; `cargo clippy -D warnings` clean; `cargo deny check` ok;
`cargo machete` clean; `cargo +nightly miri test` 3 passed; ffprobe gate passed on a 3 s
1080p60 H.264 + AAC clip. The repo itself has no `Cargo.toml` yet, so none of these run here.

ffmpeg `h264_nvenc` fails on driver 596.49 (wants NVENC API 13.1, has 13.0); use libx264 for gate tests.

## Errors and debugging history

- HEVC MFT GUID was wrong (`H564`); fixed to `HEVC`; hardware encoder count 2 -> 3.
- OpenCode issue 62787: `subagent` model param must not be set; no model routing.
- OpenCode issues 16148/58481: subagent hangs and parallel tool-call stalls; one subagent per turn.

## Unresolved questions

- `muxide` codec support unverified.
- Per-process audio loopback minimum build unverified.
- Invented `C-*` guideline citations remain in 6 Rust skills (advice is sound; IDs are not).
- Four Rust-skill description pairs overlap; a workspace prompt loads 5 skills at once.

## Next actions

1. Start the capture spike per `vault/00-Project/Roadmap.md` (create `Cargo.toml`, then the WGC frame-pool probe).
2. Run `graphify update .` immediately after `cargo new`; confirm symbol coverage before relying on it.
3. GitHub MCP is authenticated (GitHub CLI token); refresh the token file after rotation.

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
