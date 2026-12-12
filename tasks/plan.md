Source spec: SPEC.md

# ACP run observability implementation plan

The plan uses the defaults in [questions.md](questions.md). It adds ACP evidence to the existing run state, usage, context-window and CLI surfaces. The follow-up for the actual model reported by `session/new` is recorded in the spec. Petri and its dependency pin are outside this change.

## Dependencies and design

- The authoritative input is the masked Petri record. Match its canonical execution and firing, validate the active attempt, and correlate sequence and tool IDs within the ACP session. Use the existing stream order to interleave activity. Keep fold bookkeeping private and backward compatible with serialized state.
- Each new API slice starts in OpenAPI. Add the corresponding canonical Fabro type and `with_replacement` parity test, then build `fabro-api` and regenerate the TypeScript client as part of that slice. Reuse the existing run state and stage usage fields and the current event cursor contract.
- Dependency order is 1 → 2 → 3 → 4 for the shared projection contract. Historical refresh (5) uses the completed fold from 1–4. The CLI observer (6) uses the decoder and metric rules from 1–4 and can proceed independently of historical refresh. Pretty replay (7) reuses the CLI observer from 6.
- Read the applicable event, testing, React, migration, logging and error-handling strategy docs before changing those paths. Use focused regression fixtures for each slice and a mixed-backend recorded fixture at the final checkpoint.

## 1. Read ACP messages in stage Chat and Thread

**Work.** Add the optional ACP projection and text activity in OpenAPI first. Implement the shared decoder in the Petri adapter and wire the progress fold, retry start and run state response. Render text in the existing stage tabs and reuse current live invalidation.

**Acceptance criteria**

- Assistant chunks reach Chat and Thread in order with whitespace intact. The web thought text requires explicit expansion. Existing outcome text is a fallback for stages with no assistant chunks.
- Consecutive text folds by session and speaker. A session, speaker, tool or plan boundary closes the group. Usage updates leave it open. Groups retain their timestamps and sequence positions. Unsupported blocks and unrelated ACP methods are safe to replay.
- Canonical execution/firing, attempt and session isolate concurrent branches, repeat visits and reused IDs. Duplicate delivery is harmless. Starting a retry clears ACP text and stale outcome fallback. Old and non-ACP projections still deserialize.

**Verification.** Replay interleaved and duplicate envelopes in `fabro-petri`. Check replacement type identity and JSON parity in `fabro-api`. In the Bun stage tests, exercise live invalidation, fallback, thought expansion and ACP/Pebble stage switching. Run the API build, client generation and web typecheck.

**Dependencies.** Existing Petri and run state contracts. Inspect the projector's caught-up snapshot path alongside this slice to prove task 5 can preserve published cursors.

**Likely touchpoints.** OpenAPI and canonical projection types, API replacement and generated client, Petri progress/lifecycle fold, stage tabs and focused fixtures. **Scope.** Medium behavioral slice with generated and parity files.

## 2. Inspect an ACP tool call across its lifecycle

**Work.** Add the tool activity representation in OpenAPI, then share sparse patch handling between the projection and test-support recorded tool reader. Show inspectable calls in the existing stage Thread.

**Acceptance criteria**

- A tool appears at its first recorded position and updates in place, including when first seen as a patch. Correlation uses execution, firing, attempt, session and call ID. Omitted fields retain their previous values.
- Thread shows reported title or kind, status and supplied raw input, raw output, text or diff as untrusted display data. Pending, running, completed and failed states have documented semantics. Unrecognized metadata is tolerated.
- The recorded tool reader finds terminal ACP calls by correlated title or kind in record order alongside Pebble calls. Permission and hook exchanges alone produce no call result.

**Verification.** Replay sparse and failed calls, completion-first patches, reused IDs, duplicate terminal delivery and mixed Pebble results. Run focused `fabro-petri`, API parity and Bun thread tests. Verify one row updates in place and opens its recorded details.

**Dependencies.** Task 1. **Likely touchpoints.** ACP projection and schema/client, `host_tools.rs` test-support reader, stage Thread and fixtures. **Scope.** Medium behavioral slice.

### Checkpoint after tasks 1–2

Build the API and typecheck the generated client consumer. Replay one interleaved ACP/Pebble run and check that the same saved event order produces the same stage activity incrementally and from scratch. Confirm that historical refresh can update a projection without assigning stream rows.

## 3. Follow the agent's current plan

**Work.** Add the optional plan fields in OpenAPI, fold valid plan replacements and render the latest plan in the stage view.

**Acceptance criteria**

- The stage displays entries in reported order with contents and supplied statuses and priorities. An explicitly empty plan clears it.
- A valid plan splits text groups. Partial or malformed payloads leave the last valid plan readable. Retry and stage-switch behavior follows the selected attempt and stage.

**Verification.** Replay replacement, empty and malformed plans in `fabro-petri`. Check schema parity and client types. Run Bun stage tests and inspect a live plan replacement in the fixture run.

**Dependencies.** Task 2 in the shared activity changeset. **Likely touchpoints.** ACP schema/types/client, ACP fold, stage plan rendering and fixtures. **Scope.** Medium.

## 4. See reported context, turns, tokens and cost

**Work.** Document availability in OpenAPI first. Extend the shared fold with live and terminal metrics. Serve context through the existing stage context-window endpoint and reuse stage insights and run usage for the reported values.

**Acceptance criteria**

