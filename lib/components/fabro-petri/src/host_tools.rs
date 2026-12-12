//! Fabro's run tools inside a Petri run: the adapter from Petri's host tool
//! capability to `register_fabro_run_tools` (integration plan item F3.4).
//!
//! Petri's native agent step asks the [`HostTools`] capability for the
//! host's tools once per agent session, with a [`HostToolContext`] naming
//! the stage the session serves: the run key, the invocation and execution,
//! the node, the firing and the attempt. This module answers with the same
//! tools the legacy worker registers on a stage's Pebble builder,
//! `fabro_run_create`, `fabro_run_get` and the rest, built by
//! `register_fabro_run_tools` over the same [`FabroRunToolServices`]: the
//! worker's authenticated client and the run id every child run is parented
//! to. `fabro exec` and Ask Fabro sessions keep registering the tools on
//! their builders directly; this adapter is only for a run Petri executes.
//!
//! From there Petri treats the tools as any other: the model sees their
//! definitions beside Pebble's, every call passes through the run's tool
//! hooks (a `pre_tool_use` hook from `[[run.hooks]]` can block one), Pebble
//! reports the call on its event stream, and Petri records it under the
//! stage. A sub-agent inherits them through Pebble's own rule, since the
//! registration marks every run tool `allow_in_subagents`.
//!
//! # Identity
//!
//! The run tools need one identity: the Fabro run id, which is Petri's run
//! key for the run (`RunRequest::run_id`) and `FabroRunToolServices::
//! current_run_id`. It is the parent link of every child run a stage
//! creates. No run tool records a stage on the effects it creates, so
//! nothing here derives Fabro's old `StageId` (`node@visit`); the stage a
//! call came from is Petri's own record of the call, under the stage key
//! `(run, execution, firing)`, and this adapter logs that key with the node
//! and attempt when it builds a session's tools.
//!
//! The builder refuses a context whose run key is not the run the services
//! were built for: the tools would parent child runs to the wrong run. That
//! cannot happen in the worker, which builds both from one run id, so it is
//! logged as an error and the session gets no run tools rather than the
//! wrong ones.

use fabro_workflow::run_tools::register_fabro_run_tools;
use fabro_workflow::services::FabroRunToolServices;
use pebble_coding_agent::tools::RegisteredTool;
use petri_attractor_steps::host_tools::{HostToolContext, HostTools};
use tracing::{debug, error};

/// The `HostTools` capability that gives every native agent session of the
/// run Fabro's run tools, bound to `services`. Register it on the runtime
/// the run executes with; `RuntimeSpec::run_tools` does.
#[must_use]
pub fn capability(services: FabroRunToolServices) -> HostTools {
    HostTools::new().with(move |context| tools_for_stage(&services, context))
}

/// The run tools for the session `context` names: what
/// `register_fabro_run_tools` builds for the legacy worker, or nothing when
/// the context's run is not the one `services` serves.
#[must_use]
pub fn tools_for_stage(
    services: &FabroRunToolServices,
    context: &HostToolContext,
) -> Vec<RegisteredTool> {
    let run_id = services.current_run_id.to_string();
    if context.run.as_str() != run_id {
        error!(
            run = %context.run,
            services_run_id = %run_id,
            node = %context.node,
            "the Petri run key is not the run the Fabro run tools serve; the session gets no run tools"
        );
        return Vec::new();
    }
    debug!(
        run = %context.run,
        invocation = %context.invocation,
        execution = %context.execution,
        firing = %context.firing,
        node = %context.node,
        attempt = ?context.attempt,
        "registering Fabro's run tools on a Petri agent session"
    );
    register_fabro_run_tools(services)
}

/// What a test reads back from a Petri run's record about the run tools,
/// without depending on the Petri packages itself.
#[cfg(feature = "test-support")]
pub mod recorded {
    use std::collections::BTreeMap;

    use chrono::{DateTime, Utc};
    use fabro_types::{AcpToolCall, AcpToolStatus};
    use petri_attractor_steps::hooks::REPORT_EVENT;
    use petri_execution::events::{RunEvent, replay_run};
    use petri_execution::{Access, RunKey, RunStore};
    pub use petri_execution::{ExecutionId, InvocationId};
    use serde_json::{Value, json};

    use crate::acp::{self, AcpUpdate};

    /// One completed tool call as Petri recorded it: the stage it was
    /// recorded under and the completion payload. Pebble's is its own; an
    /// ACP call's is built in the same shape from the call's merged updates.
    #[derive(Clone, Debug)]
    pub struct ToolCall {
        /// The node's instance name.
        pub node:           String,
        pub invocation:     Option<InvocationId>,
        pub execution:      Option<ExecutionId>,
        /// The parent session of a sub-agent's call; `None` for a call of
        /// the stage's own session.
        pub parent_session: Option<String>,
        /// Pebble's `ToolCallCompleted` payload (`tool_name`, `is_error`,
        /// `error_kind`, the output), or for an ACP call `backend = "acp"`,
        /// `tool_name` (the name asked for), `tool_call_id`, `title`, `kind`,
        /// `is_error` and `output`.
        pub payload:        Value,
    }

