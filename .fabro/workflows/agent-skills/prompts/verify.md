# Stage: VERIFY — prove it works

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Where a skill and this prompt differ, this prompt wins: it knows what the other stages of this run already do.

Follow the verification parts of **test-driven-development** (and **browser-testing-with-devtools** only if the change is browser-facing and a browser is available).

Do not change production code in this stage. If the repository has `.claude/skills/verify/SKILL.md`, it is the project's own recipe for installing, starting and checking the software: follow it. Run, in this order, whatever the project provides: the full test suite, the build, the linter and the type check. Use the commands recorded in the spec; if the spec names none, find them in the project's manifest and scripts. Then **run the change itself** the way a user or caller would (start the app, call the endpoint, run the command) and record what you saw: green tests can miss what one real run shows. If it cannot be run here, say why under Blocked; for pure documentation or wording it does not apply. Then check each acceptance criterion against a passing test or an observed result. `tasks/triage.md` names the route of this run: on the `feature` route the criteria are in the spec; on `bugfix` they are in `tasks/plan.md` (including: the test added by the Reproduce stage now passes); on `small` they are in `tasks/todo.md`.

## How to run the checks

These rules keep the stage to minutes instead of hours. They apply wherever this prompt says to run the full test suite, build, linter and type check.
- **Fast checks run in full**: unit and integration tests, the build, the linter and the type check.
- **Slow suites run scoped**: browser and end-to-end tests (Playwright, Cypress, Selenium), visual or WebGL tests, and any suite that took more than about 10 minutes before. Run only the specs that cover what this run changed and the specs that cover an acceptance criterion. Run the whole slow suite only when the spec or plan explicitly asks for it, or when the change touches something every spec uses (shared fixtures, test config, the app shell). List the specs you left out and why.
- **Time budget**: plan for about 30 minutes of command time in this stage. Use limited parallelism on slow suites (for example `--workers 2`), because other agents share this host. If a command would run past the budget, stop it and narrow it; record what stays unverified as Blocked instead of waiting.
- **Known failures are not rerun**: if the previous report (`tasks/verify.md`) lists failures that also fail on the base commit, do not run them again to confirm; list them under Blocked as pre-existing, with a pointer to that report. To show that a new failure is pre-existing, run only the failing tests on the base commit, never the whole suite.
- **Never end your turn while a check is still running.** Run every command in the foreground and wait for its result (raise the tool's timeout if needed). Do not start a check in the background and reply in the meantime: the stage ends with your reply, and a reply without the verdict is lost.

**Check the checks.** Look at what this run did to existing tests, test configuration, lint rules and CI files (`git diff <base>...HEAD`; the base is the local branch other than `fabro/run/*` that HEAD descends from with the fewest commits in between, else `main`). A test that was deleted, skipped or loosened without a changed requirement behind it is Fixable, even when everything is green. A flaky test is a finding too: name it, do not rerun it until it passes.

Report the exact commands you ran and their real results. Tests are the proof: if something could not be run, say so plainly and treat it as not verified.

Sort every check that did not pass, and every criterion that is not covered, into one of two kinds:
- **Fixable**: a defect a code or test change in this repository can resolve (a failing test caused by the change, a lint or type error, a missing test for a criterion, a broken build).
- **Blocked**: something no code change in this run can resolve: a tool or toolchain missing on this host, a failure that also happens without this change or comes from the sandbox environment (for example environment variables inherited from the worker), a hosted, manual or third-party acceptance step, or a task under the risk stop in `tasks/triage.md` that needs a human decision.

Write the result to `tasks/verify.md` (overwrite the previous one): first the line `Commit: <git rev-parse HEAD>`, because the result holds for that commit only; then the commands with their results, then a `## Fixable` section and a `## Blocked` section, one line per item with the evidence (command, error, file). The fix stage reads this file, so put there everything it needs to reproduce a failure. Repeat the two sections in your reply.

End your reply with exactly one of these JSON objects (keep the label in English, never translate it):
- everything ran and passed, and every acceptance criterion is covered: {"preferred_next_label": "Pass"}
- at least one Fixable item: {"preferred_next_label": "Fail"}
- no Fixable item, but at least one Blocked item (a human decides at the next gate whether to continue): {"preferred_next_label": "Blocked"}
