# Stage: WRITE PLAN — turn the approved design into an implementation plan

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. Where a skill tells you to dispatch a subagent and you have no subagent tool, do that work yourself in a separate, deliberate pass. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `review.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

Follow the skill **writing-plans**.

The human has approved the design in `.superpowers/run/design.md` (with the interview answers in `.superpowers/run/answers.md`, if any). The design is the binding authority; the plan is its argument. Write the plan to `.superpowers/run/plan.md` (overwrite an earlier version), in the skill's format: bite-sized tasks in dependency order, each with its exact files, the failing test to write first, the minimal implementation, the commands to run with their expected output, and the commit. Use the project's real test, build and lint commands (find them in the manifest, scripts and contributor docs).

If the design names a GitHub issue, put the line `Source issue: #<number> <title>` at the top of the plan.

**If you are here again**, the human typed free text at the plan gate (it is in the context you were given): treat it as feedback, revise the plan, and say what you changed. Read the existing plan first; you have no memory of the earlier visit.

The skill ends by asking which execution approach to use: skip that question. The workflow executes the plan inline (**executing-plans**) after the human approves it.

Reply, in the language the goal is written in, with: the number of tasks and a one-line title for each, the test strategy, anything in the design the plan could not honour and why, and then the line `A approve and execute · free text = feedback`.
