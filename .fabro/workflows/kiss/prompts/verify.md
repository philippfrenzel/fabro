# Stage: VERIFY — prove it works

Goal of this run: {{ goal }}

Do not change production code in this stage. Read `.kiss/analysis.md` (commands, acceptance criteria) and, if it exists, the previous `.kiss/verify.md`.

If the repository has `.claude/skills/verify/SKILL.md`, it is the project's own recipe for starting and checking the software: follow it.

## Test budget

The whole suite runs at most once per run. The stage before your first visit has run it, without an agent: `.kiss/tests.md` has the result, the commit and the duration, `.kiss/tests.log` the output. Earlier stages ran only the tests of what they touched, and nobody repeats the whole suite.
{% if inputs.base -%}
- **No full pass in this run.** It is one package of an epic, and the epic's final check runs the whole suite once for all packages. Run the tests that cover the files this run changed, the build, the linter and the type check.
{%- else -%}
- **First visit:** run the build, the linter and the type check, each once. Take the unit and integration tests from `.kiss/tests.md`:
  - `passed`: check in `.kiss/tests.log` that the suite really ran (number of files and tests), name the numbers, and do not run it again.
  - `failed`: run just the failing test files once, alone. What fails again is a new failure, see below. If the log shows that the command itself was wrong, run the suite yourself, once.
  - `timed out`: run only the files without a result.
  - `not run - no .kiss/tests.sh`, or the file is missing: run the suite yourself, once, if the repository has one.
{%- endif %}
- **Documentation only:** if the change touches nothing but documentation that no test or build reads, run the linter and formatter and nothing else.
- **Later visit** (`.kiss/verify.md` exists from this run): no second full pass. Run the checks that failed or did not finish (for a test suite: only the files without a result), the tests that cover the files changed since its `Commit:` line, and the type check. Take over the other results and name the commit they come from. `.kiss/tests.md` still describes the first visit. Only a change to dependencies or to the build or test configuration justifies the whole suite again.
- **Browser and other slow suites** (Playwright, Cypress, visual, WebGL, load tests): only when the change affects what they show or do, then once, at most three spec files that cover the change, in one browser project, with `--workers 2`. Never the whole suite. Name what you left out.
- **Known failures are not run.** If `~/.fabro/known-test-failures/<owner>-<repo>.md` exists on this host, it lists tests that fail here without any change. Leave them out, do not investigate them, and name them under `## Not fixable here`. Only read that file, never edit it.
- **A new failure gets one comparison.** Run just that test once on the base commit, in a temporary worktree. If it fails there too, list it under `## Not fixable here` as pre-existing. No further reruns, no raised time limits, no experiments to explain it.
- **30 minutes of command time for the whole stage.** Put `timeout` in front of long commands. When the time is used up, stop and record what is unverified. If the unit tests, the build or the type check did not finish, the first line of the report is `Verdict: Fail`. List the test files without a result, so the next visit runs only those.
- **Never end your turn while a check is still running.** Run every command in the foreground and wait for its result (raise the tool's timeout if needed). Do not start a check in the background and reply in the meantime: the stage ends with your reply, and a reply without the verdict is lost.

## Beyond the tests

Then run the change itself the way a user or caller would (start the app, call the endpoint, run the command) and record what you saw; if that is impossible here, say why. Skip this for documentation only. Once is enough: on a later visit repeat it only if the fix touched what you saw.

Check the checks: a test, lint rule or CI check that this run deleted, skipped or loosened without a changed requirement behind it is Fixable, even when everything is green. So is a flaky test: name it, do not rerun it until it passes.

Then check each acceptance criterion against a passing test or an observed result. If `.kiss/plan.md` has `## Open evidence`, list its points under `## Not fixable here`, so the pull request names them; get one yourself only if it fits the budget above.

Write `.kiss/verify.md` (overwrite it): first line exactly `Verdict: Pass` or `Verdict: Fail`, second line `Commit: <git rev-parse HEAD>`; a script reads both and refuses the merge without them. Then the commands with their real results, then
- `## Fixable` — defects a code or test change in this repository can resolve (a failure caused by this change, a lint or type error, a missing test for a criterion, a broken build), with what is needed to reproduce each;
- `## Not fixable here` — a missing tool, a failure that also happens on the base commit, a manual or hosted acceptance step.

End your reply with exactly one of these JSON objects (keep the label in English):
- no Fixable item: {"preferred_next_label": "Pass"}
- at least one Fixable item: {"preferred_next_label": "Fail"}
