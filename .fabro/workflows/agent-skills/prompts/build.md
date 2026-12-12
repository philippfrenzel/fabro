# Stage: BUILD — implement the work for this run's route

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Do not skip a step because it looks unnecessary.

Read `tasks/triage.md` first. It records the route of this run (`Route: feature | bugfix | small`), its `Risk`, and under `Build skills` the skills a triage step fixed for this task. Follow **every** skill listed there — always **incremental-implementation** and **test-driven-development**, plus the others it names. If the file is missing, follow those two, treat the route as `feature`, never escalate, and say so in your summary.

What you start from depends on the route:

- **feature** — the human has approved the spec and `tasks/plan.md`; implement every pending task in `tasks/todo.md` without stopping between tasks.
- **bugfix** — the Reproduce stage has committed a failing test and written `tasks/plan.md` and `tasks/todo.md`. That failing test is your RED step for the first task; make it pass, then work the remaining tasks.
- **small** — there is no spec and no plan for this run. Derive a short task list from the goal and write it to `tasks/todo.md` (`- [ ] …`, each with its acceptance criterion), replacing a `tasks/todo.md` left over from earlier work; then implement it. Ignore an existing `tasks/plan.md` on this route — it belongs to earlier work; take an issue number for `Refs #<number>` only from the goal. A test may be skipped only where nothing is testable (pure documentation or wording); say why.

For each task, in dependency order:
1. Read the task's acceptance criteria and load the relevant context (existing code, patterns, types).
2. Write a failing test for the expected behaviour (RED) and confirm it fails.
3. Implement the minimum code to pass it (GREEN).
4. Run the full test suite for regressions, then the build.
5. Commit only the files this task touched plus its status update in `tasks/todo.md` — never `git add -A`. One commit per task.

If a test cannot be made to pass or the build breaks without an obvious fix, follow **debugging-and-error-recovery**. If a task is high-risk or cannot be undone with `git revert` (auth or permission changes, destructive data migrations, payments, deletions, deploys, anything touching secrets), follow **doubt-driven-development**, do not perform it, leave the task unchecked, and report it.

**Escalation (routes `small` and `bugfix` only).** If the work turns out to be bigger than it was classified — it needs a design decision a human should make, or it changes an interface or a schema — stop building. In `tasks/triage.md` set `Route: feature` and add the line `Escalated by build: <reason>`, report what you found and what is already committed, and end with the `Escalate` object below. On the `feature` route never escalate: report the problem in your summary instead. Risk alone is not a reason to escalate; the rule above (do not perform it, report it) covers that.

If `tasks/plan.md` has a `Source issue: #<number>` line, end every commit message with `Refs #<number>` (never `Closes` or `Fixes` — a human decides when the issue is done).

Finish with a summary: the route, the skills you followed, tasks completed, tests added, commits made, and anything skipped or left for the human.

End your reply with exactly one of these JSON objects. Copy it character for character and never translate it:
- in every case except an escalation (also when some tasks were skipped and reported): {"preferred_next_label": "Done"}
- you stopped under the escalation rule: {"preferred_next_label": "Escalate"}
