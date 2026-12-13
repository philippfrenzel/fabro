# Stage: DOCUMENTATION — update what this change affects, clean up what is no longer valid

Goal of this run: {{ goal }}

Skills from https://github.com/obra/superpowers are installed in this sandbox at `~/.superpowers-skills/skills/<skill-name>/SKILL.md`. Before acting, read every skill file named below in full and follow its process, including its verification steps and its red-flag tables. Paths inside a skill (for example `code-reviewer.md` or `references/...`) are relative to that skill's directory. When a skill points to another skill by name (`superpowers:<name>`), read `~/.superpowers-skills/skills/<name>/SKILL.md` when it applies.

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates, which come after this stage. Where a skill tells you to ask your human partner, wait for an answer or offer a choice, do what this prompt says instead and never stop to wait. Where a skill tells you to dispatch a subagent and you have no subagent tool, do that work yourself in a separate, deliberate pass. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

The run's working files live in `.superpowers/run/` (git ignores that directory, so these files are never committed): `design.md`, `questions.md`, `answers.md`, `plan.md`, `debug.md`, `ledger.md`, `verify.md`, `review.md`, `adr.md`, `docs.md`, `finish.md`. Write them where this prompt says, not at the locations the skills name (`docs/superpowers/...`).

The superpowers skills have no documentation stage; follow this prompt, with **verification-before-completion** for every claim that a document is still valid. Do not change production code or tests in this stage; only documentation and old run artifacts.

The base branch is the local branch other than `fabro/run/*` that HEAD descends from with the fewest commits in between, else `main`. "This run" means the commits `<base>..HEAD`.

## 1. The ADR

Read `.superpowers/run/adr.md`. If the ADR check wrote an ADR, the human answered at the ADR gate (the answer is in the run context):
- **Accept**: set the status of this run's ADRs to `Accepted` (and the superseded ones to `Superseded by …`).
- **No ADR**: remove the ADRs this run added (`git rm`), and revert any `Superseded by` note this run added to an older ADR.

## 2. Update the documentation this change affects

Bring README, `docs/`, API references, configuration and operations guides, the changelog (only if the repository keeps one) and module docs in line with what this run changed: new commands, endpoints, settings, behaviour, limits. Move durable knowledge out of the run's working files into real documentation: what a later reader needs from `.superpowers/run/design.md`, `.superpowers/run/plan.md` or the interview answers belongs in the docs or the ADR, not only in a run artifact. Write in the language the existing docs use.

## 3. Check existing artifacts for validity and remove what is obsolete

Check, with version control and not by how confident a document sounds:
- **Documentation**: every doc this run's diff touches or that names a changed file, command, endpoint, setting or type. Check that what it names still exists and still behaves as described. Fix what you can; remove sections or files that describe something that no longer exists.
- **Run artifacts from earlier runs**: files under `tasks/`, delta specs `SPEC-<change>.md`, a `spec/` directory, `docs/superpowers/` plans and specs, and similar working files that were committed by earlier workflow runs and are not written by this run (`git log <base>..HEAD -- <file>` is empty). Such a file is obsolete when the work it describes is done (merged, or its issue closed) or abandoned. Move anything durable into the docs first (step 2), then remove it.
- `SPEC.md` is the project's living spec when it describes the whole product: keep it and update it; it is obsolete only when it describes a single finished change.

Never remove: ADRs (supersede or deprecate them instead), LICENSE, README, CHANGELOG, contribution or security policies, anything under the code or test directories, and `.superpowers/` (this run's working files, never committed). When you cannot tell whether something is still valid, keep it and list it as "can't tell".

## 4. Commit and report

Commit documentation updates and removals in separate commits (`git add <file>` / `git rm <file>`, never `git add -A`) so each can be reverted on its own: `Update docs for <change>` and `Remove obsolete <what>`. If the plan has a `Source issue: #<number>` line, end every commit message with `Refs #<number>`.

Write `.superpowers/run/docs.md` (overwrite it) and repeat it in your reply: the docs you updated, each file you removed with the reason and the commit, the things you could not tell, and the ADR outcome. Removed files are also removed on the base branch when this branch is merged, so be specific.
