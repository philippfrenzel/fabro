Verdict: Fix
Commit: 7672640cc060bf55723bf9ed19ea95c914b680ca

# Five-Axis Code Review: Mandatory Pre-Workflow Cleanup (#38)

Reviewed `main..7672640cc060bf55723bf9ed19ea95c914b680ca` against `SPEC.md`, `tasks/plan.md`, `tasks/triage.md` (Route: `feature`, Review focus: `correctness, architecture, security`, Build skills: `incremental-implementation`, `test-driven-development`, `api-and-interface-design`, `doubt-driven-development`, `context-engineering`).

## Summary

The design and implementation are solid: the new `fabro-petri::cleanup` module keeps `hooks.rs` focused on lifecycle wiring, isolation via `core.sparseCheckout` + `/*` avoids destructive delete diffs while letting new files at hidden paths be committed, fail-closed checks protect lasting project files and symlinks, worker-scoped auth protects the provenance endpoint, and test coverage across unit, hook, server API, CLI scenario, and Docker paths is thorough with no deleted or loosened tests. Three Required issues (one performance N+1, two correctness edge cases in isolation and partial-failure accounting) should be fixed before merge.

---

## Findings

### Critical

None.

### Required

1. **Performance — 2N N+1 queries across all projects in provenance lookup**
   - **Location:** `lib/components/fabro-petri/src/cleanup/provenance.rs:94-129`, `lib/components/fabro-petri/src/cleanup/provenance.rs:162-179`, `lib/components/fabro-store/src/platform_records.rs:858-882`
   - **Details:** `PlatformRecordStore::planning_outputs` returns every `planning.output` row matching `paths` across *all* runs and *all* projects in the database. `ProvenanceIndex::lookup` then runs a nested `for file in files { for (producer, output) in &outputs }` loop and invokes `self.run(producer).await?` for each distinct producer run before filtering by project. `StoreProvenance::run` executes two sequential SQL queries per producer (`self.summaries.get` and `platform_records().read_kind(..., PlatformRecordKind::RunCreated)`) plus `tokio::fs::canonicalize` for folder targets. On a server with hundreds or thousands of historical runs writing `tasks/plan.md`, every run start triggers 2N sequential database queries across unrelated projects.
   - **Fix:** Batch-load `RunFacts` for the distinct candidate producer `RunId`s (e.g., replace `ProvenanceIndex::run` with a batched `runs(&[RunId])` method or join `platform_records` (`planning.output` and `run.created`) with `runs` in one SQL query using the existing primary keys / `platform_records_by_kind(run_id, kind, seq)` index — no schema migration required). Also group `outputs` by `output.path` into a `HashMap` to turn the O(|files| × |outputs|) inner scan into O(|files| + |outputs|).

2. **Correctness / Security — `enter_sparse_mode` misses valid Git boolean values for `core.sparseCheckout`**
   - **Location:** `lib/components/fabro-petri/src/cleanup/isolation.rs:156-170`, `lib/components/fabro-petri/src/cleanup/isolation.rs:196-201`
   - **Details:** `config_value` parses `git config --list -z` via `entry.split_once('\n')`, and `enter_sparse_mode` checks `enabled.is_some_and(|value| value.eq_ignore_ascii_case("true"))`. In Git (`git-config(1)`), boolean settings also evaluate to true for `"1"`, `"yes"`, `"on"` (case-insensitive), and valueless keys (`[core]\n\tsparseCheckout\n`, which `git config --list -z` emits as `core.sparsecheckout\0` without `\n`, so `split_once('\n')` drops it). If a workspace uses any of those valid forms, `enter_sparse_mode` fails to detect an existing sparse checkout and overwrites `info/sparse-checkout` with `/*\n` instead of returning `IsolationError::SparseCheckoutInUse`.
   - **Fix:** Keep valueless entries in `config_value` (or add a `config_bool` helper) and parse Git booleans per `git-config(1)` (or query `git config --type=bool --get core.sparseCheckout`, treating exit status 1 as unset and any other non-zero exit as an error). Add a unit test in `cleanup::isolation::tests` for `core.sparseCheckout = 1` / `yes` / valueless.

