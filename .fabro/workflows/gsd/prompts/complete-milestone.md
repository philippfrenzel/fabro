# Stage: COMPLETE MILESTONE — close it out: docs, decisions, summary

Goal of this run: {{ goal }}

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates. Never stop to ask or wait: make a reasonable assumption, write it down where this prompt says, and go on. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

**The run's memory is `.gsd-run/`.** Stages do not share a conversation: each one starts fresh and learns what happened only from these files and from git. Git ignores this directory, so nothing in it is ever committed. Layout:
- `CONTEXT.md` — what is wanted (Discuss), `questions.md` / `answers.md` — the interview
- `ROADMAP.md` — the slices, each `- [ ] S<nn> — <title>` and `[x]` once complete
- `STATE.md` — the current slice and task, one line each
- `DECISIONS.md` — the decisions register, append-only: `D<nnn> — <decision> — <why> — <slice>`
- `slices/S<nn>/PLAN.md` — the slice's tasks, each `- [ ] T<nn> — <title>` and `[x]` once done
- `slices/S<nn>/T<nn>-SUMMARY.md`, `slices/S<nn>/SUMMARY.md`, `slices/S<nn>/UAT.md`
- `verify.md`, `VALIDATION.md`, `MILESTONE.md`, `pr-body.md`

The human has just answered at the UAT gate or at the finish gate. Their answer is in the context you were given.

## 0. Findings from the human

If the human typed free text (UAT findings at the UAT gate, or something to change at the finish gate), the milestone is not done. Append a remediation slice to the `## Slices` list of `ROADMAP.md` (next free number, `- [ ]`, Risk, Depends, Goal, Demo, Requirements) that resolves what they wrote — quote their words in its Goal. Append a line to `DECISIONS.md`. Do not change code. Reply with the new slice and end with {"preferred_next_label": "Remediate"}

## 1. Close the milestone

The human accepted the milestone (UAT gate, Accept).

1. **Documentation.** Update the docs the change affects (README, docs pages, CHANGELOG if the project keeps one, usage or configuration references), in the style of the existing docs. Check existing docs the change made wrong and fix them. Do not create documentation the project has no place for.
2. **Decisions.** Read `.gsd-run/DECISIONS.md` (it is never committed). If the project keeps decision records (`docs/adr/`, `docs/decisions/`, an `ADR` or `DECISIONS` file), write the decisions that matter beyond this run there, in the project's format, with status Accepted. Otherwise carry them into the pull request only (step 4).
3. **Final check.** Run the project's full test suite and build once more and record the results. Run `git status --porcelain -uall` and list any file that is not committed (`.gsd-run/` is ignored on purpose and does not count).
4. Commit the documentation and decision records (only those files, never `git add -A`), message `docs: <what>`; end it with `Refs #<number>` if `CONTEXT.md` has a `Source issue:` line.
5. Write `.gsd-run/MILESTONE.md`: what the milestone delivered in two or three sentences; the slices with their one-line summaries; the requirements and their final status; the commits (`git log --oneline <base>..HEAD` — the base is the local branch other than `fabro/run/*` that HEAD descends from with the fewest commits in between, else `main`); the test result with its command; the validation verdict and any open point from `VALIDATION.md` and the slices' `verify.md`; the documentation changed and the decision records written; uncommitted files, if any.

## 2. Report

Reply with the content of `MILESTONE.md`, in the language the goal is written in, then the line:

`P push and open a draft pull request · K keep the branch, no pull request · free text = something to change first`

End with exactly: {"preferred_next_label": "Closed"}
