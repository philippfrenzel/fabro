# ADR-0001: Mandatory Pre-Workflow Workspace Cleanup and Provenance Model

## Status
Accepted

## Date
2026-12-25

## Context
Source issue: #38 (*Add mandatory pre-workflow cleanup for stale plans and TODO artifacts*).

When multiple issues are worked sequentially in the same repository or workspace, earlier runs leave handover files behind (such as `tasks/plan.md`, `tasks/todo.md`, `tasks/verify.md`, `tasks/review.md`, and `tasks/ship/*`). Previously, cleanup relied on ad-hoc `rm` commands in individual workflow scripts (for example `.fabro/workflows/agent-skills/workflow.fabro` and `.fabro/workflows/agent-skills/prompts/docs.md`). That approach had three flaws:

1. Custom graphs without a `setup` node skipped cleanup entirely, allowing a new run to read an earlier issue's plan or TODO list.
2. Blind file deletion could remove uncommitted user edits, tracked project documentation, or outputs of another still-active run, and produced deletion diffs when files were tracked.
3. No durable audit trail recorded why a file was removed, kept, or rejected.

Requirements from the spec, plan and questions of issue #38 (`SPEC.md`, `tasks/plan.md` and `tasks/questions.md` at commit `ff5eab8`) establish that cleanup must be a mandatory precondition before any workflow node executes, must never rely on filenames, ages, or issue numbers alone to justify removing a file, must preserve prior versions in artifact storage, and must fail closed without commits or pushes whenever any candidate is unclear or unsafe.

Three open questions were settled by approving the spec and plan with their default answers: Q1, how Fabro proves that a file is an earlier run's output; Q2, whether a fresh run may start with unrelated uncommitted changes; Q3, whether an API `retry` takes over the origin run's planning. The decision below names the chosen answer (A) and the alternatives section the rejected one (B).

## Decision

1. **Enforce cleanup at two engine-lifecycle boundaries (`lib/components/fabro-petri/src/hooks.rs`, `lib/components/fabro-petri/src/cleanup/`):**
   - For Git and empty targets, run `cleanup::decide` inside `FabroHooks::scope_acquired` after workspace restore and source checkout.
   - For fresh local folder targets, defer cleanup until `FabroHooks::prepare_result` of the root `start` stage (before its checkpoint), because Petri clones the folder's `HEAD` inside the `start` node (`attractor/steps/src/checkout.rs`) rather than at `scope_acquired`. The resulting `workspace.cleanup` record carries the `start` stage's `StagePosition` so the run stream orders it after `start` regardless of clock skew.
   - Any unclear entry, unsafe path (symlink, non-regular file, traversal), or store/isolation error calls `block_run`, cancelling the Petri run and ending it with failure class `cleanup_blocked` before any working node executes, routes, commits, or pushes.

