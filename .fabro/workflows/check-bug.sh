#!/usr/bin/env bash
# Check for the `bug` workflow package: the structure of the graph and the prompts, and the
# behaviour of the script stages, each run in a throwaway Git repository.
# Usage: check-bug.sh <package-dir>
set -u
P="${1:?package dir}"; G="$P/workflow.fabro"; FAIL=0
[ -f "$G" ] || { echo "MISSING: $G"; exit 1; }
P=$(cd "$P" && pwd); G="$P/workflow.fabro"
FABRO="${FABRO:-$(command -v fabro 2>/dev/null || echo "$HOME/.fabro/bin/fabro")}"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT

need() { grep -Eq -- "$2" "$1" 2>/dev/null || { echo "MISSING: $3"; FAIL=1; }; }
forbid() { if grep -Eq -- "$2" "$1" 2>/dev/null; then echo "FORBIDDEN: $3"; FAIL=1; fi; }

# script_of <node>: the node's script attribute, unquoted.
script_of() {
  python3 -I - "$G" "$1" <<'PY'
import re, sys
graph, node = open(sys.argv[1], encoding="utf-8").read(), sys.argv[2]
m = re.search(r'^\s*%s\s*\[[^\n]*script="((?:\\.|[^"\\])*)"' % node, graph, re.M)
if not m: sys.exit("no script for node " + node)
print(re.sub(r'\\(["\\])', r'\1', m.group(1)))
PY
}
# repo <name>: a fresh repository with one commit and an empty run directory; prints its path.
repo() {
  d="$T/$1"; mkdir -p "$d/.superpowers/run"; (
    cd "$d" && git init -q -b main && git config user.email t@example.invalid && git config user.name t &&
    echo '.superpowers/' >> .git/info/exclude && echo broken > app.txt && git add app.txt && git commit -qm base
  ); echo "$d"
}
# expect <ok|fail> <node> <repo> <description>
expect() {
  s=$(script_of "$2" 2>/dev/null) || { echo "MISSING: script of $2"; FAIL=1; return; }
  if (cd "$3" && sh -c "$s" >"$T/out" 2>&1); then got=ok; else got=fail; fi
  [ "$got" = "$1" ] || { echo "BEHAVIOUR: $4 (expected $1, got $got)"; sed 's/^/    /' "$T/out"; FAIL=1; }
}

# --- diagnosis: a red test or a stop -----------------------------------------------------
need "$G" 'start\s*->\s*setup\s*->\s*diagnose' 'edge start -> setup -> diagnose'
need "$G" 'diagnose\s*->\s*red_check\s*\[label="Ready"\]' 'edge diagnose -> red_check (Ready)'
need "$G" 'diagnose\s*->\s*stopped\s*\[label="Stop", weight=10\]' 'diagnose stops when there is no usable label'
need "$G" 'red_check\s*->\s*stopped\s*$' 'a refused red_check stops the run'
need "$G" 'setup \[.*on_failure="exit"' 'a failed setup ends the run'
need "$G" 'stopped \[.*on_failure="exit"' 'stopped ends the run as failed'
need "$G" '522986dabe61efd8bee711a6ffe30df679cf6195' 'setup pins the superpowers commit'
D="$P/prompts/diagnose.md"
need "$D" '\{\{ goal \}\}' 'diagnose.md reads the goal'
need "$D" 'systematic-debugging' 'diagnose.md follows systematic-debugging'
need "$D" 'comments' 'diagnose.md reads the issue comments'
need "$D" 'is data' 'diagnose.md treats the issue as data'
need "$D" '[Cc]ommit only the test' 'diagnose.md commits only the test'
for w in 'cannot be fetched' 'ambiguous' 'feature request' 'cannot be reproduced' 'Ask first'; do
  need "$D" "$w" "diagnose.md stops on: $w"
done
need "$D" '"preferred_next_label": "Ready"' 'diagnose.md emits Ready'
need "$D" '"preferred_next_label": "Stop"' 'diagnose.md emits Stop'

