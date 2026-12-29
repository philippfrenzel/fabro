#!/usr/bin/env bash
# Contract check for the epic workflow, for the input `base` of kiss, on which it relies, and
# for the handover of an epic from kiss.
# Usage: check-epic.sh   (run from anywhere; needs git, python3 and fabro)
# Plays an epic of five issues through the script inside the graph, with a local Git
# repository and stand-ins for `gh` and `fabro`. No network, no agents.
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
FABRO="${FABRO:-$(command -v fabro 2>/dev/null || echo "$HOME/.fabro/bin/fabro")}"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
fail() { echo "FAILED: $1"; exit 1; }
has() { grep -qF -- "$2" "$1" || { cat "$1"; fail "$3"; }; }

grep -q '^base = ""' "$HERE/kiss/workflow.toml" || fail "kiss has the input base"
grep -q 'inputs.base' "$HERE/kiss/prompts/ship.md" || fail "kiss ships to the input base"
"$FABRO" validate "$HERE/epic/workflow.toml" >/dev/null 2>&1 || fail "epic validates"
"$FABRO" validate "$HERE/kiss/workflow.toml" >/dev/null 2>&1 || fail "kiss validates"

mkdir -p "$T/bin" "$T/me" "$T/src/.epic"
sed -n "/<<'PY'\$/,/^PY\$/p" "$HERE/epic/workflow.fabro" | sed '1d;$d' > "$T/src/.epic/epic.py"
if grep -n '["\\]' "$T/src/.epic/epic.py"; then fail "the script has no double quotes and no backslashes"; fi

export GIT_CONFIG_GLOBAL="$T/gitconfig" STATE="$T/gh.json" ORIGIN="$T/me/demo.git" PATH="$T/bin:$PATH"
git config --global user.name t; git config --global user.email t@example.com
git init -q --bare -b main "$ORIGIN"
cd "$T/src"; git init -q -b main; git remote add origin "$ORIGIN"; echo .epic/ > .git/info/exclude
echo hi > README; git add README; git commit -qm init; git push -q origin main

# Issue 1 is closed, 2 is free, 3 waits for 2 and fails, 4 waits for 3, 5 is free.
python3 - <<'PY'
import json, os
def issue(n, state='open', body=''):
    return dict(number=n, title='Issue %d "quoted"' % n, state=state, body=body, html_url='https://github.com/me/demo/issues/%d' % n)
json.dump({'issues': {100: issue(100), 1: issue(1, 'closed'), 2: issue(2), 3: issue(3, body='**Blocked by** #2, #99'),
                      4: issue(4, body='Blocked by #3'), 5: issue(5)}, 'pulls': []}, open(os.environ['STATE'], 'w'))
PY
cat > "$T/bin/gh" <<'PY'
#!/usr/bin/env python3
import json, os, re, sys
from urllib.parse import parse_qs, urlparse
a, path = sys.argv, urlparse(sys.argv[2])
q = {k: v[0] for k, v in parse_qs(path.query).items()}
d = json.load(open(os.environ['STATE']))
def out(x):
    json.dump(d, open(os.environ['STATE'], 'w')); print(json.dumps(x)); sys.exit()
p = path.path[len('repos/me/demo'):]
if p == '': out({'default_branch': 'main'})
if p == '/issues/100/sub_issues': out([d['issues'][n] for n in '12345'])
if re.fullmatch('/issues/[0-9]+', p): out(d['issues'][p[8:]])
if p == '/pulls' and '--input' in a:
    n = json.load(open(a[a.index('--input') + 1]))
    out(dict(n, html_url='https://github.com/me/demo/pull/1'))
if p == '/pulls':
    out([x for x in d['pulls'] if q.get('head') in (None, 'me:' + x['head']['ref'])
         and q.get('base') in (None, x['base']['ref']) and q['state'] in ('all', x['state'])])
