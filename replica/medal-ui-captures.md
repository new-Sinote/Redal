# Medal UI captures — native app pass + browser-pass corrections

Date: 2026-12-14. Prior catalog: vault 20-Research/medal-ui-references.md (53 pictures P01-P53, 13 replicators), built from alt text + page context without viewing images.
This pass was meant to (1) capture reference states from the locally installed Medal desktop app, view-only, and (2) visually verify the web catalog in a browser.

## Headline result

- Medal desktop app IS installed on this machine (evidence below), but this session has NO native GUI click/screenshot tooling and NO browser tooling, so NO new native captures and NO remote-image visual verifications could be obtained. Nothing was faked.
- What WAS done visually: the 4 pre-existing local Medal screenshots in replica/screens/ were opened with the image reader (which does render images for this model) and re-verified item by item. Those are parent/user captures from 2026-12-14, NOT new captures by this session.
- Tooling tried, named exactly: skill tool load of id browser -> permission denied. Code-mode search namespace browser -> 0 items. Code-mode search for desktop screenshot / computer use / click -> only tools.imgdiff (diffs two existing PNG files; cannot capture, click, or launch anything). Search for launch/shell -> tools.automation.create exists in the catalog, but this agent operates under a no-shell rule (developer instruction), so it was NOT used to launch Medal or take PowerShell screenshots. No tools.browser.* and no computer-use tools exist in this session catalog.

## 1. NATIVE APP PASS

### 1.1 Install verification (filesystem only, no launch)

Verified present via directory listing / glob (read-only):
- C:/Users/Me/AppData/Local/Medal/Medal.exe (top-level)
- C:/Users/Me/AppData/Local/Medal/current/Medal.exe (+ current/resources/app.asar.unpacked/... Electron app layout)
- C:/Users/Me/AppData/Local/Medal/recorder-2650.4361.1/ (recorder component folder: MedalEncoder.exe, MedalToast.exe, plugin DLLs, game DBs)
- C:/Users/Me/AppData/Local/Medal/packages/Medal-2650.738.1-production-full.nupkg (Velopack-style package, version 2650.738.1 in filename)
- Start-menu shortcut: C:/Users/Me/AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Medal.lnk
- Evidence it has run on this machine: C:/Users/Me/AppData/Local/Temp/Medal/Screenshots/DISPLAY1/MedalTVDISPLAY120261206144707534.jpg (Medal screenshot capture dated 2026-12-06 in filename)
- NOT found: C:/Program Files/Medal*, %LOCALAPPDATA%/Programs/Medal* (per-user install under Local/Medal instead)
- Process-running state: UNKNOWN — cannot be checked without a shell/task list, and no shell is permitted in this session. Login state: UNKNOWN for the same reason (app was never launched/viewed this pass). No login wall was encountered because the app could not be opened at all.

### 1.2 New native captures obtained: ZERO

Surfaces attempted and why each was not captured (all blocked by the same tool limit — no GUI driver, no screenshot tool, no launch capability):
- Library card hover state — not captured (no mouse control)
- Right-click context menu on a card — not captured; also note for the parent: even with a click tool, browser pixel actions cannot open native context menus, and no native right-click tool exists here either
- Multi-select in grid — not captured
- Clip detail metadata panel (new angle/state) — not captured beyond the pre-existing shots re-verified in 1.3
- Editor sub-panels (Text/Elements/VFX/Transitions/Audio/Subtitles/Record/Import) — none opened; only the default editor shell in the pre-existing shot (1.3)
- Every Settings page — none opened (no Settings view exists locally; pre-existing shots show only the gear icon)
- Home / Record page / top-bar game-detected state — none captured; top bar in pre-existing shots shows only the Waiting For Game state
- Empty-library / loading / error states — none reachable or attempted (view-only rule; emptying a library would be destructive and was not considered)
- Saved PNGs from this pass: NONE. Saving was impossible (no screenshot tool; Obsidian write is text-note-only; code-mode fetch cannot write binary files to disk). Parent: to get these, a session WITH computer-use tooling (or the parent manually) must drive the installed app.

### 1.3 Pre-existing native captures visually re-verified this pass (provenance: parent/user, 2026-12-14, in replica/screens/)

These four images were opened and LOOKED AT this pass. Layout descriptions below are from direct viewing; proportions are visual estimates at 2560x1440-class width unless noted.

