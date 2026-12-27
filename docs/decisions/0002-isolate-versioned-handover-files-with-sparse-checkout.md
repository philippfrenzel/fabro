# ADR-0002: Isolate Versioned Stale Handover Files via Sparse Checkout and skip-worktree

## Status
Accepted

## Date
2026-12-25

## Context
Source issue: #38 (*Add mandatory pre-workflow cleanup for stale plans and TODO artifacts*).

Fabro workflows frequently commit handover files (such as `tasks/plan.md` and `tasks/todo.md`) into run checkpoint commits. When a subsequent run starts from a branch that still contains those committed files, mandatory pre-workflow cleanup (ADR-0001) must remove them from the working tree so the new run does not read stale instructions.

However, the spec of issue #38 (`SPEC.md` at commit `ff5eab8`, Verhalten 4) requires isolating versioned stale files **without** creating a deletion diff in the project's Git history, while still allowing the new run to write and commit its own new files at those exact paths (for example, a fresh `tasks/plan.md`).

Testing during planning (`tasks/plan.md`, Finding 3, verified with Git 2.43) showed that setting Git's `skip-worktree` bit alone causes `git add` and `git status` to silently ignore newly created files at the same path, which would silently drop the new run's planning artifacts from checkpoints.

## Decision

Isolate tracked stale handover files in the run's workspace (`lib/components/fabro-petri/src/cleanup/isolation.rs`, `lib/components/fabro-petri/src/checkpoint.rs`) using `core.sparseCheckout` combined with `--skip-worktree`:

1. **Require Git 2.36 or newer** in the workspace (`require_reappearing_files`). Under Git >= 2.36 in sparse-checkout mode, writing a new file at a `skip-worktree` path causes Git to drop the bit and track the new content normally. Older Git versions fail with `IsolationError::GitTooOld` (`CleanupReason::CheckFailed`).
2. **Never overwrite an existing project sparse-checkout configuration.** `enter_sparse_mode` inspects `git config --type=bool --default=false --get core.sparseCheckout` and the Fabro marker key `fabro.cleanupSparse`. If `core.sparseCheckout` is enabled without `fabro.cleanupSparse`, isolation fails closed with `IsolationError::SparseCheckoutInUse` (`CleanupReason::SparseCheckout`) without touching the repository.
3. **Enable non-cone sparse checkout with all paths included:** Write `/*\n` to `info/sparse-checkout` and set `fabro.cleanupSparse = true`, `core.sparseCheckout = true`, and `core.sparseCheckoutCone = false`.
4. **Hide each tracked stale file atomically:** Set `--skip-worktree` via `git update-index`, re-verify the file's SHA-256 fingerprint, and remove the working-tree file without following symlinks (`files::remove_unchanged`), rolling back `--skip-worktree` if removal fails.
5. **Pass `--sparse` to `git add -A` in `RunWorkspaces::commit_stage`** (`checkpoint.rs`) whenever `fabro.cleanupSparse` is set, because Git refuses `.` when it matches only sparse-hidden entries (and omit `--sparse` elsewhere so Git < 2.34 workspaces without hidden files are unaffected).
6. **Renew isolation before every node attempt:** Because `git reset --hard` and `git checkout` restore `skip-worktree` files to the working tree, `FabroHooks::before_attempt` calls `cleanup::renew` (and `scope_acquired` calls `hide_again` after `restore` on resume) to re-hide any hidden file that reappeared with its exact stale fingerprint, while leaving modified content intact as the current run's output.
7. **Never modify the user's source folder:** All sparse-checkout and `skip-worktree` changes occur strictly inside the run's isolated workspace.

## Alternatives Considered

### `skip-worktree` alone (without `core.sparseCheckout`)
- **Pros:** No changes to `core.sparseCheckout`, `info/sparse-checkout`, or `git add`.
- **Cons:** When the new run writes a fresh file at a hidden path (e.g., `tasks/plan.md`), `git add` and `git status` ignore it, causing the new plan to be omitted from checkpoint commits and remote pushes.
- **Rejected:** Loses new run artifacts at standard handover paths.

### Commit a `git rm` deletion in the run's branch
- **Pros:** Works on all Git versions and does not conflict with existing sparse-checkout setups.
- **Cons:** Introduces deletion diffs for earlier runs' files in the run branch and pull request, polluting project history and violating the spec of issue #38 (Verhalten 4).
- **Rejected:** Breaks the zero-delete-diff isolation requirement.

### Block unconditionally whenever any stale handover file is tracked in Git
- **Pros:** Eliminates all Git index/sparse-checkout logic.
- **Cons:** Any workflow that commits `tasks/*.md` in its checkpoints would block the very next run on the same branch until someone manually removed those files in a separate commit.
- **Rejected:** Defeats automatic isolation of Fabro-produced tracked handover files (kept only as a contingency if sparse isolation had failed).

## Consequences

- **Clean working tree and clean project diff:** Tracked stale handover files stay invisible to the new run's working tree and unchanged in checkpoint commits, while new files written at the same paths are tracked and committed normally.
- **Git version floor:** Workspaces with tracked stale files require Git >= 2.36; older Git versions block before any node runs.
- **Incompatible with pre-existing sparse checkout:** Repositories that already configure `core.sparseCheckout` cannot hide tracked stale files and block with `CleanupReason::SparseCheckout` so user sparse patterns are never overwritten.
- **Intra-node Git commands:** If an agent executes `git checkout` or `git reset` inside a stage, hidden files temporarily reappear until `before_attempt` re-hides them before the next stage begins.