    /// Every event of the run, replayed from its record.
    async fn events(store: &dyn RunStore, run_id: &str) -> anyhow::Result<Vec<RunEvent>> {
        let logs = store
            .open(&RunKey::new(run_id), Access::Read)
            .await
            .map_err(anyhow::Error::new)?;
        replay_run(&*logs).await.map_err(anyhow::Error::new)
    }

    /// Every completed call of `tool` in the run's record, in record order:
    /// Pebble's completed calls by tool name and, beside them, an ACP
    /// agent's finished calls by the title or the kind the agent reported.
    pub async fn tool_calls(
        store: &dyn RunStore,
        run_id: &str,
        tool: &str,
    ) -> anyhow::Result<Vec<ToolCall>> {
        Ok(tool_calls_in(&events(store, run_id).await?, tool))
    }

    /// One ACP call as its updates build it up: the call is its session's
    /// within one attempt of one firing of one execution.
    type AcpCallKey = (
        Option<ExecutionId>,
        Option<u64>,
        Option<u64>,
        String,
        String,
    );

    /// The completed calls of `tool` among `events`. An ACP call is
    /// reported once, at the update that first shows it finished (`completed`
    /// or `failed`) under a matching title or kind, merged from the sparse
    /// updates before it the way the projection merges them. A permission
    /// exchange is not a call and reports nothing.
    fn tool_calls_in(events: &[RunEvent], tool: &str) -> Vec<ToolCall> {
        let mut acp_calls: BTreeMap<AcpCallKey, (AcpToolCall, bool)> = BTreeMap::new();
        events
            .iter()
            .filter_map(|event| {
                let custom = event.custom()?;
                let stage = |parent_session: Option<String>, payload: Value| ToolCall {
                    node: event
                        .subject
                        .as_ref()
                        .map(|subject| subject.node.name.to_string())
                        .unwrap_or_default(),
                    invocation: event.context.invocation,
                    execution: event.context.execution,
                    parent_session,
                    payload,
                };
                if let Some(envelope) = acp::decode(custom) {
                    let AcpUpdate::ToolCall(patch) = &envelope.update else {
                        return None;
                    };
                    let at = DateTime::<Utc>::from_timestamp_millis(
                        i64::try_from(event.recorded_at).unwrap_or(i64::MAX),
                    )
                    .unwrap_or_default();
                    let (call, reported) = acp_calls
                        .entry((
                            event.context.execution,
                            envelope.firing,
                            envelope.attempt,
                            envelope.session_id.clone(),
                            patch.tool_call_id.clone(),
                        ))
                        .or_insert_with(|| {
                            (AcpToolCall::new(patch.tool_call_id.clone(), at), false)
                        });
                    patch.apply_to(call, at);
                    let named = call.title.as_deref() == Some(tool)
                        || call.tool_kind.as_deref() == Some(tool);
                    if *reported || !call.status.is_terminal() || !named {
                        return None;
                    }
                    *reported = true;
                    return Some(stage(
                        None,
                        json!({
                            "backend": acp::ENVELOPE_KIND,
                            "tool_name": tool,
                            "tool_call_id": call.tool_call_id,
                            "title": call.title,
                            "kind": call.tool_kind,
                            "is_error": call.status == AcpToolStatus::Failed,
                            "output": acp::tool_output_text(call),
                        }),
                    ));
                }
                if custom["kind"] != "pebble" {
                    return None;
                }
                let envelope = custom.get("event")?;
                let payload = envelope["event"].get("ToolCallCompleted")?;
                if payload["tool_name"] != tool {
                    return None;
                }
                Some(stage(
                    envelope["parent_session_id"].as_str().map(str::to_owned),
                    payload.clone(),
                ))
            })
            .collect()
    }

    /// Every hook report for `event` (`pre_tool_use`, say) in the run's
    /// record, as Petri's hook service recorded it.
    pub async fn hook_reports(
        store: &dyn RunStore,
        run_id: &str,
        event: &str,
    ) -> anyhow::Result<Vec<Value>> {
        Ok(events(store, run_id)
            .await?
            .iter()
            .filter_map(RunEvent::custom)
            .filter(|value| value["kind"] == REPORT_EVENT && value["event"] == event)
            .cloned()
            .collect())
    }

    #[cfg(test)]
    mod tests {
        use petri_runtime::engine::Event;
        use petri_runtime::ir::{FiringId, StepEvent};

