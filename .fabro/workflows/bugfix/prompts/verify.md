# Stage: VERIFY — evidence before claims

Bug report of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read **verification-before-completion** in full and follow it. This stage runs unattended: there is no human to ask.

Do not change any code in this stage.

Run these once, in the foreground, and wait for each result:

1. the proof recorded in `.bugfix/run/debug.md` (the regression test, or the manual check);
2. the tests of the area the fix touched (`git log --stat` shows what changed);
3. the project's build, and its linter and type check where it has them (find the commands in the manifest and scripts).

Keep it short:

- Do not run the whole test suite. On a later visit, run the proof, what failed and the tests of the files changed since; take over the other results from the earlier `.bugfix/run/verify.md`.
- **Browser and other slow suites** (Playwright, Cypress, visual, WebGL, load tests): only when the change affects what they show or do, then once, at most three spec files that cover the change, in one browser project, with `--workers 2`. Never the whole suite. Name what you left out.
- **Known failures are not run.** If `~/.fabro/known-test-failures/<owner>-<repo>.md` exists on this host, it lists tests that fail here without any change. Leave them out, do not investigate them, and name them in the report as not run; they do not make the result Blocked. Only read that file, never edit it.
- **A new failure gets one comparison.** Run just that test once on the base commit, in a temporary worktree. If it fails there too, list it in the report as pre-existing. No further reruns, no raised time limits, no experiments to explain it.
- **30 minutes of command time for the whole stage.** Put `timeout` in front of long commands. A check that did not finish could not be run.

Write `.bugfix/run/verify.md` (overwrite it): every command with its exit code and its result, then whatever did not pass or could not be run. Never report a check you did not run as passed.

End your reply with exactly one of these JSON objects (keep the label in English):

- every check ran and passed: {"preferred_next_label": "Pass"}
- a check failed because of a defect a code or test change can fix: {"preferred_next_label": "Fail"}
- a check is pending or could not be run, or fails for a reason no code change can fix (missing tool, sandbox environment, failure also without the fix): also write to `.bugfix/run/stop.md` which check it is and what is needed, then {"preferred_next_label": "Blocked"}