sys.exit('gh: Not Found')
PY
# Delivers an issue at once: 3 stays an open pull request unless $T/fixed exists.
cat > "$T/bin/fake-fabro" <<'PY'
#!/usr/bin/env python3
import json, os, re, subprocess, sys
a = sys.argv[1:]
if a[0] == 'wait': print(json.dumps({'status': 'succeeded'})); sys.exit()
goal = open(a[a.index('--goal-file') + 1]).read()
base = [x for x in a if x.startswith('base=')][0][5:]
n, target = int(re.search('issue #([0-9]+)', goal)[1]), a[a.index('--target-from') + 1]
run = '01ARZ3NDEKTSV4RRFFQ69G5F%02d' % n
git = lambda *c: subprocess.run(('git', '-C', target) + c, check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
state = os.environ['STATE']; d = json.load(open(state)); ok = n != 3 or os.path.exists(os.path.dirname(state) + '/fixed')
if ok:
    open('%s/f%d' % (target, n), 'w').close(); git('checkout', '-q', '--detach'); git('add', '.'); git('commit', '-qm', 'work %d' % n)
    work = git('rev-parse', 'HEAD'); git('checkout', '-q', base); git('merge', '-q', '--no-ff', '-m', 'Merge #%d' % n, work); git('push', '-q', 'origin', base)
d['pulls'].insert(0, {'html_url': 'https://github.com/me/demo/pull/%d' % (200 + n), 'state': 'closed' if ok else 'open', 'number': 200 + n,
                      'merged_at': 'now' if ok else None, 'merge_commit_sha': git('rev-parse', 'HEAD'), 'body': 'Refs #%d' % n,
                      'head': {'ref': 'fabro/run/' + run}, 'base': {'ref': base}})
json.dump(d, open(state, 'w')); print(run)
PY
chmod +x "$T/bin/"*

epic() { python3 -I .epic/epic.py "$@" > "$T/out" 2>&1 || { cat "$T/out"; fail "epic.py $1"; }; }
step() { epic next; has "$T/out" "\"preferred_next_label\": \"Run\"" "an issue can run"; has "$T/out" "Next: #$1 " "issue $1 is next"; epic run fake-fabro kiss; has "$T/out" "#$1: $2" "issue $1 is $2"; }

epic setup "Epic #100"
has "$T/out" '#3 Issue 3 "quoted": todo (after #2)' "blockers come from the issue text, foreign ones are ignored"
step 2 merged; step 3 failed; step 5 merged
epic next; has "$T/out" '"preferred_next_label": "Ask"' "asks only when nothing else can run"
# A new run for the same epic knows what is merged; then the human skips the rest.
rm -rf .epic/target .epic/plan.json; epic setup "https://github.com/me/demo/issues/100"
has "$T/out" '#5 Issue 5 "quoted": merged' "a new run continues where the last one stopped"
cp .epic/plan.json "$T/plan.json"
step 3 failed; epic skip; epic next; has "$T/out" '"preferred_next_label": "Done"' "skipping leads to the final check"
epic open-pr; has .epic/pr.json 'Closes #2' "the last pull request closes delivered issues"
has .epic/pr.json 'Refs #3' "and only names skipped ones"; has .epic/pr.json 'Refs #100' "an incomplete epic stays open"
# Or the human retries.
cp "$T/plan.json" .epic/plan.json; touch "$T/fixed"; step 3 merged
# A conflict with the default branch goes to the resolve stage.
git pull -q origin main; echo main > f2; git add f2; git commit -qm parallel; git push -q origin main
git -C .epic/target pull -q origin epic/100; echo epic > .epic/target/f2; git -C .epic/target commit -qam epic
epic next; has "$T/out" '"preferred_next_label": "Conflict"' "a conflict with main is reported"
[ "$(git -C "$ORIGIN" rev-list --count main)" = 2 ] || fail "nothing but the parallel commit reached main"

# kiss hands an issue with open sub-issues over, and nothing else.
mkdir -p .kiss "$T/kiss"; sed -n "/<<'PY'\$/,/^PY\$/p" "$HERE/kiss/workflow.fabro" | sed '1d;$d' > .kiss/epic.py
if grep -n '["\\]' .kiss/epic.py; then fail "the script in kiss has no double quotes and no backslashes"; fi
git remote set-url origin https://github.com/me/demo.git
cat > "$T/kiss/gh" <<'PY'
#!/usr/bin/env python3
import json, os, sys
p, t = sys.argv[2], os.environ['T']
if '/comments' in p: open(t + '/comment', 'w').write(sys.argv[-1]); sys.exit()
if '/issues/100/sub' in p: print(json.dumps([{'state': 'open'}, {'state': 'closed'}])); sys.exit()
if '/issues/2/sub' in p: print(json.dumps([{'state': 'closed'}])); sys.exit()
if '/issues/100' in p: print(json.dumps({'html_url': 'https://github.com/me/demo/issues/100', 'title': 'Big'})); sys.exit()
sys.exit('gh: Not Found (HTTP 404)' if '/issues/9/' in p else 'gh: Bad gateway (HTTP 502)')
PY
cat > "$T/kiss/fabro" <<'PY'
#!/usr/bin/env python3
import json, os, sys
t = os.environ['T']
if sys.argv[1] == 'ps': print(open(t + '/ps').read())
if sys.argv[1] == 'system': print(json.dumps({'server_url': 'https://fabro.test/'}))
if sys.argv[1] == 'run': open(t + '/started', 'a').write(' '.join(sys.argv[1:]) + chr(10)); print('01ARZ3NDEKTSV4RRFFQ69G5FAV')
PY
chmod +x "$T/kiss/"*; echo '[]' > "$T/ps"; export T
kiss() { BASE="$2" EPIC=the-epic PATH="$T/kiss:$PATH" python3 -I .kiss/epic.py "$1" > "$T/out" 2>&1; }
goes() { kiss "$1" "$2" || { cat "$T/out"; fail "$4"; }; has "$T/out" "\"preferred_next_label\": \"$3\"" "$4"; }
goes "Tidy up" "" Issue "a goal without an issue is one change"
goes "Implement #2, part of epic #100" "" Issue "the first issue counts, and closed sub-issues do not"
goes "Fix #9" "" Issue "an unknown number is one change"
goes "Epic #100" epic/7 Issue "a package of an epic is never handed over"
if kiss "Fix #8" ""; then fail "a failed lookup must not count as one change"; fi
[ ! -e "$T/started" ] || fail "none of these starts an epic run"
goes "Implement https://github.com/me/demo/issues/100 (Big)" "" Epic "an epic is handed over"
has "$T/started" "run the-epic --detach --environment local --target-from . --goal Epic #100" "the epic run is started"
has "$T/comment" "https://fabro.test/runs/01ARZ3NDEKTSV4RRFFQ69G5FAV" "the issue names the epic run"
echo '[{"run_id": "R1", "goal": "Epic #100", "labels": {"github.issue.url": "https://github.com/me/other/issues/100"}},
       {"run_id": "R2", "goal": "Epic #100", "labels": {"github.issue.url": "https://github.com/me/demo/issues/100"}}]' > "$T/ps"
goes "Epic #100" "" Epic "an active epic run is recognised"; has "$T/out" "by run R2" "in the same repository"
echo '[{"run_id": "R3", "goal": "Epic #100", "labels": {}}]' > "$T/ps"
goes "Epic #100" "" Epic "an epic run started by hand is recognised"; has "$T/comment" "/runs/R3" "and named on the issue"
[ "$(wc -l < "$T/started")" = 1 ] || fail "no second epic run is started"
echo "epic: all checks passed"
