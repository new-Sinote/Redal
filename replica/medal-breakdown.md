# Medal desktop breakdown -> Redal shell

Scope: Medal Windows desktop app as observed in user screenshots (2026-12-14) + public Medal support/changelog/pricing (accessed Dec 2026). For: finishing Redal shell in ObsLite/egui. Date: 2026-12-14.
Method: local screenshots + Redal code read; public web reads at human speed. No login, no Medal binary/source/network inspection. Claims tagged verified/inferred/guessed.

## 1. Sources

| source | URL/file | what it gave | date accessed |
|---|---|---|---|
| Local screenshots index | C:\RustyMedal\replica\screens\README.md | Index of 4 screenshots, dates, what each shows | 2026-12-14 |
| Library screenshot | C:\RustyMedal\replica\screens\medal-library-auto-clips.png | Library grid 620 items, sidebar, filters, top bar, PC storage | 2026-12-14 |
| Clip detail Ace | C:\RustyMedal\replica\screens\medal-clip-detail-ace.png | Player+scrub filmstrip, Details/Comments, People/Albums/Hashtags/Quest/Game/Session/File Location, Delete/Post | 2026-12-14 |
| Clip detail 3K spike | C:\RustyMedal\replica\screens\medal-clip-detail-3k-spike-planted.png | Same detail layout, 3K, session 7 clips, killfeed geometry | 2026-12-14 |
| Editor screenshot | C:\RustyMedal\replica\screens\medal-editor-3k-timeline.png | Editor rail Library/Text/Elements/VFX/Transitions/Audio/Record/Subtitles/Import, player, filmstrip timeline, Render | 2026-12-14 |
| Redal state | C:\RustyMedal\docs\ai\PROJECT-STATE.md | Redal has/partial/missing, prototype, reskin B, auto-clip v1, unverified items | 2026-12-14 |
| Redal shell | C:\RustyMedal\ObsLite\src\app.rs (grep/read sections) | Page enum L243, menu_bar L1905, clipper_home L1972, sidebar L2055, record_page L2089, central_page L2110, docks L2296, status_bar L2645, settings_dialog L2723, library_page L2902, detail_page L2977, editor_page L3043, settings_page L3297 | 2026-12-14 |
| Redal config | C:\RustyMedal\ObsLite\src\config.rs:165-411 | Hotkeys, Config fields, replay_seconds, auto_clip, output_dir, quality/resolution/fps | 2026-12-14 |
| Redal tray | C:\RustyMedal\ObsLite\src\tray.rs:1-175 | TrayCommand x7, TrayState, icons | 2026-12-14 |
| Redal data | C:\RustyMedal\crates\redal-clips\src\library.rs; trim.rs; thumb.rs | scan/rename/delete, trim/export_under 10MB target in app.rs:3175, first_frame thumbs | 2026-12-14 |
| Medal Getting Started Windows | https://support.medal.tv/support/solutions/articles/48000959661-getting-started-with-medal-on-windows | Home, Library, Albums, Add Friends, Recording/App/Privacy/Cloud&Storage settings taxonomy | 2026-12-14 |
| Medal Settings | https://support.medal.tv/support/solutions/articles/48001271487-getting-to-know-medal-s-settings | Clip hotkeys/lengths, Quality presets/custom, Audio modes, overlays, Screen, Custom Game, Auto Clipping | 2026-12-14 |
| Medal Editor support | https://support.medal.tv/support/solutions/articles/48001275437-video-editor | Open in Editor path, legacy editor retired Jan 2026, memory limits, render settings gear, anti-aliasing | 2026-12-14 |
| Medal Editor blog | https://medal.tv/blog/posts/the-new-and-improved-medal-video-editor (2025-11-21) | Multi-track, detach audio, transitions, captions, effects/filters, speed 0.25-4x, freeze, chroma, split Ctrl+K, opacity | 2026-12-14 |
| Medal Editor marketing | https://medal.tv/editor | Trim, effects/music/GIFs/text/captions, multi-clip montages | 2026-12-14 |
| Long Recording trim | https://support.medal.tv/support/solutions/articles/48001159728-how-to-create-clips-from-a-long-recording (2025-12-10) | Bookmarks, Start Trimming/+Clip, 2min free /10min Premium, shortcuts | 2026-12-14 |
| Full Session | https://support.medal.tv/support/solutions/articles/48001159727 | Whole-session recording, F8 becomes bookmark | 2026-12-14 |
| Auto Clipping | https://support.medal.tv/support/solutions/articles/48001167701-how-to-use-icymi | Settings>Auto Clipping per game/mode/event, Windows only, replay-based | 2026-12-14 |
| Albums | https://support.medal.tv/support/solutions/articles/48001278190-all-about-albums | Albums create/share, Games, Liked/Saved/Watch History/Clips You Are In/Sent by friends, Trash 30d | 2026-12-14 |
| Favorite/Save | https://support.medal.tv/support/solutions/articles/48001271345-how-to-favorite-and-save-clips | Favorite own vs Save others, desktop steps | 2026-12-14 |
| Cloud FAQ | https://support.medal.tv/support/solutions/articles/48001258314-medal-cloud-faq | Cloud Sync, Auto Upload, bulk sync, Premium chart (conflicts: see notes) | 2026-12-14 |
| PC Storage | https://support.medal.tv/support/solutions/articles/48001275457-managing-pc-storage-in-medal | Capture folder, storage limit eviction, Recycle Bin option, Edits folder | 2026-12-14 |
| Premium support | https://support.medal.tv/support/solutions/articles/48001218475-what-is-medal-premium | Free vs Premium chart, trial rules | 2026-12-14 |
| Premium page/blog Jun2026 | https://medal.tv/premium ; https://medal.tv/blog/posts/same-price-more-stuff-check-out-the-updates-to-medal-premium (2026-06-17) | $9.99/mo or $7.99 annual, unlimited original-quality uploads, auto subtitles, cloud resume, ad-free | 2026-12-14 |
| Changelog | https://medal.tv/changelog (updated 2026-11-27) | Recent: Trash restore, bulk-delete favourite guard, session cards, match recaps, controller hotkeys, multi-track audio, subtitles line-by-line, transitions timed, library timeline scrollbar | 2026-12-14 |
| Overlay/Sound | https://support.medal.tv/support/solutions/articles/48001271094/ ; .../48001271329-sound-alerts-faq | In-game overlay modes, voice/chat overlay, sound alerts custom wav <5MB | 2026-12-14 |
| How to Clip PC | https://medal.tv/learn/how-to-clip-on-pc (2026-04-03, upd 2026-10-23) | F8 default, buffer 15s-10min, edit/share link | 2026-12-14 |
| Prior web recon (context) | C:\RustyMedal\replica\recon.md | Web-only constraints; not re-verified here | 2026-12-14 |

