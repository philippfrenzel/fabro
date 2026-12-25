Commit: 769421372bfca5014267c31300e3c2d2cf4a0587

# Verify: mandatory cleanup (#38)

Verdict: **Fail**. The feature behaves as specified in real runs, but 11 existing `fabro-cli` tests fail because of it, and two planned tests are missing.

Environment: `~/.cargo/bin` and `~/.bun/bin` on `PATH`; `FABRO_CONFIG`, `FABRO_LOG_DESTINATION`, `GITHUB_APP_PRIVATE_KEY`, `GIT_AUTHOR_*`, `GIT_COMMITTER_*`, `GIT_EDITOR` unset for the checks (inherited from the worker).

## Commands

| Command | Result |
|---|---|
| `cargo build --locked --workspace` | pass |
| `cargo nextest run --locked --workspace --profile ci --no-fail-fast -E 'package(fabro-cli) \| package(fabro-petri)'` | **1298 passed, 11 failed**, 50 skipped (all 11 in `fabro-cli::it`) |
| same, `-E 'not (package(fabro-cli) \| package(fabro-petri))'` | 3262 passed, 11 skipped |
| `FABRO_REQUIRE_SANDBOX_BACKENDS=1 cargo nextest run --locked --profile ci --run-ignored only -p fabro-cli --test it -E 'test(/::docker_/)'` | 9 passed; `docker_agent_linear`, `docker_full_stack`, `docker_human_gate` ended in about 0.02s, so they probably skipped themselves for lack of LLM keys |
| `cargo +nightly-2026-04-14 fmt --check --all` | fail, 3 files this run did not touch (Blocked) |
| `cargo +nightly-2026-04-14 clippy --locked --workspace --all-targets -- -D warnings` | fail, 7 errors in `fabro-server` files this run did not touch (Blocked) |
| same plus `-A clippy::absolute_paths` | pass, whole workspace |
| clippy with `-W clippy::absolute_paths` | no hit in a file this run changed |
| `RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps` | fail, one link this run did not write (Blocked) |
| same plus `-A rustdoc::private-intra-doc-links` | pass |
| `cargo --locked dev docs check` | pass |
| `FABRO=$PWD/target/debug/fabro bash .fabro/workflows/check-triage-routing.sh .fabro/workflows/agent-skills` | pass |
| `apps/fabro-web`: `bun run test`, `bun run typecheck` | 921 passed; pass |
| typecheck of `fabro-api-client`; `build:ui` and typecheck of `fabro-web-v2` | pass |
| TypeScript client regenerated in a copy (generator 7.20.0 Docker image, no Java on the host) and diffed | identical to the committed client |

Not run: live LLM and Daytona tests (no credentials), PostgreSQL, macOS and musl CI jobs, browser tests and `fabro-web-v2` lint/adoption checks (no UI source changed).

## Running the change

Own server from `target/debug/fabro`, runs through `fabro run`:

- Local folder: A writes `tasks/plan.md`. With that plan committed, B logs `Cleanup: cleared (removed 1, ...)` before its first work node, does not see the plan and writes its own. No deletion in the run's branch. `fabro artifact cp` still returns A's version.
- B is also released when A **failed** after writing the plan.
- Plan edited by hand: blocked, `content_changed`. Untracked file: blocked, `uncommitted_changes`. The first node did not run. After clearing the cause, a new run succeeds.
- `fabro retry` gets a new ID, is checked again and succeeds.
- Docker, folder without Git: `Cleanup` precedes the first work node.
- A file named like a GitHub token shows as `REDACTED.txt`; the token was in no file of the server's storage, log or CLI home.
- `fabro resume` of a blocked run answers `no checkpoint to resume from`, before and after clearing. No release is given; a new run is the way on, as documented.

## Acceptance criteria (SPEC.md)

| Criterion | Evidence |
|---|---|
| Cleanup before the first node, host and sandbox, empty target | `a_custom_graph_shows_the_decision_before_its_first_node`, `a_known_path_without_provenance_blocks_the_run`, folder tests, real runs |
| B does not see A's files, A's stay retrievable, abandoned run | `stale_outputs_of_a_finished_run_are_hidden_without_a_deletion`, `a_later_run_hides_a_finished_plan_and_blocks_on_a_changed_one`, real runs. **Gap:** no test for a failed or dead producer |
| Lasting files byte-identical, no extra commits or pushes | `KEPT` comparison and commit/push assertions in the tests above |
| Unclear, changed, dirty, symlink, storage errors block; retry works | `cleanup::tests::*`, `stale_files_*`, `no_node_starts_when_the_decision_cannot_be_stored`, real runs |
| Idempotent, resume, retry, fork, shared workspace | `a_repeated_check_finds_what_an_unrecorded_one_hid`, resume/fork/shared/child tests; API retry only observed by hand |
| Records with categories and reasons, no secrets | `neither_contents_nor_secret_names_reach_the_record_or_the_message`, real run |

