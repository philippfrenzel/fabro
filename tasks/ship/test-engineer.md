# Specialist Report: Test Engineer — Mandatory Pre-Workflow Workspace Cleanup (#38)

**Analyzed commits:** `6a2d312..de5d45a` (88 files changed, +6,113 / -99 lines)  
**Scope:** Issue #38 (`SPEC.md`, `tasks/plan.md`) — pre-workflow workspace cleanup, provenance registration and lookup, sparse-checkout/skip-worktree isolation, hook & projection integration, server API, CLI & web stream rendering.

## Test Coverage Analysis

### Current Coverage

- **54 new tests** across 15 test files/modules (plus 5 updated CLI snapshot suites and `.fabro/workflows/check-triage-routing.sh`) covering **12 components**:
  - `fabro-petri/src/cleanup/` (23 unit tests: `mod.rs` 9, `isolation.rs` 6, `files.rs` 3, `provenance.rs` 3, `inventory.rs` 1, `register.rs` 1, `classify.rs` **0**)
  - `fabro-petri/tests/cleanup.rs` (19 integration tests through `engine::run` covering host/local-sandbox/Docker runs, folder runs, resume, pre-update resume, fork, parallel branches, child runs, declared temporary outputs, artifact/record failures)
  - `fabro-store/src/platform_records.rs` (1 unit test for `WorkspaceCleanupRecord` counts/outcome; **0** direct tests for `planning_outputs` or `RunSummaryStore::origins`)
  - `fabro-api/tests/planning_provenance_round_trip.rs` (2 tests for canonical type identity and JSON round-trip)
  - `fabro-config/src/tests/resolve_run.rs` (3 tests for `[run.artifacts] temporary` validation and secret-name rejection)
  - `fabro-server/tests/it/api/petri_store.rs` (1 API test for `POST /api/v1/runs/{id}/petri/planning-provenance` project scoping & auth)
  - `fabro-cli` (1 real server+worker E2E scenario in `tests/it/scenario/petri_cleanup.rs`, 1 unit test in `petri_stream.rs`, 2 unit tests in `run_progress/tests.rs`, plus snapshot updates in `attach.rs`, `dump.rs`, `events.rs`, `inspect.rs`, `petri.rs`)
  - `apps/fabro-web/app/lib/petri-stream.test.ts` (1 test for `workspace.cleanup` debug row rendering)

#### Coverage Matrix by Category

| Category | Well Covered | Gaps Identified |
|---|---|---|
| **Happy path** | Host & local-sandbox cleanup before first node; stale hiding without delete diff; re-writing at hidden path; folder run deferral; declared outputs; resume & fork preserving cleared decision; real server+worker A→B flow | `PlanningOutput` folding into `RunProjection.artifacts`; API retry (`POST /api/v1/runs/{id}/retry`) fresh cleanup (Q3); `project_of` for `RunTarget::Git`; `isolation::hide` on non-Git/untracked files; mid-run `cleanup::renew` via `before_attempt` |
| **Edge cases** | 5 true / 4 false Git boolean forms for `core.sparseCheckout`; all versioned files hidden; empty inventory; pre-update resume; secret redaction in records & config | `ConflictingProvenance`; multi-producer archive fallback; `MAX_FILE_BYTES` (10 MiB) boundary; `PROVENANCE_FILE_LIMIT` (1000) & empty request; self-exclusion & duplicate producer dedup in `lookup`; symlinked folder canonicalization; `enclosing` & `EXCLUDE_DIRS` in `changed_paths`; pre-checkpoint resume; multi-record `settled`; `fork` of pre-update/blocked runs; `origins(&[])` & >999 IDs; `temporary_path` & `source_issue` boundary inputs |
| **Error paths** | Provenance API down; unwritable `.git/info`; broken `.git/config`; rejected `WorkspaceCleanup` append; rejected artifact capture write; missing archive; partial removal failure with redacted path | `Site::Sandbox` symlink/dir/oversized/`FileError::Refused`; `hide` `--skip-worktree` rollback on failed `remove_unchanged`; `reveal` failure & non-`S` skip; `IsolationError::GitTooOld`; malformed `core.sparseCheckout` value; `renew_isolation` failure (`Admission::Block`); `settled` store read failure; `register_outputs` append failure; failed folder `start` deferral; server `400`/`500` on provenance endpoint; `StoreProvenance::archived` corrupt blob hash mismatch; `classify` missing provenance answer & `changed_paths` error |
| **Concurrency** | Parallel branches after sequential root cleanup (`a_shared_workspace_is_decided_once`); single-file rewrite during lookup | Concurrent `cleanup()` calls racing on the same workspace (`scopes.lock_for`); two concurrent runs on separate worktrees of the same project; two concurrent runs targeting the same local folder; file mutation between `set_skip_worktree` and `remove_unchanged` |

