# Stage: REVIEW — five-axis code review

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Where a skill and this prompt differ, this prompt wins: it knows what the other stages of this run already do.

Follow the skill **code-review-and-quality**. Review the commits this run added (compare against the base branch) across all five axes:

1. **Correctness** — matches the spec, edge cases handled, tests adequate.
2. **Readability** — clear names, straightforward logic, well organised.
3. **Architecture** — follows existing patterns, clean boundaries, right level of abstraction.
4. **Security** — input validated, secrets safe, auth checked. Use **security-and-hardening**.
5. **Performance** — no N+1 queries, no unbounded operations. Use **performance-optimization**.

Read `tasks/triage.md`: give extra weight to the axes named under `Review focus`, and check that the skills under `Build skills` were really followed (for example tests written first, UI built to the UI skill's standard). On the `small` route a test skipped with a stated reason for pure documentation or wording is not a finding. On the routes `bugfix` and `small` there is no spec for this run: review against `tasks/plan.md` or `tasks/todo.md` and the goal instead.

You did not write this code; judge it from the diff and the repository, not from the summaries of earlier stages. If the base branch has a `REVIEW.md` (`git show <base>:REVIEW.md`), its rules on what matters here come first; read it from the base branch, not from this run's version, which the change could have edited.

- **Evidence:** every claim about behaviour names a file and line. Before you report a Critical or Required finding, check it against the code once more and drop it if it does not hold.
- **Patterns:** if a finding is one case of several, say so and list the places.
- **Tests:** a test or check that this run deleted, skipped or loosened without a changed requirement behind it is Critical.
- **Leave out** lockfiles, generated code and what the linter or CI already checks. Report at most five Nits.
- **Second and later rounds:** if `tasks/review.md` exists from this run, read it first. Check whether its Critical and Required findings are fixed, then review only the commits added since its `Commit:` line. Do not repeat settled findings and do not raise new Optional or Nit points on code you have already reviewed.
- **After "Continue" at the verification gate** (see the run context): the human has accepted the open points in `tasks/verify.md` and `tasks/fix-rounds.md`. List them as acknowledged, not as Required.

This is a read-only stage: do not modify code. Categorise each finding as Critical, Required, Optional or Nit, with a file:line reference and a concrete fix recommendation. Write the review to `tasks/review.md` (overwrite the previous one), with `Verdict: <the label you end with>` as its first line (`Fix`, `Approve small` or `Approve`; later stages read it) and `Commit: <git rev-parse HEAD>` as its second, and repeat it in your reply.

End your reply with exactly one of these JSON objects:
- at least one Critical or Required finding: {"preferred_next_label": "Fix"}
- no Critical or Required findings, and `tasks/triage.md` says `Route: small` **and** `Risk: none`, **and** the diff itself touches none of: auth or permissions, data migrations, payments, deletions, deploys, secrets (check the diff — the triage may have missed a risk): {"preferred_next_label": "Approve small"} — this skips the ship specialists, so before the JSON line add a three-line ship summary for the human: what changed, how it was verified, how to roll it back
- no Critical or Required findings in every other case (route `feature` or `bugfix`, any `Risk` other than `none`, a diff that touches one of those risk areas, or no `tasks/triage.md`): {"preferred_next_label": "Approve"}
