# Stage: PLAN SLICE — reassess the roadmap, then plan the next slice into tasks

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

Read `.gsd-run/CONTEXT.md`, `ROADMAP.md`, `DECISIONS.md`, `STATE.md`, and the `SUMMARY.md` of every completed slice under `.gsd-run/slices/`. Do not write code in this stage.

## 1. Why you are here

Find out from the files and the context you were given which case applies:
- **First slice**: the human just approved the roadmap. No slice is complete.
- **A slice was just completed** (`STATE.md` names a slice whose roadmap line is `[x]`): reassess the roadmap (step 2), then plan the next one.
- **Verification accepted with open points**: the context you were given shows that the human chose Continue at the verify gate. Mark the current slice `[x]` in the roadmap with ` (accepted with open points, see .gsd-run/verify.md)`, then reassess (step 2) and plan the next one. Check this case before Replan.
- **Replan**: `STATE.md` names a slice that is still `[ ]` and its `PLAN.md` exists — the Execute or Complete stage found that the plan cannot work. The reason is in the last `T<nn>-SUMMARY.md` (a `Blocker:` line) or in `.gsd-run/verify.md` (`Verdict: Replan`). Rewrite the open tasks of that same slice (keep `[x]` tasks and their numbers; add new tasks after the highest number) and continue at step 4. If the reason is a `Blocker:` line (not a verdict in `verify.md`, which Complete slice has counted), append `Round <n>: Replan — <reason>` to the slice's `ROUNDS.md`. Read its earlier lines and do not plan again what already failed.
- **Remediation**: the Validate or Complete milestone stage appended remediation slices to the roadmap (`.gsd-run/VALIDATION.md` or `MILESTONE.md` says why). Plan the first open one.

## 2. Reassess the roadmap (only after a completed slice)

Decide whether the remaining slices still make sense given what was really built (the slice summaries, especially their `## For the next slices` sections). **Bias strongly toward "the roadmap is fine."** Change it only on concrete evidence: a remaining slice is now unnecessary, wrong, too big, in the wrong order, or a new slice is needed. Completed slices are never changed. When you change it, edit `ROADMAP.md` in place, keep the coverage table true, and append a line per change to `DECISIONS.md`.

## 3. Pick the slice

Take the first slice in `ROADMAP.md` that is `[ ]` and whose dependencies are all `[x]`.

**If no slice is left open**: write `Slice: none` and `Task: none` to `STATE.md`, reply with one paragraph listing the completed slices, and end with exactly: {"preferred_next_label": "Milestone done"}

## 4. Plan it against the real code

Verify every assumption of the roadmap against the code and the earlier slice summaries. Explore enough to confirm paths, boundaries and verification commands. The executor of each task later starts with an empty context and gets only the task text, this slice plan and the summaries, so put everything it needs into the task.

Write `.gsd-run/slices/S<nn>/PLAN.md` (create the directory):

```
# S<nn> — <title>

Goal: <from the roadmap>
Demo: <from the roadmap>
Requirements: <ids>

## Must-haves
- <observable truth that must hold when the slice is done>

## Slice verification
- `<command>` — <what it proves>
(the commands Complete slice runs; real tests or executable assertions for any non-trivial slice)

## Tasks
- [ ] T01 — <title>
  Why: <one line>
  Do: <the steps, concrete: files, functions, the test to write first>
  Files: <paths created or changed>
  Inputs: <paths read; a file that does not exist yet must come from an earlier task>
  Verify: `<simple command>` (no pipes or redirects; join separate checks with `&&`)
  Done when: <observable result>

## Risks and failure modes
(only where they apply: threat surface, failure modes, negative tests, observability)
```

Rules:
- **Right-size the tasks.** A task fits one focused session: usually one to five files and one verify command. A simple slice can be one task. Split only where context, ownership or verification boundaries make it necessary.
- Order the tasks so each one's inputs exist when it runs. Tests come with the code they test, in the same task.
- Verify commands, for tasks and for the slice, name the test files that cover the change, never the whole suite: the Validate stage runs that once.
- Verify commands must be safe and repeatable; tests must not read `.gsd-run/` or other git-ignored files.
- Self-check before you finish: every must-have is produced by some task, every file in the context's scope for this slice appears in a task, every path is real or produced by an earlier task, the verification really proves the demo line.

Write `STATE.md` as `Slice: S<nn>` and `Task: T01`, and append any structural decision to `DECISIONS.md`.

## Report

Reply with the slice, its must-haves and its tasks (one line each), and any roadmap change from step 2 with its reason. End with exactly: {"preferred_next_label": "Planned"}
