# Brand: Redal

Angle (from `fixes.md`, replica-entrepreneur): for low-end-PC gamers who find OBS Studio too heavy to configure, Redal records in one press like ObsLite — and then actually does something with the clip: library, trim, ≤10 MB export. Nothing launches under the original's identity, name shape, or colour family.

## Step 1: the name

The project is already named **Redal** (AGENTS.md, in use since the probe). Per the skill, the full exercise was run anyway and Redal had to survive it against fresh candidates:

20 candidates by style — descriptive: ClipVault, Framegrab, Highlightage; compound: Clipforge, Snaplane, Replayden, Clipbay; invented: Redal, Velmora, Kastrel, Ostrel, Pellum; metaphor: Lodestar, Kestrel, Beaconcut, Tidemark; verb: Grab, Snatch, Pinclip; -ly forms (cut on sight): Cliply, Recly.

Cut to 5 with the skill's filters (not confusingly similar in sound/look/meaning to ObsLite, OBS Studio, Bandicam, ShareX, or Xbox Game Bar; short; spellable after hearing it once; no awkward meaning in a big language; says or at least doesn't fight the angle): **Redal** (invented, 5 letters, no shared sound/shape with the original, already the working name in code and docs), Clipforge (clear but generic-compound, crowded field), Velmora (invented, soft, says nothing about clips), Snaplane (descriptive, pleasant, second choice), Kestrel (metaphor, sharp, fights the calm-technical voice). **Decision: keep Redal.** No pun on the original's name, no "-ly" twin, no OBS substring.

## Step 2: the checks — to run, not assumed

Screening only, never legal clearance; a trademark lawyer does the real search before money is spent on the name. Status as of 2026-12-14: **none run yet** for any finalist.

| check | where | Redal | Clipforge | Velmora | Snaplane | Kestrel |
| --- | --- | --- | --- | --- | --- | --- |
| US trademark (classes 9/42) | tmsearch.uspto.gov | to run | to run | to run | to run | to run |
| EU trademark | euipo.europa.eu eSearch / TMview | to run | to run | to run | to run | to run |
| Canada | ised-isde.canada.ca | to run | to run | to run | to run | to run |
| Global | WIPO Global Brand Database | to run | to run | to run | to run | to run |
| Domain (.com/.app/.dev/.gg) | whois / registrar search | to run | to run | to run | to run | to run |
| App Store + Google Play | exact-name search | to run | to run | to run | to run | to run |
| Handles | X, Instagram, TikTok, GitHub | to run | to run | to run | to run | to run |
| The web | "name + screen recorder/clipper" search | to run | to run | to run | to run | to run |

## Step 3: palette

The original's family is **blue** (their changelog records recoloring the icon to "the app's blue" in 0.9.9; exact hex unmeasured — no screenshots this pass). Redal takes the opposite warm family: **amber `#f2a93b`** as `accent` in the same token roles replica-design set up (`design/tokens.json`, `design/tokens.css` updated). Contrast re-run after the swap: **12 pairs, 0 failing AA** (accent on bg 8.63:1 AAA; on-accent on accent 9.24:1 AAA). `danger` stays a functional recording red — it is a state color, not brand. `warning` sits near the amber accent, so warning state is always icon + text, never hue alone (see components.md). The placeholder blues (`#4c8dff`, `#2f5bea`) and the original's name/domain are recorded in `brand.json` so the sweep catches survivors; note the sweep can only catch blues we have written down — their true brand hex stays unknown until screenshots are measured.

## Step 4: logo brief

- Idea, one line: the clip you'd keep, kept — two stacked frames with a play notch, for "record it, then keep the moment."
- Mark type: symbol + wordmark (symbol usable alone at tray size).
- Must work at 16px (favicon/tray) and as a 1024px app icon.
- Deliverables: SVG source, app icon 1024×1024 (no transparency), favicon set, social image 1200×630.
- Must not resemble the original's mark: no blue rounded-square-with-lens, no shared shape/colour pair/letterform trick. Lay the original's icon beside drafts and check before adopting any.

## Step 5: voice

Three words: **direct** (not blunt), **technical** (not jargon-dense), **calm** (not cheerful).

| do | don't |
| --- | --- |
| "Couldn't save: disk full. The partial clip was kept." | "Oops! Something went wrong! 😬" |
| "No clips yet. Record something, then it lands here." | "Welcome to your amazing clip library!" |
| "Last 20 seconds saved." | "Replay buffered and flushed successfully!" |
| "Recording with software instead (uses more CPU)." | "Fallback encoder engaged (SW mode)." |
| "Settings didn't save yet — we'll keep trying." | "Error: settings persistence failure (retry scheduled)." |

Ten most-seen strings, rewritten fresh in this voice:

| slot | Redal string |
| --- | --- |
| Record button | Record |
| Replay save button | Save last {n}s |
| Library empty state | No clips yet. Record something, then it lands here. |
| Recording saved notification | Clip saved — {filename} |
| Replay saved notification | Last {n} seconds saved |
| Disk-full error | Couldn't save: disk full. The partial clip was kept. |
| No hardware encoder | No hardware encoder found. Recording with software instead (more CPU). |
| Settings save retry | Settings didn't save yet — we'll keep trying. Nothing is lost. |
| Update available | Redal {version} is out. Update now, or later. |
| Delete confirmation | Delete this clip for good? This can't be undone. |

## Step 6: the sweep

`brand.json` (avoid: Obs Lite / ObsLite / obs-lite / 25Dark25; domain: 25dark25.github.io; colours: the two placeholder blues) is written. The sweep is run against the existing product code (`crates/`) now, and against the whole repo in the results reported with this pass — see the run output recorded in the development plan. Repo-wide it is **not yet clean by design**: the upstream clone directory and these planning docs legitimately contain the original's name (the skill exempts the planning folder; here that is `replica-obslite/` and `replica/`, plus the vendored clone if adoption proceeds). The ship gate stands: sweep the shipped tree until it prints clean before any launch (replica-deploy re-runs it). By-eye checks (favicon, titles, icon, notification identity) happen with the logo deliverables, not before.
