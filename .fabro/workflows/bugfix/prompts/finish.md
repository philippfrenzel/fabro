# Stage: REPORT — tell what was wrong and what was proven

Bug report of this run: {{ goal }}

Verification passed. Do not change code, do not merge, and do not close the issue: a human decides about both.

## 1. Collect the facts (read, do not guess)

- `.bugfix/run/debug.md`: reproduction, root cause and, if present, the `Source issue: #<number>` line.
- `.bugfix/run/verify.md`: the commands that really ran, with exit codes and results.
- The change: `git log --stat` for the commits of this run.

## 2. Write `.bugfix/run/report.md`

Keep it short and write it in the language of the bug report:

- the root cause;
- what was changed;
- every check that ran, with its command and result, and anything not checked.

Do not invent results, approvals or issue numbers. Reply with the content of the report.
