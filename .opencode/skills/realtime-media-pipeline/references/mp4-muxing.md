# MP4 muxing without FFmpeg

## Recommendation first

Do not hand-roll the container until a vetted muxer has been evaluated and measured:

1. **`muxide`** (pure Rust, no C dependency) — check its current codec support before relying on
   it; historically H.264-focused. If it fits, it removes an entire class of bugs.
2. **Media Foundation `MFCreateMPEG4MediaSink`** — ships with Windows, accepts H.264 (and HEVC
   where the OS supports it), writes a valid MP4, and integrates with the MFT pipeline. It is a
   sink, so you push samples through `IMFMediaSink`/`IMFStreamSink`; good choice if you already
   have `IMFSample`s. It does **not** support "write from a captured packet list" as naturally as
   a pure-Rust muxer.
3. Hand-rolled muxer — only if 1 and 2 fail your criteria, and then with the validation in
   `verification.md` on every output.

The rest of this file is the specification you need either to evaluate a muxer or to write one.

## File layout

```text
ftyp
moov
  mvhd
  trak(video)
    tkhd
    mdia(mdhd, hdlr 'vide', minf(vmhd, dinf(dref), stbl(stsd avc1/hvc1/av01, stts, stss, stsc, stsz, stco)))
  trak(audio)
    tkhd
    mdia(mdhd, hdlr 'soun', minf(smhd, dinf(dref), stbl(stsd mp4a, stts, stsc, stsz, stco)))
mdat
```

Put `moov` **before** `mdat` (fast-start). Because the clip is already fully buffered in RAM,
sizes are known: serialize `moov` to a `Vec<u8>`, then write `ftyp`, `moov`, and `mdat` with the
correct `stco` offsets computed from the final `moov` length.

## Brand and headers

| Box | Values |
| --- | --- |
| `ftyp` | major `isom`, minor `0x200`, compatible `isom iso2 avc1 mp41` (add `hvc1`/`av01` as needed) |

Two tracks, one movie. `mvhd.timescale` = 1000, `mvhd.duration` = longest track duration in ms.
Each track has its own timescale (video 90000, audio 48000).

## Sample tables, one sample per chunk

The simplest correct mapping: **one chunk per sample**.

- `stsc`: one entry `(first_chunk=1, samples_per_chunk=1, sample_description_index=1)`
- `stsz`: `sample_size=0`, `sample_count=N`, then N sizes
- `stco`: N offsets (use `co64` above 4 GiB)
- `stts`: RLE of `(count, delta)`
- `stss`: 1-based indices of sync samples (omit only if *every* sample is a sync sample)
- `ctts`: only with B-frames (omit when disabled)

Sample data in `mdat` must be in **decode order** (DTS order), which equals PTS order when
B-frames are disabled.

## `avc1` sample entry

```text
size, 'avc1'
reserved[6] = 0
data_reference_index = 1
pre_defined[2], reserved[2], pre_defined[12]
width, height                       (u16)
horizresolution = 0x00480000        (72 dpi)
vertresolution  = 0x00480000
reserved = 0
frame_count = 1
compressorname[32]                  (first byte = length, rest zero)
depth = 0x0018
pre_defined = 0xFFFF
  avcC box
```

`avcC`:

```text
configurationVersion = 1
AVCProfileIndication, profile_compatibility, AVCLevelIndication   (from SPS bytes 1..3)
0xFF                     (reserved 6 bits + lengthSizeMinusOne = 3 → 4-byte lengths)
0xE1                     (reserved 3 bits + numOfSPS = 1)
u16 sps_len, sps bytes
u8 numOfPPS
u16 pps_len, pps bytes
[optional High-profile extension headers]
```

`hvc1` uses the same outer entry with an `hvcC` box (VPS/SPS/PPS arrays, profile/level fields
copied from the parameter sets). `av01` uses `av1C` with the sequence-header OBUs.

Get these bytes from `MF_MT_MPEG_SEQUENCE_HEADER` on the encoder output type when present;
otherwise parse the first SPS/PPS out of the bitstream.

## `mp4a` sample entry and `esds`

```text
size, 'mp4a'
reserved[6], data_reference_index=1
reserved[8]
channelcount (u16), samplesize=16, pre_defined, reserved
samplerate << 16 (16.16 fixed)
  esds (full box, version 0)
    ES_Descriptor(tag 0x03): ES_ID, flags
      DecoderConfigDescriptor(0x04): objectTypeIndication 0x40,
        streamType 0x15, bufferSizeDB, maxBitrate, avgBitrate
        DecoderSpecificInfo(0x05): AudioSpecificConfig
      SLConfigDescriptor(0x06): 0x02
```

`AudioSpecificConfig` for AAC-LC 48 kHz stereo is `0x11 0x90`. Media Foundation's AAC encoder
exposes the config in `MF_MT_USER_DATA`; verify it matches rather than hardcoding.

## Edit list for AAC priming

AAC encoders emit priming samples before the first real sample. To play the clip in sync:

- `elst` on the audio track: `media_time = priming_samples`, `segment_duration = track_duration - priming`
- Video track needs no edit list (or a zero-offset one).

If you skip this, audio is consistently ~21 ms late — small, but it is the difference between
"feels right" and "feels off" on impact sounds.

## mdat writing

- Write samples back-to-back in decode order; record each offset relative to the file start.
- `stco` offsets are absolute in the file, so compute `mdat_data_start = ftyp_len + moov_len + 8`
  (box header) and add per-sample relative offsets.
- Keep the whole file in a `BufWriter`; clips are small enough that a single write is fine, but
  avoid per-sample `write_all` syscalls.

## Trimming by stream copy

- Start at a keyframe; drop preceding samples.
- End at a sample boundary; a partial final sample is not allowed.
- Rebase PTS/DTS to zero (see `timestamps-sync.md`).
- Do not renumber `stss` incorrectly: after dropping samples, sync indices are recomputed from
  the trimmed list, 1-based.
- Optionally keep the leading extra frames (up to one GOP) and hide them with an edit list;
  most clippers accept the extra second, and it is far less error-prone.

## Error cases that produce "the file won't play"

| Mistake | Symptom |
| --- | --- |
| `stco` offsets computed before `moov` size known | moov-at-end assumption violated → no playback |
| `stss` lists PTS indices, not 1-based decode indices | seeks land on garbage |
| `stsz` sizes exclude AVCC length prefixes | macroblock corruption |
| Annex-B data in `mdat` with an `avcC` | plays in VLC, fails in browsers/Windows |
| Missing `hvcC` arrays | HEVC decoders refuse the track |
| Audio `samplerate` not 16.16 fixed | wrong pitch |
| No `elst` with AAC priming | constant A/V offset |
| `duration` in `mvhd` in track timescale | wrong UI duration |

## Verification is part of the muxer

A muxer without automated `ffprobe` assertions is a bug generator. Every save path must run the
checks in `verification.md` in debug builds, and in CI for the golden clips. Treat a failure as
a failed save, not a warning.
