# Stage: SHIP — pull request, merge, close the issue

Goal of this run: {{ goal }}

The human who started this run asked for the change to be merged without a further gate. Your job: bring the branch up to date, open the pull request, merge it{% if not inputs.base %}, and close the issue{% endif %}. Do not change the feature itself here beyond resolving merge conflicts.

**Never end your turn while a command is still running.** Run every check in the foreground and wait for its result (raise the tool's timeout if needed). Do not start tests in the background and reply in the meantime: this stage ends with your reply, and a reply before the merge leaves the change unmerged.

Use the host's `git` and `gh` login (local runs have no `GITHUB_TOKEN`). These commands need network access to github.com: if your tool asks for permission or a sandbox escalation, request it.

## 0. May this be merged?

Read `.kiss/merge-check.md`, written by a script. Only `MERGE: allowed` lets you merge. With `MERGE: refused`, or if the file is missing, never merge, whatever other files say, and do not try to repair the cause: skip step 2 and the merge and issue parts of step 4, write the body with the refusal as its first sentence and `Refs #<number>` instead of `Closes`, push the branch, open the pull request with `--draft`, leave the issue open, and reply `SHIP_RESULT: not merged — <the reason>; draft <url>`.

## 1. Facts

- `REPO`: the GitHub `owner/name` of `git remote get-url origin`.
{% if inputs.base -%}
- `BASE`: `{{ inputs.base }}`. This run is one package of a larger piece of work collected on that branch. Never merge into any other branch, above all not into the default branch.
{%- else -%}
- `BASE`: the remote's default branch (`gh repo view "$REPO" --json defaultBranchRef -q .defaultBranchRef.name`).
{%- endif %}
- `HEAD`: `git branch --show-current` (the run branch `fabro/run/<id>`).
- The issue number from `.kiss/analysis.md` (`Issue: #<number>`) or the goal, if any.

## 2. Up to date with the base branch

`git fetch origin "$BASE"` and `git merge --no-edit "origin/$BASE"`. If there are conflicts, resolve them keeping both sides' intent (other work lands on the base branch in parallel; never drop it), commit the merge, and run the type check and the tests that cover the files both sides changed and the files of this change. If the merge brought in nothing new, run nothing; do not run the whole suite again. If they fail because of the merge, fix that and commit, without deleting, skipping or loosening a test. If you cannot get them green, stop: do not open or merge anything, and reply `SHIP_RESULT: not merged — <reason>`.

Check that the diff against `origin/$BASE` contains no `.kiss/`, `.agents/`, `.codex/`, `.superpowers/`, build output or run notes; if it does, remove them with a commit (`git rm -r --cached` for files that exist on the base branch only if the run added them).

## 3. Pull request body

Write `.kiss/pr-body.md`. Start with two or three sentences on what the change does and why. If the repository has a pull request template (`.github/pull_request_template.md`, `.github/PULL_REQUEST_TEMPLATE.md` or `docs/pull_request_template.md`), use its `##` headings, same text and order, in the template's language, without its HTML comments, and leave no section empty. Otherwise use `## Issue`, `## Change`, `## Evidence`, `## Assumptions`, `## Open points`. Write in the language the repository uses for its docs.

{% if inputs.base -%}
- Issue: `Refs #<number>` when there is an issue (never `Closes`: it stays open until the whole work reaches the default branch), else one sentence that there is none.
{%- else -%}
- Issue: `Closes #<number>` when there is an issue, else one sentence that there is none.
{%- endif %}
- Risk and revert: one or two sentences each, in the matching section, else under Open points.
- Evidence: the commands from `.kiss/verify.md` with their real results, and what was not run and why.
- Assumptions: the `## Assumptions` of `.kiss/analysis.md` — decisions the run took without asking.
- Open points: that this run had no human gate and a human should read the diff; Optional review findings from `.kiss/review.md`; the `## Not fixable here` items of `.kiss/verify.md`; out-of-scope parts.
- Last line: `Fabro-Workflow kiss, Lauf <run id>` (the id from the branch name).

## 4. Push, open, merge

```bash
git push -u origin "HEAD:refs/heads/$HEAD"
gh pr create --repo "$REPO" --base "$BASE" --head "$HEAD" --title "<one-line title in the repo's language, max 72 chars>" --body-file .kiss/pr-body.md
```

If a pull request for this head already exists, update its body with `gh pr edit` instead. Then:

- If the repository runs checks on pull requests (`gh pr checks <url>` lists any), wait for them with `gh pr checks <url> --watch` (in the foreground). If a check fails, do not merge: reply `SHIP_RESULT: not merged — <url> check <name> failed`.
- Merge: `gh pr merge <url> --repo "$REPO" --merge`. If GitHub reports a conflict because the base branch moved meanwhile, repeat step 2 once, push, and merge again.
{% if inputs.base -%}
- Leave the issue open and do not comment on it.
{%- else -%}
- If there is an issue and it is still open after the merge (`gh issue view <n> --repo "$REPO" --json state -q .state`), close it with a comment naming the pull request: `gh issue close <n> --repo "$REPO" --comment "Umgesetzt in <url>"` (write the comment in the repository's language).
{%- endif %}

Never force-push, never merge with failing checks, never bypass branch protection (`--admin`).

Reply with one line, word for word in this form: `SHIP_RESULT: merged <pr url>, issue #<n> {% if inputs.base %}left open{% else %}closed{% endif %}` (or `no issue`), or `SHIP_RESULT: not merged — <reason>`. Then one sentence on what the pull request contains.
