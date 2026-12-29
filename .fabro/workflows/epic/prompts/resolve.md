# Stage: RESOLVE — merge the default branch into the epic branch

Goal of this run: {{ goal }}

Work only in `.epic/target`, a clone that has the epic branch checked out. `.epic/plan.json` names the epic branch (`branch`) and the default branch (`default`). Other work landed on the default branch in the meantime and conflicts with the epic branch.

1. `git fetch origin`, then `git merge --no-edit origin/<branch>` and `git merge --no-edit origin/<default>`.
2. Resolve the conflicts so that both sides keep their intent. Never drop work of either side. Numbers that both sides handed out (for example of decision records or migrations) are renumbered on the epic's side.
3. Run the checks that cover the files in conflict, and the type check or build. Fix what the merge broke. Do not delete, skip or loosen a test.
4. Commit the merge. Do not push and do not open a pull request: the next stage does that.

If you cannot resolve it with confidence, run `git merge --abort` and say what stands in the way. Run every command in the foreground. Reply with the files that were in conflict and how you resolved each.