        use super::*;
        use crate::projection::acp::tests::{acp_event, engine_event};

        fn tool(session: &str, seq: u64, update: &Value) -> Value {
            json!({
                "session_id": session,
                "seq": seq,
                "tool_call_id": update["toolCallId"],
                "method": "session/update",
                "update": update,
            })
        }

        fn pebble_completed(recorded_at: u64, tool_name: &str) -> RunEvent {
            engine_event(1, 4, 1, recorded_at, Event::StepProgressRecorded {
                firing: FiringId::new(4),
                ev:     StepEvent::Custom(json!({
                    "kind": "pebble",
                    "event": {
                        "session_id": "p",
                        "event": { "ToolCallCompleted": {
                            "tool_name": tool_name, "is_error": false, "output": "pebble out",
                        } },
                    },
                })),
            })
        }

        /// ACP calls report once when they finish, by title or by kind,
        /// merged from their sparse updates, in record order beside
        /// Pebble's.
        #[test]
        fn finished_acp_calls_are_found_by_title_or_kind_beside_pebbles() {
            let stage = (1, 4);
            let events = [
                acp_event(
                    stage,
                    1,
                    1_000,
                    &tool(
                        "s",
                        1,
                        &json!({
                            "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "shell",
                            "kind": "execute", "status": "pending",
                        }),
                    ),
                ),
                pebble_completed(1_001, "shell"),
                acp_event(
                    stage,
                    1,
                    1_002,
                    &tool(
                        "s",
                        2,
                        &json!({
                            "sessionUpdate": "tool_call_update", "toolCallId": "t1",
                            "status": "completed", "rawOutput": "acp out",
                        }),
                    ),
                ),
                // The same terminal update delivered again by the agent.
                acp_event(
                    stage,
                    1,
                    1_003,
                    &tool(
                        "s",
                        3,
                        &json!({
                            "sessionUpdate": "tool_call_update", "toolCallId": "t1",
                            "status": "completed",
                        }),
                    ),
                ),
                acp_event(
                    stage,
                    1,
                    1_004,
                    &tool(
                        "s",
                        4,
                        &json!({
                            "sessionUpdate": "tool_call_update", "toolCallId": "t2",
                            "kind": "execute", "status": "failed",
                            "content": [{ "type": "content",
                                          "content": { "type": "text", "text": "exit 1" } }],
                        }),
                    ),
                ),
            ];

            let by_title = tool_calls_in(&events, "shell");
            assert_eq!(by_title.len(), 2);
            assert_eq!(by_title[0].payload["output"], "pebble out");
            assert_eq!(by_title[1].payload["backend"], "acp");
            assert_eq!(by_title[1].payload["output"], "acp out");
            assert_eq!(by_title[1].payload["is_error"], false);
            assert_eq!(by_title[1].node, "build");
            assert_eq!(by_title[1].execution, Some(ExecutionId::new(1)));

            let by_kind = tool_calls_in(&events, "execute");
            assert_eq!(by_kind.len(), 2);
            assert_eq!(by_kind[0].payload["tool_call_id"], "t1");
            assert_eq!(by_kind[1].payload["tool_call_id"], "t2");
            assert_eq!(by_kind[1].payload["is_error"], true);
            assert_eq!(by_kind[1].payload["output"], "exit 1");
        }

        /// A call that never finishes, a permission exchange and a hook
        /// report produce no result; a call id reused by another attempt is
        /// another call.
        #[test]
        fn unfinished_calls_and_permission_exchanges_report_nothing() {
            let stage = (1, 4);
            let events = [
                acp_event(
                    stage,
                    1,
                    1_000,
                    &json!({
                        "session_id": "s", "seq": 1, "tool_call_id": "t1",
                        "method": "session/request_permission",
                        "params": { "toolCall": { "toolCallId": "t1", "title": "shell",
                                                  "status": "completed" } },
                        "outcome": { "outcome": "selected", "optionId": "allow" },
                    }),
                ),
                acp_event(
                    stage,
                    1,
                    1_001,
                    &tool(
                        "s",
                        2,
                        &json!({
                            "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "shell",
                            "status": "in_progress",
                        }),
                    ),
                ),
            ];
            assert!(tool_calls_in(&events, "shell").is_empty());

            let retried = [
                events[1].clone(),
                acp_event(
                    stage,
                    2,
                    2_000,
                    &tool(
                        "s",
                        1,
                        &json!({
                            "sessionUpdate": "tool_call_update", "toolCallId": "t1",
                            "status": "completed",
                        }),
                    ),
                ),
            ];
            assert!(
                tool_calls_in(&retried, "shell").is_empty(),
                "the retry's call has no title of its own"
            );
        }
    }
}