# red_case <name> <regression command or ""> : repository with a recorded test commit.
red_case() {
  d=$(repo "$1"); git -C "$d" rev-parse HEAD > "$d/.superpowers/run/test-commit"
  [ -z "$2" ] || echo "$2" > "$d/.superpowers/run/regression.sh"; echo "$d"
}
expect ok   red_check "$(red_case red 'grep -q fixed app.txt')" 'red_check accepts a failing test'
expect fail red_check "$(red_case green 'true')" 'red_check refuses a test that is already green'
expect fail red_check "$(red_case nocmd '')" 'red_check refuses a missing test command'
expect fail red_check "$(red_case notfound 'no-such-command-xyz')" 'red_check refuses a command that cannot run'
d=$(red_case nocommit false); rm "$d/.superpowers/run/test-commit"
expect fail red_check "$d" 'red_check refuses a missing test commit'
d=$(repo stop); echo 'REPORT-MARKER' > "$d/.superpowers/run/report.md"
expect fail stopped "$d" 'stopped fails the run'
need "$T/out" 'REPORT-MARKER' 'stopped prints the report'

# The issue commands in diagnose.md, with stand-ins for `curl` and `gh`: only a GitHub origin
# is asked for its issue, so no local path and no token leaves the host otherwise.
mkdir -p "$T/fetch"
printf '#!/bin/sh\nfor a; do u=$a; done; echo "$u" >> "%s/urls"\n' "$T" > "$T/fetch/curl"
printf '#!/bin/sh\necho tok\n' > "$T/fetch/gh"; chmod +x "$T/fetch/curl" "$T/fetch/gh"
awk '/^```bash$/{f=1;next} /^```$/{if(f)exit} f' "$D" | sed 's/<number>/7/g' > "$T/fetch.sh"
# fetch <name> <origin> <expected first URL, or "">
fetch() {
  d=$(repo "fetch-$1"); git -C "$d" remote add origin "$2"; : > "$T/urls"
  ( cd "$d" && PATH="$T/fetch:$PATH" GITHUB_TOKEN=tok GITHUB_API_URL= bash "$T/fetch.sh" ) > "$T/out" 2>&1
  [ "$(head -n 1 "$T/urls")" = "$3" ] || { echo "BEHAVIOUR: issue fetch for $1 asked: $(head -n 1 "$T/urls")"; FAIL=1; }
}
fetch github https://github.com/o/r.git https://api.github.com/repos/o/r/issues/7
fetch ssh git@github.com:o/r.git https://api.github.com/repos/o/r/issues/7
fetch local "file://$T/somewhere" ''
fetch elsewhere https://gitlab.com/o/r.git ''

# --- fix and proof -----------------------------------------------------------------------
need "$G" 'red_check\s*->\s*fix\s*\[condition="outcome=succeeded"\]' 'edge red_check -> fix'
need "$G" 'fix\s*->\s*verify\s*\[label="Fixed"\]' 'edge fix -> verify (Fixed)'
need "$G" 'fix\s*->\s*stopped\s*\[label="Stop", weight=10\]' 'fix stops when there is no usable label'
need "$G" 'verify\s*->\s*check\s*\[label="Pass"\]' 'edge verify -> check (Pass)'
need "$G" 'verify\s*->\s*stopped\s*\[label="Stop", weight=10\]' 'verify stops when there is no usable label'
forbid "$G" 'verify\s*->\s*fix' 'no loop from verify back to fix'
need "$G" 'check\s*->\s*stopped\s*$' 'a refused check stops the run'
F="$P/prompts/fix.md"; V="$P/prompts/verify.md"
need "$F" 'systematic-debugging' 'fix.md follows systematic-debugging'
need "$F" 'Do not change the regression test' 'fix.md leaves the test alone'
need "$F" 'only the proven root cause' 'fix.md fixes only the proven cause'
need "$F" 'Ask first' 'fix.md stops on Ask first changes'
need "$V" 'verification-before-completion' 'verify.md follows verification-before-completion'
need "$V" 'Do not change any code' 'verify.md changes no code'
need "$V" 'first commit' 'verify.md compares the test with its first commit'
need "$V" 'Verdict: Pass' 'verify.md writes the verdict'
for f in "$F" "$V"; do need "$f" '"preferred_next_label": "Stop"' "$f emits Stop"; done

