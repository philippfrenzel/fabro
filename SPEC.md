# Fabro subscription CLI agents in Settings — V1

Status: proposed

## Objective

In Settings → Models, workflow authors and server operators can see which subscription CLI agents Fabro can find on the server process's `PATH`, find the exact workflow command for each agent, and get install and sign-in instructions for missing agents. This is one capability spanning shared detection, a read-only API, the settings UI, and the integration guide.

## Assumptions

- A dedicated **Subscription CLI agents (ACP)** panel immediately below **Providers** gives subscription agents the same visibility as API providers while keeping their installation status and setup instructions easy to scan.
- Demo mode shows **Host installation status is unavailable in demo mode**. The demo router does not run host detection. See [the approval question](tasks/questions.md).

## Agent catalogue and detection

| Agent | Executable on `PATH` | `acp.command` | Install | Sign in |
| --- | --- | --- | --- | --- |
| Claude Code | `claude-agent-acp` | `claude-agent-acp` | `npm install -g @agentclientprotocol/claude-agent-acp` | `claude auth login` |
| OpenAI Codex | `codex-acp` | `codex-acp` | `npm install -g @agentclientprotocol/codex-acp` | `codex login` |
| Google Antigravity | `agy` | `agy acp` | Antigravity CLI 1.5.0 or later | `agy acp --login` |
| Gemini CLI | `gemini` | `gemini --acp` | `npm install -g @google/gemini-cli` | Run `gemini` and choose **Login with Google** |

Use one shared catalogue and one detection implementation in `fabro-util`, which the CLI and server already depend on. Feed in the `PATH` of the process doing the check and retain the first matching executable path for the doctor report. Preserve directory order, the Unix regular-file and executable-bit checks, and the Windows bare-name, `.exe`, and `.cmd` candidates. An unset `PATH` yields four missing agents. Preserve the informational `fabro doctor` result, including its pass status when every agent is missing and its existing summary and verbose details.

`installed` means Fabro found the executable on the server process's `PATH`. Detection checks file metadata only. Version compatibility, ACP support, subscription sign-in, and whether an agent is available inside a run sandbox require separate setup or verification.

## API contract

Define `GET /api/v1/acp-agents` in `docs/public/api-reference/fabro-api.yaml` before editing the router or clients. Use operation ID `listAcpAgents`, the `Models` tag, and the existing user-access policy for provider reads (`RequiredUser` on the real route). Follow Fabro's error response conventions. The operation takes no input and returns `200` with an `AcpAgentList` envelope. The fixed catalogue is returned in full in the table's order, including when every agent is missing. Pagination is unnecessary for these four entries.

Each `AcpAgentStatus` item has these required fields:

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | string | Agent display name |
| `acp_command` | string | Exact workflow attribute value |
| `installed` | boolean | Whether the server process can find the preset executable on `PATH` |
| `install_hint` | string | Human-readable installation instructions from the shared catalogue |
| `login_hint` | string | Human-readable subscription sign-in instructions from the shared catalogue |

The response is `{ "data": [ ... ] }`. The server recomputes status from its own environment when requested. The public projection exposes the five fields above. The doctor remains the local surface for resolved executable paths. Document the demo router's existing `501` response with `ErrorResponse` for unsupported operations. Keep the existing `/api/v1/providers` contract and model/provider operations intact.

## Settings and documentation

- Fetch the new endpoint with the generated TypeScript `ModelsApi` and an independent SWR query on Settings → Models. Reuse the settings panel, row, and status styles. Render all four agents regardless of whether any API provider is configured or the unconfigured providers are expanded.
- Each row shows the name, a textual **Installed** or **Not found on server PATH** status, and the literal `acp.command` value as readable, selectable code. Missing rows show both setup hints. Use text and code formatting for hints and ensure commands wrap at narrow widths. Agent rows contain no provider API-key controls.
- Show a loading state while fetching and a panel-level message when status is unavailable. A failed fetch must never appear as four missing agents. Failures in the ACP request leave the provider list and model controls usable. Use the existing demo-mode context to display the demo message without fetching host status.
- In `docs/public/integrations/subscription-cli-agents.mdx`, point readers to Settings → Models, explain the meaning of its server `PATH` check and where to find commands and hints, and keep the `fabro doctor --verbose` guidance. Explain that agents use their own subscription login, and that Docker and Daytona still require installation and sign-in credentials in the run environment. If Fabro itself runs in a container, its server process sees that container's `PATH`.

## Tech stack and project structure

