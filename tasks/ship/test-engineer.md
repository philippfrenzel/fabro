# Test Engineer Ship Report — Subscription CLI Agents in Settings

- **Analyzed range:** `0f3c703..9eebfa9` (`fabro/run/01M9MYKNTK512BF0JVM19ZQ597` vs `main`)
- **Scope:** Shared ACP agent detection (`fabro-util`), `fabro doctor` formatting (`fabro-cli`), `GET /api/v1/acp-agents` real & demo routes (`fabro-server`), OpenAPI/client contracts (`fabro-api`, `fabro-api-client`), and Settings → Models UI (`fabro-web`).

## Test Coverage Analysis

### Current Coverage
- **36 tests** added in this run (35 active on Unix; 1 Windows-only) covering **10 functions/components** across 4 crates/packages:
  - `lib/foundation/fabro-util/src/acp_agents.rs`: **10 unit tests** (9 Unix / 9 Windows) covering `ACP_AGENT_PRESETS`, `AcpAgentDetection::installed`, `detect_acp_agents`, and `find_on_path`.
  - `lib/apps/fabro-cli/src/commands/acp_agents.rs`: **2 unit tests** covering `check_acp_agents` (mixed installed/missing and all-missing with an empty directory).
  - `lib/apps/fabro-server/src/server/tests/acp_agents.rs`: **8 async router tests** covering `list_acp_agents` and `demo_acp_agents_unavailable` (plus existing OpenAPI routability and install-router isolation checks in `lib/apps/fabro-server/tests/it/openapi_conformance.rs:77,218`).
  - `apps/fabro-web/app/routes/settings-models.test.tsx`: **16 render tests** covering `SettingsModels`, `AcpAgentsPanel`, `AcpAgentsPanelBody`, `AcpAgentRow`, and `Hint`.
- **Coverage gaps identified:**
  - **Happy path:** No authenticated `200 OK` test for `GET /api/v1/acp-agents` under `test_auth_mode()`; no real-hook test for `useAcpAgents` (mocked out in `settings-models.test.tsx:26-35`) or `queryKeys.acpAgents.list()`; no test for all 4 agents installed in `fabro-util`, `fabro-cli`, or `fabro-web`; no symlink-to-executable test (the standard layout for `npm install -g` and Homebrew binaries); no multi-directory `PATH` test in `detect_acp_agents` or `fabro-server`.
  - **Empty input & boundary values:** `PATH=""` (empty string) and empty `PATH` segments (`":/dir"`, `"/dir:"`) are untested and resolve against CWD via `std::env::split_paths`; empty `data: []` API response in `AcpAgentsPanelBody` is untested; `Hint` edge cases (empty string, multiple backtick pairs, unmatched backtick, leading backtick) are untested; `check_acp_agents(None)` in `fabro-cli` is untested; `SettingsModels` with both configured + unconfigured providers toggling "Show unconfigured providers" (`SPEC.md:45`) is untested.
  - **Error paths & security boundaries:** Demo test `demo_list_acp_agents_is_unavailable_and_never_probes_the_host` never actually asserts that `env_lookup` was not called; demo mode under authenticated mode (`RequiredUser` on `demo_acp_agents_unavailable`) and non-user principals (e.g., worker token rejected by `RequiredUser`) are untested; `AcpAgentsPanelBody`'s explicit "stale data wins over refetch error" rule (`acp-agents-panel.tsx:46-47`) has zero tests; `demoMode` overriding previously loaded data is untested; non-UTF-8 `PATH` discrepancy between `fabro doctor` (`var_os`) and `fabro-server` (`config_env_lookup -> Option<String>`) is untested; `POST /api/v1/acp-agents` (`405`) and `501` `x-request-id` header (`fabro-api.yaml:5984`) are untested; generated `fabro_api::types::AcpAgentList` / `fabro-api-client` schema parity has no dedicated test.
  - **Concurrency & state transitions:** Zero concurrency tests for parallel `GET /api/v1/acp-agents` requests hitting `tokio::task::spawn_blocking` (including concurrent filesystem mutations); zero stateful transition tests in `AcpAgentsPanel` (loading → loaded, error → retry → loaded, rapid repeated clicks on "Try again" while revalidating).
  - **Test suite portability:** `lib/apps/fabro-server/src/server/tests/acp_agents.rs:24` calls `std::fs::Permissions::from_mode(0o755)` without `#[cfg(unix)]`, breaking Windows test compilation.

