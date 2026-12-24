# Stage: ADR CHECK — does this change need an architecture decision record?

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Where a skill and this prompt differ, this prompt wins: it knows what the other stages of this run already do.

Follow the ADR parts of the skill **documentation-and-adrs**. Do not change production code in this stage.

## 1. Decide

Read the diff of this run against the base branch (`git diff <base>...HEAD`; the base is the local branch other than `fabro/run/*` that HEAD descends from with the fewest commits in between, else `main`), the spec (`SPEC.md` or the `SPEC-<change>.md` of this change, when the route is `feature`), `tasks/plan.md`, `tasks/triage.md` and the existing ADRs of the repository.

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

Match the repository's ADR convention (existing ADR directory, numbering, file name pattern, format; project instructions; an `.adr-dir` file). Without one, use `docs/decisions/NNNN-<kebab-title>.md` and the skill's template. Write one ADR per decision with `Status: Proposed`: context, the decision, the alternatives that were considered and why they lost, the consequences. Take the reasons from the spec, the plan, the interview answers and the code; mark anything you had to assume as an assumption. When it supersedes an older ADR, say so in both (never delete an ADR). If `tasks/plan.md` has a `Source issue: #<number>` line, mention the issue in the ADR. If a draft from an earlier round of this run exists, update it instead of adding another one.

Commit the ADR files on their own (`git add <file>`, never `git add -A`), message `Add ADR <number>: <title>`, ending with `Refs #<number>` when there is a source issue.

## 3. Record and report

Write `tasks/adr.md` (overwrite it): `ADR: needed` or `ADR: not needed`, the criteria that apply (by number and name) with the evidence (file, dependency, endpoint), and the path of each ADR you wrote. Repeat it in your reply; when you wrote an ADR, show its full text, because the human decides about it at the next gate.

End your reply with exactly one of these JSON objects (keep the label in English, never translate it):
- you wrote or updated at least one ADR: {"preferred_next_label": "Needed"}
- no criterion applies, or an existing ADR already records every decision: {"preferred_next_label": "Not needed"}
