# Recon map: Medal (web)

Scope: core loop only — capture → trim/edit → share by link/post → watch/comment/discover. Logged-out web + public pages first; logged-in web app only as described in public support docs (never observed).
For: Redal (own clean-room clone; see `AGENTS.md`)
Date: 2026-12-12

Method: public sources only, human-speed reads. No login, no scraping/bulk download, no JS bundle / private API / network inspection. Reference screenshots were not captured this pass — `replica/screens/` is reserved for them (never shipped).

## Sources

| # | source | URL | notes |
| --- | --- | --- | --- |
| 1 | Marketing home (logged-out) | https://medal.tv/ | Capture (F8) → Edit → Share one link; library/cloud/games/FAQ. Verified directly 2026-12-12 |
| 2 | Features page | https://medal.tv/features | Friends feed, game discovery, "Clips You're In" |
| 3 | Premium page (`/pricing` = 404) | https://medal.tv/premium | Perks incl. unlimited cloud, original-quality uploads, never-expire links, 14-day trial CTA. Verified directly 2026-12-12 |
| 4 | Editor marketing page | https://medal.tv/editor | Editor feature list |
| 5 | Auto-clipping page | https://medal.tv/auto-clipping | Per-game auto-clip events, Library "Auto Clips" filter |
| 6 | Games index | https://medal.tv/games | `/games/{slug}`, follower counts |
| 7 | Public clip page (example) | https://medal.tv/clips/4u8XhrCSoYCOk/eXyzERBt6BkP | Title, author, Follow, hashtags, game, counts |
| 8 | Public profile (example) | https://medal.tv/u/Parki | Avatar/cover/bio/counts, Follow/Message |
| 9 | Login / signup shells | https://medal.tv/login · https://medal.tv/signup | Username-or-email + password; "Continue with Email" (logged-out only) |
| 10 | Support: Premium FAQ | https://support.medal.tv/support/solutions/articles/48001218475-what-is-medal-premium | Free/premium chart — conflicts with #3, see Gaps |
| 11 | Support: Cloud FAQ | https://support.medal.tv/support/solutions/articles/48001258314-medal-cloud-faq | Cloud sync steps, bulk sync |
| 12 | Support: Upload clips (desktop app) | https://support.medal.tv/support/solutions/articles/48001170449-how-to-upload-your-medal-clips-on-desktop-app | Library → Quick Trimmer → Post / Create Link / Sync; "recording/uploading not supported on browser version" |
| 13 | Support: Expiring Links | https://support.medal.tv/support/solutions/articles/48001259493-how-to-upload-clips-expiring-links | 14-day links, timer, Copy Link resets, convert to Post; not on profile. Verified directly 2026-12-12 |
| 14 | Support: Record/Make Clips; Manage clips; Filter clips | …/48001157618-how-to-record-and-make-clips · …/48001164598-how-to-manage-clips-on-medal · …/48001158191-how-to-filter-clips | F8 lengths, long recordings/bookmarks, library filters/actions |
| 15 | Support: Comment; Hide Comments; Tagged clips; Favorite/Save | …/48001169240-how-to-comment-on-clips · …/48001269331-how-to-hide-comments · …/48001258209-viewing-clips-you-ve-been-tagged-in-on-medal · …/48001271345-how-to-favorite-and-save-clips | Comment types/permissions; web profile paths; web favourites limitation |
| 16 | Blog: Premium update (2026-06-17) | https://medal.tv/blog/posts/same-price-more-stuff-check-out-the-updates-to-medal-premium | $9.99 / $7.99-mo billed yearly, unlimited uploads, original quality, subtitles |
| 17 | Developer docs (public) | https://docs.medal.tv/ | Auto-clip developer flow: claim game, event, API key shown once, test event |
| 18 | Search-index snippets only (not fetched) | support.medal.tv articles (profile stats, notifications, Android) | Lower confidence; flagged wherever used |

## Core loop

Capture a moment you just played (F8 instant replay or automatic game-event clipping), optionally trim/edit it, then share it by link or public post so friends can watch/comment without friction. Evidence: #1 Capture/Edit/Share sequence, #2 "Press F8… Share the clip with one link", #16. Users pay (Premium) mainly to remove limits on this loop — upload length/quality, watermark, expiring links, cloud backup (#3, #16).

