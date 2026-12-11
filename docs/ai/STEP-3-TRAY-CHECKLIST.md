# Tray menu manual check (Step 3)

Nothing in this list has been clicked by a human. Every line is **Unverified** until it is run.
Start from a normal desktop session, nothing else recording.

## Setup

```powershell
cd C:\RustyMedal
target\release\probe.exe record --monitor --clip-seconds 30 --folder C:\RustyMedal\bench\results\step3\clips-tray
```

A tray icon (the generic Windows application icon) appears, and the console prints:

```text
hotkey    : Ctrl+Alt+C
budget    : clip 30 s, ring 46 MB / 1920 packets / 31 s, save floor 512 MiB
folder    : C:\RustyMedal\bench\results\step3\clips-tray
```

Leave it recording for at least 40 s before the first click, otherwise the clip is short.

## 1. Tray icon present

| Step | Expected |
|---|---|
| Look at the notification area | One extra generic application icon. Hovering shows "Redal". |

## 2. Save clip now

| Step | Expected |
|---|---|
| Right-click the icon → **Save clip now** | A balloon: "Saved Redal-<timestamp>.mp4 (30.x s)". A new `.mp4` appears in `clips-tray` within ~0.5 s. |

## 3. Save twice quickly

| Step | Expected |
|---|---|
| Click **Save clip now**, then immediately again | Second click within the save window shows "A clip is still being saved"; no second file, no crash. After both finish, `clips-tray` has exactly the files you expect (no `.tmp`). |

## 4. Open clips folder

| Step | Expected |
|---|---|
| Right-click → **Open clips folder** | Explorer opens `clips-tray` and shows the saved clips. |

## 5. Start with Windows toggle

| Step | Expected |
|---|---|
| Right-click → check **Start with Windows** shows the current state | Menu item is checked if the Run key exists. |
| Click **Start with Windows** once | Item becomes checked; `reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v Redal` shows `"...\probe.exe" record`. |
| Sign out and back in (or run the Run-key command by hand) | Recorder starts by itself. |
| Click **Start with Windows** again | Item unchecked; the `Redal` value is gone from the Run key. |

## 6. Quit

| Step | Expected |
|---|---|
| Right-click → **Quit** | Tray icon disappears, console prints the final `[Ns] ring ...` line and the `time ms` breakdown, the process ends, and the console prompt returns with exit code 0. No `probe.exe` left in Task Manager; the D3D11 device is released (Task Manager GPU memory for the process drops to zero). |

## 7. After Quit

| Step | Expected |
|---|---|
| Start `probe.exe record --seconds 5` | It starts normally (the single-instance mutex was released). |

Record what actually happened per line; anything that differs is a bug report, not a preference.