Unreachable/not used: Medal logged-in Home/Profile/Quest/Post flows beyond screenshots+docs (no login per rules); store listings not fetched (support/changelog sufficed); conflicting Premium limits noted, newer = Jun/Nov 2026 changelog+blog preferred over older support charts.

## 2. Screen inventory

Platform key: D=desktop verified, D/I=desktop inferred from docs, W=web, M=mobile.

| ID | screen | how you get there | purpose | key components | states seen | evidence |
|---|---|---|---|---|---|---|
| S01 | App shell / Library frame | Launch; left icon rail in screenshots | Navigation container for all desktop screens | Far-left icon rail (Home, Library/clips, controller/games, diamond/premium?, editor?, help, gear), top bar (back/forward, Waiting For Game + F8 Clip 3m / ALT F7 Long Recording, MY 2026 RECAP pill, search, messages, bell(2), avatar, window controls) | Filled; Waiting For Game state | medal-library-auto-clips.png, medal-clip-detail-ace.png verified |
| S02 | Home (feed) | Home icon; landing per docs | Catch Up, Trending games, Top10s, streak, Recommended, Creator Suggestions, Sessions/Stories (2026 beta) | Cards, follow buttons, session card, story rings | Inferred; not in local screenshots (screenshots open on Library) | Getting Started + Changelog Sep-Nov2026 inferred |
| S03 | Library / All clips grid | Library icon / sidebar All | Browse all local+cloud clips grouped by date/game | Left nav: All 620, Screenshots 11, Projects 1, Trash; COLLECTIONS Favorites/Posts/Games 13/People/Albums+; IMPORT Browse your PC; MORE Liked/Saved/Clips You Are In/Sent by friends/Watch History; Back up now; PC STORAGE bar 5.45GB/71-72GB. Main: Filters row (game/location/type/hashtag/people/settings), 620 items, sort, Search; date groups Yesterday/Saturday/Thursday; 6-col cards: thumb+duration badge, title (3K/4K/Ace/Untitled), On Device, size, relative time, Copy Link, cloud/upload icon; ad cards Report Ad/Remove Ads interspersed | Filled (620), ad slots, On Device badges; empty state not observed locally (inferred: changelog Apr2026 fixed empty-library PC storage "?") | medal-library-auto-clips.png verified; Albums article verified |
| S04 | Library filtered views (Games/People/Albums/Favorites/Posts/Liked/Saved/Clips You Are In/Watch History/Trash/Screenshots/Projects) | Left nav clicks | Same grid, scoped collection | Same card grid; Albums tabs My/Shared; Trash restore/Delete All (Nov2026) | Inferred from docs/sidebar labels verified, contents not screenshotted | medal-library-auto-clips.png (labels) + Albums/Favorite articles verified |
| S05 | Clip detail / theater (overlay modal over Library) | Click card; Copy Link stays here | Watch one clip, inspect/edit metadata, post/share/delete | Large player, filmstrip scrub 0:00-0:54 with time ruler, Open in Editor, Audio buttons, prev/next arrows, keyboard hint Use <-/-> navigate, Del delete. Right panel: ad slot, Details/Comments tabs, title field (Ace/3K), date+duration+Auto Clip badge+star, PEOPLE chips+Tag People, ALBUMS Add or Remove, HASHTAGS Add, Quest card ($300 2026 Clip That! Contest, Not started), GAME Valorant>, SESSION (date, n people/clips)>, FILE LOCATION On Device> / Link (12d/13d)>, Watch on mobile banner, Delete (red), cloud icon, lime Post dropdown | Filled/paused; expiring Link 12d state; ad slot empty dark box | medal-clip-detail-ace.png, medal-clip-detail-3k-spike-planted.png verified |
| S06 | Post / Share sheet | Post button in S05; Copy Link on card | Publish to profile or get expiring/cloud link | Post dropdown (inferred), title/hashtags/game pick (inferred), upload queue prioritised (Nov2026: shared clip jumps queue) | Inferred | S05 Post button verified; flow inferred from Cloud/support + changelog |
| S07 | Quick trim (single clip) | From clip detail/library (docs: Library>Quick Trimmer) | Trim one clip without full editor | Timeline, bookmarks?, Post/Create Link/Sync (per prior recon #12, not re-fetched) | Inferred | Support via replica/recon.md:24 inferred/conflict-check needed |
| S08 | Long Recording / Session trimmer | Open session recording; Start Trimming | Make many clips from full-session recording using bookmarks | Bookmark markers clickable, Add Bookmark, Start Trimming, +Clip, list of created clips right, zoom +/- arrows, Ctrl+N/F, Esc exit; 2min free /10min Premium per clip | Inferred (docs describe interface, no local screenshot) | Long Recording article verified (doc) |
| S09 | Full Editor | Open in Editor (S05) or New Edit | Multi-track montage edit + render | Top: project name/date, Landscape dropdown, snapshot/camera, All Tasks Completed, Exit, lime Render video. Left rail: Library/Text/Elements/VFX/Transitions/Audio/Record/Subtitles(NEW)/Import. Centre player. Bottom: transport (split scissors, trash, k, \|<, loop, stop/play, time 00:00.0/00:29.2, undo/redo, audio, zoom-/+), ruler 0:00-0:29, filmstrip track labelled 3K, empty tracks below | Filled single-clip project; right properties panel empty/not shown | medal-editor-3k-timeline.png verified |
| S10 | Editor sub-panels (Text/Elements/VFX/Transitions/Audio/Subtitles/Record/Import/Library) | Left rail clicks in S09 | Insert/adjust elements | Text: font/colour/stroke/highlight/border/opacity/entrance/exit/effects; VFX: filters, speed, zoom, freeze, chroma, alpha; Audio: detach tracks, music/SFX/meme soundboard; Subtitles: auto-gen (Premium Jun2026), line-by-line clips (Oct2026) | Inferred | Editor blog + text article + changelog verified (doc) |
| S11 | Render / Export settings | Render video (S09) or gear in editor | Render at chosen quality, then upload | Resolution 720/1080/1440/2160, aspect Desktop/Mobile, FPS 30/60/120/144, bitrate 10/15/20/25 Mbps; higher upload quality needs Premium | Inferred | Editor support verified (doc) |
| S12 | Recording status / Quick panel | Top bar Waiting For Game + hotkey hints; game detected switches name | Show capture armed, clip length, long-recording mode | Game name or Waiting For Game, F8 Clip 3m, ALT F7 Long Recording | Filled top-left in all screenshots verified | medal-library-auto-clips.png + Getting Started verified |
| S13 | Settings shell | Gear bottom-left (docs) / gear in screenshots | All config | Sections: Recording (Clip Settings, Capture Hotkeys, Recorder, Quality, Audio, Video Overlays, Screen Recording, Custom Game Settings, Auto Clipping), App (Video Editor, Sound Alerts, Overlay, Notifications, Windows OS), Privacy & Security, Cloud & Storage (Uploads, PC Storage), Premium/Subscription, Advanced, Connected Accounts (inferred) | Inferred; gear icon verified in screenshots | Getting Started + Settings articles verified (doc) |
| S14 | Capture Hotkeys settings | Settings>Capture Hotkeys | Bind clip lengths etc. | Multiple hotkeys 15s-5m/custom, long-recording, bookmark, screenshot, game-switch, voice clip on/off, game detection add | Inferred | Settings article verified |
| S15 | Quality settings | Settings>Quality | Capture fidelity | Presets Low360/Standard720/High1080/Custom; custom res up to 4K, FPS 24/30/60/120/144, bitrate 3-100M, encoder GPU/CPU, codec H.264 default, GPU selector | Inferred | Settings article verified |
| S16 | Audio settings | Settings>Audio | Choose/record tracks | Mode All PC Audio vs Specific Apps (+per-app volume), mic device/volume/test, noise suppression, push-to-talk, mono; Apr2026: separate game/mic/Discord tracks | Inferred | Settings article + changelog Apr2026 verified |
| S17 | Video Overlays settings | Settings>Video Overlays | Webcam/KBM/controller overlay in clips | Camera toggle/device/preview, keyboard overlay, controller overlay (Jun2026) | Inferred | Settings + changelog verified |
| S18 | Screen Recording settings | Settings>Screen Recording | Desktop capture | Monitor pick, on-app-start, switch to game on launch | Inferred | Settings article verified |
| S19 | Custom Game Settings | Settings>Custom Game Settings +Add | Per-game profile | Clip/Session/Off mode, per-game hotkeys/quality/audio, Delete Settings, reset default | Inferred | Settings + Custom Game article verified |
| S20 | Auto Clipping settings | Settings>Auto Clipping | Per-game event detection | Game search (Nov2026 partial match), per-game/mode/event toggles, clip length, supported list (Valorant/Fortnite/League/CS2/Overwatch/Marvel Rivals...) | Inferred | Auto Clipping article + changelog verified |
| S21 | Cloud & Storage settings | Settings>Cloud & Storage | Uploads + local disk mgmt | Uploads: auto-upload mode, link expiry, delete local after backup (Premium marks); PC Storage: capture folder Browse, drive usage, storage limit + evict oldest, Only Delete Full-length, Use Recycling Bin, Cloud Sync toggle, external recorder folder import, purge edits | Inferred | Cloud FAQ + PC Storage article verified |
| S22 | Notifications / Sound / Overlay / Windows OS / Privacy settings | Settings respective pages | Alerts and system integration | Notifications toggles (desktop/upload/social/chat), Sound Alerts Allow Sounds + per-type + custom clip wav, Overlay Enable On/Exclusive/Windowed/Off + voice/chat bubbles + accept/decline hotkeys, Windows: start with PC, start minimised/background, come to front on game exit, Game Mode/GPU scheduling; Privacy: blocked users, who can tag me, show activity cards, game status visibility | Inferred | Getting Started + Overlay/Sound articles verified |
| S23 | Profile / Friends / Games / Quests (desktop surfaces) | Avatar top-right, Games nav, Home cards | Identity + social graph + sponsored quests | Modular profile widgets (Clips/Playlists/Stats/My Games/Socials/Fun/Profile), Follow/Message, quest list+picker (post multiple clips, hashtag auto-added Nov2026), streaks/achievements | Inferred; quest card verified inside S05 | Profile FAQ + changelog verified; not screenshotted |
| S24 | In-game overlay | Automatic in game (hotkey alerts corner) | Non-disruptive recording/chat alerts in game | Hotkeys+recording game alert, voice bubbles, chat bubbles, call accept/decline | Inferred error state: black screen workaround (disable HW accel/overlay) | Overlay article verified |
| S25 | Tray/background presence | Close/minimise -> stays background (user reports in docs/feedback); Quit to exit fully | Clip without opening window | Background process; start minimised toggle | Inferred | Getting Started Windows OS + feedback snippets; no Medal tray screenshot locally |
| S26 | Update / loading / ads | Auto-update; app launch | Keep current; loading explains local vs remote pull (Apr2026) | Ad cards in Library/Detail with Report Ad / Remove Ads links | Ad filled (UGC Advent Calendar) + empty dark ad box in detail | medal-*.png verified; changelog Apr2026 verified |

Redal equivalents (verified in code): Page::Home/Library/Record/Detail/Editor app.rs:243-249; sidebar Home/Library/Record+Settings bottom L2055; menu_bar File menu L1905; status_bar CPU/update/status L2645; settings_dialog modal General/Output/Audio/Video/Hotkeys L2723/2745-2750.

## 3. Flows

| ID | goal | screens | clicks happy path | edge cases |
|---|---|---|---|---|
| F01 | Save a moment manually | (game, no Medal window) S12 armed -> F8 -> S03 new card | 1 hotkey, 0 clicks | Buffer length 15s-10m set in S14; Medal must be running background (S25) |
| F02 | Auto-clip a highlight | Game event -> S20 rules -> S03 card badged Ace/3K etc. | 0 clicks | Only supported games/events; Streamer Mode/replay-off breaks detection (Auto Clipping article); Full Session mode: bookmark instead of clip |
| F03 | Review newest clips | S02/S03 -> date group -> card | 2 | Filter/sort/search/timeline scrollbar (Jul2026); 620 items pagination |
| F04 | Watch + metadata | S03 -> S05 (click card) | 1 | <-/-> prev/next, Del delete in S05; paused stays paused (Nov2026) |
| F05 | Copy share link (free) | S03 card Copy Link OR S05 Link | 1 | Link expires (cards show 12d/13d; exact free expiry conflicts across older docs — recheck before copying); copy prioritises upload queue |
| F06 | Post publicly | S05 Post -> S06 confirm -> upload -> profile | 2-3 guessed | Title/hashtags/game/visibility; quest picker auto-hashtag |
| F07 | Quick trim one clip | S05/S03 -> S07 trim -> save/Post | 3-4 inferred | Trimming beginning leaves gap in new editor — drag to 0:00 (Editor support) |
| F08 | Full-session -> clips | S25 session recording (F8=bookmark) -> S08 Start Trimming -> +Clip each -> S09/S06 | 3 + per clip | Bookmarks from clip hotkey auto-appear; add manually; 2min free/10min Premium cap |
| F09 | Edit montage | S05 Open in Editor -> S09 -> rail panels S10 -> split/transitions/audio -> Render S11 | 4+ inferred | Heavy/high-bitrate multi-clip = lag/memory (Editor support best practices); hardware accel off breaks editor preview |
| F10 | Organise | S03 left nav -> S04 Albums/Games/Favorites/Trash; S05 +Add or Remove (Albums), heart/star, Tag People, Add Hashtags | 2-3 | Album share with friends; Trash restore 30d; bulk delete guards favourites (Nov2026) |
| F11 | Record whole session | Settings S13 Clip Settings toggle OR ALT F7/Long Recording hotkey -> S08 later | 1 hotkey | Disk fills — storage limit eviction S21 |
| F12 | Configure capture | S13 gear -> S14/S15/S16/S17/S18/S19/S20 -> save | 3-5 per page inferred | Custom Game overrides global; per-game modes (Fortnite modes Oct/Nov2026) |
| F13 | Cloud backup (Premium) | S21 Auto Upload OR S03 bulk select local -> Sync to Cloud; or S05 cloud icon | 2 | Uploads page link expiry Never; interrupted sync resumable (Jun2026); Redal skips (see §7) |
| F14 | Import external recording | S21 PC Storage external folder OR S03 Browse your PC / Import | 2-3 inferred | Medal auto-detects new files from watched folder |
| F15 | Delete safely | S05 Delete OR S03 multi-select Delete from Device | 1-2 | Free: permanent? PC Storage Use Recycling Bin option; Trash 30d for Library deletes (Nov2026); Delete from Device keeps cloud copy (Mar2026) |
| F16 | Friends/social | S02 Add a Friend -> follow -> S23 profile/chat; tag people in S05 | 3+ inferred | Who-can-tag-me privacy; Clips You Are In collects tags (S04) |
| F17 | Quit vs background | Close window -> S25 keeps clipping; Quit Medal stops | 1 | Start minimised/run quietly toggles S22 |

## 4. Components (repeated UI)

| component | variants/states | screens |
|---|---|---|
| Top bar | back/forward, game status chip (Waiting For Game / game name), hotkey hints (F8 Clip 3m, ALT F7 Long Recording), promo pill (MY 2026 RECAP), search/messages/bell badge/avatar, min/max/close | S01-S06 verified |
| Left icon rail (desktop) | home, library, games/controller, premium/diamond, editor, chat/help, gear | S01 verified (icons small; labels inferred) |
| Library left nav list | All/Screenshots/Projects/Trash; COLLECTIONS Favorites/Posts/Games/People/Albums(+); IMPORT Browse your PC; MORE Liked/Saved/Clips You Are In/Sent by friends/Watch History; counts right-aligned | S03 verified |
| Clip card | thumb, duration badge bottom-right, title, status line (On Device · size · relative time), event badge (3K/4K/Ace/Ace,Clutch), Copy Link button, upload/cloud icon, selected/favourite states | S03 verified; Redal clip_card equivalent app.rs clipper_home/library_page |
| Filter toolbar | game dropdown, location, type, hashtag, people, settings gear, sort, search field, item count | S03 verified (icons) |
| Date group header | Yesterday/Saturday/Thursday + game name(s) | S03 verified |
| Ad slot card/box | filled creative + Report Ad / Remove Ads footer; empty dark box | S03/S05 verified — Redal skips ads (§7) |
| Player + filmstrip scrubber | ruler timecodes, thumbnail strip, playhead, prev/next, Open in Editor, Audio toggle | S05 verified |
| Metadata panel (right) | tabs Details/Comments, editable title, date/duration/badge/star, labelled chip groups People/Albums/Hashtags, cards (Quest), key-value link rows Game/Session/File Location, banners (mobile app) | S05 verified |
| Primary CTA (lime) | Post (split dropdown), Render video | S05/S09 verified — Redal uses PRIMARY fill buttons (detail/editor) |
| Editor left tool rail | Library/Text/Elements/VFX/Transitions/Audio/Record/Subtitles NEW badge/Import, icon+label | S09 verified |
| Editor timeline | ruler, filmstrip track(s), clip label chip, transport row (split/scissors, delete, jump, loop, play/stop, timecode, undo/redo, audio, zoom), multi-track rows below | S09 verified |
| Settings list+page | left section list, right grid label+control, toggles/combos/sliders/device pickers | S13-S22 inferred; Redal settings_dialog verified pattern app.rs:2744-2772 |
| Chip/pill | People tag chips with avatar, hashtag +, Album +Add or Remove, badge pill Auto Clip, promo pill | S05 verified |
| Storage meter | PC STORAGE bar + used/total text, gear, Back up now button | S03 verified; Redal has none (status_bar CPU only) |
| Toast/banner/notification | mobile-app banner in S05, in-game overlay alerts S24, sound alerts S22 | verified/inferred as above |
| Modal editor project header | editable project name+timestamp, aspect dropdown, snapshot, tasks-done pill, Exit | S09 verified |

## 5. Inferred data model

Confidence: H=directly seen/docs explicit, M=docs imply, G=guess.

| entity | fields (evidence) | relationships | conf |
|---|---|---|---|
| Clip | id, title (Ace/3K/Untitled/editable), duration, sizeBytes, createdAt, gameId, storage (OnDevice/Cloud/Link+expiry), visibility (inferred), isAutoClip+eventBadges[3K,4K,Ace,Clutch], filePath(local), cloudUrl, thumbnail/filmstrip, star/favourite, view/like counts | belongs to Game, Session, User(owner); in many Albums; has many Comments/Hashtags/PeopleTags/Bookmarks | H (S03/S05) |
| Session (play session) | id, startedAt, participants[], clipIds[], gameId | group of Clips from one sitting; surfaces as one Home card (Nov2026) | H S05 + changelog |
| LongRecording | id, filePath, duration(hours), bookmarks[], gameId | yields many Clips via trimmer S08; storage-limit eviction prefers these (Only Delete Full-length) | H docs |
| Bookmark | id, recordingId, timestamp, type/origin (manual hotkey, auto-event kill/death/assist) | in LongRecording timeline; Overwatch per-kill bookmarks Nov2026 | H docs |
| Game | id/slug, name, cover, supportedAutoClip bool, modes[], events[] | has many Clips/Sessions; per-game Settings override | H |
| User/Profile | id, username, avatar, cover/background, bio, followers/following, streak, achievements, premiumBadge tier, connectedAccounts[] | owns Clips/Albums; follows Users; tagged in Clips | H docs/screenshots labels |
| Album/Collection | id, name, owner, sharedWith[], clipIds[], type (custom/Favorites/Posts/Games/People/auto Liked/Saved/WatchHistory/ClipsYouAreIn) | many-many Clip | H |
| Hashtag | text | many-many Clip | H S05 |
| PersonTag | clipId, userId, taggedBy | Clips You Are In = tags where user=me | H S05/S04 |
| Comment | id, clipId, authorId, body, createdAt | on Clip/Post | H S05 tab (contents unseen — M) |
| Post | clipId, visibility, postedAt | Clip promoted from link/cloud to profile | M (Post button H, fields G) |
| UploadJob | clipId, state (queued/uploading/paused/done), priority (copy-link jumps queue), progress | Clip -> Cloud | H changelog Nov2026 |
| CloudLink | clipId, url, expiresAt\|null | On Device vs Link (12d) in S05 | H |
| Quest | id, sponsor, title, prize, hashtag, entries[], status | picker posts Clips with hashtag (S05 card + Nov2026) | H |
| Reaction/Activity | likes[] (who liked modal Nov2026), views, streakCard, achievement | on Clip/Session/Quest | M/H changelog |
| EditorProject | id, name+createdAt, aspect, tracks[] (video/audio/text/element/subtitle clips with start/end/effects), renderSettings(res/fps/bitrate) | built from Clips/Media; renders to new Clip; draft files in Edits/ folder (PC Storage article) | H S09+docs |
| EditorElement | kind (text/image/gif/sticker/music/sfx/subtitle line), timing, transform, effects[](stacked May2026), opacity | timed on EditorProject tracks | H docs |
| AudioTrack (in clip) | source (game/mic/Discord/app), separate=true (Apr2026), volume/mute in detail Audio + editor Detach Audio | Clip has 1..n tracks | H changelog |
| CaptureSettings (global) | clipEnabled, hotkeys[](action,key,length,tap-vs-longpress,controller/mouse Aug2026), qualityPreset/custom(res,fps,bitrate,encoder,codec,gpu), audioMode, overlays, screenRec | User settings; overridden by GameSettings | H |
| GameSettings | gameId, mode Clip/Session/Off, quality, audio, hotkeys | overrides CaptureSettings per game | H |
| AutoClipRule | gameId, mode?, event, enabled, clipLengthSec | produces Clip or Bookmark (session mode) | H |
| StorageSettings | captureFolder, limitBytes\|null, evictOldest, onlyDeleteFullLength, useRecycleBin, cloudSync, externalWatchFolder | governs Clip files on disk | H |
| Notification/Overlay prefs + SoundAlert | toggles per type, overlayMode, soundPack/customWav | User settings | H |
| TrashItem | clipId/sessionId, deletedAt, restoreUntil(+30d) | deleted Clip retained | H Nov2026 |
| Screenshot | like Clip but image; counted separately (11 in S03) | appears in Library grid/editor | H S03 count |
| Project (Library nav) | count 1 in S03; likely a saved EditorProject entry | G: distinct from EditorProject above — terminology collision, verify in-app | G |

## 6. Feature matrix vs Redal

Redal proof points: app.rs Page/clipper_home/sidebar/record_page/docks/mixer/status_bar/settings_dialog/settings_page/library_page/detail_page/editor_page/menu_bar; config.rs Config/Hotkeys; tray.rs; PROJECT-STATE.md (reskin B done, full Medal shell approach C out of scope L386, auto-clip v1 synthetic-verified, per-app audio PASS).

| feature | area | Medal? | Redal | notes |
|---|---|---|---|---|
| App shell: icon rail + top bar (game status, hotkeys, search, bell, avatar) | Shell | verified S01 | partial — sidebar() Home/Library/Record+Settings bottom, menu_bar File/Preview, status_bar CPU; no top game-status/search/bell/avatar app.rs:1905,2055,2645 | Biggest shell gap: Medal top bar is the recorder status surface |
| Home feed (Catch Up/Trending/Top10/Streak/Recommended/Suggestions/Sessions/Stories) | Home | verified docs | missing — clipper_home is replay-buffer card + Recent clips (4) app.rs:1972 | Redal Home is local-only; feed=network (§7) |
| Library grid local clips, date groups | Library | verified S03 | has — library_page grid cards+thumb bg decode, search by name app.rs:2902; library::scan newest-first flat folder | No date grouping/filter toolbar/sort in Redal |
| Library filters (game/location/type/hashtag/people), sort, timeline scrollbar | Library | verified S03+Jul2026 | partial — name search only app.rs:2915-2929 | Data layer has no game/hashtag fields (library.rs ClipInfo only) |
| Collections: Favorites/Posts/Games/People | Library | verified S03 labels | missing | No DB/index yet library.rs:3 |
| Albums (create/share), Liked/Saved/ClipsYouAreIn/Sent/WatchHistory | Library | verified docs | missing | Needs social/users for most (§7); local Albums could be folder-based if wanted |
| Screenshots & Projects in Library | Library | verified counts S03 | partial — screenshot action exists (menu_bar Take Screenshot) but scan is .mp4-only library.rs:46-48 | Projects concept absent |
| Trash/restore 30d, bulk delete guard | Library | verified Nov2026 | missing — delete() permanent remove_file library.rs:193, two-step confirm in detail only | Cheap win possible locally later |
| Import / Browse your PC, external recorder watch folder | Library | verified S03/S21 | missing — scan only output_dir; Show Recordings opens folder menu_bar:1912 | No recursive/watch |
| Clip cards Copy Link / cloud status | Library | verified S03 | missing | No accounts/cloud (§7) |
| Clip detail player playback + filmstrip scrub | Detail | verified S05 | partial — detail_page shows still first_frame thumb only, no playback app.rs:2994-3004 (editor docstring: egui no video pipeline L3042) | Scrub/play needs video pipeline — hard part |
| Clip detail metadata: title edit, People/Albums/Hashtags, Game, Session, File Location | Detail | verified S05 | partial — rename text field, name/duration/size app.rs:2989-3012; library::rename refuses overwrite/traversal | No session/game/album metadata stored |
| Clip detail Comments tab | Detail | verified tab S05 | missing | Network feature |
| Open in Editor / Audio buttons | Detail | verified S05 | partial — Open in Editor button app.rs:3015; no Audio/track view | Single mixed AAC track (trim.rs) |
| Post / share to profile, expiring links | Share | verified S05/S06 | missing | §7 |
| Quick trim single clip | Edit | inferred docs | has — editor_page trim_timeline + DragValue app.rs:3078-3089; trim() lossless keyframe-snap trim.rs:74 | Redal trim is keyframe-snapped; Medal editor trim is frame-accurate in timeline |
| Long Recording/Full Session recording + bookmarks + session trimmer (many clips) | Capture/Edit | verified docs | partial — Record page long recording via docks/controls; no bookmark hotkey/UI (hotkey slots config.rs:168) | Bookmark entity + S08 missing shell |
| Editor: multi-track timeline, multiple clips | Editor | verified S09 | missing — editor_page single clip, single timeline app.rs:3043 | Hardest gap #1 |
| Editor: split (Ctrl+K/scissors), multi-select, undo/redo | Editor | verified docs/S09 transport | missing | trim_timeline handles start/end only |
| Editor: Text/Elements (font/stroke/entrance), VFX (speed/freeze/zoom/chroma/alpha/filters, stacked), Transitions (timed In/Out) | Editor | verified docs | missing | Hardest gap #1 continued |
| Editor: Audio import/music/SFX/meme soundboard, detach tracks, per-track volume | Editor | verified docs | missing — mixer_dock is capture mixer app.rs:2478, not edit audio | Capture-side has; edit-side missing |
| Editor: Subtitles manual + auto-generated (Premium), line-by-line | Editor | verified | missing | Auto = speech-to-text service (§7-ish) |
| Editor: Record (voiceover?) rail item | Editor | label verified S09, purpose inferred | missing — camera exists capture-side | G: likely in-editor recording |
| Editor: render settings (res/aspect/fps/bitrate) + Render | Editor/Export | verified S11 | partial — Export = export_under(...,10_000_000) fixed app.rs:3175; trim.rs:173-212 derives bitrate, reports over_target | No aspect/res/fps picker; output is trimmed clip, not project render |
| Editor: thumbnails/filmstrip per frame | Editor | verified S09 | partial — first_frame only thumb.rs:179; grid thumbs bg thread app.rs:2860 | Filmstrip = many decodes (perf) |
| Manual clip hotkey, multiple lengths hotkeys, tap/long-press, controller/mouse binds | Capture | verified | partial — Hotkeys 7 actions x2 slots, save_replay default Ctrl+Alt+B config.rs:184-199,221; single replay_seconds (5-600) config.rs:348 | No per-length hotkeys, no controller, no tap/long |
| Replay buffer | Capture | verified F8 buffer | has — clipper_home card + controls_dock app.rs:2005-2011,2618-2633 | Core parity |
| Full-session auto-record + game detection (Waiting For Game/game name), switch game/desktop | Capture | verified | partial — sources_dock monitor/window/app-audio/camera pick app.rs:2308-2397; no game detection/session concept | Medal S12 surface missing |
| Screenshot hotkey | Capture | verified | has — Hotkeys.screenshot + menu Take Screenshot | — |
| Voice clipping ("Medal, clip that!") | Capture | verified docs | missing | Speech trigger (§7 optional) |
| Quality presets/custom (4K, 120/144fps, bitrate, GPU/CPU encoder, codec, GPU picker) | Capture settings | verified S15 | partial — Quality combo + MP4/H.264 hw labels app.rs:3367-3375; Video res/fps app.rs:3399-3411 | No custom bitrate/GPU picker UI evidence |
| Audio: all-PC vs specific apps, per-app volume, separate tracks game/mic/Discord | Capture audio | verified | partial — system+mic+app_audio, mixer 3 channels app.rs:2483-2568; single mixed track muxed | Separate-track recording missing; Discord-specific absent |
| Mic: device/volume/test, denoise, PTT, mono | Capture audio | verified | partial — mic device combo + RNNoise app.rs:3385-3397; PTT hotkey slot; no test/mono UI seen | — |
| Webcam/keyboard/controller overlays in clip | Capture | verified | partial — camera config + sources_dock camera row app.rs:2457; no KBM/controller overlay | — |
| Screen Recording (monitor pick, auto-start, switch on game launch) | Capture | verified | partial — Display Capture source pick; no auto-switch/auto-start settings seen | — |
| Custom Game Settings per game | Settings | verified | missing | Depends on game detection above |
| Auto Clipping per game/mode/event + length | Highlights | verified | partial (Valorant only) — auto_clip_enabled/death + experimental_lockfile app.rs:3323-3331; live Valorant unverified | No settings UI for events/length/games list |
| Moments/bookmarks in library/editor timelines | Highlights | verified | missing | See Long Recording row |
| Notifications (desktop), sound alerts, in-game overlay | Alerts | verified docs | partial — Config.notifications app.rs:3320-3321; no sound alerts, no in-game overlay (AGENTS: no overlay in another process) | By design skip overlay |
| Tray/background, start minimised, start with Windows | Shell/OS | verified S25 | partial — tray.rs 7 commands + minimize_to_tray; no Medal-style tray screenshot to compare | — |
| Updates | Shell | verified changelog cadence | has — menu Check for updates, status_bar link, update_dialog app.rs:1929-1938,2652-2657,3185 | — |
| PC Storage: folder pick, limit+eviction, recycle-bin delete, usage bar | Storage | verified S03/S21 | partial — output_dir+Browse app.rs:3347-3366; no limit/bar/eviction | Usage bar is easy shell win |
| Cloud Sync / Auto Upload / links never expire (Premium) | Cloud | verified | missing | §7 |
| Account, profile, friends/follow, chat/DM, stories, streaks, quests, ratings, match recaps | Social | verified docs | missing | §7 |
| Ads / Premium upsell (Remove Ads, MY 2026 RECAP) | Shell | verified S03/S05 | missing (by design) | §7 |
| i18n | Shell | inferred | has — Language combo app.rs:3304-3315, i18n tables | — |

## 7. Cannot-clone list

- Medal Cloud/accounts/links/social graph (friends, profiles, comments, DMs, stories, quests, streaks): needs Medal servers+user network; Redal is local-first, skip.
- Premium gating/billing/watermarks/ads: monetisation + licensed ad inventory; skip (Redal has no upload step to watermark).
- Auto-clip event detection for all games (replay/API hooks per title, partner data): only Valorant killfeed lane is in scope; other games need per-game integrations.
- Licensed music/SFX/GIF/meme content libraries + creator marketplace/game keys: licensed catalogues; skip, allow user-imported audio only if ever built.
- In-game overlay inside other processes (chat/voice bubbles): AGENTS.md forbids overlay/injection in another process; Medal overlay modes also cause black-screen issues per support docs.
- Match stats/recaps from game APIs (Riot etc. beyond experimental lockfile): partner/API dependent, unverified live; keep off by default (already).
- Auto-generated subtitles service: Medal Premium feature; local ASR possible in principle but out of v1 shell scope — treat as skip for now.
- Mobile/web parity (stories, ratings, phone session cards): separate clients; desktop shell only.

## 8. Size it

- Screens: 26 (S01-S26; 4 screenshot-verified S01/S03/S05/S09, rest doc-verified/inferred).
- Flows: 17 (F01-F17).
- Entities: 21 inferred (§5).
- Versus Redal today: 5 pages + modal settings + tray vs Medal 26 screens. Redal has core capture/trim/export plumbing; missing is almost all shell/social/editor depth.

Three hardest parts:
1. Real editor (S09-S11): multi-track timeline with playback/scrub/filmstrip, split/multi-select/undo, text/VFX/transitions/audio tracks, project model + render — Redal egui has no video playback pipeline today (app.rs:3042), so this is a new engine, not a reskin.
2. Library metadata layer: Medal assumes game/session/album/people/hashtag/favourite/trash/cloud state per clip; Redal folder-scan ClipInfo has 5 fields and "no index database yet" (library.rs:2-3). Any Medal-like Library/detail needs a persistent index + migration from filenames.
3. Game-aware capture shell: game detection + per-game settings + auto-clip rules/bookmarks/session recordings (S08/S12/S19/S20) — orthogonal to current source-centric Record page.

Overall size to clone Medal desktop shell faithfully: XL. For Redal v1 shell (library grid polish, detail, trim editor, settings, tray, storage bar, trash): the remaining shell work is M on top of existing engine — do not scope social/cloud/editor-tracks into it.

Suggested next shell slice (inference, not Medal fact): S03-style library (group headers, filters by duration/size/date only — fields Redal actually has, storage bar), S05-style detail layout over existing still-thumb, keep editor_page trim/export, add Trash (rename-to-folder) + storage limit eviction. That closes biggest visible gaps without new engines.
