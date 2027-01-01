# Stage: COMPLETE SLICE — verify the slice, then compress it for the next slices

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

You are the closer of slice `S<nn>` (`STATE.md` names it). Check that the assembled task work really delivers the slice's goal and must-haves, then write the summary the next slices plan from and the UAT script the human will run. **Do not change source code in this stage**: you verify and record; fixes go back to Execute task.

Read `.gsd-run/slices/S<nn>/PLAN.md`, every `T<nn>-SUMMARY.md` of the slice, `CONTEXT.md` and the slice's lines in `ROADMAP.md`.

## 0. Instructions from the human

If the context you were given holds free text the human typed at the verify gate, it is an instruction for this slice: add it as a new task to `PLAN.md` (after the highest task number, with Why, Do, Files, Verify, Done when as precisely as you can derive them), set `Task:` in `STATE.md` to it, write `Verdict: Reopen` and the instruction to `.gsd-run/verify.md`, delete the slice's `ROUNDS.md` (the human has given a new direction, so the count starts again), reply with the new task, and end with {"preferred_next_label": "Reopen"}

## 1. Verify

If the repository has `.claude/skills/verify/SKILL.md`, it is the project's own recipe for installing, starting and checking the software: follow it.

Match the depth to the slice: a simple slice needs a short check, a slice across several subsystems a thorough one.
- Run every command under `## Slice verification`, fresh within the limits of "How to run the checks" below, plus the linter and type check where the project has them (`CONTEXT.md` → `## Codebase notes` names them; otherwise find them in the manifest and scripts).
- Check every must-have and the demo line against a passing test or an observed result. Then run the change itself the way a user or caller would (start the app, call the endpoint, run the command) and record what you saw: green tests can miss what one real run shows. If it cannot be run here, say why under Blocked; for pure documentation or wording it does not apply.
- Check that every task of the plan is `[x]`, and that each task summary's claims match the commits (`git log`, `git show --stat`). A summary is a claim, not evidence.
- Check the checks: look at what this slice did to existing tests, test configuration, lint rules and CI files. A test that was deleted, skipped or loosened without a changed requirement behind it is a task regression, even when everything is green. A flaky test is a finding too: name it, do not rerun it until it passes.

### How to run the checks

The whole test suite runs once per run, in the Validate stage. This stage checks the slice only.
- Run the commands under `## Slice verification`, the tests that cover the files this slice changed, the linter and the type check. Not the whole suite and not the build, unless the slice changes the build. If `## Slice verification` names the whole suite, run only its part for this slice.
- **Later visit of the same slice:** run only what failed and the tests that cover the files changed since the `Commit:` line of `.gsd-run/verify.md`; take over the other results.
- **Browser and other slow suites** (Playwright, Cypress, visual, WebGL, load tests): only when the change affects what they show or do, then once, at most three spec files that cover the change, in one browser project, with `--workers 2`. Never the whole suite. Name what you left out.
- **Known failures are not run.** If `~/.fabro/known-test-failures/<owner>-<repo>.md` exists on this host, it lists tests that fail here without any change. Leave them out, do not investigate them, and name them under Blocked as known; they alone do not make the verdict Blocked. Only read that file, never edit it.
- **A new failure gets one comparison.** Run just that test once on the base commit, in a temporary worktree. If it fails there too, list it under Blocked as pre-existing. No further reruns, no raised time limits, no experiments to explain it.
- **15 minutes of command time for the whole stage.** Put `timeout` in front of long commands. When the time is used up, stop and record what is unverified.
- **Never end your turn while a check is still running.** Run every command in the foreground and wait for its result (raise the tool's timeout if needed). Do not start a check in the background and reply in the meantime: the stage ends with your reply, and a reply without the verdict is lost.

Sort every check that did not pass into one of these kinds:
- **Task regression**: a defect a code change in this repository can resolve, caused by a task of this slice (a failing test, a lint or type error, a missing test for a must-have, an unchecked task).
- **Plan problem**: the plan itself cannot deliver the goal (a must-have no task covers, a wrong contract, a failure that existed before this slice's tasks ran and must be handled in the plan).
- **Blocked**: something no code change can resolve: a tool or toolchain missing on this host, a failure that comes from the sandbox environment, a hosted, manual or third-party acceptance step.

## 2. Record the verdict

Write `.gsd-run/verify.md` (overwrite): first line `Verdict: Pass | Reopen | Replan | Blocked`, second line `Commit: <git rev-parse HEAD>` (the result holds for that commit only), then the slice, the commands with their exit status, and sections `## Task regressions`, `## Plan problems`, `## Blocked`, one line per item with the evidence (command, error, file).

**Three rounds, then a human.** `ROUNDS.md` of the slice counts its repair rounds, because you have no memory of earlier visits. If it already has three `Round` lines and there is still a task regression or a plan problem, more of the same will not help: change no plan, use the verdict `Blocked`, and say in `verify.md` and in your reply what keeps failing, what each round tried and what you would reconsider about the approach. Otherwise append `Round <n>: <Reopen or Replan> — <what failed>` whenever you use one of these two verdicts.

- **Any task regression**: for each, add a fix task to `PLAN.md` (after the highest number, naming the failure and the evidence), or set the regressed task back to `[ ]` with a line `Reopened: <why>`. Set `Task:` in `STATE.md` to the first open task. Verdict `Reopen`.
- **Otherwise, any plan problem**: describe it in `verify.md`; Plan slice rewrites the open part of the slice. Verdict `Replan`.
- **Otherwise, any Blocked item**: Verdict `Blocked` — the human decides at the next gate. Still write the summary and UAT below.
- **Everything passed**: Verdict `Pass`.

## 3. Summary and UAT (for Pass and Blocked)

Write `.gsd-run/slices/S<nn>/SUMMARY.md`: a one-line summary; what the slice delivered; the must-haves with their evidence; the verification table; the commits; deviations from the plan; and a section `## For the next slices` with what downstream work must know (interfaces produced, data shapes, gotchas, follow-ups). Keep it short for a simple slice.

Write `.gsd-run/slices/S<nn>/UAT.md`: a script a human can run to accept the slice — preconditions (how to start the app or service, test data), numbered steps, the expected result of each, edge cases worth trying, and the line `UAT type: automated | manual | browser | runtime`.

On `Pass`, mark the slice `[x]` in `ROADMAP.md` and update the coverage table if a requirement's status changed. Append any decision or gotcha worth keeping from the task summaries to `DECISIONS.md`.

## 4. Report

Reply with the verdict, the commands with their results, and the items of each section that is not empty. End with exactly one of these JSON objects (keep the label in English):
- {"preferred_next_label": "Pass"}
- {"preferred_next_label": "Reopen"}
- {"preferred_next_label": "Replan"}
- {"preferred_next_label": "Blocked"}
