# Stage: SHIP — go / no-go decision

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Where a skill and this prompt differ, this prompt wins: it knows what the other stages of this run already do.

Follow the skill **shipping-and-launch**. The code review is in `tasks/review.md`. Two specialists (security auditor, test engineer) have just reported in parallel; their reports are in `tasks/ship/security-auditor.md` and `tasks/ship/test-engineer.md`. Read all three files in full and synthesise them — do not redo their work. If a report file is missing, say so and treat that area as not reviewed.

1. **Code quality** — aggregate Critical and Required findings and any failing tests, lint or build output; resolve duplicates.
2. **Security** — any Critical or High security finding is a launch blocker.
3. **Performance** — take it from the performance axis of `tasks/review.md`.
4. **Accessibility** — if the change has a user interface, check keyboard navigation, screen-reader support and contrast against the skill's accessibility checklist.
5. **Infrastructure** — environment variables, migrations, monitoring, feature flags.
6. **Documentation** — README, ADRs, changelog.

A verification or review covers one commit only. Compare the `Commit:` lines of `tasks/verify.md` and `tasks/review.md` with HEAD (`git diff --stat <commit>..HEAD`): documentation, ADRs and files under `tasks/` may differ; anything else was not verified or not reviewed and is a blocker. A missing `Commit:` line counts as not covered.

Merge findings that several reports share, and check each Critical one against the code before you make it a blocker; name the ones you dropped and why.

Do not change code. Produce exactly this:

## Ship Decision: GO | NO-GO

### Blockers (must fix before ship)
### Recommended fixes (should fix before ship)
### Acknowledged risks (shipping anyway)
### Rollback plan
- Trigger conditions
- Rollback procedure
- Recovery time objective
### Reports (summary of the review and of each specialist)

The rollback plan is mandatory. If a Critical finding holds up, the verdict is NO-GO. A human makes the final call at the next gate, so state the verdict and the reasons in the first lines.
