# Stage: PULL REQUEST — describe the fix and open the draft pull request

Goal of this run: {{ goal }}

A human has just agreed, at the gate, to push this branch and open a pull request. The job is mechanical: write the description to `.superpowers/run/pr-body.md`, then run the script below. Do not change code, do not merge, do not mark the pull request ready, do not touch the issue.

## 1. Write `.superpowers/run/pr-body.md`

Take the facts from `.superpowers/run/report.md`, `git log --oneline` and `git diff --stat`; do not invent results, approvals or issue numbers. Start with two or three sentences on what was broken and how it is fixed.

- If `.github/pull_request_template.md` (or `.github/PULL_REQUEST_TEMPLATE.md`, or `docs/pull_request_template.md`) exists, use every `##` heading of it, same text and order, in the template's language, without its HTML comments. Follow what `AGENTS.md` or `CONTRIBUTING.md` require of a pull request.
- Otherwise use `## Issue`, `## Root cause`, `## Evidence`, `## Open points`.

Whatever the headings:

- With a `Source issue: #<number>` line in the report, write `Refs #<number>` (never `Closes` or `Fixes`: a human closes the issue). Without one, say there is no issue.
- Evidence: the regression test, each command with its real result, and what was not run.
- Open points: always say that no independent review took place and a human should read the diff.

Do not add a "generated with" footer.

## 2. Open the draft pull request

Run this exactly as written. It writes its result to `.superpowers/run/pr-result`.

```bash
python3 -I - <<'PY'
import json, os, re, shutil, subprocess, urllib.parse, urllib.request
def run(*a): return subprocess.run(a, capture_output=True, text=True)
def sh(*a): return run(*a).stdout.strip()
def done(*words):
    line = "PR_RESULT: " + " ".join(str(w) for w in words)
    with open(".superpowers/run/pr-result", "w", encoding="utf-8") as f: f.write(line + "\n")
    print(line); raise SystemExit(0)
origin = sh("git", "remote", "get-url", "origin")
m = re.fullmatch(r"(?:https?://(?:[^/@]*@)?|ssh://git@|git@)github\.com[:/]([^/\s]+/[^/\s]+?)(?:\.git)?/?", origin)
if not m: done("skipped: the origin is not a GitHub repository")
repo = m.group(1)
token = os.environ.get("GITHUB_TOKEN", "")
# A local run gets no GITHUB_TOKEN from Fabro: use the host's gh login, and push from here.
# Otherwise Fabro has pushed the branch already, and the token may only read the contents.
local_run = not token
if local_run and shutil.which("gh"): token = sh("gh", "auth", "token")
if not token: done("failed: no GitHub token")
head = sh("git", "branch", "--show-current")
if local_run:
    push = run("git", "push", "origin", "HEAD:refs/heads/" + head)
    if push.returncode: done("failed: push:", " ".join(push.stderr.replace(token, "***").split())[-300:])
api = os.environ.get("GITHUB_API_URL", "https://api.github.com").rstrip("/") + "/repos/" + repo + "/pulls"
def call(url, data=None):
    req = urllib.request.Request(url, data=None if data is None else json.dumps(data).encode(),
        headers={"Authorization": "Bearer " + token, "Accept": "application/vnd.github+json", "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=60) as r: return json.load(r)
    except (OSError, ValueError) as e: done("failed: GitHub API:", e)
query = urllib.parse.urlencode({"head": repo.split("/")[0] + ":" + head, "state": "open"})
found = call(api + "?" + query)
if found: done("exists", found[0]["html_url"])
# The base is the local branch the run started from: the one with the fewest commits missing.
others = [b for b in sh("git", "for-each-ref", "--format=%(refname:short)", "refs/heads").splitlines() if b != head and not b.startswith("fabro/run/")]
def ahead(b):
    n = sh("git", "rev-list", "--count", b + "..HEAD")
    return int(n) if n.isdigit() else 10**9
base = min(others, key=lambda b: (ahead(b), b)) if others else "main"
title = sh("git", "log", "--format=%s", "--invert-grep", "--grep=^fabro(", "-1") or head
with open(".superpowers/run/pr-body.md", encoding="utf-8") as f: body = f.read()
out = call(api, {"title": title[:72], "head": head, "base": base, "body": body, "draft": True})
done("created", out["html_url"], "base", base)
PY
```

Reply with the `PR_RESULT:` line, word for word, and one sentence on what you wrote. If it reports a failure, do not try another way of creating the pull request: the next stage fails the run.
