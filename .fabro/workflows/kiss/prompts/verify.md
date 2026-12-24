# Stage: VERIFY — prove it works

Goal of this run: {{ goal }}

Do not change production code in this stage. Read `.kiss/analysis.md` (commands, acceptance criteria) and, if it exists, the previous `.kiss/verify.md`.

If the repository has `.claude/skills/verify/SKILL.md`, it is the project's own recipe for starting and checking the software: follow it.

Run the project's checks: the unit and integration tests, the build, the linter and the type check, in full. Run slow suites (browser, end-to-end, visual) scoped to the specs that cover what this run changed and the acceptance criteria, with limited parallelism (for example `--workers 2`), because other agents share this host. Plan for about 30 minutes of command time. Run every command in the foreground and wait for it; never end your turn while a check still runs. A failure listed as pre-existing in the previous report is not run again; to show that a new failure is pre-existing, run only that test on the base commit (`git merge-base HEAD origin/HEAD`, in a temporary worktree).

Then run the change itself the way a user or caller would (start the app, call the endpoint, run the command) and record what you saw; if that is impossible here, say why.

Check the checks: a test, lint rule or CI check that this run deleted, skipped or loosened without a changed requirement behind it is Fixable, even when everything is green. So is a flaky test: name it, do not rerun it until it passes.

Then check each acceptance criterion against a passing test or an observed result.

Write `.kiss/verify.md` (overwrite it): first line exactly `Verdict: Pass` or `Verdict: Fail`, second line `Commit: <git rev-parse HEAD>`; a script reads both and refuses the merge without them. Then the commands with their real results, then
- `## Fixable` — defects a code or test change in this repository can resolve (a failure caused by this change, a lint or type error, a missing test for a criterion, a broken build), with what is needed to reproduce each;
- `## Not fixable here` — a missing tool, a failure that also happens on the base commit, a manual or hosted acceptance step.

End your reply with exactly one of these JSON objects (keep the label in English):
- no Fixable item: {"preferred_next_label": "Pass"}
- at least one Fixable item: {"preferred_next_label": "Fail"}
