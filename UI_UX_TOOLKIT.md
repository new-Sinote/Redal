# UI/UX Toolkit — Redal (Rust/egui clipping app)

Installed 2026-12-14. Skills are **snapshots copied into this repo**
(`.opencode/skills/<name>/`); update by re-copying from upstream. No
application code was changed by this install.

## Stack (verified from the project)

- **Framework:** egui/eframe **0.38.0** (`ObsLite/Cargo.toml`), glow backend,
  `default_fonts`. No web frontend, no Tauri/Iced/Slint/Dioxus/GPUI.
- **Architecture:** immediate-mode egui in one binary crate (`src/app.rs`
  holds the shell; headless egui tests in its `mod tests`, egui_kittest-style
  passes). D3D11/Media Foundation capture pipeline behind the UI.
- **Styling:** hand-rolled monochrome theme constants in `app.rs`
  (GREY8 `#161617` page, GREY7 `#1F1F20` cards, SELECTED `#313131`,
  PRIMARY `#F2F2F2`). No design-token files yet — tokens live in code.
- **Already installed before this pass:** `unslop`, `unslop-anything`,
  `redal-ui` (project skill, GREEN-tested), `replica-*` pack, `axuse`,
  `usecomputer`, `browser`, `windows-native-media`, `realtime-media-pipeline`.

## Installed in this pass

| Skill | Source | License / snapshot | Why this one |
|---|---|---|---|
| `ui-ux-pro-max` | https://github.com/nextlevelbuilder/ui-ux-pro-max-skill | MIT, pushed 2026-12-13 | Searchable local design intelligence: 80 styles, 194 palettes + reasoning profiles, 74 font pairings, 141 UX guidelines, 105 icons, 25 chart types (`data/` + `scripts/` in the skill folder). The lookup layer the other skills lack. |
| `designing-user-experience` | https://github.com/osmontero/opencode-skills | MIT, pushed 2026-11-17 | Behavior-side UX the visual skills don't cover: flows, IA, loading/empty/error states, destructive-action confirmation/undo, slow-operation feedback. |
| `frontend-ui-engineering` | https://github.com/addyosmani/agent-skills | MIT, pushed 2026-12-03 | Production UI-building method (component states, layouts, WCAG baked in). Web-flavored; principles transfer to egui, syntax does not. |
| `accessibility-engineering` | https://github.com/addyosmani/agent-skills | MIT | WCAG 2.2 AA audit + remediation workflow (axe/pa11y on web; on egui use the same checklist against the UIA/AX tree + keyboard pass). |
| `egui` | https://github.com/gregorycarnegie/egui-agent-skills | MIT/BSD-3-Clause (in-file), pushed 2026-09-13 | Framework correctness for our exact stack; Step 0 forces a Cargo.lock version check (skill written against 0.36, project is 0.38 — look names up, never guess). |
| `egui-ui-design` | same repo | MIT/BSD-3-Clause | The egui-side visual companion: layout, wording, Visuals/TextStyle, keyboard, a11y, rendered-screenshot check. Pairs with `egui` and `redal-ui`. |

Also committed now: **`redal-ui`** (created in this repo, GREEN-tested
against a no-skill baseline) — the project-specific skill that points agents
at the measured Medal references, brand locks, and the GUI verification loop.

### Installation details

- Method: shallow-cloned upstream, vetted (license, activity, content read),
  copied the skill folders verbatim into `.opencode/skills/`. No installer
  scripts were executed against this repo; nothing in `ObsLite/` changed.
- Discoverability: verified — OpenCode lists all six new skills by name.
- MCP config touched: only `opencode.json` → `mcp.servers.figma` added
  (below). Existing servers/settings preserved.

## MCP tools available

| Server | Status | Use for |
|---|---|---|
| `windows` (CursorTouch/Windows-MCP, MIT, uvx) | connected, verified | Native-app screenshots, UIA Snapshot, click/type by element id — drives Redal and Medal for captures |
| `axuse` (clone in `%LOCALAPPDATA%\axuse`) | connected, verified | Background AX-tree-first browser + desktop control; preferred for subagents |
| `playwright` (microsoft/playwright-mcp) | connected, verified | Web references/QA only (egui is not browser-driven) |
| `figma` (official, `https://mcp.figma.com/mcp`) | **disabled — needs config** | Design-to-code when a Figma file exists. Enable: remove `"disabled": true`, then run `/mcps` and sign in (OAuth). Rate limits apply (Starter ≈6 calls/month; Dev/Full seat per-minute caps). The `figma/mcp-server-guide` repo documents tools/skills. |
| `context7`, `mslearn`, `github`, `obsidian` | pre-existing | Docs lookups (egui API names via Context7/docs.rs, Windows APIs via mslearn) |
| Code Mode built-ins | pre-existing | `browser.*` (in-app browser), `contrast` (WCAG pair check), `imgdiff` (screenshot layout diff) |

