# Component specs: Redal (provisional — see tokens.json _about)

Basis: recon Components table (S01–S17 states as documented). Values are token **roles**; pixel sizes are the snapped template scale since no screenshots were measured. Step 4 of replica-design (build primitives + screenshot check) is **deferred to replica-build**: there is no web route to host, and no reference screenshots to compare against yet. What is spec'd here is what gets built first there.

Token consumption (native egui build): each color role maps to egui `Style::visuals` (panel_fill = bg, window_fill/extreme_bg = surface/bg variants, strong_text = text, weak_text = text-muted, selection bg = accent with on-accent text, error = danger, warn = warning); spacing uses the 4px base scale as layout constants; type uses Segoe UI sizes from tokens. Focus ring = 2px accent outline (egui focus visuals), never color-alone for state: recording/paused/error always pair color with text/icon.

```
Preview pane
  variants  on, off (Enable Preview), resting (covered/minimized)
  sizes     fills available width; aspect from source
  states    live, still-frame (CFR repeat), off (blank + label), rest, error (capture stopped -> message)
  tokens    bg bg, border border, text-muted for off/rest label
  a11y      keyboard: not focusable (display only); meaning is never color-alone (status text beside it)
  used on   S01-S04, S07
```

```
Source row (+ visible remove, entrepreneur fix 2)
  variants  display, window, application-audio, webcam
  sizes     row height md (list)
  states    default, hover, active-video (accent left mark + "active" text), disabled (settings open), error (source lost -> warning text)
  tokens    bg surface, text text, remove button ghost -> danger on hover
  a11y      real button semantics; remove is a focusable button with label, not right-click-only; long names ellipsis + full tooltip
  used on   S05, S06
```

```
Add-source menu ("+")
  variants  four kinds (Display, Window, Application Audio, Video Capture Device)
  states    default, disabled kinds with reason text (e.g. app-audio needs Win10 2004+), picker open
  tokens    bg surface, text text, border border
  a11y      menu keyboard navigable (arrows + Enter/Esc); disabled items announced with reason
  used on   S05
```

```
Source right-click menu
  variants  Capture Cursor (toggle), Stretch 16:9 (toggle), Select Region…, Remove
  states    toggle on/off; Stretch disabled-with-note when region active; Remove absent for video source
  tokens    bg surface, text text, checkmark accent
  a11y      same menu keyboard pattern; toggles expose checked state
  used on   S06
```

```
Region rectangle overlay
  variants  none, dragging, set
  states    set; invalid (source shrank) -> recording stops with message, overlay shows warning state
  tokens    border accent 2px, fill accent at low alpha, text on-accent size label
  a11y      keyboard alternative: numeric X/Y/W/H fields in source options (rect kept in sync)
  used on   S07
```

```
Webcam PiP overlay
  variants  default placement, moved, resized (corner handle)
  states    live (incl. while recording), camera-lost -> placeholder + message, first-frame-safe (fix 1: present from frame 1)
  tokens    border border, bg surface when lost
  a11y      keyboard alternative: position/size fields in source options; drag is never the only way
  used on   S01, S07-adjacent
```

```
Audio channel strip (Desktop / Mic / Application)
  variants  with/without app channel; push-to-talk-gated mic
  states    active, silent, muted (icon + text), PTT-waiting (grey meter + "hold to talk" text), device-lost (silence + note), limiter-engaged (warning text, not color alone)
  tokens    meter track border, meter fill success -> warning when limiter engages, muted icon text-muted
  a11y      mute is a real toggle button with aria-pressed equivalent; volume readout is text (dB), slider handle-drag only + double-click reset
  used on   S08
```

```
Volume slider
  variants  horizontal, 100% centre mark, +12 dB max
  states    default, hover, dragging (only handle drags), at-maximum
  tokens    track border-input, handle surface/text, centre tick text-muted
  a11y      keyboard arrows adjust; value always shown as text; double-click = reset action discoverable via tooltip
  used on   S08
```

