# Auto-clipping for Valorant — research and implementation recommendation

Date: 2026-12-14. Status: research only, no code. Auto-clip is **not** in Redal v1's frozen
scope (plan v4); this doc decides *how* we would build it when scheduled. Sources are linked
inline; vendor/competitor claims are labeled as such. Unknowns are marked unknown.

## TL;DR recommendation

Detect events from the signals the player already sees and hears — **killfeed/HUD vision on the
preview frames we already produce, fused with per-app audio cue timing** — feed a per-round
state machine, and on a confirmed event save a timestamped slice out of the replay ring we
already keep. No Riot API, no game memory, no injection, no internal-client endpoints.

This is the same signal class every shipping third-party implementation we found uses:
Clutch Cut samples the kill-feed region at 4 fps plus audio spikes and scores ACE/4K/clutch;
valoscribe parses killfeed/score/spike via OCR + templates; Eklipse/DOR/FragCut do
killfeed + audio analysis on recordings/VODs. Medal's own wording is that it "listens to the
game's own match data or replay system" (their mechanism is proprietary — unknown), while its
Vanguard FAQ claims standard Windows graphics capture and no memory reads.

## Event catalogue (what to save, and what observable signal proves it)

Medal's Valorant auto-clip list (medal.tv/developer/valorant, fetched 2026-12-14): Kill, 2K,
3K, 4K, Ace, Death, Assist, Knife Kill, First Blood, Clutch, Thrifty, Flawless.

| Event | Primary signal (our lanes) | Confidence plan |
|---|---|---|
| Kill | New killfeed row with our highlight; kill-confirm SFX onset | High — two independent lanes |
| 2K/3K/4K/Ace | Kill counter increments within one round (state machine) | High once Kill is solid |
| First Blood | First killfeed row of the round | High |
| Knife Kill | Kill row whose weapon icon is melee (template, rightmost cell) | Medium — icon template per patch |
| Death | Killfeed row where victim = us; death-state screen/audio | Medium — victim identity needs row parsing or death-screen template |
| Assist | Not clearly shown in killfeed | Low in v1 — defer; Medal gets it from match data we don't have |
| Clutch | Round won while state machine believes only we were alive (teammate-death rows counted) | Medium-low v1; needs roster/alive tracking from killfeed + round banner |
| Thrifty / Flawless | Round-won banner + team-death count that round (0 deaths = flawless-class) | Medium v1 approximations; exact Medal definitions come from match data (unknown to us) |

## Options considered and rejected (with evidence)

### A. Riot Live Client Data API (`127.0.0.1:2999/liveclientdata/...`) — does not exist for Valorant

