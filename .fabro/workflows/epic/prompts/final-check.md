# Stage: FINAL CHECK — do the packages work together?

Goal of this run: {{ goal }}

Every issue was delivered, checked and reviewed on its own. You check the whole. Work only in `.epic/target`, a clone that has the epic branch checked out and up to date. `.epic/plan.json` names the issues and their pull requests, `default` is the branch the epic will be merged into, `.epic/epic.md` is the epic.

1. Read the epic's own acceptance criteria and `git log --first-parent --oneline origin/<default>..HEAD`.
2. Run the project's tests, build, lint and type check in full, once. The packages ran only the tests of what they changed, so this is the only full pass before the merge. Then:
   - After a fix in step 4 run only what failed and the tests that cover the fix.
   - **Browser and other slow suites** (Playwright, Cypress, visual, WebGL, load tests): only when the change affects what they show or do, then once, at most six spec files that cover the areas the epic touched, in one browser project, with `--workers 2`. Never the whole suite. Name what you left out.
   - **Known failures are not run.** If `~/.fabro/known-test-failures/<owner>-<repo>.md` exists on this host, it lists tests that fail here without any change. Leave them out, do not investigate them, and name them in the report. Only read that file, never edit it.
   - **A new failure gets one comparison.** Run just that test once on the base commit, in a temporary worktree. If it fails there too, list it in the report as pre-existing. No further reruns, no raised time limits, no experiments to explain it.
   - Put `timeout` in front of long commands; plan for 45 minutes of command time and record what stays unverified.
3. Look for what no single run could see: two packages that contradict or duplicate each other, a later one that undid an earlier one, leftovers, documentation that no longer fits together.
4. Fix small defects that come from the packages meeting each other, one commit each, message `Epic #<epic>: <what>`. Never delete, skip or loosen a test. Anything larger goes under open points. Do not push and do not open a pull request.

Run every command in the foreground and wait for it. Do not change `.epic/plan.json`.

Write `.epic/final.md` in the language of the epic. It becomes the start of the pull request the human reviews, so keep it to what they need:
- two or three sentences on what the epic changes;
- `## Check` — each command with its real result, failures that also exist on the default branch marked as such, and what was not run and why;
- `## Look here first` — the three to five places where a human's eye is worth most, with file paths;
- `## Open points` — unmet acceptance criteria, manual checks (for example on real devices), and the assumptions the packages' pull requests list that the human should confirm.

Reply with the summary and the open points.
