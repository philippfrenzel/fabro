# Stage: REVIEW — independent code review

Goal of this run: {{ goal }}

This is a read-only stage: do not modify code. Read `.kiss/analysis.md`, `.kiss/plan.md` and `.kiss/verify.md`, then review every commit this run added (`git log --oneline origin/HEAD..HEAD`, `git diff origin/HEAD...HEAD`; if `origin/HEAD` is missing use `origin/main`).

Check:
1. **Correctness** — every acceptance criterion met; edge cases; tests that really test the behaviour.
2. **Simplicity** — no needless abstraction, dead code or speculative options; reuse of what exists.
3. **Fit** — follows the repository's patterns, language and spelling.
4. **Security** — input validated, no secrets, permissions checked.
5. **Performance** — nothing unbounded or obviously slow.
6. **Hygiene** — no run notes, tool folders (`.kiss/`, `.agents/`, `.codex/`), build output or unrelated changes in the diff.

If the base branch has a `REVIEW.md` (`git show origin/HEAD:REVIEW.md`), its rules come first; read it from the base branch, not from this run's version. Judge from the diff, not from the summaries. A test or check that this run deleted, skipped or loosened without a changed requirement behind it is Critical, and so is a `## Fixable` item of `.kiss/verify.md` that is still open. Check each Critical and Required finding against the code once more and drop it if it does not hold. If it is one case of a pattern, list every place. Leave out lockfiles, generated code and what CI already checks; at most five Nits. In a later round, check the earlier findings and rebuttals, then review only what changed since the `Commit:` line of the previous `.kiss/review.md`.

Rate each finding Critical, Required, Optional or Nit, with `file:line` and a concrete fix. Write `.kiss/review.md` (overwrite it, but keep a `## Rebuttals` section from an earlier round) with exactly `Verdict: Approve` or `Verdict: Fix` as its first line and `Commit: <git rev-parse HEAD>` as its second; a script reads both and refuses the merge without them.

End your reply with exactly one of these JSON objects (keep the label in English):
- at least one Critical or Required finding: {"preferred_next_label": "Fix"}
- none: {"preferred_next_label": "Approve"}
