# Stage: REPORT AND PULL REQUEST — tell what was wrong, then publish the draft

Bug report of this run: {{ goal }}

Verification passed. Do not change code, do not merge, and do not close the issue: a human decides about both.

## 1. Collect the facts (read, do not guess)

- `.bugfix/run/debug.md`: reproduction, root cause and, if present, the `Source issue: #<number>` line.
- `.bugfix/run/verify.md`: the commands that really ran, with exit codes and results.
- The change: `git log --stat` for the commits of this run.

## 2. Write `.bugfix/run/report.md`

Keep it short and write it in the language of the bug report:

- the root cause;
- what was changed;
- every check that ran, with its command and result, and anything not checked.

Do not invent results, approvals or issue numbers.

## 3. Write `.bugfix/run/pr-body.md`

Start with two or three sentences: what was broken and how it is fixed. Then:

- **If the repository has a pull request template** (`.github/pull_request_template.md`, `.github/PULL_REQUEST_TEMPLATE.md` or `docs/pull_request_template.md`): use every `##` heading of it, with the same text and order, filled in the language of the template, without its HTML comments and with no section left empty. Follow what `AGENTS.md` or `CONTRIBUTING.md` require of a pull request.
- **Otherwise** use the headings `## Issue`, `## Root cause`, `## Evidence`, `## Open points`.

The body states `Refs #<number>` when there is a source issue (never `Closes` or `Fixes`), the commands with their real results, and that no human and no independent reviewer has reviewed the change. Do not add a "generated with" footer.

## 4. Open the draft pull request

Run this exactly as written. It creates a draft pull request, or updates the one that already exists for this branch, and records the outcome in `.bugfix/run/pr-result`, which the next step checks:

```bash
python3 -I - <<'PY'
import json, os, re, subprocess, urllib.request, urllib.error
def sh(*a): return subprocess.run(a, capture_output=True, text=True).stdout.strip()
RESULT = ".bugfix/run/pr-result"
if os.path.exists(RESULT): os.remove(RESULT)
def done(*words):
    line = " ".join(str(w) for w in words)
    open(RESULT, "w", encoding="utf-8").write(line + "\n")
    print("PR_RESULT:", line)
    raise SystemExit(0)
match = re.match(r"^(?:https?://(?:[^/@]*@)?github\.com/|ssh://git@github\.com/|git@github\.com:)([^/\s]+/[^/\s]+?)(?:\.git)?/?$", sh("git", "remote", "get-url", "origin"))
if not match: done("skipped: no GitHub origin, the fix stays on the local branch")
repo = match.group(1)
token = os.environ.get("GITHUB_TOKEN", "")
if not token: done("failed: no GITHUB_TOKEN in this stage")
head = sh("git", "branch", "--show-current")
# The sandbox holds the run branch and, as a second local branch, the branch the run
# started from: that one is the base. With several candidates take the one with the fewest
# commits missing from it; with none fall back to "main".
locals_ = [r for r in sh("git", "for-each-ref", "--format=%(refname:short)", "refs/heads").splitlines() if r and r != head and not r.startswith("fabro/run/")]
def ahead(b):
    n = sh("git", "rev-list", "--count", "%s..HEAD" % b)
    return int(n) if n.isdigit() else 10**9
base = min(locals_, key=lambda b: (ahead(b), b)) if locals_ else "main"
body = open(".bugfix/run/pr-body.md", encoding="utf-8").read()
subject = sh("git", "log", "--format=%s", "--invert-grep", "--grep=^fabro(", "-1") or head
def call(method, path, data=None):
    req = urllib.request.Request("https://api.github.com/repos/%s/%s" % (repo, path), data=None if data is None else json.dumps(data).encode(), method=method,
        headers={"Authorization": "Bearer " + token, "Accept": "application/vnd.github+json", "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req) as r: return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        raw = e.read() or b"{}"
        try: return e.code, json.loads(raw)
        except ValueError: return e.code, {"raw": raw.decode("utf-8", "replace")[:200]}
    except (OSError, ValueError) as e:
        return 0, {"error": str(e)[:200]}
code, out = call("POST", "pulls", {"title": subject[:72], "head": head, "base": base, "body": body, "draft": True})
if code == 201: done("created", out["html_url"], "base", base)
listed, found = call("GET", "pulls?head=%s:%s&state=open" % (repo.split("/")[0], head))
if listed == 200 and found:
    updated, _ = call("PATCH", "pulls/%d" % found[0]["number"], {"body": body})
    if updated == 200: done("updated", found[0]["html_url"])
    done("failed: update returned", updated, found[0]["html_url"])
done("failed:", code, json.dumps(out)[:400])
PY
```

Do not write `.bugfix/run/pr-result` yourself and do not try other ways of creating a pull request. Append the printed `PR_RESULT:` line to `.bugfix/run/report.md` and reply with the content of the report.