- Last valid live context and cumulative USD cost update independently. Terminal values take precedence field by field, with valid live context and cost as fallbacks. USD uses provider-reported integer micros. Repeated costs never add together. Reported zeros survive. Missing or default-empty token counters remain unavailable in the ACP presentation.
- The stage shows available token buckets, cost, turns and context live or on reload as recorded. Failed and cancelled attempts keep recorded evidence until a new attempt starts. Positive size permits a percentage; zero size omits it. Context responses preserve access checks, availability reasons and live/stored staleness with unknown metadata left unspecified.
- Mixed runs roll up selected-attempt usage once per eligible stage under the existing visit and timing policy. ACP contributes to totals without actual-model attribution.

**Verification.** Test live/terminal precedence, partial/invalid/non-USD updates, cache and reasoning buckets, zero versus missing, retries and failure in Petri/types fixtures. Run API parity and server state/usage/context tests, including access checks, then Bun insights/usage tests and a live-to-terminal reload.

**Dependencies.** Task 3 in the shared projection contract. **Likely touchpoints.** ACP schema/types/client, Petri progress and finish metrics, run context handler, usage rollup and stage insights. **Scope.** Medium behavioral slice with focused server and web integration coverage.

### Checkpoint after tasks 3–4

Build the affected Rust crates and web assets. Compare plan, turns, cost and context against the fixture records before finish, after finish and after retry. Confirm that mixed-run totals and endpoint staleness match the existing rules.

## 5. Recover retained evidence for previously projected runs

**Work.** Under the historical default, use backward-compatible fold metadata to detect an older saved view before the caught-up skip. Reconstruct its ACP state using the same fold rules and retained record history in published order. Refresh the derived view and run summary atomically through the projector's existing concurrency guards.

**Acceptance criteria**

- A completed, caught-up old view gains ACP activity and metrics with no new event. An active old view can process its next records with the same result as a fresh projection.
- Event IDs, stream positions and control state are preserved. A repeated or concurrent refresh is safe and does not re-emit published items.
- A missing or unreadable history leaves the last readable view available. A failed refresh does not mark incomplete history as recovered.

**Verification.** Extend the projector replay integration fixture with versionless completed and live views, a saved cursor and an overlapping append. Compare state with a fresh fold, then compare stream pages and control state from before and after refresh. Exercise unavailable history and repeated startup.

**Dependencies.** Tasks 1–4. **Likely touchpoints.** `projector/mod.rs`, cache/stream paths as needed, private fold state and projection integration tests. **Scope.** Medium.

## 6. Observe ACP stages in run progress

**Work.** Add a stateful ACP progress observer on the existing Petri stream and wire it into the interactive and plain progress renderers. Share the decoder, correlation and metric rules from the Petri adapter.

**Acceptance criteria**

- Both renderers show readable assistant text, tool lifecycle and plan changes with stage identity intact in parallel runs. Coalesce chunks and sparse patches. Flush buffered text at activity boundaries and at attempt/run termination, including failure.
- Live context and reported USD cost update at the renderer's usual cadence. Completion summarizes available turns, token buckets, cost and context, including recorded evidence from unsuccessful attempts.
- Normal output follows the accepted thought visibility choice, existing verbosity and terminal sanitization. Missing evidence produces no invented values or model attribution.

**Verification.** Run `fabro-cli` progress tests for TTY/plain dispatch, interleaved identical labels and tool IDs, retry/failure flush, sparse updates, unavailable metrics and Pebble regression. Exercise a fixture with a redirected terminal and in an interactive terminal.

**Dependencies.** Tasks 1–4. **Likely touchpoints.** `run_progress/petri.rs`, progress events/dispatch, stage rendering and focused CLI tests. **Scope.** Medium.

### Checkpoint after tasks 5–6

Confirm that an upgraded view and a fresh view expose the same ACP evidence from the fixture. Verify cursor resume and plain/interactive progress through a retry and failure. For the future-only choice, exercise the existing view's compatible read path instead of upgrading it.

## 7. Read ACP evidence in attach and event replay

**Work.** Reuse the CLI observer in the readable Petri stream formatter. Keep raw JSON on the existing envelope serialization path.

**Acceptance criteria**

- Readable attach and event replay show coalesced assistant messages, tool status, plan changes and live and terminal metrics with stage attribution and terminal sanitization.
- Buffered text flushes on attempt/run finish and bounded replay exit. A cursor that starts mid-attempt or mid-call remains usable with available evidence. Output respects the accepted thought visibility choice and existing verbosity.
- Raw output preserves recorded envelopes and cursor behavior. Existing Pebble pretty and raw cases pass.

**Verification.** Run `fabro-cli` stream fixtures for full and cursor-limited replay, follow, failure, termination, raw JSON and Pebble. Compare readable attach and replay against the same fixture used for the stage UI.

**Dependencies.** Task 6. **Likely touchpoints.** `petri_stream.rs`, shared CLI observer and event/attach fixtures. **Scope.** Small to medium.

### Final checkpoint

Run the spec's API regeneration, Rust workspace build, affected-crate nextest, pinned format and clippy checks, and Bun test/typecheck/build commands. Compare live and completed web stages, both CLI progress modes, attach, readable replay and raw events against a deterministic mixed-backend run. Review compatibility, scoped access, masked input, untrusted text rendering, upgrade rollback to the previous reader and the standing Definition of Done. Record the results for correctness and architecture review.

## Approval decisions

- Q1 controls task 5. Under the future-only choice, verify compatibility with stored views and apply the approved projection boundary.
- Q2 controls thought presentation in tasks 1, 6 and 7.
- Q3 controls the stage data model from task 1. If the human chooses attempt selection, update the plan and API contract up front to retain attempt snapshots, provide stage navigation and keep the existing single-contribution usage rule.