2. **Prove provenance with a run-scoped manifest in artifact and platform storage (Q1 = A):**
   - Define the candidate set in `cleanup::inventory` as the exact `KNOWN_PATHS` list (`tasks/{plan,todo,questions,answers,triage,verify,review,fix-rounds,adr,docs,pr-body}.md`, `tasks/ship/{security-auditor,test-engineer}.md`) plus exact relative paths configured in `[run.artifacts] temporary`.
   - Validate `[run.artifacts] temporary` in `fabro_types::settings::run::temporary_path::check`, rejecting globs, template variables, `.`, `..`, `.git`, backslashes, protected paths (specs, ADR directories, `.fabro/`, `.claude/`, `AGENTS.md`, `CLAUDE.md`), and secret-like path names.
   - After each stage transition (`FabroHooks::register_outputs`), write any newly created or changed candidate file (excluding the workspace's initial baseline) to `ArtifactStore` and append a `planning.output` `PlatformRecord` carrying `path`, SHA-256 `fingerprint`, `bytes`, `purpose`, optional `issue`, `execution`, `firing`, and `attempt`.
   - Expose `POST /api/v1/runs/{id}/petri/planning-provenance` (`PROVENANCE_FILE_LIMIT = 1000`, worker-scoped auth via `RequireWorkerRunScoped`). The server derives the project from the asking run's stored `RunCreated` target (GitHub slug or canonicalized local folder path; runs with no target have no project and match nothing) via `RunSummaryStore::origins`, checks `RunStatusKind::is_terminal`, and verifies artifact availability.
   - Persist one `workspace.cleanup` `PlatformRecord` per workspace (`outcome: cleared | blocked`, `removed`, `kept`, `unclear`, and redacted `entries` with `category`, `reason`, `source_run`, `fingerprint`). A file is classified `Stale` only when every claiming run of the same project has ended and at least one still holds that exact version in artifact storage.

3. **Block fresh runs on any uncommitted change (Q2 = A) and preserve per-run lifecycle boundaries (Q3 = A):**
   - Fresh runs block with `CleanupReason::UncommittedChanges` on any uncommitted change—reading the live source folder (read-only) for local folder targets and the workspace repository otherwise.
   - Resumed runs read their settled `workspace.cleanup` record and preserve their active planning and baseline (runs with checkpoints predating `workspace.cleanup` resume without the new check). Forks preserve the selected checkpoint's planning. API `retry` creates a new `RunId` and starts fresh, re-running cleanup.
   - Remove `rm` deletions under `tasks/` from `.fabro/workflows/agent-skills/workflow.fabro` and `prompts/docs.md`, enforced by `.fabro/workflows/check-triage-routing.sh`.

## Alternatives Considered

### Ad-hoc deletion in workflow `setup` scripts or prompts
- **Pros:** Requires no engine hooks, server endpoint, or platform records.
- **Cons:** Bypassed by custom graphs without a `setup` stage, deletes files blindly without provenance checks, creates Git deletion diffs on tracked files, and leaves no structured audit record.
- **Rejected:** Violates the mandatory, auditable, non-destructive requirements of issue #38.

### Filename, timestamp, or issue-number heuristics
- **Pros:** Works on legacy repositories without prior tracking records.
- **Cons:** Cannot distinguish an unmodified generated plan from user-edited notes, an active run's files, or permanent files placed at handover paths.
- **Rejected:** Unsafe for automated isolation.

### Q1 Option B: Only clean paths explicitly declared in each repository
- **Pros:** Explicit per-repository opt-in before anything can be hidden.
- **Cons:** Built-in Fabro handover paths (`tasks/plan.md`, `tasks/todo.md`, etc.) would block every subsequent run unless every repository duplicated configuration.
- **Rejected:** Fabro's own `planning.output` manifest already proves authorship for standard handover paths while `[run.artifacts] temporary` extends it cleanly.

### Q2 Option B: Allow dirty working trees when changes appear outside planning paths
- **Pros:** Avoids blocking local development when unrelated files are modified.
- **Cons:** Leaves ambiguous state in fresh runs and risks mixing unrelated uncommitted changes into checkpoints (or hiding uncommitted source-folder edits that Petri's `HEAD` clone omits).
- **Rejected:** Fresh runs require a clean tree for deterministic execution.

### Q3 Option B: Carry over the origin run's planning context on API `retry`
- **Pros:** Avoids re-generating plans after a failed run is retried via the API.
- **Cons:** Conflates `retry` (new `RunId` starting from the saved spec) with `resume` (same `RunId`), and risks reviving stale or flawed planning state.
- **Rejected:** `resume` and `fork` preserve planning; `retry` starts fresh.

### Single `scope_acquired` hook point only
- **Pros:** One uniform call site for all targets.
- **Cons:** For local folder targets, Petri clones the folder inside the root `start` node (`attractor/steps/src/checkout.rs`), so `scope_acquired` observes an empty workspace and cannot check the repository.
- **Rejected:** Local folder targets require checking after `start` clones and before `start` commits its checkpoint.

## Consequences

- **New public contracts:** `POST /api/v1/runs/{id}/petri/planning-provenance` in `docs/public/api-reference/fabro-api.yaml`, `workspace.cleanup` and `planning.output` in `PlatformRecord` / `RunStreamItem`, `[run.artifacts] temporary` in run configuration, and failure class `cleanup_blocked`.
- **No database migration or new external dependency:** Uses existing `platform_records`, `runs`, `ArtifactStore`, and workspace-internal `fabro-redact`.
- **First-run upgrade impact:** Repositories that already committed `tasks/*.md` files before this change lack `planning.output` records and will block with `no_provenance` on their first run until those files are moved or removed from the starting branch.
- **Documented boundaries (`docs/public/execution/checkpoints.mdx`):** `[[run.hooks]]` running on sandbox readiness execute before cleanup; files over the artifact size limit or from deleted runs cannot be proven stale and block; and a run interrupted between committing a handover file and appending `planning.output` leaves that file without provenance so the next run blocks safely.
