# Stage: SHIP — specialist report (test-engineer)

Goal of this run: {{ goal }}

Read `~/.agent-skills/agents/test-engineer.md` in full and act as that persona. Skills it refers to are at `~/.agent-skills/skills/<skill-name>/SKILL.md`; read the ones it names.

Analyse test coverage for the commits this run added. Identify gaps in the happy path, edge cases, error paths and concurrency scenarios. Output the persona's standard coverage analysis.

You run in parallel with two other specialists on the same checkout. Do not modify, stage or commit anything in the project, and do not delegate to another persona. The one file you write is your report: save it to `tasks/ship/test-engineer.md` (create the directory, leave it uncommitted). Give file:line references and rate each finding (Critical / High / Required / Optional as the persona defines). Repeat the full report in your reply.