#### Coverage Gaps Identified (with `file:line` references)

1. **No concurrency tests for racing workspaces, separate worktrees, or shared local folders** — `lib/components/fabro-petri/src/hooks.rs:1051-1052`, `lib/components/fabro-petri/tests/cleanup.rs:1022-1035` (`a_shared_workspace_is_decided_once` only fans out after root `start` has already completed cleanup sequentially).
2. **Mid-run `cleanup::renew` and `before_attempt` `Admission::Block` are untested** — `lib/components/fabro-petri/src/cleanup/mod.rs:95-110`, `lib/components/fabro-petri/src/hooks.rs:1192-1226`, `lib/components/fabro-petri/src/hooks.rs:1968-1980`.
3. **`Site::Sandbox` unsafe paths and `MAX_FILE_BYTES` (10 MiB) boundary are untested** — `lib/components/fabro-petri/src/cleanup/files.rs:16,23-25,70-82,97-105`, `lib/components/fabro-petri/src/cleanup/isolation.rs:247-269`.
4. **`--skip-worktree` rollback on failed removal and non-Git stale removal are untested** — `lib/components/fabro-petri/src/cleanup/isolation.rs:55-71`.
5. **API retry (`POST /api/v1/runs/{id}/retry`) fresh-cleanup behavior (SPEC Q3) has no automated test** — `lib/apps/fabro-server/src/server/handler/lineage.rs:148-174`.
6. **`PlanningOutput` projection into `RunProjection.artifacts` and `finished_status` for `cleanup_blocked` have zero tests** — `lib/components/fabro-petri/src/projection/platform.rs:130-158`, `lib/components/fabro-petri/src/projection/coordinator.rs:246-250`.
7. **`classify.rs` has zero unit tests; `ConflictingProvenance` and several branches are completely uncovered** — `lib/components/fabro-petri/src/cleanup/classify.rs:45-178` (specifically `ConflictingProvenance` at `163-167`, archive scan at `170`, missing answer at `154`, candidate-in-`changed` at `53-76`, inventory `Err` at `64`, `changed_paths` `Err` at `128-131` which is masked by `reveal()` failing earlier in `lib/components/fabro-petri/src/cleanup/mod.rs:367-380`).
8. **`provenance.rs` does not test `RunTarget::Git`, symlinked folders, self-exclusion, producer deduplication, or corrupted artifact hashes** — `lib/components/fabro-petri/src/cleanup/provenance.rs:62-74,94,120-122,194-197`.
9. **Server endpoint `planning_provenance` `400` limit, empty payload, and `500` error paths are untested** — `lib/apps/fabro-server/src/server/handler/petri.rs:349-383`.
10. **Hook lifecycle edge cases (`settled` read error, pre-checkpoint resume, failed folder `start`, resume output deduplication, baseline protection, record-append error) are untested** — `lib/components/fabro-petri/src/hooks.rs:997-1039,1126-1188,1997-2007,2228-2243`, `lib/components/fabro-petri/src/cleanup/register.rs:22-41`.
11. **Isolation error/skip paths (`GitTooOld`, malformed `core.sparseCheckout`, `reveal` failure & non-`S` skips) are untested** — `lib/components/fabro-petri/src/cleanup/isolation.rs:80-118,176-231`, `lib/components/fabro-petri/src/cleanup/mod.rs:42-48`.
12. **Store query boundary cases (`origins(&[])`, >999 IDs, multi-`run.created` ordering, `planning_outputs(&[])`) have no unit tests** — `lib/components/fabro-store/src/run_summary_store.rs:275-301`, `lib/components/fabro-store/src/platform_records.rs:858-882`.
13. **Fork cleanup edge cases (pre-update source, blocked source record, multi-workspace fork) are untested** — `lib/components/fabro-petri/src/fork.rs:316-337`.
14. **`RunWorkspaces::changed_paths` (`enclosing` flag, `EXCLUDE_DIRS`/`exclude_globs`, missing host dir) has no direct unit tests** — `lib/components/fabro-petri/src/checkpoint.rs:807-863,892-919`.
15. **Docker cleanup test depends on live GitHub network access** — `lib/components/fabro-petri/tests/cleanup.rs:804-836` (`https://github.com/octocat/Hello-World.git`), violating `SPEC.md`'s offline/deterministic test rule and silently passing when Docker is unavailable.
16. **Validation and parsing corners in `temporary_path::check`, `is_plain_relative`, and `source_issue` are untested** — `lib/foundation/fabro-types/src/settings/run.rs:2032-2065`, `lib/components/fabro-petri/src/cleanup/files.rs:56-62`, `lib/components/fabro-petri/src/cleanup/register.rs:55-64`.
17. **CLI/web formatting edge cases (`format_cleanup` mixed entry categories, `planning.output` in `fabro-web`) are untested** — `lib/apps/fabro-cli/src/commands/run/petri_stream.rs:1022-1060`, `apps/fabro-web/app/lib/petri-stream.test.ts:225-243`.

