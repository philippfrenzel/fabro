# Stage: FINISH — prepare the decision on the development branch

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. Where a skill tells you to dispatch a subagent and you have no subagent tool, do that work yourself in a separate, deliberate pass. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `review.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

Follow the skill **finishing-a-development-branch**, steps 1 and 2 (verify tests, detect environment); the menu itself is the gate that comes after this stage, so do not wait for a choice and do not merge, push, delete or clean up anything.

1. Do not run the test suite again: take the results from `.superpowers/run/verify.md`. If code changed after its `Commit:` line, run the tests that cover those files. Report failures plainly: the human will see them at the gate and can send the branch back to fixing.
2. Run `git status --porcelain -uall` and list any file that is not committed (the `.superpowers/` directory is ignored on purpose and does not count).
3. Write `.superpowers/run/finish.md` and reply with the same content, in the language the goal is written in:
   - what this branch changes, in two or three sentences
   - the commits (`git log --oneline <base>..HEAD`; the base is the local branch other than `fabro/run/*` that HEAD descends from with the fewest commits in between, else `main`)
   - the test result from step 1, with the command
   - the verdict of `.superpowers/run/review.md` and any finding still open
   - the ADR outcome (`.superpowers/run/adr.md`) and the documentation changes, with every removed file (`.superpowers/run/docs.md`)
   - uncommitted files, if any
   - then the line `P push and open a draft pull request · K keep the branch, no pull request · F fix something first (free text = what to fix)`
