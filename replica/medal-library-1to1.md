# Medal Library 1-to-1 layout spec for Redal (measured)

Date: 2026-12-14. Scope: layout/dimensions/spacing/colors-as-roles/states/interactions
matched to Medal reference screenshots. Redal keeps its own labels, icons, font and
black-and-white chrome. Never copy Medal logo, icons, fonts or copy text.
Screenshot-verifiable slices only; no new dependencies implied.

## 0. How this was measured, and its limits

- Primary evidence: the 4 PNGs in replica/screens/ (opened and read visually).
- Pixel dimensions: medal-clip-detail-ace.png stated 2557x1384 in replica/screens/README.md
  line 8. medal-library-auto-clips.png stated 2560x1440 in
  docs/superpowers/specs/2026-12-14-medal-reskin-design.md line 14. The other two
  (medal-clip-detail-3k-spike-planted.png, medal-editor-3k-timeline.png) have no stated
  size in the README; they are from the same live-App capture session on the same
  2560-class display, so 2560x1440 is ASSUMED for them (unverified, see Risks).
- All px values below are at 2560x1440 unless a ratio is given. Ratios are the
  portable form: value-at-2560 / 2560 for widths, /1440 for heights.
- Edge positions were estimated visually from the rendered images (no pixel-sampler
  or image-viewer coordinate tool was available in this session). Treat every
  position as +/-8px at 2560 wide, +/-5px for gaps/badges. Text sizes are snapped
  to the nearest px from glyph height, +/-1px. Hex colours other than the ones
  already measured in the reskin design doc are visual estimates, not sampled.
- What could NOT be measured from the available screenshots (no pixel tool, and the
  states are simply not captured): hover state of any card/row, selected card in the
  grid, right-click/context menu, keyboard focus ring, empty-library state,
  no-search-results state, loading/placeholder thumbnail in Medal, responsive
  breakpoints (only one window width captured), exact hex of secondary greys,
  Medal scrollbar appearance (none visible; looks auto-hidden or overlay).

## 1. Evidence table

| file | pixel size | what was measured from it |
|---|---|---|
| medal-library-auto-clips.png | 2560x1440 (reskin design doc L14) | Shell: ~44px top bar, ~48px icon rail, sidebar panel to ~13% of width, black page. Header row: Filters left, item count + sort + Search right. 6-column grouped grid (Yesterday / Saturday / Thursday + muted game label), 620 items. Card w ~348px, horizontal gap ~15px, thumbnail panoramic crop (see 2.2), duration badge bottom-right, name + meta line, always-visible footer action row, card-down-to-bottom rounded corners. One ad card in-col6 labelled Report Ad / Remove Ads (layout slot only; Redal does not adopt ads). Sidebar rows with right-aligned counts, section labels, storage footer with progress bar. |
| medal-clip-detail-ace.png | 2557x1384 (README L8) | Detail as overlay over dimmed grid, not a page swap: player left ~62% of width, 16:9, scrub ruler 0:00-0:54 every 5s, filmstrip strip with white end caps, Open-in-Editor/Audio buttons under player, prev/next chevrons at player sides, keyboard hint line under player. Right inspector ~520px (20% W): ad slot, Details/Comments tabs (active underlined), title box, date/duration/Auto Clip meta, PEOPLE/ALBUMS/HASHTAGS label+chip rows, Quest card, GAME, SESSION, FILE LOCATION rows, footer Delete (red text) left, Post button right (lime = Medal brand; Redal maps to white PRIMARY, see section 3). Close X top-right corner circle. |
| medal-clip-detail-3k-spike-planted.png | assumed 2560x1440, unverified | Same detail overlay geometry with a 0:29 clip: ruler every 2s here (0:00,0:02,...0:29) - ruler label interval adapts to duration. Confirms inspector structure and footer are identical across clips. |
| medal-clip-detail-3k + editor: medal-editor-3k-timeline.png | assumed 2560x1440, unverified | Editor shell: ~44px top bar (project name left, Landscape dropdown centre, tasks chip + Exit + Render right), left tool rail ~70px with icon+label items ~48px pitch, central player ~1480px wide centred, bottom timeline panel full width: toolbar row (centre transport + timecode), per-second ruler 0:00-0:29, filmstrip track ~32px high with repeated frames and a small 3K chip at left, large empty track area below. |

## 2. Measured layout spec per screen

### 2.1 Shell (all screens)

- Top bar: height ~44px at 1440p (1.7% of width, ~3% of height). Left: back/forward
  arrows + status text + hotkey chips (Medal-specific; Redal keeps its own menu bar
  items, match only the height). Right: promo pill + icon buttons + avatar + window
  controls (Redal: own menu/status items; match height and right-cluster spacing ~8px).
- Icon rail (Library + detail only; editor replaces it with the tool rail, 2.4):
  width ~48px (1.9% W). Icons ~20-24px glyphs on ~44px pitch, first icon ~80px from
  top (below a ~50px header zone). Selected icon sits in a light circle/pill.
  Redal has no rail. Own glyphs if adopted.
