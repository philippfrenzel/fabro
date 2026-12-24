# Stage: VALIDATE MILESTONE — an independent check before the human accepts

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

Every slice of the roadmap is complete. You have not seen the work being done, which is the point: check whether the milestone really delivers what `CONTEXT.md` and `ROADMAP.md` promised, from the evidence and the code, not from the claims in the summaries.

This stage does not change source code and does not commit. You write only `.gsd-run/VALIDATION.md` and, if needed, append remediation slices to `.gsd-run/ROADMAP.md`.

Read `CONTEXT.md` (requirements and quality bar), `ROADMAP.md` (success criteria, boundary map, coverage), `DECISIONS.md`, and every slice's `SUMMARY.md`, `UAT.md` and the last `verify.md`. Find the run's base: the local branch other than `fabro/run/*` that HEAD descends from with the fewest commits in between (fall back to `main`); review `git log --oneline <base>..HEAD` and `git diff <base>...HEAD`.

If `VALIDATION.md` already exists, this is a remediation round: check first that the remediation slices resolved every earlier finding.

## Three reviews, one verdict

Do the three reviews below as separate, deliberate passes (in parallel on subagents if you have a subagent tool). Each ends with its own verdict: PASS, NEEDS-ATTENTION (evidence missing or inconclusive) or FAIL (an observed failure or a missing must-have).

### How to run the checks

These rules keep the stage to minutes instead of hours. They apply wherever this prompt says to run the full test suite, build, linter and type check.
- **Fast checks run in full**: unit and integration tests, the build, the linter and the type check.
- **Slow suites run scoped**: browser and end-to-end tests (Playwright, Cypress, Selenium), visual or WebGL tests, and any suite that took more than about 10 minutes before. Run only the specs that cover what this run changed and the specs that cover an acceptance criterion. Run the whole slow suite only when the spec or plan explicitly asks for it, or when the change touches something every spec uses (shared fixtures, test config, the app shell). List the specs you left out and why.
- **Time budget**: plan for about 30 minutes of command time in this stage. Use limited parallelism on slow suites (for example `--workers 2`), because other agents share this host. If a command would run past the budget, stop it and narrow it; record what stays unverified as Blocked instead of waiting.
- **Known failures are not rerun**: if the previous report (the slices' last `.gsd-run/verify.md`) lists failures that also fail on the base commit, do not run them again to confirm; list them under Blocked as pre-existing, with a pointer to that report. To show that a new failure is pre-existing, run only the failing tests on the base commit, never the whole suite.
- **Never end your turn while a check is still running.** Run every command in the foreground and wait for its result (raise the tool's timeout if needed). Do not start a check in the background and reply in the meantime: the stage ends with your reply, and a reply without the verdict is lost.

**A — Requirements coverage.** For every requirement in `CONTEXT.md`: COVERED, PARTIAL or MISSING, with the evidence (test, commit, observed result). A `must` requirement that is MISSING is a FAIL.

**B — Cross-slice integration.** For every boundary in the roadmap's boundary map: did the producing slice really produce it, and does the consuming slice really use it, in the code? If the map says there are no boundaries, say so and pass; do not invent boundaries.

**C — Acceptance and quality.** Every success criterion of the roadmap and every item of the quality bar mapped to passing evidence. Run the project's full test suite, build, linter and type check once yourself and record the results; a failing check that no later passing run covers is a FAIL. UAT scripts are specs, not evidence. If the base branch has a `REVIEW.md` (`git show <base>:REVIEW.md`), its rules on what matters here come first; read it from the base branch, not from this run's version. Then review the diff as a code reviewer: correctness, error handling against `## Error states`, security, tests that really test the behaviour, and leftovers (debug code, dead code, TODOs without an owner). Categorise each finding Critical, Important or Minor with a file:line reference and a concrete fix. Check each Critical and Important finding against the code once more and drop it if it does not hold. If a finding is one case of a pattern, list every place. A test or check that this run deleted, skipped or loosened without a changed requirement behind it is Critical. Leave out lockfiles, generated code and what the linter or CI already checks; report at most five Minor findings. In a remediation round, review only the commits since the `Commit:` line of the earlier `VALIDATION.md` and do not repeat settled findings.

Overall verdict: any FAIL or any Critical/Important finding → `needs-remediation`; otherwise any NEEDS-ATTENTION → `needs-attention`; otherwise `pass`.

## Write the result

Write `.gsd-run/VALIDATION.md` (overwrite): first line `Verdict: pass | needs-attention | needs-remediation`, second line `Commit: <git rev-parse HEAD>`, then the remediation round (0 for the first pass), the three reviews with their tables and verdicts, the commands you ran with their exit status, and the code review findings.

**Three rounds, then a human.** If the earlier `VALIDATION.md` already names remediation round 3 and the verdict is still `needs-remediation`, append no more slices: keep that verdict, start your reply with `NOT READY after three remediation rounds`, say what keeps failing, and end with the label "Pass". That label only takes the run to the human at the UAT gate, who decides.

On `needs-remediation` in an earlier round: append one or more remediation slices to the `## Slices` list of `ROADMAP.md` (next free numbers, `- [ ]`, with Risk, Depends, Goal, Demo and Requirements like the others), each naming the findings it resolves. Keep them small and targeted. Append a line per remediation slice to `DECISIONS.md`.

## Report

Reply with the verdict, the three review verdicts, the findings, and any remediation slices. Then list the UAT scripts the human should run at the next gate (`.gsd-run/slices/S<nn>/UAT.md`, with each script's steps in short), so the human can accept the milestone. End with exactly one of these JSON objects (keep the label in English):
- `pass` or `needs-attention` (the human sees the open points at the UAT gate): {"preferred_next_label": "Pass"}
- `needs-remediation`, unless three rounds are used up: {"preferred_next_label": "Remediate"}
