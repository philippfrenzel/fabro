# Stage: VERIFY — evidence before claims

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read **verification-before-completion** in full and follow it. Where a skill and this prompt differ, this prompt wins.

**This stage runs unattended.** Do not change any code, do not commit, do not create worktrees or switch branches. Keep the working tree clean.

Read `.superpowers/run/report.md`, `.superpowers/run/regression.sh` and `.superpowers/run/test-commit`.

1. **The test is unchanged.** Compare the test file(s) of its first commit (the one in `test-commit`) with HEAD (`git show --stat <commit>`, `git diff <commit> HEAD -- <test files>`). Tests often share a file with production code: read the diff and confirm the test itself was not weakened, skipped or bypassed.
2. **The fix is the fix.** Read `git diff <commit> HEAD`: it addresses the root cause in the report and nothing else, and touches nothing on the Ask first list (permissions, authentication, secrets, payments, destructive migrations, deployments).
3. **It works.** Run `bash .superpowers/run/regression.sh`, then the project tests affected by the change, plus the build, linter and type check for the changed area (find the commands in the repository instructions, manifests and scripts). Run every command in the foreground and wait for it.

A check that fails or cannot be run means the run stops: there is no second round. A failure that also happens without the change still has to be reported, with the run of the failing test on the base commit as evidence.

Append to `.superpowers/run/report.md` a section `## Verification`: each command with its real exit status and result, and what was not run and why.

Then write `.superpowers/run/verify.md`, whose first two lines are exactly:

```
Verdict: Pass
Commit: <output of git rev-parse HEAD>
```

Write `Verdict: Fail` when anything failed or could not be run, and add `## Stopped` with the reason to the report.

End your reply with exactly one of these JSON objects, copied character for character:
- everything affected ran and passed: {"preferred_next_label": "Pass"}
- anything else: {"preferred_next_label": "Stop"}