---

### Recommended Tests

1. **`[Critical]` Demo route proves `env_lookup` is never invoked (no host probing)** — `lib/apps/fabro-server/src/server/tests/acp_agents.rs:193-215`, `lib/apps/fabro-server/src/server/handler/models.rs:45-47,175-181`
   - **What it verifies:** Wire an `AtomicBool` (or panicking) `env_lookup` into `demo_list_acp_agents_is_unavailable_and_never_probes_the_host` and assert the lookup closure is called `0` times (and assert the `x-request-id` header documented at `docs/public/api-reference/fabro-api.yaml:5984` is present).
   - **Why it matters:** The current test only checks `501` and absence of `"data"`. A regression that probed the host before checking demo mode would still pass.

2. **`[Critical]` Empty `PATH` string (`PATH=""`) and empty `PATH` segments do not probe CWD** — `lib/foundation/fabro-util/src/acp_agents.rs:105-108`, `lib/apps/fabro-server/src/server/tests/acp_agents.rs:162-168`
   - **What it verifies:** Test `find_on_path` and `detect_acp_agents` with `Some(OsStr::new(""))`, leading/trailing/double separators (`":/dir"`, `"/dir:"`), and `app_with_path(Some(String::new()))` when a binary matching a preset name exists in CWD (or verify intended POSIX vs non-CWD semantics explicitly).
   - **Why it matters:** `std::env::split_paths("")` yields `[PathBuf::from("")]`, causing `Path::new("").join(binary)` to stat `./<binary>` in the server's current working directory—a classic `PATH` lookup security and correctness footgun that differs from `PATH=None`.

3. **`[Critical]` Auth matrix for `GET /api/v1/acp-agents` (real & demo routes)** — `lib/apps/fabro-server/src/server/handler/models.rs:144,175`, `lib/apps/fabro-server/src/server/tests/acp_agents.rs:184-190`, `lib/apps/fabro-server/src/principal_middleware.rs:391-397`
   - **What it verifies:** Under `build_router(state, test_auth_mode())`:
     1. A valid `UserPrincipal` receives `200 OK` on the real route and `501` with `X-Fabro-Demo: 1`.
     2. A non-user principal (e.g., worker token) is rejected by `RequiredUser`.
     3. An unauthenticated request with `X-Fabro-Demo: 1` is rejected with `401` (matching `demo_acp_agents_unavailable(_auth: RequiredUser)`).
     4. When `web_enabled: false` (`lib/apps/fabro-server/src/server.rs:1969`), `X-Fabro-Demo: 1` does not silently bypass auth.
   - **Why it matters:** Currently only anonymous → `401` on the real route is tested; neither the authenticated happy path nor non-user principal rejection nor demo+auth behavior is verified.

4. **`[High]` Symlink executable resolution (valid, dangling, non-executable, directory symlinks)** — `lib/foundation/fabro-util/src/acp_agents.rs:122-128`
   - **What it verifies:** On Unix (`#[cfg(unix)]`), verify `find_on_path` detects a symlink pointing to an executable file (`0o755`), skips a dangling symlink (falling through to a valid binary in a later `PATH` entry), skips a symlink to a `0o644` file, and skips a symlink to a directory.
   - **Why it matters:** `npm install -g` (used by 3 of the 4 presets: Claude Code, Codex, Gemini CLI) and Homebrew install binaries on `PATH` as symlinks. A refactor from `path.metadata()` to `path.symlink_metadata()` would break real installations while all current unit tests stay green.

