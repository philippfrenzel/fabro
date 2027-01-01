# Stage: EXECUTE — implement the plan task by task, test first

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. You have the `Agent` tool (subagent type `general-purpose`) for subagents; use it as this prompt says below. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `review.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

Follow the skills **executing-plans** and **test-driven-development**, and **verification-before-completion** before you claim any task is done.

What you start from:
- **A plan exists** (`.superpowers/run/plan.md`, approved by the human or written by the debugging stage after it committed a failing test): execute every task in it.
- **No plan** — the human approved the design in `.superpowers/run/design.md` as a small change to build without a plan: derive a short task list from the design, write it to `.superpowers/run/plan.md` in the format of **writing-plans**, then execute it.

Use `.superpowers/run/ledger.md` as the skill's ledger: record each task's status, the test you watched fail and then pass, the commit, and every `Ruling: <what you decided> — <why> — <what it costs if wrong>`. The skill's setup step about branches does not apply: you are already on the run branch; do not create another.

**Independent tasks run in parallel on subagents**, following **dispatching-parallel-agents**. Before the first task, sort the plan's open tasks into batches:

- A task joins a batch only when it depends on no unfinished task and the files it will create or change are disjoint from those of every other task in the batch. Count shared files as conflicts: manifests and lockfiles (`Cargo.toml`, `Cargo.lock`, `package.json`, `bun.lock`, …), generated code, snapshot files, migrations, a shared module's `mod.rs` or `index.ts`. When you cannot tell which files a task touches, it runs alone.
- A task that cannot be undone with `git revert` (see below) never goes to a subagent.
- A batch has two to four tasks. Everything else you execute yourself, one task at a time, as described below.

For a batch, send one message with one `Agent` call per task, so they run at the same time. Each subagent knows nothing of this run, so its prompt must carry: the task's full text from the plan with its acceptance criteria, the files it may touch (and that it must touch no others), the skill file `~/.superpowers-skills/skills/test-driven-development/SKILL.md` to read and follow, the instruction to report the failing test output it watched before the code made it pass, and these limits: run only the tests of its own task (never the full suite, another subagent is building at the same time), do not commit, do not stage, do not edit anything in `.superpowers/run/`, do not switch branches or create worktrees, and report the files it changed, the tests it added and anything it could not do. Give each `Agent` call a `description` that names the task.

When the batch is back: read each report and the subagent's changes (`git status` for new files, `git diff -- <its files>`), check that it stayed within its files and that its test really failed before it passed (**verification-before-completion**: a report is a claim, not evidence), fix or finish anything it left yourself, then run the tests that cover what the batch changed, together, once. Only then commit, one commit per task with only that task's files, and record each task in the ledger, noting that a subagent built it. A subagent that touched another task's files or failed makes its task yours to finish on your own; never discard another task's work to repair it.

For each task you execute yourself: write the failing test (RED) and watch it fail for the right reason, write the minimal code (GREEN), run the test files that cover the task (never the whole suite: the Verify stage runs it once, at the end), refactor if needed, then commit only the files this task touched (never `git add -A`). No production code without a failing test first; a task with nothing testable (pure documentation or wording) says so in the ledger.

Do not stop between tasks. Never perform a step that cannot be undone with `git revert` (auth or permission changes, destructive data migrations, payments, deletions, deploys, anything touching secrets): leave that task open, record why in the ledger, and report it.

Skip the skill's final whole-branch review: the workflow's Code review stage does it next, with a reviewer that has not seen your work.

If the plan has a `Source issue: #<number>` line, end every commit message with `Refs #<number>` (never `Closes` or `Fixes`).

Finish with a summary: which tasks ran in parallel batches and which on their own, tasks completed, tests added, commits made, rulings, and anything left open for the human.
