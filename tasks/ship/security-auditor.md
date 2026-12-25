## Security Audit Report

**Scope:** Commits `main..HEAD` (`59d6ce8..de5d45a`, Issue #38 — mandatory pre-workflow workspace cleanup, provenance tracking, sparse-checkout/skip-worktree isolation, and `POST /api/v1/runs/{id}/petri/planning-provenance`).

### Summary
- Critical: 0
- High: 0
- Medium: 4
- Low: 2
- Info: 1

### Trust Boundaries & STRIDE Threat Model

| Trust Boundary | Untrusted Input / Actor | Primary STRIDE Risks | Controls Observed |
|---|---|---|---|
| **1. Worker HTTP API → Fabro Server** (`POST /runs/{id}/petri/planning-provenance`, `POST /runs/{id}/petri/platform-records`) | Compromised or prompt-injected worker holding a run-scoped worker JWT (`RequireWorkerRunScoped`) | **Tampering** (forged `planning.output` / `workspace.cleanup` records), **DoS** (amplified object-store reads & full table scans), **Info Disclosure** (cross-project probing) | Strict run-scoped JWT (`require_worker_for_run`), server-derived project identity from first `run.created` record (`ORDER BY runs.id, created.seq`), parameterized SQL (`json_each`), `PROVENANCE_FILE_LIMIT = 1000`. Gaps: no server-side validation on `planning.output` paths, no deduplication/memoization in `archived` checks. |
| **2. Workspace / Prompt-Injected Stage → Fabro Worker Hooks** (`cleanup/files.rs`, `cleanup/isolation.rs`, `hooks.rs`, `checkpoint.rs`) | Untrusted repo contents or an LLM agent compromised via prompt injection (OWASP LLM01) modifying workspace files or `.git/` before `before_attempt` (`renew_isolation`) or `reveal` | **Tampering / EoP** (symlink & `gitdir` redirection in `write_patterns`, TOCTOU symlink race in `remove_unchanged` / `probe_host`, Git config filter execution in `reveal` / `changed_paths`) | `is_plain_relative`, component-wise `symlink_metadata` / `PROBE_SCRIPT`, `core.hooksPath=/dev/null`, `core.fsmonitor=false` in `changed_paths`, `--literal-pathspecs` and `--` separators, fail-closed `core.sparseCheckout` boolean check. Gaps: `write_patterns` follows symlinks/external `gitdir`, TOCTOU window in `files.rs`, `core.fsmonitor`/`filter.*` not disabled in `isolation.rs`. |
| **3. Workflow Config → Cleanup Inventory** (`[run.artifacts] temporary`) | Workflow author or untrusted repository config declaring `temporary` paths | **Tampering** (declaring protected files or traversal paths), **Info Disclosure** (secret-like path names entering durable records) | `temporary_path::check` rejects globs, variables, `..`, `.git`, protected directories/files (`.fabro`, `.claude`, `adr`/`adrs`, `spec`/`specs`, `AGENTS.md`, `CLAUDE.md`, `SPEC.md`), and secret-like strings via `fabro_redact::redact_string` without echoing the rejected path. Declaration alone never grants deletion without matching provenance. |
| **4. Workspace Filenames & Hook Errors → CLI / Run Stream** (`petri_stream.rs`, `cleanup/mod.rs`, `hooks.rs`) | Crafted filenames in a dirty repository or Git stderr | **Spoofing / Terminal Injection** (ANSI escape sequences in CLI output), **Info Disclosure** (raw Git stderr in failure reason) | `cleanup::safe` (`fabro_redact::redact_string`) applied to recorded paths, logs, and blocked messages; `CleanupEntry` stores SHA-256 fingerprints rather than contents. Gaps: control characters (`\x1b`, `\r`) not escaped in CLI/message formatting; raw error chain surfaced in `hide_again`. |

### Dependency & Supply-Chain Review
- **Rust (`Cargo.lock`, `lib/components/fabro-petri/Cargo.toml`, `lib/foundation/fabro-types/Cargo.toml`):** No external crates were added or upgraded. The only `Cargo.lock` change is wiring the existing internal workspace crate `fabro-redact` into `fabro-petri` and `fabro-types`. No new CVE exposure introduced.
- **TypeScript (`apps/fabro-web`, `lib/packages/fabro-api-client`):** No `package.json` or lockfile changes; only generated OpenAPI client methods/models and one unit test (`apps/fabro-web/app/lib/petri-stream.test.ts`) were updated.
- **Workflow setup script (`.fabro/workflows/agent-skills/workflow.fabro`):** Removes destructive `rm -f tasks/...` and `rm -rf tasks/ship` commands and retains full 40-character commit SHA pinning (`PIN=57d90c8b288b6d87787e6451f24af6e095ef4488`) for `addyosmani/agent-skills.git`.

---

### Findings

#### [MEDIUM] Resource Exhaustion & Tokio Executor Starvation in Planning Provenance Endpoint
- **Location:** `lib/apps/fabro-server/src/server/handler/petri.rs:349-383`, `lib/components/fabro-petri/src/cleanup/provenance.rs:77-135, 194-197`, `lib/components/fabro-store/src/artifact_store.rs:120-122, 142-148`, `lib/components/fabro-store/src/platform_records.rs:845-866`, `lib/foundation/fabro-db/sqlx-migrations/2026091801_petri_projection.sql:22-23`
- **Category:** OWASP API4:2023 (Unrestricted Resource Consumption) / CWE-400
- **Description:**
  1. `planning_provenance` accepts up to `PROVENANCE_FILE_LIMIT = 1000` `PlanningFile` entries without deduplicating `(path, fingerprint)`.
  2. For every entry in `request.files` and every matching producer run, `Provenance::lookup` (`provenance.rs:126`) calls `self.archived(producer, &output.fingerprint).await?` without per-request memoization.
  3. `StoreProvenance::archived` (`provenance.rs:194-197`) downloads the entire artifact object (up to 10 MiB) into memory via `artifacts.get_capture(run_id, hash)` and hashes it synchronously with `BlobHash::new(&content)` directly on the Tokio async worker thread (unlike `put_capture`, which offloads hashing to `spawn_blocking`).
  4. `PlatformRecordStore::planning_outputs` (`platform_records.rs:845-866`) queries `WHERE kind = 'planning.output' AND json_extract(record_json, '$.path') IN (...)`, while the only index on `platform_records` is `(run_id, kind, seq)`, forcing a full table scan across all runs' platform records on every call.
- **Impact:** A compromised worker (holding a valid run-scoped JWT) can submit 1,000 duplicate `(path, fingerprint)` items referencing a large (up to 10 MiB) historical temporary output produced by `N` runs, causing `1,000 × N` full object-store reads (tens of GB of memory/network I/O) and synchronous SHA-256 computations on the Tokio runtime per HTTP request, degrading or stalling the shared `fabro-server`.
- **Recommendation:**
  1. Memoize `archived(producer, fingerprint)` in a `HashMap<(RunId, BlobHash), bool>` within `Provenance::lookup` (and/or deduplicate unique `(path, fingerprint)` lookups before building the ordered response).
  2. Offload `BlobHash::new(&content)` in `StoreProvenance::archived` to `tokio::task::spawn_blocking` (or verify existence via `object_store::head` if capture immutability/integrity on write via `put_capture` is sufficient for existence checks, keeping streaming hash verification off the async executor if re-hashing is required).
  3. Add a partial SQLite index on `platform_records(kind)` (or `(kind, json_extract(record_json, '$.path')) WHERE kind = 'planning.output'`) in a follow-up migration to avoid full table scans.
  ```rust
  let mut archived_cache: HashMap<(RunId, BlobHash), bool> = HashMap::new();
  // inside loop:
  let key = (*producer, output.fingerprint);
  let archived = if let Some(&cached) = archived_cache.get(&key) {
      cached
  } else {
      let ok = self.archived(producer, &output.fingerprint).await?;
      archived_cache.insert(key, ok);
      ok
  };
  ```

#### [MEDIUM] Symlink & External `gitdir` File-Overwrite Vulnerability in `isolation::write_patterns`
- **Location:** `lib/components/fabro-petri/src/cleanup/isolation.rs:194-259`, `lib/components/fabro-petri/src/hooks.rs:1971-1979`
- **Category:** OWASP A01:2021 (Broken Access Control) / OWASP LLM01 → LLM06 (Prompt Injection to Excessive Agency) / CWE-59, CWE-22
- **Description:** `enter_sparse_mode` reads `git rev-parse --git-path info/sparse-checkout` and passes the result directly to `write_patterns(site, &patterns)`:
  - On `Site::Host(root)` (`isolation.rs:232-240`), `root.join(path)` silently discards `root` if `patterns` is an absolute path (for example, when `.git` is a gitfile pointing to `gitdir: /path/outside/workspace`), creates parent directories with `fs::create_dir_all`, and follows symlinks via `fs::write(path, "/*\n")`.
  - On `Site::Sandbox(env)` (`isolation.rs:241-258`), `mkdir -p "$(dirname "$1")" && printf '/*\n' > "$1"` similarly follows a symlink at `info/sparse-checkout` or its parent directories.
  - Because `FabroHooks::before_attempt` (`hooks.rs:1972`) calls `renew_isolation` → `cleanup::renew` → `isolation::hide` → `enter_sparse_mode` before every subsequent stage attempt whenever any stale file was hidden initially, an untrusted repository or a prompt-injected stage that replaces `.git/info/sparse-checkout` with a symlink (or rewrites `.git` to an external `gitdir`) and restores the stale file's bytes causes the Fabro worker process to overwrite arbitrary writable files with `/*\n`.
  - Additionally, `enter_sparse_mode` (`isolation.rs:208-211`) checks `ours.is_none()` on `config_value(..., MARKER)` rather than evaluating `fabro.cleanupSparse` as a Git boolean (`--type=bool`), so an explicit `fabro.cleanupSparse = false` is misclassified as enabled by Fabro.
- **Impact:** Arbitrary file truncation/overwrite (`/*\n`) on the host (for host workspaces where agent tool permissions are narrower than the worker process) or inside the sandbox, violating the workspace containment and no-symlink guarantees enforced in `cleanup/files.rs`.
- **Recommendation:**
  1. Require `patterns` to resolve strictly within the workspace's own `.git` directory (reject absolute paths outside the canonical workspace root and reject `..` traversal) and verify that neither `.git`, `.git/info`, nor `.git/info/sparse-checkout` is a symlink before writing. On Unix host sites, open the target with `O_NOFOLLOW` (`OpenOptionsExt::custom_flags(libc::O_NOFOLLOW)`) or write to a temp file in `.git/info` and atomically rename after `symlink_metadata` verification.
  2. Read `MARKER` with `git config --type=bool --default=false --get fabro.cleanupSparse` and check `ours == "true"`, matching the `core.sparseCheckout` handling fixed in `4cb7266`.

#### [MEDIUM] Unvalidated `PlanningOutput` and `WorkspaceCleanup` Ingestion via `append_platform_record`
- **Location:** `lib/apps/fabro-server/src/server/handler/petri.rs:269-302`, `lib/components/fabro-petri/src/projection/platform.rs:130-158`
- **Category:** OWASP A04:2021 (Insecure Design) / A08:2021 (Software and Data Integrity Failures) / CWE-20
- **Description:** `POST /api/v1/runs/{id}/petri/platform-records` (`append_platform_record`) deserializes any `PlatformRecord` variant and persists it without server-side validation of the new Issue #38 record types:
  1. `PlatformRecord::PlanningOutput`: `record.path` is not validated against `temporary_path::check` / `KNOWN_PATHS` or the run's declared `[run.artifacts] temporary` list, nor is `is_plain_relative` or secret-path redaction enforced server-side.
  2. `PlatformRecord::WorkspaceCleanup`: `entries[].path` is persisted verbatim without server-side redaction or length/count validation.
  3. Because `StoreProvenance` treats every terminal run's `planning.output` records in the same project as authoritative provenance, any compromised worker (or leaked run-scoped worker token) on project `P` can upload the bytes of an existing human-authored file at a candidate path (`tasks/plan.md` or a declared temporary path) via `PUT /runs/{id}/artifacts/content/{digest}` and append a `PlanningOutput` record claiming authorship. Once that run terminates (even if failed or unmerged), subsequent runs on project `P` will classify that human-authored file as stale and hide/remove it instead of blocking.
  4. Arbitrary `PlanningOutput.path` values are also folded into `projection.artifacts` (`platform.rs:149-157`) and exposed by `GET /runs/{id}/artifacts` (artifact downloads safely re-validate via `ArtifactStore::validate_relative_path`, preventing Zip Slip).
- **Impact:** Provenance poisoning across runs of the same project (causing silent hiding/removal of human-authored handover files on future runs) and injection of unvalidated/unredacted paths into durable platform records and artifact listings.
- **Recommendation:** Validate `PlatformRecord::PlanningOutput` server-side in `append_platform_record`:
  1. Verify `record.path` is in `KNOWN_PATHS` or in the run's stored `spec.settings.run.artifacts.temporary` (and passes `is_plain_relative` / `temporary_path::check`), rejecting anything else with `400 Bad Request`.
  2. Apply `fabro_redact::redact_string` (or reject secret-like paths) on `WorkspaceCleanupRecord.entries[].path` at the server boundary.
  3. Consider verifying that the artifact capture `(id, record.fingerprint)` already exists in `state.artifact_store` before accepting a `PlanningOutput` record.

#### [MEDIUM] TOCTOU Symlink and Content Race in `files::probe_host` and `files::remove_unchanged`
- **Location:** `lib/components/fabro-petri/src/cleanup/files.rs:85-129`
- **Category:** CWE-367 (Time-of-Check Time-of-Use Race Condition) / CWE-59
- **Description:**
  - `probe_host` (`files.rs:85-110`) walks each path component with `fs::symlink_metadata(&current)` and then calls `fs::read(&current)` in a separate filesystem operation that follows symlinks.
  - `remove_unchanged` (`files.rs:114-129`) calls `probe(site, path)` (which reads up to 10 MiB and hashes SHA-256) and then calls `fs::remove_file(root.join(path))` (on Host) or `rm -f -- "./$1"` (in Sandbox).
  - While `unlink(2)` does not follow a symlink at the final path component, it **does** follow symlinks in parent directory components (`tasks/`). Between `probe()` and `remove_file()` / `rm -f`, a concurrent process (such as a background process left running by a prompt-injected stage before `before_attempt` → `renew_isolation`, or a concurrent local process sharing the host filesystem) can swap a parent directory with a symlink to an external directory—causing deletion of a file outside the workspace—or overwrite the file with new user content after the hash check, causing modified data to be deleted.
- **Impact:** Under a concurrent local/background writer race, arbitrary file read (archived via `register_outputs`) or deletion outside the workspace root, or deletion of modified file content despite hash verification.
- **Recommendation:** On Unix host workspaces, eliminate parent-component symlink traversal using descriptor-relative operations (`openat` with `O_DIRECTORY | O_NOFOLLOW` per parent component, `openat` with `O_NOFOLLOW` + `fstat` for reading, and `unlinkat(parent_fd, leaf, 0)` after verifying `(st_dev, st_ino)` matches the hashed file descriptor—e.g. via `cap-std` or `rustix::fs::openat`/`unlinkat`). In sandboxes, perform the symlink check, hash check, and `unlink` in a single atomic helper invocation rather than separate `sh` / `read_file_limited` / `rm` round-trips.

#### [LOW] Incomplete Git Config Hardening in `isolation::reveal` and `changed_paths`
- **Location:** `lib/components/fabro-petri/src/cleanup/isolation.rs:106-114`, `lib/components/fabro-petri/src/checkpoint.rs:820-850, 922-944`
- **Category:** OWASP A03:2021 (Injection) / OWASP LLM01 → LLM06 / CWE-78
- **Description:** `RunWorkspaces::run_with` (`checkpoint.rs:922-944`) passes `-c core.hooksPath=/dev/null`, `-c commit.gpgsign=false`, and `-c gc.auto=0`, and `changed_paths` (`checkpoint.rs:827`) adds `-c core.fsmonitor=false`. However:
  1. `isolation::reveal` (`isolation.rs:106-114`) invokes `git checkout -q -- <path>` without `-c core.fsmonitor=false`, and `git checkout` also honors repository-local `filter.<driver>.smudge` / `filter.<driver>.process` settings in `.git/config`.
  2. `changed_paths` (`checkpoint.rs:826-850`) executes `git status` directly on `Site::Host(folder)` (a local folder target); if `.git/config` and `.gitattributes` specify a clean/process filter, `git status` can invoke it on the host.
- **Impact:** Requires prior write access to `.git/config` (e.g., an untrusted local repository with pre-configured `.git/config`, or a prompt-injected stage on a host workspace whose tool policy allows file writes inside `work/` while restricting shell execution). In that scenario, modifying `.git/config` can trigger command execution by the Fabro worker process during `reveal`, `renew_isolation`, or `changed_paths`.
- **Recommendation:** Move `-c core.fsmonitor=false` into `RunWorkspaces::run_with` so every Git invocation inherits it, and consider isolating or checking `.git/config` / passing `-c core.attributesFile=/dev/null` (or restoring bytes via `git cat-file blob :path` written directly through `files.rs` instead of `git checkout` in `reveal`, which completely avoids smudge filters and Git working-tree hooks).

#### [LOW] Terminal Escape Sequence Injection in Cleanup Messages & Raw Git Stderr in `hide_again` Failure Reason
- **Location:** `lib/apps/fabro-cli/src/commands/run/petri_stream.rs:1040-1046`, `lib/components/fabro-petri/src/cleanup/mod.rs:119-131`, `lib/components/fabro-petri/src/hooks.rs:1220-1225`, `lib/foundation/fabro-types/src/settings/run.rs:2037`
- **Category:** CWE-150 (Improper Neutralization of Escape, Meta, or Control Sequences) / CWE-209 (Generation of Error Message Containing Sensitive Information)
- **Description:**
  1. `format_cleanup` (`petri_stream.rs:1040-1046`) and `blocked_message` (`cleanup/mod.rs:119-131`) interpolate `entry.path` raw with `{}` rather than escaping control characters (contrast with `hooks.rs:1574`, which explicitly uses `{path:?}` to escape control characters in workspace filenames). While `temporary_path::check` rejects `\0` and `\n`, it allows `\r` and `\x1b` (ESC), and `changed_paths` (`classify.rs:71-76`) reports arbitrary dirty filenames from the repository. A repository containing a filename with ANSI escape sequences can inject terminal control codes when cleanup blocks and streams to a user's CLI.
  2. In `FabroHooks::hide_again` (`hooks.rs:1220-1225`), the full `collect_chain(&error).join(": ")`—which includes up to 512 bytes of raw `git` stderr from `CheckpointError::Command`—is placed into the run's failure message (only high-entropy/gitleaks tokens are redacted by `cleanup::safe`, whereas internal host paths or low-entropy Git details are preserved). By contrast, `cleanup::decide` (`cleanup/mod.rs:67-70`) logs the error chain via `warn!` and records only structured `CleanupReason` variants.
- **Impact:** Crafted filenames in an untrusted repo can spoof or manipulate terminal output when a user attaches to or views a blocked run; `hide_again` failures leak internal host paths / raw Git stderr into run failure reasons.
- **Recommendation:**
  1. Reject ASCII control characters (`ch.is_control()`) in `temporary_path::check` and `is_plain_relative`, and sanitize/escape control characters (e.g., `escape_default()` or stripping C0/C1 controls) in `cleanup::safe` / `format_cleanup` / `blocked_message`.
  2. In `hide_again` (`hooks.rs:1218-1226`), log `cleanup::safe(&collect_chain(&error).join(": "))` with `warn!` and pass a generic, structured reason to `self.block_run(...)` (matching `cleanup::decide`).

#### [INFO] Integration Test Clones Live External GitHub Repository
- **Location:** `lib/components/fabro-petri/tests/cleanup.rs:788-845` (`stale_outputs_are_hidden_inside_a_docker_container`, line 808)
- **Category:** Supply-Chain / Test Determinism Hygiene
- **Description:** `stale_outputs_are_hidden_inside_a_docker_container` fetches `https://github.com/octocat/Hello-World.git` over the network into a Docker container during `cargo nextest run` whenever Docker is available, rather than using a local synthetic bare repository (unlike the rest of `tests/cleanup.rs` and the offline determinism rule in `SPEC.md`).
- **Impact:** No production security impact; introduces external network dependency and third-party repo content into local/CI test execution.
- **Recommendation:** Serve or bind-mount a synthetic local bare Git repository created in a `TempDir` so the Docker cleanup test runs fully offline and deterministically.

---

### Positive Observations
- **Strong Fail-Closed Architecture:** Cleanup runs unconditionally before node execution (`scope_acquired` / deferred after folder clone), persists the `workspace.cleanup` record *before* releasing the workspace, and blocks the run (`CLEANUP_BLOCKED_CLASS`) on any provenance error, unreadable `.git`, missing archive capture, dirty tree, symlink, or storage write failure.
- **Proper Authentication & Cross-Project Isolation on the New Endpoint:** `POST /api/v1/runs/{id}/petri/planning-provenance` uses `RequireWorkerRunScoped(id)` (`principal_middleware.rs:253-267, 442-449`), rejecting users and other runs' workers, and derives project identity solely from the server-stored `run.created` spec (`ORDER BY runs.id, created.seq`, first record wins), preventing client-side project spoofing.
- **Parameterized SQL Queries:** Both `RunSummaryStore::origins` (`run_summary_store.rs:57-62, 275-301`) and `PlatformRecordStore::planning_outputs` (`platform_records.rs:845-866`) bind parameters safely via `sqlx::query_as` and `json_each(?)`, with zero string interpolation.
- **Shell Argument Safety & Pathspec Hardening:** Sandbox helper scripts (`files.rs:22-24, 127`) pass paths as argv `$1` rather than interpolating into shell strings, disable globbing (`set -f`), use `--` terminators, and `isolation.rs` consistently passes `--literal-pathspecs` and `--` to Git commands.
- **Secret Redaction & No-Echo Validation:** `temporary_path::check` (`settings/run.rs:2060-2062`) rejects secret-like declared paths without echoing the path in `ResolveError::Invalid`; `CleanupEntry` never stores file content; and `cleanup::decide` preserves real-path probing on partial failure while recording redacted paths (`cleanup/mod.rs:71-79`).
- **Accurate Git Boolean Parsing:** `enter_sparse_mode` delegates `core.sparseCheckout` parsing to `git config --type=bool --default=false --get core.sparseCheckout` (`isolation.rs:197-207`), preventing bypasses via `1`, `yes`, `on`, or valueless keys and failing closed on malformed config values.
- **LLM Context Isolation Improvement:** Enforcing mandatory pre-workflow cleanup with provenance verification directly mitigates cross-run/cross-issue stale handover contamination (OWASP LLM01 / indirect prompt injection from leftover artifacts) while removing unsafe `rm -rf tasks/ship` commands from `.fabro/workflows/agent-skills/workflow.fabro`.

---

### Recommendations
1. **Harden `planning_provenance` against amplification (Medium):** Deduplicate/memoize `(producer, fingerprint)` archive checks, move SHA-256 verification to `spawn_blocking`, and add a partial index on `platform_records` for `kind = 'planning.output'`.
2. **Enforce workspace containment & `O_NOFOLLOW` in `isolation::write_patterns` and `files.rs` (Medium):** Validate the resolved `info/sparse-checkout` path stays inside the workspace's `.git` directory without symlinks, fix the `MARKER` boolean check, and adopt `openat`/`unlinkat` with `O_NOFOLLOW` on Unix host workspaces.
3. **Validate `PlatformRecord::PlanningOutput` server-side in `append_platform_record` (Medium):** Enforce path allowlisting (known paths + run's declared `temporary` paths) and secret-path rejection at the HTTP boundary so a compromised worker cannot poison project provenance or inject arbitrary paths.
4. **Complete Git & terminal output hardening (Low):** Move `-c core.fsmonitor=false` into `RunWorkspaces::run_with`, avoid `git checkout` smudge filters in `reveal`, escape control characters in cleanup CLI output/messages, and avoid leaking raw Git stderr in `hide_again` failure reasons.