| Location | Responsibility |
| --- | --- |
| `lib/foundation/fabro-util/src/` | Shared Rust 2024 preset catalogue, lookup, and deterministic unit tests |
| `lib/apps/fabro-cli/src/commands/acp_agents.rs` | Doctor-specific formatting and report regression tests |
| `docs/public/api-reference/fabro-api.yaml` and `lib/foundation/fabro-api/` | OpenAPI 3.1 contract and generated Rust interface |
| `lib/apps/fabro-server/src/server/handler/` | Axum 0.8 real and demo routes, with API assertions in existing server test modules |
| `lib/packages/fabro-api-client/` | Generated TypeScript Axios client |
| `apps/fabro-web/app/routes/settings-models.tsx` and `app/lib/queries.ts` under `apps/fabro-web` | React 19 settings panels and SWR data access, with focused Bun render coverage |
| `docs/public/integrations/subscription-cli-agents.mdx` | Operator and workflow-author guidance |

## Code style

Use repository Rust imports, rustfmt, clippy, and existing response conventions. The existing provider handler illustrates the typed JSON style:

```rust
(StatusCode::OK, Json(ProviderList { data })).into_response()
```

Reuse an existing Rust type via `with_replacement(...)` only when its semantics and serde shape match the schema. The new wire status is an intentionally separate projection of the detection result, which includes the doctor-only path. Consume generated types in React, use the existing query layer for server data, and render from query state.

## Commands

Run from the repository root unless a subshell changes directories.

```sh
cargo build -p fabro-api
(cd lib/packages/fabro-api-client && bun run generate && bun run typecheck)
cargo build -p fabro-server -p fabro-cli
ulimit -n 4096 && cargo nextest run -p fabro-util -p fabro-cli -p fabro-server
cargo +nightly-2026-04-14 fmt --check --all
cargo +nightly-2026-04-14 clippy -p fabro-util -p fabro-cli -p fabro-server --all-targets -- -D warnings
(cd apps/fabro-web && bun run typecheck && bun run test && bun run build)
```

For manual verification, run `fabro server start` in one terminal and `(cd apps/fabro-web && bun run dev)` in another. Open Settings → Models on the local server, then run `fabro doctor --verbose` with the same `PATH` as the server for a status comparison. Refresh settings after changing the installed fixtures.

## Testing strategy

- Keep executable lookup tests with the shared detector. Use synthetic files in temporary directories and explicit `PATH` values. Cover catalogue uniqueness, exact command strings, mixed and empty results, unset `PATH`, first executable match, Unix non-executable files and directories, and Windows shim handling where available. Avoid changing process-wide `PATH` in parallel tests.
- Keep doctor coverage for installed and missing rows, verbose instructions, and the optional pass summary. Verify detector results and doctor rendering independently.
- Use Axum router tests and existing OpenAPI conformance coverage for the API. Check the typed envelope, catalogue order, exact commands, boolean statuses, authorized access, rejection without a user in authenticated mode, and demo isolation. Use controlled detection inputs or compare route output against the shared detector with the same process environment.
- Use Bun and the existing React settings test harness to verify mixed and all-missing data, both hints on missing rows, exact commands, loading and failure states, and continued usability of the API-provider section when the ACP endpoint fails. Check the normal settings route at desktop and narrow widths, including readable status labels and wrapping commands.

## Boundaries

- **Always do** — Start from OpenAPI, use the shared detection code, generate both API interfaces through repository tooling, and keep tests independent of real vendor credentials. Triage recorded no elevated risk. Review correctness, architecture, and accessibility.
- **Ask first** — Changes beyond the feature that affect authentication rules, expose more host information, add dependencies, introduce persisted state, or require a deployment.
- **Never do** — Execute, install, or sign in to an agent from the endpoint or settings page. Read vendor auth stores, return credentials or executable paths, or accept executable names or commands from API callers. Use the live host probe for demo requests.

## Acceptance criteria

1. Doctor and the server use the same four presets and executable lookup. Given the same `PATH`, they agree on which agents are installed. Existing doctor output still reports missing agents as optional.
2. The OpenAPI-defined, generated-client-compatible endpoint returns four ordered records with the exact command values, statuses, and hints. An authenticated request in normal mode receives only the defined fields. An all-missing host still returns `200`. Demo requests never report the actual host's status.
3. Settings → Models shows all four agents beside the API providers, each with a text status and its exact workflow command. Missing agents show install and sign-in hints. Agent rows have no API-key controls. Loading or failed ACP requests leave API-provider controls usable.
4. The subscription-agent guide explains where to find the settings, what the server `PATH` check means, how subscription sign-in works, and what a separate run sandbox needs.

## Out of scope

- Vendor account, version, or ACP handshake checks.
- Installation and login automation, arbitrary agent discovery, and sandbox inventory.
- Changes to workflow execution, model routing, or provider credential management.

## Open questions

See [questions for the approval gate](tasks/questions.md).
