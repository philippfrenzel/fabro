# Stage: IMPLEMENT — build the plan

Goal of this run: {{ goal }}

Read `.kiss/analysis.md` and `.kiss/plan.md`, then carry out the plan step by step.

- Work test first: write the failing test, make it pass, then tidy up. After each step run only the test files that cover it.
- Follow the repository's conventions (language and spelling of texts, structure, naming, the example named in the analysis).
- Never delete, skip or loosen an existing test, add a sleep or retry until it passes; an existing test changes only when the goal changes the behaviour it checks. Solve the real problem, not only the cases the tests cover.
- Commit after each completed step with a clear message in the repository's commit style. Stage files by name; never `git add -A` or `git add .`. Never commit `.kiss/`, `.agents/`, `.codex/`, `.superpowers/`, or build output.
- If the analysis names an issue, end each commit message with `Refs #<number>`.
- Do nothing that cannot be undone with `git revert`: no production deploys, no data deletion outside test fixtures, no messages to real people, no paid services.
- If a step turns out wrong, adapt the plan (update `.kiss/plan.md`) instead of forcing it.

**Slow checks have a limit.** Screenshots, browser checks, rendering and performance measurements get at most 10 minutes of command time in this stage, all together; put `timeout` in front of them. After two failed or stalled attempts at the same one, stop: no third try, no new capture script. This server has no graphics card, so never try to measure frame rates, GPU times or real devices here. Missing evidence does not hold up the code: finish it and record what is missing and how to get it in `.kiss/plan.md` under `## Open evidence`. End only processes you started yourself, by their id, never by name: other runs use the same server.

Before you finish, run the type check and the linter once. Do not run the whole test suite, the build or browser tests: the Verify stage does that, once. Reply with what you built, step by step, with the commits.
