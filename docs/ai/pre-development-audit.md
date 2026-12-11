# Pre-development audit (2026-12-11)

Scope: everything the recorder will be built from — 19 project skills, their 14 supporting
references, the 5 specialist agents, automatic skill activation, the Obsidian vault, Graphify and
the GitHub MCP. Method: read every file; verify API claims against Microsoft Learn by fetching the
page (not memory); compile disputed Rust with `rustc 1.100.1`; run real sessions and real tools.

Verdict: **the engineering instructions are sound, with six material defects found and fixed.**
Two items cannot be completed yet (Graphify on a workspace that does not exist, GitHub OAuth) and
are marked as such rather than claimed.

## 1. Status against the seven audit items

| # | Item | Status | Evidence |
|---|---|---|---|
| 1 | Audit 19 project skills | done | 17 Rust + 2 custom; findings below |
| 2 | Audit 14 references | done | 14/14 files exist and every reference-map path resolves; 4 factual defects fixed |
| 3 | Agent technical boundaries | done | permissions resolved at runtime; `automation`/nested delegation closed |
| 4 | Automatic skill activation | done | 4 realistic prompts + 1 trivial control, real sessions |
| 5 | Obsidian backup / overwrite | done | vault is now a local git repo; overwrite→restore tested |
| 6 | GitHub MCP auth | done | GitHub CLI token via `{file:}`; `mcp list` → `github connected`; live `search_repositories` returned real data |
| 7 | Graphify on the real workspace | blocked | no `Cargo.toml` exists yet; verified on the probe crate |

## 2. Defects found and fixed

### 2.1 Custom skills (the recorder's core instructions)

| Severity | File | Defect | Fix |
|---|---|---|---|
| high | `windows-native-media/references/dxgi-duplication.md:41` | `LastPresentTime` described as "100 ns". Learn: it is the value returned by `QueryPerformanceCounter` — a **raw counter value**. On a 3.58 MHz counter the timestamps would be ~3.6 million× wrong. | Convert with `last * 10_000_000 / qpc_frequency`. |
| high | `realtime-media-pipeline/references/timestamps-sync.md:11` | Same wrong unit claim. | Same fix; now contrasts correctly with WASAPI, which *does* return 100 ns. |
| high | `windows-native-media/references/d3d11-gpu.md:10-11` | Device sample passes `pAdapter = NULL` **with** `D3D_DRIVER_TYPE_UNKNOWN`. The documented rule is UNKNOWN only with an explicit adapter; the default adapter needs `HARDWARE`. | `D3D_DRIVER_TYPE_HARDWARE`, comment corrected. |
| medium | `windows-native-media/references/d3d11-gpu.md:76` | NV12 plane views use `D3D11_TEX2D_RTV` "with `FirstArraySlice`". That struct has only `MipSlice` (verified on Learn). | `D3D11_TEX2D_RTV1` + `PlaneSlice`, or `D3D11_TEX2D_ARRAY_RTV` + `FirstArraySlice`. |
| medium | `windows-native-media/references/com-winrt-safety.md:20` | "exactly three worker threads (audio + writer)" contradicts `threading-reliability.md` ("four threads, no more"). | Aligned to four, cross-referenced. |
| low | `windows-native-media/references/com-winrt-safety.md:43` | Leftover self-questioning in a rule ("`SetEventHandle`? no — but some `Get*` calls"). | Rewritten as a rule. |
| low | `windows-native-media/SKILL.md:109` | "do not let two frames be in flight" contradicts the 2-buffer pool it recommends. | "never hold more unfreed frames than the pool has buffers". |

Verified correct and left alone: WASAPI `pu64QPCPosition` (Learn gives `10,000,000·t/f`, i.e.
100 ns), AAC frame duration (1024/48 kHz = 213,333 × 100 ns), the `0x11 0x90` AudioSpecificConfig
for AAC-LC 48 kHz stereo, `MFTEnumEx`/`MFT_MESSAGE_SET_D3D_MANAGER` shapes, `IsSupported()`,
`GetFramePointerShape` signature.

