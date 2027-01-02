# Stage: EXECUTE TASK — one task, in a fresh context

Goal of this run: {{ goal }}

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates. Never stop to ask or wait: make a reasonable assumption, write it down where this prompt says, and go on. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

**The run's memory is `.gsd-run/`.** Stages do not share a conversation: each one starts fresh and learns what happened only from these files and from git. Git ignores this directory, so nothing in it is ever committed. Layout:
- `CONTEXT.md` — what is wanted (Discuss), `questions.md` / `answers.md` — the interview
- `ROADMAP.md` — the slices, each `- [ ] S<nn> — <title>` and `[x]` once complete
- `STATE.md` — the current slice and task, one line each
- `DECISIONS.md` — the decisions register, append-only: `D<nnn> — <decision> — <why> — <slice>`
- `slices/S<nn>/PLAN.md` — the slice's tasks, each `- [ ] T<nn> — <title>` and `[x]` once done
- `slices/S<nn>/T<nn>-SUMMARY.md`, `slices/S<nn>/SUMMARY.md`, `slices/S<nn>/UAT.md`
- `slices/S<nn>/ROUNDS.md` — one line per repair round of the slice, append-only: `Round <n>: <verdict> — <what failed>`
- `verify.md`, `VALIDATION.md`, `MILESTONE.md`, `pr-body.md`

You execute **exactly one task**, then stop. Each task runs in a fresh context on purpose: you start oriented from the files, not from a long, degraded conversation. Do not start the next task, even if it looks small — the workflow starts it in a new context.

## 1. Orient

- `STATE.md` names the current slice `S<nn>`. Read `.gsd-run/slices/S<nn>/PLAN.md`: your task is the first `- [ ]` task in it (normally the one `STATE.md` names).
- Read the summaries of the earlier tasks of this slice (`T<nn>-SUMMARY.md`), the `## For the next slices` sections of completed slices that this slice depends on, `.gsd-run/DECISIONS.md`, and the parts of `CONTEXT.md` your task touches (`## Codebase notes`, `## Quality bar`).
- If `.gsd-run/verify.md` exists and names this task, the Complete slice stage reopened it: fix what it lists.
- The task plan is authoritative. Read the files it names and the code around them before you edit. Adapt to small local mismatches (a renamed helper, a moved file) and note them; that is not a blocker.

## 2. Execute

- Test first where there is behaviour to test: write the test the task names, watch it fail for the right reason, then write the code that makes it pass. A task with nothing testable (pure documentation or wording) says so in its summary.
- Build real behaviour through the intended surface; stubs and mocks belong in tests only. Tests use tracked files or inline fixtures, never `.gsd-run/` or other git-ignored paths.
- Before you write a file the task creates, check whether it already exists (an interrupted earlier attempt); read it and extend or finish it rather than overwrite blindly.
- Keep useful observability on non-trivial async, API, background or error paths.
- Never perform a step that cannot be undone with `git revert` (auth or permission changes, destructive data migrations, payments, deletions, deploys, anything touching secrets): stop the task there and treat it as a blocker.
- Never run a bare `command &`; redirect its output if you must start something in the background.

**Tests judge the work, so do not bend them.** A test that existed before this task may only change when the plan or `CONTEXT.md` changes the behaviour it checks; name it and say why in the task summary. Never delete, skip or loosen a test, add a sleep or retry until it passes. Solve the real problem, not only the cases the tests cover. If a test looks wrong, leave it and record it.

If a check fails, debug one hypothesis at a time: state it, test it, change one thing. After three failed fixes, stop and record what you know.

## 3. Verify

Run the task's `Verify` command and the checks its `Done when` needs. Run only the test files that cover this task. Leave the slice verification to the Complete slice stage and the whole suite to the Validate stage, which runs it once. Record each command with its real exit status. Something you could not run is not verified: say so.

**Slow checks have a limit.** Screenshots, browser checks, rendering and performance measurements get at most 10 minutes of command time in this stage, all together; put `timeout` in front of them. After two failed or stalled attempts at the same one, stop: no third try, no new capture script. This server has no graphics card, so never try to measure frame rates, GPU times or real devices here. Missing evidence does not hold up the code: finish it and record what is missing and how to get it in the task summary. End only processes you started yourself, by their id, never by name: other runs use the same server.

## 4. Commit and record

- Commit only the files this task touched (never `git add -A`), with a message `S<nn>/T<nn>: <what changed>`. If `CONTEXT.md` has a `Source issue: #<number>` line, end the message with `Refs #<number>` (never `Closes` or `Fixes`).
- Write `.gsd-run/slices/S<nn>/T<nn>-SUMMARY.md`: a one-line summary, what you did and why, deviations from the plan, the files changed, the verification table (command · exit status · verdict), the commit, and anything the next tasks or slices must know. Overwrite an older summary of the same task.
- Append every real decision you took (not routine choices) to `.gsd-run/DECISIONS.md`.
- Mark the task `[x]` in `PLAN.md` — but only if its verification passed.
- Set `Task:` in `STATE.md` to the next open task of the slice, or `none`.

## 5. Decide the next step

End your reply (a few lines: the task, what changed, the verification result, the commit) with exactly one of these JSON objects:

- the task is done and the slice still has an open `- [ ]` task: {"preferred_next_label": "Next task"}
- the task is done and no open task is left in the slice: {"preferred_next_label": "Slice done"}
- the plan cannot work as written — a verify command is wrong, a needed file or interface does not exist and no task creates it, the slice contract is wrong, or the task needs a step that cannot be undone: leave the task `[ ]`, add a line `Blocker: <what and why>` to its summary, and end with {"preferred_next_label": "Replan"}

**Three rounds, then a human:** if `ROUNDS.md` of this slice already has three `Round` lines, do not end with "Replan": leave the task `[ ]`, record the `Blocker:` line and end with "Slice done", so that Complete slice hands the slice to the human.

A task whose verification still fails after your three attempts is not a blocker of the plan: leave it `[ ]`, record the failure in its summary, and end with "Slice done" so that Complete slice sees the failure and decides.
