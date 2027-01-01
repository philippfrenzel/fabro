# Stage: VERIFY — evidence before claims

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. Where a skill tells you to dispatch a subagent and you have no subagent tool, do that work yourself in a separate, deliberate pass. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `verify.md`, `review.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

Follow the skill **verification-before-completion**.

Do not change any code in this stage. Run the project's checks within the limits of "How to run the checks" below (the plan in `.superpowers/run/plan.md` names the commands; otherwise find them in the manifest and scripts). Then check every requirement of `.superpowers/run/design.md` and every task in `.superpowers/run/plan.md` against a passing test or an observed result. On the bug lane, the test the debugging stage committed must now pass.

## How to run the checks

The whole suite runs at most once per run, and only here. Earlier stages ran only the tests of what they touched, and a later visit does not repeat it.
- **First visit: one full pass.** Run the unit and integration tests, the build, the linter and the type check, each once. Split the test suite only if it does not fit into your tool's time limit.
- **Documentation only:** if the change touches nothing but documentation that no test or build reads, run the linter and formatter and nothing else.
- **Later visit** (`.superpowers/run/verify.md` exists from this run): no second full pass. Run the checks that failed, the tests that cover the files changed since its `Commit:` line, and the type check. Take over the other results and name the commit they come from. Only a change to dependencies or to the build or test configuration justifies the full pass again.
- **Browser and other slow suites** (Playwright, Cypress, visual, WebGL, load tests): only when the change affects what they show or do, then once, at most three spec files that cover the change, in one browser project, with `--workers 2`. Never the whole suite. Name what you left out.
- **Known failures are not run.** If `~/.fabro/known-test-failures/<owner>-<repo>.md` exists on this host, it lists tests that fail here without any change. Leave them out, do not investigate them, and name them under Blocked. Only read that file, never edit it.
- **A new failure gets one comparison.** Run just that test once on the base commit, in a temporary worktree. If it fails there too, list it under Blocked as pre-existing. No further reruns, no raised time limits, no experiments to explain it.
- **30 minutes of command time for the whole stage.** Put `timeout` in front of long commands. When the time is used up, stop and record what is unverified. Tests, build or type check that did not finish are Blocked, not passed.
- **Never end your turn while a check is still running.** Run every command in the foreground and wait for its result (raise the tool's timeout if needed). Do not start a check in the background and reply in the meantime: the stage ends with your reply, and a reply without the verdict is lost.

Report each command you ran with its real exit status and result. Something that could not be run is not verified: say so plainly.

Sort every check that did not pass, and every requirement that is not covered, into one of two kinds:
- **Fixable**: a defect a code or test change in this repository can resolve (a failing test caused by the change, a lint or type error, a missing test for a requirement, a broken build).
- **Blocked**: something no code change in this run can resolve: a tool or toolchain missing on this host, a failure that also happens without this change or comes from the sandbox environment (for example environment variables inherited from the worker), a hosted, manual or third-party acceptance step, or a step the plan leaves to a human decision.

Write the result to `.superpowers/run/verify.md` (overwrite the previous one): first the line `Commit: <git rev-parse HEAD>`, then the commands with their exit status, then a `## Fixable` section and a `## Blocked` section, one line per item with the evidence (command, error, file). The fix stage reads this file, so put there everything it needs to reproduce a failure. Repeat the two sections in your reply.

End your reply with exactly one of these JSON objects (keep the label in English, never translate it):
- everything ran and passed, and every requirement is covered: {"preferred_next_label": "Pass"}
- at least one Fixable item: {"preferred_next_label": "Fail"}
- no Fixable item, but at least one Blocked item (a human decides at the next gate whether to continue): {"preferred_next_label": "Blocked"}
