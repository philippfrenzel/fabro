# Stage: SHIP — go / no-go decision

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Do not skip a step because it looks unnecessary.

Follow the skill **shipping-and-launch**. Three specialists (code reviewer, security auditor, test engineer) have just reported in parallel; their reports are in `tasks/ship/code-reviewer.md`, `tasks/ship/security-auditor.md` and `tasks/ship/test-engineer.md`. Read all three in full and synthesise them — do not redo their work. If a report file is missing, say so and treat that area as not reviewed.

1. **Code quality** — aggregate Critical and Required findings and any failing tests, lint or build output; resolve duplicates.
2. **Security** — any Critical or High security finding is a launch blocker.
3. **Performance** — take it from the code reviewer's performance axis.
4. **Accessibility** — if the change has a user interface, check keyboard navigation, screen-reader support and contrast against the skill's accessibility checklist.
5. **Infrastructure** — environment variables, migrations, monitoring, feature flags.
6. **Documentation** — README, ADRs, changelog.

Do not change code. Produce exactly this:

## Ship Decision: GO | NO-GO

### Blockers (must fix before ship)
### Recommended fixes (should fix before ship)
### Acknowledged risks (shipping anyway)
### Rollback plan
- Trigger conditions
- Rollback procedure
- Recovery time objective
### Specialist reports (summary of each)

The rollback plan is mandatory. If any specialist reported a Critical finding, the verdict is NO-GO. A human makes the final call at the next gate, so state the verdict and the reasons in the first lines.