Notable web constraint (verified, #12/#15): the browser version cannot record or upload, and favourites can be added on web but not viewed there. So web-first clone scope = watch / discover / comment / profile / share-link landing; capture+upload stay desktop-side (Redal's tray service).

## Screens

States column: only states actually seen/described are listed; "inferred" = from support docs, not observed logged-in.

| ID | screen | route / how to reach | purpose | key components | states seen |
| --- | --- | --- | --- | --- | --- |
| S01 | Home (logged-out marketing) | `medal.tv/` | Pitch + download/log in | Nav, hero download CTA, Capture/Edit/Share, platform links, FAQ | logged-out verified; logged-in home not seen |
| S02 | Features | `/features` | Product overview | Clip/Edit/Share steps, friends feed, game discovery, Clips-You're-In | logged-out verified |
| S03 | Premium | `/premium` | Upgrade/trial | Perks grid, "Start 14-Day Free Trial" | logged-out verified; no prices on page (blog/support only) |
| S04 | Games index | `/games` | Browse games | Game cards (cover, name, follower count), Upcoming, Most Popular, pagination | filled verified |
| S05 | Game page | `/games/{slug}` | Clips for one game | Trending clips, trailer, wishlist (caption-described, #2) | contents medium confidence; page not fetched |
| S06 | Public clip watch | `/clips/{id}/{id}` and `/games/{game}/clips/{slug-or-id}` | Watch/share one clip | Title, author, Follow, hashtag chips (+N overflow), game chip, view/comment counts, one unlabeled count (do not assume likes), author bio | logged-out watch verified; player controls not evidenced in fetched text |
| S07 | Public profile | `/u/{username}` | Creator identity + clips | Cover, avatar, display name, bio, follower/following counts, Follow, Message | logged-out verified; tabs snippet-evidenced (#18) |
| S08 | Hashtag/tag page | `/tags/{tag}` | Clips by tag | — | existence verified; contents unverified |
| S09 | Log in | `/login` | Auth | Username-or-email, Password, Forgot Password, Create account | logged-out verified |
| S10 | Sign up | `/signup` | Account creation | "Welcome to Medal", Continue with Email | logged-out shell verified; other providers/steps unknown |
| S11 | Support/help | `support.medal.tv/support/home`, `/support/solutions/articles/{id}-{slug}` | Self-help | Search, folders, article body, Yes/No feedback + reasons + CAPTCHA | "no results" search state verified |
| S12 | Blog / changelog / editor / auto-clipping / download / developer docs | `/blog`, `/changelog`, `/editor`, `/auto-clipping`, `/download`, `docs.medal.tv` | Marketing/docs | Footer/nav links (#1) | marketing pages verified; `/changelog` snippet only |
| S13 | Logged-in web app (feed, library, create-post, settings, notifications, search) | routes not observed | — | Described in support: friends feed (#2), profile Tagged tab on web (#15), create-post + comment-permission settings (#12/#15) | all inferred/described, none verified logged-in |

## Flows

```
F01 Discover & watch (guest)
    S01/S04 -> S05 -> S06 -> S07/S08
    happy path clicks: ~3 link-hops (not click-tested)
    edge: logged-out Follow/Message behaviour unknown

F02 Capture -> trim -> share link (core loop, desktop capture)
    (desktop gameplay/Library/Quick Trimmer) -> S06 via link
    happy path clicks: F8 -> trim/tag/hashtags -> Create Link -> paste anywhere (#12/#13)
    edge: link timer in Library; Copy Link resets 14 days repeatedly; after expiry local file remains (#13)

F03 Post publicly to profile
    (desktop) -> Create a Post -> S06/S07
    happy path clicks: Library/Quick Trimmer -> Post (caption, tag people, hashtags, quality/fps, share targets) (#12)
    edge: comment permissions Open/Followers Only/Following Only/Closed, settable pre-post + default in Settings>Privacy & Security (#12/#15); public post != expiring link

F04 Auto-clip highlight
    (supported game) -> Library -> S06
    happy path clicks: game event fires -> clip saved named by event, under Auto Clips filter (#5)
    edge: full-session mode drops a bookmark instead (#5); toggle in Settings>Auto Clipping

F05 Comment / engage
    S06 -> comment section
    happy path clicks: text comment; @tag friends (notifies); heart-upvote; attach own clip or GIF (#15)
    edge: Closed permission blocks new comments/replies, clip stays visible (#15)

F06 Follow a creator
    S06/S07 -> follow -> new clips in your feed (#2)
    edge: friend vs follower distinction unconfirmed

F07 See clips you're in
    S07 (own profile, logged-in) -> Tagged tab -> watch/comment/like/share (#15)
    edge: also notified "clip from a match you were in" (#18, snippet)

F08 Favourite (own) / Save (other's)
    S06 3-dot menu (#15)
    edge: web can add favourite but cannot view favourites (#15); re-selecting removes

F09 Library management (desktop-described; web unconfirmed)
    filter (Games/Visibility/Type/Hashtags/People) + search -> select (circle, Ctrl+A, Shift-range) -> Sync to Cloud / Create Private Link / Add to Album / Montage / Delete (#14)
    edge: visibility enum On Device / Unlisted / Public / Medal Cloud

F10 Long recording -> clip (desktop)
    enable Full Session -> F8 becomes Bookmark -> later trim session into clip (#14)
    edge: screen-recording upload gating conflicts, see Gaps

F11 Premium trial
    S03 -> trial modal/checkout (not seen) -> Basic vs Premium compare -> Monthly/Yearly -> Start 14-Day Free Trial (#10)
    edge: one trial per account ever; $0.99 test charge refunded; cancel in Settings>Subscription Billing

F12 Cloud backup (Premium)
    Settings>Cloud & Storage>Auto Upload: Instantly / when game closes / Never (#11)
    edge: bulk = filter "local" -> Ctrl+A -> Sync to Cloud; private to owner
```

## Components

| component | variants | states | used on |
| --- | --- | --- | --- |
| Top nav | logged-out: Blog/Features/Games/Compare/Support, Log in, Download (#1/#2) | default | S01–S08 |
| Footer | Product/Company/Resources/Support columns, socials, language | default | S01, S03… |
| Clip header block | title, author, Follow, hashtag chips (+overflow), game chip, counts | default | S06 |
| Avatar + cover/banner | static vs Premium GIF avatar/banner, evolving premium badge, premium background (#3/#10) | default | S06, S07 |
| Follow / Message buttons | Follow verified; Message present logged-out (action unknown) | default, unknown logged-out behaviour | S06, S07 |
| Counters | views, comments count, followers/following; one unlabeled count on S06 | default | S06, S07 |
| 3-dot overflow menu | Favorite (own) / Save (others) (#15) | open/closed inferred | S06 |
| Comment composer | text, @mentions, clip-attach picker, GIF picker, heart-upvote (#15) | logged-in inferred | S06 |
| Comment-permission dropdown | Open / Followers Only / Following Only / Closed (#15) | default | create-post, S06 comments |
| Game card | cover/icon, name, follower count, release date (upcoming) | default | S04, S06 |
| Filter bar + select-circle + bulk actions | filters per F09 (#14) | selected highlighted (desktop-described) | Library (S13, unverified on web) |
| Premium comparison | free chart vs Premium modal side-by-side (#10) | default | S03 |
| FAQ accordion | numbered 01–15 items, General/Technical groups (#1) | accordion behaviour inferred | S01, S02 |

## Inferred data model

```
User/Profile   username slug, displayName, avatar, cover/banner, bio,
               followers, following, joinDate, lastSeen, totalPlaytime,
               playtimePerGame, clipsCaptured (all-time & per game),
               premiumBadge(level), profileBackground, animatedAvatar/banner (premium)
               evidence: S06, S07, #18 (stats snippet)
               confidence: high (fields), medium (all on one entity)

Clip/Post      id(s) in URL, title/caption, authorId, gameSlug, hashtags[],
               taggedUsers[], views, createdAt, duration,
               uploadResolution/fps, watermark flag, expiresAt (links)
               evidence: S06, #12, #13
               confidence: high; like-count field = guess (only "New Like" notification, #18)

Visibility/Type enums
               Visibility: Public Post | Unlisted (link) | On Device | Medal Cloud
               Type: Clip | Screenshot | Montage | Session | Auto Clip | Replay | Project | Screen Recording
               evidence: #12, #14
               confidence: high

Comment        clipId, authorId, body, kind (text|clip|GIF), upvotes (hearts),
               mentions[], parent/reply, parent clip commentPermission
               evidence: #15, #18 (reply snippet)
               confidence: high / medium for replies

Game           slug, name, cover/icon/thumbnail, followers, releaseDate?,
               trendingClips, autoClipEvents[]
               evidence: S04, #2, #4, #5
               confidence: high

Hashtag        slug (/tags/{tag}), clips[]
               evidence: S06 link, #7
               confidence: medium (listing page unseen)

Follow         follower -> followee; friends feed = friends + followed (guess: same relation)
               evidence: #2, #18
               confidence: medium

Collection     Favorite (own clips) | Saved (others') | Album (user-created?)
               evidence: #14, #15
               confidence: high / medium (album membership rules)

Notification   types: new comment/like/mention/reply, clip uploaded, trending,
               #1 in game top-10, friend joined, new follower, tagged-in-match
               evidence: #18 (snippet only)
               confidence: medium

Subscription   userId, plan (monthly|yearly), price ($9.99 / $7.99-mo billed yearly, #16),
               trialStart, trialUsedOnce, status
               evidence: #10, #16; checkout unseen
               confidence: high (price source blog)

AutoClipEvent  gameId, name, icon, windowBefore/After (15s/15s example),
               enabledByDefault, approvalStatus (Early Access -> Live), apiKey (shown once)
               evidence: #17 (developer docs)
               confidence: high, peripheral to core loop
```

Relationships: User 1-n Clip/Post; User n-m User via Follow (and possibly Friend — unconfirmed); User 1-n Comment; Comment n-1 Clip; Clip n-1 Game; Clip n-m Hashtag; Clip n-m User via taggedUsers; User 1-n Collection membership (Favorite/Saved); User 1-1 Subscription; Game 1-n AutoClipEvent; User 1-n Notification.

## Feature matrix

See `features.csv`. Must: 7, should: 7, could: 3, skip: 6.

## Out of scope (cannot or should not be cloned)

- The user network and UGC corpus — millions of users/clips (marketing counts inconsistent: 12M/20M/200M+ downloads across #1/#2/#3). Clone the flow, not the community.
- Game artwork/partner assets — covers, capsules, trailers on S04/S05 are third-party/licensed.
- Sponsored quests, partner rewards, FiveM-server-defined events, game-developer auto-clip configs/API keys — partner deals (#10/#5/#17).
- Editor media libraries (music, SFX, GIF/sticker packs) — rights unconfirmed (#4).
- Medal brand/trademark (name, logo, badge art) and other users' clips/profiles verbatim.
- Medal's real payment/ad stacks (own provider instead; do not copy terms).

## Gaps / conflicts (do not build on these without checking)

1. All logged-in web screens (feed, library, in-browser editor, notifications, search, settings, checkout): routes/layouts/loading/empty/error states not seen. Browser recording/upload explicitly unsupported (#12); web editor existence unconfirmed.
2. Signup/login internals: only "Continue with Email" + username/email/password seen; OAuth providers, verification, password rules unknown.
3. Premium limits conflict: Premium FAQ (#10) says 20 min free / 24 h premium, 1080p60 / 4K144; premium page + blog (#3/#16) and Cloud FAQ chart (#11) say unlimited + original quality. Prefer #3/#16 (convergent, dated); treat #10 chart as likely stale. Same conflict for screen-recording uploads.
4. F8 clip length conflict: "last 30 seconds" (#1) vs 15/30/60s–20min (#14) vs 15s–10min (#5, Nov 2026) — likely configurable; default unverified.
5. Expiring-link semantics for Premium: 14 days (free, #13) vs "links never expire" (#3) — likely two modes (temporary link vs cloud link); exact web behaviour unverified.
6. Clip-page interactions logged out: player controls, like button, share menu, comment composer, Follow/Message actions — not evidenced in fetched text (may be JS-rendered).
7. Friend-vs-follow model, privacy defaults, moderation/report/DMCA flows, feed ranking, search, mobile flows — unconfirmed/snippet-only.
8. User/download/clip marketing numbers differ across Medal's own pages — treat as marketing, not fact.

## Size

Screens 13 (8 verified logged-out/public, 1 support, 1 grouped marketing/docs, 1 logged-in group inferred, + login/signup), flows 12, entities 11. Hard parts: (1) capture→encode→upload pipeline (desktop-side; web is watch/share only), (2) social graph + feed + notifications, (3) expiring-link vs post vs cloud visibility semantics. Size: web watch/post/social slice = M; including desktop capture/editor loop = L.

Next step: `/replica-architect` — but first confirm logged-in web behaviour (feed routes, player/comment interactions, favourites-on-web limit) with the user's own account, with permission, if that slice is in scope.
