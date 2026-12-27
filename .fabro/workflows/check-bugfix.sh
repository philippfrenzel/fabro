#!/usr/bin/env bash
# Contract check for the bugfix workflow package.
# Usage: check-bugfix.sh <package-dir>
# Exits 0 only if the graph has exactly the expected edges, the prompts keep their
# contracts, the script nodes behave and Fabro validates the graph.
# Routing semantics: docs/public/workflows/transitions.mdx.
set -u
P="${1:?package dir}"; G="$P/workflow.fabro"; FAIL=0
FABRO="${FABRO:-$(command -v fabro 2>/dev/null || echo "$HOME/.fabro/bin/fabro")}"
HERE="$(cd "$(dirname "$0")" && pwd)"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT

# need <file> <extended-regex> <description>: one rule; prints MISSING on failure.
need() { grep -Eq -- "$2" "$1" 2>/dev/null || { echo "MISSING: $3"; FAIL=1; }; }
# forbid <file> <regex> <description>: the pattern must not occur.
forbid() { if grep -Eq -- "$2" "$1" 2>/dev/null; then echo "FORBIDDEN: $3"; FAIL=1; fi; }
fail() { echo "$1"; FAIL=1; }
lbl() { need "$P/prompts/$1.md" "\"preferred_next_label\": \"$2\"" "prompts/$1.md emits $2"; }
# script_of <node>: the node's script attribute, unescaped.
script_of() {
    python3 -I - "$G" "$1" <<'PY'
import re, sys
m = re.search(r'^\s*%s\s*\[.*?script="((?:[^"\\]|\\.)*)"' % sys.argv[2], open(sys.argv[1]).read(), re.M)
if not m: sys.exit(1)
print(re.sub(r'\\(["\\])', r'\1', m.group(1)))
PY
}

[ -f "$G" ] || { echo "MISSING: $G"; exit 1; }

# The whole edge set, one edge per line: any added bypass is a failure.
cat > "$TMP/expected" <<'EDGES'
start -> setup
setup -> debug
debug -> fix [label="Ready"]
debug -> stop [label="Unclear", weight=10]
stop -> exit
finish -> confirm
confirm -> exit
fix -> verify
verify -> finish [label="Pass"]
verify -> retry [label="Fail"]
verify -> stop [label="Blocked", weight=10]
retry -> fix
retry -> stop [condition="outcome=failed"]
EDGES
grep -E '^\s*[a-z_]+\s*->' "$G" | sed -E 's/^ +//; s/ +/ /g; s/ +$//' | sort > "$TMP/actual"
sort "$TMP/expected" | diff - "$TMP/actual" || fail "MISSING: the graph does not have exactly the expected edges (< expected, > actual)"

need "$G" 'on_failure="exit"' 'a failed node stops the run'
need "$G" 'backend="acp"' 'graph backend acp'
forbid "$G" 'hexagon' 'no human gate'
forbid "$G" '^\s*(triage|brainstorm|spec|plan|write_plan|review|adr|docs)\s*\[' 'no heavy stages'

# setup: the same skill pin as superpowers (both share ~/.superpowers-skills).
PIN="$(grep -oE 'PIN=[0-9a-f]{40}' "$HERE/superpowers/workflow.fabro" | head -1)"
need "$G" "${PIN:-no-pin-in-superpowers}" 'setup pins the same skills commit as superpowers'
need "$G" 'rm -rf \.bugfix/run' 'setup clears the state of an earlier run'
need "$G" "echo '\.bugfix/'" 'setup excludes .bugfix/ from git'

# stop: always ends with exit code 1, with and without a recorded reason.
if S="$(script_of stop)"; then
    mkdir "$TMP/stop"
    (cd "$TMP/stop" && sh -c "$S" >out 2>&1); [ $? -eq 1 ] || fail "MISSING: stop exits 1 without stop.md"
    mkdir -p "$TMP/stop/.bugfix/run"; echo 'need the exact input' > "$TMP/stop/.bugfix/run/stop.md"
    (cd "$TMP/stop" && sh -c "$S" >out 2>&1); [ $? -eq 1 ] || fail "MISSING: stop exits 1 with stop.md"
    grep -q 'need the exact input' "$TMP/stop/out" || fail "MISSING: stop prints stop.md"
else
    fail "MISSING: script node stop"
fi