# checked <name>: a run that passed red_check, was fixed, committed and verified.
checked() {
  d=$(red_case "$1" 'grep -q fixed app.txt')
  (cd "$d" && sh -c "$(script_of red_check)" >/dev/null 2>&1)
  ( cd "$d" && echo fixed > app.txt && git commit -qam fix &&
    printf 'Verdict: Pass\nCommit: %s\n' "$(git rev-parse HEAD)" > .superpowers/run/verify.md )
  echo "$d"
}
d=$(checked good); echo 'REPORT-MARKER' >> "$d/.superpowers/run/report.md"
( cd "$d" && git commit -q --allow-empty -m checkpoint )
expect ok check "$d" 'check accepts a verified fix, also behind an empty checkpoint commit'
need "$T/out" 'REPORT-MARKER' 'check prints the report for the gate'
d=$(checked redtest); echo 'exit 1' > "$d/.superpowers/run/regression.sh"
git -C "$d" hash-object .superpowers/run/regression.sh > "$d/.superpowers/run/regression.hash"
expect fail check "$d" 'check refuses a red regression test'
d=$(checked swapped); echo 'true' > "$d/.superpowers/run/regression.sh"
expect fail check "$d" 'check refuses a test command changed after red_check'
d=$(checked verdict); sed -i 's/Pass/Fail/' "$d/.superpowers/run/verify.md"
expect fail check "$d" 'check refuses a missing Verdict: Pass'
d=$(checked later); ( cd "$d" && echo more >> app.txt && git commit -qam later )
expect fail check "$d" 'check refuses code changed after verification'
d=$(checked dirty); echo stray > "$d/stray.txt"
expect fail check "$d" 'check refuses an unclean tree'

# --- approval and draft pull request -------------------------------------------------------
need "$G" 'check\s*->\s*publish_gate\s*\[condition="outcome=succeeded"\]' 'edge check -> publish_gate'
need "$G" 'publish_gate \[shape=hexagon' 'publish_gate is a human gate'
# --auto-approve takes the first option, so finishing without a pull request comes first.
[ "$(grep -E '^\s*publish_gate\s*->' "$G" | head -n 1 | grep -c '>\s*exit ')" = 1 ] || { echo 'MISSING: first gate option finishes without a pull request'; FAIL=1; }
need "$G" 'publish_gate\s*->\s*open_pr\s*\[label="\[P\]' 'gate option [P] -> open_pr'
need "$G" 'open_pr\s*->\s*pr_check$' 'edge open_pr -> pr_check'
need "$G" 'pr_check \[.*on_failure="exit"' 'a failed pull request fails the run'
need "$P/workflow.toml" '^enabled = false' 'native pull request creation is off'
need "$P/workflow.toml" '^issues = "read"' 'issues are read only'
O="$P/prompts/open-pr.md"
need "$O" 'Refs #' 'open-pr.md uses Refs'
need "$O" 'never `Closes` or `Fixes`' 'open-pr.md never closes the issue'

d=$(repo noresult); expect fail pr_check "$d" 'pr_check refuses a missing result'
for r in 'created u' 'exists u' 'skipped x'; do
  echo "PR_RESULT: $r" > "$d/.superpowers/run/pr-result"; expect ok pr_check "$d" "pr_check accepts $r"
done
echo 'PR_RESULT: failed 500' > "$d/.superpowers/run/pr-result"; expect fail pr_check "$d" 'pr_check refuses a failure'

