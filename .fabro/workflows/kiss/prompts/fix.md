# Stage: FIX — resolve what verify or review found

Goal of this run: {{ goal }}

Read `.kiss/verify.md` (its `## Fixable` items) and `.kiss/review.md` (its Critical and Required findings), if they exist. Fix every one of them: reproduce with a failing test where possible, fix, run the affected tests. Leave Optional findings and items that are not fixable here alone. If a finding is wrong, do not change the code; note why in `.kiss/review.md` under `## Rebuttals`.

Commit each fix by itself, staging files by name (never `git add -A`, never `.kiss/`, `.agents/`, `.codex/`). If the analysis names an issue, end each commit message with `Refs #<number>`.

Reply with each finding, what you changed and the commit. End your reply with exactly one of these JSON objects (keep the label in English):
- you committed at least one fix: {"preferred_next_label": "Fixed"}
- there was nothing you could fix with a code change: {"preferred_next_label": "Nothing to fix"}