3. **Correctness — Partial-failure accounting in `cleanup::decide` probes redacted `entry.path` instead of the real workspace path**
   - **Location:** `lib/components/fabro-petri/src/cleanup/mod.rs:70-80`, `lib/components/fabro-petri/src/cleanup/classify.rs:82-90` (same pattern in `lib/components/fabro-petri/src/hooks.rs:1946-1956`)
   - **Details:** `classify` stores `safe(&file.path)` (redacted) in `CleanupEntry.path` while keeping the raw path in `decision.stale`. When `isolation::hide` fails (including failures like `SparseCheckoutInUse` or unwritable `.git/info` where *nothing* was removed), `decide` probes `files::probe(workspace.site, &entry.path).await`. If a declared temporary path contains a secret-like substring (`safe(&file.path) != file.path`), `probe` checks the redacted path, gets `Ok(Found::Missing)`, and falsely marks the untouched file as `CleanupCategory::Removed`. Similarly, `released_of` in `hooks.rs:1946` derives `Released.baseline` and `Released.hidden` from `entry.path`, which would fail to match the real path on `renew()` or `register_outputs()` if redacted.
   - **Fix:** In `decide`, probe the unredacted paths from `decision.stale` (matching each entry to its raw path) rather than `entry.path`. For `released_of` / `[run.artifacts] temporary`, either reject secret-like strings in `temporary_path::check` (so declared paths can never diverge under `safe()`) or keep raw declared paths separate from redacted record display paths.

### Optional

1. **Correctness — Exact-line matching in `isolation::reveal` and `isolation::is_tracked`**
   - **Location:** `lib/components/fabro-petri/src/cleanup/isolation.rs:94-106`, `lib/components/fabro-petri/src/cleanup/isolation.rs:131-139`
   - **Details:** `git --literal-pathspecs ls-files -v -- <path>` lists all index entries *under* `<path>/` when `<path>` is a directory in the index. If a workflow declares `temporary = ["tasks/ship"]` while `tasks/ship/security-auditor.md` is tracked and hidden (so `tasks/ship` is `Found::Missing` in the tree), `listed.starts_with("S ")` matches `S tasks/ship/security-auditor.md`, and `git update-index --no-skip-worktree -- tasks/ship` fails with `CheckFailed`. `is_tracked` has the same prefix behavior via `!listed.is_empty()`.
   - **Fix:** Check `listed.lines().any(|line| line == format!("S {path}"))` in `reveal` and `listed.lines().any(|line| line == path)` in `is_tracked`.

2. **Performance — Full table scan on `platform_records` for `planning_outputs` (follow-up migration)**
   - **Location:** `lib/components/fabro-store/src/platform_records.rs:862-867`
   - **Details:** `platform_records_by_kind` is indexed on `(run_id, kind, seq)`, so `WHERE kind = 'planning.output'` cannot use it and scans all platform records across all runs. Because `SPEC.md` gates schema migrations behind explicit approval, keeping this PR migration-free is reasonable; consider a follow-up migration adding a secondary or partial index on `(kind, run_id, seq)` (or `WHERE kind = 'planning.output'`).

3. **Performance — Redundant artifact reads for duplicate producers in `StoreProvenance`**
   - **Location:** `lib/components/fabro-petri/src/cleanup/provenance.rs:118-125`, `lib/components/fabro-petri/src/cleanup/provenance.rs:181-184`
   - **Details:** `StoreProvenance::archived` reads and hashes the full artifact payload (up to 10 MiB) for every matching producer of the same content, even when an earlier ended producer is already confirmed archived. Short-circuiting once an ended archived producer is confirmed (or only hashing when needed by `judge`) avoids unnecessary object-store downloads.

4. **API / Config boundary — Alignment of `PROVENANCE_FILE_LIMIT`**
   - **Location:** `lib/apps/fabro-server/src/server/handler/petri.rs:349`, `lib/foundation/fabro-config/src/resolve/run.rs:721-728`, `lib/components/fabro-petri/src/cleanup/provenance.rs:200-213`
   - **Details:** The server rejects lookups with more than 1,000 files (`400`), while `resolve_artifacts` does not bound `temporary.len()` and `HttpProvenance::lookup` sends all files in one request. Either cap `temporary.len()` during config resolution or chunk requests in `HttpProvenance::lookup`.

### Nits

1. `docs/public/api-reference/fabro-api.yaml:11244-11247`: The `workspace.cleanup` prose description lists `{path, category, source_run?, reason}` on `entries`, omitting the optional `fingerprint` field serialized by `CleanupEntry` (`lib/components/fabro-store/src/platform_records.rs:593`).
2. `lib/foundation/fabro-api/tests/planning_provenance_round_trip.rs:25-40`: Covers `PlanningProvenanceResponse` JSON parity and type identity for all 5 types; adding a round-trip assertion for `PlanningProvenanceRequest` / `PlanningFile` would make schema parity complete.
3. `lib/components/fabro-petri/src/hooks.rs:2130-2137`: `finalize_run` calls `self.record_run_diff().await` before checking `if let Some(message) = self.cleanup_blocked()`; checking `cleanup_blocked()` first skips unnecessary diff work on blocked runs.

