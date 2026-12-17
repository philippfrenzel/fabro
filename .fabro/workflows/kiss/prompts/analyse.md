# Stage: ANALYSE — understand the task before touching code

Goal of this run: {{ goal }}

No human answers questions in this run. Work out what is asked and how the repository works, and where something is open, decide it yourself.

1. Read the repository's agent guidance first: `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, the README, and any architecture or decision records (ADRs) they point to. Note the language and spelling the project uses for docs, code comments and UI text.
2. If the goal names a GitHub issue, read it in full (`gh issue view <number>` with comments), including the issues it links to that are already done: they show the patterns to follow.
3. Find the code the change touches and the closest existing example of the same kind of change (a similar feature, game, route or page). Read it; the new code should look like it belongs.
4. Find the commands that prove the change: tests, build, lint, type check, browser tests, and what they need (database, build step, environment variables).

Write `.kiss/analysis.md` (overwrite it) with these sections:

- `## Task` — what is asked, in your own words; the issue number as `Issue: #<number>` if there is one.
- `## Acceptance criteria` — a numbered list, taken from the issue and the goal; make each one checkable.
- `## Context` — the files and modules involved, the example to follow, constraints from the project's guidance.
- `## Assumptions` — every open point with the default you chose and why. Prefer the option that is smallest, reversible and consistent with existing behaviour. Never pick an option that deletes data, touches production, spends money or contacts real people.
- `## Commands` — the exact commands for tests, build, lint and type check, and their prerequisites.
- `## Out of scope` — what you deliberately leave out (for example parts the issue marks as later or that need a human outside the code, such as a manual check on a real device).

Do not change code in this stage. Reply with a short summary of the analysis.
