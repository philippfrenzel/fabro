# Stage: FIX — correct the proven root cause

Bug report of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read **test-driven-development** and **systematic-debugging** in full and follow them. This stage runs unattended: there is no human to ask. Do not create git worktrees or switch branches.

Read `.bugfix/run/debug.md`: the reproduction, the expected behaviour and the root cause. If `.bugfix/run/verify.md` exists, an earlier fix failed verification: read it and find the cause of those failures before changing anything.

Change only what the proven root cause requires: no refactoring, no new features, no unrelated cleanup. Run the reproduction and the affected tests, not the whole suite; the reproduction must now pass. Never delete, skip or loosen a test, and never add a sleep or retry to make one pass.

Do not touch authentication, permissions, secrets, payments, destructive data changes or deployments unless the report explicitly approves that change.

Commit only the files you changed (never `git add -A`). If `.bugfix/run/debug.md` has a `Source issue: #<number>` line, end the commit message with `Refs #<number>` (never `Closes` or `Fixes`).

Report what you changed, the commands you ran and what they showed.
