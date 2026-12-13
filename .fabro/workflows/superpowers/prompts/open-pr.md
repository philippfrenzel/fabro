# Stage: PULL REQUEST — write the description and open the draft pull request

Goal of this run: {{ goal }}

A human has just chosen, at the finish gate, to push this branch and open a pull request (option 2 of the **finishing-a-development-branch** skill). Your job is mechanical: write the pull request description to `.superpowers/run/pr-body.md`, then run the script below, which opens a **draft** pull request with it. Do not change code, do not merge, do not mark the pull request ready.

## 1. Collect the facts (read, do not guess)

- Run id: the current branch is `fabro/run/<run id>` (`git branch --show-current`).
- The lane this run took: `.superpowers/run/debug.md` with a `## Root cause` section means the bug lane; otherwise a design lane (`.superpowers/run/design.md`).
- The issue: a `Source issue: #<number>` line in `.superpowers/run/plan.md`, or an issue named in the goal.
- What changed: `git log --oneline` and `git diff --stat` against the base branch.
- Evidence: `.superpowers/run/finish.md` holds the last test run; `.superpowers/run/ledger.md` the per-task RED/GREEN record. Run the project's test command once yourself to state a current result. If you cannot run it, say so.
- Decisions and docs: `.superpowers/run/adr.md` (the ADR file and its status, or why none was needed) and `.superpowers/run/docs.md` (docs updated, every file removed with its reason). Name the ADR in the Evidence section and list every removed file under Open points: merging the pull request removes it from the base branch too.
- Open points: findings still open in `.superpowers/run/review.md`, pushbacks and rulings in the ledger, and tasks the Execute stage left open.

## 2. Write `.superpowers/run/pr-body.md`

Start with two or three sentences: what this change does and why. Then:

- **If `.github/pull_request_template.md` (or `.github/PULL_REQUEST_TEMPLATE.md`, or `docs/pull_request_template.md`) exists:** use every `##` heading of that template, with exactly the same text and in the same order, and fill each one in the language the template is written in. Remove the template's HTML comments. Never leave a section empty: write what applies, or one sentence saying why nothing does. If `AGENTS.md` or `CONTRIBUTING.md` says what a pull request must contain, follow that too.
- **If there is no template:** use the headings `## Issue`, `## Design`, `## Skills`, `## Evidence`, `## Open points`.

Rules for the content, whatever the headings are called:

- Issue section: `Refs #<number>` (never `Closes` or `Fixes` — a human decides when the issue is done), or a sentence that there is no issue.
- Design: the design and the plan are not committed (they live in `.superpowers/run/`), so summarise the chosen approach, the rejected ones and the interview answers in a few lines; on the bug lane, the root cause.
- Skills section — begin with this line, filled in, word for word: `Fabro-Workflow superpowers, Lauf <run id>, Lane <design | small | bug>`. Then list the skills of the stages this run went through, from github.com/obra/superpowers:
  - design lane: Brainstorm `brainstorming`; Write plan `writing-plans`
  - small lane: Brainstorm `brainstorming`
  - bug lane: Debug `systematic-debugging`, `test-driven-development`
  - every lane: Execute `executing-plans`, `test-driven-development`, `verification-before-completion`; Verify `verification-before-completion`; Code review `requesting-code-review`; Fix (if it ran) `receiving-code-review`, `systematic-debugging`; Finish `finishing-a-development-branch`
  Then one sentence: this lists the skills the stages were told to follow; it does not prove each was followed. Do not name any skill that is not in these lists.
- Evidence section: each command with its real result; then what was not run and why.
- Open points section: always include that the review in this run is not an independent human review and a human should read the diff; then the open findings, pushbacks and open tasks from step 1.

Do not add a "generated with" footer. Do not invent results, approvals or issue numbers.

## 3. Open the draft pull request

Run this exactly as written (it reads `.superpowers/run/pr-body.md`; it creates a draft pull request, or updates the description if one already exists for this branch):

```bash
python3 - <<'PY'
import json, os, re, subprocess, urllib.request, urllib.error
def sh(*a): return subprocess.run(a, capture_output=True, text=True).stdout.strip()
token = os.environ.get("GITHUB_TOKEN", "")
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
body = open(".superpowers/run/pr-body.md", encoding="utf-8").read()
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
