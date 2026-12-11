"""Measure A/V offset in a Step 4 test clip.

The source plays a white flash frame-exactly with a 100 ms 440 Hz beep every 10 s.
In the recorded clip we find flash frames (mean luma spikes) and beep onsets
(energy crossings in decoded WAV) and compare their times.

Usage: python bench/analyze-flash.py <clip.mp4>
Requires ffmpeg/ffprobe on PATH. Stdlib only.
"""
import array
import subprocess
import sys
import wave


def flash_times(clip):
    # Downscaled grayscale raw frames; frame index / fps = presentation time.
    fps = 60
    proc = subprocess.run(
        [
            "ffmpeg", "-v", "error", "-i", clip,
            "-map", "0:v", "-vf", "scale=64:36,format=gray",
            "-f", "rawvideo", "-",
        ],
        capture_output=True,
        check=True,
    )
    frame_size = 64 * 36
    raw = proc.stdout
    means = []
    for start in range(0, len(raw) - frame_size + 1, frame_size):
        frame = raw[start:start + frame_size]
        means.append(sum(frame) / frame_size)
    baseline = sorted(means)[len(means) // 2]
    # The flash fills only the player window (~25 % of the captured desktop), so the
    # whole-frame mean rises by roughly a quarter of the white step, not all of it.
    # Threshold halfway between the median frame and the brightest percentile adapts
    # to how much of the screen the player happens to cover.
    p99 = sorted(means)[int(len(means) * 0.99)]
    threshold = baseline + max(8.0, 0.4 * (p99 - baseline))
    flashes = []
    in_flash = False
    for index, mean in enumerate(means):
        if mean > threshold and not in_flash:
            flashes.append(index / fps)
            in_flash = True
        elif mean <= threshold:
            in_flash = False
    return flashes


def beep_onsets(clip):
    wav_path = "target/_flash-analysis.wav"
    subprocess.run(
        [
            "ffmpeg", "-y", "-v", "error", "-i", clip,
            "-map", "0:a", "-ac", "1", "-ar", "48000", wav_path,
        ],
        check=True,
    )
    with wave.open(wav_path, "rb") as handle:
        rate = handle.getframerate()
        frames = handle.getnframes()
        data = array.array("h")
        data.frombytes(handle.readframes(frames))
    # 5 ms RMS windows; onset = first window above threshold after 1 s of quiet.
    window = rate // 200
    onsets = []
    quiet_windows = 0
    sounding = False
    for start in range(0, len(data) - window, window):
        rms = sum(v * v for v in data[start:start + window]) / window
        level = rms ** 0.5
        if level < 200:
            quiet_windows += 1
            sounding = False
        elif level > 700 and not sounding and quiet_windows >= 20:
            onsets.append(start / rate)
            sounding = True
            quiet_windows = 0
    return onsets


def main():
    clip = sys.argv[1]
    flashes = flash_times(clip)
    onsets = beep_onsets(clip)
    print(f"flashes (s): {[round(t, 3) for t in flashes]}")
    print(f"beeps   (s): {[round(t, 3) for t in onsets]}")
    pairs = []
    for flash in flashes:
        candidates = [beep for beep in onsets if abs(beep - flash) <= 0.5]
        if candidates:
            pairs.append((flash, min(candidates, key=lambda beep: abs(beep - flash))))
        else:
            print(f"event: flash={flash:.3f} beep=MISSING")
    for flash, beep in pairs:
        print(f"event: flash={flash:.3f} beep={beep:.3f} offset={beep - flash:+.3f} s")
    if len(pairs) >= 2:
        drift = (pairs[-1][1] - pairs[-1][0]) - (pairs[0][1] - pairs[0][0])
        print(f"drift first->last: {drift * 1000:+.1f} ms over {pairs[-1][0] - pairs[0][0]:.1f} s")


if __name__ == "__main__":
    main()
