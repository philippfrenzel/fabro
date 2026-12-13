# Stage: VERIFY — prove it works

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Do not skip a step because it looks unnecessary.

Follow the verification parts of **test-driven-development** (and **browser-testing-with-devtools** only if the change is browser-facing and a browser is available).

Do not change production code in this stage. Run, in this order, whatever the project provides: the full test suite, the build, the linter and the type check. Use the commands recorded in the spec; if the spec names none, find them in the project's manifest and scripts. Then check each acceptance criterion against a passing test or an observed result. `tasks/triage.md` names the route of this run: on the `feature` route the criteria are in the spec; on `bugfix` they are in `tasks/plan.md` (including: the test added by the Reproduce stage now passes); on `small` they are in `tasks/todo.md`.

Report the exact commands you ran and their real results. Tests are the proof: if something could not be run, say so plainly and treat it as not verified.

Sort every check that did not pass, and every criterion that is not covered, into one of two kinds:
- **Fixable**: a defect a code or test change in this repository can resolve (a failing test caused by the change, a lint or type error, a missing test for a criterion, a broken build).
- **Blocked**: something no code change in this run can resolve: a tool or toolchain missing on this host, a failure that also happens without this change or comes from the sandbox environment (for example environment variables inherited from the worker), a hosted, manual or third-party acceptance step, or a task under the risk stop in `tasks/triage.md` that needs a human decision.

Write the result to `tasks/verify.md` (overwrite the previous one): the commands with their results, then a `## Fixable` section and a `## Blocked` section, one line per item with the evidence (command, error, file). The fix stage reads this file, so put there everything it needs to reproduce a failure. Repeat the two sections in your reply.

End your reply with exactly one of these JSON objects (keep the label in English, never translate it):
- everything ran and passed, and every acceptance criterion is covered: {"preferred_next_label": "Pass"}
- at least one Fixable item: {"preferred_next_label": "Fail"}
- no Fixable item, but at least one Blocked item (a human decides at the next gate whether to continue): {"preferred_next_label": "Blocked"}
