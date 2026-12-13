# Fixes: what ObsLite users hate, want, and what nobody solves for them

Sample: **17 verbatim rows from 2 sources** (`reviews.csv`, ranked by `reviews.py` into `feedback.md` with `--today 2026-12-14`). Every theme is **thin** (1 source, <3 reviews) and the tool itself warns: under 30 reviews supports a direction, not a ranking. Sources tried 2026-12-14: public GitHub issues (16 total on the repo; 9 read in full or by title), one secondary analysis (Stringers). Hacker News Algolia query `ObsLite` returned only unrelated "obliterate" hits — no relevant threads. The two author Reddit posts could not be read (fetch returned empty). AlternativeTo lists **no comments or reviews** for this app. There is no app-store/review-site presence (desktop, free, no account). No quote below is invented; unrated issue text has no stars.

Cross-checked against the changelog so nothing already fixed gets "fixed" twice:

| asked / hit | status in the original today |
| --- | --- |
| Fullscreen games record black/frozen (#146) | **Fixed** — DXGI duplication for displays (0.9.5), fullscreen-window fallback (0.9.6) |
| Left Ctrl / key-alone keys unassignable; want 2 bindings (#203) | **Fixed** — key-alone PTT + second combo per action (0.9.9); PTT itself shipped 0.9.8 |
| More quality presets (#263) | **Fixed** — Good / Very High presets added (0.9.10) |
| Turn preview off to save resources (Stringers) | **Fixed** — Enable Preview toggle (0.9.5), preview FPS 5–30 (0.9.8) |
| Icon too similar to Bandicam (#217) | **Fixed** — icon recolored to the app blue (0.9.9) |
| "Is there a plan to support windows 10" (#170) | **Closed/clarified** — Windows 10 2004+ is a documented requirement |
| More languages (#86, #254) | **Mostly fixed** — 11 languages since 0.7.0; Arabic/RTL (#254) closed with outcome not verified in this pass — treat as thin/unproven |

## 1. What they hate

- **Exclusive-fullscreen capture failing** — 2 quotes, 1 issue, 1 source (thin, but the highest-traffic pain: 8 comments, fixed in 0.9.5/0.9.6 so now a regression risk, not a gap). "Quando gravo por exemplo, minecraft em tela cheia usando o replay fica toda preta a tela" (#146). "Quando uso o display capture, a tela fica travada em uma frame tanto no replay tanto na gravação" (#146, same thread).
- **Hotkey assignment limits** — 2 quotes, 1 issue, 1 source (thin; fixed in 0.9.9). "Many keys work fine, such as Right Alt and Right Ctrl, but Left Ctrl and some other keys cannot be assigned." (#203)
- **Webcam missing from the first frames** — 1 quote, 1 issue, 1 source (thin; **still open**, #303, the only open issue): "I expected the webcam to be in the recording from the first frame. Instead, the first 3 frames (about 50 ms at 60 fps) show only the screen, and the webcam appears from the 4th frame on."
- **Theme looks unpolished next to OBS alternatives** — 1 quote, 1 source (thin): "It looks much more polished than the general theme." (#203, about a suggested OBS style)

## 2. What is missing

- **Moving/resizing/reordering sources** — 2 quotes, 2 issues, 1 source (thin; **declined by design** as scenes territory, #154/#252). "And really need can resize and change order of the sources" (#252). "The ability to move the display capture and the application capture like we can do with Camera" (#154). Also buried in #252: removal exists only via right-click, which this user never found — a discoverability gap, cheaper than scenes.
- **Multiple hotkey bindings** — fixed in the original (0.9.9), listed so Redal inherits it as a must, not a differentiator: "If possible, it would be great to have multiple hotkey bindings (at least 2) for the same action." (#203)
- **More quality presets / preview-off / push-to-talk** — all shipped in the original (see table); inherit, don't re-sell.
- **Arabic + RTL** — 1 quote, 1 source (thin, outcome unverified): "Add Arabic (العربية) language and RTL text support" (#254). **Multystream Windows** (#159) — 1 thin request, declined category (scenes/streaming are out of the original's scope).

## 3. What is unsolved

- **The clip dies at the folder.** The original records and stops: no playback, library, trim, or share step ("Record only, no playback; most feature requests are turned down outright" — Stringers analysis of the repo). Medal's whole loop (capture → trim → share) is the unserved job around a lightweight recorder. This is Redal's reason to exist and is already its Step 7 asset set.
- **Crash-recovery covers exactly one file.** Documented limitation: only the last recording is repaired at next start; any other fragmented file needs a manual `ffmpeg` command. Gamers who lose power mid-session with an older fragment still lose it.
- **The first fraction of a second is unrecorded.** Documented: the hardware encoder takes 0.2–1 s to start and that span is not in the file. With the replay buffer always on (Redal's default), the buffer covers the start — the fix is a product-default decision, not new machinery.

## Fix plan (evidence × cheapness; new rows appended to features.csv with original=no)

| # | fix | size | skill | evidence |
| --- | --- | --- | --- | --- |
| 1 | Webcam picture handed to the encoder at creation, so it is in frame 1 (#303) | S | replica-build | #303 open issue, exact-frame repro |
| 2 | Visible remove (×) on source rows + a hint that region/webcam come from right-click/drag — no scenes, no reorder | S | replica-build | #252 user never found right-click remove |
| 3 | Library + lossless trim + ≤10 MB export after recording (already must rows in features.csv; original=no) | M (assets exist) | replica-build | unsolved-job list above; Redal Step 7 already built and verified |
| 4 | Repair **any** fragmented recording from the library, not only the last at startup | M | replica-build | documented limitation (recon #2) |
| 5 | Replay buffer hard byte cap on top of the duration bound | S | replica-build | AGENTS bounded-memory rule; 600 s at high bitrate is gigabytes (engineering fix, not a user quote — labeled as such) |
| 6 | Arabic/RTL only if i18n is revisited post-v1 | L | replica-launch | #254, thin + unverified outcome |

Explicitly **not** fixed: scenes/layers/source-reorder, multi-source canvas, streaming, multystream — declined by the original on purpose, and out of Redal v1's frozen scope. Pricing/billing complaints: none exist (free, no accounts) — nothing to carry into replica-launch.

## Angle (for replica-brand)

1. **Recommended.** For low-end-PC gamers who find OBS Studio too heavy to configure, Redal records in one press like ObsLite — and then actually does something with the clip: library, trim, and a ≤10 MB export. Evidence: missing-library unsolved job + size positioning (recon #1/#2); fixes 3–4.
2. For Discord-call gamers whose voice chat leaks into clips, Redal gives one app its own audio lane. Evidence: per-app audio is a must-have in both (recon F08) — strong vs OBS/Game Bar, **not** a differentiator vs ObsLite, so weaker as the lead angle.
3. For tinkerers who want OBS familiarity at 1/60th the install size. Evidence: positioning only (Stringers), no user-quote base — thin.

No original name in our name/ads/listing (brand step enforces); a factual comparison page is a legal question for a lawyer, per the skill.
