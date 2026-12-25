#!/usr/bin/env bash
# Structural check for the agent-skills workflow package with triage routing.
# Usage: check-triage-routing.sh <package-dir>
# Exits 0 only if every node, edge label and prompt contract the design
# (2026-12-11-triage-routing-design.md) requires is present and Fabro validates the graph.
set -u
P="${1:?package dir}"; G="$P/workflow.fabro"; FAIL=0
FABRO="${FABRO:-$(command -v fabro 2>/dev/null || echo "$HOME/.fabro/bin/fabro")}"

# need <file> <extended-regex> <description>: one rule; prints MISSING on failure.
need() { grep -Eq -- "$2" "$1" 2>/dev/null || { echo "MISSING: $3"; FAIL=1; }; }
# forbid <file> <regex> <description>: the pattern must not occur.
forbid() { if grep -Eq -- "$2" "$1" 2>/dev/null; then echo "FORBIDDEN: $3"; FAIL=1; fi; }

for n in triage triage_gate route reproduce; do need "$G" "^\s*$n\s*\[" "node $n"; done
# This copy runs every stage on subscription CLI agents (ACP) instead of the
# original model_stylesheet; check that instead of the `.triage` style class.
need "$G" 'backend="acp"' 'graph backend acp'
need "$G" 'acp\.command="claude-agent-acp"' 'graph default agent claude-agent-acp'
for n in spec; do need "$G" "^\s*$n\s*\[acp\.command=\"codex-acp\"" "$n runs on codex-acp"; done
for n in review security_auditor test_engineer decision; do need "$G" "^\s*$n\s*\[acp\.command=\"agy acp\"" "$n runs on agy acp"; done
need "$G" 'setup\s*->\s*triage' 'edge setup -> triage'
need "$G" 'triage\s*->\s*triage_gate' 'edge triage -> triage_gate'
for k in A F B K; do need "$G" "triage_gate\s*->\s*route\s*\[label=\"\[$k\]" "gate option [$k] -> route"; done
need "$G" 'triage_gate\s*->\s*triage\s*\[freeform=true\]' 'gate free text -> triage'
need "$G" 'route\s*->\s*spec\s*\[label="Feature", weight=10\]' 'edge route -> spec (Feature)'
need "$G" 'route\s*->\s*reproduce\s*\[label="Bugfix"\]' 'edge route -> reproduce (Bugfix)'
need "$G" 'route\s*->\s*build\s*\[label="Small"\]' 'edge route -> build (Small)'
need "$G" 'reproduce\s*->\s*build\s*\[label="Ready"\]' 'edge reproduce -> build (Ready)'
need "$G" 'reproduce\s*->\s*triage_gate\s*\[label="Unclear", weight=10\]' 'edge reproduce -> triage_gate (Unclear)'
forbid "$G" 'reproduce\s*->\s*triage\s*\[' 'reproduce must not send the run back into the triage agent'
need "$P/prompts/triage.md" 'You are not the builder' 'triage.md forbids doing the work'
need "$P/prompts/route.md" 'Unclear from reproduce:' 'route.md never routes an unclear bug to bugfix again'
need "$G" 'build\s*->\s*verify\s*\[label="Done", weight=10\]' 'edge build -> verify (Done)'
need "$G" 'build\s*->\s*spec\s*\[label="Escalate"\]' 'edge build -> spec (Escalate)'
need "$G" 'review\s*->\s*adr\s*\[label="Approve small"\]' 'edge review -> adr (Approve small)'
forbid "$G" 'setup\s*->\s*spec' 'setup must no longer lead straight to spec'

# Rules added after the final review (ledger: Final: fixed I1-I5).
# Fabro's workspace cleanup hides an earlier run's handover files before the first
# node, so the workflow itself deletes nothing under tasks/.
forbid "$G" 'rm [^;"]*tasks/' 'setup must not delete anything under tasks/'
need "$P/prompts/docs.md" 'skip-worktree' 'docs.md leaves the files Fabro hid alone'
need "$G" 'review\s*->\s*adr\s*\[label="Approve", weight=10\]' 'review -> adr is the safe fallback'
need "$P/prompts/reproduce.md" 'Unclear from reproduce:' 'reproduce.md records why it is Unclear'
need "$P/prompts/triage.md" 'read it first' 'triage.md reads an existing record before re-classifying'
need "$P/prompts/review.md" 'the diff itself' 'review.md checks the diff for risk before Approve small'
need "$P/prompts/route.md" 'never translate' 'route.md pins the JSON label'
need "$P/prompts/build.md" 'never translate' 'build.md pins the JSON label'
need "$P/prompts/plan.md" 'Escalated by build:' 'plan.md replaces todo/plan after an escalation'

