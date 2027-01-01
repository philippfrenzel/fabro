# Stage: FIX — resolve what verify or review found

Goal of this run: {{ goal }}

Read `.kiss/verify.md` (its `## Fixable` items) and `.kiss/review.md` (its Critical and Required findings), if they exist. **Three rounds, then stop.** `.kiss/rounds.md` counts the rounds, because you have no memory of earlier visits. If it already has three `Round` lines, change nothing, reply with what keeps failing and what you would reconsider, and end with "Give up": the change is then not merged. Otherwise append `Round <n>: <findings you take on>` before you start and add the outcome when you are done. Do not repeat an attempt that failed.

Never delete, skip or loosen an existing test, add a sleep or retry until it passes; an existing test changes only when the goal changes the behaviour it checks. If a finding is one case of a pattern, fix every case.

Fix every one of them: reproduce with a failing test where possible, fix, run the affected tests. Leave Optional findings and items that are not fixable here alone. If a finding is wrong, do not change the code; note why in `.kiss/review.md` under `## Rebuttals`.

Run only the tests that cover your fix, never the whole suite: Verify checks the rest.

Commit each fix by itself, staging files by name (never `git add -A`, never `.kiss/`, `.agents/`, `.codex/`). If the analysis names an issue, end each commit message with `Refs #<number>`.

Reply with each finding, what you changed and the commit. End your reply with exactly one of these JSON objects (keep the label in English):
- you committed at least one fix: {"preferred_next_label": "Fixed"}
- three rounds are used up: {"preferred_next_label": "Give up"}
- there was nothing you could fix with a code change: {"preferred_next_label": "Nothing to fix"}
