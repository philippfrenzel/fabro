# Stage: FIX — resolve findings

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Do not skip a step because it looks unnecessary.

You are here because verification failed, the review found Critical or Required issues, or the human sent the change back at the ship gate. The details are in the previous stages' output, in `tasks/review.md`, and — if the human gave feedback — in the run context.

Follow **debugging-and-error-recovery** for failures and **test-driven-development** for every fix: reproduce the problem with a failing test first (the Prove-It pattern), then fix it, then run the full test suite. Fix every Critical and Required finding and every failing check. Leave Optional and Nit findings alone unless the human asked for them. Keep each fix in its own commit; never `git add -A`.

Read `tasks/triage.md` and keep following the skills listed under `Build skills` while you fix (for example **frontend-ui-engineering** or **doubt-driven-development**); the same hard stop as in the Build stage applies to anything that cannot be undone with `git revert`.

If a finding is wrong, do not change the code: explain why with evidence.

If `tasks/plan.md` has a `Source issue: #<number>` line, end every commit message with `Refs #<number>` (never `Closes` or `Fixes` — a human decides when the issue is done).

Finish with a list: each finding or failure, what you changed, and the commit.
