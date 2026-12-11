# MCP activation map

Only use a server whose tools actually appear in the session. A connected entry is not proof a
call will work; verify the tool exists, then call it and read the result.

## Available servers

| Server | Transport | Auth | Use when | Do not use for |
|---|---|---|---|---|
| `mslearn` | remote `https://learn.microsoft.com/api/mcp` | none | Windows/Win32/WinRT/Media Foundation/WGC/DXGI/WASAPI API questions; version and requirement checks | General Rust questions, non-Microsoft libraries |
| `context7` | remote `https://mcp.context7.com/mcp` | none | Current crate documentation, feature flags, API changes (`windows`, `tokio`, `serde`, …) | Project-specific design decisions |
| `github` | remote `https://api.githubcopilot.com/mcp/readonly` | GitHub CLI token, read from `~/.config/opencode/secrets/github-mcp.token` via `{file:}` | Issue/PR/release/CI research on `anomalyco/opencode`, crate repos, `windows-rs` | Browsing arbitrary code when `graphify` already answers it |
| `obsidian` | local `@bitbonsai/mcpvault`, scoped to `C:\RustyMedal\vault` | none (filesystem) | Persistent project knowledge: decisions, ADRs, research notes, debugging journal | Source-of-truth for code; never duplicate the codebase |
| `graphify` (skill, local) | local CLI `graphify` | none | Architecture and relationship questions, change impact, symbol discovery | Replacing `grep` for a single known symbol |
| `Blender`, `Roblox_Studio` | local | pre-existing | Not part of this project; leave unused | Rust/Windows work |

## Decision table

| Question | First tool | Second |
|---|---|---|
| "Which WGC API creates a frame pool?" | `mslearn` | `windows-native-media` skill reference |
| "Does `windows` 0.101 expose `MFTEnumEx`?" | `context7` | build a probe |
| "Which NVENC MFTs exist on this machine?" | run `envcheck` probe | `windows-native-media/references/mf-encoders.md` |
| "What calls `RingBuffer::push`?" | `graphify` | `grep` |
| "Why did we choose 100 ns QPC timestamps?" | `obsidian` (ADRs) | `realtime-media-pipeline/references/timestamps-sync.md` |
| "Is issue X fixed in 2.4.4?" | `github` | `opencode` skill + live test |
| "How is the encoder wired to the muxer?" | `graphify` | `read` |

## GitHub authentication

The official OAuth browser flow does not work reliably on this machine (the localhost callback
fails), so the server is authenticated with the token the GitHub CLI already holds:

- Token file: `C:\Users\Me\.config\opencode\secrets\github-mcp.token` (ACL: current user only).
- `opencode.json` reads it with `"Authorization": "Bearer {file:…}"`; the secret is **not** in the
  repo. The remote endpoint is `/readonly`, so the exposed toolset cannot write.
- Refresh after `gh auth login`/token rotation:
  `gh auth token | Set-Content -NoNewline "$env:USERPROFILE\.config\opencode\secrets\github-mcp.token"`.
- Verified: `opencode mcp list` → `github connected`; a live `search_repositories`
  (`user:new-Sinote`) returned real repository data.

## Graphify

- Skill ID: `graphify`. Local graph lives in `graphify-out/` (git-ignored).
- Build/refresh: `graphify update .` (add `--no-cluster` for a fast graph without clustering).
- Query: `graphify query "…"`, `graphify path "A" "B"`, `graphify explain "symbol"`.
- The hosted MCP (`https://api.graphify.com/mcp`) is **not** connected: it requires an account
  and uploads source. Do not connect or upload without an explicit instruction.
- Graphify's `--mcp` stdio mode is available if a local MCP server is wanted later.

## Obsidian

- Project vault: `C:\RustyMedal\vault`.
- The project-level `obsidian` server overrides the global fwjelaa-vault server **for this
  project only**.
- Allowed: read, search, create, patch notes inside the project vault.
- Denied by permission: `delete_note`, `move_note`, `move_file`.
- Notes can still be created, patched and **overwritten** (`write_note` replaces the whole body).
  Only deletion and moves are blocked; do not treat the vault as append-only.
- Backup and overwrite recovery: the vault is a **local git repository** (no remote, nothing is
  pushed). The 19 baseline notes are committed. Before a batch of note edits, run
  `git -C C:\RustyMedal\vault add -A; git -C C:\RustyMedal\vault commit -m "<what>"`; to undo an
  overwrite, `git -C C:\RustyMedal\vault restore <path>` or `git checkout -- .`.
- Never store secrets, tokens, or personal notes in the vault.

## Rules

1. Inspect the tool's actual schema before calling it.
2. Report which source answered, especially if an MCP was unavailable and a fallback was used.
3. Do not call an MCP "to be thorough" when a loaded skill already contains the answer.
4. Any MCP result that contradicts a skill reference is resolved by the official documentation.
