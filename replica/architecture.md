# Architecture: Redal (native rebuild of Medal's core loop)

Scope: desktop-first core loop from `recon.md` (capture → trim → share/watch).
Web watch/social (S06–S08 logged-in) is a later slice, not v1.

## Stack

| layer | choice | why |
| --- | --- | --- |
| recorder service | Rust, existing `probe` crate (`app.rs` owns capture/encode/ring/tray) | Already measured: 3.18% of one core over 30 min, ~100 ms saves. No rewrite. |
| UI | egui (immediate mode) in a separate binary, IPC to service | Chosen by measurement per Step 7 plan; smallest native UI that closes/frees cleanly. Slint is the fallback if egui's input handling fights us. |
| library store | Clips folder is the source of truth; `library.rs` scans + probes `mvhd` | No database to migrate/corrupt; folder moves = library moves. Add SQLite only when search/filtering outgrows a scan. |
| IPC | Named events today (`save`); Step 7 adds a request/response pipe for library ops + status | Service must never block on UI; UI closing must not affect recording. |
| web/backend (later) | Decide at cloud step: own object storage + watch pages | YouTube is publish-only (no original-file retrieval); real backup needs S3-compatible storage. Deferred — see build order. |
| auth/payments/email | none in v1 | Local-first single user; recon features needing accounts are should/could. |

## Schema

No SQL in v1. The on-disk clip is the record; derived metadata is probed, not stored:

```
ClipInfo  path, name, bytes, modified_unix, duration_s (mvhd)
          evidence: library.rs scan()
Storage (later, when cloud lands):
  remote_id, storage_state (local|uploading|cloud|failed), sha256 — added to a
  sidecar index then, with the state machine from the upload design discussion.
```

Access rules: single local user; path traversal is the threat model — library
rename/delete accept bare file names only (`library::member` rejects separators).

## API (local, v1)

| command | does | input | output | flow |
| --- | --- | --- | --- | --- |
| `probe library [list]` | list clips newest-first | `--folder`, `--json` | name/duration/size (text or JSON) | F09 |
| `probe library rename <old> <new>` | rename without overwrite | bare names | new path | F09 |
| `probe library delete <file> --yes` | delete clip file | bare name + `--yes` | deleted path | F09 |
| `probe record` / `probe save` | existing recorder + external save trigger | flags / named events | clip files in folder | F02 |

Jobs: recorder thread (existing); saves on a low-priority thread (existing).
No webhooks, no server jobs in v1.

## The parts that bite

- races: recorder writes clips while library scans — `.tmp` files excluded (only `.mp4` listed); atomic rename in `save.rs` means a listed clip is complete.
- deletes vs playback (later UI): file may vanish under the UI; every library op rechecks existence and refuses rather than following a swapped path.
- duration probing: `mvhd` only — corrupt/handmade MP4s yield `None`, never an error that breaks a scan.
- long-session WGC delivery-rate drop: open Step 6 carry-over; library work must not add per-frame cost to the service.

## Build order

1. **Vertical slice (this step):** recorder saves a clip → `probe library` lists it with duration → rename/delete work → UI reads the same listing. Screens: none yet (CLI proves the data path). Gate: tests green; manual run against `~/Videos/Redal`.
2. **Step 7 proper:** egui UI binary over IPC: clip grid, thumbnails, keyframe-only lossless trim, rename/delete, <10 MB export. Gate: closing UI frees its memory, service unaffected.
3. **Step 8:** Medal watched-folder handoff (F02/F03 interop).
4. **Step 9:** auto-clips (F04) — game-state listeners; localhost event endpoint shape from Medal's public docs.
5. **Cloud/share (recon should/could):** upload worker (bounded queue, resumable, verify-before-delete), web watch pages S06, profiles S07, comments F05. Needs its own stack decision (storage + hosting) before code.
6. **Release (Step 11):** CI builds, benchmarks published.