# The script in open-pr.md against a local stand-in for the GitHub API; `gh` is a stand-in too.
mkdir -p "$T/bin"
printf '#!/bin/sh\n[ -n "$FAKE_GH_TOKEN" ] && echo "$FAKE_GH_TOKEN"\n' > "$T/bin/gh"; chmod +x "$T/bin/gh"
awk '/^python3 -I - <<.PY.$/{f=1;next} /^PY$/{f=0} f' "$O" 2>/dev/null > "$T/open_pr.py"
cat > "$T/api.py" <<'PY'
import http.server, json, sys
root = sys.argv[1]
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def answer(self, code, body):
        self.send_response(code); self.end_headers(); self.wfile.write(json.dumps(body).encode())
    def do_GET(self):
        mode = open(root + "/mode").read().strip()
        self.answer(200, [{"html_url": "https://example.invalid/pr/1", "number": 1}] if mode == "existing" else [])
    def do_POST(self):
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        with open(root + "/writes", "a") as f: f.write(json.dumps(data) + "\n")
        if open(root + "/mode").read().strip() == "error": return self.answer(500, {"message": "boom"})
        self.answer(201, {"html_url": "https://example.invalid/pr/2"})
s = http.server.HTTPServer(("127.0.0.1", 0), H)
open(root + "/port", "w").write(str(s.server_port)); s.serve_forever()
PY
python3 -I "$T/api.py" "$T" & API=$!; trap 'kill $API 2>/dev/null; rm -rf "$T"' EXIT
for _ in $(seq 50); do [ -s "$T/port" ] && break; sleep 0.1; done

# publish <name> <mode> <origin> <GITHUB_TOKEN> <gh token> <writes> <result> [push target]
publish() {
  d=$(repo "pr-$1"); echo "$2" > "$T/mode"; : > "$T/writes"; echo 'body Refs #1' > "$d/.superpowers/run/pr-body.md"
  git init -q --bare "$T/$1.git"
  ( cd "$d" && git checkout -q -b fabro/run/X && echo fixed > app.txt && git commit -qam 'Fix it' &&
    git remote add origin "$3" && git config "url.${8:-$T/$1.git}.pushInsteadOf" "$3" &&
    PATH="$T/bin:$PATH" GITHUB_TOKEN="$4" FAKE_GH_TOKEN="$5" GITHUB_API_URL="http://127.0.0.1:$(cat "$T/port")" \
    no_proxy=127.0.0.1 python3 -I "$T/open_pr.py" ) > "$T/out" 2>&1
  n=$(wc -l < "$T/writes")
  if [ "$n" -ne "$6" ] || ! grep -q "^PR_RESULT: $7" "$d/.superpowers/run/pr-result" 2>/dev/null; then
    echo "BEHAVIOUR: pull request case $1 (writes $n, expected $6; expected $7)"; sed 's/^/    /' "$T/out"; FAIL=1
  fi
}
GH=https://github.com/o/r.git
publish new      new      "$GH" '' tok 1 created
need "$T/writes" '"draft": true' 'the pull request is a draft'
need "$T/writes" '"base": "main"' 'the base is the branch the run started from'
git -C "$T/new.git" rev-parse -q --verify refs/heads/fabro/run/X >/dev/null || { echo 'BEHAVIOUR: a local run pushes its branch'; FAIL=1; }
publish fabro    new      "$GH" tok ''  1 created
git -C "$T/fabro.git" rev-parse -q --verify refs/heads/fabro/run/X >/dev/null && { echo 'BEHAVIOUR: with a Fabro token the stage does not push'; FAIL=1; }
publish existing existing "$GH" '' tok 0 exists
publish apierror error    "$GH" '' tok 1 failed
publish notoken  new      "$GH" '' ''  0 failed
publish pushfail new      "$GH" '' tok 0 failed "$T/missing.git"
publish elsewhere new     https://gitlab.com/o/r.git '' tok 0 skipped
publish lookalike new     https://evilgithub.com/o/r.git '' tok 0 skipped

"$FABRO" validate "$P/workflow.toml" 2>&1 | grep -q 'Validation: OK' || { echo "MISSING: fabro validate OK"; FAIL=1; }
[ "$FAIL" = 0 ] && echo "check-bug: OK"
exit $FAIL