---

## Five-Axis Assessment & Build Skills Check

- **Correctness:** Lifecycle hooks (`scope_acquired`, deferred root `start` `prepare_result`, `before_attempt` renewal, `transition` output registration, `finalize_run` failure class), resume/fork/retry semantics, and fail-closed conflict handling match `SPEC.md` except for Required #2 and #3.
- **Readability:** Clear module decomposition (`cleanup/{mod,classify,files,inventory,isolation,provenance,register}.rs`), descriptive names, concise doc comments, and straightforward control flow.
- **Architecture:** Clean separation of concerns; canonical `fabro_types` reused in `fabro-api` via `with_replacement(...)`; `MemoryProvenance` properly isolated in `fabro-petri::test_support`; `hooks.rs` grows only by lifecycle wiring (~400 lines on top of ~2,300).
- **Security:** `RequireWorkerRunScoped` enforced on `POST /api/v1/runs/{id}/petri/planning-provenance`; project derived exclusively from the caller run's stored spec; SQL queries parameterized; symlink traversal and path escapes blocked on both host and sandbox (`files::is_plain_relative`, `probe_host`, `PROBE_SCRIPT`); secret redaction tested across records and messages; protected paths (`SPEC.md`, ADRs, `.fabro/`, `.claude/`, `AGENTS.md`, `CLAUDE.md`) rejected in `temporary_path::check`.
- **Performance:** Fails on Required #1 (2N N+1 queries in `StoreProvenance`); otherwise bounded file reads (`MAX_FILE_BYTES = 10 MiB`), bounded request size (`PROVENANCE_FILE_LIMIT = 1000`, Axum default JSON body limit intact), and no UI re-render issues.
- **Build skills check:**
  - `incremental-implementation`: Clean atomic commit history per task in `tasks/todo.md`.
  - `test-driven-development`: Comprehensive unit, hook, server API, CLI scenario, and Docker tests; no existing tests deleted, skipped, or loosened (the two narrowed assertions in `.fabro/workflows/check-triage-routing.sh` were already obsolete on `main`, and the script now forbids `rm ... tasks/`).
  - `api-and-interface-design`: OpenAPI contract updated with canonical type reuse and round-trip tests; consistent `ApiError` responses and worker-scoped auth.
  - `doubt-driven-development`: Empirical Git 2.36+ / `core.sparseCheckout` / `git add --sparse` verification and real server/worker end-to-end tests.
  - `context-engineering`: Prompts (`.fabro/workflows/agent-skills/prompts/docs.md`) and docs (`docs/public/execution/*.mdx`, `docs/internal/events-strategy.md`) updated consistently.

---

## Acknowledged (Accepted at Verification Gate)

Per `tasks/verify.md` and `tasks/fix-rounds.md`, the following open points were accepted by the human at `verify_gate` and are not raised as Required:

- Pre-existing formatting drift in `lib/apps/fabro-server/src/serve.rs`, `workflow_catalog.rs`, and `lib/components/fabro-store/src/run_summary_store.rs` (no diff against `main`).
- Pre-existing Clippy `absolute_paths` errors in `lib/apps/fabro-server/src/server/handler/workflows.rs` and `workflow_catalog.rs:181` (no diff against `main`).
- Pre-existing rustdoc private intra-doc link warning in `lib/components/fabro-petri/src/projection/mod.rs:161` (same on `main`).
- Unverifiable in this sandbox: live GitHub target over a real server, Daytona, live LLM agents, PostgreSQL/macOS/musl CI jobs.
- Merge-time repository decision: if this run's `tasks/*.md` files merge to `main`, the first run on updated Fabro will block with `no_provenance` until removed.
- Network dependency in `stale_outputs_are_hidden_inside_a_docker_container` (`lib/components/fabro-petri/tests/cleanup.rs:804-836`), which clones `octocat/Hello-World` over HTTPS.
- Pre-existing `Cancel requested ?` formatting in `fabro events --pretty` (dates from `c9d5db8`).
- API retry verified via a real server run rather than an automated test.