Capture A — Library grid (medal-library-auto-clips.png, 2560x1440 per screens/README):
- Shell: far-left icon rail, then Library sidebar panel, then black page. Top bar: back/forward arrows, gamepad icon + Waiting For Game text, keyboard chips F8 Clip 3m and ALT F7 Long Recording on the left; MY 2026 RECAP purple pill, search icon, messages icon, bell with red badge (2), avatar, window controls on the right.
- Sidebar: Library heading; All (620, selected/highlighted row), Screenshots (11), Projects (1), Trash; COLLECTIONS label: Favorites, Posts, Games (13), People, Albums (+); IMPORT: Browse your PC; MORE: Liked, Saved, Clips You Are In, Sent by friends, Watch History. Footer: Back up now button, PC STORAGE label + gear, thin progress bar, caption 5.45 GB of 71 GB used.
- Page header: Filters label + small icon dropdowns left (game, location, device, hashtag, people, gear); right side: 620 items, sort icon, underline-style Search field.
- Grid: date group headers (Yesterday Valorant; Saturday Valorant; Thursday Valorant, Roblox) with 6 columns at this width. Card: wide panoramic thumbnail (visibly wider than 16:9, roughly 2.3-2.4:1), duration badge bottom-right inside thumb (black pill, m:ss), title row with small coloured event glyph + text (3K / 4K / Ace / Ace, Clutch / Untitled), meta line (On Device dot size dot relative time), footer hairline then Copy Link left + cloud-upload icon right — footer actions are visible on EVERY card, not hover-gated in this shot. Two ad cards (UC Advent Calendar) occupy column 6 of rows 1 and 3 with tiny Report Ad / Remove Ads labels. No card is hovered/selected/focused in this capture — hover and selected states remain unverified.

Capture B — Clip detail, Ace (medal-clip-detail-ace.png, 2557x1384 per README):
- Presentation: overlay over the dimmed library (sidebar still visible left, dimmed). Player left at roughly 62% of window width, 16:9, paused frame, no overlay controls visible.
- Under player: time ruler labels every 5s (0:00 to 0:54) with tick marks, filmstrip strip with white end caps and a lime playhead line near the start, then Open in Editor and Audio buttons (raised grey pills), then a centred hint line: Use left/right arrows to navigate between clips, Del to delete. Prev/next chevrons sit at player left/right edges at mid-height.
- Right inspector (about 20% of width, full height): empty dark ad rectangle at top with Report Ad / Remove Ads labels; Details | Comments tabs (Details active, underlined); bordered title box containing Ace; meta line December 13, 2026 | 0:54 | Auto Clip | star outline; PEOPLE label + person chips + Tag People pill; ALBUMS + Add or Remove pill; HASHTAGS + Add Hashtags pill; Quest card ($100 thumb, $300 2026 Clip That! Contest, Not started, close X); GAME row Valorant with chevron; SESSION row (December 12, 2026 at 11:47 PM, 2 people, 6 clips) with chevron; FILE LOCATION rows On Device and Link (12d), each with chevron; Watch this clip on your mobile app banner with close X; pinned footer: red Delete text left, cloud icon, lime Post split button right. Close X in a circle at the inspector top-right corner.

Capture C — Clip detail, 3K spike planted (medal-clip-detail-3k-spike-planted.png):
- Same overlay geometry as B. Differences worth noting: ruler labels every 2s (0:00 to 0:29) confirming the adaptive ruler step; title box shows 3K with pin/event glyph; SESSION row reads December 13, 2026 at 1:27 AM, 1 person, 7 clips; FILE LOCATION Link (13d). Inspector structure and footer are otherwise identical to B — confirms the inspector is a fixed template across clips.

Capture D — Editor, default shell (medal-editor-3k-timeline.png):
- Top bar replaces shell top bar: Medal mark + dropdown + editable project name (Project - 12/14/2026 2:06:22 AM) left; Landscape dropdown pill + camera/snapshot icon centred; All Tasks Completed chip (green check), Exit outline button, lime Render video button right; window controls far right.
- Left tool rail (about 3% of width): icon over label items top-to-bottom: Library, Text, Elements, VFX, Transitions, Audio, Record, Subtitles (red NEW badge on its icon), Import. No item appears selected/active in this shot; no sub-panel is open.
- Centre: 16:9-ish player (roughly 58% of window width) with a thin vertical line at its right edge (panel separator for a collapsed/right panel area — the right properties panel is NOT expanded in this capture).
- Bottom timeline panel (full width, roughly bottom 15% of the window): toolbar row with left cluster (split/scissors, trash, k, jump icons, loop toggle pill that appears active), centre stop square + play triangle + timecode 00:00.0 / 00:29.2, right cluster (undo, redo, audio, zoom out, zoom in icons). Below: per-second ruler 0:00-0:29, then ONE filmstrip track (small globe icon + 3K chip at left inside the track, repeated frames, small white playhead triangle at left edge), then a large empty dark area where additional tracks would go. No right properties panel, no sub-panel content visible.