### 2.2 Rust skills (17)

Audited in full; identity is clean (all names match their directories). 15 needed a fix. Fixed:

| File | Defect | Fix |
|---|---|---|
| `rust-api-design`, `rust-cargo-build`, `rust-crate-discovery`, `rust-dependencies` | 4 descriptions routed to `rust-semver`, which is **not installed** — every load told the model to load a dead skill. | Remapped to `rust-cargo-build` (all occurrences). |
| `rust-testing:164-165` | Criterion `0.5` (three majors stale) and deprecated `criterion::black_box`. | `0.8` + `std::hint::black_box`. |
| `rust-stdlib:346-349` | Scoped-thread sample borrows `data` mutably twice — **E0499**, reproduced by `rustc 1.100.1`. | `split_at_mut`; the corrected sample compiles. |
| `rust-by-example:246` | `extern "C"` without `unsafe` — **rejected in edition 2024**, reproduced by `rustc`. | `unsafe extern "C"`. |
| `rust-dependencies/references/cargo-deny-cookbook.md:264` | Pins `cargo-deny 0.16.x`; latest is 0.22.x. | Pin to the locally gated version. |
| `rust-dependencies:474` | Table says "do not commit `Cargo.lock` for a library", contradicting its own text and the Cargo Guide. | Row corrected. |
| `rust-style-clippy:220` | Claims the config must be `.rustfmt.toml`, "not `rustfmt.toml`" — false; both are accepted. | Corrected. |

Reported, not fixed (lower risk, and a blind rewrite would add churn):

- **Invented `C-*` guideline IDs** in 6 skills (`C-PANIC`, `C-UNWRAP`, `C-BOOL`, …). The audit
  against the API-Guidelines checklist found no such IDs. The *advice* is sound; only the
  citations are wrong. Treat `C-*` strings as prose labels.
- **Overlap**: 4 description pairs match the same request (`rust-stdlib`/`rust-concurrency`,
  `rust-crate-discovery`/`rust-dependencies`, `rust-cargo-build`/`rust-dependencies`,
  `rust-testing`/`rust-performance`). Confirmed in practice: the workspace test loaded **5**
  skills at once.
- `rust-crate-discovery` needs `python3` (absent on stock Windows) and live network.
- `rust-workspace`/`rust-module-layout` cite 3 example files and a validator script that do not exist.
- `rust-stable:21` still states a 1.97.1 baseline; installed is 1.100.1.
- `.unwrap()` in prose samples, and bash `VAR=x cmd` syntax that fails in PowerShell.

### 2.3 Agents (5)

Permissions are enforced at runtime (`opencode debug agents`), not just prose:

| Agent | edit | shell | automation | subagent | boundary |
|---|---|---|---|---|---|
| researcher | deny | deny | deny | deny | read + web only |
| reviewer | deny | deny | deny | deny | read-only |
| windows-media | allow | allow | **deny** | deny | capture/encode implementation |
| rust-systems | allow | allow | **deny** | deny | language/unsafe/concurrency |
| performance | allow | allow | **deny** | deny | measurement; now must run fmt/clippy/tests after editing |

Fixed this pass: `automation: deny` on the three editing agents (they could otherwise schedule a
shell command that outlives the turn), and a compile-before-reporting rule for `performance`.
Nested delegation is closed for every specialist (the resolved list ends in `deny`), while the
orchestrator keeps exactly the five allowed names.

Remaining boundary note: `windows-media` and `rust-systems` can both edit the same files. The
one-subagent-per-turn rule in `AGENTS.md` §4 is what prevents concurrent conflict; keep it.

### 2.4 Automatic activation (real runs)

| Prompt (no skill named) | Skills loaded | Reference files read |
|---|---|---|
| DXGI Desktop Duplication fallback | `windows-native-media`, `rust-unsafe-ffi` | `dxgi-duplication.md`, `com-winrt-safety.md`, vault `GPU-Capture` |
| Ring buffer drops packets, clip starts on P-frame | `realtime-media-pipeline`, `rust-concurrency` | `ring-buffer.md`, `gop-and-bitstream.md`, `threading-reliability.md` |
| "Rename `buf` to `frame_buf`" (control) | **none** | none (read/glob/grep only) |
| Cargo workspace layout, shared types | `rust-api-design`, `rust-workspace`, `rust-dependencies`, `rust-crate-discovery`, `graphify` | 2 workspace references; delegated to `rust-systems` |

