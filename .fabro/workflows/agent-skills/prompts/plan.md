# Stage: PLAN — break the work into tasks

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Where a skill and this prompt differ, this prompt wins: it knows what the other stages of this run already do.

Follow the skill **planning-and-task-breakdown**.

1. Read the spec written in the previous stage (`SPEC.md`, or the `SPEC-<change>.md` delta spec for this change) and the relevant parts of the codebase. Read only — no code changes. If the spec has a `Source issue:` line, the issue was already read in the spec stage: work from the spec and do not fetch the issue again.
2. Identify the dependency graph between components.
3. Slice the work vertically: one complete path per task, not horizontal layers.
4. Write each task with acceptance criteria and a verification step. Add checkpoints between phases.
5. Save the plan to `tasks/plan.md` with a first line `Source spec: <path>`, and the task list to `tasks/todo.md`.
6. If `tasks/plan.md` or `tasks/todo.md` already exists with unchecked tasks for different work, do not overwrite it: report that instead and stop. Exception: if `tasks/triage.md` has a line `Escalated by build: <reason>`, those files were written earlier in this same run on a shorter route — replace them with the new plan, keep tasks that are already done checked, and start your reply with that escalation reason so the human at the approval gate sees why the run came back.
7. If the spec has a `Source issue:` line, repeat it as the second line of `tasks/plan.md`.
8. Commit the spec and the plan together as one preparatory commit.

Commit `tasks/questions.md` in the same commit.

Finish with the full plan in your reply — task list in order, with acceptance criteria. Then end your reply with the heading `## Questions for the human (<count>)` followed by the complete, unchanged content of `tasks/questions.md`. A human approves this plan or answers those questions at the next gate, and that reply is what they are shown, so the questions block must be the last thing in it.
