# Code Review: Subscription CLI agents in Settings

- **Reviewed ref:** `479fb91870af5ceafc13e7216e54326db40941a4` (`fabro/run/01M9MYKNTK512BF0JVM19ZQ597` vs `main` at `0f3c703`)
- **Working tree at review start:** clean (`git status --short` empty)
- **Triage route / risk:** `Route: feature`, `Risk: none`
- **Review focus:** correctness, architecture, accessibility
- **Verdict:** **Approve** — No Critical or Required findings.

## Summary

The implementation cleanly delivers the full vertical slice specified in `SPEC.md`:

1. Shared ACP agent catalogue and `PATH` executable detection moved into `lib/foundation/fabro-util/src/acp_agents.rs`, reused by `fabro doctor` (`lib/apps/fabro-cli/src/commands/acp_agents.rs`) and the server without duplication.
2. OpenAPI-first `GET /api/v1/acp-agents` (`listAcpAgents`) defined in `docs/public/api-reference/fabro-api.yaml`, with generated Rust (`fabro-api`) and TypeScript (`@qltysh/fabro-api-client`) clients, an authenticated real route running metadata-only detection on `spawn_blocking`, and an isolated `501` demo route that never probes the host.
3. Dedicated `AcpAgentsPanel` component (`apps/fabro-web/app/components/acp-agents-panel.tsx`) rendered immediately below **Providers** on **Settings → Models**, backed by an independent SWR query (`useAcpAgents`) with loading, error/retry, demo, mixed, and all-missing states and no API-key controls.
4. Updated operator guide in `docs/public/integrations/subscription-cli-agents.mdx` accurately explaining Settings → Models, server/container `PATH` semantics, `fabro doctor --verbose`, subscription sign-in, and Docker/Daytona sandbox requirements.

## Build Skills Adherence

- **incremental-implementation:** Delivered in four clean, logical commits (`c16d239`, `17e56aa`, `7c4fcf1`, `ba1b01e`) plus the `bun run test` documentation fix (`121aad7`, `749f09a`).
- **test-driven-development:** Strong behavioral test coverage across all layers (`fabro-util`: 9 unit tests, `fabro-cli`: 2 unit tests, `fabro-server`: 8 ACP tests + OpenAPI conformance, `fabro-web`: 16 render/state tests).
- **frontend-ui-engineering:** Extracted `AcpAgentsPanel` into its own focused 169-line component instead of expanding `settings-models.tsx`; reused `Panel`, `Row`, `Dot`, and `SECONDARY_BUTTON_CLASS`; preserved heading hierarchy (`h1` in `settings.tsx` → `h2` in panels); provided semantic lists (`ul[role="list"]`), textual status labels, and independent failure isolation.
- **api-and-interface-design:** Contract-first OpenAPI definition; generated client types match wire shape; clean public projection omitting internal `binary` and host `path` fields; existing `/api/v1/providers` and model endpoints untouched.
- **context-engineering:** Updated `AGENTS.md` and `SPEC.md` to document `bun run test` (`bun test --isolate`).

## Five-Axis Review

### 1. Correctness
- Matches all four acceptance criteria in `SPEC.md` and the original run goal: exact agent names, binaries, `acp.command` strings, install/login hints, catalogue order, `200` on all-missing hosts, `501` in demo mode, and `fabro doctor` pass/summary/detail preservation.
- All automated checks executed on HEAD `479fb91` passed (see Verification below).

### 2. Readability & Simplicity
- Clear module docstrings, concise helpers, and straightforward control flow across Rust and TypeScript.
- `AcpAgentsPanelBody` cleanly separates its four mutually exclusive display states (demo, loaded, failed, loading).

### 3. Architecture
- `fabro-util::acp_agents` cleanly breaks duplication between `fabro-cli` and `fabro-server` without adding crate dependencies.
- `AcpAgentStatus` is an intentional wire projection (omitting `binary` and host `path`), appropriately generated via `fabro-api` rather than forced into a `with_replacement(...)` alias, following `CLAUDE.md` API type ownership rules.
- Real and demo ACP routes are cleanly split (`models::acp_agent_routes()` vs `models::demo_acp_agent_routes()`) so demo mode can never accidentally invoke the host detector.

### 4. Security
- `GET /api/v1/acp-agents` accepts no caller input (no path/query/body parameters), enforces `RequiredUser` on both real and demo routes, never executes binaries or reads vendor auth files, omits resolved host paths from the API response, and hides internal `JoinError` details behind a generic `500` message while logging server-side.
- Frontend renders all hints and commands through React auto-escaping with no `dangerouslySetInnerHTML` or dynamic `href`s.
- Zero new dependencies introduced.

### 5. Performance
- `detect_acp_agents` runs inside `tokio::task::spawn_blocking`, keeping filesystem `stat` calls across potentially slow/remote `PATH` directories off the Tokio async runtime threads.
- Fixed 4-item catalogue needs no pagination; `useAcpAgents` skips network requests in demo mode (`enabled: !demoMode`) and runs independently of provider/model queries.

