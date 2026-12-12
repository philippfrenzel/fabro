# Stage: SYSTEMATIC DEBUGGING — root cause and a failing test before any fix

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. Where a skill tells you to dispatch a subagent and you have no subagent tool, do that work yourself in a separate, deliberate pass. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `review.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

Follow the skills **systematic-debugging** and **test-driven-development**.

Read `.superpowers/run/debug.md` first: the brainstorming stage recorded the symptom there. Work through the skill's phases: reproduce, gather evidence, trace the root cause (see `root-cause-tracing.md` in the skill's directory), form and test one hypothesis at a time. Do not fix anything in this stage.

**Reproduced, root cause found.** Write a test that fails because of the bug, run it and watch it fail for the right reason, and commit only that test (never `git add -A`). Then append to `.superpowers/run/debug.md` a section `## Root cause` (the evidence and the cause) and write `.superpowers/run/plan.md` as a short plan in the format of the **writing-plans** skill: task 1 makes the committed failing test pass at the root cause (not at the symptom), plus any further tasks the defence-in-depth guidance (`defense-in-depth.md`) calls for. End with {"preferred_next_label": "Ready"}

**Not reproducible, or really missing behaviour.** Append a line `Unclear: <what you tried, what you observed, why this is not a fixable bug as stated>` to `.superpowers/run/debug.md`, commit nothing, and end with {"preferred_next_label": "Unclear"} — the run goes back to brainstorming, which takes it from there.

Report the commands you ran and what they showed. End your reply with exactly one of the two JSON objects above, copied character for character.
