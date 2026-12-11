# RustyMedal

**A lightweight, Windows-native game clipper written in Rust.**

RustyMedal keeps a rolling buffer of recent gameplay in memory and saves the last few seconds to an MP4 when you press a hotkey. It is built around one idea: the GPU's hardware encoder does the heavy lifting, so everything else should stay out of the way.

> **Status: pre-development.** The development environment is set up and audited, but no recorder code exists yet. This document describes what is being built and the rules it is being built by. Nothing below should be read as a shipped feature.

---

## Contents

- [Goals](#goals)
- [How it works](#how-it-works)
- [Design rules](#design-rules)
- [What RustyMedal will not do](#what-rustymedal-will-not-do)
- [Anti-cheat and compatibility](#anti-cheat-and-compatibility)
- [Requirements](#requirements)
- [Roadmap](#roadmap)
- [Medal compatibility](#medal-compatibility)
- [How claims are labeled](#how-claims-are-labeled)
- [Contributing](#contributing)
- [License](#license)
- [Building](#building)

---

## Goals

In priority order:

1. **Low performance impact.** The headline metric is the **1%-low FPS difference** against other clippers, measured with PresentMon rather than asserted. Idle footprint (RAM, CPU wakeups) and save latency are tracked alongside it.
2. **Reliability.** A clip that fails to save costs more than any frame rate gained.
3. **Compatibility.** Work with the games and hardware people actually use, and say clearly where it does not.
4. **Convenience.** Hotkey saving first, then a local library, lossless trimming, and optional automatic clips from official game feeds.

Every Windows clipper encodes with the same GPU hardware. The difference between a good one and a heavy one is architecture and discipline, not a clever trick, and that is what this project tries to get right.

## How it works

```
 Game / desktop
      |
      v
 Windows Graphics Capture  --fallback-->  DXGI Desktop Duplication
      |   (GPU texture, BGRA8)
      v
 D3D11 video processor  ->  NV12 texture        (same device, no CPU copy)
      |
      v
 Media Foundation hardware encoder (NVENC / AMF / Quick Sync via MFT)
      |   (encoded packets, QPC-based timestamps)
      v
 GOP-aligned ring buffer  ->  bounded by bytes, packets and duration
      |
      v  hotkey
 MP4 muxer (in-process, stream copy)  ->  clip on disk
```

- **Video** stays on the GPU from capture to encoder. There are no copies to system memory on the hot path.
- **The buffer holds encoded packets**, so saving a clip is a copy plus muxing, never a re-encode. Clips always start on a keyframe.
- **Audio** is captured with WASAPI loopback (with per-process game audio where the Windows build supports it, and an optional microphone track), encoded to AAC, and placed on the same QPC timeline as the video so the two do not drift.
- **Architecture:** the end state is two processes, a small always-on recorder and a separate UI that only runs when opened. The first implementation is a single process, split only once the recording path is proven.

## Design rules

- **Idle means idle.** No polling loops or idle timers when no game is running.
- **Memory is bounded by design:** bitrate x buffer length, plus a documented overhead, tracked in long-session tests.
- **Hardware encoding first.** The encoder is chosen by enumeration at runtime and never hardcoded to a vendor. Any software fallback is capped, clearly warned about, and never the default.
- **Saves stay off the hot path.** Muxing runs on a low-priority thread, and a save is refused rather than risking a crash if memory is low.
- **One clock.** Video and every audio source share a single QPC timeline.
- **Recover, don't crash.** Resolution changes, device loss and driver resets rebuild capture, and the user is told when the buffer was emptied.
- **Measure, don't assume.** Performance targets are set after a baseline exists, not before.

## What RustyMedal will not do

- **No injection, hooks or overlay DLLs** in other processes. Capture is external, through Windows Graphics Capture or Desktop Duplication. This is a safety rule, not a preference.
- **No kernel driver.**
- **No screen reading or OCR** for automatic clips. Automatic clips use only official, documented game feeds, and only for games that provide one.
- **No FFmpeg at runtime.** FFmpeg and ffprobe are development and verification tools only.
- **No cloud requirement.** Clips are files on your disk. There is no account, telemetry or background upload.

## Anti-cheat and compatibility

RustyMedal is designed to be as safe as an external capture tool can be: it uses documented Windows APIs, injects nothing, reads no game memory, and installs no driver.

That is a design intention, **not a compatibility guarantee**. It has not been tested against any anti-cheat system. Anti-cheat software may restrict or block third-party tools in ways that cannot be predicted from the outside, and some games may produce black frames or block capture entirely. Compatibility results will be published per game as they are tested, including failures.

If you use RustyMedal with an anti-cheat-protected game, you do so at your own risk until that game is listed as tested.

## Requirements

| | |
|---|---|
| **OS** | Windows 11 (tested). Windows 10 1903 or later is the planned minimum and is currently **untested**. |
| **GPU** | A hardware H.264 encoder: NVIDIA NVENC, AMD AMF or Intel Quick Sync, exposed through the Windows Media Foundation stack. |
| **Tested on** | One machine so far: Windows 11, NVIDIA RTX 5070, no integrated GPU. |

AMD and Intel encoders, hybrid-GPU laptops, HDR content and Windows 10 are all **untested**. They will be labeled that way until someone verifies them. Testers on other hardware are welcome once a prototype exists.

## Roadmap

Each step ends with a gate: the next step does not begin until the previous one meets its exit criteria.

| # | Step | Gate |
|---|---|---|
| 0 | **Repository setup** | Version control, workspace skeleton and license policy in place. |
| 1 | **Feasibility probes** | Hardware encoder enumerated, monitor captured, candidate MP4 muxer verified. |
| 2 | **Capture-to-MP4 spike** | 1080p60 capture, GPU conversion, hardware encode, playable file, plus the benchmark harness. |
| 3 | **Ring buffer, hotkey, save** | Clips always start on a keyframe; memory stays within its bound over a long session. |
| 4 | **Audio** | System, game and microphone audio stay in sync across long sessions and resolution changes. |
| 5 | **Game detection and recovery** | Idle when nothing runs; survives resolution changes and device loss. |
| 6 | **Performance gate** | No clipper vs. RustyMedal vs. other clippers, CPU-limited and GPU-bound scenes. No other feature is added until this is reviewed. |
| 7 | **Service/UI split, library and trimming** | Closing the UI frees its memory and leaves the recorder unaffected. |
| 8 | **Medal handoff** | Folder-based import tested and documented. |
| 9 | **Automatic clips** | Official game feeds for supported games, with no added idle cost. |
| 10 | **Release** | Public builds with published benchmark method and results. |

Releases will initially be unsigned, so Windows SmartScreen will show a warning. This will be documented clearly.

## Medal compatibility

RustyMedal is an independent project. It is not affiliated with, endorsed by, or built from the code of Medal, and it does not use Medal's name, logo or artwork.

The planned integration is the supported one: RustyMedal writes clips into a folder that Medal can import from, so an existing Medal library keeps working. Imported clips may lose Medal-specific metadata such as game tagging. Direct upload through unofficial interfaces is not part of the initial scope and, if ever added, would be optional and off by default.

## How claims are labeled

Every performance or compatibility claim in this project carries one of three labels:

- **Verified:** measured on real hardware by this project, or read in official documentation.
- **Reported:** a third party's own claim, not reproduced here.
- **Unverified:** plausible, but untested.

A claim without a label is not a fact. Numbers from other projects' blog posts are not benchmarks. Benchmark methods, raw results and the hardware they were run on will be published alongside any performance claim.

## Contributing

The project is at the very start, so the most useful contributions right now are:

- Hardware testers with AMD or Intel GPUs, or Windows 10 machines, once a prototype exists.
- Review of the design rules and the benchmark protocol.
- Reports of capture problems with specific games.

Contribution guidelines will be added once there is code to contribute to.

## License

Intended to be permissively licensed (MIT OR Apache-2.0 is the planned default; not yet finalized). Dependencies are restricted to permissive licenses. GPL components and FFmpeg as a runtime dependency are excluded by policy.

## Building

There is nothing to build yet. Build instructions and measurement results will be documented here as the recorder takes shape.
