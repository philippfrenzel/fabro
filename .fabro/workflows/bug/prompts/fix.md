# Stage: FIX — remove the proven root cause

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read **systematic-debugging** and **test-driven-development** in full and follow them. Where a skill and this prompt differ, this prompt wins.

**This stage runs unattended.** Never wait for an answer. Do not create worktrees or switch branches.

Read `.superpowers/run/report.md` (symptom, root cause, test) and `.superpowers/run/regression.sh`. The failing test is committed; it is your RED step.

- Fix only the proven root cause, at its source, with the smallest change. No refactoring, no unrelated fixes.
- Do not change the regression test or `.superpowers/run/regression.sh`, and do not skip, loosen or retry anything until it passes.
- Run `bash .superpowers/run/regression.sh` until it passes, then the tests of the area you changed.
- Commit only the files you changed, never `git add -A`. End the message with `Refs #<number>` when the report has a `Source issue:` line (never `Closes` or `Fixes`).

**Stop** instead, when the recorded root cause turns out to be wrong, when the test can only pass by changing the test, or when the fix needs something on the **Ask first** list: permissions, authentication, secrets, payments, destructive migrations or deployments. Commit nothing further and add `## Stopped` with the reason and the evidence to `.superpowers/run/report.md`.

Otherwise add `## Change` (files, what and why, the commit) to the report.

End your reply with exactly one of these JSON objects, copied character for character:
- the fix is committed and the regression test passes: {"preferred_next_label": "Fixed"}
- you stopped: {"preferred_next_label": "Stop"}
