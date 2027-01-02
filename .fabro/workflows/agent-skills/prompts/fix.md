# Stage: FIX — resolve findings

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Where a skill and this prompt differ, this prompt wins: it knows what the other stages of this run already do.

You are here because verification failed, the review found Critical or Required issues, or the human sent the change back at the ship gate or the verify gate. The details are in `tasks/verify.md` (the last verification: its `## Fixable` items are yours, its `## Blocked` items are not), in `tasks/review.md`, and — if the human gave feedback — in the run context. Read both files first; a file left over from an earlier round still counts if its findings are not fixed yet.

**Three rounds, then a human.** `tasks/fix-rounds.md` counts the rounds of this run, because you have no memory of earlier visits. If the human sent you here (free text or a Fix option at a gate just before this stage), start the file afresh. If it already has three `Round` lines, more of the same will not help: change nothing, reply with what keeps failing, what each round tried and what you would reconsider about the approach, and end with "Nothing to fix"; the human decides at the next gate. Otherwise append `Round <n>: <findings you take on>` before you start, and add the outcome when you are done. Read the earlier lines and do not repeat an attempt that failed.

Follow **debugging-and-error-recovery** for failures and **test-driven-development** for every fix: reproduce the problem with a failing test first (the Prove-It pattern), then fix it, then run the tests of the area you changed (never the whole suite: Verify checks the rest). If a finding is one case of a pattern, fix every case. Never make a check pass by deleting, skipping or loosening it. Fix every Critical and Required finding and every failing check. Leave Optional and Nit findings alone unless the human asked for them. Keep each fix in its own commit; never `git add -A`.

**Slow checks have a limit.** Screenshots, browser checks, rendering and performance measurements get at most 10 minutes of command time in this stage, all together; put `timeout` in front of them. After two failed or stalled attempts at the same one, stop: no third try, no new capture script. This server has no graphics card, so never try to measure frame rates, GPU times or real devices here. Missing evidence does not hold up the code: finish it and record what is missing and how to get it in your final list, for the `## Blocked` section of Verify. End only processes you started yourself, by their id, never by name: other runs use the same server.

Read `tasks/triage.md` and keep following the skills listed under `Build skills` while you fix (for example **frontend-ui-engineering** or **doubt-driven-development**); the same hard stop as in the Build stage applies to anything that cannot be undone with `git revert`.

If a finding is wrong, do not change the code: explain why with evidence.

If `tasks/plan.md` has a `Source issue: #<number>` line, end every commit message with `Refs #<number>` (never `Closes` or `Fixes` — a human decides when the issue is done).

Do not try to fix Blocked items (a missing tool, a hosted or manual acceptance, a failure that comes from the sandbox environment, a task under the risk stop): no code change resolves them and the human decides about them at the verify gate.

Finish with a list: each finding or failure, what you changed, and the commit.

End your reply with exactly one of these JSON objects (keep the label in English, never translate it):
- you changed and committed at least one fix: {"preferred_next_label": "Fixed"}
- you found nothing you can fix with a code change (no Fixable item, no Critical or Required finding, no human instruction you could carry out), or three rounds are used up, so you changed nothing: {"preferred_next_label": "Nothing to fix"}