# Pull request stage (2026-12-11): description follows the target repo's template.
need "$G" 'ship_gate\s*->\s*open_pr\s*\[label="\[G\]' 'ship gate Go -> open_pr'
need "$G" 'open_pr\s*->\s*exit' 'edge open_pr -> exit'
forbid "$G" 'ship_gate\s*->\s*exit' 'ship gate must not skip the pull request stage'
need "$P/prompts/open-pr.md" 'pull_request_template\.md' 'open-pr.md uses the repository PR template'
need "$P/prompts/open-pr.md" 'Fabro-Workflow agent-skills, Lauf' 'open-pr.md writes the Fabro skill evidence line'
need "$P/workflow.toml" 'pull_requests = "write"' 'workflow.toml grants pull request write'
need "$P/workflow.toml" '^enabled = false' 'Fabro native PR creation is off (the stage creates the PR)'
need "$P/prompts/open-pr.md" 'rev-list' 'open-pr.md derives the base branch from the run history'
need "$P/workflow.toml" '^contents = "read"' 'workflow.toml grants contents read (needed to create a PR)'

# Verify/fix livelock (2026-12-13): runs failed with "fix exceeded its firing budget"
# because verify kept failing on points no code change can close and fix saw nothing to do.
need "$G" 'verify\s*->\s*verify_gate\s*\[label="Blocked"\]' 'edge verify -> verify_gate (Blocked)'
need "$G" 'fix\s*->\s*verify\s*\[label="Fixed", weight=10\]' 'edge fix -> verify (Fixed) is the safe fallback'
need "$G" 'fix\s*->\s*verify_gate\s*\[label="Nothing to fix"\]' 'edge fix -> verify_gate (Nothing to fix)'
for k in C V F X; do need "$G" "verify_gate\s*->\s*[a-z_]+\s*\[label=\"\[$k\]" "verify gate option [$k]"; done
need "$P/prompts/verify.md" 'tasks/verify\.md' 'verify.md writes tasks/verify.md'
need "$P/prompts/fix.md" 'tasks/verify\.md' 'fix.md reads tasks/verify.md'
lbl() { need "$P/prompts/$1.md" "\"preferred_next_label\": \"$2\"" "prompts/$1.md emits $2"; }
lbl verify Pass; lbl verify Fail; lbl verify Blocked
lbl fix Fixed; lbl fix 'Nothing to fix'

# ADR gate and documentation stage (2026-12-13): approved reviews pass the ADR check and
# the docs stage before shipping; docs carries the small-route shortcut on.
need "$G" 'adr\s*->\s*adr_gate\s*\[label="Needed", weight=10\]' 'edge adr -> adr_gate (Needed) is the safe fallback'
need "$G" 'adr\s*->\s*docs\s*\[label="Not needed"\]' 'edge adr -> docs (Not needed)'
for k in A N; do need "$G" "adr_gate\s*->\s*docs\s*\[label=\"\[$k\]" "ADR gate option [$k] -> docs"; done
need "$G" 'adr_gate\s*->\s*adr\s*\[freeform=true\]' 'ADR gate free text -> adr'
need "$G" 'docs\s*->\s*ship\s*\[label="Ship", weight=10\]' 'docs -> ship is the safe fallback'
need "$G" 'docs\s*->\s*ship_gate\s*\[label="Ship small"\]' 'edge docs -> ship_gate (Ship small)'
forbid "$G" 'review\s*->\s*(ship|ship_gate)\s*\[' 'review must not skip the ADR check and the docs stage'
lbl adr Needed; lbl adr 'Not needed'; lbl docs Ship; lbl docs 'Ship small'
need "$P/prompts/review.md" 'Verdict: <the label' 'review.md writes the verdict line docs reads'
need "$P/prompts/docs.md" 'Never remove: ADRs' 'docs.md never deletes ADRs'
need "$P/prompts/docs.md" "this run's own working files" 'docs.md keeps the run artifacts later stages read'

for f in triage route reproduce; do [ -f "$P/prompts/$f.md" ] || { echo "MISSING: prompts/$f.md"; FAIL=1; }; done
lbl route Feature; lbl route Bugfix; lbl route Small
lbl reproduce Ready; lbl reproduce Unclear
lbl build Done; lbl build Escalate
lbl review 'Approve small'; lbl review Approve; lbl review Fix
need "$P/prompts/review.md" 'Risk: none' 'review.md ties Approve small to Risk: none'
need "$P/prompts/build.md" 'do not perform it, leave the task unchecked' 'build.md keeps the hard stop'
for f in build fix review verify spec; do need "$P/prompts/$f.md" 'tasks/triage\.md' "prompts/$f.md reads tasks/triage.md"; done

"$FABRO" validate "$G" 2>&1 | grep -q 'Validation: OK' || { echo "MISSING: fabro validate OK"; FAIL=1; }
exit $FAIL
