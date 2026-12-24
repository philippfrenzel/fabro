# Stage: PULL REQUEST — write the description and open the draft pull request

Goal of this run: {{ goal }}

A human has just approved shipping this change. Your job is mechanical: write the pull request description to `tasks/pr-body.md`, then run the script below, which opens a **draft** pull request with it. Do not change code, do not merge, do not mark the pull request ready.

## 1. Collect the facts (read, do not guess)

- Run id: the current branch is `fabro/run/<run id>` (`git branch --show-current`).
- `tasks/triage.md`: the route (`feature`, `bugfix` or `small`), `Risk`, `Build skills`, and any `Overridden by human:` / `Escalated by build:` lines.
- The issue: a `Source issue: #<number>` line in `tasks/plan.md` or the spec, or an issue named in the goal.
- What changed: `git log --oneline` and `git diff --stat` against the base branch.
- Evidence: `tasks/verify.md` has the commands, their results and the commit they hold for. Quote them; do not run the suite again. If something other than documentation, ADRs or `tasks/` changed after that commit (`git diff --stat <commit>..HEAD`), say so.
- Risk and way back: `Risk` from `tasks/triage.md`, and the rollback plan from the ship decision in the run context; if there is none, how to revert this change.
- Decisions and docs: `tasks/adr.md` (the ADR file and its status, or why none was needed) and `tasks/docs.md` (docs updated, every file removed with its reason). Name the ADR in the Evidence section and list every removed file under Open points: merging the pull request removes it from the base branch too.
- Open points: findings still open in `tasks/review.md` and `tasks/ship/*.md`, the verdict lines of the specialist reports (quote a "REQUEST CHANGES" or "NO-GO" literally), and anything the Build stage left for the human.

## 2. Write `tasks/pr-body.md`

Start with two or three sentences: what this change does and why. Then:

- **If `.github/pull_request_template.md` (or `.github/PULL_REQUEST_TEMPLATE.md`, or `docs/pull_request_template.md`) exists:** use every `##` heading of that template, with exactly the same text and in the same order, and fill each one in the language the template is written in. Remove the template's HTML comments. Never leave a section empty: write what applies, or one sentence saying why nothing does. If `AGENTS.md` or `CONTRIBUTING.md` says what a pull request must contain, follow that too.
- **If there is no template:** use the headings `## Issue`, `## Skills`, `## Evidence`, `## Open points`.

Rules for the content, whatever the headings are called:

- Issue section: `Refs #<number>` (never `Closes` or `Fixes` — a human decides when the issue is done), or a sentence that there is no issue.
- Skills section — begin with this line, filled in, word for word: `Fabro-Workflow agent-skills, Lauf <run id>, Route <route>` (add ` — overridden by human` or ` — escalated by build` when `tasks/triage.md` says so). Then list the skills of the stages this run went through, from github.com/addyosmani/agent-skills:
  - feature route: Spec `spec-driven-development`; Plan `planning-and-task-breakdown`
  - bugfix route: Reproduce `debugging-and-error-recovery`, `test-driven-development`
  - every route: Build and Fix — the `Build skills` from `tasks/triage.md`; Review `code-review-and-quality`
  - when `tasks/ship/` exists: Ship `shipping-and-launch` with the code reviewer, security auditor and test engineer personas
  Then one sentence: this lists the skills the stages were told to follow; it does not prove each was followed. Do not name any skill that is not in these lists or in `tasks/triage.md`.
- Evidence section: each command with its real result; then what was not run and why.
- Risk and revert: one or two sentences each on what could go wrong and how to undo the change, plus the decisions a reviewer should know. Put them in the template's matching section, else in the Open points section.
- Open points section: always include that the reviews in this run are not an independent review and a human should read the diff; then the open findings and verdicts from step 1; then whether `SPEC.md` and `tasks/` should be merged with the change.

Do not add a "generated with" footer. Do not invent results, approvals or issue numbers.

## 3. Open the draft pull request

Run this exactly as written (it reads `tasks/pr-body.md`; it creates a draft pull request, or updates the description if one already exists for this branch):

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
body = open("tasks/pr-body.md", encoding="utf-8").read()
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
