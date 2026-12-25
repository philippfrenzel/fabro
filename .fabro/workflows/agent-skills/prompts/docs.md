# Stage: DOCUMENTATION — update what this change affects, clean up what is no longer valid

Goal of this run: {{ goal }}

Skills from https://github.com/addyosmani/agent-skills are installed in this sandbox at `~/.agent-skills/skills/<skill-name>/SKILL.md` (specialist personas at `~/.agent-skills/agents/<name>.md`). Before acting, read every skill file named below in full and follow its process, including its verification steps. Paths inside a skill (for example `references/...`) are relative to that skill's directory. When a skill points to another skill by name, read that one too when it applies. Where a skill and this prompt differ, this prompt wins: it knows what the other stages of this run already do.

Follow the skill **documentation-and-adrs**, including its section on documentation drift. Do not change production code or tests in this stage; only documentation and run artifacts.

The base branch is the local branch other than `fabro/run/*` that HEAD descends from with the fewest commits in between, else `main`. "This run" means the commits `<base>..HEAD`.

## 1. The ADR

Read `tasks/adr.md`. If the ADR check wrote an ADR, the human answered at the ADR gate (the answer is in the run context):
- **Accept**: set the status of this run's ADRs to `Accepted` (and the superseded ones to `Superseded by …`).
- **No ADR**: remove the ADRs this run added (`git rm`), and revert any `Superseded by` note this run added to an older ADR.

## 2. Update the documentation this change affects

Bring README, `docs/`, API references, configuration and operations guides, the changelog (only if the repository keeps one) and module docs in line with what this run changed: new commands, endpoints, settings, behaviour, limits. Move durable knowledge out of the run's working files into real documentation: what a later reader needs from `SPEC.md`, `tasks/plan.md` or the interview answers belongs in the docs or the ADR, not only in a run artifact. Write in the language the existing docs use.

## 3. Check existing artifacts for validity and remove what is obsolete

Check, with version control and not by how confident a document sounds:
- **Documentation**: every doc this run's diff touches or that names a changed file, command, endpoint, setting or type. Check that what it names still exists and still behaves as described. Fix what you can; remove sections or files that describe something that no longer exists.
- **Run artifacts from earlier runs**: files under `tasks/`, delta specs `SPEC-<change>.md`, a `spec/` directory, `docs/superpowers/` plans and specs, and similar working files that were committed by earlier workflow runs and are not written by this run (`git log <base>..HEAD -- <file>` is empty). Such a file is obsolete when the work it describes is done (merged, or its issue closed) or abandoned. Move anything durable into the docs first (step 2), then remove it. Files Fabro hid from this run are not yours to remove: it marks them skip-worktree (`git ls-files -v` lists them with `S`), and they stay out of this run's view without a deletion. Never `git rm` one, and never bring one back.
- `SPEC.md` is the project's living spec when it describes the whole product: keep it and update it; it is obsolete only when it describes a single finished change.

Never remove: ADRs (supersede or deprecate them instead), LICENSE, README, CHANGELOG, contribution or security policies, anything under the code or test directories, and **this run's own working files** (`tasks/triage.md`, `tasks/plan.md`, `tasks/todo.md`, `tasks/questions.md`, `tasks/answers.md`, `tasks/verify.md`, `tasks/fix-rounds.md`, `tasks/review.md`, `tasks/adr.md`, `tasks/ship/`, this run's spec): the ship stages and the pull request still read them. When you cannot tell whether something is still valid, keep it and list it as "can't tell".

## 4. Commit and report

Commit documentation updates and removals in separate commits (`git add <file>` / `git rm <file>`, never `git add -A`) so each can be reverted on its own: `Update docs for <change>` and `Remove obsolete <what>`. If `tasks/plan.md` has a `Source issue: #<number>` line, end every commit message with `Refs #<number>`.

Write `tasks/docs.md` (overwrite it) and repeat it in your reply: the docs you updated, each file you removed with the reason and the commit, the things you could not tell, and the ADR outcome. Removed files are also removed on the base branch when this branch is merged, so be specific.

End your reply with exactly one of these JSON objects (keep the label in English, never translate it). Take the choice from the first line of `tasks/review.md` (`Verdict: …`):
- the verdict is `Approve small`: {"preferred_next_label": "Ship small"}
- the verdict is `Approve`, or there is no verdict line: {"preferred_next_label": "Ship"}