- Sidebar panel: from x~48 to x~330 => panel ~280px wide (11% W), cumulative left
  chrome ~330px (13% W). Panel fill is the card grey (GREY7 role, measured #1F1F20).
  Inner text starts ~16px inside the panel. Page (black) starts at the panel edge;
  there is no page margin inside the sidebar column.
- Sidebar header: word Library bold ~15px at panel top (~16px below top bar).
- Nav rows: height ~28-30px, pitch ~30px. Icon ~14px at left inset ~10px, label
  13px regular, gap icon-to-label ~10px. Right-aligned count in muted 11px (All 620,
  Screenshots 11, Projects 1, Games 13). Selected row (All) fill = selected-row grey
  (measured #313131), row radius ~6px, row spans panel inner width (inset ~8px each
  side). Unselected rows: no fill.
- Section labels (COLLECTIONS, IMPORT, MORE): 10px, letter-spaced, muted grey,
  ~20px above the group first row, ~8px below the label to first row.
- Sidebar footer: hairline separator, a full-width subtle button (Back up now role:
  outline/2A fill, centred 12px text, h ~30px), then PC STORAGE label 10px muted,
  progress track h ~4px full inner width with white/grey fill portion, caption
  11px muted. Gear icon bottom-left corner.
- Page area: black fill (darker than sidebar; reskin doc measured page #161617 -
  visually the library canvas reads near-black, possibly #000000; treat GREY8 as
  the page role and verify by sampling, see Risks). Content left edge ~345px
  (13.5% W), i.e. ~15px after the sidebar edge. Content right edge ~2510px,
  right margin ~50px... measured cards end ~2505, margin ~55px incl. scrollbar zone;
  use 16-24px page margin in Redal and accept the delta, or 48px to match at 2560.
  NOTE: Redal central panel already uses symmetric 24px margin (app.rs:3571).

### 2.2 Library page

Header row (y ~55-85, i.e. ~12px below top bar):
- Left: word Filters 12px muted, then a row of small icon+chevron dropdown buttons
  (game, location, duration?, hashtag, people, gear), each ~24px high, pitch ~34px.
- Right cluster, right-aligned: item count text (620 items, 12px muted), sort icon
  button ~20px, then Search field: magnifier + placeholder text 12px muted, field
  width ~170px, bottom-border/underline style (hairline under text, no box fill
  visible), height ~24px.
- No page heading inside the content area (Library is the sidebar header).

Group headers (inside the scroll, above each group row):
- Day word bold ~13px white (Yesterday, Saturday, Thursday), game label(s) regular
  ~11px muted on same baseline, gap ~8px. Header sits ~10px above the cards,
  ~26px above previous row cards. Groups are: Yesterday Valorant; Saturday Valorant;
  Thursday Valorant, Roblox. A group row can be partial (Thursday starts mid-row at
  col 5 in the screenshot, continuing on the next line).

Grid (at 2560x1440):
- 6 columns. Content width (first card left to last card right) ~2165px.
- Card width ~348px (13.6% W; 16.1% of content width). Horizontal gap ~15px.
- Card total height ~225-240px: thumbnail ~145px + text/footer block ~85px.
- THUMBNAIL ASPECT IS NOT 16:9 in the library. Measured thumb ~348x145 => ~2.4:1
  panoramic crop (estimate basis: card width fraction 13.6% of 2560 = 348; thumb
  height fraction ~10% of 1440 = 144; ratio 2.4 +/-0.15). A 16:9 source frame is
  centre-cropped vertically. This is the single most important card delta.
  VERIFY with a pixel sampler before implementing the crop (see Risks) - if wrong,
  everything in the card block shifts.
- Vertical gap between rows ~15px (same as horizontal).
- Thumbnail corner radius ~6-8px (use 8, Redal current). Cards are UNIFIED surfaces:
  thumbnail flush to card top (its top corners are the card corners), body below is
  the card fill (GREY7 role #1F1F20) with bottom corners rounded ~6-8px. No gap,
  no stroke between thumb and body.
- Body padding: text left inset ~12px from card left, right inset ~12px.
  Name row: ~10px below thumbnail bottom. Name 13px semibold white, truncated.
  (Medal prefixes a tiny coloured auto-clip glyph, e.g. flame/Ace icon ~12px;
  Redal must NOT copy those glyphs - use own text tag or nothing.)
  Meta row: ~6px below name, 11px muted, single line:
  [status icon] On Device -dot- 271 MB -dot- [bolt] 23 hours ago
  (Redal equivalent fields: own-label state, size, relative/absolute date.)
- Footer row: hairline at ~38px below meta? Measured spacing: meta baseline to
  footer text ~28px. Footer: left action icon+label 12px (copy-link icon + text),
  right cloud/upload icon ~16px at right inset 12px. Row height ~28px, bottom
  padding ~8px. Footer is ALWAYS visible (not hover) in the screenshot.
  Redal equivalent labels (own words): e.g. Show in folder / Open, right icon
  button for the secondary action. Do not use Medal copy.
- Duration badge: inside thumbnail, bottom-right, right inset ~8px, bottom inset
  ~8px. Badge ~38x18px, radius ~5px, fill black alpha ~70%, text white 11px,
  format m:ss (0:29, 3:00, 1:02), horizontal padding inside badge ~6px.
- Ad slot card (col 6, rows 1 and 3): same card geometry, image fills, tiny
  Report Ad left / Remove Ads right 9px muted under it. Redal: omit (no ads);
  the slot is simply the next clip card.
- Scroll: whole content incl. group headers scrolls; no visible scrollbar in the
  screenshot (assume auto-hidden/overlay). Redal: ScrollArea vertical,
  auto_shrink([false,false]) already (app.rs:2940); add hidden scrollbar (verified
  egui 0.38 API in section 4 notes).
- Responsive: ONLY one width captured (2560 => 6 cols). Breakpoints unmeasured.
  Working rule to implement and then screenshot-verify at 3 widths: columns =
  floor((avail_w + gap) / (min_card_w + gap)), min_card_w target 300-348,
  gap 14-15, cap columns at 6 at this size (Medal may allow 7+ wider - unknown).
  At 1920 window Medal behaviour unknown; do not claim it.

Empty / no-results / loading in Medal: NOT captured. Unmeasured (see 2.6 for the
Redal-facing spec to adopt by parity of style, labelled as Redal-side decision).

### 2.3 Clip detail (overlay)

- Presentation: modal overlay centred on the (dimmed) library. Backdrop = library
  at reduced brightness (black alpha ~55-65% est). The overlay is NOT a full page.
- Player block: left edge ~10% W (x~255 at 2560), width ~62% W (~1590px), top
  ~85px (just below top bar). Player image 16:9 (1590x895), corners ~square
  (radius <=4, appears sharp). No visible controls overlaid on the paused frame.
- Under player, a black control block attached directly (no gap):
  - Ruler labels row h ~22px: 0:00 at left, then every 5s for a 54s clip
    (every 2s for a 29s clip - interval adapts so ~10-12 labels across), 11px
    muted, tick marks below labels.
  - Filmstrip: h ~34px, thin white vertical end caps, frame thumbnails edge to
    edge, radius ~4px, playhead = thin vertical lime line (brand colour; Redal:
    white PRIMARY line 2px) with small triangle at ruler.
  - Buttons row ~14px below ruler: Open in Editor and Audio, each h ~26px,
    radius ~6px, fill raised grey (GREY6 role), 1px stroke GREY4 role, text 12px,
    icon+label, padding ~10px horizontal.
  - Hint line centred ~18px below buttons, 11px muted:
    Use [left arrow] and [right arrow] to navigate between clips. [Del] to delete.
    (Redal wording: own labels, same layout.)
- Prev/next chevrons: ‹ at x~215 (left of player, vertically centred on player),
  › at x~1865 (right of player, in the gap before inspector), glyph ~20px muted,
  hit area ~36px. Click = previous/next clip in grid order.
- Close: circle button ~24px at top-right of the inspector (x~2510,y~65), muted X.
- Inspector panel: x from ~2040 to 2560 (width ~520px, 20.3% W), full height below
  top bar, fill GREY8-role page colour (darker than sidebar), left edge sharp.
  Inner padding ~16-20px.
  - Ad slot: ~488x330px dark placeholder (GREY7 role) radius ~4, labels
    Report Ad / Remove Ads 9px muted under it. Redal: omit slot entirely, tabs move up.
  - Tabs row: Details (active: white 13px semibold + 2px white underline offset
    ~6px below text) and Comments (muted 13px), gap ~20px. Hairline under the row.
  - Title box: bordered rect (1px GREY4 role, radius ~8px), h ~72px, padding 12px,
    clip name/tag text 13px at top-left inside. (Redal: editable rename field in
    an identical box, see 4.)
  - Meta line ~14px below box: December 13, 2026 | 0:54 | bolt Auto Clip | star,
    12px, date/duration muted-light, segments separated by ~8px gaps.
  - Section label + control pairs, label 10px bold muted letter-spaced,
    control ~22px below label:
    PEOPLE: pill chips h ~22px radius 11px, outline GREY4, text 11px; plus
    Tag People pill button.
    ALBUMS: + Add or Remove pill outline button 11px.
    HASHTAGS: # Add Hashtags pill outline button.
    (Redal: only sections with real data; chips style reusable for tags if added.)
  - Quest card: bordered radius 8px, padding 12px, close X top-right ~14px,
    thumb 36px left, two text lines. Medal promo - Redal omits.
  - GAME row: label + value row (red Valorant glyph + text 12px + chevron).
    SESSION row: avatar stack + two-line text (date bold 12px, sub muted 11px)
    + chevron right.
  - FILE LOCATION: two rows (On Device >, Link (12d) >) 12px with icons/chevrons.
  - Mobile banner row: phone icon + Watch this clip on your mobile app 11px +
    close X right. Medal promo - Redal omits.
  - Footer (pinned bottom): Delete text button left (red #E33B57-role text 12px,
    no fill), cloud icon button, Post split button right: main ~84x32px radius 6
    lime fill black text + chevron segment ~28px. Redal maps Post-role to PRIMARY
    white fill with ON_ACCENT text and Redal own label (e.g. Open in Editor is
    already under the player; footer primary could be Share/Export - implementer
    choice, geometry is what parity needs: h 32, radius 6).
- Inspector scroll: content taller than panel in the screenshot (footer pinned);
  assume inspector body scrolls, header/footer fixed. Unverified.

### 2.4 Editor

- Top bar h ~44px replaces the shell top bar: left: logo mark + project name
  12px (Project - date time); centre: Landscape dropdown pill w ~110px h ~28px
  radius 6 outline + camera icon button; right: All Tasks Completed chip
  (outline pill, green check 11px), Exit outline button h 28, Render video
  primary button (lime; Redal WHITE role) h 28 radius 6. Window controls far right.
- Left tool rail: width ~70px (2.7% W), full height below top bar, fill page grey.
  Items: icon ~18px over label 10px, item block h ~48px pitch, 9 items
  (Library, Text, Elements, VFX, Transitions, Audio, Record, Subtitles with red
  NEW badge, Import). First item ~24px below top bar. Right hairline edge.
  (Redal scope per shell design doc: NO playback/effects; the rail is chrome.
  Implement only items Redal actually has, or a reduced rail with editor tools
  Redal owns: Library/trim/export. Do not fake Medal tool items.)
- Player: centred in the area right of rail and above timeline. At 2560:
  x ~530-2010 (w ~1480px, 57.8% W), y ~70-935 (h ~865px, ratio ~1.71 - near 16:9,
  slight estimate error OK). Top margin ~24px below top bar. Corners square.
  Implement as: width = min(available * 0.86, available_height * 16/9), centred
  horizontally in the remaining area.
- Timeline panel: full width minus ~15px margins each side, y ~955-1085
  (h ~130px), top hairline, fill page grey slightly lighter panel? (reads same
  page grey). Radius ~8px on the panel itself (toolbar row reads as a rounded bar).
  - Toolbar row h ~36px: left icon cluster (scissors, trash, split, loop-toggle
    pill highlighted), centre: stop square + play triangle icons + timecode
    00:00.0 / 00:29.2 in 11px monospace-ish, right: undo/redo, audio, zoom
    in/out icons ~16px, pitch ~28px.
  - Ruler: labels every 1s (0:00..0:29) 10px muted, minor ticks between.
    Label row h ~14px, ticks ~4px.
  - Filmstrip track: h ~32px, repeated source frames edge-to-edge, radius ~4px,
    small chip at left inside (globe icon + 3K) w ~44px h ~18px dark fill.
    Playhead: small white triangle at track left edge at t=0.
  - Below track: empty track lanes area to window bottom (editor space). Redal:
    leave as page background; do not draw fake empty lanes.
- Redal editor has NO playback (shell design doc lines 29-31, deliberate).
  Parity target is chrome/geometry only: player still, ruler, filmstrip of the
  clip first-frame repeated or real thumbnails if already decoded, trim range
  selection overlaid on the track (see 4.5). Do not claim playback parity.

### 2.5 Sidebar/nav (Redal mapping)

Medal sidebar is the model for Redal sidebar() call site (app.rs:2055, panel at
3564-3569). Medal cumulative left chrome 330px at 2560 (rail 48 + panel 282).
Redal now: single 210px GREY7 panel, no rail, no counts, no section labels,
no icons, text rows only. Redal page items are Home/Library/Record + Settings
bottom (shell design doc L15) - keep Redal items, adopt Medal row geometry:
row h 30 (now 34, app.rs:3905), radius 6-8 (now 8), icon+label+count, selected
fill SELECTED, hover fill GREY4-role (now GREY4, app.rs:3907 - close), label 13px
(now 14 at app.rs:3914), counts 11px muted right. Section labels 10px muted if
Redal groups nav (e.g. no group needed for 3 items; storage footer only if data
exists - clips folder size is computable, optional).

### 2.6 States not in evidence - Redal-side spec (labelled decision, not Medal fact)

- Card hover: adopt - 1px GREY1-role stroke outside thumb+body (Redal already does
  thumb-only at app.rs:4047; extend to whole card), footer actions stay visible
  (Medal shows them always). No dark overlay dim observed; do not invent one.
- Card selected (grid): no Medal evidence; Redal current white 1.5px stroke
  expanded 2px (app.rs:4045) is a reasonable parity-console choice; verify against
  a live Medal capture before claiming parity (parent can screenshot it).
- Focus (keyboard): egui Sense::click() is focusable (Context7/docs.rs egui latest;
  Redal code already relies on Sense::click in clip_card app.rs:4013). Use the
  theme selection stroke; do not draw a custom ring until measured.
- Empty library: centred muted 13px line + secondary 11px hint (two lines max),
  vertically centred in content area. No Medal art to copy.
- No search results: same centre block, different first line (No clips match ...).
  Redal today conflates both into one label (app.rs:2931-2934) - split them.
- Loading thumb: flat GREY6-role rect, card radius (app.rs:4021 today, thumb only;
  extend to whole card surface so layout does not jump).
- Disabled buttons: theme inactive fill GREY4 with TEXT_MUTED text (Redal theme
  app.rs:4325). Medal disabled state unmeasured.
- Context menu on card: NOT in any screenshot. Do not invent items. If added,
  it is a Redal-only feature and must be labelled as such in acceptance shots.

## 3. Color and type roles

### 3.1 Grey ramp Medal actually uses (count: 8 neutral steps + white/black text)

Only the first three rows are sample-measured (reskin design doc L16-17); the rest
are visual estimates from the screenshots (+/- a few units per channel). There is
no pixel sampler in this session; a parent-side sample (any colour picker over the
PNGs) can firm these up in minutes. Roles, dark to light:

| role | hex | where seen | Redal constant |
|---|---|---|---|
| page black (library canvas) | ~#000000-#0A0A0A est, conflict: reskin doc says page bg #161617 | library canvas area, detail backdrop | GREY8 #161617 (app.rs:39) - keep, but flag: screenshot canvas reads blacker than sidebar by more than GREY8-vs-GREY7 gap. Verify by sampling before changing. |
| inspector/page #161617 | #161617 measured | detail inspector, editor background | GREY8 (app.rs:39) |
| sidebar/card surface | #1F1F20 measured | sidebar panel, card body, ad placeholder | GREY7 (app.rs:38) |
| raised chip/track | ~#242426 est | timeline track in Redal already; Medal chip fills read this | GREY6 (app.rs:37) |
| stroke/hairline | ~#2A2A2D est (reskin GREY4) | borders, dividers, pill outlines | GREY4 (app.rs:36) |
| selected row | #313131 measured | sidebar All row; also Redal selection fill | SELECTED (app.rs:44) |
| hover/open fill | ~#3D3D40 est | button hover role in Redal theme | GREY3 (app.rs:35) |
| secondary icon/text | ~#707074 est | nav icons unselected, section labels (darker end) | GREY1 (app.rs:34) - note GREY1..GREY8 numbering already skips 2 and 5; do not renumber. |
| muted text | ~#A3A3A3 est | meta lines, counts, hints | TEXT_MUTED (app.rs:48) |
| primary text / on-dark | #F2F2F2 est (reskin: white primary) | names, headings | TEXT_LIGHT / PRIMARY (app.rs:50/41) |

No new GREY constant is required; every observed role maps to an existing Redal
constant. If sampling shows the library canvas is pure #000000 distinct from
#161617, add PAGE_BLACK only then (do not pre-add).
Semantic (not chrome): RED #E33B57 role for Delete text (app.rs:51 RED matches);
Medal lime Post/Render and playhead green are BRAND, not adopted - map to PRIMARY
white fill + ON_ACCENT text (app.rs:41/47) per the monochrome decision (reskin
design doc L18-20). Auto-clip tag glyph colours (orange/purple) are Medal content,
not chrome - Redal uses TEXT_LIGHT text tags.

### 3.2 Type scale (snap all sizes to this)

Observed glyph sizes at 2560, snapped: 9 (ad labels - ignore), 10 (section labels,
ruler), 11 (meta, counts, badge, hints), 12 (buttons, tabs secondary, chips),
13 (card name, nav labels, inspector body), 14-15 (sidebar header), 19+ reserved
Redal headings (Redal sidebar title is 19 at app.rs:2056; Medal has no equivalent
in-page heading - do not add one to Library).
Weights: regular (meta/body), semibold/bold (card name, group day, active tab).
Redal: FontId::proportional(size) + RichText::strong() where needed; clip_card
name is currently 13 regular (app.rs:4032) - make it strong to match.
Badge format change: m:ss text at 11px (now 10px {:.1}s, app.rs:4025).

### 3.3 Radius scale

Card 8 (thumb top + body bottom flush), badge 5, pill chips 11 (half of 22px h),
buttons 6, title/quest boxes 8, dropdowns 6, filmstrip 4, player ~0-4.
Redal theme widget radius is already 8 (app.rs:4332); cards use 8 (app.rs:4018).
Use per-widget radius overrides, not a theme change.

## 4. Component specs

Reusable egui 0.38 building blocks, ALL already used in-tree (no API-from-memory
risk): allocate_exact_size + Sense::click (clip_card app.rs:4013), Painter
rect_filled/rect_stroke/text/galley (app.rs:4014-4049), Image::corner_radius +
paint_at (app.rs:4018,2999), ScrollArea::vertical().auto_shrink (app.rs:2940),
Panel::exact_size (app.rs:3568), Frame fill/corner_radius/inner_margin
(app.rs:3565,3893), Sense::click_and_drag + interact_pointer_pos + drag_started
(trim_timeline app.rs:3937-3951). One addition verified 2026-12-14 against
docs.rs egui 0.38.0 source: ScrollArea::scroll_bar_visibility(ScrollBarVisibility::
AlwaysHidden) exists in 0.38 (scroll_area.rs) - Context7 served latest-docs, docs.rs
0.38.0 source confirms the variant. Image::sense (latest docs) is NOT needed.

### 4.1 Clip card (variants: default / hover / selected / loading / no-thumb)

Geometry at content width Wc, cols n, gap g=15 (target), card_w=(Wc-(n-1)g)/n:
- thumb_h = card_w / 2.4 (panoramic crop) - implement as centre-crop: paint the
  texture into rect with UV crop centred vertically. egui Image supports
  .fit_to_exact_size? Not verified for 0.38 in this session - safer: compute a
  cropped texture rect via Image::new(...).paint_at with a UV sub-rect is not
  in-tree either. SAFEST in-tree approach: keep painting full texture into a
  16:9-clipped rect using painter with clipping (ui.clip_rect / painter clip) -
  painter.set_clip_rect is standard egui Painter API but NOT verified in-tree;
  implementer must compile-check and screenshot. Fallback if crop proves costly:
  keep 16:9 thumbs and record the deviation (still better than silent mismatch).
- Surface: one rounded rect radius 8 fill GREY7 behind thumb+body; thumb painted
  flush top (radius handled by painting thumb with corner_radius 8 then body rect
  overlapping its bottom 8px - or paint surface first, clip thumb).
- Badge: bottom-right inset 8/8, pad 6x3 (current app.rs:4026-4029 close),
  radius 5, black alpha 200, text 11px m:ss.
- Name: y thumb_bottom+10, x+12, 13px strong TEXT_LIGHT, truncate at card_w-24.
- Meta: y name_bottom+5, x+12, 11px TEXT_MUTED: state - size - date (Redal fields).
- Footer: hairline GREY4 at meta_bottom+10 full inner width; row h 28:
  left text-button 12px TEXT_LIGHT (own label e.g. Show in folder) with own icon,
  right icon-only button (own icon, e.g. open/edit) hit 28x28 at right inset 6.
  Whole card click opens detail EXCEPT buttons consume their clicks (test both).
- Hover: 1px GREY1 stroke outside whole card (extend app.rs:4047 from thumb).
- Selected: 1.5px PRIMARY stroke outside (app.rs:4045) - unverified vs Medal.
- Loading/no-thumb: surface GREY7 + inner thumb rect GREY6 radius 8 (app.rs:4021
  extended to card), no text dimming change. Duration badge only if duration known.

### 4.2 Nav row (sidebar)

h 30, radius 6, fill: selected SELECTED, hover GREY4-role, else transparent.
Icon (own glyph set) 14px at x+10 centred; label 13px at x+34; count 11px
TEXT_MUTED right-aligned inset 10 (only where a count exists). Text colour
TEXT_LIGHT both states (Medal selected row text stays white on #313131).

### 4.3 Search field

Header right cluster: count label 12px TEXT_MUTED, sort/filter icon button 24px,
then field w 170-200 h 24: magnifier glyph left inset 4, placeholder/hint 12px
TEXT_MUTED, underline 1px GREY4 (focused: PRIMARY_LIGHT-role), no box fill,
radius 0. Redal today: boxed TextEdit desired_width 200 (app.rs:2915-2919) -
restyle via Frame fill transparent + bottom stroke only, or custom paint; keep
singleline text state. Refresh: icon-only button 24px left of search (own icon),
tooltip with Redal label. Filters row left: only buttons backed by real filters;
otherwise leave the space empty (do not fake Medal dropdowns).

### 4.4 Detail header/actions (overlay form)

Layout inside central panel when Page::Detail (no egui Window needed - same
screenshot geometry, simpler state): horizontal split [player block flex] [inspector
520px * (window_w/2560) clamped 400-560]. Backdrop dim: paint black-alpha rect over
library before detail content if detail remains a page swap - page-swap without dim
is an accepted deviation IF the split geometry matches; record it.
- Player block: image 16:9 width = block width, radius 4 (Image::corner_radius(4)
  paint_at, in-tree pattern app.rs:2999 but radius 10 today at detail - change to 4).
- Ruler: painted row: labels m:ss 11px TEXT_MUTED, choose label step from
  {1,2,5,10}s so ~10-14 labels across; ticks 4px GREY1.
- Filmstrip: h 34 radius 4, GREY6 base, repeated stills (first frame tiled or real
  thumbs if cached), white 2px end caps, playhead white 2px at trim_start/duration.
  Click/drag on ruler+filmstrip = move playhead (Sense::click_and_drag, in-tree
  pattern app.rs:3937). Without playback this moves the shown still only if a
  frame-at-time decoder exists - it does not (shell doc); so filmstrip is
  navigational chrome for trim_start, labelled in acceptance as such.
- Buttons under player: h 26 radius 6, GREY6 fill + GREY4 stroke (Frame), 12px:
  Open in Editor (PRIMARY fill? Medal: raised grey. Redal primary-role: keep
  PRIMARY for the one main action per monochrome map, geometry identical) and
  secondary (Show in folder) raised grey.
- Inspector: sections as 2.3 minus ad/quest/mobile slots. Title box = rename
  TextEdit inside bordered Frame radius 8 h 56 (now a bare 220px field at
  app.rs:3007 - restyle into the box; Rename button becomes the footer primary
  or a small button inside box right). Meta line: date - duration m:ss - size,
  12px TEXT_MUTED (Redal fields only). FILE LOCATION rows: On Device row with
  chevron = Show in folder action (app.rs:3021 today, restyle to row). Footer:
  Delete left red text (two-step arm keeps Redal text change, app.rs:3024-3029,
  restyle as text button h 32), primary right 32px radius 6 PRIMARY (own label,
  e.g. Open in Editor moved here OR keep under player - pick one, not both).
- Prev/next: chevron text buttons at player sides (own icons), step selection
  through library_entries order, clamped. Close X button top-right of inspector;
  Esc/Back returns to Library (Redal Back button app.rs:2984 replaced by X+chevrons
  geometry; keep a text Back for discoverability at player block top-left? Medal
  has none visible - the overlay close is the way back. Redal: X only + Esc.)

### 4.5 Editor timeline

Panel: Frame fill GREY7-role? (Medal reads page-grey; use GREY8 fill + top hairline
GREY4, radius 8) inner margin 12.
- Toolbar h 32: left own-tool icons (trim mode indicator only - no fake tools),
  centre transport (play/stop glyphs DISABLED-looking or omitted - Redal has no
  playback; draw timecode strong 11px only: start / duration), right zoom icons
  omitted unless implemented.
- Ruler: repaint trim_timeline (app.rs:3936-3989) to add: per-second labels
  (step chosen for ~26 labels max: 1s if duration<=35, else 2/5/10s), 10px
  TEXT_MUTED, minor ticks.
- Track: current track h 20 radius 6 GREY4 (app.rs:3952-3957) becomes filmstrip
  h 32 radius 4 GREY6 with tiled still(s); selected span overlay PRIMARY_DIM
  alpha (app.rs:3959-3963 keep colour, use alpha ~90); handles: white bars w 3
  extending 6px above/below track (app.rs:3964-3967 close - extend to track h+12
  already). Drag logic (time_at_x/move_trim app.rs:3920-3933) unchanged.
- Numeric fields + Trim/Export row stays (app.rs:3080-3093) but moves INTO the
  timeline panel bottom row; Trim PRIMARY 120x32 (already), Export raised.
- Player above: width per 2.4 rule (now max 820 at app.rs:3061 - remove cap,
  centre). Radius 4.

## 5. Delta list (Redal now vs Medal)

Size: S = <1 day, M = 1-3 days, L = >3 days / touches state or data. Lines are
ObsLite/src/app.rs unless noted.

| # | Redal now (file:line) | Medal (evidence) | change needed | size |
|---|---|---|---|---|
| D1 | Single 210px sidebar panel, no rail (3564-3569); central margins 24/18 (3571) | 48px icon rail + ~282px panel = 330px left chrome (13% W); page starts at panel edge (library shot) | Add rail (own icons) + widen panel to ~282 at 2560 (scale: rail 1.9% W, panel 11% W, min sizes for small windows TBD by screenshot) | L |
| D2 | Card thumb 16:9, no crop (4015, 2938 card_h) | Thumb ~2.4:1 panoramic crop of 16:9 source (library shot, 348x145 est) | Centre-crop thumbs vertically; card_h = card_w/2.4 + body 85 | M |
| D3 | Borderless card on page bg; name+size only; total +46px text (2938, 4031-4043) | Unified GREY7 card surface radius 8, thumb flush, name+meta+always-visible footer row, body ~85px (library shot) | Paint card surface + body padding 12 + meta composite + footer hairline/row with 2 own actions | L |
| D4 | Badge {:.1}s 10px (4025) | Badge m:ss 11px, inset 8 (library shot) | Format duration m:ss, size 11, inset 8 | S |
| D5 | Flat grid, chunks only (2943-2953); header = heading+count left, Refresh btn + boxed search right 200px (2908-2921) | Group headers (day+game) in scroll; Filters left, count+sort+underline search right, no in-page heading (library shot) | Group by date (+game label if data has it); rebuild header cluster; restyle search underline | M (L if ClipInfo lacks date/game - check library scan fields first) |
| D6 | Columns clamp(2,6) from 240px min, gap 18 (2935-2937) | 6 cols at 2560, card 348, gap ~15 | gap 15; min card 300; keep col formula, verify at 1920/1366 by screenshot | S |
| D7 | Name 13 regular; hover/selected stroke thumb only (4032, 4044-4048) | Name ~13 semibold; hover/selected in Medal UNMEASURED | Name strong; extend strokes to whole card; capture Medal hover+selected live before claiming parity | S |
| D8 | Text-only nav rows h34 r8, 14px, no icon/count (3904-3918, 2059-2072); bottom two full-width 32px buttons + version (2073-2085) | Icon+label+count rows h~30 r6, section labels, storage footer w/ progress (library shot) | Icon+count rows h30 13px; optional storage footer if clips size computed; keep Redal items | M |
| D9 | Detail = full page swap, Back btn, heading, picture max820 r10, bare rename field 220, buttons 180/170/150x34 (2977-3039) | Overlay: player 62% W left + 520px inspector right, tabs, title box, section rows, pinned footer, chevrons, close X (detail shots x2) | Split layout in central panel; inspector sections (Redal fields only); rename into title box; footer Delete-text + primary; chevrons step clips | L |
| D10 | No detail timeline at all | Ruler (step adapts 2s/5s) + filmstrip h34 + playhead + hint line (detail shots) | Painted ruler+filmstrip under player still; click sets trim/playhead position (no playback claim) | M |
| D11 | Editor: picture max820 (3061), trim_timeline h64 track20 no ruler no filmstrip (3936-3989), DragValues+buttons below (3080-3093) | Centred player ~1480px, bottom panel: toolbar+timecode, per-second ruler, filmstrip h32, tool rail left (editor shot) | Full-width timeline panel w/ ruler labels + filmstrip track under existing drag logic; centre player; reduced own tool rail or none | L |
| D12 | ScrollArea default scrollbar (2940) | No scrollbar visible (library+detail shots) | scroll_bar_visibility(AlwaysHidden) - verified in egui 0.38.0 docs.rs source | S |
| D13 | Empty and no-results conflated, one muted label top-left (2931-2934) | Unmeasured in Medal | Centred two-line empty vs no-results (Redal-side spec 2.6) | S |
| D14 | Top menu bar + status bar GREY8 symmetric 16/6 (3558-3563) | ~44px top bar language (all shots) | Match height/radius only; keep Redal menu items (no promo pill/avatar copy) | S |
| D15 | Hover tooltip = filename (4049) | No tooltip evidence | Keep (Redal-only aid) or drop; not a parity item | S |

## 6. Build order (vertical slices, each screenshot-verifiable)

1. Shell geometry (D1+D14): rail + panel width + row geometry (D8 partially).
   Shot: Library at 2560x1440 and 1920x1080, empty-ish library OK.
2. Grid maths (D6+D4): gap/min-card/badge format. Shot: same window, 12+ clips, 6 cols at 2560.
3. Card surface (D2+D3+D7): crop, surface, meta, footer, whole-card strokes.
   REQUIRES the pixel-sample verification of thumb aspect + canvas black first
   (parent runs any sampler; 5 minutes). Shot: grid close-up equivalent (full window).
4. Grouped library + header (D5): groups if data allows, underline search, icon refresh.
   Shots: groups visible; search filter active; no-results state.
5. Detail overlay split (D9+D10): player block + inspector skeleton + footer + chevrons,
   then ruler/filmstrip. Shots: detail at 2560 and 1920, long (54s) and short (5s) clips.
6. Editor panel (D11): centred player + timeline panel with ruler/filmstrip reusing
   existing drag maths/tests. Shot: editor at 2560, trim range mid-clip (handles visible).
7. Polish states (D7/D12/D13/D15): hidden scrollbar, empty/no-results, loading card.
   Shots per acceptance list. Medal hover/selected live capture by parent if parity
   claim is wanted for those two states.

## 7. Acceptance checklist (exact screenshots implementer must capture)

Window sizes refer to the app window outer size; capture full-window PNGs, no cropping.

1. Library, 2560x1440, >=18 clips with known durations/sizes/dates (incl. one >10min
   for m:ss badge), thumbnails loaded: proves 6 cols, card 348/gap15, 2.4 thumb,
   badge m:ss bottom-right, unified surface, meta+footer rows, group headers.
2. Library, 1920x1080, same clip set: record column count + card width (proves the
   responsive rule; no Medal claim needed, Redal-internal consistency).
3. Library, 1366x768, same set: columns/card width + header cluster does not overlap.
4. Library hover: pointer over a middle card (footer buttons visible, stroke state).
5. Library selected: the selected/opened card state if grid selection is kept
   (if click opens detail immediately, capture the card under cursor instead and
   note selection does not persist in grid - decide in slice 3).
6. Library search active: query matching 2 of the clips (underline search, counts).
7. Library no-results: query matching 0 (centred no-results block).
8. Library empty: empty clips folder (centred empty block, sidebar storage footer sane).
9. Library loading: cold start capture within ~1s of opening (placeholder cards,
   no layout jump vs shot 1 geometry).
10. Detail, 2560x1440, medium clip (~30s): player 16:9 left, inspector right ~520,
    ruler step + filmstrip, footer Delete + primary, chevrons, close X.
11. Detail, 2560x1440, long clip (>=5min) + short clip (<=5s): ruler label steps adapt.
12. Detail, 1920x1080, medium clip: split proportions hold (inspector clamp).
13. Detail delete-arm state: Delete clicked once (confirm label visible, nothing deleted).
14. Editor, 2560x1440, ~30s clip, trim range set to middle third: handles on
    filmstrip, ruler labels, timecode/fields agree, Trim/Export enabled.
15. Editor, 1920x1080: player centred, timeline panel full width, no overlap.
16. Editor no-duration clip (if constructible): muted message state, no panic.
17. Sidebar/shell: Home + Library + Record pages at 2560 showing rail/panel/nav
    selection states (selected row grey, hover row if capturable).
18. Keyboard: Tab focus into search field (focus underline state) and Esc from detail.

Parity claim rule: shots 1,10,14 are THE parity shots (compare side-by-side with
replica/screens originals). Hover/selected/context-menu parity must NOT be claimed
until a live Medal capture of those states exists.

## 8. egui 0.38 verification notes

- Project pins eframe/egui 0.38.0 (ObsLite/Cargo.toml:13).
- Context7 (/websites/rs_egui_egui) has NO indexed 0.38 docs and served latest;
  docs.rs egui 0.38.0 source was used to confirm ScrollBarVisibility::
  AlwaysHidden + ScrollArea::scroll_bar_visibility exist in 0.38.
- Everything else recommended (Image::corner_radius/paint_at, allocate_exact_size,
  Sense::click/click_and_drag, Painter rects/text, Frame, Panel::exact_size,
  ScrollArea auto_shrink) is already compiled in-tree at the lines cited - zero
  new-API risk. Thumbnail centre-crop is the ONLY unverified technique: implementer
  picks clip-rect painting or UV crop, compile-checks, and proves it with shot 1.
- No mslearn lookup was needed (pure egui layout, no Win32).

## 9. Risks / unverified

- Thumb aspect 2.4:1 is a visual estimate (+/-0.15). If a pixel sample shows 16:9
  with letterboxing or 21:9, D2/D3 heights change. Sample before slice 3.
- Library canvas black vs #161617 conflict (reskin doc measured #161617 page;
  screenshot reads near-black). Sample decides whether GREY8 stays or a true
  black page token is added. Do not change tokens on visual impression alone.
- Editor/detail PNG sizes assumed 2560x1440 (only library + ace are documented).
  Ratios used are size-independent, so impact is limited to absolute px columns.
- All positions +/-8px at 2560W (visual estimation, no sampler tool in session).
- Medal hover, grid-selected, context menu, focus ring, empty/loading states:
  NOT captured - spec marks these Redal-side decisions, not Medal facts.
- Responsive breakpoints unmeasured (single width). Slice 2 shots establish
  Redal behaviour; Medal parity at other widths is unknown.
- Grouping (D5) depends on ClipInfo carrying date (+game?) - implementer checks
  redal-clips library scan fields first; if game is absent, group by day only
  and drop the muted game label rather than inventing data.
- Detail-as-overlay vs page-swap: spec tolerates page-swap-with-matching-split
  geometry; a true dimmed backdrop needs paint-order work in ui() (app.rs:3546)
  and is optional polish after slice 5 shots pass.
