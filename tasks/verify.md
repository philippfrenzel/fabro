Commit: a51f345172ae86c9176da0d750595cf815c4ca03

# Verification: short bugfix workflow (#41)

Base: `main` (803841b). `git diff main HEAD -- '*.rs' '*Cargo.toml' Cargo.lock` is empty: the Rust sources are identical to the base.

## Commands and results

| Command | Result |
|---|---|
| `fabro validate .fabro/workflows/bugfix/workflow.fabro` | exit 0, `Validation: OK` (10 nodes, 13 edges); two `ignored` warnings (`run.integrations`, `run.pull_request`) |
| `bash .fabro/workflows/check-bugfix.sh .fabro/workflows/bugfix` | exit 0 |
| `bash .fabro/workflows/check-triage-routing.sh .fabro/workflows/agent-skills` | exit 0 |
| `git diff --check`, also over `main...HEAD` | exit 0 |
| `check-bugfix.sh` on copies without `verify -> stop` / with `enabled = true` | exit 1 both times, as it should |
| `INSTA_UPDATE=no cargo nextest run -p fabro-dot` | 15 passed |
| `cargo nextest run --workspace --no-fail-fast` (two partitions, `FABRO_CONFIG` and `FABRO_LOG_DESTINATION` unset) | 4582 run, 4579 passed, 2 failed, 1 timed out (see Blocked) |
| `cargo build --workspace` | exit 0 |
| `cargo +nightly-2026-04-14 fmt --check --all` | exit 1 (see Blocked) |
| `cargo +nightly-2026-04-14 clippy --keep-going --workspace --all-targets -- -D warnings` | exit 101 (see Blocked) |

Not run: live E2E tests (`--profile e2e`, need credentials) and the fabro-web checks (no web file changed).

Checks of the checks: the only existing test file changed is the `fabro-dot` snapshot, which gains just the `bugfix` entry. No test, lint rule or CI file was loosened. `superpowers` and `agent-skills` are unchanged.

## Runs of the change

**Real engine, scripted ACP agent** (own server, HOME, storage and socket; projects without a GitHub origin; `acp.command` replaced in the copy):

| Scenario | Result |
|---|---|
| success | all stages, `PR_RESULT: skipped`, SUCCEEDED |
| verification fails once | one repair, then finish and confirm, SUCCEEDED |
| verification always fails | two repairs, then `stop`; no `finish`; FAILED |
| unclear report; diagnosis without a label | `stop` before `fix`; FAILED |
| verification Blocked; verification without a label | `stop`; no `finish`; FAILED |
| no publication result recorded | `confirm` fails; FAILED |

**Real agents, actual prompts, no engine** (one fresh subagent per stage, started by hand in a temporary project):

| Scenario | Result |
|---|---|
| reproducible defect | debug: regression test red (149.9 != 135.0), only the test committed, `Ready`; fix: one line, test green; verify: `Pass`; finish: report with cause, change and commands, PR `skipped` |
| vague report, nothing reproducible to tie it to | `Unclear`, `stop.md` names what is needed, no code change, no commit |
| wrong fix | verify: `Fail`, no code change |

A first vague-report probe answered `Ready`. The probe was at fault: that project did contain a matching, provable defect. It was repeated with correct code.

## Acceptance criteria (SPEC.md)

1. Covered: validation, exact edge set in `check-bugfix.sh`, engine runs.
2. Partly observed: the prompt contract is tested, and the two issue endpoints (issue and comments) returned 200 for #41, without a token. No agent ran the diagnosis from an issue reference, nor with an unreachable issue.
3. Covered: red regression test and proven cause in the agent probe. The manual-proof alternative was not exercised.
4. Covered: agent probe (fix, verify, report).
5. Covered: engine routes and agent probes.
6. Covered with a test double (`check-bugfix.sh`: create, update, API error, network error, missing token, missing result, no GitHub origin) and by the local runs. No real PR was created, as the spec demands.

## Fixable

None.

## Blocked

- **Formatting, pre-existing**: `fmt --check` reports `fabro-server/src/serve.rs`, `fabro-server/src/workflow_catalog.rs`, `fabro-store/src/run_summary_store.rs`. Same three files on `main`.
- **Clippy, pre-existing**: 7 errors `consider bringing this path into scope with the use keyword` in `fabro-server` (`server/handler/workflows.rs:90,148,167,177,196,205`, `workflow_catalog.rs:181`). Same 7 on `main`. They stop the `fabro-server` library from compiling under clippy, so crates and targets depending on it were not linted.
- **Sandbox environment**: `fabro-petri::git_identity` `configured_identity_...` and `partial_identity_reaches_commands_agents_and_checkpoints` fail at `tests/git_identity.rs:176`, also on `main`. The worker's inherited `GIT_AUTHOR_*`/`GIT_COMMITTER_*` cause it: with them unset the tests pass.
- **Docker test, pre-existing on this host**: `fabro-petri::cleanup stale_outputs_are_hidden_inside_a_docker_container` hits the 20 s limit, also on `main`. Cause not investigated.
- **Real agent inside the engine not run**: an isolated server has no agent login (build stage: `Authentication required`), and credentials were not copied into it. Engine and prompts are proven separately, not together.
- **Issue reference with a real agent not run** (criterion 2, see above): needs one real run of `bugfix` against an issue, which would also open a real draft PR.
