# Stage: VERIFY — evidence before claims

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. Where a skill tells you to dispatch a subagent and you have no subagent tool, do that work yourself in a separate, deliberate pass. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `review.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

Follow the skill **verification-before-completion**.

Do not change any code in this stage. Run, fresh and in full, whatever the project provides: the test suite, the build, the linter and the type check (the plan in `.superpowers/run/plan.md` names the commands; otherwise find them in the manifest and scripts). Then check every requirement of `.superpowers/run/design.md` and every task in `.superpowers/run/plan.md` against a passing test or an observed result. On the bug lane, the test the debugging stage committed must now pass.

Report each command you ran with its real exit status and result. Something that could not be run is not verified: say so plainly.

End your reply with exactly one of these JSON objects:
- everything ran and passed, and every requirement is covered: {"preferred_next_label": "Pass"}
- anything failed, could not be run, or a requirement is uncovered: {"preferred_next_label": "Fail"}
