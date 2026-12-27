Verdict: Approve
Commit: 9b81add35e41d2f914abde6bf6b56a9f5fced019

# Code Review: Short Bugfix Workflow (#41)

Reviewed `main..HEAD` (`803841b..9b81add`, clean working tree at `9b81add`) against `SPEC.md`, `tasks/plan.md`, `tasks/todo.md`, and `tasks/triage.md` (`Route: feature`, `Risk: none`, review focus: **correctness, readability**).

## Summary

The new `.fabro/workflows/bugfix/` package cleanly implements the short bugfix lane (`setup -> debug -> fix -> verify -> finish -> confirm -> exit`, with bounded retries and fail-closed `stop` paths) without modifying `superpowers`, `agent-skills`, or the Rust engine. The build commits (`a8e4382`, `50298f9`, `d4fb8f0`, `41893eb`, `f4a0388`) followed the triage build skills (`incremental-implementation`, `test-driven-development`, `source-driven-development`): each task grew the graph, prompts, `check-bugfix.sh`, and the `fabro-dot` snapshot together.

## Verification Run

Executed on clean `HEAD` (`9b81add`):
- `fabro validate bugfix` and `fabro validate .fabro/workflows/bugfix/workflow.fabro`: exit 0 (`Workflow: Bugfix (10 nodes, 13 edges)`, `Validation: OK`).
- `bash .fabro/workflows/check-bugfix.sh .fabro/workflows/bugfix`: exit 0.
- `bash .fabro/workflows/check-triage-routing.sh .fabro/workflows/agent-skills`: exit 0.
- `INSTA_UPDATE=no cargo nextest run -p fabro-dot`: 15 passed.
- `git diff --check main...HEAD`: exit 0.
- Mutation probes on `/tmp` copies of `.fabro/workflows/bugfix`: inverting `confirm`'s file check, changing `retry`'s `-ge 2` cap to `-ge 3`, and removing `weight=10` on `verify -> stop` were all caught by `check-bugfix.sh`. Two lower-risk mutations survived and are recorded under Optional below.

## Five-Axis Assessment

- **Correctness (focus):** Graph edges, `on_failure="exit"` (`.fabro/workflows/bugfix/workflow.fabro:11`), `weight=10` safe fallbacks on `debug -> stop` and `verify -> stop` (`.fabro/workflows/bugfix/workflow.fabro:41,46`), deterministic two-repair cap via `retry` (`.fabro/workflows/bugfix/workflow.fabro:28,47-48`), and exit-code-enforced publication check via `confirm` (`.fabro/workflows/bugfix/workflow.fabro:32`) satisfy all six acceptance criteria in `SPEC.md`. No existing tests were deleted, skipped, or loosened; the only existing test file updated is `lib/components/fabro-dot/src/snapshots/fabro_dot__tests__checked_in_workflows_keep_their_shape_and_references.snap`.
- **Readability (focus):** `workflow.fabro` (58 lines) and the four prompts (15–85 lines) are concise, direct, and free of references to skipped stages or `.superpowers/run/`. `check-bugfix.sh` (194 lines) mirrors `check-triage-routing.sh` with clear helpers and messages.
- **Architecture:** Follows `.fabro/workflows/` conventions, shares `~/.superpowers-skills` at the exact same pinned commit as `superpowers` (enforced by `check-bugfix.sh:56-57`), isolates run state in `.bugfix/run/` via `git rev-parse --git-path info/exclude`, and separates LLM work from deterministic script gates (`setup`, `retry`, `confirm`, `stop`).
- **Security:** Issue content is explicitly treated as untrusted data (`.fabro/workflows/bugfix/prompts/debug.md:19`); GitHub permissions in `.fabro/workflows/bugfix/workflow.toml:18-20` are least-privilege (`issues = "read"`, `pull_requests = "write"`, `contents = "read"`); the publication script runs under `python3 -I` (`.fabro/workflows/bugfix/prompts/finish.md:40`, enforced at `.fabro/workflows/check-bugfix.sh:183`) to prevent target-repo module hijacking while `GITHUB_TOKEN` is in the environment; `setup` guards `HOME` before `rm -rf "$D"` (`.fabro/workflows/bugfix/workflow.fabro:21`); risky domains stop before modification (`.fabro/workflows/bugfix/prompts/debug.md:30`, `.fabro/workflows/bugfix/prompts/fix.md:11`).
- **Performance:** Bounded at 2 repairs (`max_node_visits=10`), shallow pinned skill clone skipped when already at `PIN`, single-page `per_page=100` issue comments fetch.

## Findings

### Critical

None.

### Required

None.

### Optional