## Findings

No **Critical** or **Required** findings.

### Optional

1. **Optional (Portability):** `lib/apps/fabro-server/src/server/tests/acp_agents.rs:24` — `stage_executable` calls `std::fs::Permissions::from_mode(0o755)` unconditionally, while the parent module `lib/apps/fabro-server/src/server/tests.rs:2-3` guards `use std::os::unix::fs::PermissionsExt;` with `#[cfg(unix)]` (as do `fabro-util/src/acp_agents.rs:148` and `fabro-cli/src/commands/acp_agents.rs:88`). CI targets Linux and macOS only, so this does not fail CI, but it breaks compilation of `fabro-server` tests on Windows.
   - **Fix:** Gate line 24 with `#[cfg(unix)]`:
     ```rust
     #[cfg(unix)]
     std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
     ```

2. **Optional (Accessibility — pre-existing base design-system defect, not a regression):** `apps/fabro-web/app/components/acp-agents-panel.tsx:102` and `apps/fabro-web/app/components/acp-agents-panel.tsx:130` — Using `text-fg-muted` (`#4B5768`) over `bg-panel/40` on `bg-page` (`#0F1729`, effective `#181F31`) yields a ~2.24:1 contrast ratio, below WCAG 2.1 AA's 4.5:1 threshold for normal text. This is inherited from the base design system (`--color-fg-muted` in `apps/fabro-web/app/app.css:73`, identically used by `ProviderStatus` in `settings-models.tsx:194` and `Toggle` in `settings-panel.tsx:177`), so matching `Providers` here is consistent, not a regression.
   - **Fix:** Consider raising `--color-fg-muted` globally in `apps/fabro-web/app/app.css` to meet ≥4.5:1 against panel surfaces, or using `text-fg-3` (`#A8B5C5`, ~7.89:1) for status/loading copy.

3. **Optional (Accessibility / UX):** `apps/fabro-web/app/components/acp-agents-panel.tsx:35-40, 85-105` — Two small state-feedback improvements:
   - Add `aria-busy="true"` to the loading `role="status"` element at line 102 so assistive technologies announce the busy state.
   - Pass `retrying={query.isValidating}` into `AcpAgentsPanelBody` so clicking **Try again** in the error state disables the button and reflects pending status (`aria-busy={retrying}`) while SWR revalidates (SWR retains `query.error` until the retry resolves).

4. **Optional (FYI — Edge case):** `lib/apps/fabro-server/src/server/handler/models.rs:145` — `list_acp_agents` reads `PATH` via `state.config_env_lookup(EnvVars::PATH)` (`Option<String>`, backed by `std::env::var(name).ok()`), whereas `fabro doctor` uses `std::env::var_os(EnvVars::PATH)` (`Option<OsString>`). On Unix hosts with a non-UTF-8 byte in `PATH`, the server would treat `PATH` as unset while `fabro doctor` succeeds. Reusing `config_env_lookup` is cleanly aligned with `AppState`'s existing test seam, so only change this if non-UTF-8 `PATH` support is needed.

### Nit

5. **Nit (Responsive future-proofing):** `apps/fabro-web/app/components/acp-agents-panel.tsx:22-23, 122-125` — Because `<code className={CODE_CLASS}>` in `Row.help` is a direct flex child (`flex flex-wrap`), adding `min-w-0 max-w-full` to `CODE_CLASS` ensures even a future unhyphenated `acp.command` without spaces/hyphens wraps cleanly inside narrow columns. All four current commands contain hyphens or spaces and wrap today.

## Verification

Commands run against clean HEAD `479fb91870af5ceafc13e7216e54326db40941a4`:

- `ulimit -n 4096 && cargo test -p fabro-util -p fabro-cli acp_agents` — **pass** (`fabro-util`: 9/9, `fabro-cli`: 2/2)
- `ulimit -n 4096 && cargo test -p fabro-server acp_agents && cargo test -p fabro-server list_providers` — **pass** (`acp_agents`: 8/8, `list_providers`: 2/2)
- `ulimit -n 4096 && cargo test -p fabro-server --features test-support --test it all_spec_routes_are_routable` — **pass** (1/1)
- `ulimit -n 4096 && cargo test -p fabro-api` — **pass** (all round-trip/schema parity tests green)
- `(cd lib/packages/fabro-api-client && bun run typecheck)` — **pass**
- `(cd apps/fabro-web && bun run typecheck && bun run test && bun run build)` — **pass** (850/850 tests across 93 files including 16/16 in `settings-models.test.tsx`; production build succeeded in 80ms)
- Note: `cargo-nextest` and `rustup` (`+nightly-2026-04-14`) are not installed in this sandbox environment, so `cargo test` was used instead of `cargo nextest`, and pinned nightly `fmt`/`clippy` could not be re-run (system `cargo clippy` 1.100 reported zero warnings in any file touched by this change and only pre-existing lints in untouched crates).
