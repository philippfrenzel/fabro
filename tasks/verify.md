Commit: 9992f6fb0975d5f5cff9e101fec5d4a621dfd89e

# Verify: mandatory cleanup (#38)

Verdict: **Blocked**. Nothing left to fix: all five Fixable items of the previous report (commit 7694213) are resolved. The remaining items existed before this change, cannot be checked on this host, or need a human decision.

Environment: `~/.cargo/bin` and `~/.bun/bin` on `PATH`; `FABRO_CONFIG`, `FABRO_LOG_DESTINATION`, `GITHUB_APP_PRIVATE_KEY`, `GIT_AUTHOR_*`, `GIT_COMMITTER_*`, `GIT_EDITOR` unset for the checks (inherited from the worker).

## Commands

| Command | Result |
|---|---|
| `cargo build --locked --workspace` | pass |
| `cargo nextest run --locked --workspace --profile ci --no-fail-fast -E ...`, run in four parallel parts that together cover the workspace | **4576 passed, 0 failed**: `fabro-cli` 1035 (46 skipped), `fabro-petri` 279 (4 skipped), `fabro-server` 1101 (2 skipped), rest 2161 (9 skipped) |
| `FABRO_REQUIRE_SANDBOX_BACKENDS=1 cargo nextest run --locked --profile ci --run-ignored only -p fabro-cli --test it -E 'test(/::docker_/)'` | 9 passed; four of them (`docker_agent_linear`, `docker_command_agent_mixed`, `docker_full_stack`, `docker_human_gate`) ended in under 0.05s, so they probably skipped themselves for lack of LLM keys and prove nothing |
| `cargo +nightly-2026-04-14 fmt --check --all` | fail, 3 files without a diff against `main` (Blocked) |
| `cargo +nightly-2026-04-14 clippy --locked --workspace --all-targets -- -D warnings` (with `--keep-going`) | fail, 7 `absolute_paths` errors in 2 files without a diff against `main` (Blocked) |
| same plus `-A clippy::absolute_paths` | pass, whole workspace |
| clippy with `-W clippy::absolute_paths` | no hit in a file this run changed; it stops at `fabro-server`, so crates that depend on it were not covered by this lint |
| `RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps` | fail, one link (Blocked) |
| same plus `-A rustdoc::private-intra-doc-links` | pass |
| `cargo --locked dev docs check` | pass |
| `FABRO=$PWD/target/debug/fabro bash .fabro/workflows/check-triage-routing.sh .fabro/workflows/agent-skills` | pass |
| `apps/fabro-web`: `bun run test`, `bun run typecheck` | 921 passed; pass |
| typecheck of `fabro-api-client` and `fabro-web-v2` | pass |

Not run: live LLM and Daytona tests (no credentials), PostgreSQL, macOS and musl CI jobs, browser tests and `fabro-web-v2` lint/adoption checks (no UI source changed). The TypeScript client was not regenerated again: neither the API spec nor the client changed since the previous report found them identical.

## Running the change

Own server from `target/debug/fabro` with its own home and storage, runs through `fabro run`:

- **A then B, local folder:** A writes `tasks/plan.md`. With that plan committed, B logs `Cleanup: cleared (removed 1, kept 0, unclear 0)` before its first work node, does not see the plan and writes its own. B's branch shows `M tasks/plan.md`, no deletion and no cleanup commit. The user's folder is unchanged. `fabro artifact cp` still returns A's version.
- **A failed** after writing the plan: the next run is released as well.
- **Plan edited by hand:** blocked, `content_changed`. **Untracked file:** blocked, `uncommitted_changes`. The first node did not run. After clearing the cause, a new run succeeds.
- **The blocked `start` stage now names the reason** in `fabro run` and `fabro events --pretty` (was `Error: ?`).
- **`fabro retry`** gets a new ID, is checked again and succeeds. **`fabro resume`** of a blocked run answers `no checkpoint to resume from`; no release is given.
- **Docker, folder without Git:** `Cleanup` precedes the first work node.

## Acceptance criteria (SPEC.md)

| Criterion | Evidence |
|---|---|
| Cleanup before the first node, host and sandbox, empty target | `a_custom_graph_shows_the_decision_before_its_first_node`, `a_known_path_without_provenance_blocks_the_run`, folder tests, real runs |
| B does not see A's files, A's stay retrievable, abandoned run | `stale_outputs_of_a_finished_run_are_hidden_without_a_deletion`, `stale_outputs_are_hidden_inside_a_docker_container`, `a_producer_has_ended_when_it_succeeded_failed_or_died`, `a_later_run_hides_a_finished_plan_and_blocks_on_a_changed_one`, real runs |
| Lasting files byte-identical, no extra commits or pushes | `KEPT` comparison and commit/push assertions in the tests above |
| Unclear, changed, dirty, symlink, storage errors block; retry works | `cleanup::tests::*`, `stale_files_*`, `no_node_starts_when_the_decision_cannot_be_stored`, real runs |
| Idempotent, resume, retry, fork, shared workspace | `a_repeated_check_finds_what_an_unrecorded_one_hid`, resume/fork/shared/child tests; API retry observed in a real run only, no automated test |
| Records with categories and reasons, no secrets | `neither_contents_nor_secret_names_reach_the_record_or_the_message`; the record of a real run |

## Check of the checks

No existing test was deleted, skipped or loosened. The five updated snapshots only gained the cleanup record or line, the `temporary` setting and shifted sequence numbers. `tests/hooks.rs` only gained new struct fields. In `check-triage-routing.sh` two outdated rules were narrowed, as `tasks/plan.md` announced. No flaky test seen; nothing was rerun.

## Observations, no action required here

- `stale_outputs_are_hidden_inside_a_docker_container` clones the public `octocat/Hello-World` over the network and took over 30s. The spec asks for tests without network access; `fabro run` offers no offline way to a Git checkout in Docker. It passes, but depends on GitHub being reachable.
- `fabro events --pretty` prints `Cancel requested ?` for a blocked run. That line reads the reason as a string while the engine writes an object. The code dates from the import commit c9d5db8 and is not part of this change.

## Fixable

None.

## Blocked

- **Format, pre-existing:** `lib/apps/fabro-server/src/serve.rs`, `lib/apps/fabro-server/src/workflow_catalog.rs`, `lib/components/fabro-store/src/run_summary_store.rs`. No diff against `main`.
- **Clippy, pre-existing:** `absolute_paths` in `lib/apps/fabro-server/src/server/handler/workflows.rs` (6) and `workflow_catalog.rs:181` (1). No diff against `main`.
- **Rustdoc, pre-existing:** link to private `FOLD_VERSION`, `lib/components/fabro-petri/src/projection/mod.rs:161`; the same link is on `main`.
- **Not verifiable here:** a GitHub target through the real server (no credentials used), Daytona, live LLM agents.
- **Human decision at merge:** if this run's `tasks/*.md` reach `main`, the first run on the updated Fabro blocks on them with `no_provenance` until they are removed (known risk in `tasks/plan.md`).