---

### Recommended Tests

1. **`concurrent_runs_and_workspace_acquires_do_not_interfere`** *(Integration — Critical / Required)*  
   - **Targets:** `lib/components/fabro-petri/src/hooks.rs:1051-1052`, `lib/components/fabro-petri/src/cleanup/isolation.rs:59-71`  
   - **Verifies:** (a) Two concurrent calls to `FabroHooks::cleanup` on the same workspace serialize via `scopes.lock_for(workspace)`, producing exactly one `WorkspaceCleanup` record and zero Git index lock failures; (b) two simultaneous runs on separate worktrees of the same project remain independent (neither touches the other's files, and an active run's output blocks the sibling with `SourceRunActive`); (c) two runs concurrently targeting the same local folder never mutate the source folder.  
   - **Why it matters:** Directly enforces `SPEC.md` acceptance criterion 5 and guards against Git `.git/index.lock` / sparse-checkout races and cross-run data loss.

2. **`mid_run_reset_re_hides_stale_files_and_keeps_new_work_while_renew_failure_blocks`** *(Integration + Unit — Critical / Required)*  
   - **Targets:** `lib/components/fabro-petri/src/cleanup/mod.rs:95-110`, `lib/components/fabro-petri/src/hooks.rs:1192-1226,1968-1980`  
   - **Verifies:** (a) Unit test on `cleanup::renew` covering all 4 branches: restored file matching old fingerprint (re-hidden), file overwritten with new content (preserved), missing file (no-op), symlink/`Found::Unsafe` (no-op). (b) End-to-end hook test where node 1 writes a new `tasks/plan.md` and runs `git reset --hard HEAD` (restoring hidden `tasks/todo.md`), and node 2 asserts `tasks/todo.md` is hidden again by `before_attempt` while new work is preserved. (c) When `renew_isolation` fails (e.g. `.git/index.lock` or unwritable `.git`), `before_attempt` returns `Admission::Block` and cancels the run.  
   - **Why it matters:** Isolation renewal before every node is a core safety invariant in ADR 0002; a bug here either re-exposes stale plans mid-run or silently deletes the current run's new plan.