Net effect on prior local claims: A-D confirm medal-breakdown.md S01/S03/S05/S09/S12 and medal-library-1to1.md measurements as far as they go; nothing in the four shots contradicts them. Hover, selected-card, context-menu, settings, empty/loading, and editor sub-panel states remain exactly as unverified as before.

## 2. Surfaces attempted but NOT captured, and why (summary)

| surface / state | status | reason |
|---|---|---|
| App launch itself | not attempted physically | No launch tool in session (no shell permitted; no GUI automation). Install verified on disk only |
| Login wall check | unknown | App never opened; cannot report signed-in vs login wall |
| Library hover / selected / focus | not captured | No mouse control; pre-existing shot A shows no hover/selection |
| Library right-click context menu | not captured | No right-click tooling (browser pixel tools could not do this either) |
| Multi-select (grid and timeline) | not captured | No input tooling |
| Editor sub-panels Text/Elements/VFX/Transitions/Audio/Subtitles/Record/Import | not captured | No input tooling; shot D shows rail labels only |
| Editor right properties panel | not captured | No input tooling; panel collapsed in shot D |
| Render settings dialog | not captured | No input tooling |
| Settings pages (all sections) | not captured | No input tooling |
| Home feed, Record page, game-detected top-bar state | not captured | No input tooling |
| Empty library / no-results / loading / error states | not captured | No input tooling; emptying a real library would also violate view-only |
| Browser visual verification of P01-P53 | not captured | Browser skill load denied; zero browser tools in catalog; read tool treats URLs as local paths; webfetch rejects image content types. Remote images cannot be downloaded to a readable file with the tools here (code-mode fetch is text/JSON only, Obsidian write is note-text only) |

## 3. Browser-pass corrections to the prior P-catalog

No browser pass was possible, so NO prior identification could be visually confirmed or corrected. For the record, the specific items the parent asked about remain in their prior state (inferred, NOT verified, NOT retracted — the prior catalog already labeled them inferred):

| item | old claim | status after this pass | confidence |
|---|---|---|---|
| P25-P37 Settings-image mapping (13 Freshdesk images in article order) | Mapped to Clip Settings/Quality/Audio/Video Overlays/Screen Recording/Custom Game x2/Auto Clipping x2/Cloud and Storage/PC Storage/Storage Limit/Other by surrounding-text context | UNCONFIRMED — mapping stands as inference only. Two Custom Game and two Auto Clipping images may be list-vs-detail sub-states; cannot be resolved without viewing | low (inferred) |
| Text article pictures (9 images, support article 48001191385, modified 2024-05-18) | Cataloged as legacy-editor era, may show pre-Nov-2025 editor | UNCONFIRMABLE visually this pass. Date evidence still favors legacy editor (article predates Nov-2025 editor by ~18 months; GIF attachments timestamped 2021 in their URLs) | medium (date-based, not visual) |
| P20 Editor right-side per-clip panel (General/Audio/Color/Filters/Effects/Animation) | Identified from caption text around the GIF in the VFX article | UNCONFIRMED visually. Tab list comes from the article sentence adjacent to the image, not from reading the panel | medium (caption-based) |
| P11 Library multi-select + Delete from Device context menu | Identified from changelog alt text (Multi-select clips with Delete from Device in context menu) | UNCONFIRMED visually. Alt text is Medal's own, so the identification is likely right, but menu layout, items, and card selected appearance were not seen | medium-high (official alt text) |
| P22/P24 Render settings dialog | Flagged inferred in prior catalog | UNCONFIRMED; remains inferred | low |
| P04 subtitles dialog, P06 soundbytes, P07 voiceover, P08 timeline multi-select, P09 waveforms | Identified from changelog alt text / filenames | UNCONFIRMED visually; alt-text basis only | medium |
| P47 Post/Sync split-menu | Flagged inferred | UNCONFIRMED; remains inferred | low |

Retractions: none forced by new evidence (no new visual evidence about remote images was obtained). One clarification vs the prior report-back: the prior pass stated images were not visually inspected — that remains true for ALL remote images. The only images inspected in either pass are the four local screenshots in replica/screens/ (inspected this pass, section 1.3).

## 4. What the parent can do to get the missing captures

- A session with real computer-use tooling (mouse/keyboard/screenshot, including right-click) driving the installed app at C:/Users/Me/AppData/Local/Medal/Medal.exe, view-only, already signed in by the user per the 2026-12-14 local shots (top bar shows a signed-in avatar and Waiting For Game state, so the app was signed in when those were taken).
- Or manually: hover a library card, right-click a card, open Editor and click each rail item (Text/Elements/VFX/Transitions/Audio/Subtitles/Import), open Settings gear and step through sections, screenshot each. Empty-library state needs a throwaway Medal profile/folder — do not empty the real library.

Reference only — never ship Medal assets in Redal.
