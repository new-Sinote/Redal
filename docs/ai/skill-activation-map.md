# Skill activation map

Exact, case-sensitive OpenCode skill IDs. Load with the `skill` tool by ID. A skill is
*not* loaded because you read its filename — the tool must actually be invoked.

## Priority when several apply

1. Explicit user instruction
2. `AGENTS.md` (project rules)
3. Specialist agent prompt (inside a child session)
4. Superpowers methodology skills
5. Ponytail style skills
6. Reference-only skills

## Rust

| Skill ID | Specializes in | Trigger | Load alongside |
|---|---|---|---|
| `rust-stable` | Language semantics, ownership, borrow checker, lifetimes, editions | Writing or fixing Rust code, compiler errors | `rust-api-design`, `rust-testing` |
| `rust-stdlib` | Which std type/collection/smart pointer to use | Choosing HashMap vs BTreeMap, Cell vs RefCell, channels | `rust-stable` |
| `rust-api-design` | Public API shape, naming, traits, newtypes, sealing | Designing a crate/module API, "is this idiomatic" | `rust-code-review` |
| `rust-by-example` | Concrete patterns with compilable snippets | "How do I write X in Rust" | `rust-stable` |
| `rust-unsafe-ffi` | Unsafe blocks, raw pointers, FFI, COM boundaries, MaybeUninit | Any `unsafe`, Win32/COM boundary, FFI | `windows-native-media` |
| `rust-concurrency` | Threads, Send/Sync, locks, channels, Tokio, backpressure | Ring buffer, worker threads, deadlocks, bounded queues | `realtime-media-pipeline` |
| `rust-performance` | Profiling, allocations, benchmarks, binary size | Slow code, memory growth, frame spikes | `windows-native-media` |
| `rust-testing` | Unit/integration/property/fuzz tests, nextest, coverage | Test design, flaky tests, CI gates | `rust-stable` |
| `rust-code-review` | Review checklist, severity ordering, unsafe audit | "Review this", before merging | `rust-api-design` |
| `rust-cargo-build` | Cargo manifests, features, profiles, workspaces | Cargo.toml, build errors, cross-compilation | `rust-workspace` |
| `rust-dependencies` | Dependency governance, licenses, advisories, cargo-deny | Adding/updating a crate, supply chain | `rust-crate-discovery` |
| `rust-crate-discovery` | Find and score crates before adopting | "Which crate should I use" | `rust-dependencies` |
| `rust-documentation` | rustdoc, examples, doctests, docs CI | API docs, README sync | `rust-api-design` |
| `rust-module-layout` | src/ layout, mod trees, visibility, re-exports | Splitting a crate, organizing modules | `rust-workspace` |
| `rust-workspace` | Workspace topology, crate boundaries, dependency DAG | Multi-crate project structure | `rust-cargo-build` |
| `rust-observability` | tracing, metrics, OpenTelemetry, structured logs | Logging/monitoring a service | `rust-performance` |
| `rust-style-clippy` | rustfmt, Clippy, lints, edition migration, CI gates | Formatting/lint failures, lint policy | `rust-code-review` |

## Windows multimedia

| Skill ID | Specializes in | Trigger | Load alongside |
|---|---|---|---|
| `windows-native-media` | WGC, DXGI, D3D11, Media Foundation MFT, WASAPI, COM/WinRT | Any capture, GPU, encoder, or audio work | `rust-unsafe-ffi` |
| `realtime-media-pipeline` | Encoded-packet ring buffer, GOP, QPC timestamps, MP4/AAC mux, long sessions | Recording pipeline, clip save, A/V sync, muxing | `rust-concurrency` |
| `rust-unsafe-ffi` | COM lifetime and FFI correctness | Every `unsafe` at the Win32 boundary | `windows-native-media` |
| `rust-concurrency` | Capture/encoder/audio/writer threads, bounded queues | Threading, backpressure, shutdown | `realtime-media-pipeline` |

Role mapping for the eight roles in the brief (five agents are implemented):

| Brief role | Owner |
|---|---|
| Windows Media Architect | `windows-media` |
| GPU Capture and Encoding Engineer | `windows-media` (+ `performance` for overhead) |
| Audio Engineering Specialist | `windows-media` (WASAPI reference in skill) |
| Rust Systems Engineer | `rust-systems` |
| Performance and Benchmark Engineer | `performance` |
| QA and Testing Engineer | `rust-systems` + `reviewer` + `rust-testing` |
| Technical Researcher | `researcher` |
| Independent Code Reviewer | `reviewer` |

## Process and style

| Skill ID | Source | Trigger |
|---|---|---|
| `brainstorming` | Superpowers | Vague or new feature request, before planning |
| `writing-plans` | Superpowers | Approved design, needs a task plan |
| `executing-plans` | Superpowers | Plan exists, implement inline |
| `subagent-driven-development` | Superpowers | Plan exists, dispatch per-task subagents |
| `test-driven-development` | Superpowers | Any behavior change |
| `systematic-debugging` | Superpowers | A bug, failure, or unexpected behavior |
| `verification-before-completion` | Superpowers | Before claiming work is done |
| `requesting-code-review` | Superpowers | Before merge/handoff |
| `receiving-code-review` | Superpowers | Responding to review findings |
| `using-git-worktrees` | Superpowers | Isolated branch work |
| `finishing-a-development-branch` | Superpowers | End of branch: merge/PR/discard |
| `writing-skills` | Superpowers | Creating or editing a skill |
| `diagnosing-superpowers` | Superpowers | Workflow misbehaving |
| `ponytail` | Ponytail | Always-on minimal-implementation ruleset |
| `ponytail-review` | Ponytail | Diff review with breakage focus |
| `ponytail-audit` | Ponytail | Whole-repo audit ranked by risk |
| `ponytail-debt` | Ponytail | Harvest deferred `shortcut:` comments |
| `ponytail-gain` | Ponytail | Measured efficiency scoreboard |
| `ponytail-help` | Ponytail | Command reference |

## Codebase and knowledge

| Skill ID | Specializes in | Trigger |
|---|---|---|
| `graphify` | AST knowledge graph, symbol relationships, change impact | "How does X connect to Y", impact analysis, onboarding |
| `obsidian-markdown` | Obsidian-flavored Markdown, wikilinks, properties | Writing vault notes |
| `json-canvas` | Obsidian Canvas files | Architecture/flow diagrams |
| `obsidian-bases` | Obsidian Bases (database views) | Structured tables in the vault |

## Agent configuration

Agent definitions live in `.opencode/agents/`. When editing agents:
load `rust-code-review` only if reviewing the config; otherwise no skill is required.
Verify discovery with the agent list; a Markdown file alone does not prove the agent is usable.
