## Security Audit Report

**Scope:** Commits added by this run (`0f3c703..HEAD` on branch `fabro/run/01M9MYKNTK512BF0JVM19ZQ597`), covering shared ACP agent detection in `fabro-util`, CLI doctor delegation in `fabro-cli`, `GET /api/v1/acp-agents` (real and demo routes) in `fabro-server`, OpenAPI contract and generated TypeScript client (`fabro-api.yaml` / `fabro-api-client`), the Settings → Models `AcpAgentsPanel` in `apps/fabro-web`, and `docs/public/integrations/subscription-cli-agents.mdx`.

### Summary
- Critical: 0
- High: 0
- Medium: 1
- Low: 2
- Info: 2

**Release Verdict:** **No release blockers (0 Critical, 0 High).** The feature introduces a narrow, read-only, authenticated surface that neither executes host binaries nor touches vendor credentials. One Medium-severity DoS hardening gap (unbounded `spawn_blocking` per request) should be addressed in the current sprint, alongside two Low-severity hygiene/dependency items.

---

### Threat Model & Trust Boundaries (STRIDE)

| Trust Boundary | Untrusted Input / Crossing | STRIDE Summary |
|---|---|---|
| **1. HTTP Client → `GET /api/v1/acp-agents`** (`lib/apps/fabro-server/src/server/handler/models.rs:144-181`) | Auth headers/cookies, `X-Fabro-Demo` header, request concurrency | **S:** Mitigated via `RequiredUser` (`principal_middleware.rs:391-397`), rejecting unauthenticated callers and worker JWTs (`Principal::Worker`). **T:** Read-only `GET`, zero query/path/body parameters. **R:** Covered by `http_log_middleware` + `request_id::layer`. **I:** Strips host filesystem paths from JSON projection; demo mode returns `501` without probing host; `Cache-Control: no-store` applied by `security_headers::layer`. **D:** **Gap** — every request spawns an unbounded `spawn_blocking` filesystem scan (see Finding #1). **E:** Same user tier as `/api/v1/providers` and `/api/v1/models`. |
| **2. Process `PATH` & Host FS → `fabro_util::acp_agents`** (`lib/foundation/fabro-util/src/acp_agents.rs:90-133`) | Host `PATH` entries, directory contents / symlinks in `PATH` or CWD | **S/T:** **Gap** — empty `PATH` segments probe CWD via relative paths; public `find_on_path` accepts arbitrary `binary` strings without separator checks (see Finding #2). **I/E:** Reads `stat()` metadata only; never opens or executes files, follows symlinks safely (kernel `ELOOP` returns `Err`), ignores directories/FIFOs/sockets via `meta.is_file()`. |
| **3. Server JSON → Browser DOM (`AcpAgentsPanel`)** (`apps/fabro-web/app/components/acp-agents-panel.tsx:29-169`) | `AcpAgentList` response rendered in React | **T/I:** All fields rendered strictly as React text children (no `dangerouslySetInnerHTML`, no `href`, no `eval`). Error UI displays a static message without leaking exception internals. Demo mode disables fetching client-side (`enabled: !demoMode`) in addition to server-side `501` enforcement. |
| **4. Dependencies & Supply Chain** (`Cargo.lock`, `bun.lock`) | Transitive crates/packages and npm install hints | **T/E:** Zero dependencies added or modified in `0f3c703..HEAD`. Workspace `bun.lock` contains pre-existing advisories on `axios@1.13.6` used by `modelsApi.listAcpAgents()` (see Finding #3). `cargo-audit` / `cargo-deny` are not installed in this environment so Rust CVE scanning could not be executed locally (no Cargo manifests or lockfile changed). |
| **5. AI / LLM Surface (OWASP LLM Top 10)** | ACP agent discovery & operator documentation | No LLM invocation, prompt construction, or model-output consumption occurs in this change. No vendor subscription credentials (`~/.claude`, `~/.codex/auth.json`, Keychain) are read or transmitted. Docs (`subscription-cli-agents.mdx:43,78`) explicitly note lack of sandbox isolation under `local` and inability to enforce restricted `permissions` on ACP stages (LLM06 awareness). |

---

### Findings

#### [MEDIUM] Unbounded `spawn_blocking` per request on `GET /api/v1/acp-agents` risks blocking thread-pool exhaustion (OWASP A06:2025 / CWE-400)
- **Location:** `lib/apps/fabro-server/src/server/handler/models.rs:144-159`
- **Description:** Every authenticated `GET /api/v1/acp-agents` request unconditionally dispatches a new `tokio::task::spawn_blocking` task that runs `stat()` across all `PATH` directories for all four presets, with no concurrency cap, single-flight coalescing, timeout, or route-level rate limit. The handler's own doc comment (`models.rs:140-142`) acknowledges that `PATH` may contain slow or remote directories (e.g., NFS, SMB, FUSE). On the client side, `useAcpAgents` (`apps/fabro-web/app/lib/queries.ts:555-560`) uses default SWR revalidation (on mount, window focus, and reconnect), amplifying request volume across open tabs.
- **Impact:** An authenticated user (or misbehaving client) issuing concurrent requests against a server whose `PATH` includes a stalled or slow filesystem mount can saturate Tokio's blocking thread pool (default 512 threads), causing server-wide denial of service for unrelated blocking operations (SQLite queries, git operations, artifact I/O).
- **Recommendation:** Coalesce concurrent probes (single-flight) or bound concurrency with a `tokio::sync::Semaphore` (e.g., 1 permit) and a bounded timeout so at most one blocking thread can be in-flight for `detect_acp_agents` at any time. Single-flight coalescing preserves the spec requirement that sequential requests always recompute fresh host status without stale TTL caching:
  ```rust
  // On AppState:
  // acp_probe_gate: Arc<tokio::sync::Semaphore>, // initialized with 1 permit
  // (or a single-flight broadcast/watch channel sharing the in-flight probe result)

  async fn list_acp_agents(_auth: RequiredUser, State(state): State<Arc<AppState>>) -> Response {
      let Ok(_permit) = tokio::time::timeout(
          Duration::from_secs(5),
          state.acp_probe_gate.acquire(),
      ).await else {
          return ApiError::new(
              StatusCode::SERVICE_UNAVAILABLE,
              "Subscription CLI agent detection is busy.",
          )
          .into_response();
      };
      let path_var = state.config_env_lookup(EnvVars::PATH);
      let detection = tokio::time::timeout(
          Duration::from_secs(5),
          spawn_blocking(move || acp_agents::detect_acp_agents(path_var.as_deref().map(OsStr::new))),
      )
      .await;
      // handle timeout / JoinError -> 503/500 ...
  }
  ```

#### [LOW] Empty `PATH` segments resolve against CWD and public `find_on_path` does not validate `binary` (CWE-426)
- **Location:** `lib/foundation/fabro-util/src/acp_agents.rs:105-120`
- **Description:** This run promoted `find_on_path` from `pub(crate)` in `fabro-cli` to a public API (`pub fn find_on_path(binary: &str, path_var: Option<&OsStr>) -> Option<PathBuf>`) in the shared `fabro-util` crate. Two hygiene gaps exist:
  1. On Unix, `std::env::split_paths(path_var)` preserves empty segments (`PATH=""`, `PATH=":/usr/bin"`, `PATH="/usr/bin:"`, `PATH="/bin::/usr/bin"`) as `PathBuf::from("")`. `dir.join(binary)` then produces a relative path (`"claude-agent-acp"`), probing the process's **current working directory** (`./claude-agent-acp`). If an operator runs `fabro doctor` inside an untrusted cloned repository with an empty `PATH` segment, or runs `fabro-server` with `PATH=""` expecting all agents to be reported missing, executables placed in CWD are matched.
  2. As a public library function, `find_on_path` does not reject `binary` arguments containing path separators (`/`, `\`) or traversal components (`..`), relying solely on callers passing static names.
- **Impact:** Currently low because `is_executable` only inspects file metadata (`stat()`) and never executes the matched file, and all current callers pass static `ACP_AGENT_PRESETS` names. Risk is limited to false-positive detection spoofing in an untrusted CWD, or future CWE-426 / path-traversal misuse if another crate passes dynamic input or executes the returned `PathBuf`.
- **Recommendation:** Skip empty (and optionally non-absolute) `PATH` entries and reject empty or path-separator-containing `binary` names:
  ```rust
  pub fn find_on_path(binary: &str, path_var: Option<&OsStr>) -> Option<PathBuf> {
      if binary.is_empty()
          || binary.contains(['/', '\\'])
          || binary == "."
          || binary == ".."
      {
          return None;
      }
      let path_var = path_var?;
      std::env::split_paths(path_var)
          .filter(|dir| !dir.as_os_str().is_empty())
          .find_map(|dir| candidate_in(&dir, binary))
  }
  ```

#### [LOW] Pre-existing vulnerable `axios@1.13.6` on the API client call path (OWASP A03:2025 / Baseline Dependency)
- **Location:** `bun.lock` (consumed via `apps/fabro-web/app/lib/api-client.ts:1,64-67` and `lib/packages/fabro-api-client/src/api/models-api.ts:55-84`)
- **Description:** No dependencies or lockfiles were added or modified by this run. However, running `bun audit` against the committed workspace `bun.lock` reports 148 pre-existing advisories (1 critical, 60 high, 77 moderate, 10 low). Specifically on the runtime path invoked by the new `useAcpAgents` → `modelsApi.listAcpAgents()` call, `axios@1.13.6` carries multiple High advisories fixed in `axios >= 1.16.0` (including `GHSA-q8qp-cvcw-x6jj`, `GHSA-3g43-6gmg-66jw`, `GHSA-35jp-ww65-95wh`, `GHSA-hfxv-24rg-xrqf`, `GHSA-777c-7fjr-54vf`, `GHSA-p92q-9vqr-4j8v`, `GHSA-j5f8-grm9-p9fc`).
- **Impact:** Reachability in `fabro-web` is significantly reduced — hence rated Low for this change rather than High — because `fabro-web` runs in the browser (XHR/Fetch adapter, not the Node.js HTTP adapter affected by the proxy/SSRF/cookie-jar advisories), and `listAcpAgents()` sends a fixed same-origin `GET /api/v1/acp-agents` with no user-controlled headers, URLs, or request config. Prototype-pollution read-side gadgets remain latent if another part of the SPA becomes vulnerable to prototype pollution. (Separately, `apps/marketing` carries a pre-existing Critical advisory in `astro@6.1.9`, `GHSA-26w7-cxv4-gfx2`, outside the scope of this feature.)
- **Recommendation:** Upgrade `axios` to `>= 1.16.0` in a dedicated dependency maintenance PR after checking changelogs and running `bun run typecheck && bun run test && bun run build` across `lib/packages/fabro-api-client` and `apps/fabro-web`.

#### [INFO] Add explicit regression test verifying worker JWTs are rejected on `GET /api/v1/acp-agents`
- **Location:** `lib/apps/fabro-server/src/server/tests/acp_agents.rs:183-190`
- **Description:** `list_acp_agents_requires_user_auth` verifies that unauthenticated requests receive `401 Unauthorized`. `RequiredUser` (`lib/apps/fabro-server/src/principal_middleware.rs:391-397`) also rejects `Principal::Worker` JWTs (preventing a compromised sandboxed worker from probing host tool availability), but no test in `acp_agents.rs` locks in worker-token rejection.
- **Recommendation:** Add a companion test in `lib/apps/fabro-server/src/server/tests/acp_agents.rs` sending a valid worker JWT (including one with `agent_run_tools` scope) and asserting `401 Unauthorized` (or `403 Forbidden`).

#### [INFO] Unix `is_executable` checks any execute bit (`0o111`) rather than effective execute permission
- **Location:** `lib/foundation/fabro-util/src/acp_agents.rs:122-128`
- **Description:** `meta.permissions().mode() & 0o111 != 0` returns `true` for a regular file executable only by another user (e.g., `root:root` mode `0700` in a readable directory), even when the Fabro server's effective UID/GID cannot execute it. This is a minor accuracy edge case rather than an exploitable vulnerability.
- **Recommendation:** Consider checking effective execute access (e.g., `faccessat` / `access(..., X_OK)` via `rustix` or `libc` if already in the dependency graph) if multi-user shared host accuracy becomes important.

---

### Positive Observations
- **Host path disclosure deliberately prevented:** `list_acp_agents` (`lib/apps/fabro-server/src/server/handler/models.rs:161-170`) projects `AcpAgentDetection` into `AcpAgentStatus` without exposing resolved host filesystem paths, backed by an explicit assertion test (`list_acp_agents_exposes_only_the_documented_fields_and_no_host_path` at `lib/apps/fabro-server/src/server/tests/acp_agents.rs:127-149`).
- **Defense-in-depth demo mode isolation:** Demo mode is blocked both in the UI (`useAcpAgents({ enabled: !demoMode })` at `apps/fabro-web/app/components/acp-agents-panel.tsx:31`) and on the server via a dedicated `demo_acp_agent_routes()` handler returning `501 Not Implemented` without touching `PATH` or the filesystem (`lib/apps/fabro-server/src/server/handler/models.rs:45-47, 175-181`), while still enforcing `RequiredUser`.
- **No command execution or credential harvesting:** Detection is strictly read-only file metadata (`stat()`), takes zero user-supplied binary names or command arguments, never spawns vendor CLIs, and never reads subscription credential stores (`~/.claude`, `~/.codex/auth.json`, macOS Keychain).
- **Safe React rendering & generic error handling:** `AcpAgentsPanel` (`apps/fabro-web/app/components/acp-agents-panel.tsx:85-169`) uses React auto-escaping throughout (zero `dangerouslySetInnerHTML`, no dynamic `href`s) and shows a generic error banner on failure; the server logs `JoinError` internally and returns a generic `500` body (`models.rs:152-157`).
- **Consistent security headers and OpenAPI auth inheritance:** `/api/v1/acp-agents` inherits global `BearerAuth` / `SessionCookie` in `docs/public/api-reference/fabro-api.yaml:51-53, 5960-5990` and receives `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `COOP`/`CORP: same-origin`, and `HSTS` (over HTTPS) from `security_headers::layer`.
- **Clean secret hygiene:** Full diff scan of `0f3c703..HEAD` confirmed zero hardcoded credentials, tokens, or `.env` leaks, and zero new third-party dependencies.

---

### Recommendations
1. **Current sprint:** Add single-flight coalescing (or a 1-permit `Semaphore`) plus a bounded timeout around `spawn_blocking` in `list_acp_agents` (`lib/apps/fabro-server/src/server/handler/models.rs:144-159`) to prevent blocking-pool starvation on slow/remote `PATH` mounts.
2. **Next sprint:** Filter empty `PATH` segments and reject path separators/`..` in `fabro_util::acp_agents::find_on_path` (`lib/foundation/fabro-util/src/acp_agents.rs:105-120`), and add unit tests for `PATH=""`, `PATH=":/dir"`, and separator-containing binary names.
3. **Baseline dependency hygiene:** Schedule a workspace dependency upgrade PR to move `axios` to `>= 1.16.0` (and triage the remaining `bun audit` findings, including `astro` in `apps/marketing`), and run `cargo audit` / `cargo deny` in CI for Rust dependencies.
4. **Defense-in-depth:** Add a worker-JWT rejection test in `lib/apps/fabro-server/src/server/tests/acp_agents.rs`, and note in the operator docs that `npm install -g` commands install unpinned latest packages from the `@agentclientprotocol` and `@google` scopes (so regulated environments may wish to pin versions).