```
Control buttons (Record / Pause / Replay / Save Replay / Settings / Exit)
  variants  primary (Record when idle), secondary, ghost (Settings/Exit), danger never for stop
  sizes     md full-width dock buttons
  states    default, hover, focus-visible (2px accent ring), disabled (busy: preparing/saving), loading (preparing/saving label kept visible)
  tokens    primary bg accent text on-accent; secondary bg surface text text border border; radius md
  a11y      real buttons; label always present (icon + text); disabled reason via tooltip; global hotkey equivalents listed in tooltip (S13)
  used on   S01-S03, S14 (tray equivalents)
```

```
Button (generic, for dialogs and library)
  variants  primary, secondary, ghost, danger (delete)
  sizes     sm 32px, md 40px
  states    default, hover, active, focus-visible, disabled, loading (label retained)
  tokens    as Control buttons; danger bg danger text on-accent(dark bg #191b1f)
  a11y      real <button> equivalent in egui; visible focus ring; loading keeps label
  used on   S09-S13 dialogs, S16, F16 library (rename/delete/export)
```

```
Status bar
  variants  idle, preparing, recording (red dot + elapsed timer, mono font), paused, error/warning message, update-available link
  states    message precedence: error > preparing > recording > update link; long paths truncated, full text in tooltip
  tokens    bg bg, text text, timer font mono, recording dot danger + "REC" text (never color alone)
  a11y      live region equivalent: messages also announced via notification when enabled; timer is text, not animation-only
  used on   S01, S02, S16
```

```
Settings dialog (5 pages) + Hotkey field
  variants  pages General/Output/Audio/Video/Hotkeys; hotkey field primary + optional second ("+" / "×")
  states    default, capture-waiting (accent border + "press keys, Esc cancels"), conflict (combo taken notice), save-failed (status-bar message, dialog stays), invalid path (inline error, OK blocked only for that field)
  tokens    bg surface, border-input for fields (3:1 pairs verified), focus accent
  a11y      every field labelled; tab order follows reading order; Esc in a hotkey field cancels only the field; OK/Cancel are real buttons, Enter=OK only outside capture-waiting
  used on   S09-S13
```

```
Folder picker / save dialogs (OS-native)
  variants  output-path pick, settings-export save
  states    owned-by-main-window (stays in front), unwritable folder -> inline/status error
  tokens    OS chrome (not tokenized); our fields around it use border-input/text
  a11y      native dialog accessibility; path also typable/pasteable as text (documented paste behavior)
  used on   S10, S15
```

```
Tray icon + menu
  variants  idle (grey), recording (colour), replay-only (half-transparent)
  states    menu items mirror Controls states; start actions refused while Settings open (message, not silent)
  tokens    icon states are shape+alpha+label in menu (never color alone)
  a11y      menu is keyboard accessible; state also spoken by status-bar text when window is open
  used on   S04, S14
```

```
Flash notice (hotkey confirmation)
  variants  started/stopped recording/replay text
  states    shown 2 s, click-through, excluded from capture; replaces itself on repeat
  tokens    bg surface, text text, leading dot danger for recording-started / accent otherwise + text label
  a11y      transient: same information is in status bar + optional notification (not the only channel)
  used on   S17
```

```
Desktop notification (opt-in toast)
  variants  saved recording / replay / screenshot
  states    on/off setting; failure to register -> silent fallback to status bar only
  tokens    OS toast chrome; title text our own words (brand voice)
  a11y      OS notification semantics; content duplicates status-bar message
  used on   S09 setting; F01/F02/F10 outcomes
```

```
Update dialog
  variants  available (Web / Download-or-Update-now / Don't remind me), up-to-date, check-failed
  states    update-now disabled while recording/buffer runs with reason text; download progress (bar + label); verify-failed -> error, no install
  tokens    bg surface, primary accent, danger only for verify/install errors
  a11y      real buttons, focus starts on primary action, Esc = Don't remind me for this run
  used on   S16
```

```
Library clip row (Redal addition, F16)
  variants  with thumbnail, thumbnail-pending (skeleton block), corrupt (warning icon + text)
  states    default, hover (rename/delete actions appear but stay keyboard-reachable), selected, deleting-confirm (two-step)
  tokens    bg surface, text text, danger for delete confirm, radius md
  a11y      rename/delete are real buttons with labels; duration/size as text columns (tabular numbers mono)
  used on   F16 screens (new in replica-build beyond recon S-list)
```
