# Step 3.5 gate report — encoder compliance, ring leases/generations, release profile

**Status: DONE, awaiting Step 4 approval.** Step 4 was not started.
Commits: Step 0 licence consistency `3844df3`; Step 3.5 `233082c` (this report follows).

## What changed

| Area | Change |
|---|---|
| Licensing (Step 0) | GPL-2.0: `LICENSE` (verbatim from WatchDog), `NOTICE`, workspace `license = "GPL-2.0-only"`, `deny.toml` allows GPL-2.0, README rewritten to a port-with-fixes (no independence/permissive claims), vault ADR-0003 |
| Encoder policy | Explicit H.264 Main profile (77) on the output type; `ICodecAPI` set before `SetOutputType`: low-latency on, CBR rate control, B-picture count 0. Read-backs recorded in `GpuEncoder.compliance` and printed by the recorder |
| SPS/PPS | `emit_sample` prepends the sequence header to any IDR lacking an SPS (guarded; inactive on this MFT — see below) |
| Ring | Generation stamps on every packet (ring stamps at push); `bump_generation()` drops the old stream; snapshots are leases registered in a byte-accounting registry, released by both save sites on all exit paths |
| Release profile | `lto="thin"`, `codegen-units=1`, `panic="abort"`, `strip="symbols"` |
| Heartbeat | Ring log line now reports generation and leased bytes/active leases |

## Evidence (Verified, 2026-12-11, release build, RTX 5070, driver 596.49)

`probe zero-copy 10` (primary monitor, 1080p60 shape):

```text
compliance: low_latency=Some(true) rate_control=Some(0) (0=CBR) b_pictures=None profile=Some(77) seq_header=0B
packets   : 574  keyframes 10  max GOP 60 frames
ring final: 574 packets  9.57 s  5 MB  generation 1
clip      : target/probe-zero.mp4  574 packets  9.567 s  keyframe-first=true
```

| Claim | Evidence |
|---|---|
| Profile Main honoured | ffprobe: `profile=Main level=42` |
| Zero B-frames | ffprobe pict-types: 10 I, 564 P, **0 B** |
| SPS/PPS repeated per IDR | Annex-B extraction + NAL scan: 10 SPS, 10 PPS, every IDR preceded by SPS/PPS |
| Clean decode | `ffmpeg -v error -f null -` exit 0; first packet `K__` |
| Low-latency honoured | Read-back `true` **only** when set as VT_UI4 before `SetOutputType`; VT_BOOL, and setting after the type, both read back `false` (measured, two probe runs) |
| B-picture property | `None` — the NVIDIA MFT does not support `CODECAPI_AVEncMPVDefaultBPictureCount` read-back; behaviour (0 B-frames) verified in the bitstream instead |
| Sequence header blob | `MF_MT_MPEG_SEQUENCE_HEADER` not exposed by this MFT (0 B); SPS/PPS are repeated inline by the MFT itself (NAL scan above), so the prepend guard is dormant insurance, not active code |
| System-memory path regression | `probe encode`: 180 frames → 180 packets, 52,898 B (unchanged from Step 1) |
| Ring leases/generations | 2 new unit tests (lease registry accounting + release; generation bump/stamp) + fuzz invariants extended; 12/12 nextest pass |

## Gates

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo nextest run --workspace` | 12/12 pass |
| `cargo deny check` | advisories/bans/licenses/sources ok |
| `cargo machete .` | clean |

## Not run / not verified

- No 30-minute session and no 50-save burst for Step 3.5 (the recorder path is unchanged apart
  from logging; `zero-copy` exercised encode → ring → lease → save end to end once).
- Elevated-window hotkey and tray clicks remain UNVERIFIED (unchanged from Step 3).
- Encoder compliance on HEVC/AV1 and non-NVIDIA MFTs: **Unverified** (properties are applied
  best-effort; only H.264/NVIDIA verified).
- `bump_generation` has no production caller yet (Step 5 device-loss path); tests only.

## Decisions needed before Step 4 (recommendations in Master Plan §9)

1. GOP stays 1 s (recommended) vs 2 s.
2. Buffer default stays 30 s (recommended) vs 120 s parity.
3. Audio muxer fork: muxide single mixed track for Phase 4 + own multi-track writer as its
   own gate (recommended) vs MF MPEG-4 sink spike first.
