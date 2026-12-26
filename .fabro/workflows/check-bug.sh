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

"$FABRO" validate "$P/workflow.toml" 2>&1 | grep -q 'Validation: OK' || { echo "MISSING: fabro validate OK"; FAIL=1; }
[ "$FAIL" = 0 ] && echo "check-bug: OK"
exit $FAIL
