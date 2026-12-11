# Audio: PCM to AAC and into the clip

## Canonical format

48 kHz, 32-bit float, stereo, interleaved. Everything upstream converts to this once; everything
downstream assumes it. Any other format is a bug at a boundary.

## Encoding

Use Media Foundation's AAC encoder (`MFT_CATEGORY_AUDIO_ENCODER`, `MFAudioFormat_AAC`) for the
first implementation: it is hardware-agnostic, fast enough for stereo, and already on Windows.

- Input: `MFAudioFormat_Float`, 48 kHz, 2 channels (set `MF_MT_AUDIO_*` attributes).
- Output: `MFAudioFormat_AAC`, plus `MF_MT_AUDIO_AVG_BYTES_PER_SECOND` (e.g. 24_000 = 192 kbit/s)
  and `MF_MT_AAC_PAYLOAD_TYPE = 0` (raw AAC, no ADTS) for MP4.
- The encoder is a sync MFT in practice: feed samples, drain output with
  `MF_E_TRANSFORM_NEED_MORE_INPUT` as normal flow.
- `MF_MT_USER_DATA` on the output type contains the `AudioSpecificConfig` bytes for `esds`.
  Copy them; do not synthesize.

AAC-LC, 48 kHz, 192 kbit/s stereo is the safe default. 128 kbit/s is acceptable for voice-heavy
content; below that, game audio (music, explosions) sounds noticeably bad.

## Packet timing

- Each AAC frame is 1024 samples → 21.333 ms at 48 kHz → `213_333` in 100 ns units.
- Give each encoded packet the PTS of its first input sample, not the time it came out of the
  encoder.
- Track `samples_in`, `samples_out`, and the encoder delay; they must reconcile
  (`out == in - delay` at the end of a drain).

## Encoder delay (priming)

- AAC-LC encoders commonly introduce 1024 samples (sometimes 2048) of priming. The encoded
  stream therefore starts slightly after the wall clock.
- Two correct ways to handle it:
  1. MP4 edit list: `media_time = priming_samples` (see `mp4-muxing.md`).
  2. Trim the first packet(s) and shift PTS by `priming` (loses a little audio, simpler if your
     muxer has no edit-list support).
- Never compensate with a global millisecond fudge; it breaks at other sample rates.

## Mixing game + microphone

If both are recorded:

- Encode **two AAC tracks** and let the player mix, or mix to one track before encoding.
- Two tracks is better: the user can adjust voice/game balance after the fact, and Medal-style
  clips benefit from it. It also avoids clipping when the game is loud.
- If mixing, use a limiter (soft clip at ~-1 dBFS) and keep voice ~3–6 dB above game audio.
- Summing two full-scale sources clips; attenuation before the sum is mandatory.

For a first version: game audio only, single AAC track. Add mic as a second track when the
pipeline is stable.

## Gaps and discontinuities

- `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY`: the endpoint skipped a period. Compute the gap from
  `dev_pos` deltas and insert silence of exactly that length. Do not compress the timeline.
- `AUDCLNT_BUFFERFLAGS_SILENT`: the buffer contains silence; encode it normally so the timeline
  stays continuous.
- Device switch: flush the encoder, re-init capture at the new default endpoint, insert a gap,
  continue. The A/V relationship must not change.

## AAC vs the ring buffer

Two options:

| Option | Buffer size (5 min) | Notes |
| --- | --- | --- |
| Store encoded AAC packets | ~7 MB at 192 kbit/s | Preferred: symmetric with video, snapshot is cheap |
| Store raw PCM | ~115 MB (48k/2ch/f32) | Only if you need sample-accurate trimming |

Store encoded AAC. Trim at AAC packet boundaries; the worst-case cut error is one frame
(21 ms), which is inaudible at clip edges and far cheaper than re-encoding.

## Channel layouts

- Stereo: `WAVEFORMATEXTENSIBLE` with `KSAUDIO_SPEAKER_STEREO`.
- 5.1/7.1 from the game: downmix to stereo with the standard matrix
  (`L = L + 0.707*C + 0.707*Ls`, etc.) or encode 5.1 AAC (supported by most players, not by all
  sharing targets). For Medal-style clips, stereo is the correct default.
- Mono mic: duplicate to both channels, or encode mono AAC (`channelConfiguration=1`) and let it
  play centred.

## Verification

- [ ] Encode 10 s of a 1 kHz tone; decode with `ffmpeg -i clip.mp4 -f wav -` and confirm the tone
      frequency and duration survive.
- [ ] `ffprobe` reports `codec_name=aac`, `sample_rate=48000`, `channels=2`.
- [ ] Audio duration ≈ video duration ± one AAC frame.
- [ ] First audio packet PTS ≈ first video packet PTS (< 1 frame).
- [ ] No clicks at clip start/end (listen, and check for a DC step in the decoded waveform).