5. **`[High]` Real `useAcpAgents` hook behavior (SWR key, `enabled: false`, non-immutable revalidation)** — `apps/fabro-web/app/lib/queries.ts:555-560`, `apps/fabro-web/app/lib/query-keys.ts:109-111`, `apps/fabro-web/app/routes/settings-models.test.tsx:26-35`
   - **What it verifies:** Test `useAcpAgents` without mocking `../lib/queries` (mocking only the HTTP/API boundary `modelsApi.listAcpAgents`):
     1. `enabled: true` fetches `modelsApi.listAcpAgents()` under `queryKeys.acpAgents.list()` (`["acp-agents", "list"]`).
     2. `enabled: false` passes `null` to SWR and issues zero API calls.
     3. Re-mounting or revalidating re-fetches (proving `immutableOptions` was not accidentally applied, unlike `useProviders` at `queries.ts:543`).
     4. Add `queryKeys.acpAgents.list()` assertion to `apps/fabro-web/app/lib/query-keys.test.ts`.
   - **Why it matters:** `settings-models.test.tsx` mocks the entire `../lib/queries` module, leaving `useAcpAgents` completely unexecuted in CI.

6. **`[High]` `AcpAgentsPanelBody` state-precedence rules (stale data over error; demo mode over loaded data)** — `apps/fabro-web/app/components/acp-agents-panel.tsx:46-48,60-99`
   - **What it verifies:**
     1. When `agents` is populated AND `error` is truthy (`{ data: { data: CATALOGUE }, error: new Error("timeout"), isLoading: false }`), the panel renders the cached agent rows rather than replacing them with the alert banner.
     2. When `demoMode` flips from `false` to `true` after `agents` were already loaded in cache, the panel immediately shows `"Host installation status is unavailable in demo mode."` and hides host rows.
   - **Why it matters:** Both precedence rules are explicitly designed into `AcpAgentsPanelBody` (with a dedicated doc comment at L46-47 and security boundary at L60), yet neither combination is tested.

7. **`[High]` Concurrent `GET /api/v1/acp-agents` requests over `spawn_blocking`** — `lib/apps/fabro-server/src/server/handler/models.rs:144-173`
   - **What it verifies:** Fire `N` (e.g., 16) concurrent `GET /api/v1/acp-agents` requests via `tokio::join!` / `futures::future::join_all` against the same `Router` (including a variant where an executable is concurrently staged/removed mid-flight) and assert every request returns `200 OK` with a valid 4-item catalogue and no panics or partial payloads.
   - **Why it matters:** `list_acp_agents` moves filesystem probing onto Tokio's blocking pool; no test currently exercises concurrent blocking tasks or concurrent FS state changes.

8. **`[High]` Generated Rust & TypeScript API contract parity for `AcpAgentList` / `AcpAgentStatus`** — `lib/foundation/fabro-api/tests/`, `lib/apps/fabro-server/tests/it/openapi_conformance.rs`, `lib/apps/fabro-server/src/server/tests/acp_agents.rs:61-106`
   - **What it verifies:** Deserialize the live `GET /api/v1/acp-agents` response into `fabro_api::types::AcpAgentList` and add an `openapi_conformance.rs` check (paralleling `environment_spec_and_sdk_expose_crud_without_dockerfile_paths` at `openapi_conformance.rs:145`) confirming `lib/packages/fabro-api-client/src/api/models-api.ts` exposes `listAcpAgents` and `acp-agent-status.ts` contains only the 5 documented fields (no `path` or `binary`).
   - **Why it matters:** Prevents silent drift between OpenAPI, the Rust handler, and the generated TypeScript SDK (especially accidental leakage of `path` or `binary`).

