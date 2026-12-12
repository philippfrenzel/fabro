# Spec — ACP run observability V1

## Objective

A Fabro operator can open or attach to a workflow run and see the activity and consumption its Claude Code, Codex or Antigravity ACP agent reported. The same recorded evidence drives live observation and the completed stage view. A backend that reports only part of the data should still produce a useful view.

[Capability map](spec/capability-map.md)

## Decisions

- **Q1 — Historical ACP runs (A).** Include existing runs when their ACP records are retained. The projection and API criteria now require recovery for completed, caught-up runs while preserving published event IDs and cursors.
- **Q2 — Agent thought visibility (A).** Make thoughts expandable in the web stage view. The web and CLI criteria now require deliberate expansion on the web and exclude thought text from normal readable CLI progress, attach and replay. Raw recorded events still carry the original masked text.
- **Q3 — Retry history (A).** Show the latest attempt in the stage view and retain earlier attempts in the event stream. The projection and retry tests now explicitly require clearing the stage's previous ACP activity and metrics when a retry starts.

## Source contract

The pinned Petri revision `db6d8c56c306cabb00a8ca7b67d665eceb6d34d8` records ACP as a custom `step.progress.recorded` payload. The outer envelope carries `kind: "acp"`, `node`, `firing`, `attempt` and `scope`. The event carries `session_id`, `seq`, optional `tool_call_id`, `method` and, for `session/update`, `update`. Its discriminator is `update.sessionUpdate`. Petri increments `seq` per client connection. Petri masks the event before recording it. Other ACP methods, including permission exchanges, can occur in the same envelope kind. ACP tool updates carry `toolCallId` in the update object, and the running wire status is `in_progress`.

Petri stores final `acp.turns`, `acp.usage` and optional `acp.context` under `step.finished` outcome `metrics.custom`. `acp.usage` is the existing lithos-llm `Usage` shape. Token buckets come from prompt responses, and cost comes from the latest valid USD report. The live `usage_update` supplies a context pair `used` and `size` and can supply cumulative `cost.amount` in `cost.currency`. Missing usage extensions can result in default zero token counters. ACP progress provides no authoritative assistant message or prompt-turn boundary, or actual model metadata.

## Requirements

### acp-projection

- Decode relevant updates from the existing Petri records. Assign them by the run's canonical execution and firing identity and the attempt on the step. Within an attempt, scope sequence and tool-call correlation to the ACP session. Preserve recorded order within a session and use the existing stream order across stage activity. Repeated delivery of the same recorded event is idempotent. Parallel branches, repeated visits, sessions and retries can reuse labels or tool IDs without sharing state. Keep hook and permission exchanges out of the stage activity fold.
- Append consecutive text chunks of the same speaker category in one session in order, preserving whitespace. A tool, plan, session or speaker change ends that display group. Usage updates do not split text. These are display groups with recorded timestamps and sequence positions. Turn count comes from `acp.turns`. Skip unsupported content blocks gracefully, and keep their source records accessible via the event stream.
- Fold `tool_call` and `tool_call_update` into one visible entry per call. Accept a call first seen in an update. Retain previously reported fields when the update omits them. Surface title or kind, status, and supplied details such as raw input, raw output and text or diff content. Keep the first appearance as the thread position and preserve the reported completion or failure. Extend the recorded tool reader in `host_tools.rs` to find terminal ACP calls using correlated title or kind, retaining the existing Pebble results and their record order. Permission requests alone produce no completed-call result.
- Project the latest reported plan in its reported order, with contents, statuses and priorities when supplied. Replace it on a valid new plan, including an explicitly empty plan. Track the most recent valid context and cumulative USD cost independently so a partial or invalid update preserves the last valid value. Normalize USD to the existing provider-reported integer micros representation. An invalid or non-USD cost supplies no USD amount.
- Apply valid terminal token buckets, cost, context and turns as authoritative values for the same attempt. Use the last valid live observation when the corresponding terminal context or cost is missing. Repeated live cost reports and the terminal copy must never be added together. Preserve reported zero cost and zero used context when present. Missing token totals in flight and default empty terminal token counters must not read as evidence that zero tokens were consumed. A positive context size can yield a percentage. A zero size cannot yield one. Failed or cancelled attempts retain any activity and metrics they actually recorded.
- Clear the earlier attempt's ACP activity and metrics from the stage projection when a retry starts. Keep earlier attempts available in the existing event stream. Feed the latest attempt's ACP usage into the existing stage usage and run totals, including mixed-backend runs. Keep the existing per-stage rollup policy across retries and visits. ACP usage without an actual model is unattributed in per-model totals. Context is a snapshot and turns are per attempt. Preserve the existing timing semantics and lifecycle.
- Reuse the projector's durable record source. Support projection deserialization when ACP fields are absent. An already-complete stored projection gains ACP evidence from retained records even when no new records arrive. Preserve existing event IDs, stream sequence and control state across refresh or rebuild. A missing or unreadable record history leaves the stored run readable with whatever evidence exists.

