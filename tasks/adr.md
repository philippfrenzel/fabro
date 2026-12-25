ADR: needed

## Criteria that apply

- **3. Interfaces:**
  - New HTTP endpoint `POST /api/v1/runs/{id}/petri/planning-provenance` (`lookupPetriPlanningProvenance`, `PlanningFile`, `PlanningProvenanceRequest`, `PlanningProducer`, `PlanningFileProvenance`, `PlanningProvenanceResponse`) in `docs/public/api-reference/fabro-api.yaml`, `lib/foundation/fabro-types/src/planning.rs`, `lib/foundation/fabro-api/build.rs`, `lib/apps/fabro-server/src/server/handler/petri.rs`, and `lib/packages/fabro-api-client/`.
  - New public `PlatformRecord` / `RunStreamItem` kinds `workspace.cleanup` (`WorkspaceCleanupRecord`) and `planning.output` (`PlanningOutputRecord`) in `lib/components/fabro-store/src/platform_records.rs`, `docs/public/api-reference/fabro-api.yaml`, `docs/internal/events-strategy.md`, and `lib/apps/fabro-cli/src/commands/run/petri_stream.rs`, plus failure class `cleanup_blocked` in `lib/components/fabro-petri/src/cleanup/mod.rs` and `docs/public/execution/failures.mdx`.
  - New configuration field `[run.artifacts] temporary` in `lib/foundation/fabro-types/src/settings/run.rs`, `lib/foundation/fabro-config/src/layers/run.rs`, `lib/foundation/fabro-config/src/resolve/run.rs`, and `docs/public/execution/run-configuration.mdx`.
- **4. Security and privacy:**
  - Worker-scoped authorization (`RequireWorkerRunScoped`) on `POST /api/v1/runs/{id}/petri/planning-provenance`, deriving the project server-side from the asking run's stored `RunCreated` target rather than trusting client input (`lib/apps/fabro-server/src/server/handler/petri.rs`, `lib/components/fabro-petri/src/cleanup/provenance.rs`).
  - No-symlink / traversal-safe file operations (`lib/components/fabro-petri/src/cleanup/files.rs`), rejection of secret-like declared temporary paths (`TemporaryPathError::SecretLike` in `lib/foundation/fabro-types/src/settings/run.rs`), and redaction of paths and errors in `workspace.cleanup` records and logs (`cleanup::safe` via `fabro-redact` in `lib/components/fabro-petri/src/cleanup/mod.rs`).
- **6. Structure:**
  - New mandatory pre-workflow cleanup module (`lib/components/fabro-petri/src/cleanup/`) integrated into `FabroHooks` (`lib/components/fabro-petri/src/hooks.rs`) at two lifecycle boundaries: `scope_acquired` for Git/empty targets, and `prepare_result` of the root `start` stage (before its checkpoint) for fresh local folder targets, failing closed with `cleanup_blocked` before any node works, commits, or pushes.
  - Per-workspace Git sparse-checkout + `skip-worktree` isolation in `lib/components/fabro-petri/src/cleanup/isolation.rs` and `lib/components/fabro-petri/src/checkpoint.rs` (`git add --sparse` when `fabro.cleanupSparse` is set), renewed before every node attempt (`FabroHooks::before_attempt`).
- **8. Trade-off:**
  - Provenance model (Q1 = A): run-scoped `planning.output` manifest + SHA-256 fingerprints in `ArtifactStore` over known handover paths and `[run.artifacts] temporary` instead of filename/age heuristics or per-repo opt-in only (`tasks/questions.md`, `SPEC.md`, `tasks/plan.md`).
  - Dirty-tree policy (Q2 = A): block fresh runs on any uncommitted change, including unrelated changes in local source folders.
  - Retry vs. resume/fork semantics (Q3 = A): `resume` and `fork` preserve planning and `workspace.cleanup` decisions, while API `retry` (new `RunId`) starts fresh and re-runs cleanup.
  - Git isolation via `core.sparseCheckout = true` (`/*`) + `--skip-worktree` + Git >= 2.36 instead of `--skip-worktree` alone (which drops new files at hidden paths), `git rm` deletion commits, or unconditionally blocking all tracked stale files.

## ADRs written

- `docs/decisions/0001-mandatory-pre-workflow-workspace-cleanup.md`
- `docs/decisions/0002-isolate-versioned-handover-files-with-sparse-checkout.md`
