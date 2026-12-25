Commit: e844fe58aecd46f36f1a81e5b14e0450a1f269f8

# Verify: mandatory cleanup (#38), after fix round 2

Verdict: **Blocked**. Nothing to fix. The three Required findings of `tasks/review.md` are resolved and covered by tests. The remaining items existed before this change, cannot be checked on this host, or need a human decision.

Environment: `~/.cargo/bin` and `~/.bun/bin` on `PATH`; `FABRO_CONFIG`, `FABRO_LOG_DESTINATION`, `GITHUB_APP_PRIVATE_KEY`, `GIT_AUTHOR_*`, `GIT_COMMITTER_*`, `GIT_EDITOR` unset for the checks (inherited from the worker).

## Commands

| Command | Result |
|---|---|
| `cargo build --locked --workspace` | pass |
| `cargo nextest run --locked --workspace --profile ci --no-fail-fast -E ...`, four parallel parts that together cover the workspace | **4582 passed, 0 failed**: `fabro-cli` 1035 (46 skipped), `fabro-petri` 284 (4 skipped), `fabro-server` 1101 (2 skipped), rest 2162 (9 skipped) |
| `FABRO_REQUIRE_SANDBOX_BACKENDS=1 cargo nextest run --locked --profile ci --run-ignored only -p fabro-cli --test it -E 'test(/::docker_/)'` | 9 passed; four of them (`docker_agent_linear`, `docker_command_agent_mixed`, `docker_full_stack`, `docker_human_gate`) ended in about 0.02s, so they probably skipped themselves for lack of LLM keys and prove nothing |
| `cargo +nightly-2026-04-14 fmt --check --all` | fail, 3 files, only lines that are already on `main` (Blocked) |
| `cargo +nightly-2026-04-14 clippy --locked --workspace --all-targets -- -D warnings` (with `--keep-going`) | fail, 7 `absolute_paths` errors in 2 files without a diff against `main` (Blocked) |
| same plus `-A clippy::absolute_paths` | pass, whole workspace |
| same without `-D warnings` | reaches every crate; the same 7 hits are the only clippy warnings |
| `RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --keep-going` | fail, one link (Blocked) |
| same plus `-A rustdoc::private-intra-doc-links` | pass |
| `cargo --locked dev docs check` | pass |
| `FABRO=$PWD/target/debug/fabro bash .fabro/workflows/check-triage-routing.sh .fabro/workflows/agent-skills` | pass |
| `apps/fabro-web`: `bun run test`, `bun run typecheck` | 921 passed; pass |
| `bun run typecheck` in `lib/packages/fabro-api-client` and `apps/fabro-web-v2` | pass |

Not run: live LLM and Daytona tests (no credentials), PostgreSQL, macOS and musl CI jobs, browser tests and `fabro-web-v2` lint/adoption checks (no UI source changed). The TypeScript client was not regenerated: neither the API spec nor the client changed since an earlier report found them identical.

## Running the change

Own server from `target/debug/fabro` with its own home and storage, runs through `fabro run` on a local Git folder:

- **A then B:** A writes `tasks/plan.md`. With that plan committed, B succeeds; its node requires the plan to be out of sight. The user's folder is unchanged.
- **Sparse checkout set to `yes`** (Git config of the server's user): blocked with `sparse_checkout`. Without the setting the next run succeeds.
- **Plan edited by hand:** blocked, `content_changed`. **Untracked file:** blocked, `uncommitted_changes`.
- **Secret-like name in `[run.artifacts] temporary`:** refused before a run exists. `fabro validate` names the field and reason without repeating the name; it is not in the server log either.

Failed producer, retry, resume of a blocked run, archived version and a Docker folder without Git were observed in real runs at commit 9992f6f and not repeated by hand; the automated tests that cover them passed again, except API retry, which has none.

## Review findings of round 2

| Finding | Test |
|---|---|
| N+1 queries in the provenance lookup | `the_reads_of_a_lookup_do_not_grow_with_the_producers`, `a_run_without_a_row_or_a_target_is_no_producer` |
| Git's other forms of true for `core.sparseCheckout` | `a_project_with_its_own_sparse_checkout_is_left_alone` (five forms), `a_sparse_checkout_turned_off_does_not_stop_the_hiding`, real run |
| Redacted path used as the real one | `a_failed_removal_is_not_recorded_as_done_for_a_redacted_path`, `rejects_a_temporary_output_named_like_a_secret`, `redaction_leaves_every_known_path_as_it_is`, real run |

## Acceptance criteria (SPEC.md)

| Criterion | Evidence |
|---|---|
| Cleanup before the first node, host and sandbox, empty target | `a_custom_graph_shows_the_decision_before_its_first_node`, `a_known_path_without_provenance_blocks_the_run`, folder tests |
| B does not see A's files, A's stay retrievable, abandoned run | `stale_outputs_of_a_finished_run_are_hidden_without_a_deletion`, `stale_outputs_are_hidden_inside_a_docker_container`, `a_producer_has_ended_when_it_succeeded_failed_or_died`, `a_later_run_hides_a_finished_plan_and_blocks_on_a_changed_one`, real run |
| Lasting files byte-identical, no extra commits or pushes | `KEPT` comparison and commit/push assertions in the tests above |
| Unclear, changed, dirty, symlink, storage errors block; a new attempt works | `cleanup::tests::*`, `stale_files_*`, `no_node_starts_when_the_decision_cannot_be_stored`, real run |
| Idempotent, resume, retry, fork, shared workspace | `a_repeated_check_finds_what_an_unrecorded_one_hid`, resume/fork/shared/child tests; API retry seen in an earlier real run only |
| Records with categories and reasons, no secrets | `neither_contents_nor_secret_names_reach_the_record_or_the_message`, real run |

## Check of the checks

No existing test was deleted, skipped or loosened. The one test round 2 rewrote now checks five forms of the setting instead of one. The updated CLI snapshots only gained the cleanup record, the `temporary` setting and shifted sequence numbers. In `check-triage-routing.sh` outdated rules were narrowed, as `tasks/plan.md` announced. No flaky test seen; no test was rerun.

## Observations, no action required here

- `fabro run` with an invalid setting only says `failed to resolve manifest settings`; the reason is in the server log and in `fabro validate`. An invalid `temporary` path is reported this way too.
- `stale_outputs_are_hidden_inside_a_docker_container` clones a public GitHub repository, although the spec asks for tests without network access. Accepted at the verify gate.
- The Optional findings and Nits of `tasks/review.md` are open; round 2 only took the Required ones.

## Fixable

None.

## Blocked

- **Format, pre-existing:** `lib/apps/fabro-server/src/serve.rs`, `lib/apps/fabro-server/src/workflow_catalog.rs` (no diff against `main`), `lib/components/fabro-store/src/run_summary_store.rs:757` and `:1209` (this run changed the file, but these lines are the same on `main`).
- **Clippy, pre-existing:** `absolute_paths` in `lib/apps/fabro-server/src/server/handler/workflows.rs` (6) and `workflow_catalog.rs:181` (1). No diff against `main`.
- **Rustdoc, pre-existing:** link to private `FOLD_VERSION`, `lib/components/fabro-petri/src/projection/mod.rs:161`; the same link is on `main`.
- **Not verifiable here:** a GitHub target through the real server (no credentials used), Daytona, live LLM agents.
- **Human decision at merge:** if this run's `tasks/*.md` reach `main`, the first run on the updated Fabro blocks on them with `no_provenance` until they are removed (known risk in `tasks/plan.md`).