### acp-api

- Start in `docs/public/api-reference/fabro-api.yaml`. Extend `RunProjection.stages` with an additive optional ACP projection holding the ordered activity, current plan, reported turns and context evidence. Reuse `StageProjection.usage` for tokens and USD cost and document when each is available. Use canonical shared Rust types for wire-equivalent schemas through `fabro-api/build.rs` and regenerate the TypeScript client. Give clients a documented representation of pending, running, completed and failed tools and tolerate unrecognized metadata.
- Serve it through the existing run state endpoint. Return the latest ACP context through the existing stage context-window endpoint, using live or stored staleness and the recorded used/size semantics. Preserve the endpoint's availability reasons. Leave model, provider, count method and breakdown unspecified when the ACP source does not report them. Continue serving run usage through the existing stage rows and totals. Historical or non-ACP responses without the optional ACP projection remain valid for clients.
- Keep the public run event envelope and stream cursor contract. Continue enforcing the existing run and stage access controls. Use only recorded, masked activity for the projection. Render tool output and agent-generated content as untrusted display data. No raw permission request payload or extra unmasked data enters the view.

### acp-web

- In the existing agent stage, show assistant text in Chat and ACP messages and tools in Thread. Show each tool once with its latest reported status and inspectable supplied details. A final outcome response serves as a fallback when no assistant text was recorded. When chunks already supply the answer, avoid a second copy from the outcome.
- Show the latest agent plan with its priorities and statuses. Keep thought text collapsed until the user expands it. Use the existing stage insights and run usage surfaces for reported tokens and USD cost, and show the turn count and used/size context within the stage. Reported values appear while the run is live as records arrive. Terminal values remain visible on reload. Unavailable quantities and the model name are omitted or identified as unavailable.
- Reuse the existing live invalidation path and available stage controls for navigation and inspection. A user can switch between ACP and Pebble stages in the same run and see only the selected stage's information. Missing ACP data falls back to the existing stage shell and duration.

### acp-cli

- Surface assistant activity, tool names and lifecycle, and plan changes in existing interactive and noninteractive run progress and readable attach or event replay where those paths consume Petri progress. Omit thought text from normal readable output. Coalesce chunk or patch noise into readable progress and retain stage identity in parallel output. Flush any buffered assistant text at a visible activity boundary or attempt finish, including when the run fails. Follow existing terminal output sanitization.
- Surface latest reported context and cost during progress at the renderer's normal update cadence, and include the terminal turns, available token buckets, cost and context in the stage completion summary. Keep the raw JSON output faithful to recorded events and preserve existing verbosity controls. A missing metric produces no invented output or model attribution.

## Commands

These commands are for the subsequent build and verification stages.

```sh
cargo build -p fabro-api
(cd lib/packages/fabro-api-client && bun run generate)
cargo build --workspace
cargo nextest run -p fabro-petri -p fabro-types -p fabro-api -p fabro-server -p fabro-cli
cargo +nightly-2026-04-14 fmt --check --all
cargo +nightly-2026-04-14 clippy --workspace --all-targets -- -D warnings
(cd apps/fabro-web && bun run test && bun run typecheck && bun run build)
```

For manual verification, start the built server with `cargo run -p fabro-cli -- server start` and rebuild web assets with `(cd apps/fabro-web && bun run dev)`. Open an ACP fixture run and compare live and completed stage views with its event stream and attached CLI.

## Project structure