3. **`sandbox_probe_rejects_symlinks_directories_and_oversized_files`** *(Unit + Integration — Critical / Required)*  
   - **Targets:** `lib/components/fabro-petri/src/cleanup/files.rs:16,23-25,70-82,97-105`, `lib/components/fabro-petri/src/cleanup/isolation.rs:247-269`  
   - **Verifies:** Over both `Site::Host` and `Site::Sandbox`, `probe()` returns `Found::Unsafe` for a symlink file, a symlinked parent directory, a directory at a candidate path, and a file of `MAX_FILE_BYTES + 1` bytes, while accepting a file of exactly `MAX_FILE_BYTES` bytes. Also verifies `Site::Sandbox` maps command failure to `FileError::Refused` and `write_patterns` failure to `IsolationError::File(FileError::Refused)`.  
   - **Why it matters:** Prevents sandbox symlink-escape deletion, validates the shell `PROBE_SCRIPT`, and confirms the 10 MiB safety limit behaves consistently on host and sandbox (notably checking how `read_file_limited` reports oversized files in `files.rs:75`).

4. **`hide_rolls_back_skip_worktree_on_remove_failure_and_removes_untracked_files`** *(Unit — Critical / Required)*  
   - **Targets:** `lib/components/fabro-petri/src/cleanup/isolation.rs:55-71`  
   - **Verifies:** (a) When `remove_unchanged` fails after `set_skip_worktree("--skip-worktree")` succeeds (e.g. parent directory read-only `0o500` so `probe` succeeds and `remove_file` fails with `EACCES`), `hide` clears the bit with `--no-skip-worktree` so `git ls-files -v` reports `H` instead of `S`. (b) In a workspace without a Git repository (and for an untracked file in a Git repository), `hide` removes the verified stale file directly via `remove_unchanged` without invoking sparse-checkout config.  
   - **Why it matters:** A leaked `skip-worktree` bit after a partial failure silently hides subsequent edits from Git, causing data loss; non-Git workspaces (Docker/local without `.git`) are an explicit supported target.

5. **`api_retry_starts_fresh_cleanup_without_inheriting_source_decision`** *(Integration / Scenario — High / Required)*  
   - **Targets:** `lib/apps/fabro-server/src/server/handler/lineage.rs:148-174`, `lib/components/fabro-petri/src/hooks.rs:997-1039`  
   - **Verifies:** Retrying a finished or blocked run via `POST /api/v1/runs/{id}/retry` assigns a new `RunId`, does NOT copy the source run's `WorkspaceCleanup` record (unlike `fork`), hides stale outputs from the finished source run, and blocks if the workspace was edited after the source run.  
   - **Why it matters:** Explicitly required by `SPEC.md` (Q3 and acceptance criterion 5) and noted as uncovered in `tasks/verify.md`.

6. **`planning_output_folds_into_projection_artifacts_and_cleanup_block_projects_as_workflow_error`** *(Unit — High / Required)*  
   - **Targets:** `lib/components/fabro-petri/src/projection/platform.rs:130-158`, `lib/components/fabro-petri/src/projection/coordinator.rs:246-250`  
   - **Verifies:** (a) Folding `PlatformRecord::PlanningOutput` adds a `RunArtifact` with `ArtifactSource::ObjectStore(fingerprint)` to `projection.artifacts`, deduplicates identical `(stage_id, path, fingerprint)` records, and safely skips an unknown firing. (b) `coordinator::finished_status("cancelled", Some(&projection::cleanup_failure("blocked")))` returns `RunStatus::Failed { reason: FailureReason::WorkflowError }`, not `FailureReason::Cancelled`.  
   - **Why it matters:** Artifact projection is the mechanism guaranteeing run A's archived handover files stay retrievable via the API after run B hides them; `finished_status` ensures blocked runs are not misclassified as user cancellations.

