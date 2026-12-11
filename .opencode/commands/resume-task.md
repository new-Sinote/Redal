---
description: Recover a compacted or interrupted session from PROJECT-STATE.md and re-establish skills
---

Resume the task: $ARGUMENTS

Context may have been compacted or the session interrupted. Reconstruct state before acting:

1. **Read `docs/ai/PROJECT-STATE.md`** in full. Recover: current objective, active constraints,
   architecture decisions, completed work, current implementation state, files changed, tests,
   errors, unresolved questions, next actions, relevant skill IDs, and specialist findings.
2. **Reopen `AGENTS.md`.** Its current contents are the baseline after compaction. If it is not in
   active context, read it now.
3. **Check the working tree** before editing: `git status --short` and `git diff --stat` (or list
   files when this is not a git repo). Never assume files are unchanged.
4. **Reload skills.** For the continuing work, invoke the `skill` tool again for the IDs listed in
   PROJECT-STATE.md or implied by the next action. Skills do not stay loaded across compaction.
5. **Verify completed work.** Re-check the claims in the state file against the actual files and the
   last command output. Mark anything unverified as unverified.
6. **Confirm the next step** from the file, not from memory. If the file is stale, repair it first.
7. **Continue.** Only re-run work that is genuinely unfinished.

If PROJECT-STATE.md is missing, rebuild it from `AGENTS.md`, the vault, and the working tree, then
say what you reconstructed and what you could not.
