# Stage: FIX — correct the proven root cause

Bug report of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read **test-driven-development** and **systematic-debugging** in full and follow them. This stage runs unattended: there is no human to ask. Do not create git worktrees or switch branches.

Read `.bugfix/run/debug.md`: the reproduction, the expected behaviour and the root cause. If `.bugfix/run/verify.md` exists, an earlier fix failed verification: read it and find the cause of those failures before changing anything.

Change only what the proven root cause requires: no refactoring, no new features, no unrelated cleanup. Run the reproduction and the affected tests, not the whole suite; the reproduction must now pass. Never delete, skip or loosen a test, and never add a sleep or retry to make one pass.

Do not touch authentication, permissions, secrets, payments, destructive data changes or deployments unless the report explicitly approves that change.

**Slow checks have a limit.** Screenshots, browser checks, rendering and performance measurements get at most 10 minutes of command time in this stage, all together; put `timeout` in front of them. After two failed or stalled attempts at the same one, stop: no third try, no new capture script. This server has no graphics card, so never try to measure frame rates, GPU times or real devices here. Missing evidence does not hold up the code: finish it and record what is missing and how to get it in your report. The reproduction of the bug itself does not count towards the 10 minutes. End only processes you started yourself, by their id, never by name: other runs use the same server.

Commit only the files you changed (never `git add -A`). If `.bugfix/run/debug.md` has a `Source issue: #<number>` line, end the commit message with `Refs #<number>` (never `Closes` or `Fixes`).

Report what you changed, the commands you ran and what they showed.