## Check of the checks

No existing test was deleted, skipped or loosened; `tests/hooks.rs` only gained new struct fields. In `check-triage-routing.sh` two rules were narrowed (`plan` on codex-acp, `code_reviewer`), as `tasks/plan.md` announced, because earlier commits had made them obsolete. No flaky test seen; nothing was rerun.

## Fixable

1. **Fixture leaves a dirty repository, 6 tests fail.** `init_remote_fixture` (`lib/apps/fabro-cli/tests/it/cmd/support.rs:227`) commits through `index.write_tree()` but never calls `index.write()`, so Git reports every file as deleted and untracked, and the run blocks with `uncommitted_changes`. Reproduced by hand by deleting `.git/index`. Fix the fixture, not the rule. Tests: `cmd::attach::attach_base_header_preserves_the_saved_source_branch`, `cmd::diff::{diff_completed_run_with_changes_prints_patch, diff_completed_run_without_changes_reports_no_patch, diff_json_carries_the_resolved_patch, diff_missing_node_diff_reports_helpful_error, diff_node_outputs_specific_patch}`.
2. **5 snapshots lack the new output.** The new `workspace.cleanup` record or `Cleanup:` line, sequence numbers shifted by one: `cmd::attach::attach_json_errors_without_prompting_for_human_input`, `cmd::dump::dump_exports_completed_run_snapshot`, `cmd::events::events_pretty_formats_small_run`, `scenario::petri::a_finished_petri_run_reads_back_through_the_cli`. The new `"temporary": []` setting: `cmd::inspect::inspect_resolves_selector_via_server_endpoint`. Each test stopped at its first mismatch, so later snapshots in them may differ too. Review with `cargo insta pending-snapshots` before accepting.
   Reproduce 1 and 2: `cargo nextest run -p fabro-cli --profile ci --no-fail-fast -E 'test(/cmd::(attach|diff|dump|events|inspect)::/) | test(a_finished_petri_run_reads_back_through_the_cli)'`
3. **Missing test: failed and dead producer runs.** The spec asks for a provably abandoned run and task 6 claims `failed` and `dead` are covered. `tests/cleanup.rs` only sets an `ended` boolean, and the server scenario only has a succeeded producer; nothing tests `StoreProvenance` (`lib/components/fabro-petri/src/cleanup/provenance.rs:177`) for these statuses.
4. **Missing test: A then B in Docker (task 12).** Docker works on this host, but `tests/cleanup.rs` always uses `SandboxProviderKind::LOCAL`, also when `sandboxed` is true. Hiding a stale file inside a container is unverified. `fabro run` refuses a Git folder without a GitHub origin on Docker, so this needs an adapter test like `a_docker_run_commits_inside_the_container_and_publishes_every_checkpoint` in `tests/hooks.rs`.
5. **Minor: a blocked run prints `Error: ?` for the `start` stage.** Seen on every blocked folder run in `fabro run`; `fabro events --pretty` shows `start  ?`. The real reason follows under `Failure:`. Look at the `unwrap_or("?")` in `lib/apps/fabro-cli/src/commands/run/run_progress/petri.rs:162`. Whether other cancelled stages print the same was not checked.

## Blocked

- **Format, pre-existing:** `lib/apps/fabro-server/src/serve.rs`, `lib/apps/fabro-server/src/workflow_catalog.rs`, `lib/components/fabro-store/src/run_summary_store.rs`. No diff against `main`.
- **Clippy, pre-existing:** `absolute_paths` in `lib/apps/fabro-server/src/server/handler/workflows.rs` (6) and `workflow_catalog.rs:181` (1). No diff against `main`.
- **Rustdoc, pre-existing:** link to private `FOLD_VERSION`, `lib/components/fabro-petri/src/projection/mod.rs:161`, from commit cd6c01c.
- **Not verifiable here:** a GitHub target through the real server (no credentials used), Daytona, live LLM agents.
- **Human decision at merge:** if this run's `tasks/*.md` reach `main`, the first run on the updated Fabro blocks on them with `no_provenance` until they are removed (known risk in `tasks/plan.md`).
