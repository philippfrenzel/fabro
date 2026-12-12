# Stage: VERIFY — prove it works

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Do not skip a step because it looks unnecessary.

Follow the verification parts of **test-driven-development** (and **browser-testing-with-devtools** only if the change is browser-facing and a browser is available).

Do not change production code in this stage. Run, in this order, whatever the project provides: the full test suite, the build, the linter and the type check. Use the commands recorded in the spec; if the spec names none, find them in the project's manifest and scripts. Then check each acceptance criterion against a passing test or an observed result. `tasks/triage.md` names the route of this run: on the `feature` route the criteria are in the spec; on `bugfix` they are in `tasks/plan.md` (including: the test added by the Reproduce stage now passes); on `small` they are in `tasks/todo.md`.

Report the exact commands you ran and their real results. Tests are the proof: if something could not be run, say so plainly and treat it as not verified.

End your reply with exactly one of these JSON objects:
- everything ran and passed, and every acceptance criterion is covered: {"preferred_next_label": "Pass"}
- anything failed, could not be run, or a criterion is uncovered: {"preferred_next_label": "Fail"}
