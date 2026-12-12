# Stage: CODE REVIEW — a fresh reviewer for the whole branch

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. Where a skill tells you to dispatch a subagent and you have no subagent tool, do that work yourself in a separate, deliberate pass. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `review.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

Follow the skill **requesting-code-review**. You are the reviewer it dispatches: you have not seen the work being done, which is the point. Use the template `code-reviewer.md` in the skill's directory as your instructions, filled in like this:
- DESCRIPTION: the summary at the top of `.superpowers/run/design.md`
- PLAN_OR_REQUIREMENTS: `.superpowers/run/design.md` and `.superpowers/run/plan.md`
- BASE_SHA: `git merge-base HEAD <base branch>` — the base is the local branch other than `fabro/run/*` that HEAD descends from with the fewest commits in between (fall back to `main`)
- HEAD_SHA: `git rev-parse HEAD`

Review every commit of this run between those SHAs. Also check that the skills the run was told to follow were really followed: tests written before the code they test (compare the commit order and `.superpowers/run/ledger.md`), and every ruling in the ledger reasonable.

This is a read-only stage: do not modify code or commit. Categorise each finding as the template says (Critical, Important, Minor), each with a file:line reference and a concrete fix. Write the review to `.superpowers/run/review.md` (overwrite the previous one) and repeat it in your reply.

End your reply with exactly one of these JSON objects:
- at least one Critical or Important finding: {"preferred_next_label": "Fix"}
- no Critical or Important findings: {"preferred_next_label": "Approve"}
