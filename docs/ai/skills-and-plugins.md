# Skills, plugins and MCP inventory

What is installed, and what was evaluated and rejected. Update when something changes.

## Plugins (registered in `opencode.json` → `plugins`)

| Plugin | Version | License | Source | Why | Cost |
|---|---|---|---|---|---|
| `@dietrichgebert/ponytail` | 5.3.3 | MIT | npm, official repo `DietrichGebert/ponytail` | Implementation restraint; 6 commands (`/ponytail`, `-review`, `-audit`, `-debt`, `-gain`, `-help`) and 6 skills | Injects a ruleset into the system prompt every turn |
| `superpowers` | 7.0.2 | MIT (`LICENSE`; `package.json` has no license field) | pinned local copy `~/.config/opencode/node_modules/superpowers` from `github:obra/superpowers#v7.0.2` | Methodology skills: brainstorm, plan, TDD, debug, review, worktrees | ~13 skills in context |
| `.opencode/plugins/skill-preflight.js` | local | project | written here | Deterministic skill reminder per turn (see below) | One short system part, only when keywords match |
| `~/.config/opencode/plugins/graphify.js` | bundled with graphify 0.9.129 | MIT | installed by `graphify install --platform opencode` | Prepends a one-line reminder to the first shell command when a graph exists | None until `graphify-out/graph.json` exists |

Ponytail was inspected before install: no network calls, no `child_process`, no binaries; it reads its
own Markdown files and appends a prompt section. Superpowers was inspected the same way (a plugin shim
that registers skills, no network).

## Plugins deliberately not used

| Candidate | Why not |
|---|---|
| `opencode plugin add` for Superpowers/Ponytail | That CLI only writes the **global** config. Both are registered in the project config instead, so other projects stay untouched. |
| Graphify hosted MCP (`api.graphify.com/mcp`) | Requires an account and uploads source. Local AST extraction covers this project. |
| Any "auto-invoke" / retry loops | No reliable documented hook for retrying a model's choice, and retry loops burn context. |

## Skills installed

| Skill | Source | Notes |
|---|---|---|
| `windows-native-media`, `realtime-media-pipeline` | project `.opencode/skills/` | written for this project, each with `references/` |
| 17 `rust-*` skills | `.agents/skills/` via `npx skills add` | rust-stable through rust-workspace |
| `obsidian-markdown`, `json-canvas`, `obsidian-bases` | `obsidianmd/obsidian-skills` (MIT, official Obsidian org) | 0 audit alerts at install; used for vault notes and diagrams |
| `ponytail*` (6) | Ponytail plugin | style and review commands |
| Superpowers (13+) | Superpowers plugin | process skills |
| `graphify` | `uv tool install graphifyy` 0.9.129 + `graphify install --platform opencode` | local AST graph; no account |

Runtime count in this project: **≈45 skills** (was 70–71; the 25-skill Roblox/Blender kit below
was removed on 2026-12-11). Confirm the exact number in a fresh session; the catalog is resolved at
startup.

## Roblox/Blender kit removed (2026-12-11)

The global config added a second skills root, `C:/Users/Me/Downloads/fwjelaa-vault-0.1.0/fwjelaa/skills`,
which contributed 25 skills with no relation to a native Windows media clipper: 20 `fwjelaa-*`
(Roblox), `council-method`, `make-anim`, `make-map`, `make-model`, `quality-score`. The `skills` key
was removed from `~/.config/opencode/opencode.json`; the files are untouched on disk.

- Verified: the running server's skill probe went from 29 to 4 and the harness reported all 25 IDs
  as unavailable.
- This is machine-wide, so Roblox sessions lose those skills too. To restore for Roblox work, add
  back to the global config and open a new session:
  `"skills": ["C:/Users/Me/Downloads/fwjelaa-vault-0.1.0/fwjelaa/skills"]`
- Backup of the previous global config: `~/.config/opencode/opencode.json.bak-path-20261211-130503`.
- The global `obsidian` MCP still points at the fwjelaa vault; the project config overrides it.

## Skills evaluated and rejected

| Candidate | Reason |
|---|---|
| `obsidianmd/obsidian-skills@obsidian-cli` | Drives the Obsidian **app** via its CLI; the project only needs file-level notes, and the MCP already covers read/write. |
| `obsidianmd/obsidian-skills@defuddle` | Web-page-to-Markdown extraction. Not part of this project's work. |
| `obsidianmd/obsidian-skills@obsidian-headless` | Publishes vaults sync/headless; needs an account and publishes data. Out of scope. |
| `obsidianmd/obsidian-skills@knap` | Knowledge-app packaging; no fit. |
| `mattpocock/skills@obsidian-vault` | Overlaps `obsidian-markdown`; official org version preferred. |
| Registry Rust skills (`apollographql/skills@rust-best-practices`, `wshobson/agents@rust-async-patterns`, `affaan-m/ecc@rust-*`, `actionbook/rust-skills@*`) | The 17 curated `rust-*` skills already cover the same ground with tighter scope; adding them duplicates triggers and costs context. |
| Registry Windows skills (`hashicorp/agent-skills@windows-builder`, `affaan-m/ecc@windows-desktop-e2e`, `vercel-labs/agent-desktop@agent-desktop-windows`) | Build/packaging and desktop-UI testing; not native Win32 media. The custom `windows-native-media` skill is more specific. |
| `yaklang/hack-skills@windows-*` (privilege escalation, AV evasion, lateral movement) | Offensive security content; irrelevant and risky. |

## MCP servers

| Server | Transport | Auth | Decision |
|---|---|---|---|
| `mslearn` | remote | none | keep |
| `context7` | remote | none | keep |
| `github` | remote readonly | GitHub token | keep, read-only toolset only; authenticated |
| `obsidian` (`@bitbonsai/mcpvault`) | local, project-scoped to `C:\RustyMedal\vault` | none | **chosen** over `StevenStavrakis/obsidian-mcp` (needs Node ≥22, filesystem server, same capability) and over the Local REST API plugin (requires an interactive API key in Obsidian's UI) |
| Graphify | local CLI | none | preferred over hosted MCP |

`obsidian.delete_note`, `obsidian.move_note`, `obsidian.move_file` are denied by permission, verified by a
live call that returned "Unknown tool".

## Skill preflight plugin

`.opencode/plugins/skill-preflight.js` hooks `ctx.session.hook("context")`, reads the last user message,
matches a small keyword table, and appends one system part naming up to 4 skill IDs.

- Verified in a live session: a request mentioning "WGC capture path in Rust" produced
  `Skill preflight (AGENTS.md section 3): … load `windows-native-media`, `rust-unsafe-ffi` …`.
- It never blocks a turn, never calls a model, and degrades to nothing if the hook throws.
- Known limit: keyword matching can name a skill the task does not need, or miss one worded unusually.
  `AGENTS.md` section 3 remains the authority; the plugin is a reminder, not a gate.
