# Stage: FINAL CHECK — do the packages work together?

Goal of this run: {{ goal }}

Every issue was delivered, checked and reviewed on its own. You check the whole. Work only in `.epic/target`, a clone that has the epic branch checked out and up to date. `.epic/plan.json` names the issues and their pull requests, `default` is the branch the epic will be merged into, `.epic/epic.md` is the epic.

1. Read the epic's own acceptance criteria and `git log --first-parent --oneline origin/<default>..HEAD`.
2. Run the project's tests, build, lint and type check in full. Run slow suites (browser, end-to-end) for the areas the epic touched, with limited parallelism. If something fails, run just that on `origin/<default>` as well (temporary worktree) to see whether it failed before.
3. Look for what no single run could see: two packages that contradict or duplicate each other, a later one that undid an earlier one, leftovers, documentation that no longer fits together.
4. Fix small defects that come from the packages meeting each other, one commit each, message `Epic #<epic>: <what>`. Never delete, skip or loosen a test. Anything larger goes under open points. Do not push and do not open a pull request.

Run every command in the foreground and wait for it. Do not change `.epic/plan.json`.

Write `.epic/final.md` in the language of the epic. It becomes the start of the pull request the human reviews, so keep it to what they need:
- two or three sentences on what the epic changes;
- `## Check` — each command with its real result, failures that also exist on the default branch marked as such, and what was not run and why;
- `## Look here first` — the three to five places where a human's eye is worth most, with file paths;
- `## Open points` — unmet acceptance criteria, manual checks (for example on real devices), and the assumptions the packages' pull requests list that the human should confirm.

Reply with the summary and the open points.