9. **`[Medium]` `AcpAgentsPanel` state transitions and retry concurrency** — `apps/fabro-web/app/components/acp-agents-panel.tsx:35-40,85-105`, `apps/fabro-web/app/routes/settings-models.test.tsx:277-327`
   - **What it verifies:**
     1. Re-render transition: loading (`role="status"`) → error (`role="alert"`) → click "Try again" → loaded (rows rendered, alert removed).
     2. Rapid repeated clicks on "Try again" while revalidation is in flight (`isValidating: true`) — verify either deduplication/disabled button behavior or document/test expected `mutate()` count.
   - **Why it matters:** Every existing web test mounts a single static snapshot; transitions and rapid user interaction during error recovery are untested.

10. **`[Medium]` Empty `data: []` API payload and `Hint` parser edge cases** — `apps/fabro-web/app/components/acp-agents-panel.tsx:68-83,154-169`
    - **What it verifies:**
      1. `{ data: [] }` renders gracefully without crashing (and confirm whether an empty `<ul>` or fallback message is intended).
      2. `Hint` handles: empty string `""`, multiple backticked commands in one string (``run `a` then `b` ``), a hint starting with a backtick (`` `cmd` does x ``), and an odd/unmatched backtick (``install `pkg``).
    - **Why it matters:** `Hint` uses naive `split("`")` parity (`index % 2 === 1`); an unmatched backtick silently turns the entire remainder of the sentence into `<code>`, and empty input is untested.

11. **`[Medium]` Multi-directory `PATH`, non-existent directories, and non-UTF-8 `PATH` behavior** — `lib/foundation/fabro-util/src/acp_agents.rs:90-108`, `lib/apps/fabro-server/src/server/handler/models.rs:145`, `lib/apps/fabro-server/src/server.rs:1556`
    - **What it verifies:**
      1. `detect_acp_agents` with multiple `PATH` directories (including a non-existent leading directory and all 4 presets split across distinct directories) finds all 4 in catalogue order.
      2. `fabro-server` with a multi-directory `PATH` where dir 1 has a non-executable file/directory and dir 2 has the executable reports `installed: true`.
      3. On Unix, document/test `detect_acp_agents` with a non-UTF-8 `OsStr` segment in `PATH` (verifying `fabro-util` handles it without panicking, and flagging the known divergence with `AppState::config_env_lookup` returning `Option<String>`).
    - **Why it matters:** Real host `PATH`s always contain multiple directories and often stale/non-existent entries; current server tests only pass a single directory.

12. **`[Medium]` `SettingsModels` provider collapse/expand interaction and empty provider catalog** — `apps/fabro-web/app/routes/settings-models.tsx:43-58,104-119`, `apps/fabro-web/app/routes/settings-models.test.tsx:265-275`
    - **What it verifies:**
      1. With both configured and unconfigured providers present, `AcpAgentsPanel` renders all 4 agents both when unconfigured providers are collapsed and after clicking "Show N unconfigured providers" (`SPEC.md:45`).
      2. With `providers: { data: [] }` (empty catalog), `AcpAgentsPanel` still renders all 4 agents beside the `"No LLM providers in the catalog."` panel.
    - **Why it matters:** Directly covers acceptance criteria in `SPEC.md:45` that the current single-unconfigured-provider test does not exercise because the toggle button is hidden when `configured.length === 0`.

13. **`[Medium]` `fabro-cli` doctor coverage for `None` PATH and all-4-installed** — `lib/apps/fabro-cli/src/commands/acp_agents.rs:32-72,100-155`
    - **What it verifies:**
      1. `check_acp_agents(None)` returns `CheckStatus::Pass`, summary `"none installed (optional)"`, `name == "Subscription CLI agents (ACP)"`, `remediation == None`, and 4 warning details.
      2. All 4 executables staged returns summary `"4 of 4 installed"`, `details.iter().all(|d| !d.warn)`, and exact formatting for OpenAI Codex and Google Antigravity installed rows (currently only tested as missing).
    - **Why it matters:** Closes the remaining branches in `check_acp_agents` and verifies every preset's installed and missing doctor text.

14. **`[Low]` Windows test compilation guard, `405` read-only check, and UI copy assertions** — `lib/apps/fabro-server/src/server/tests/acp_agents.rs:24`, `apps/fabro-web/app/components/acp-agents-panel.tsx:76-80`, `apps/fabro-web/app/routes/settings-models.tsx:48`
    - **What it verifies:**
      1. Guard `std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))` at `lib/apps/fabro-server/src/server/tests/acp_agents.rs:24` with `#[cfg(unix)]` so the test target compiles on Windows.
      2. Assert `POST /api/v1/acp-agents` returns `405 Method Not Allowed` (confirming the endpoint is strictly read-only).
      3. Assert the loaded footer disclaimer (`acp-agents-panel.tsx:76-80`), all-4-installed state (zero hints), and updated `SettingsPageIntro` copy (`settings-models.tsx:48`).
      4. Add a narrow-viewport / browser layout check (or Playwright/DevTools smoke per `SPEC.md:93`) verifying `acp.command` and backticked install commands wrap without horizontal overflow.
    - **Why it matters:** Keeps cross-platform test builds green, guards read-only HTTP semantics, and catches copy/layout regressions.

