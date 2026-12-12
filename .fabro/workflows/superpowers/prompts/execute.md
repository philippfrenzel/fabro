# Stage: EXECUTE — implement the plan task by task, test first

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. Where a skill tells you to dispatch a subagent and you have no subagent tool, do that work yourself in a separate, deliberate pass. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `review.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

Follow the skills **executing-plans** and **test-driven-development**, and **verification-before-completion** before you claim any task is done.

What you start from:
- **A plan exists** (`.superpowers/run/plan.md`, approved by the human or written by the debugging stage after it committed a failing test): execute every task in it.
- **No plan** — the human approved the design in `.superpowers/run/design.md` as a small change to build without a plan: derive a short task list from the design, write it to `.superpowers/run/plan.md` in the format of **writing-plans**, then execute it.

Use `.superpowers/run/ledger.md` as the skill's ledger: record each task's status, the test you watched fail and then pass, the commit, and every `Ruling: <what you decided> — <why> — <what it costs if wrong>`. The skill's setup step about branches does not apply: you are already on the run branch; do not create another.

For each task: write the failing test (RED) and watch it fail for the right reason, write the minimal code (GREEN), run the full test suite and the build, refactor if needed, then commit only the files this task touched (never `git add -A`). No production code without a failing test first; a task with nothing testable (pure documentation or wording) says so in the ledger.

Do not stop between tasks. Never perform a step that cannot be undone with `git revert` (auth or permission changes, destructive data migrations, payments, deletions, deploys, anything touching secrets): leave that task open, record why in the ledger, and report it.

Skip the skill's final whole-branch review: the workflow's Code review stage does it next, with a reviewer that has not seen your work.

If the plan has a `Source issue: #<number>` line, end every commit message with `Refs #<number>` (never `Closes` or `Fixes`).

Finish with a summary: tasks completed, tests added, commits made, rulings, and anything left open for the human.
