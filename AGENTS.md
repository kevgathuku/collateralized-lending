## Requirement-driven implementation: tests first

This rule is mandatory for all code implementing requirements or instructions in
`spec/Program_Specification.md`, including shared domain logic and helpers.
Machine-checked parts run in CI via `scripts/check-traceability.py` (known gaps
live in `scripts/traceability-baseline.json`, each with justification):

1. Name tests `req_<NN>_<observable-behavior>` using valid spec IDs; every
   `#[test]` in `tests/test_*.rs` follows this shape.
2. Write the tests before the implementation. Run them and verify they fail
   because the required behavior is absent — not from broken fixtures or
   environment errors. Implement, then run them until they pass; never weaken
   a test to accommodate the code.
3. Requirements classified as **Rule** need requirement-named sequence-fuzz
   tests that generate random instruction sequences. Check every scoped rule
   after each attempted instruction, including rejected ones: failures must
   leave program state and token balances unchanged. Preserve failing seeds
   for replay (`LENDING_FUZZ_SEED=<n>`).
4. Keep traceability both ways: every implemented requirement has tests.
   Gaps land in the spec and tests first, never in a claim of completion.

For each implementation handoff, run `scripts/handoff.py --ticket <id>` and
fill in its red/green evidence fields. Once a task is done, file the findings
to mempal under the `collateralized_lending` wing. Passing example tests alone
do not satisfy a Rule requirement's sequence-fuzzing obligation.

<!-- graft:start -->
## Graft — repo context graph

This repo is indexed in `graft/` (nodes carry exact file:line spans). For ANY
task here, get context from the graph before grepping or opening source files;
re-ask freely and reuse literal identifiers you already have.

- Understand or edit something → `graft ask "<task>" --source` (top node IS
  the answer; cite its `covers:` spans). Add `--full` when the crux isn't enough.
- Exhaustive ("every caller/occurrence") → `graft grep "<literal>"` (ranked
  ask results are top-N, not complete); raw `grep -rn` only for unindexed files.
- Skim an API surface → `graft skeleton <file>`.
- Blast radius → `graft callers <sym>` (`--direction out`, `--depth N`).
- Lost → `graft map`, then `graft/INDEX.md`.

Open a truncated span at its exact range before finalizing; otherwise open
source files only at the node's file:line — never re-read whole files.
After big code changes, refresh with `graft build` (deterministic, $0).
<!-- graft:end -->

<!-- BEGIN BEADS INTEGRATION v:1 profile:minimal hash:46cd31e7 -->
## Beads Issue Tracker

This project uses **bd (beads)** for issue tracking. Run `bd prime` to see full workflow context and commands.

### Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work
bd close <id>         # Complete work
```

### Rules

- Use `bd` for ALL task tracking — do NOT use TodoWrite, TaskCreate, or markdown TODO lists
- Run `bd prime` for detailed command reference and session close protocol
- Use `bd remember` for persistent knowledge — do NOT use MEMORY.md files

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.

## Agent Context Profiles

The managed Beads block is task-tracking guidance, not permission to override repository, user, or orchestrator instructions.

- **Conservative (default)**: Use `bd` for task tracking. Do not run git commits, git pushes, or Dolt remote sync unless explicitly asked. At handoff, report changed files, validation, and suggested next commands.
- **Minimal**: Keep tool instruction files as pointers to `bd prime`; use the same conservative git policy unless active instructions say otherwise.
- **Team-maintainer**: Only when the repository explicitly opts in, agents may close beads, run quality gates, commit, and push as part of session close. A current "do not commit" or "do not push" instruction still wins.

## Session Completion

This protocol applies when ending a Beads implementation workflow. It is subordinate to explicit user, repository, and orchestrator instructions.

1. **File issues for remaining work** - Create beads for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **Handle git/sync by active profile**:
   ```bash
   # Conservative/minimal/default: report status and proposed commands; wait for approval.
   git status

   # Team-maintainer opt-in only, unless current instructions forbid it:
   git pull --rebase
   bd dolt push
   git push
   git status
   ```
5. **Hand off** - Summarize changes, validation, issue status, and any blocked sync/commit/push step

**Critical rules:**
- Explicit user or orchestrator instructions override this Beads block.
- Do not commit or push without clear authority from the active profile or the current user request.
- If a required sync or push is blocked, stop and report the exact command and error.
<!-- END BEADS INTEGRATION -->

<!-- BEGIN BEADS CODEX SETUP: generated by bd setup codex -->
## Beads Issue Tracker

Use Beads (`bd`) for durable task tracking in repositories that include it. Use the `beads` skill at `.agents/skills/beads/SKILL.md` (project install) or `~/.agents/skills/beads/SKILL.md` (global install) for Beads workflow guidance, then use the `bd` CLI for issue operations.

### Quick Reference

```bash
bd ready                # Find available work
bd show <id>            # View issue details
bd update <id> --claim  # Claim work
bd close <id>           # Complete work
bd prime                # Refresh Beads context
```

### Rules

- Use `bd` for all task tracking; do not create markdown TODO lists.
- Run `bd prime` when Beads context is missing or stale. Codex 0.129.0+ can load Beads context automatically through native hooks; use `/hooks` to inspect or toggle them.
- Keep persistent project memory in Beads via `bd remember`; do not create ad hoc memory files.

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.
<!-- END BEADS CODEX SETUP -->
