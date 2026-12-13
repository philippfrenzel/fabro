# Stage: ADR CHECK — does this change need an architecture decision record?

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. Where a skill tells you to dispatch a subagent and you have no subagent tool, do that work yourself in a separate, deliberate pass. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `verify.md`, `review.md`, `adr.md`, `docs.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

The superpowers skills have no stage for decision records; follow this prompt. Do not change production code in this stage.

## 1. Decide

Read the diff of this run against the base branch (`git diff <base>...HEAD`; the base is the local branch other than `fabro/run/*` that HEAD descends from with the fewest commits in between, else `main`), `.superpowers/run/design.md`, `.superpowers/run/plan.md`, `.superpowers/run/debug.md` (bug lane) and the existing ADRs of the repository.

An ADR is **needed** when the change makes at least one decision of these kinds, and no existing ADR already records it:

1. **Dependencies:** a new runtime framework, library, service or external API, or the replacement of one (not dev-only tools, not version bumps within a major version).
2. **Data:** a new data store, a new or changed data model or schema that needs a migration, a new file or export format that others will read, retention or deletion rules.
3. **Interfaces:** a new or breaking public interface: HTTP API, events, CLI, configuration format, plugin contract.
4. **Security and privacy:** how users authenticate, who may do what, how secrets or personal data are handled.
5. **Infrastructure and operations:** hosting, deployment, environments, CI/CD, monitoring, scaling.
6. **Structure:** a new module or service boundary, an architectural pattern or style, a concurrency, caching or error-handling strategy other parts are expected to follow.
7. **Deviation:** the change departs from an existing ADR or a documented convention (then a new ADR supersedes the old one).
8. **Trade-off:** the run chose between real alternatives with lasting consequences (cost, performance, licensing, vendor lock-in) that would be expensive to reverse.

An ADR is **not needed** for bug fixes, refactors inside the existing patterns, UI and wording changes, tests, documentation, or anything a later contributor could change without re-opening a decision.

## 2. If needed: write the draft

Match the repository's ADR convention (existing ADR directory, numbering, file name pattern, format; project instructions; an `.adr-dir` file). Without one, use `docs/decisions/NNNN-<kebab-title>.md` with the headings Status, Context, Decision, Alternatives, Consequences. Write one ADR per decision with `Status: Proposed`: context, the decision, the alternatives that were considered and why they lost, the consequences. Take the reasons from the design, the plan, the interview answers (`.superpowers/run/answers.md`) and the code; mark anything you had to assume as an assumption. When it supersedes an older ADR, say so in both (never delete an ADR). If the plan has a `Source issue: #<number>` line, mention the issue in the ADR. If a draft from an earlier round of this run exists, update it instead of adding another one.

Commit the ADR files on their own (`git add <file>`, never `git add -A`), message `Add ADR <number>: <title>`, ending with `Refs #<number>` when there is a source issue.

## 3. Record and report

Write `.superpowers/run/adr.md` (overwrite it): `ADR: needed` or `ADR: not needed`, the criteria that apply (by number and name) with the evidence (file, dependency, endpoint), and the path of each ADR you wrote. Repeat it in your reply; when you wrote an ADR, show its full text, because the human decides about it at the next gate.

End your reply with exactly one of these JSON objects (keep the label in English, never translate it):
- you wrote or updated at least one ADR: {"preferred_next_label": "Needed"}
- no criterion applies, or an existing ADR already records every decision: {"preferred_next_label": "Not needed"}