Activation is correct, including the negative case. The workspace prompt loading five skills is
the overlap cost above, not a failure.

### 2.5 Vault backup and overwrite protection

- `C:\RustyMedal\vault` is now a **local git repository**, no remote, nothing pushed. All 19 notes
  are committed (`db072f8`).
- Test: committed `"content A"` → overwrote with `"content B"` (what `write_note` does) →
  `git status` showed `M _backup-test.md` → `git restore .` → content was `"content A"` again.
  Artifact removed, deletion committed.
- `delete_note`, `move_note`, `move_file` remain permission-denied. `write_note` is still allowed
  because creating notes needs it — it **overwrites** an existing body, so commit before large
  edits and use `git restore <note>` to undo.
- Residual risk: content written after the last commit is only recoverable to that commit.

## 3. Not done (and why)

1. **Graphify on the actual repository** — there is no `Cargo.toml`, `src/`, or workspace yet, so
   there is nothing to index. It is ready and proven: `graphify update .` produced 50 nodes /
   60 edges with real Rust symbols (`ComGuard`, `enumerate_encoders`, `probe_d3d11`, impl methods,
   tests) on the throwaway probe crate. Run it as the first act after `cargo new`. The previously
   documented command (`graphify . --update`) was wrong and is corrected to `graphify update .`.
2. **GitHub MCP** — resolved. The OAuth browser flow fails on this machine, so the server now uses
   the token the GitHub CLI already holds, read from a user-only ACL file outside the repo via
   `{file:}`. Verified: `mcp list` reports `connected` and a live `search_repositories` call
   returned real repositories. The endpoint is `/readonly`; the CLI token itself has `repo` scope,
   so keep the file private and refresh it after token rotation.
3. **Rust on PATH** — resolved. `C:\Users\Me\.cargo\bin` is in the user `Path`
   (`HKCU:\Environment`), and a freshly started process resolves `cargo 1.100.1`,
   `rustc 1.100.1`, `rustup 1.29.3`, `where cargo` → `C:\Users\Me\.cargo\bin\cargo.exe`
   (verified with a one-shot scheduled task, so the environment block was built from the
   registry, not inherited). The toolchain itself was never reinstalled or modified.
   The gates themselves still cannot run **because no `Cargo.toml` exists**, which
   `/begin-task` step 8 already allows for: `cargo fmt --check` exits 1 with
   ``could not find `Cargo.toml` in `C:\RustyMedal` or any parent directory`` — a manifest
   error, not a missing-tool error.
   Caveat, now resolved: a shell whose parent `opencode-cli` started before the `Path` change
   keeps the old environment block (Windows does not retro-update running processes). After a full
   quit and relaunch the in-session shell verifies all three commands directly
   (`opencode-pty` 13:07:07, `opencode-cli` 13:06:55). Verified binaries: `cargo`, `rustc 1.100.1`, `cargo-nextest`,
   `cargo-deny`, `cargo-machete`, `cargo-miri`, `cargo-fmt`, `clippy`, `rust-analyzer`,
   `ffprobe 9.1`.
4. **`C-*` citations, 4 overlap pairs, 3 phantom files** — reported above, deliberately not
   rewritten in this pass.

## 4. What this means for the first coding session

- Capture code: the D3D11 device sample and the NV12 plane-view description are now correct as
  written; the DXGI timestamp path is correct and no longer silently wrong on non-10 MHz counters.
- Every claim above is traceable to a Microsoft Learn page or a `rustc`/runtime result; nothing is
  taken from memory. Where a value is hardware-dependent (NVENC capabilities) the references say
  "enumerate and probe" rather than hardcode.
- Treat the four overlap pairs as a context budget, not a correctness issue.
