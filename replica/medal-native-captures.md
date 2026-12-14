# Medal native captures (parent-driven, 2026-12-14)

The research agent had no GUI/browser/shell tools in its session, so the parent
drove the installed Medal app directly (view-only: navigation, hover, context
menu, opening a clip and its editor panels; no settings changed, nothing
posted/rendered/deleted; Medal was minimized back to the tray afterwards).

App: `C:\Users\Me\AppData\Local\Medal\Medal.exe` (already running, signed in;
window restored from tray, 2558x1390). Captures in `bench/medal-native/`:

| file | surface |
|---|---|
| 01-library.png | Library grid (620 items), rail, sidebar collections, PC STORAGE bar, day groups, ad slot |
| 02-hover.png | Card hover: star top-right, rename pencil by title, ⋮ menu in meta row, mute icon on thumb |
| 03-contextmenu.png | Card right-click menu: Copy Link, Add to Story, Send to Discord, Post to Profile, Sync to Cloud, Move to Trash, Favorite, Albums >, Hashtags >, People >, Open in Editor, Download, Open File Location, Select |
| 04-detail.png | Detail overlay: centered player (lit frame), filmstrip scrubber with ruler, Open in Editor/Audio, prev/next chevrons, right inspector (Details/Comments tabs, title, date/duration/Auto Clip/star, PEOPLE/ALBUMS/HASHTAGS, Quest card, GAME/SESSION/FILE LOCATION rows), pinned Delete + lime Post footer |
| 05-editor.png | Full editor shell: project title, Landscape dropdown, Exit/Render video, tool rail, transport (split/delete/jumps/loop/play, timecode, undo/redo, audio, zoom), per-second ruler, filmstrip track |
| 06-editor-text.png | Text panel: style tiles (Plain/Bold/Clipped/Highlighter/Hackerman/Intuition/Meme/Outline/Pixel/Signature) + Animations |
| 07-editor-transitions.png | Transitions panel: tile grid (Cross Fade, Directional, Glitch, Linear Blur, Morph, Wipe, Radial, Wave, ...) |
| 08-editor-record.png | Record panel: mic device dropdown, 00:00/05:00, waveform, "Record your voice", Start Recording |
| 09-editor-audio.png | Audio panel: Soundbytes search + categories (Gaming/Meme/Movies/Music/Notification/Sound Effect/Streamer/TikTok/TV Show), Collections, Genres |
| 10-editor-subtitles.png | Subtitles panel: Auto Generate Subtitles, Add manually, Import SRT file |
| 11-editor-vfx.png | VFX panel: Blank VFX, Effects/Filters/Animations tabs, effect tile grid (Adjustment, ASCII, Bevel, Bloom, Blur, Chroma Key, CRT, ...) |

Confirmed from live app (matches replica/medal-library-1to1.md measurements):
6-column grid at 2560, day-grouped headers in the scroll, card meta composite
(title, On Device · size · day, Copy Link row), duration badge `m:ss`,
context menu as above, detail is an overlay (not a page swap) with a pinned
footer, editor rail is icon+label at the left of the timeline panel.

Not captured (user stopped the panel tour 2026-12-14): Settings pages, Home
feed, Games view, multi-select mode, editor Elements/Library/Import panels,
render-settings dialog, empty states. The earlier web catalog
(replica/medal-ui-references.md) covers settings pages from support articles.

## Editor scope decision (user, 2026-12-14)

Redal's editor stays minimal: **cut the video into parts / remove excess
parts (trim) and add audio — that's it.** No text/VFX/transitions/subtitles/
elements panels. The Medal editor captures above are reference for layout
(timeline, transport, player proportions), not a feature list to copy.