7. **`classify_covers_conflicting_provenance_archive_fallback_and_error_paths`** *(Unit — High / Required)*  
   - **Targets:** `lib/components/fabro-petri/src/cleanup/classify.rs:45-178`  
   - **Verifies:** Dedicated unit tests in `classify.rs` for: (a) `CleanupReason::ConflictingProvenance` when both an ended and an active producer match the same file (`judge`, lines `163-167`); (b) selecting a later archived ended producer when the first ended producer has `archived: false` (`170`); (c) missing path in `Provenance::lookup` response mapping to `CleanupReason::CheckFailed` (`154`); (d) candidate path present in `changed_paths` recorded once as `UncommittedChanges` with `fingerprint: Some(...)` and not duplicated in `other` (`53-76`); (e) `changed_paths` error and `inventory` error recording `CleanupReason::CheckFailed` (`64, 128-131`).  
   - **Why it matters:** `classify.rs` is the core decision engine and currently has zero module unit tests; `ConflictingProvenance` is completely untested across the workspace.

8. **`provenance_matches_github_and_symlinked_folders_excludes_self_and_checks_blob_hash`** *(Unit — High / Required)*  
   - **Targets:** `lib/components/fabro-petri/src/cleanup/provenance.rs:62-74,94,120-122,194-197`  
   - **Verifies:** (a) `project_of` normalizes `RunTarget::Git` case-insensitively (`Owner/Repo` == `owner/repo`), canonicalizes symlinked `RunTarget::Folder` paths to match the real path, falls back when a folder no longer exists, and returns `None` for `RunTarget::None {}`. (b) `Provenance::lookup` excludes the asking run's own `PlanningOutput` records, sets `other_content = true` when a same-project run wrote different bytes, and deduplicates multiple records from the same producer. (c) `StoreProvenance::archived` returns `false` if stored artifact bytes do not hash to the expected `BlobHash`.  
   - **Why it matters:** Protects cross-project isolation for GitHub targets (never tested today), prevents a run from treating its own outputs as stale, and verifies tamper/corruption detection on archived captures.

9. **`planning_provenance_endpoint_enforces_file_limit_and_handles_empty_and_store_errors`** *(Integration — High / Required)*  
   - **Targets:** `lib/apps/fabro-server/src/server/handler/petri.rs:349-383`  
   - **Verifies:** `POST /api/v1/runs/{id}/petri/planning-provenance` returns `400 Bad Request` for 1,001 files, `200 OK` with empty `files` for `{"files": []}`, and `500 Internal Server Error` with error code `petri_store_failed` when the underlying store fails.  
   - **Why it matters:** Guards the public worker API contract (`PROVENANCE_FILE_LIMIT = 1000` in `fabro-api.yaml`) and error-code stability.

10. **`hooks_lifecycle_edge_cases_for_settled_deferred_start_and_output_registration`** *(Integration — High / Required)*  
    - **Targets:** `lib/components/fabro-petri/src/hooks.rs:997-1039,1126-1188,1997-2007,2228-2243`, `lib/components/fabro-petri/src/cleanup/register.rs:22-41`  
    - **Verifies:** (a) `settled()` blocks the run when `records.read_kind` fails; (b) a resumed run with 0 checkpoints and 0 cleanup records still runs cleanup (`Settled::Unchecked`, not skipped as pre-update); (c) a folder run where root `start` fails still executes `decide_deferred`; (d) a resumed run does not re-register `PlanningOutput` versions already in the store (`OnceCell` load); (e) a stage rewriting the exact baseline content is not claimed as the run's output; (f) `PlatformRecords::append` failure after `artifact_writer.write` does not mark the version registered and redacts error details.  
    - **Why it matters:** Closes silent bypasses of pre-workflow cleanup on crash-before-checkpoint resumes and failed folder `start` stages, and ensures provenance records stay accurate across resumes.

11. **`isolation_rejects_old_git_malformed_sparse_config_and_handles_reveal_edge_cases`** *(Unit — Medium / Optional)*  
    - **Targets:** `lib/components/fabro-petri/src/cleanup/isolation.rs:80-118,176-231`, `lib/components/fabro-petri/src/cleanup/mod.rs:42-48`  
    - **Verifies:** (a) Version parser in `require_reappearing_files` rejects Git `< 2.36` (e.g. `2.35.9`, unparseable string) and accepts `2.36.0`, `2.43.0.windows.1`, `3.0.0` (extracting the pure parser makes this a fast unit test); (b) malformed `core.sparseCheckout = maybe` fails closed with `IsolationError::Git` -> `CleanupReason::CheckFailed`; (c) `reveal()` skips paths that already exist on disk or are missing without the `S ` tag, and `decide()` returns `CheckFailed` when `reveal()` fails.  
    - **Why it matters:** Prevents silent misbehavior on older Git installations, corrupt Git configs, or interrupted cleanups.