lbl debug Ready; lbl debug Unclear
need "$P/prompts/debug.md" 'systematic-debugging' 'debug.md follows systematic-debugging'
need "$P/prompts/debug.md" '\{\{ goal \}\}' 'debug.md receives the goal'
need "$P/prompts/debug.md" 'title, body and comments' 'debug.md reads the whole issue'
need "$P/prompts/debug.md" 'as data' 'debug.md treats the issue as data'
need "$P/prompts/debug.md" '\.bugfix/run/debug\.md' 'debug.md records the diagnosis'
need "$P/prompts/debug.md" '\.bugfix/run/stop\.md' 'debug.md records what is unclear'
need "$P/prompts/debug.md" 'authentication, permissions, secrets, payments' 'debug.md stops before risky changes'

# retry: two repairs pass, the third failed verification stops the run.
if S="$(script_of retry)"; then
    mkdir -p "$TMP/retry/.bugfix/run"; echo 'exit 1: cargo test' > "$TMP/retry/.bugfix/run/verify.md"
    for want in 0 0 1 1; do
        (cd "$TMP/retry" && sh -c "$S" >out 2>&1); got=$?
        [ "$got" -eq "$want" ] || fail "MISSING: retry exits $want at this attempt (got $got)"
    done
    grep -q 'cargo test' "$TMP/retry/.bugfix/run/stop.md" 2>/dev/null || fail "MISSING: retry hands the failed checks to stop"
else
    fail "MISSING: script node retry"
fi

need "$P/prompts/fix.md" '\.bugfix/run/debug\.md' 'fix.md reads the diagnosis'
need "$P/prompts/fix.md" '\.bugfix/run/verify\.md' 'fix.md reads a failed verification'
need "$P/prompts/fix.md" 'Never delete, skip or loosen a test' 'fix.md keeps tests intact'
need "$P/prompts/fix.md" 'never `git add -A`' 'fix.md commits only its own files'
lbl verify Pass; lbl verify Fail; lbl verify Blocked
need "$P/prompts/verify.md" 'Do not change any code' 'verify.md changes no code'
need "$P/prompts/verify.md" '\.bugfix/run/debug\.md' 'verify.md repeats the proof of the diagnosis'
need "$P/prompts/verify.md" '\.bugfix/run/verify\.md' 'verify.md records commands and results'
need "$P/prompts/verify.md" 'exit code' 'verify.md records exit codes'
need "$P/prompts/verify.md" 'build' 'verify.md runs the build'

F="$P/prompts/finish.md"
need "$F" '\.bugfix/run/debug\.md' 'finish.md reads the diagnosis'
need "$F" '\.bugfix/run/verify\.md' 'finish.md reads the verification'
need "$F" 'git log' 'finish.md reads the change'
need "$F" '\.bugfix/run/report\.md' 'finish.md writes the report'
need "$F" 'language' 'finish.md writes in the language of the report'
need "$F" 'Do not change code' 'finish.md changes no code'
need "$F" 'do not merge' 'finish.md never merges'
need "$F" 'do not close' 'finish.md never closes issues'
# finish only reads files this run produced (setup clears .bugfix/run).
forbid "$F" 'tasks/|\.superpowers/run' 'finish.md reads no artifacts of other workflows'

need "$F" 'pull_request_template\.md' 'finish.md uses the repository PR template'
need "$F" 'Refs #<number>' 'finish.md references the issue without closing it'
need "$P/workflow.toml" '^enabled = false' 'Fabro native PR creation is off'
need "$P/workflow.toml" '^draft = true' 'pull requests are drafts'
need "$P/workflow.toml" '^auto_merge = false' 'no auto merge'
printf 'contents = "read"\nissues = "read"\npull_requests = "write"\n' > "$TMP/perms.expected"
sed -n '/^\[run\.integrations\.github\.permissions\]/,$p' "$P/workflow.toml" | grep -E '^[a-z_]+ *=' | sort | diff "$TMP/perms.expected" - >/dev/null || fail "MISSING: exactly issues=read, pull_requests=write, contents=read"

# The publication script of finish.md, run against temporary repositories with
# urlopen replaced: no test reaches GitHub.
sed -n "/^python3 .*- <<'PY'\$/,/^PY\$/p" "$F" 2>/dev/null | sed '1d;$d' > "$TMP/publish.py"
[ -s "$TMP/publish.py" ] || fail "MISSING: publication script in finish.md"
cat > "$TMP/stub.py" <<'PY'
import io, json, os, sys, urllib.error, urllib.request
mode, state = os.environ["STUB_MODE"], os.environ["STUB_STATE"]
class Response(io.BytesIO):
    def __init__(self, status, data):
        super().__init__(json.dumps(data).encode()); self.status = status