The LCD API is documented by Riot only under League of Legends (developer.riotgames.com/docs/lol,
"Game Client API" / Live Client Data API). A Riot developer-relations feature request (#618)
asks for Valorant support precisely because "currently, the API supports only LOL". There is no
official Valorant LCD endpoint list to build on. **Rejected: nothing to call.**

### B. Official Riot API match data / timeline — no timeline, no consumer access

The official Valorant API surface is exactly VAL-CONTENT-V1, VAL-MATCH-V1 (match by id,
matchlists by puuid, recent matches by queue), VAL-RANKED-V1, VAL-STATUS-V1
(developer.riotgames.com/docs/valorant). There is **no timeline endpoint** for Valorant (unlike
LoL match-v5). Access is production-key only: "Personal keys and developer keys do not have
access to the VALORANT API" (Riot API launch post), gated behind application/pitch approval,
and the data is post-match aggregates — no per-kill timestamps to cut clips with anyway.
**Rejected: no event timestamps, no consumer key.**

### C. Internal client endpoints (RSO/pd/glz, lockfile tokens) — unofficial, fragile, grey

Community docs (techchrism/valorant-api-docs, valdocs) document the endpoints the Valorant
client itself uses internally, with their own warning: "not officially supported". Reaching
them means obtaining the client's session/RSO credentials from the local machine — credential
handling we should not build a product on, and Riot's direction of travel is against it
(see D). **Rejected on policy-risk and breakage grounds, not capability grounds.**

### D. Reading game memory — explicitly blocked now

Riot support notice (official): starting **October 6, 2026**, Riot "will begin proactively
preventing game memory access by default for all unknown third-party applications, for all
titles, including League, TFT, and VALORANT"; known/approved tools get until April 2027 to
migrate to official APIs; the change "does not result in bans by itself — it just blocks
unauthorized tools". Memory reading is also against our own rules (no hooking/injection).
**Rejected outright.**

### E. Input automation / macros keyed to game events

Riot's third-party policy treats automated actions responding to in-game events as scripting;
recent enforcement (Patch 13.05, Sep 2026) penalizes instalock/stream-sniping tools. Our
detector must never synthesize input — it only observes and saves files. **Rejected as a
class; the recommended design touches no input path.**

## The two lanes that work (and why they fit our engine)

### Lane 1 — Vision on preview frames (killfeed + banners)

Our capture session already produces downscaled CPU preview pictures at `preview_fps`
(default 5) for the UI (`win/capture.rs` → `shared.preview`). The detector polls the newest
preview picture (seq-checked, exactly like the UI preview) at ~5 Hz — the same sampling
Clutch Cut uses ("samples the kill-feed region 4 times per second, tracks your highlighted
kill rows"). No extra capture, no hot-path readback: the frames already exist.

What to parse, in order of value:

1. **Killfeed rows (top-right).** New row appears → kill event candidate. Our kills are the
   highlighted rows (Clutch Cut's approach: track highlighted rows). Row count delta per round
   drives 2K/3K/4K/Ace; first row of a round = First Blood; weapon-icon cell = Knife Kill.
2. **Center banners.** Kill-confirm banner text/sprite center-screen; round-end banner for
   round-boundary reset (also drives Clutch/Flawless approximations).
3. **Score/timer (top-center).** Score change is the most robust round-boundary signal;
   OCR/template on two digit cells. Also gates "in match" state (menus/replays excluded).

Unknowns to measure in the spike, not guess: exact killfeed geometry per resolution/UI-scale
(our rig is 2560×1440; normalize by fraction, verify at 1080p), highlight-row appearance across
colorblind settings, fade timing (~seconds — must sample before rows expire; 5 Hz is ample),
and template stability across patches. Agent-name OCR (victim/killer identity) is phase 2 —
v1 needs only *count + highlight*, which is why Death/Assist/Clutch are ranked lower above.

### Lane 2 — Audio cues on the per-app channel (timing + streak pitch)

Valorant's kill-confirm SFX plays on every elimination you get, and the streak pitches rise
with consecutive kills (a public userscript recreating the packs documents the 5-step rising
sequence; Clutch Cut independently uses "audio spikes" as its second signal). Round-win stings,
spike-plant voice + beeps, and defuse clicks are similarly distinctive.

Our advantage: the mixer already taps **per-app WASAPI audio for Valorant alone** (no Discord,
no voice chat mixed in), timestamped on the same QPC clock as the video packets
(`media.rs` Packet.time, 100 ns units). Audio gives millisecond event timing to refine the
vision lane's 200 ms quantization, and the rising-pitch streak count cross-checks the kill
counter. Implementation: bounded PCM tap off the mixer input → onset detection (energy +
spectral flux) → correlation against short reference templates recorded in the practice range.
Templates are recorded by *us* from the range; no assets are extracted from the game.

### Fusion (why two lanes, not one)

Vision alone: strong identity (highlighted row = ours), weak timing (≤200 ms at 5 fps).
Audio alone: strong timing + streak count, weak identity (teammate kills also make sounds
in the mix — kill SFX for *your* kills is distinct, but table stakes: gunfire is not).
Rule: a Kill event fires when a highlighted killfeed row appears **and** a kill-confirm onset
lands within ±300 ms; event time = audio onset. Audio-only candidates are logged at debug
level for tuning, never saved in v1. This kills the two classic false-positive classes:
teammate kills (vision vetoes) and menu/replay killfeed replays (in-match gate vetoes).

## Architecture on our engine

```
capture session (shared.preview @ preview_fps, shared.clock QPC)
        │
        ├─► preview pictures ──► ValorantDetector (thread)
        │                          ├─ KillfeedParser (row delta + highlight)
        │                          ├─ Banner/Score templates (round state)
        │                          └─ RoundStateMachine (counts, alive est.)
        └─► per-app PCM tap ───► AudioCueDetector (onset + pitch class)
                                          │
                              fused GameEvent { kind, t_qpc }
                                          │
                              ClipSaver: Outputs::replay_range(t-pre, t+post)
                                          │  (new API next to media.rs replay())
                                          ▼
                              clips folder: "Ace 2026-12-14 21-03-11.mp4"
```

Integration points, concretely:

- **`Outputs::replay_range(start, end)`** in `media.rs`: today `replay()` copies the whole
  ring. Range variant: snap start back to the last keyframe ≤ start (ring already starts on a
  keyframe), take packets with `time <= end`, save via the existing `Replay::save` path with
  the same rebasing. Bounded by the ring byte cap we added — a 600 s/32 Mbit/s ring holds
  ~2.4 GB worst case; auto-clip pre-roll needs only ~weight of defaults below.
- **Clip windows (defaults, tunable):** event at T → save [T−12 s, T+4 s] for Kill/Death;
  multi-kill milestones (2K…Ace) save one clip per milestone at the milestone kill, same
  window — dedupe: if a milestone clip was saved <10 s ago, extend instead of replacing.
  (Competitors converge here: Medal wraps the event moment; DOR defaults 30 s ending 3 s
  after the event.)
- **Game gating:** detector thread runs only when (a) a Valorant window/process is detected
  (process-name poll, 1 Hz, zero game interaction) **and** (b) in-match HUD state is seen
  (score/timer cells valid). Otherwise it sleeps — zero idle cost outside Valorant, which
  protects our near-zero idle rule for the always-on recorder.
- **Preview fps bump:** auto-clip needs ≥5 fps sampling; if the user lowered preview fps,
  raise the *detector's* tap rate only while Valorant is in-match (separate counter on the
  same preview producer), restore after. Measure the CPU delta; our busy-screen number is
  already 9.6 % encoding — detection must stay in the noise (region crops of an already
  downscaled frame are microseconds of CPU at 5 Hz).
- **Settings (Redal UI, when library lands):** per-event toggles (Kill/2K+ /Ace on; Death/
  Assist/Clutch off by default), pre/post seconds, "only while Valorant is open" is implicit.
  Metalist: also expose a **detector debug overlay/log** (events seen/rejected with reason) —
  calibration without guesswork.
- **Naming/metadata:** `{Event} {YYYY-MM-DD HH-MM-SS}.mp4` (Medal-style, library-sortable);
  event kind + confidence recorded in a sidecar JSON only if/when the library indexes it —
  v1 needs no sidecar, filename is the index (folder-is-truth rule).

## Compliance position (why this design is the safe one)

- **Observation only.** Screen capture (WGC/DXGI, the OBS/Medal class) + the game's own audio
  output. No memory access (Riot blocks it for unknown apps from Oct 6, 2026 anyway), no
  injection, no input synthesis, no internal endpoints, no Riot API keys.
- **No real-time advantage.** Riot's Valorant game policy lists as unapproved: "in-game apps
  and overlays that include any real-time data that would improve a player's performance
  immediately… vs altering it upon reflection" and overlays blocking the map. Auto-clipping
  is post-hoc reflection tooling (approved class: training/reflection, live-stream assist
  with opt-in); we render no overlay, show no spike timer, no enemy/ult data — the detector
  consumes only what is already on the player's own screen and acts after the event.
- Medal's Vanguard FAQ makes the same claim for its Valorant clipping ("standard Windows
  graphics capture… doesn't read or change Valorant's memory") — vendor claim, but consistent
  with the policy text above.
- **Opt-in by construction:** only the local player's own session is analyzed; nothing about
  other players is identified/stored in v1 (no OCR of names, no uploads). If we ever mention
  VALORANT in UI/marketing, use Riot's not-endorsed boilerplate from the developer policy.

## Spike plan (before any product code)

1. **Range session (bots):** launch Valorant practice range on this rig; run `redal.exe`
   capturing; dump preview frames + per-app PCM to a bench folder with QPC timestamps.
   Manually label 20 kills. Measure: killfeed geometry/highlight at 2560×1440, kill-confirm
   waveform + pitch steps, onset sharpness.
2. **Offline detector prototype (Python bench script):** row-delta + highlight heuristic on
   dumped frames; onset detector on dumped PCM; fuse. Targets: precision ≥95 %, recall ≥95 %
   on range data, event-time error ≤150 ms vs audio onset.
3. **Deathmatch + custom 5v5 bots:** multi-kill grouping, round resets, death detection.
   Re-measure at 1080p (render scale) for geometry normalization.
4. **Live integration test:** `replay_range` save on fused events from the running recorder;
   verify clip windows (keyframe-first, decode clean, event lands at expected offset),
   false-positive audit from the debug log over one full match.
5. Only then: productize settings/UI. Assist/Clutch/Thrifty exactness stays best-effort
   until identity OCR (phase 2) — do not promise Medal parity on those three.

## Open questions

- Medal's exact Valorant data source (partnership? replay system? vision?) — proprietary, unknown; irrelevant to our design decision.
- Killfeed highlight appearance under colorblind/high-contrast settings; HUD scale settings change geometry — spike must sweep them.
- Audio template drift across patches/volume settings; kill-confirm audibility when game volume low or SFX muted (vision lane must stand alone gracefully).
- Does Riot's LCD ever come to Valorant? If it does, revisit — an official event stream would replace Lane 1/2 fusion for kills.

## Sources

- Riot Developer Portal — Valorant APIs (VAL-CONTENT/MATCH/RANKED/STATUS only): https://developer.riotgames.com/docs/valorant
- Riot Developer Portal — Valorant Game Policy (approved opt-in vs unapproved real-time overlays): https://developer.riotgames.com/docs/valorant#game-policy
- Riot DevRel — VALORANT API Launch and Policies (production keys only): https://www.riotgames.com/en/DevRel/valorant-api-launch
- Riot Support — Game Memory Access Removed for Third Party Apps (Oct 6, 2026 block): https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps
- Riot DevRel issue #618 — Live Client Data API feature request for Valorant ("currently only LOL"): https://github.com/RiotGames/developer-relations/issues/618
- Riot Developer Portal — League Live Client Data API (the 2999 endpoints, LoL-only): https://developer.riotgames.com/docs/lol
- Medal — How to Clip Valorant (event list; Vanguard FAQ): https://medal.tv/developer/valorant
- Medal — Auto Clipping: How It Works ("listens to the game's own match data or replay system"): https://medal.tv/auto-clipping
- Clutch Cut (GitHub) — kill-feed sampling 4 fps + audio spikes, ACE/4K/clutch scoring: https://github.com/AutocratMinaret/valorant-ai-clip-editor
- valoscribe (GitHub) — CV/OCR killfeed/score/spike parsing from footage: https://github.com/divijj/valoscribe
- DOR — auto-clip detection explainer (event signals, highlight windows): https://clip.dor.gg/en/blog/auto-clip-detection-explained
- Overwolf — Riot Games compliance (Valorant app approval, spike-timer ban): https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games
- Community internal-API docs (rejected option C, for the record): https://techchrism.github.io/valorant-api-docs/

---

## Addendum 2026-12-14 (deep-research v2: GitHub + Reddit, Agent Reach)

Full structured pass: `valorant-auto-clipping/report.md` (12 items, generated from
`valorant-auto-clipping/results/*.json`, validator 12/12 PASS). Research method: Weizhena
deep-research skill (installed) + Agent Reach 1.6.2 (installed; Reddit search via public-web
backend works, direct post reads are 403-blocked by Reddit network security on this network).

Corrections and new evidence over the v1 body above:

- **Segra's ValorantIntegration is implemented but compiled out at HEAD** (`Segra.csproj`
  `<Compile Remove>`, README omits Valorant from auto-highlights) — v1 readers should not cite
  Segra as a shipped Valorant detector. The code remains the best public algorithm spec
  (yellow portrait-edge color test, red/teal victim name-box, 4-poll confirmation, `KILLED BY`
  OCR death confirmation, `ShooterGame.log` menu gating, −0.3 s compensation).
- **Clutch Cut source discrepancy:** search-indexed README content existed at first fetch,
  direct repo check returned 404 the same day. Treat Clutch Cut as dead/unverified.
- **Clipit (MIT, Rust)** is the closest shipped analogue: 4 fps branched 770×290 killfeed
  corner from its own WGC capture (~0.5 ms/frame claimed), yellow-edge identity, round-end
  +40 s deferred save (3K close-together streaks; 4K/Ace whole-round), tunings on 40 clips.
- **OwnClips:** yellow-outline kill/death/**assist** markers with a user-calibratable killfeed
  box; match boundaries from game-provided log info. Assist may be detectable after all —
  verify in spike (v1 ranked it low).
- **Aditor (GPL-3.0):** no-ML pixel detection at 4 fps evaluation, scoreboard-digit round
  state, **published accuracy reports** and resource measurements; it rejected an
  audio-fingerprint experiment — evidence against our audio-template lane as primary
  (keep audio as timing refinement only, or drop it).
- **Momento** reads the on-screen killfeed afterwards for Valorant ("no API"), shipped as
  beta/off-by-default with approximate context — second shipped confirmation of Lane 1.
- **Reddit (via Agent Reach public-web search):** Medal staff confirms multikill clips
  finalize after round/match end, detection breaks on Valorant patches until Medal updates,
  and streamer mode/aspect ratio affect detection — patch fragility + silent failure are the
  operational risks to design for (debug log, manual-clip fallback always available).
- **Overwolf GEP** remains the structured-event benchmark (kill_feed with attacker/victim/
  weapon/headshot/assists, round_phase, scoreboard alive states) behind Riot+Overwolf approval.

Net effect on the recommendation: unchanged lane choice, sharpened constants — sample the
corner at ~4 Hz, yellow-border identity, 4-poll confirmation, round-end deferred save,
scoreboard digits for round state, audio demoted to optional timing refinement.

**WatchDog (thrtn70/WatchDog, GPL-2.0, WPF + embedded libobs, 5★) — the local-API lane,
read at source 2026-12-14:** detects Valorant events by diffing Riot Client local-API state
snapshots (lockfile port + `riot:` password, WebSocket with `/chat/v4/presences` 1 s polling
fallback): kills ↑ = Kill, roundKills ≥5 = Ace (priority over Multikill ≥3), health →0 = Death,
spikePlanted ↑ = BombPlant, roundPhase →end + score Δ = RoundWin/Loss, matchPhase completed =
MatchWin/Loss; clips save after a configurable post-event delay with cooldown. Three cautions
before treating it as proven: (1) its parser expects flat/nested fields (`kills`, `health`,
`roundKills`, `spikePlanted`) that match **no documented** Riot presence/LCD shape — tests use
hand-written synthetic JSON, no captured real payload fixture exists in the repo; (2) assists
are parsed but never emitted; (3) the League Client API is documented by Riot as not officially
supported for third-party use. Verdict for Redal: adopt its save policy (delay + cooldown +
per-type toggles) and product shape (session library/editor/share), reject the lockfile-API
detection lane — pixel lane stays primary. Full item JSON: `valorant-auto-clipping/results/WatchDog.json`.

### Hybrid design (decided 2026-12-14): yellow-border primary + experimental lockfile API

Yes — the two lanes compose cleanly because they fail in opposite ways (vision: geometry/
patch-fragile, always available from our own frames; API: schema-fragile, exact counters
*if* the fields exist). Structure:

- **Vision lane (authoritative, ships first):** 4 Hz killfeed-corner sampling from preview
  frames, yellow-border identity, entry-lifecycle dedup, 4-poll confirmation. Saves clips
  on its own. This lane alone must pass the spike accuracy gate.
- **Lockfile API lane (experimental, off by default):** Settings > Auto Clip >
  "Experimental: Riot Client API" toggle with warning text (unofficial local API, may
  break, local-only). Roles in order: (1) match/menu gating corroboration, (2) round/score
  state if the payload actually carries it, (3) kill/death counters **only for fields
  observed in a runtime schema probe** (see spike step 0). API-only events are logged/
  bookmarked, never sole-trigger a save in v1.
- **Fusion:** vision event + API counter increment within ±1 s = high confidence (same
  save, tagged); vision-only = save (primary path); API-only = debug log until the schema
  probe proves the fields on the user's client, then optionally save tagged experimental.
- **Security rules (non-negotiable):** read lockfile at connect time only; password held
  in memory only, never persisted, never logged; Basic auth only to the lockfile's
  loopback port; TLS errors tolerated only for chain/name-mismatch on 127.0.0.1/localhost
  (any other TLS error = fail closed); 1 MB websocket message cap (WatchDog's pattern);
  no external network; lane auto-disables with a status reason on 401/schema mismatch/
  client absence — vision continues unaffected.
- **Spike order:** (0) API schema probe with Riot Client running — dump payload *keys only*
  (values redacted) from presences/session endpoints on this rig; this settles whether
  kills/health/roundKills fields exist at all before any detector code trusts them.
  Lockfile verified present on this rig 2026-12-14 (client not running at check time).
  (1) Vision range spike as planned. (2) Fusion only if both lanes pass individually.
