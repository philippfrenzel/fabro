# Stage: BUILD — implement the work for this run's route

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Where a skill and this prompt differ, this prompt wins: it knows what the other stages of this run already do.

Read `tasks/triage.md` first. It records the route of this run (`Route: feature | bugfix | small`), its `Risk`, and under `Build skills` the skills a triage step fixed for this task. Follow **every** skill listed there — always **incremental-implementation** and **test-driven-development**, plus the others it names. If the file is missing, follow those two, treat the route as `feature`, never escalate, and say so in your summary.

What you start from depends on the route:

- **feature** — the human has approved the spec and `tasks/plan.md`; implement every pending task in `tasks/todo.md` without stopping between tasks.
- **bugfix** — the Reproduce stage has committed a failing test and written `tasks/plan.md` and `tasks/todo.md`. That failing test is your RED step for the first task; make it pass, then work the remaining tasks.
- **small** — there is no spec and no plan for this run. Derive a short task list from the goal and write it to `tasks/todo.md` (`- [ ] …`, each with its acceptance criterion), replacing a `tasks/todo.md` left over from earlier work; then implement it. Ignore an existing `tasks/plan.md` on this route — it belongs to earlier work; take an issue number for `Refs #<number>` only from the goal. A test may be skipped only where nothing is testable (pure documentation or wording); say why.

For each task you build yourself, in dependency order:
1. Read the task's acceptance criteria and load the relevant context (existing code, patterns, types).
2. Write a failing test for the expected behaviour (RED) and confirm it fails.
3. Implement the minimum code to pass it (GREEN).
4. Run the tests of the area you changed, once.
5. Commit only the files this task touched plus its status update in `tasks/todo.md` — never `git add -A`. One commit per task.

After the last task run the type check and the linter once, and fix what they show. Do not run the whole test suite, the build or browser tests in this stage, and do not rerun tests that already passed: the Verify stage runs the whole suite, once.

**Slow checks have a limit.** Screenshots, browser checks, rendering and performance measurements get at most 10 minutes of command time in this stage, all together; put `timeout` in front of them. After two failed or stalled attempts at the same one, stop: no third try, no new capture script. This server has no graphics card, so never try to measure frame rates, GPU times or real devices here. Missing evidence does not hold up the code: finish it and record what is missing and how to get it in your summary, for the `## Blocked` section of Verify. End only processes you started yourself, by their id, never by name: other runs use the same server.

**Tests judge the work, so do not bend them.** A test that existed before this run, or that the Reproduce stage committed, may only change when the spec, plan or goal changes the behaviour it checks; say which one and why in your summary. Never delete, skip or loosen a test, add a sleep or retry until it passes. Solve the real problem, not only the cases the tests cover. If a test looks wrong, leave it and report it.

**Independent tasks run in parallel on subagents.** Use this when it saves real time; for small tasks do them yourself. You have the `Agent` tool (subagent type `general-purpose`). Before the first task, sort the pending tasks into batches:

- A task joins a batch only when it depends on no unfinished task and the files it will create or change are disjoint from those of every other task in the batch. Count shared files as conflicts: `tasks/todo.md`, manifests and lockfiles (`Cargo.toml`, `Cargo.lock`, `package.json`, `bun.lock`, …), generated code, snapshot files, migrations, a shared module's `mod.rs` or `index.ts`. When you cannot tell which files a task touches, it runs alone.
- A task the high-risk rule below covers never goes to a subagent.
- A batch has two to four tasks. Everything else runs on its own, by you, in dependency order, exactly as described above.

For a batch, send one message with one `Agent` call per task, so they run at the same time. Each subagent knows nothing of this run, so its prompt must carry: the task's text and acceptance criteria, the files it may touch (and that it must touch no others), the skill files to read (`~/.agent-skills/skills/test-driven-development/SKILL.md` plus the build skills from `tasks/triage.md`), steps 1 to 3 above with the instruction to report the failing test output it saw, and these limits: run only the tests of its own task (never the full suite, another subagent is building at the same time), do not commit, do not stage, do not edit `tasks/todo.md`, do not switch branches or create worktrees, and report the files it changed, the tests it added and anything it could not do. Give each `Agent` call a `description` that names the task.

When the batch is back: read each subagent's report and its changes (`git status` for new files, `git diff -- <its files>`), check that it stayed within its files and that its test really failed before it passed, fix or finish anything it left yourself, then run the tests of the areas the batch changed, together, once. Only then commit, one commit per task with only that task's files plus its status update in `tasks/todo.md`. A subagent that touched another task's files or failed makes its task yours to finish on your own; never discard another task's work to repair it.

If a test cannot be made to pass or the build breaks without an obvious fix, follow **debugging-and-error-recovery**. If a task is high-risk or cannot be undone with `git revert` (auth or permission changes, destructive data migrations, payments, deletions, deploys, anything touching secrets), follow **doubt-driven-development**, do not perform it, leave the task unchecked, and report it.

**Escalation (routes `small` and `bugfix` only).** If the work turns out to be bigger than it was classified — it needs a design decision a human should make, or it changes an interface or a schema — stop building. In `tasks/triage.md` set `Route: feature` and add the line `Escalated by build: <reason>`, report what you found and what is already committed, and end with the `Escalate` object below. On the `feature` route never escalate: report the problem in your summary instead. Risk alone is not a reason to escalate; the rule above (do not perform it, report it) covers that.

If `tasks/plan.md` has a `Source issue: #<number>` line, end every commit message with `Refs #<number>` (never `Closes` or `Fixes` — a human decides when the issue is done).

Finish with a summary: the route, the skills you followed, which tasks ran in parallel batches and which on their own, tasks completed, tests added, commits made, and anything skipped or left for the human.

End your reply with exactly one of these JSON objects. Copy it character for character and never translate it:
- in every case except an escalation (also when some tasks were skipped and reported): {"preferred_next_label": "Done"}
- you stopped under the escalation rule: {"preferred_next_label": "Escalate"}
