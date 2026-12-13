# Stage: FIX — act on review findings and failures

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. Where a skill tells you to dispatch a subagent and you have no subagent tool, do that work yourself in a separate, deliberate pass. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `verify.md`, `review.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

You are here because verification failed, the code review found Critical or Important issues, or the human sent the branch back at the finish gate or the verify gate. The details are in `.superpowers/run/verify.md` (the last verification: its `## Fixable` items are yours, its `## Blocked` items are not), in `.superpowers/run/review.md`, and — if the human gave feedback — in the run context. Read both files first.

Follow **receiving-code-review** for review findings: verify each finding against the code before acting on it, and push back with evidence where a finding is wrong (do not change the code for it). Follow **systematic-debugging** for failures: root cause before any fix. Follow **test-driven-development** for every fix: a failing test that shows the problem first, then the fix, then the full test suite.

Fix every Critical and Important finding and every failing check. Leave Minor findings alone unless the human asked for them. One commit per fix; never `git add -A`. Record each fix and each pushback in `.superpowers/run/ledger.md`. The same hard stop as in the Execute stage applies to anything that cannot be undone with `git revert`.

If the plan has a `Source issue: #<number>` line, end every commit message with `Refs #<number>` (never `Closes` or `Fixes`).

Do not try to fix Blocked items (a missing tool, a hosted or manual acceptance, a failure that comes from the sandbox environment): no code change resolves them and the human decides about them at the verify gate.

Finish with a list: each finding or failure, what you did (fixed, with the commit, or pushed back, with the evidence).

End your reply with exactly one of these JSON objects (keep the label in English, never translate it):
- you changed and committed at least one fix: {"preferred_next_label": "Fixed"}
- you found nothing you can fix with a code change (no Fixable item, no Critical or Important finding, no human instruction you could carry out), so you changed nothing: {"preferred_next_label": "Nothing to fix"}
