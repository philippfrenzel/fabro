Source spec: SPEC.md

# Subscription CLI agents in Settings

Settings → Models will show four subscription CLI agents below Providers. Each row will show whether the Fabro server process can find the preset executable on its PATH, the workflow command, and setup hints when the executable is missing.

## Dependencies and decisions

1. The shared catalogue and executable lookup in `fabro-util` feed both doctor and the live API. Doctor retains the resolved path for verbose output.
2. The OpenAPI contract defines the public status projection and drives the Rust and TypeScript interfaces. The live route combines the generated Rust types with the shared detector. The demo route uses the existing unsupported-operation response builder.
3. The generated TypeScript `ModelsApi` feeds an independent Settings query. The guide documents the verified workflow-author experience after the panel is in place.

The detector takes an explicit PATH for deterministic tests without process-wide environment mutation. Both callers supply their own process PATH. The check reads file metadata on demand. It provides no account, version, ACP compatibility, or sandbox readiness signal. The public response contains no host paths or credentials. Agent commands remain workflow configuration and are never executed by the status check.

Both current routers merge `models::routes()`. Attach the live ACP handler only to the real router and register the existing typed `501` response on the demo router. The plan uses the spec's proposed demo message pending Q1 in [questions.md](questions.md).

## Tasks

### 1. Preserve the doctor report through shared detection

Move the four ordered presets, hints and PATH lookup into `fabro-util`. Retain doctor-specific formatting in the CLI and move lookup tests alongside the implementation.

- [ ] An explicit PATH produces the first matching executable per preset. Unix lookup requires a regular file with an executable bit. Windows tries the bare name, `.exe`, then `.cmd` within each directory.
- [ ] The catalogue preserves all four names, commands and hints. Unset PATH and fixture directories with no matches produce four missing results.
- [ ] Doctor preserves its pass status, summaries, warning details and installed-path/sign-in output for mixed and all-missing fixture results.

Verification — Run `cargo nextest run -p fabro-util -p fabro-cli -- acp_agents` and `cargo build -p fabro-cli`. Use temporary executable and non-executable files, a directory named like a binary, ordered duplicate matches and Windows shim cases on Windows. Run `fabro doctor --verbose` with a fixture PATH to check the displayed result.

- Dependencies — None.
- Likely files — `lib/foundation/fabro-util/src/{lib.rs,acp_agents.rs}` and `lib/apps/fabro-cli/src/commands/acp_agents.rs`.
- Estimated scope — Medium, 3 files.

### 2. Serve ACP installation status to authenticated clients

Define `GET /api/v1/acp-agents` first in OpenAPI as `listAcpAgents` under Models. Generate the Rust interface and wire the real and demo routes. Add contract and access coverage in the existing server tests.

- [ ] The real route uses `RequiredUser` and returns `200` with four `data` records in catalogue order, including when all are missing. Each record has exactly `name`, `acp_command`, `installed`, `install_hint` and `login_hint`. Status is computed from server PATH per request.
- [ ] In authenticated mode a request without a user is rejected using the provider-read policy. The demo router returns the documented `501` with `ErrorResponse` through its own route, independent of the live detector.
- [ ] The schema generates the typed Rust operation and existing model and provider endpoints retain their behavior.

Verification — Run `cargo build -p fabro-api -p fabro-server` and `cargo nextest run -p fabro-server -- acp_agents all_spec_routes_are_routable list_providers`. In router tests, compare the live response with detection under the same explicit or process PATH, assert JSON keys separately, and verify normal/authenticated and demo cases. Run the all-missing and mixed comparison with controlled child-process PATH fixtures at the first checkpoint if the router tests use the inherited PATH.

- Dependencies — Task 1.
- Likely files — `docs/public/api-reference/fabro-api.yaml`, `lib/apps/fabro-server/src/server/handler/{mod.rs,models.rs}` and `lib/apps/fabro-server/src/server/tests.rs`.
- Estimated scope — Medium, 4 files.

### 3. Render the subscription agents in Settings

Regenerate the TypeScript client from Task 2's contract, add a query key and an independent SWR query, and render the panel on Settings → Models using the existing settings components.

- [ ] The panel sits immediately below Providers and shows all four agents regardless of configured providers or expansion state. Each row has a name, an Installed or Not found on server PATH label and the exact selectable `acp.command`. The commands are `claude-agent-acp`, `codex-acp`, `agy acp` and `gemini --acp`.
- [ ] Missing rows show both install and subscription sign-in hints with readable, wrapping code where applicable. Agent rows contain no API-key controls.
- [ ] Loading, fetch failure and demo have distinct panel states. A failed fetch never renders missing rows or blocks provider and model controls. For the spec's demo default, the panel displays “Host installation status is unavailable in demo mode” and skips the request.

Verification — Run `(cd lib/packages/fabro-api-client && bun run generate && bun run typecheck)` and `(cd apps/fabro-web && bun run typecheck && bun test app/routes/settings-models.test.tsx && bun run build)`. Use the existing React test harness for mixed, all-missing, loading, failed and demo states, including the disabled demo query and provider controls during failure. At the final checkpoint inspect the normal route at desktop and narrow widths for status legibility and command wrapping.

- Dependencies — Task 2.
- Likely files — Generated `lib/packages/fabro-api-client/src/` outputs, `apps/fabro-web/app/lib/{queries.ts,query-keys.ts}` and `apps/fabro-web/app/routes/{settings-models.tsx,settings-models.test.tsx}`.
- Estimated scope — Medium, 4 authored files plus generated outputs.

### 4. Document the operator setup path

Update the subscription CLI agents guide to explain how to use the panel to choose a workflow command and set up an agent.

- [ ] The guide points to Settings → Models, describes the four commands and missing-agent hints, and retains `fabro doctor --verbose` as the local comparison.
- [ ] The guide explains that status reflects the server process's PATH, including the server container's PATH when applicable. Installation status alone conveys no information about version, ACP compatibility or login.
- [ ] The guide explains subscription sign-in and the need for installed agents and sign-in credentials in Docker and Daytona run environments.

Verification — Compare the guide against the approved spec, the rendered panel and all four catalogue rows. Check the MDX preview and links with the repository's docs tooling where available.

- Dependencies — Task 3 for the final wording and comparison.
- Likely file — `docs/public/integrations/subscription-cli-agents.mdx`.
- Estimated scope — Small, 1 file.

## Checkpoints

### After tasks 1–2

- [ ] Build CLI and server, pass focused Rust tests and OpenAPI route conformance, and confirm doctor and the live endpoint agree when started with the same controlled PATH. Exercise an all-missing and a mixed fixture. Confirm the demo endpoint returns only its unsupported-operation error even when the live fixture has an executable.

### After tasks 3–4

- [ ] Run `ulimit -n 4096 && cargo nextest run -p fabro-util -p fabro-cli -p fabro-server`, `cargo +nightly-2026-04-14 fmt --check --all`, and `cargo +nightly-2026-04-14 clippy -p fabro-util -p fabro-cli -p fabro-server --all-targets -- -D warnings`. Pass TypeScript client typecheck and web typecheck, tests and build.
- [ ] Start `fabro server start` and the web dev build, then verify Settings → Models at desktop and narrow widths with mixed and all-missing status. Exercise an ACP API failure and demo mode while checking the existing model and provider controls.
- [ ] Review correctness, architecture, accessibility, generated changes, and alignment with the guide. Apply the project's testing, integration, documentation and review checks before handing off for approval.

## Open question

Demo display is the sole approval question. The unavailable message is the working assumption in the spec. Either display option must avoid probing the server host.