1. **Optional:** `.fabro/workflows/check-bugfix.sh:130-185` — `check-bugfix.sh` does not cover a failing `PATCH` during PR update or a non-`main` base branch.
   - **Evidence:** Mutation testing on `/tmp` copies showed that removing `if updated == 200:` in `.fabro/workflows/bugfix/prompts/finish.md:79` and hardcoding `base = "main"` in `.fabro/workflows/bugfix/prompts/finish.md:59` both stayed green because `stub.py` (`.fabro/workflows/check-bugfix.sh:143`) always returns HTTP 200 for `PATCH` and `repo()` (`.fabro/workflows/check-bugfix.sh:151`) only creates `main`.
   - **Recommendation:** Add a `patcherr` mode in `stub.py` that returns 500 on `PATCH` and asserts `failed` + failing `confirm`, plus a repo fixture branched from a non-`main` branch (e.g. `release`) asserting `"base": "release"`.

2. **Optional:** `.fabro/workflows/bugfix/prompts/debug.md:15-16` — Unconditional `Authorization: Bearer $GITHUB_TOKEN` header fails with 401 when `GITHUB_TOKEN` is unset.
   - **Evidence:** When `GITHUB_TOKEN` is empty, `curl` still sends `Authorization: Bearer `, which GitHub rejects even for public repositories (matches `superpowers/prompts/brainstorm.md:19-20`; GitHub-backed server runs provide `GITHUB_TOKEN` via `workflow.toml`, and `debug.md:19` handles fetch failures safely).
   - **Recommendation:** Pass the header only when set, e.g. `AUTH=(); [ -n "${GITHUB_TOKEN:-}" ] && AUTH=(-H "Authorization: Bearer $GITHUB_TOKEN"); curl -sf "${AUTH[@]}" ...`.

3. **Optional:** `.fabro/workflows/bugfix/workflow.fabro:32` — `confirm` matches `^(created|updated|skipped)` against any line in `.bugfix/run/pr-result` without a trailing delimiter.
   - **Evidence:** `grep -qE '^(created|updated|skipped)' "$f"` checks every line rather than only line 1 (unlike `.fabro/workflows/check-bugfix.sh:164` which uses `head -n1`). If an `OSError` message in `finish.md:45,74` ever contained a newline followed by a line starting with one of those words, `confirm` would falsely succeed.
   - **Recommendation:** Check only the first line with a boundary (`head -n1 "$f" | grep -qE '^(created|updated|skipped)([ :]|$)'`) and collapse whitespace/newlines in `done()` in `.fabro/workflows/bugfix/prompts/finish.md:45`.

### Nits

1. **Nit:** `.fabro/workflows/bugfix/prompts/finish.md:67` — `urllib.request.urlopen(req)` has no `timeout` parameter; passing `timeout=30` avoids hanging until the stage timeout if a socket stalls.
2. **Nit:** `.fabro/workflows/bugfix/prompts/debug.md:14` — `sed` strips `.git$` but not a trailing `/` from `origin`, unlike `.fabro/workflows/bugfix/prompts/finish.md:48` (`(?:\.git)?/?$`). Adding `; s#/$##` aligns both.
3. **Nit:** `.fabro/workflows/bugfix/prompts/fix.md:11` — If `fix` (rather than `debug`) discovers an unapproved change in a risky domain, `fix` has no direct edge to `stop` and must rely on `verify` returning `Blocked` or exhausting the two repair cycles before `stop`. Fail-safe, so fine as-is for V1.

### FYI (for upcoming stages)

- `SPEC-cleanup-38.md` (moved from `main:SPEC.md` during this run's `spec` stage) and `SPEC.md` are tracked in this branch; the upcoming `docs` stage should verify whether `SPEC-cleanup-38.md` is obsolete or should remain.

## Acknowledged Open Points (Accepted at `verify_gate`)

Accepted by the human via `[C] Continue` in `tasks/verify.md`:
- Pre-existing `cargo fmt --check` drift in 3 Rust files (`fabro-server/src/serve.rs`, `fabro-server/src/workflow_catalog.rs`, `fabro-store/src/run_summary_store.rs`) and 7 pre-existing `clippy` errors in `fabro-server` (untouched by this run).
- Sandbox-inherited `GIT_AUTHOR_*`/`GIT_COMMITTER_*` causing `fabro-petri::git_identity` failures, and pre-existing 20s timeout in `fabro-petri::cleanup stale_outputs_are_hidden_inside_a_docker_container` (all reproduce on `main`).
- Real agent inside the isolated Fabro engine was not run end-to-end (no agent subscription login in isolated server); engine routing and prompt behavior were verified separately.
- End-to-end issue reference fetch with a real agent (criterion 2) was not run (would require a live run against an issue and opening a real draft PR).
