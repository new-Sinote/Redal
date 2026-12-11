<p align="center">
  <img src="assets/logo-github-dark.png" width="100" alt="Redal logo">
</p>

<h1 align="center">Redal</h1>

<p align="center">
  <strong>Your clips. Your hardware. Less overhead.</strong><br>
  A lightweight, native Windows game clipper built with Rust and the GPU's hardware encoder.
</p>

<p align="center">
  <a href="#roadmap"><img src="https://img.shields.io/badge/status-in--development-orange?style=flat-square" alt="Status: in development"></a>
  <a href="#licensing"><img src="https://img.shields.io/badge/license-GPL--2.0-blue?style=flat-square" alt="License: GPL-2.0"></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/platform-Windows%2011%20tested-0078D6?style=flat-square" alt="Platform: Windows 11 tested"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/language-Rust-orange?style=flat-square" alt="Rust"></a>
  <a href="#privacy-and-security"><img src="https://img.shields.io/badge/telemetry-none-1ed760?style=flat-square" alt="No telemetry"></a>
</p>

<p align="center">
  <sub>Free to use · Open source · No telemetry · No cloud · Windows</sub>
</p>

> **Status: in development.** Steps 0–3 are implemented and measured (zero-copy GPU encode, GOP ring buffer, hotkey save, tray, single instance). Audio, game detection, library and UI are not built yet. Nothing below is a shipped feature unless it says so.

---

## What is Redal?