---

### Priority
- **Critical:**
  - `#1` Demo route truly never invokes `env_lookup` (`lib/apps/fabro-server/src/server/tests/acp_agents.rs:193-215`)
  - `#2` Empty `PATH=""` / empty `PATH` segments probing CWD (`lib/foundation/fabro-util/src/acp_agents.rs:105-108`)
  - `#3` Authenticated happy path, non-user principal rejection, and demo+auth enforcement (`lib/apps/fabro-server/src/server/handler/models.rs:144,175`)
- **High:**
  - `#4` Symlink executable resolution for `npm -g` / Homebrew installs (`lib/foundation/fabro-util/src/acp_agents.rs:122-128`)
  - `#5` Real `useAcpAgents` SWR hook & non-immutable revalidation (`apps/fabro-web/app/lib/queries.ts:555-560`)
  - `#6` `AcpAgentsPanelBody` stale-data-over-error and demo-over-cached-data precedence (`apps/fabro-web/app/components/acp-agents-panel.tsx:60-99`)
  - `#7` Concurrent `GET /api/v1/acp-agents` requests over `spawn_blocking` (`lib/apps/fabro-server/src/server/handler/models.rs:144-173`)
  - `#8` Generated Rust (`fabro-api`) and TypeScript (`fabro-api-client`) contract parity (`lib/apps/fabro-server/tests/it/openapi_conformance.rs`)
- **Medium:**
  - `#9` `AcpAgentsPanel` loading/error/retry transitions and rapid retry clicks (`apps/fabro-web/app/components/acp-agents-panel.tsx:35-40,85-105`)
  - `#10` Empty `data: []` response and `Hint` backtick parser edge cases (`apps/fabro-web/app/components/acp-agents-panel.tsx:68-83,154-169`)
  - `#11` Multi-directory, non-existent, and non-UTF-8 `PATH` handling (`lib/foundation/fabro-util/src/acp_agents.rs:90-108`, `lib/apps/fabro-server/src/server/handler/models.rs:145`)
  - `#12` `ProvidersPanel` expand/collapse toggle and empty provider catalog (`apps/fabro-web/app/routes/settings-models.tsx:43-58,104-119`)
  - `#13` `fabro-cli` `check_acp_agents(None)` and all-4-installed coverage (`lib/apps/fabro-cli/src/commands/acp_agents.rs:32-72`)
- **Low:**
  - `#14` Windows `#[cfg(unix)]` test guard, `POST` → `405` read-only check, footer/intro copy assertions, and narrow-width wrapping check (`lib/apps/fabro-server/src/server/tests/acp_agents.rs:24`, `apps/fabro-web/app/components/acp-agents-panel.tsx:76-80`)
