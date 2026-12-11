# GOP alignment and bitstream handling

## Terminology

| Term | Meaning here |
| --- | --- |
| IDR | Instantaneous Decoder Refresh — a keyframe that resets the decoder |
| I-frame | Intra-coded frame; in H.264/HEVC not every I-frame is an IDR |
| GOP | Group of pictures from one keyframe to the next |
| PTS | Presentation time |
| DTS | Decode time (differs from PTS when B-frames exist) |

A clip may only start on an **IDR** (a sync sample). An I-frame that is not an IDR still
references earlier pictures and will show artifacts as the first frame.

## Forcing a keyframe

Two mechanisms, both worth having:

1. **Encoder-level:** `ICodecAPI::SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32))`
   before feeding the next frame. The MFT emits an IDR on that frame. Query
   `IsSupported` first; most hardware H.264/HEVC MFTs support it.
2. **GOP-size bound:** `CODECAPI_AVEncMPVGOPSize = fps` (1 s) or `2*fps`. Then the worst-case
   wait for a keyframe is one second, and the ring buffer can always satisfy a clip request.

Recommended: GOP = 1–2 s **and** force-on-demand. A 10 s GOP makes clips up to 10 s "in the past"
unavailable, which users perceive as a bug.

## Identifying keyframes

Prefer metadata, in this order:

1. `MFSampleExtension_CleanPoint` on the output sample (set by MF encoders).
2. The MFT's own attribute / event (vendor-specific; log it once at startup).
3. NAL inspection of the packet:
   - H.264: NAL type 5 (IDR slice). Type 7 (SPS) / 8 (PPS) usually accompany it.
   - HEVC: NAL type 19/20 (IDR_W_RADL / IDR_N_LP); 16–18 are BLA/CRA — CRA is a random-access
     point but *not* an IDR; a clip starting at CRA is acceptable only if you also handle the
     leading pictures. Simplest: require 19/20.
   - AV1: OBU frame header `frame_type == KEY_FRAME` and `show_frame == 1`.

If metadata and parsing disagree, trust metadata for muxing (that's what the sample says) but
log the mismatch once — it usually means the packet format assumption is wrong.

## AVCC vs Annex-B

| Form | Structure | Used by |
| --- | --- | --- |
| Annex-B | `00 00 00 01` / `00 00 01` start codes before each NAL | elementary streams, x264 default, RTSP |
| AVCC (length-prefixed) | 4-byte big-endian length before each NAL | MP4 `avc1`, `hvc1`, MF output, Windows decoders |

- Media Foundation H.264/HEVC encoder output is **AVCC** with 4-byte lengths. Confirm by
  checking whether the first 4 bytes look like a plausible length and whether `00 00 00 01`
  appears at the start (it should not).
- MP4 requires AVCC plus the parameter sets in `avcC`/`hvcC` (out of band), not inline.
- If you receive Annex-B (some vendor MFTs, or a future AV1 path), convert once at ingest:
  split on start codes, replace with 4-byte lengths, and extract SPS/PPS/VPS into the config
  record.

Never mix: a muxer that writes AVCC lengths into `mdat` while the `avcC` claims Annex-B (or
vice versa) produces a file that plays in one player and not another.

## Parameter sets

- H.264: SPS (type 7) + PPS (type 8). Multiple SPS/PPS are allowed; store all.
- HEVC: VPS (32) + SPS (33) + PPS (34).
- AV1: sequence header OBU(s) in `av1C` `configOBUs`.
- Get them from the encoder's output media type where possible
  (`MF_MT_MPEG_SEQUENCE_HEADER` holds the AVCC `avcC` payload for H.264; `MF_MT_MPEG_SEQUENCE_HEADER`
  is reused for HEVC as `hvcC`). Verify by parsing the blob.
- If the sequence header is absent, capture the first SPS/PPS from the first packet and strip
  them from the sample data (MP4 keeps them out of band). Many hardware encoders emit them
  inline on the first frame only.

## Profile/level changes mid-stream

Resolution or profile changes (e.g. window resized → encoder re-created last) start a new
"epoch". A single MP4 track cannot change resolution. Options:

1. Close the clip / start a new GOP epoch and refuse to span it (simplest, correct).
2. Write a separate track or a new file per epoch.
3. Re-encode (out of scope for stream copy).

Record an `epoch` id with each packet; the clip selector must never cross epochs. This is a
real requirement for a clipper that survives alt-tab and resolution changes.

## Trim without re-encoding

- **Start:** snap to the previous IDR (see above). Discard everything before it. Optionally use
  an MP4 edit list to hide the extra frames, but with a 1–2 s GOP the overshoot is small; most
  clippers simply include it.
- **End:** cut at any packet boundary; add no partial sample. Set the last sample's duration to
  cover up to the requested end, or drop it if it starts after the end.
- **B-frames:** if enabled, cutting at PTS boundaries requires DTS-order handling and `ctts`.
  Disabling B-frames (`CODECAPI_AVEncMPVDefaultBPictureCount = 0`) removes this entire class of
  bug for a latency-sensitive recorder. Do it unless benchmarks show a real quality loss.

## Verification

- [ ] First packet of every saved clip has `keyframe == true` (assert in code, not just tests).
- [ ] `ffprobe -select_streams v -show_frames` reports the first frame as `key_frame=1`.
- [ ] GOP size observed ≤ configured maximum across a 10-minute run.
- [ ] Force-keyframe request is honored within N frames (log the latency).
- [ ] No epoch crossings in any saved clip.
