# RustyMedal

A lightweight, Windows-native game clipper written in Rust.

RustyMedal keeps a rolling buffer of recent gameplay — already captured, already encoded — and saves
the last few seconds to an MP4 when you press a hotkey. No cloud, no account, no overlay injected
into your game, and no background upload. It runs on the encoder hardware you already have.

**Status: pre-development.** The development environment is set up and audited; no recorder code
exists yet. This README describes what is being built and the rules it will be built by.

---

## Why another clipper

Every clipper on Windows encodes with the same GPU hardware, so the difference between a good one
and a heavy one is not a clever trick — it is architecture and discipline:

- Frames stay on the GPU from capture to encoder. No copies to system memory on the hot path.
- The buffer holds encoded packets, so saving a clip is a copy plus muxing, never a re-encode.
- The process does nothing when no game is running: no polling loops, no idle timers.
- Memory is bounded by design (bitrate × buffer length + a documented overhead), not by hope.

The headline goal is **1%-low FPS delta versus other clippers**, measured with PresentMon rather
than asserted. Reliability ranks directly behind it: a clip that fails to save costs more than any
frame rate gained.

## How it works

```
 Game / desktop
      │
      ▼
 Window Graphics Capture  ──fallback──▶  DXGI Desktop Duplication
      │   (GPU texture, BGRA8)
      ▼
 D3D11 VideoProcessorBlt  →  NV12 texture        (same device, no CPU copy)
      │
      ▼
 Media Foundation hardware encoder (NVENC / AMF / Quick Sync via MFT)
      │   (encoded packets, 100 ns QPC timestamps)
      ▼
 GOP-aligned ring buffer  →  bounded by bytes + packets + duration
      │
      ▼  hotkey
 MP4 muxer (in-process, stream copy)  →  clip on disk
```

Audio is captured with WASAPI loopback (and optionally a microphone track), encoded to AAC, and
mixed onto the same QPC timeline as the video, so the two never drift.

The end state is two processes: an always-on recorder that costs almost nothing while idle, and a
UI that starts only when you open it. The first implementation is a single process, split only once
the recording path is proven.

## What it will not do

- **No injection, no hooks, no overlay DLL in another process.** Captures are external, through
  Windows Graphics Capture or Desktop Duplication. This is an anti-cheat safety rule, not a
  preference.
- **No screen reading or OCR for automatic clips.** Only official game feeds (CS2/Dota 2 game state
  integration, League of Legends live client data).
- **No FFmpeg at runtime.** FFmpeg and ffprobe are development and verification tools only.
- **No cloud requirement.** Clips are files on your disk.

## Requirements (planned)

| | |
|---|---|
| OS | Windows 10 1809+ / Windows 11 |
| GPU | A hardware H.264 encoder (NVIDIA NVENC, AMD AMF, or Intel Quick Sync) |
| Hardware encoder is chosen by enumeration at runtime | Never hardcoded to a vendor |

Only tested on one machine so far (Windows 11, RTX 5070, no integrated GPU). Everything else is
**untested**, and will be labeled that way rather than claimed.

## Roadmap

1. **Feasibility probes** — enumerate Media Foundation hardware encoders, capture one monitor,
   verify a candidate MP4 muxer.
2. **Capture-to-MP4 spike** — 1080p60 capture, GPU conversion, hardware encode, playable file, plus
   the benchmark harness.
3. **Ring buffer, hotkey, save** — GOP-aligned bounded buffer, tray icon, start with Windows.
4. **Audio** — system loopback, per-process game audio, microphone, one clock.
5. **Game detection and recovery** — idle when nothing runs; survive resolution changes and device
   loss.
6. **Performance gate** — no clipper vs this vs other clippers, CPU-limited and GPU-bound scenes,
   before any other feature is added.
7. **Service + UI split**, library and lossless keyframe trimming.
8. **Automatic clips** from official game feeds.

## Compatibility

RustyMedal can write clips into a folder that Medal imports from, so an existing library keeps
working. RustyMedal is an independent project: it is not affiliated with, endorsed by, or built from
Medal's code, and it does not use Medal's name, logo, or artwork for its own identity.

## Evidence, not adjectives

Every performance or compatibility claim in this project carries a label:

- **Verified** — measured on real hardware here, or read in official documentation.
- **Reported** — a third party's own claim, not reproduced.
- **Unverified** — plausible, untested.

Claims without a label are not facts. Numbers from other projects' blog posts are not benchmarks.

## License

Intended to be permissively licensed (MIT OR Apache-2.0 is the planned default — not yet finalized).
Dependencies are restricted to permissive licenses; GPL components and FFmpeg-as-a-runtime-dependency
are excluded by policy.

## Building

Nothing to build yet. Setup and measurement results will be documented here as the recorder takes
shape.
