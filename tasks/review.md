Verdict: Approve
Commit: 3040ebcc08258a8e2ebb373be302da0fb067979f

# Five-Axis Code Review (Round 2): Mandatory Pre-Workflow Cleanup (#38)

Reviewed commits `7672640cc060bf55723bf9ed19ea95c914b680ca..3040ebcc08258a8e2ebb373be302da0fb067979f` (`fa65527`, `4cb7266`, `309ca69`, `0fe3fd0`, `052a05a`, plus workflow checkpoints) against round 1's `tasks/review.md`, `SPEC.md`, and `tasks/triage.md` (Route: `feature`, Review focus: `correctness, architecture, security`). Checkout verified clean (`git status --short` empty) at `3040ebcc08258a8e2ebb373be302da0fb067979f`.

## Summary

All three Required findings from round 1 are cleanly resolved, covered by targeted regression tests, and introduce no new Critical or Required issues across correctness, readability, architecture, security, or performance. No existing tests were deleted, skipped, or loosened.

---

## Resolution of Round 1 Required Findings

1. **Resolved — Performance (N+1 provenance lookup):** Fixed in `fa65527`.
   - `RunSummaryStore::origins` (`lib/components/fabro-store/src/run_summary_store.rs:57-62`, `275-301`) joins `runs` with `platform_records` (`kind = 'run.created'`) and binds the run IDs as a single JSON array (`WHERE runs.id IN (SELECT value FROM json_each(?))`), avoiding both N+1 queries and SQLite's bind-variable limit.
   - `ProvenanceIndex::runs` (`lib/components/fabro-petri/src/cleanup/provenance.rs:51`, `85-134`, `169-192`) batch-loads all candidate producer origins in one store call, caches `project_of` per target (avoiding repeated `fs::canonicalize` syscalls), and indexes outputs by path (`HashMap<&str, Vec<_>>`) for O(|files| + |outputs|) matching.
   - `RunStatusKind::is_terminal` (`lib/foundation/fabro-types/src/status.rs:39-41`, `87`) centralizes terminal-status logic.
   - Verified by `cleanup::provenance::tests::the_reads_of_a_lookup_do_not_grow_with_the_producers` and `a_run_without_a_row_or_a_target_is_no_producer`.

2. **Resolved — Correctness / Security (Git boolean values for `core.sparseCheckout`):** Fixed in `4cb7266`.
   - `enter_sparse_mode` (`lib/components/fabro-petri/src/cleanup/isolation.rs:197-212`) delegates parsing to `git config --type=bool --default=false --get core.sparseCheckout` (after `require_reappearing_files` enforces Git ≥ 2.36), handling `"true"`, `"1"`, `"yes"`, `"on"` (case-insensitive), and valueless keys, and failing closed on malformed boolean config values.
   - Verified by `cleanup::isolation::tests::a_project_with_its_own_sparse_checkout_is_left_alone` (expanded from 1 form to 5 forms) and `a_sparse_checkout_turned_off_does_not_stop_the_hiding`.

3. **Resolved — Correctness (Redacted path probed on partial failure and `released_of`):** Fixed in `309ca69` and `0fe3fd0`.
   - `cleanup::decide` (`lib/components/fabro-petri/src/cleanup/mod.rs:71-79`) zips `CleanupReason::Stale` entries with `decision.stale` (which `classify::classify` builds in strict 1:1 order, `lib/components/fabro-petri/src/cleanup/classify.rs:38-40`, `78-96`) and probes the unredacted workspace path.
   - `temporary_path::check` (`lib/foundation/fabro-types/src/settings/run.rs:2026-2029`, `2060-2062`) rejects secret-like declared paths with `TemporaryPathError::SecretLike` without echoing the path in `ResolveError::Invalid` (`lib/foundation/fabro-config/src/resolve/run.rs:721-728`), and `cleanup::inventory::tests::redaction_leaves_every_known_path_as_it_is` enforces the same invariant on `KNOWN_PATHS`, keeping `released_of` (`lib/components/fabro-petri/src/hooks.rs:1945-1956`) exact.
   - Documentation updated in `docs/public/execution/run-configuration.mdx:563`.
   - Verified by `cleanup::tests::a_failed_removal_is_not_recorded_as_done_for_a_redacted_path`, `tests::resolve_run::rejects_a_temporary_output_named_like_a_secret`, and `cleanup::inventory::tests::redaction_leaves_every_known_path_as_it_is`.

---

## Findings (Commits Since `7672640`)

### Critical

None.

### Required

None.

### Optional

None.

### Nits

None.

---

## Five-Axis Assessment (Delta `7672640..3040ebc`)

- **Correctness:** All three round-1 defects are fixed with exact invariants (`decision.stale` 1:1 with `CleanupReason::Stale`, Git's native `--type=bool --default=false` config evaluation, and `json_extract(created.record_json, '$.spec.target')` matching `PlatformRecord::RunCreated`'s tagged JSON shape). Verified locally on `3040ebc`: `fabro-petri::cleanup` (23 passed), `fabro-config` temporary tests (3 passed), `fabro-store::run_summary_store` (10 passed), and full workspace suite (4,582 passed) in `tasks/verify.md`.
- **Readability:** Minimal, focused diffs with clear doc comments explaining invariants (`SELECT_RUN_ORIGINS_SQL`, `enter_sparse_mode`, `Classification.stale`, `released_of`).
- **Architecture:** Clean crate boundaries; `fabro-types` → `fabro-redact` is acyclic (`fabro-redact` has no dependency on `fabro-types`), and `RunOrigin` is cleanly exported from `fabro-store`.
- **Security:** `SELECT_RUN_ORIGINS_SQL` is fully parameterized; `TemporaryPathError::SecretLike` rejects secret-like temporary paths without echoing the secret; invalid `core.sparseCheckout` boolean values fail closed via `IsolationError::Git`.
- **Performance:** Provenance lookup now executes a constant number of store reads regardless of producer count (2 `runs` calls: asking run + batched producers) and O(|files| + |outputs|) in-memory matching.

---

## Acknowledged (Accepted at Verification Gate)

Per `tasks/verify.md` and `tasks/fix-rounds.md`, the following open points were accepted by the human at `verify_gate` and are not raised as Required:

- Pre-existing formatting drift in `lib/apps/fabro-server/src/serve.rs`, `lib/apps/fabro-server/src/workflow_catalog.rs`, and `lib/components/fabro-store/src/run_summary_store.rs:757,1209` (lines unchanged from `main`).
- Pre-existing Clippy `absolute_paths` errors in `lib/apps/fabro-server/src/server/handler/workflows.rs` (6) and `lib/apps/fabro-server/src/workflow_catalog.rs:181` (1) (no diff against `main`).
- Pre-existing rustdoc private intra-doc link warning (`FOLD_VERSION`) in `lib/components/fabro-petri/src/projection/mod.rs:161` (same on `main`).
- Unverifiable in this sandbox: live GitHub target over a real server, Daytona, live LLM agents, PostgreSQL/macOS/musl CI jobs.
- Merge-time repository decision: if this run's `tasks/*.md` files merge to `main`, the first run on updated Fabro will block with `no_provenance` until removed.
- Network dependency in `stale_outputs_are_hidden_inside_a_docker_container` (`lib/components/fabro-petri/tests/cleanup.rs:804-836`), which clones a public GitHub repository.
- API retry verified via an earlier real server run rather than an automated test.
