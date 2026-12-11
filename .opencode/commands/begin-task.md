---
description: Start a task with skill preflight, agent preflight, and project state recovery
---

Begin this task: $ARGUMENTS

Follow this exact sequence before writing or changing any code:

1. **Restate the request** in one or two sentences. If it is ambiguous, resolve it from
   `AGENTS.md`, `docs/ai/PROJECT-STATE.md`, and the vault; state the assumption you chose.
2. **Read project instructions.** Confirm `AGENTS.md` is in context. If this is a resumed or
   compacted session, open it again and re-read the priority order.
3. **Check project state.** Read `docs/ai/PROJECT-STATE.md` for objective, constraints, completed
   work, and open errors. Do not redo finished work and do not re-ask answered questions.
4. **Skill preflight.** Identify the technical domains, then invoke the `skill` tool for every
   materially relevant ID from `docs/ai/skill-activation-map.md`. Read the reference files the skill
   directs you to. Report which IDs were actually loaded.
5. **Agent preflight.** Decide whether specialist delegation qualifies (multi-domain, unfamiliar
   Windows API, new subsystem, architecture change, independent review, benchmarking). If yes,
   launch exactly one specialist with the `subagent` tool, a bounded brief, and the expected output
   format. Do not parallelize subagent calls.
6. **MCP check.** Use `docs/ai/mcp-activation-map.md` to pick the right source (mslearn, context7,
   github, obsidian, graphify). Name the source that answered.
7. **Plan.** Give the user a short numbered plan: files to touch, verification, and risks.
8. **Implement and verify.** Run the relevant gates (`cargo fmt --check`, `cargo clippy -D warnings`,
   `cargo nextest run`, `cargo deny check`, `cargo machete .`). Never claim a command ran if it did
   not.
9. **Record.** Update `docs/ai/PROJECT-STATE.md` and, for a real decision, add an ADR in the vault.

If the task is trivial (one line, one file, no risk), say so and skip steps 5 and 7. Skip step 8's
cargo gates whenever the repo has no `Cargo.toml`; there is nothing to run yet.
