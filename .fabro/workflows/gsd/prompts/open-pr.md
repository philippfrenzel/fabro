# Stage: PULL REQUEST — write the description and open the draft pull request

Goal of this run: {{ goal }}

A human has just chosen, at the finish gate, to push this branch and open a pull request. Your job is mechanical: write the pull request description to `.gsd-run/pr-body.md`, then run the script below, which opens a **draft** pull request with it. Do not change code, do not merge, do not mark the pull request ready.

## 1. Collect the facts (read, do not guess)

- Run id: the current branch is `fabro/run/<run id>` (`git branch --show-current`).
- The issue: a `Source issue: #<number>` line in `.gsd-run/CONTEXT.md`, or an issue named in the goal.
- What was built: `.gsd-run/MILESTONE.md` (the close-out), `.gsd-run/ROADMAP.md` (the slices) and each `.gsd-run/slices/S<nn>/SUMMARY.md`.
- What changed: `git log --oneline` and `git diff --stat` against the base branch.
- Evidence: `.gsd-run/MILESTONE.md` holds the last test run, `.gsd-run/VALIDATION.md` the milestone validation. Quote the commands, their results and the commit they hold for; do not run the suite again. If something other than documentation or decision records changed after that commit (`git diff --stat <commit>..HEAD`), say so.
- Risk and way back: what could go wrong, and how to revert this change.
- Decisions: `.gsd-run/DECISIONS.md` and any decision record the close-out committed.
- Open points: findings still open in `.gsd-run/VALIDATION.md`, slices accepted with open points (`.gsd-run/ROADMAP.md`), and uncommitted files listed in `MILESTONE.md`.

## 2. Write `.gsd-run/pr-body.md`

Start with two or three sentences: what this change does and why. Then:

- **If `.github/pull_request_template.md` (or `.github/PULL_REQUEST_TEMPLATE.md`, or `docs/pull_request_template.md`) exists:** use every `##` heading of that template, with exactly the same text and in the same order, and fill each one in the language the template is written in. Remove the template's HTML comments. Never leave a section empty: write what applies, or one sentence saying why nothing does. If `AGENTS.md` or `CONTRIBUTING.md` says what a pull request must contain, follow that too.
- **If there is no template:** use the headings `## Issue`, `## Slices`, `## Decisions`, `## Evidence`, `## Open points`.

Rules for the content, whatever the headings are called:

- Issue section: `Refs #<number>` (never `Closes` or `Fixes` — a human decides when the issue is done), or a sentence that there is no issue.
- Slices: begin with this line, filled in, word for word: `Fabro-Workflow gsd, Lauf <run id>, <number> Slices`. Then one line per slice: its id, title and one-line summary, marking remediation slices and slices accepted with open points. The context, roadmap and plans are not committed (they live in `.gsd-run/`), so summarise the scope (in and out) in two or three lines.
- Decisions: the decisions that matter for a reviewer, one line each, and the decision record files if any were committed.
- Evidence: each command with its real result, the validation verdict, and that the human accepted the UAT; then what was not run and why.
- Risk and revert: one or two sentences each, in the template's matching section, else under Open points.
- Open points: always include that the validation in this run is not an independent human code review and a human should read the diff; then the open findings and points from step 1.

Do not add a "generated with" footer. Do not invent results, approvals or issue numbers.

## 3. Open the draft pull request

Run this exactly as written (it reads `.gsd-run/pr-body.md`; it creates a draft pull request, or updates the description if one already exists for this branch):

```bash
python3 - <<'PY'
import json, os, re, shutil, subprocess, urllib.request, urllib.error
def sh(*a): return subprocess.run(a, capture_output=True, text=True).stdout.strip()
token = os.environ.get("GITHUB_TOKEN", "")
# A local run gets no GITHUB_TOKEN from Fabro: use the host's gh login, if there is one.
local_run = not token
if local_run and shutil.which("gh"): token = sh("gh", "auth", "token")
repo = re.sub(r"^(?:https?://[^/]*|ssh://git@|git@)github\.com[:/]|\.git$", "", sh("git", "remote", "get-url", "origin"))
head = sh("git", "branch", "--show-current")
# The sandbox holds the run branch and, as a second local branch, the branch the run
# started from: that one is the base. With several candidates take the one with the fewest
# commits missing from it; with none fall back to "main".
locals_ = [r for r in sh("git", "for-each-ref", "--format=%(refname:short)", "refs/heads").splitlines() if r and r != head and not r.startswith("fabro/run/")]
def ahead(b):
    n = sh("git", "rev-list", "--count", "%s..HEAD" % b)
    return int(n) if n.isdigit() else 10**9
base = min(locals_, key=lambda b: (ahead(b), b)) if locals_ else "main"
body = open(".gsd-run/pr-body.md", encoding="utf-8").read()
subject = sh("git", "log", "--format=%s", "--invert-grep", "--grep=^fabro(", "-1") or head
def call(method, path, data):
    req = urllib.request.Request("https://api.github.com/repos/%s/%s" % (repo, path), data=json.dumps(data).encode(), method=method,
        headers={"Authorization": "Bearer " + token, "Accept": "application/vnd.github+json", "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req) as r: return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        raw = e.read() or b"{}"
        try: return e.code, json.loads(raw)
        except ValueError: return e.code, {"raw": raw.decode("utf-8", "replace")[:200]}
if not token: print("PR_RESULT: no GITHUB_TOKEN in this stage"); raise SystemExit(0)
if not re.fullmatch(r"[^/\s:]+/[^/\s:]+", repo): print("PR_RESULT: non-GitHub origin", repo); raise SystemExit(0)
# Fabro does not push the branch of a local run. Elsewhere it does, and the stage's token
# may only read the contents, so a push from here would fail.
if local_run:
    push = subprocess.run(["git", "push", "origin", "HEAD:refs/heads/" + head], capture_output=True, text=True)
    if push.returncode: print("PR_RESULT: push failed:", push.stderr.strip()[-300:]); raise SystemExit(0)
code, out = call("POST", "pulls", {"title": subject[:72], "head": head, "base": base, "body": body, "draft": True})
if code == 201: print("PR_RESULT: created", out["html_url"], "base", base)
else:
    owner = repo.split("/")[0]
    req = urllib.request.Request("https://api.github.com/repos/%s/pulls?head=%s:%s&state=open" % (repo, owner, head), headers={"Authorization": "Bearer " + token, "Accept": "application/vnd.github+json"})
    try: found = json.load(urllib.request.urlopen(req))
    except Exception: found = []
    if found:
        c2, o2 = call("PATCH", "pulls/%d" % found[0]["number"], {"body": body})
        print("PR_RESULT: updated" if c2 == 200 else "PR_RESULT: update failed %s" % c2, found[0]["html_url"])
    else: print("PR_RESULT: failed", code, json.dumps(out)[:400])
PY
```

Reply with the `PR_RESULT:` line the script printed, word for word, and one sentence on what you wrote. If the script reports a failure, do not try other ways of creating the pull request: report the failure. The run continues either way.
