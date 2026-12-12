## Review Summary

**Verdict:** APPROVE

**Overview:** The commits since `main` (`0f3c703..9eebfa9`) cleanly deliver subscription CLI agent visibility in **Settings → Models** end-to-end: shared `PATH` detection in `fabro-util`, an OpenAPI-first `GET /api/v1/acp-agents` endpoint with generated Rust and TypeScript clients, a decoupled `AcpAgentsPanel` UI component, and updated operator documentation. Across all five review axes (correctness, readability, architecture, security, performance), there are no Critical or Required blockers.

### Critical Issues
- None.

### Required Changes
- None.

### Optional
- **[Optional — Portability]** `lib/apps/fabro-server/src/server/tests/acp_agents.rs:24` — `stage_executable` calls `std::fs::Permissions::from_mode(0o755)` unconditionally, whereas `lib/apps/fabro-server/src/server/tests.rs:2-3` gates `use std::os::unix::fs::PermissionsExt;` behind `#[cfg(unix)]` (matching `lib/apps/fabro-server/src/server/tests.rs:9205`, `lib/foundation/fabro-util/src/acp_agents.rs:148`, and `lib/apps/fabro-cli/src/commands/acp_agents.rs:88`). CI runs on Linux and macOS only, so this passes CI, but breaks compilation of `fabro-server` unit tests on Windows.
  - **Recommended fix:** Guard line 24 with `#[cfg(unix)]`:
    ```rust
    #[cfg(unix)]
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    ```
- **[Optional — Accessibility / UX]** `apps/fabro-web/app/components/acp-agents-panel.tsx:35-40, 85-105` — Two small state-feedback refinements:
  - Add `aria-busy="true"` to the loading `role="status"` container (`acp-agents-panel.tsx:102`) so assistive technologies announce the pending check.
  - Pass `retrying={query.isValidating}` into `AcpAgentsPanelBody` so clicking **Try again** in the error state disables the button and sets `aria-busy={retrying}` while SWR revalidates (SWR keeps `query.error` populated until the retry settles, so the button currently remains clickable with no visual busy feedback).
- **[Optional — Edge case]** `lib/apps/fabro-server/src/server/handler/models.rs:145` — `list_acp_agents` reads `PATH` through `state.config_env_lookup(EnvVars::PATH)` (`Option<String>` backed by `std::env::var(name).ok()` in `lib/apps/fabro-server/src/interp.rs:17`), whereas `fabro doctor` uses `std::env::var_os(EnvVars::PATH)` (`Option<OsString>` in `lib/apps/fabro-cli/src/commands/acp_agents.rs:24`). On Unix hosts where `PATH` contains non-UTF-8 bytes, `std::env::var` returns `Err(NotUnicode)` and the server reports all four agents as missing while `fabro doctor` still finds them. Reusing `config_env_lookup` cleanly preserves `AppState`'s deterministic test seam, so only adjust this if non-UTF-8 `PATH` values are a target environment.
- **[Optional — Test coverage]** `apps/fabro-web/app/routes/settings-models.test.tsx:26-35` — The suite mocks `../lib/queries`, so the hook wiring inside `apps/fabro-web/app/lib/queries.ts:555-560` (passing `null` as the SWR key when `enabled: false` and invoking `modelsApi.listAcpAgents()`) is verified by TypeScript typechecking rather than a runtime unit test. Given the 5-line implementation mirrors `useProviders` immediately above it, this is low risk, but a focused hook test would close that seam.
- **[Optional — Accessibility, pre-existing design-system defect]** `apps/fabro-web/app/components/acp-agents-panel.tsx:102, 130` — `text-fg-muted` on `bg-panel/40` matches `ProviderStatus` (`apps/fabro-web/app/routes/settings-models.tsx:194`) and `Toggle` (`apps/fabro-web/app/components/settings-panel.tsx:177`), so this is consistent with existing panels rather than a regression, but `--color-fg-muted` has low contrast against dark panel surfaces. Consider brightening `--color-fg-muted` globally or using `text-fg-3` for status text.
- **[Optional — Branch hygiene before PR merge]** `SPEC.md` and `tasks/{plan,questions,review,todo,triage}.md` are currently committed on this branch (`git ls-tree main SPEC.md tasks` is empty on `main`). Verify whether the final PR/merge step should strip these run-workflow planning/review files before merging into `main` (while keeping the `AGENTS.md` `bun run test` fix).