Redal is a lightweight Windows game clipper. Its media pipeline (capture → GPU convert → hardware encode → ring buffer → MP4) is an original Rust implementation on documented Windows APIs; its product logic (settings, game catalogue, detection, sessions, sharing) is ported from [WatchDog](https://github.com/thrtn70/WatchDog) (GPL-2.0) with fixes — see `NOTICE` and ADR-0003 in the vault. It keeps a rolling buffer of recent gameplay in memory, already captured and already encoded, and saves the last few seconds to an MP4 when you press a hotkey.

Every clipper on Windows encodes with the same GPU hardware. The difference between a good one and a heavy one is not a clever trick. It is architecture and discipline:

- Frames stay on the GPU from capture to encoder, with no copies to system memory on the hot path.
- The buffer holds encoded packets, so saving a clip is a copy plus muxing, never a re-encode.
- The process does nothing when no game is running: no polling loops, no idle timers.
- Memory is bounded by design, not by hope.

No injected overlay. No kernel driver. No account. No background upload. Just your gameplay on your disk.

## Highlights

- **Lightweight by design:** hardware encoding through the Windows Media Foundation stack, with no FFmpeg at runtime.
- **Instant saves:** clips are muxed from already-encoded packets and always start on a keyframe.
- **Idle means idle:** nothing runs when no game is running.
- **External capture only:** Windows Graphics Capture, with Desktop Duplication as a fallback. Nothing is injected into games.
- **Bounded memory:** bitrate times buffer length, plus a documented overhead, verified in long sessions.
- **Evidence over adjectives:** every performance or compatibility claim is labeled and measured, not asserted.
- **Open source:** GPL-2.0. A port of WatchDog's product logic (see `NOTICE`); dependencies stay permissive by preference.

## Planned features

| Feature | Description | Status |
| --- | --- | --- |
| Replay buffer | Rolling, GOP-aligned buffer of encoded packets | **Implemented (Step 3)** |
| Hotkey saving | Global hotkey saves the last N seconds to MP4 | **Implemented (Step 3)** |
| Hardware encoding | NVENC, AMF or Quick Sync via Media Foundation, chosen at runtime | **Implemented (Steps 1–2, NVIDIA verified)** |
| Multi-track audio | System, per-game and microphone audio on one clock | Planned |
| Game detection | Cheap and event-driven; idle when nothing runs | Planned |
| Recovery | Survives resolution changes, device loss and driver resets | Planned |
| System tray | Always-on recorder with a tiny footprint | **Implemented (Step 3)** |
| Local library | On-demand window for browsing and trimming clips | Planned |
| Lossless trim | Keyframe-based stream-copy cuts | Planned |
| Discord export | Size-fit export for sharing | Planned |
| Medal handoff | Save into a folder Medal imports from | Planned |
| Automatic clips | Official game feeds for supported games only | Planned |

## Performance

Redal is designed around a simple idea: a clipper should cost almost nothing while you play.

**Step 3 measured (Verified, 2026-12-11, release build, RTX 5070):** a 30-minute 1080p60 recording session cost **3.18 % of one CPU core** (it records unconditionally; event-gated idle is Step 5), 8.0 % GPU encoder, 131 MB working set steady, and saves took ~50 ms internal / ~104 ms wall for a 30 s clip. Full tables, method and raw logs are in `docs/ai/STEP-3-GATE-REPORT.md`. The PresentMon comparison against other clippers is Step 6 and has not been run yet.

The headline metric is the **1%-low FPS difference** against other clippers, measured with PresentMon. Idle RAM and CPU, save latency and long-session stability are tracked alongside it.

| Measurement | Redal | Medal | NVIDIA ShadowPlay |
| --- | --- | --- | --- |
| Average FPS delta | Not yet measured | Not yet measured | Not yet measured |
| 1%-low FPS delta | Not yet measured | Not yet measured | Not yet measured |
| Idle RAM / CPU | 3.18 % of one core while recording unconditionally (Step 3, Verified); event-gated idle not built yet | Not yet measured | Not yet measured |
| Save latency | ~104 ms wall mean for a 30 s clip (Step 3, Verified) | n/a | n/a |

Targets are set after a baseline exists, not before. Numbers from other projects' blog posts are not benchmarks, and they will not be quoted here as if they were.

## Installation

Redal has no releases yet. When it does, this section will cover downloading the installer from GitHub Releases, per-user installation, uninstalling, and verifying the installer's SHA-256 checksum.

### Windows SmartScreen

Early releases will be unsigned, because code-signing certificates cost money and this project is free. Windows SmartScreen will likely show an "unknown publisher" warning. This section will explain how to verify the installer before you run it.

## Requirements

| | |
| --- | --- |
| **OS** | Windows 11 (tested). Windows 10 1903 or later is the planned minimum and is currently **untested**. |
| **GPU** | A hardware H.264 encoder: NVIDIA NVENC, AMD AMF or Intel Quick Sync. |
| **Tested on** | One machine so far: Windows 11, NVIDIA RTX 5070, no integrated GPU. |

AMD and Intel encoders, hybrid-GPU laptops, HDR content and Windows 10 are all **untested** and will be labeled that way until someone verifies them. Testers on other hardware will be welcome once a prototype exists.

## How it works

Redal uses a native Rust pipeline built on documented Windows APIs.

```mermaid
flowchart TD
    A["Game / desktop"] --> B["Windows Graphics Capture"]
    A -. fallback .-> C["DXGI Desktop Duplication"]
    B --> D["GPU texture (BGRA8)"]
    C --> D
    D --> E["D3D11 video processor: BGRA to NV12 (same device, no CPU copy)"]
    E --> F["Media Foundation hardware encoder (NVENC / AMF / Quick Sync)"]
    F --> G["GOP-aligned ring buffer: bounded by bytes, packets and duration"]
    H["Audio: WASAPI loopback + optional microphone"] --> I["AAC encode, shared QPC timeline"]
    I --> G
    G -- hotkey --> J["In-process MP4 muxer (stream copy)"]
    J --> K["Clip on disk"]
```

The end state is two processes: a small always-on recorder that costs almost nothing while idle, and a separate UI that only runs when you open it. The first implementation is a single process, split only once the recording path is proven.

### Design rules

- **Idle means idle:** no polling loops or idle timers when no game is running.
- **Hardware encoding first:** the encoder is chosen by enumeration at runtime and never hardcoded to a vendor. Any software fallback is capped, clearly warned about and never the default.
- **Saves stay off the hot path:** muxing runs on a low-priority thread, and a save is refused rather than risking a crash if memory is low.
- **One clock:** video and every audio source share a single QPC timeline.
- **Recover, don't crash:** resolution changes, device loss and driver resets rebuild capture, and the user is told when the buffer was emptied.
- **Measure, don't assume:** performance targets come from a measured baseline.

## Privacy and security

- **No telemetry:** Redal will not add analytics or usage tracking.
- **No account, no cloud:** clips are files on your disk.
- **No injection:** nothing is injected into or hooked into other processes, and there is no overlay DLL.
- **No kernel driver.**
- **No game-memory access:** Redal does not read or write another process's memory.
- **No screen reading:** automatic clips use only official, documented game feeds, never OCR.
- **No FFmpeg at runtime:** FFmpeg and ffprobe are development and verification tools only.

### Anti-cheat and compatibility

Redal is designed to be as safe as an external capture tool can be: it uses documented Windows APIs, injects nothing, reads no game memory and installs no driver.

That is a design intention, **not a compatibility guarantee**. It has **not been tested against any anti-cheat system**. Anti-cheat software may restrict or block third-party tools in ways that cannot be predicted from the outside, and some games may produce black frames or block capture entirely. Compatibility results will be published per game as they are tested, including failures. If you use Redal with an anti-cheat-protected game, you do so at your own risk until that game is listed as tested.

## Medal compatibility

Redal is an independent project. It is not affiliated with, endorsed by, or built from the code of Medal, and it does not use Medal's name, logo or artwork.

The planned integration is the supported one: Redal writes clips into a folder that Medal can import from, so an existing Medal library keeps working. Imported clips may lose Medal-specific metadata such as game tagging. Direct upload through unofficial interfaces is not part of the initial scope and, if ever added, would be optional and off by default.

## Roadmap

Each step ends with a gate. The next step does not begin until the previous one meets its exit criteria.

| # | Step | Gate |
| --- | --- | --- |
| 0 | **Repository setup** | Version control, workspace skeleton and license policy in place. |
| 1 | **Feasibility probes** | Hardware encoder enumerated, monitor captured, candidate MP4 muxer verified. |
| 2 | **Capture-to-MP4 spike** | 1080p60 capture, GPU conversion, hardware encode, playable file, plus the benchmark harness. |
| 3 | **Ring buffer, hotkey, save** | Clips always start on a keyframe; memory stays within its bound over a long session. |
| 4 | **Audio** | System, game and microphone audio stay in sync across long sessions and resolution changes. |
| 5 | **Game detection and recovery** | Idle when nothing runs; survives resolution changes and device loss. |
| 6 | **Performance gate** | No clipper vs. Redal vs. other clippers, CPU-limited and GPU-bound scenes. No other feature is added until this is reviewed. |
| 7 | **Service/UI split, library and trimming** | Closing the UI frees its memory and leaves the recorder unaffected. |
| 8 | **Medal handoff** | Folder-based import tested and documented. |
| 9 | **Automatic clips** | Official game feeds for supported games, with no added idle cost. |
| 10 | **Release** | Public builds with published benchmark method and results. |

## Frequently asked questions

**Is Redal an official Medal product?**
No. It is independent and unaffiliated.

**Can I use it right now?**
Not as a product: there is nothing to download yet. Steps 0–3 exist in the repository (probe crate: record, save, encoders, zero-copy) and can be built from source; audio, game detection and the UI do not exist yet.

**Is it safe to use with VALORANT or other anti-cheat games?**
Unknown. It is designed to be external-only, but it has not been tested with any anti-cheat system. See [Anti-cheat and compatibility](#anti-cheat-and-compatibility).

**Will it upload to Medal while Medal is closed?**
Not in the initial scope. The planned integration is a folder that Medal imports from, which needs Medal to run at least briefly.

**Does it support AMD or Intel GPUs?**
That is the plan, through Media Foundation's vendor-neutral encoder path, but it is untested. Only an NVIDIA GPU has been available so far.

**Does it work on Windows 10?**
Planned (1903 or later), but untested.

**Will it work on macOS or Linux?**
No. Redal targets Windows.

**Does it collect my data?**
No telemetry or analytics will be added.

**Does it use FFmpeg?**
Not at runtime. FFmpeg is a development and verification tool only.

## How claims are labeled

Every performance or compatibility claim in this project carries one of three labels:

- **Verified:** measured on real hardware by this project, or read in official documentation.
- **Reported:** a third party's own claim, not reproduced here.
- **Unverified:** plausible, but untested.

A claim without a label is not a fact.

## Building from source

The probe crate builds with the stable Rust toolchain on `x86_64-pc-windows-msvc` (Visual Studio C++ Build Tools and the Windows SDK required):

```powershell
cargo build --release -p probe
cargo nextest run --workspace
.\target\release\probe.exe record --monitor   # Ctrl+Alt+C saves a clip
```

FFmpeg/ffprobe are development and verification tools only; they are never needed at runtime.

## Repository structure

Planned layout. This will change as the project grows, and crates are added only when a boundary has proven itself.

```
Redal/
├── apps/
│   └── redal/        # the recorder (single process at first)
├── crates/
│   ├── probe/             # feasibility probes
│   └── core/              # capture, encode, buffer, mux
├── bench/                 # benchmark scripts and raw results
├── docs/                  # design notes, decisions, test reports
├── LICENSE
├── CONTRIBUTING.md
└── README.md
```

## Contributing

The project is at the very start, so the most useful contributions right now are:

- Testers with AMD or Intel GPUs, or Windows 10 machines, once a prototype exists.
- Review of the design rules and the benchmark method.
- Reports of capture problems with specific games.

Contribution guidelines will be added once there is code to contribute to.

## Licensing

Redal is licensed under the **GNU General Public License v2** (see `LICENSE`). Redal's product logic is ported from [WatchDog](https://github.com/thrtn70/WatchDog) (GPL-2.0) with fixes; the media pipeline is an original Rust implementation. See `NOTICE` for attribution and ADR-0003 (in `vault/10-Architecture/ADRs/`) for the decision record. Dependencies stay permissive by preference (`cargo deny` enforces the list in `deny.toml`); FFmpeg as a runtime dependency remains excluded by policy.

---

**Built with Rust. Made for Windows. Measured, not marketed.**

[GitHub Repository](https://github.com/new-Sinote/Redal) · [Releases](https://github.com/new-Sinote/Redal/releases) · [Report an Issue](https://github.com/new-Sinote/Redal/issues)