| Area | Existing entry points |
| --- | --- |
| Decoder, projection and replay | `lib/components/fabro-petri/src/projection/{progress,engine}.rs`, `src/projector/`, `src/host_tools.rs` within the same crate |
| Shared types and usage | `lib/foundation/fabro-types/src/{run_projection,usage_rollup}.rs` |
| API contract and serving | `docs/public/api-reference/fabro-api.yaml`, `lib/foundation/fabro-api/{build.rs,tests/}`, `lib/apps/fabro-server/src/server/handler/{runs,usage}.rs`, `lib/packages/fabro-api-client/src/` |
| Web stage and live refresh | `apps/fabro-web/app/routes/run-stages.tsx`, stage insights components and `app/lib/run-events.ts` |
| CLI progress and pretty event rendering | `lib/apps/fabro-cli/src/commands/run/{run_progress/,petri_stream.rs}` |

## Code style

Follow the Rust type-import and module-qualified function rules in `CLAUDE.md`. Use optional fields with serde defaults for additive persisted data, and use strum for new enums that map to fixed strings. The existing stage field illustrates the compatibility convention.

```rust
#[serde(default, skip_serializing_if = "Option::is_none")]
pub agent: Option<SessionProjection>,
```

Use typed generated API data in the web views and reuse existing usage formatters. Follow `docs/internal/react-effects-policy.md` for any change to update handling. Keep backend-specific decoding in Fabro's Petri adapter and share it with readers where practical.

## Testing strategy and acceptance criteria

1. **Projection, correlation and replay.** In `fabro-petri` tests, replay a fixture with interleaved message and thought chunks, sparse tool patches, a failed call, a replaced and cleared plan, and live usage updates. Assert the ordered text groups, one entry per tool, latest plan and context, and matched terminal calls. Reuse tool IDs and sequences across parallel executions, repeated visits, sessions and retries. Assert stage isolation, harmless duplicate delivery, and equivalent incremental and full replay results. Include unknown and malformed updates and ACP permission records. Verify existing Pebble fixtures still pass.
2. **Metrics and run totals.** Test live and terminal values, cache and reasoning token buckets, multiple cumulative USD updates, invalid and non-USD cost, retained live values when terminal fields are absent, and reported zero and missing data. Start a retry and verify the prior attempt's ACP activity and metrics are cleared from the stage, remain in the event stream, and do not leak into the new attempt. Assert each eligible stage contributes once to mixed-backend totals and unknown ACP models are absent from model rows. Cover failure without a terminal metrics payload.
3. **API and compatibility.** Round-trip populated and absent ACP projections, including deserialization of a pre-change stored projection. Check OpenAPI JSON parity and Rust type identity for each new replacement. Verify the existing run state, usage and context-window endpoints return the relevant values with normal access controls, and the event stream retains its existing payload and cursor. Upgrade a fixture with a completed, caught-up old projection and confirm recovery from retained records without re-emitting its stream or altering existing cursors.
4. **Web.** In the existing run-stage tests, confirm ACP chat text, one evolving tool row and inspectable details, plan, usage, context and turn count. Verify thought text is collapsed initially and appears on expansion. Check for duplicate final answers, stage switching, and empty and unavailable cases. Exercise live update through reload with a representative ACP fixture. Verify a Pebble stage still uses its existing chat, thread and insights.
5. **CLI.** Add focused fixtures for both progress and pretty events. Confirm readable assistant text, tool status, plan and usage/context while following, and terminal metrics on exit. Verify thought text is absent from normal readable output and preserved in raw events. Include interleaved stages, incomplete records and a Pebble regression check.

Use deterministic recorded fixtures in the appropriate crate or Bun tests under `docs/internal/testing-strategy.md`. Verification can use a scripted ACP peer with the same Petri wire shape. Provider login and paid runs are optional and outside the default test commands.

## Boundaries

- **Always do.** Start API edits in OpenAPI. Use committed Petri records as the source, and preserve existing run access, masking and replay semantics. Triage recorded risk as none and called for correctness and architecture review. Read the applicable event, testing, React and migration strategy docs before changing those areas.
- **Ask first.** Obtain scope approval for new dependency or provider requirements, a database schema change, or an upgrade strategy that clears persisted views or resets event cursors. The proposed history behavior assumes an upgrade path within the existing record and projection storage.
- **Never do.** Edit Petri or update its dependency pin, infer the actual model from the executable or configuration label, price ACP data from a model catalog, expose unmasked payloads, or create Fabro platform records that restate Petri events.

## Out of scope and follow-up

Capture the actual model reported by the agent in `session/new` in a future Petri change, then surface that value in Fabro. The pinned Petri implementation reads the session ID and emits no model metadata from that response.

## Open questions

No open questions.