### Nits
- **[Nit — Responsive future-proofing]** `apps/fabro-web/app/components/acp-agents-panel.tsx:22-23, 122-125` — Because `<code className={CODE_CLASS}>` in `Row.help` is a direct flex child (`flex flex-wrap`), adding `min-w-0 max-w-full` to `CODE_CLASS` would prevent overflow if a future `acp.command` contains a long token without spaces or hyphens. All four current commands wrap cleanly today.
- **[Nit — Copy consistency]** `apps/fabro-web/app/routes/settings.tsx:46` — The `Models` nav item's `description` field still reads `"LLM providers and credentials."`, whereas `SettingsPageIntro` in `apps/fabro-web/app/routes/settings-models.tsx:48` was updated to `"LLM providers and subscription CLI agents available on this Fabro server."`.

### What's Done Well
- **Clean shared boundary without new dependencies:** Extracting the catalogue and executable lookup to `lib/foundation/fabro-util/src/acp_agents.rs` eliminates duplication between `fabro-cli` and `fabro-server` while adding zero entries to `Cargo.toml`, `Cargo.lock`, `package.json`, or `bun.lock`. Accepting an explicit `Option<&OsStr>` makes unit and router tests completely deterministic without mutating process-wide `PATH`.
- **Idiomatic OpenAPI-first API design:** `docs/public/api-reference/fabro-api.yaml:5960-5990, 8579-8625` defines the contract first, regenerates both Rust (`fabro-api`) and TypeScript (`@qltysh/fabro-api-client`) clients, and appropriately models `AcpAgentStatus` as a wire projection (omitting internal `binary` and host `path`) rather than forcing a `with_replacement(...)` alias over internal types.
- **Structural demo isolation and non-blocking I/O:** Mounting `models::acp_agent_routes()` only on `real_routes()` (`handler/mod.rs:225`) and `models::demo_acp_agent_routes()` on `demo_routes()` (`handler/mod.rs:185`) makes it structurally impossible for demo mode to probe the host. Running `detect_acp_agents` inside `tokio::task::spawn_blocking` (`models.rs:147`) keeps potentially slow filesystem `stat` calls off the async runtime threads.
- **Focused, resilient UI component:** Extracting `AcpAgentsPanel` into `apps/fabro-web/app/components/acp-agents-panel.tsx` (169 lines) keeps `settings-models.tsx` lean, isolates failure/loading states so provider and model controls remain usable during an ACP fetch error, clearly separates the four mutually exclusive states (`demo`, `loaded`, `failed`, `loading`), and renders textual status labels alongside dots with no API-key controls.
- **Thorough behavioral test coverage & accurate docs:** Every layer has targeted behavioral tests (`fabro-util`: 9 tests, `fabro-cli`: 2 tests, `fabro-server`: 8 ACP tests + OpenAPI route conformance, `fabro-web`: 16 tests covering order, exact commands, hints, loading, error/retry, provider independence, and demo mode), and `docs/public/integrations/subscription-cli-agents.mdx` accurately documents server/container `PATH` semantics, `fabro doctor --verbose`, subscription sign-in, and Docker/Daytona sandbox requirements.

### Verification Story
- **Reviewed ref:** `9eebfa920f4cae19e9e93c07e60e9a2e860df43d` (`fabro/run/01M9MYKNTK512BF0JVM19ZQ597` vs `main` at `0f3c703`); confirmed clean working tree before running checks.
- **Tests reviewed:** Yes — reviewed all new and updated tests first (`lib/foundation/fabro-util/src/acp_agents.rs`, `lib/apps/fabro-cli/src/commands/acp_agents.rs`, `lib/apps/fabro-server/src/server/tests/acp_agents.rs`, `apps/fabro-web/app/routes/settings-models.test.tsx`) and executed them directly against HEAD:
  - `ulimit -n 4096 && cargo test -p fabro-util -p fabro-cli acp_agents` — **pass** (`fabro-util`: 9/9, `fabro-cli`: 2/2).
  - `ulimit -n 4096 && cargo test -p fabro-server acp_agents` — **pass** (8/8).
  - `ulimit -n 4096 && cargo test -p fabro-server --features test-support --test it all_spec_routes_are_routable` — **pass** (1/1).
  - `(cd apps/fabro-web && bun test --isolate app/routes/settings-models.test.tsx)` — **pass** (16/16, 40 assertions).
- **Build verified:** Yes — Rust test builds for `fabro-util`, `fabro-cli`, and `fabro-server` (including `fabro-api` codegen) compiled cleanly with zero warnings in changed files; TypeScript typechecking passed in both `lib/packages/fabro-api-client` (`bun run typecheck`) and `apps/fabro-web` (`bun run typecheck`).
- **Security checked:** Yes — verified `RequiredUser` auth on both live and demo routes (`models.rs:144, 175`), zero caller inputs accepted, metadata-only `stat` checks with no subprocess execution or vendor credential reads, host executable paths omitted from JSON responses (`tests/acp_agents.rs:127-149`), generic `500` error text hiding `JoinError` internals (`models.rs:152-157`), React auto-escaping with no `dangerouslySetInnerHTML` or dynamic `href`s, and zero new dependencies.