`usecomputer` CLI (MIT, `npm i -g usecomputer`) + skill are also installed:
window-scoped screenshots with coord-map for shell-driven GUI checks.

## Design principles (summary — authority is the `redal-ui` skill + chart)

- Monochrome ramp only; semantic color only where it carries status.
  Chrome quiet, clip thumbnails carry the color. No gradients/glows/blobs.
- 4px spacing grid; same thing, same size; space shows grouping.
- Type: built-in font, regular+strong, sentence case, hierarchy by size and
  color role. Numbers are real data in one format per screen.
- Radii are a scale (8/10/12, modals 12); inner = outer − padding.
- Every state designed: empty, loading (thumbnail pending), error (status
  bar, never dressed as empty), success, disabled, keyboard focus visible.
- Keyboard parity is a release gate: sidebar nav is the known Critical gap.
- Editor scope lock (user): trim/split + add audio only. No playback, no
  text/VFX/subtitle panels. No accounts/cloud/ads. Never Medal assets/copy.

## Visual QA workflow

1. Research/direction from the reference table in the `redal-ui` skill.
2. Implement in `app.rs` (tokens → shared widgets → screens).
3. Gates: `cargo test --release`, `cargo clippy -- -D warnings`.
   (Never repo-wide `cargo fmt` in the clone — pre-existing drift.)
4. Launch a temp portable copy (`hide_from_capture: false` in its own
   `settings.json`) — the default hides the window from every capture.
5. Drive with `windows`/`axuse`/`usecomputer` MCP/Skill tools; screenshot
   the same screens/sizes as `bench/shell/*.png`; `imgdiff` vs baseline.
6. Keyboard pass (Tab/Enter through nav + changed controls).
7. Fix, repeat. Record scores/findings under `.unslop-anything/visits/`.

## Framework-specific guidance (egui 0.38)

- Version-check first (`egui` skill Step 0): confirm names in the 0.38
  registry source or docs.rs before using them; 0.36-era names silently
  break (`SidePanel`, `Frame::none`, `App::update`).
- Immediate-mode rules that bite us: stable IDs in loops (key by clip name,
  not index — already fixed for selection), never block in `ui`/`logic`,
  repaint only while something moves, textures/fonts loaded once.
- eframe enables AccessKit by default, so UIA/AX snapshots see labeled
  widgets — that is the screen-reader audit path on desktop (axe/pa11y are
  web-only; `accessibility-engineering` applies as a checklist).
- Headless egui tests (`app.rs` `mod tests`) cover page switching, trim
  math, and gallery textures without a display; screenshot tests need the
  real binary via the GUI tools above.

## Rejected / deferred (and why)

- `winui-design` (microsoft/winappCli, MIT): excellent but WinUI-3-only by
  its own scope line; egui is not WinUI. Fluent principles arrive via
  mslearn + `redal-ui` instead.
- `design-system`, `ui-styling`, `design`, `brand`, `banner-design`, `slides`
  (Pro Max repo): token system duplicates `replica-design`; shadcn/Tailwind
  styling is the wrong stack; the rest is marketing/branding artifacts.
- `designing-frontend-interfaces`, `reviewing-interface-quality`,
  `building-accessible-interfaces`, `applying-themes` (osmontero): the first
  two duplicate `unslop-anything`/`frontend-ui-engineering`; a11y overlaps
  Addy's audit skill; themes target decks/HTML artifacts, not egui.
- `browser-testing-with-devtools` (Addy): needs chrome-devtools-mcp;
  Playwright MCP already fills the browser-QA slot.
- `wcag-mcp` (joe-watkins): no license file, 15★ — unvetted; contrast tool +
  a11y-engineering skill cover the need.
- `hig-mcp` (aka-kika): Apple HIG — wrong platform for a Windows desktop app.
- `GLips/Figma-Context-MCP`: solid (16k★ MIT) but needs a Figma PAT in env;
  official Figma MCP (OAuth) was configured instead. Revisit if PAT-based
  token extraction is ever needed.
- `southleft/figma-console-mcp-skills`: only useful once a Figma workflow
  exists; deferred until the official MCP is enabled.
- `MCPControl` (archived), `Windows-MCP.Net`, `nuphus-mcp`, `winremote-mcp`
  (duplicates of Windows-MCP), `awesome-opencode` / `wshobson/agents`
  (lists/huge bundles — bloat and config conflicts).

## Known limitations

- `unslop-anything`'s detector scans 0 Rust files — reviews stay code +
  screenshot based, marked estimated.
- egui custom-painted widgets expose sparse UIA/AX trees; some clicking
  falls back to screenshot coordinates (coord-map tooling mitigates).
- Figma MCP is disabled until the user signs in via `/mcps`; free-plan rate
  limits are tight.
- axuse is PolyForm Noncommercial — local/personal use only, never shipped.
- Skill copies are snapshots; upstream updates require re-copying folders.
- No video playback in the editor remains an intentional gap (egui has no
  video pipeline); trim state is verified by still + numeric fields.