12. **`store_origins_and_planning_outputs_handle_empty_large_batches_and_ordering`** *(Unit — Medium / Optional)*  
    - **Targets:** `lib/components/fabro-store/src/run_summary_store.rs:275-301`, `lib/components/fabro-store/src/platform_records.rs:858-882`  
    - **Verifies:** `RunSummaryStore::origins(&[])` returns empty without querying; `origins` with > 1,000 IDs succeeds in one query (proving `json_each(?)` bypasses SQLite's 999-parameter limit); multiple `run.created` rows for one run keep the earliest `seq`; `PlatformRecordStore::planning_outputs(&[])` returns empty.  
    - **Why it matters:** Directly tests the SQLite scalability and ordering invariants introduced in commit `fa65527`.

13. **`fork_copies_only_cleared_decisions_for_restored_workspaces`** *(Unit/Integration — Medium / Optional)*  
    - **Targets:** `lib/components/fabro-petri/src/fork.rs:316-337`  
    - **Verifies:** Forking a pre-update run (no cleanup records) succeeds; forking a run with an older `Cleared` record and a newer `Blocked` record (or only a `Blocked` record) never copies a `Blocked` record; multi-workspace forks copy decisions only for workspaces present in the restored checkpoints.  
    - **Why it matters:** Prevents invalid cleanup records from being inherited across forks.

14. **`changed_paths_respects_enclosing_flag_and_exclude_patterns`** *(Unit — Medium / Optional)*  
    - **Targets:** `lib/components/fabro-petri/src/checkpoint.rs:807-863,892-919`  
    - **Verifies:** In a subdirectory of an enclosing Git repo, `changed_paths(..., enclosing=false)` returns empty while `enclosing=true` reports dirty files; dirty files under `EXCLUDE_DIRS` (e.g. `target/`, `node_modules/`) or configured `exclude_globs` do not appear as uncommitted changes; a non-existent host path returns empty.  
    - **Why it matters:** Prevents false `UncommittedChanges` blocks on build caches and verifies parent-repo scoping.

15. **`make_docker_cleanup_test_offline_and_deterministic`** *(Integration — Medium / Optional)*  
    - **Targets:** `lib/components/fabro-petri/tests/cleanup.rs:804-836`  
    - **Verifies:** Replace the live clone of `https://github.com/octocat/Hello-World.git` with a local bare repository fixture (or bind-mounted/served fixture) so the Docker cleanup test runs deterministically offline as required by `SPEC.md`.  
    - **Why it matters:** Eliminates external network flakiness and satisfies `SPEC.md`'s no-network testing rule.

16. **`temporary_path_is_plain_relative_and_source_issue_boundary_inputs`** *(Unit — Low / Optional)*  
    - **Targets:** `lib/foundation/fabro-types/src/settings/run.rs:2032-2065`, `lib/components/fabro-petri/src/cleanup/files.rs:56-62`, `lib/components/fabro-petri/src/cleanup/register.rs:55-64`  
    - **Verifies:** `temporary_path::check` rejects `""`, `\0`, `\\`, `tasks/./a.md`, `tasks/../a.md`, `adrs/1.md`, `spec/a.md`, and `.fabro`/`.claude` as filenames; `is_plain_relative` rejects `\0`, `\\`, and `.git` as the final component; `source_issue` handles empty bytes, `Source issue: #` without digits, `u64` overflow, and invalid UTF-8 cleanly.  
    - **Why it matters:** Locks down every branch of the input-sanitization helpers.

17. **`stream_formatting_covers_mixed_cleanup_entries_and_planning_output_records`** *(Unit — Low / Optional)*  
    - **Targets:** `lib/apps/fabro-cli/src/commands/run/petri_stream.rs:1022-1060`, `apps/fabro-web/app/lib/petri-stream.test.ts:225-243`  
    - **Verifies:** `format_cleanup` on a blocked record with `removed`, `kept`, and `unclear` entries prints only the `unclear` paths and handles missing JSON fields with `?`/`0` defaults; `petri-stream.test.ts` asserts `planning.output` items produce expected debug row event/category/search text.  
    - **Why it matters:** Prevents UI/CLI display regressions for both new public stream record types.

---

### Priority

- **Critical** *(Required — data loss, isolation bypass, or concurrency corruption risk)*:
  - #1 Concurrent workspace cleanup, multi-worktree isolation, and shared local folder runs (`hooks.rs:1051-1052`, `isolation.rs:59-71`)
  - #2 Mid-run `cleanup::renew` after `git reset`/`checkout` and `before_attempt` `Admission::Block` (`cleanup/mod.rs:95-110`, `hooks.rs:1192-1226,1968-1980`)
  - #3 `Site::Sandbox` symlink/directory/oversized-file (`MAX_FILE_BYTES`) and refusal paths (`files.rs:16,23-25,70-82,97-105`, `isolation.rs:247-269`)
  - #4 `isolation::hide` `--skip-worktree` rollback on removal failure and non-Git/untracked removal (`isolation.rs:55-71`)
- **High** *(Required — core business logic and explicit `SPEC.md` acceptance criteria)*:
  - #5 API retry (`POST /api/v1/runs/{id}/retry`) fresh-cleanup semantics (Q3) (`lineage.rs:148-174`)
  - #6 `PlanningOutput` projection into `RunProjection.artifacts` and `finished_status` for `cleanup_blocked` (`projection/platform.rs:130-158`, `projection/coordinator.rs:246-250`)
  - #7 `classify.rs` unit suite: `ConflictingProvenance`, multi-producer archive fallback, missing answer, and error paths (`classify.rs:45-178`)
  - #8 `provenance.rs` `RunTarget::Git`, symlinked folder canonicalization, self-exclusion, producer dedup, and corrupt blob hash verification (`provenance.rs:62-74,94,120-122,194-197`)
  - #9 Server `planning_provenance` endpoint `400` (>1000 files), empty list, and `500` (`petri_store_failed`) paths (`handler/petri.rs:349-383`)
  - #10 Hook lifecycle edge cases: `settled` read failure, pre-checkpoint resume, failed folder `start`, resume output dedup, baseline preservation, and append failure (`hooks.rs:997-1039,1126-1188,1997-2007,2228-2243`, `register.rs:22-41`)
- **Medium** *(Optional — edge cases, error handling, store/git boundaries, test determinism)*:
  - #11 `GitTooOld`, malformed `core.sparseCheckout`, `reveal` skip/failure branches (`isolation.rs:80-118,176-231`, `cleanup/mod.rs:42-48`)
  - #12 `RunSummaryStore::origins` empty / >999 batch / multi-record ordering and `planning_outputs(&[])` (`run_summary_store.rs:275-301`, `platform_records.rs:858-882`)
  - #13 `fork` edge cases for pre-update, blocked, and multi-workspace sources (`fork.rs:316-337`)
  - #14 `RunWorkspaces::changed_paths` `enclosing` flag and `EXCLUDE_DIRS`/`exclude_globs` (`checkpoint.rs:807-863,892-919`)
  - #15 Remove external network clone from `stale_outputs_are_hidden_inside_a_docker_container` (`tests/cleanup.rs:804-836`)
- **Low** *(Optional — utility functions, validation corners, and CLI/web formatting)*:
  - #16 `temporary_path::check`, `is_plain_relative`, and `source_issue` boundary inputs (`settings/run.rs:2032-2065`, `files.rs:56-62`, `register.rs:55-64`)
  - #17 `format_cleanup` mixed-category entries and `planning.output` debug row test in `fabro-web` (`petri_stream.rs:1022-1060`, `petri-stream.test.ts:225-243`)
