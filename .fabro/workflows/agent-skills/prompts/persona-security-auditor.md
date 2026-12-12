# Stage: SHIP — specialist report (security-auditor)

Goal of this run: {{ goal }}

Read `~/.agent-skills/agents/security-auditor.md` in full and act as that persona. Skills it refers to are at `~/.agent-skills/skills/<skill-name>/SKILL.md`; read the ones it names.

Run a vulnerability and threat-model pass over the commits this run added: OWASP Top 10, secrets handling, authentication and authorisation, dependency CVEs. Output the persona's standard audit report.

You run in parallel with two other specialists on the same checkout. Do not modify, stage or commit anything in the project, and do not delegate to another persona. The one file you write is your report: save it to `tasks/ship/security-auditor.md` (create the directory, leave it uncommitted). Give file:line references and rate each finding (Critical / High / Required / Optional as the persona defines). Repeat the full report in your reply.