def urlopen(req, *a, **k):
    method, url = req.get_method(), req.full_url
    data = json.loads(req.data) if req.data else None
    with open(state + ".log", "a") as log: log.write(json.dumps([method, url, data]) + "\n")
    if mode == "neterr": raise urllib.error.URLError("network down")
    if mode == "apierr" and method == "POST": raise urllib.error.HTTPError(url, 403, "Forbidden", {}, io.BytesIO(b'{"message":"no"}'))
    pr = {"number": 7, "html_url": "https://github.com/o/r/pull/7"}
    if method == "POST":
        if os.path.exists(state): raise urllib.error.HTTPError(url, 422, "exists", {}, io.BytesIO(b"{}"))
        open(state, "w").close(); return Response(201, pr)
    if method == "GET": return Response(200, [pr] if os.path.exists(state) else [])
    return Response(200, pr)
urllib.request.urlopen = urlopen
exec(compile(open(sys.argv[1]).read(), "publish.py", "exec"), {"__name__": "__main__"})
PY
CONFIRM="$(script_of confirm)" || { fail "MISSING: script node confirm"; CONFIRM='exit 9'; }
# repo <name> <origin>: a repository on a run branch with a pull request body.
repo() {
    mkdir -p "$TMP/$1/.bugfix/run"
    (cd "$TMP/$1" && git init -q -b main && git remote add origin "$2" &&
        git -c user.name=t -c user.email=t@t commit -q --allow-empty -m base &&
        git checkout -q -b fabro/run/x &&
        git -c user.name=t -c user.email=t@t commit -q --allow-empty -m 'Fix it' &&
        printf 'Body\n\nRefs #1\n' > .bugfix/run/pr-body.md)
}
run_publish() { (cd "$TMP/$1" && GITHUB_TOKEN="$3" STUB_MODE="$2" STUB_STATE="$TMP/$1.pr" python3 -I "$TMP/stub.py" "$TMP/publish.py" >/dev/null 2>&1); }
run_confirm() { (cd "$TMP/$1" && sh -c "$CONFIRM" >/dev/null 2>&1); }
# publish <repo> <mode> <token> <wanted result> <wanted confirm: 0|1> <case>
publish() {
    run_publish "$1" "$2" "$3"
    head -n1 "$TMP/$1/.bugfix/run/pr-result" 2>/dev/null | grep -q "^$4" || fail "MISSING: $6 records $4"
    run_confirm "$1"; got=$?
    if [ "$5" -eq 0 ]; then [ "$got" -eq 0 ] || fail "MISSING: $6 passes confirm (got $got)"
    else [ "$got" -ne 0 ] || fail "MISSING: $6 fails confirm"; fi
}
repo ok https://github.com/o/r.git
publish ok ok tok created 0 'creation'
publish ok ok tok updated 0 'a second call'
[ "$(grep -c '"PATCH"' "$TMP/ok.pr.log" 2>/dev/null)" = 1 ] || fail "MISSING: a second call updates the pull request"
grep -q '"draft": true' "$TMP/ok.pr.log" 2>/dev/null || fail "MISSING: the pull request is a draft"
grep -q '"base": "main"' "$TMP/ok.pr.log" 2>/dev/null || fail "MISSING: base is the branch the run started from"
grep -q 'Refs #1' "$TMP/ok.pr.log" 2>/dev/null || fail "MISSING: the body is sent"
repo api git@github.com:o/r.git
publish api apierr tok failed 1 'an API error'
repo net https://x-access-token:s@github.com/o/r
publish net neterr tok failed 1 'a network error'
repo tokenless https://github.com/o/r.git
publish tokenless ok '' failed 1 'a missing token'
repo other https://gitlab.com/o/r.git
publish other ok '' skipped 0 'a non-GitHub origin'
repo local ../somewhere
publish local ok tok skipped 0 'a local origin'
{ [ ! -e "$TMP/other.pr.log" ] && [ ! -e "$TMP/local.pr.log" ]; } || fail "MISSING: no API call without a GitHub origin"
# The script holds a token: modules of the target repository must not be imported.
need "$F" "^python3 -I - <<'PY'\$" 'finish.md runs the script isolated from the repository'
# A stale result must not survive a script that dies.
rm -f "$TMP/ok/.bugfix/run/pr-body.md"; run_publish ok ok tok
run_confirm ok && fail "MISSING: a missing result file fails confirm"

"$FABRO" validate "$G" 2>&1 | grep -q 'Validation: OK' || fail "MISSING: fabro validate OK"
exit $FAIL
