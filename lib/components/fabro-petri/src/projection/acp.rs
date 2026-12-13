//! Petri's ACP progress envelopes folded into their stage
//! (`StageProjection.acp`): the agent's messages and thoughts as display
//! groups and each tool call as one entry patched in place, in the order
//! they were first recorded, beside the agent's latest plan, the turns it
//! took, and the tokens and cost it reported (the stage's `usage`). The
//! model the session runs, when the agent names it, is the stage's `model`
//! and `provider_used`, so the run's usage says which model each stage ran.
//!
//! A stage is one firing of one execution, so the stage an envelope belongs
//! to is the recording event's `(execution, firing)`, never the envelope's
//! node label: parallel branches and repeat visits share labels and tool
//! ids without sharing state. Within the firing the fold follows one
//! attempt at a time ([`AcpFold`]): an envelope of an earlier attempt is
//! stale and dropped, and the start of a retry clears what the previous
//! attempt reported. Within an attempt, an envelope whose sequence its
//! session has already passed was delivered twice and is dropped, which
//! makes replaying a record harmless.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use fabro_types::{
    AcpActivity, AcpToolCall, ModelRef, StageAcpProjection, StageId, StageModelUsage,
    StageProjection,
};
use lithos_llm::catalog::{ModelId, ProviderId};
use lithos_llm::types::{Cost, CostSource, ReasoningEffort, TokenCounts, Usage};
use petri_execution::ExecutionId;
use petri_execution::events::RunEvent;
use serde::{Deserialize, Serialize};
use tracing::debug;

use super::{FiringKey, RunView, acp_pricing};
use crate::acp::{AcpEnvelope, AcpSessionModel, AcpStageMetrics, AcpUpdate, AcpUsageUpdate};

/// The version of the fold that writes a view today. A stored view records
/// the version that wrote it (`FoldState::fold_version`); one written
/// before the fold read ACP envelopes and metrics carries none and reads
/// as zero.
///
/// 1: ACP activity, plan, turns, usage and context are folded.
/// 2: the model the session runs is folded.
/// 3: a stage whose agent reported tokens but no cost is priced from the
///    catalog ([`acp_pricing`](super::acp_pricing)).
/// 4: a tool call carries Claude Code's tool name and the subagent call
///    that made it.
pub(crate) const FOLD_VERSION: u32 = 4;

/// The ACP fold's bookkeeping for one firing, kept between items beside the
/// rest of the fold state. It is not part of the projection the API serves.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcpFold {
    /// The attempt the stage's ACP projection describes, 1-based.
    pub attempt:   u64,
    /// The last sequence folded per ACP session of the attempt.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sessions:  BTreeMap<String, u64>,
    /// Whether the last activity entry is a text group the next chunk of
    /// the same session and speaker extends. A tool call or a plan closes
    /// it; a usage update does not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub text_open: bool,
}

impl AcpFold {
    fn for_attempt(attempt: u64) -> Self {
        Self {
            attempt,
            ..Self::default()
        }
    }
}

impl RunView {
    /// Fold one ACP envelope into the stage its recording event names.
    pub(super) fn fold_acp(
        &mut self,
        execution: ExecutionId,
        event: &RunEvent,
        envelope: &AcpEnvelope,
        at: DateTime<Utc>,
    ) {
        let Some(key) = FiringKey::of_event(event) else {
            return;
        };
        if envelope.firing.is_some_and(|firing| firing != key.firing) {
            debug!(%key, "an ACP envelope names another firing than its record; skipped");
            return;
        }
        let attempt = envelope
            .attempt
            .or_else(|| {
                let subject = event.subject.as_ref()?;
                Some(u64::from(subject.attempt?.raw()))
            })
            .unwrap_or(1);
        let fold = self
            .state
            .acp
            .entry(key)
            .or_insert_with(|| AcpFold::for_attempt(attempt));
        if attempt < fold.attempt {
            debug!(%key, attempt, "an ACP envelope of an earlier attempt; skipped");
            return;
        }
        // A later attempt whose start the fold did not see: its first
        // envelope starts it.
        let restarted = attempt > fold.attempt;
        if restarted {
            *fold = AcpFold::for_attempt(attempt);
        }
        if fold
            .sessions
            .get(&envelope.session_id)
            .is_some_and(|last| envelope.seq <= *last)
        {
            return;
        }
        fold.sessions
            .insert(envelope.session_id.clone(), envelope.seq);
        let mut text_open = fold.text_open;
        if let Some(stage) = self.stage_of(execution, event.subject.as_ref()) {
            if restarted {
                clear_attempt(stage);
            }
            match &envelope.update {
                AcpUpdate::Other => {}
                AcpUpdate::Usage(usage) => apply_live_usage(stage, usage),
                AcpUpdate::Model(model) => apply_model(stage, model),
                _ => {
                    let acp = stage.acp.get_or_insert_default();
                    apply(acp, &mut text_open, envelope, at);
                }
            }
        }
        if let Some(fold) = self.state.acp.get_mut(&key) {
            fold.text_open = text_open;
        }
    }

    /// A retry of an ACP stage starts: what the previous attempt reported
    /// leaves the stage, and its answer is no longer the stage's. The
    /// earlier attempt's records stay in the run's event stream.
    pub(super) fn start_acp_attempt(
        &mut self,
        execution: ExecutionId,
        event: &RunEvent,
        attempt: u64,
    ) {
        let Some(key) = FiringKey::of_event(event) else {
            return;
        };
        let folded = self.state.acp.get(&key).map(|fold| fold.attempt);
        if folded.is_some_and(|folded| attempt <= folded) {
            return;
        }
        let Some(stage) = self.stage_of(execution, event.subject.as_ref()) else {
            return;
        };
        // An attempt that reported nothing on the progress channel still
        // left its terminal metrics on the stage.
        if folded.is_none() && stage.acp.is_none() {
            return;
        }
        clear_attempt(stage);
        stage.response = None;
        self.state.acp.insert(key, AcpFold::for_attempt(attempt));
    }
}

impl RunView {
    /// Take what the ACP fold derives from `refolded`, a view folded from
    /// this view's own items by the current fold, and leave everything
    /// else as it is: the fold's ACP bookkeeping, and on each stage an ACP
    /// agent ran its ACP projection, the usage the agent reported and the
    /// answer a retry may have cleared. A concluded run's usage totals
    /// follow, since they were summed from the stages.
    pub(crate) fn adopt_acp(&mut self, refolded: &Self) {
        self.state.acp.clone_from(&refolded.state.acp);
        let (Some(projection), Some(source)) =
            (self.projection.as_mut(), refolded.projection.as_ref())
        else {
            return;
        };
        let folded: BTreeSet<&StageId> = refolded
            .state
            .acp
            .keys()
            .filter_map(|key| refolded.state.stages.get(key))
            .map(|stage| &stage.stage_id)
            .collect();
        let mut adopted = false;
        for (stage_id, reported) in source.iter_stages() {
            if reported.acp.is_none() && !folded.contains(stage_id) {
                continue;
            }
            let Some(stage) = projection.stage_mut(stage_id) else {
                continue;
            };
            stage.acp.clone_from(&reported.acp);
            stage.usage = reported.usage;
            stage.usage_by_model.clone_from(&reported.usage_by_model);
            stage.response.clone_from(&reported.response);
            stage.model.clone_from(&reported.model);
            stage.provider_used.clone_from(&reported.provider_used);
            adopted = true;
        }
        if !adopted {
            return;
        }
        if let (Some(conclusion), Some(concluded)) =
            (projection.conclusion.as_mut(), source.conclusion.as_ref())
        {
            conclusion.usage = concluded.usage;
            for summary in &mut conclusion.stages {
                if let Some(fresh) = concluded
                    .stages
                    .iter()
                    .find(|fresh| fresh.stage_id == summary.stage_id)
                {
                    summary.usage = fresh.usage;
                }
            }
        }
    }
}

/// What an attempt's ACP agent reported leaves the stage: its activity,
/// plan, turns and context window, the usage it reported and the model its
/// session ran. The next attempt's session names its own.
fn clear_attempt(stage: &mut StageProjection) {
    stage.acp = None;
    stage.usage = Usage::default();
    stage.usage_by_model.clear();
    stage.model = None;
    if stage
        .provider_used
        .as_ref()
        .is_some_and(|used| used.mode == StageModelUsage::MODE_ACP)
    {
        stage.provider_used = None;
    }
}

/// The model the session runs onto its stage: the stage's `model`, which
/// the run's usage is split by, as `model[effort]` so two thought levels of
/// one model are two rows, and its `provider_used`, which names the model
/// and the effort apart. A `config_option_update` names no agent, so the
/// provider `session/new` named stays.
fn apply_model(stage: &mut StageProjection, reported: &AcpSessionModel) {
    let provider = reported
        .provider
        .clone()
        .or_else(|| {
            stage
                .model
                .as_ref()
                .map(|model| model.provider.as_str().to_string())
        })
        .unwrap_or_else(|| AcpSessionModel::UNKNOWN_PROVIDER.to_string());
    let effort = reported.effort.as_deref().and_then(|effort| {
        serde_json::from_value::<ReasoningEffort>(serde_json::Value::from(effort)).ok()
    });
    stage.model = Some(ModelRef::new(
        ProviderId::new(provider.clone()),
        ModelId::new(reported.model_id()),
    ));
    // An effort Fabro does not know stays in the model's name.
    let model = if effort.is_some() {
        reported.model.clone()
    } else {
        reported.model_id()
    };
    let mut used = StageModelUsage::new(StageModelUsage::MODE_ACP, Some(provider), Some(model));
    used.reasoning_effort = effort;
    stage.provider_used = Some(used);
}

/// A live `usage_update` onto its stage. The cost is the session's
/// cumulative figure, so the latest one replaces the stage's and is never
/// added to it. The context window is replaced the same way, and
/// independently: an update carries either, both or neither.
fn apply_live_usage(stage: &mut StageProjection, usage: &AcpUsageUpdate) {
    if let Some(usd_micros) = usage.cost_usd_micros {
        stage.usage.cost = Some(Cost {
            usd_micros,
            source: CostSource::Provider,
        });
    }
    if let Some(context) = usage.context {
        stage.acp.get_or_insert_default().context = Some(context);
    }
}

/// A finished attempt's ACP metrics onto its stage. They are authoritative
/// over what the live updates left: the turns and the token buckets as
/// reported, the cost when the metrics carry one, else the last live cost,
/// else the catalog price of the tokens on the session's model,
/// and likewise the context window. The usage goes under the model the
/// session reported (the stage's `model`), and under none when the agent
/// named none.
pub(super) fn apply_metrics(stage: &mut StageProjection, metrics: &AcpStageMetrics) {
    if let Some(usage) = metrics.usage {
        let cost = usage.cost.or(stage.usage.cost).or_else(|| {
            stage
                .model
                .as_ref()
                .filter(|_| usage.tokens != TokenCounts::default())
                .and_then(|model| acp_pricing::catalog_cost(model, usage.tokens))
        });
        stage.usage = Usage {
            tokens: usage.tokens,
            cost,
        };
        stage.usage_by_model.clear();
    }
    if let Some(turns) = metrics.turns {
        stage.acp.get_or_insert_default().turns = Some(turns);
    }
    if let Some(context) = metrics.context {
        stage.acp.get_or_insert_default().context = Some(context);
    }
}

/// One projected update onto the attempt's ACP projection. `text_open` is
/// whether the last entry is a text group still open for more chunks.
fn apply(
    acp: &mut StageAcpProjection,
    text_open: &mut bool,
    envelope: &AcpEnvelope,
    at: DateTime<Utc>,
) {
    match &envelope.update {
        AcpUpdate::Text { speaker, text } => {
            let open = acp.activity.last_mut().filter(|last| {
                *text_open && last.kind == *speaker && last.session_id == envelope.session_id
            });
            if let Some(group) = open {
                group.text.get_or_insert_default().push_str(text);
            } else {
                acp.activity.push(AcpActivity::text(
                    *speaker,
                    envelope.session_id.clone(),
                    envelope.seq,
                    at,
                    text.clone(),
                ));
            }
            *text_open = true;
        }
        AcpUpdate::ToolCall(patch) => {
            // A call is its session's: another session may reuse the id.
            let known = acp.activity.iter_mut().find_map(|entry| {
                if entry.session_id != envelope.session_id {
                    return None;
                }
                entry
                    .tool_call
                    .as_mut()
                    .filter(|call| call.tool_call_id == patch.tool_call_id)
            });
            if let Some(call) = known {
                patch.apply_to(call, at);
            } else {
                let mut call = AcpToolCall::new(patch.tool_call_id.clone(), at);
                patch.apply_to(&mut call, at);
                acp.activity.push(AcpActivity::tool_call(
                    envelope.session_id.clone(),
                    envelope.seq,
                    at,
                    call,
                ));
            }
            *text_open = false;
        }
        AcpUpdate::Plan(entries) => {
            acp.plan.clone_from(entries);
            *text_open = false;
        }
        // A usage update is the stage's, not the activity's; an exchange
        // Fabro does not project leaves no trace.
        AcpUpdate::Usage(_) | AcpUpdate::Model(_) | AcpUpdate::Other => {}
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use fabro_store::platform_records::{PlatformRecord, RunCreatedRecord, StoredPlatformRecord};
    use fabro_types::{
        AcpActivityKind, AcpPlanEntryPriority, AcpPlanEntryStatus, AcpToolContent, AcpToolStatus,
        StageId, StageProjection, test_support as types_support, usage_rollup,
    };
    use lithos_llm::types::TokenCounts;
    use petri_execution::StoredEngineRecord;
    use petri_execution::events::{
        Context, EventId, EventSource, NodeRef, Record, RecordOrigin, Subject,
    };
    use petri_runtime::driver::BranchRole;
    use petri_runtime::engine::{Event, EventOrigin};
    use petri_runtime::ir::{Attempt, FailureInfo, FiringId, NodeId, Outcome, Status, StepEvent};
    use serde_json::{Value, json};

    use super::super::{Item, millis};
    use super::*;

    /// A run with one agent stage per `(execution, firing)` given, every
    /// one named `build` and started.
    pub(crate) fn view_with_stages(firings: &[(u64, u64)]) -> RunView {
        let mut view = RunView::new();
        let created = StoredPlatformRecord {
            seq:         1,
            recorded_at: 1_000,
            record:      PlatformRecord::RunCreated(RunCreatedRecord {
                spec:         types_support::test_run_spec(),
                title:        Some("A run".to_string()),
                parent_id:    None,
                retried_from: None,
                web_url:      None,
            }),
            position:    None,
        };
        view.fold(&Item::Platform(&created), 1);
        for (execution, firing) in firings {
            view.start_visit(
                ExecutionId::new(*execution),
                &subject(*firing, 1),
                millis(2_000),
            );
        }
        view
    }

    fn subject(firing: u64, attempt: u32) -> Subject {
        Subject {
            node:       NodeRef {
                id:   NodeId::new(1),
                name: "build".into(),
                kind: "attractor/agent".into(),
                meta: json!({ "kind": "agent" }),
            },
            firing:     Some(FiringId::new(firing)),
            visit:      Some(1),
            attempt:    Some(Attempt::new(attempt)),
            generation: None,
            branch:     BranchRole::None,
        }
    }

    /// An engine record's own event, as the projector hands it to the fold.
    pub(crate) fn engine_event(
        execution: u64,
        firing: u64,
        attempt: u32,
        recorded_at: u64,
        body: Event,
    ) -> RunEvent {
        RunEvent {
            id: EventId {
                source: EventSource::Execution {
                    execution: ExecutionId::new(execution),
                },
                seq:    recorded_at,
                index:  0,
            },
            origin: RecordOrigin::default(),
            context: Context {
                execution: Some(ExecutionId::new(execution)),
                ..Context::default()
            },
            subject: Some(subject(firing, attempt)),
            observed_at: None,
            recorded_at,
            record: Some(Record::Engine(StoredEngineRecord {
                seq: recorded_at,
                origin: EventOrigin::External,
                recorded_at,
                body,
            })),
            derived: None,
        }
    }

    /// One recorded ACP exchange of `(execution, firing)` at `attempt`.
    pub(crate) fn acp_event(
        (execution, firing): (u64, u64),
        attempt: u32,
        recorded_at: u64,
        event: &Value,
    ) -> RunEvent {
        engine_event(
            execution,
            firing,
            attempt,
            recorded_at,
            Event::StepProgressRecorded {
                firing: FiringId::new(firing),
                ev:     StepEvent::Custom(json!({
                    "kind": "acp",
                    "node": "build",
                    "firing": firing,
                    "attempt": attempt,
                    "scope": 1,
                    "event": event,
                })),
            },
        )
    }

    pub(crate) fn step_started(
        (execution, firing): (u64, u64),
        attempt: u32,
        recorded_at: u64,
    ) -> RunEvent {
        engine_event(
            execution,
            firing,
            attempt,
            recorded_at,
            Event::StepStarted {
                firing:  FiringId::new(firing),
                attempt: Attempt::new(attempt),
            },
        )
    }

    pub(crate) fn step_finished(
        (execution, firing): (u64, u64),
        attempt: u32,
        recorded_at: u64,
        outcome: Outcome,
    ) -> RunEvent {
        engine_event(
            execution,
            firing,
            attempt,
            recorded_at,
            Event::StepFinished {
                firing: FiringId::new(firing),
                attempt: Attempt::new(attempt),
                outcome,
            },
        )
    }

    pub(crate) fn chunk(session: &str, seq: u64, kind: &str, text: &str) -> Value {
        json!({
            "session_id": session,
            "seq": seq,
            "method": "session/update",
            "update": {
                "sessionUpdate": kind,
                "content": { "type": "text", "text": text },
            },
        })
    }

    pub(crate) fn fold_all(view: &mut RunView, events: &[RunEvent]) {
        for (index, event) in events.iter().enumerate() {
            view.fold(&Item::Petri(event), index as u64 + 2);
        }
    }

    pub(crate) fn acp_of(view: &RunView, label: &str) -> Option<StageAcpProjection> {
        let stage_id: StageId = label.parse().expect("a stage id");
        view.projection()
            .expect("the run was created")
            .stage(&stage_id)
            .expect("the stage exists")
            .acp
            .clone()
    }

    /// `(kind, session, seq, text)` of every activity entry.
    fn texts(acp: &StageAcpProjection) -> Vec<(AcpActivityKind, &str, u64, &str)> {
        acp.activity
            .iter()
            .map(|entry| {
                (
                    entry.kind,
                    entry.session_id.as_str(),
                    entry.seq,
                    entry.text.as_deref().unwrap_or_default(),
                )
            })
            .collect()
    }

    const STAGE: (u64, u64) = (1, 4);

    /// Consecutive chunks of one speaker in one session are one group, in
    /// order, whitespace intact, at the first chunk's position and time; a
    /// change of speaker starts the next group.
    #[test]
    fn consecutive_chunks_fold_into_groups_by_speaker() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            acp_event(
                STAGE,
                1,
                3_000,
                &chunk("s", 1, "agent_thought_chunk", "Read "),
            ),
            acp_event(
                STAGE,
                1,
                3_001,
                &chunk("s", 2, "agent_thought_chunk", "first."),
            ),
            acp_event(
                STAGE,
                1,
                3_002,
                &chunk("s", 3, "agent_message_chunk", "Done:\n"),
            ),
            acp_event(
                STAGE,
                1,
                3_003,
                &chunk("s", 4, "agent_message_chunk", "  two  spaces "),
            ),
        ]);

        let acp = acp_of(&view, "build@1").expect("the stage has ACP activity");
        assert_eq!(texts(&acp), vec![
            (AcpActivityKind::Thought, "s", 1, "Read first."),
            (AcpActivityKind::Message, "s", 3, "Done:\n  two  spaces "),
        ]);
        assert_eq!(acp.activity[0].at, millis(3_000));
        assert_eq!(acp.activity[1].at, millis(3_002));
        assert_eq!(acp.message_text().as_deref(), Some("Done:\n  two  spaces "));
    }

    /// A chunk of another session closes the group, and so the first
    /// session's next chunk starts a new one.
    #[test]
    fn a_session_change_closes_the_group() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            acp_event(
                STAGE,
                1,
                3_000,
                &chunk("a", 1, "agent_message_chunk", "one"),
            ),
            acp_event(
                STAGE,
                1,
                3_001,
                &chunk("b", 1, "agent_message_chunk", "two"),
            ),
            acp_event(
                STAGE,
                1,
                3_002,
                &chunk("a", 2, "agent_message_chunk", "three"),
            ),
        ]);

        let acp = acp_of(&view, "build@1").expect("the stage has ACP activity");
        assert_eq!(texts(&acp), vec![
            (AcpActivityKind::Message, "a", 1, "one"),
            (AcpActivityKind::Message, "b", 1, "two"),
            (AcpActivityKind::Message, "a", 2, "three"),
        ]);
    }

    /// The same recorded event delivered again changes nothing.
    #[test]
    fn a_duplicate_delivery_is_harmless() {
        let first = acp_event(
            STAGE,
            1,
            3_000,
            &chunk("s", 1, "agent_message_chunk", "one "),
        );
        let second = acp_event(
            STAGE,
            1,
            3_001,
            &chunk("s", 2, "agent_message_chunk", "two"),
        );
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[first.clone(), second.clone(), first, second]);

        let acp = acp_of(&view, "build@1").expect("the stage has ACP activity");
        assert_eq!(texts(&acp), vec![(
            AcpActivityKind::Message,
            "s",
            1,
            "one two"
        )]);
    }

    /// Two parallel firings of the same node reuse the label, the session
    /// id and the sequence without sharing a projection.
    #[test]
    fn concurrent_firings_with_the_same_ids_stay_apart() {
        let left = (1, 4);
        let right = (2, 4);
        let mut view = view_with_stages(&[left, right]);
        fold_all(&mut view, &[
            acp_event(
                left,
                1,
                3_000,
                &chunk("s", 1, "agent_message_chunk", "left "),
            ),
            acp_event(
                right,
                1,
                3_001,
                &chunk("s", 1, "agent_message_chunk", "right "),
            ),
            acp_event(left, 1, 3_002, &chunk("s", 2, "agent_message_chunk", "one")),
            acp_event(
                right,
                1,
                3_003,
                &chunk("s", 2, "agent_message_chunk", "two"),
            ),
        ]);

        let left = acp_of(&view, "build@1").expect("the first firing has activity");
        let right = acp_of(&view, "build/e2@1").expect("the second firing has activity");
        assert_eq!(left.message_text().as_deref(), Some("left one"));
        assert_eq!(right.message_text().as_deref(), Some("right two"));
    }

    /// Permission exchanges, unknown updates and unsupported blocks replay
    /// without a trace in the activity and without closing a text group.
    #[test]
    fn unprojected_exchanges_are_safe_to_replay() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[acp_event(
            STAGE,
            1,
            3_000,
            &json!({
                "session_id": "s", "seq": 1, "method": "session/request_permission",
                "params": { "toolCall": { "toolCallId": "t1" } },
                "outcome": { "outcome": "selected", "optionId": "allow" },
            }),
        )]);
        assert_eq!(acp_of(&view, "build@1"), None);

        fold_all(&mut view, &[
            acp_event(STAGE, 1, 3_001, &chunk("s", 2, "agent_message_chunk", "a")),
            acp_event(
                STAGE,
                1,
                3_002,
                &json!({
                    "session_id": "s", "seq": 3, "method": "session/update",
                    "update": { "sessionUpdate": "agent_message_chunk",
                                "content": { "type": "image", "data": "…" } },
                }),
            ),
            acp_event(
                STAGE,
                1,
                3_003,
                &json!({
                    "session_id": "s", "seq": 4, "method": "session/update",
                    "update": { "sessionUpdate": "available_commands_update" },
                }),
            ),
            acp_event(STAGE, 1, 3_004, &chunk("s", 5, "agent_message_chunk", "b")),
        ]);
        let acp = acp_of(&view, "build@1").expect("the stage has ACP activity");
        assert_eq!(texts(&acp), vec![(AcpActivityKind::Message, "s", 2, "ab")]);
    }

    /// An envelope that names another firing than the record it rides on
    /// is not folded.
    #[test]
    fn an_envelope_of_another_firing_is_skipped() {
        let mut view = view_with_stages(&[STAGE]);
        let mut event = acp_event(STAGE, 1, 3_000, &chunk("s", 1, "agent_message_chunk", "x"));
        if let Some(Record::Engine(record)) = event.record.as_mut()
            && let Event::StepProgressRecorded {
                ev: StepEvent::Custom(payload),
                ..
            } = &mut record.body
        {
            payload["firing"] = json!(9);
        }
        fold_all(&mut view, &[event]);

        assert_eq!(acp_of(&view, "build@1"), None);
    }

    /// The start of a retry clears the previous attempt's text and its
    /// answer; a late envelope of the earlier attempt does not come back,
    /// and the new attempt reuses the session and sequence freely.
    #[test]
    fn a_retry_start_clears_the_previous_attempt() {
        let mut view = view_with_stages(&[STAGE]);
        let mut failed = Outcome::new(Status::Success, json!("first answer"));
        failed
            .context_updates
            .insert("response.build".into(), json!("first answer"));
        fold_all(&mut view, &[
            step_started(STAGE, 1, 2_500),
            acp_event(
                STAGE,
                1,
                3_000,
                &chunk("s", 1, "agent_message_chunk", "first"),
            ),
            step_finished(STAGE, 1, 3_500, failed),
        ]);
        let stage_id: StageId = "build@1".parse().expect("a stage id");
        let response = |view: &RunView| {
            view.projection()
                .and_then(|projection| projection.stage(&stage_id))
                .and_then(|stage| stage.response.clone())
        };
        assert_eq!(response(&view).as_deref(), Some("first answer"));

        fold_all(&mut view, &[step_started(STAGE, 2, 4_000)]);
        assert_eq!(acp_of(&view, "build@1"), None);
        assert_eq!(response(&view), None);

        fold_all(&mut view, &[
            acp_event(
                STAGE,
                1,
                4_001,
                &chunk("s", 2, "agent_message_chunk", " late"),
            ),
            acp_event(
                STAGE,
                2,
                4_002,
                &chunk("s", 1, "agent_message_chunk", "second"),
            ),
        ]);
        let acp = acp_of(&view, "build@1").expect("the retry has ACP activity");
        assert_eq!(texts(&acp), vec![(
            AcpActivityKind::Message,
            "s",
            1,
            "second"
        )]);
    }

    pub(crate) fn tool(session: &str, seq: u64, update: &Value) -> Value {
        json!({
            "session_id": session,
            "seq": seq,
            "tool_call_id": update["toolCallId"],
            "method": "session/update",
            "update": update,
        })
    }

    fn calls(acp: &StageAcpProjection) -> Vec<&AcpToolCall> {
        acp.activity
            .iter()
            .filter_map(|entry| entry.tool_call.as_ref())
            .collect()
    }

    /// A call is one entry at the position of its first update; later
    /// sparse updates patch it in place and keep what they omit.
    #[test]
    fn a_tool_call_updates_in_place_at_its_first_position() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            acp_event(
                STAGE,
                1,
                3_000,
                &chunk("s", 1, "agent_message_chunk", "I will "),
            ),
            acp_event(
                STAGE,
                1,
                3_001,
                &tool(
                    "s",
                    2,
                    &json!({
                        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run tests",
                        "kind": "execute", "status": "pending", "rawInput": { "command": "cargo test" },
                    }),
                ),
            ),
            acp_event(
                STAGE,
                1,
                3_002,
                &chunk("s", 3, "agent_message_chunk", "wait."),
            ),
            acp_event(
                STAGE,
                1,
                3_003,
                &tool(
                    "s",
                    4,
                    &json!({
                        "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "in_progress",
                    }),
                ),
            ),
            acp_event(
                STAGE,
                1,
                3_004,
                &tool(
                    "s",
                    5,
                    &json!({
                        "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
                        "rawOutput": "ok",
                        "content": [
                            { "type": "content", "content": { "type": "text", "text": "3 passed" } },
                        ],
                    }),
                ),
            ),
            acp_event(
                STAGE,
                1,
                3_005,
                &chunk("s", 6, "agent_message_chunk", "Done."),
            ),
        ]);

        let acp = acp_of(&view, "build@1").expect("the stage has ACP activity");
        let kinds: Vec<AcpActivityKind> = acp.activity.iter().map(|entry| entry.kind).collect();
        assert_eq!(kinds, vec![
            AcpActivityKind::Message,
            AcpActivityKind::ToolCall,
            AcpActivityKind::Message,
            AcpActivityKind::Message,
        ]);
        assert_eq!(acp.activity[1].seq, 2);
        assert_eq!(acp.activity[1].at, millis(3_001));
        let call = calls(&acp)[0];
        assert_eq!(call.status, AcpToolStatus::Completed);
        assert_eq!(call.title.as_deref(), Some("Run tests"));
        assert_eq!(call.tool_kind.as_deref(), Some("execute"));
        assert_eq!(call.raw_input, Some(json!({ "command": "cargo test" })));
        assert_eq!(call.raw_output, Some(json!("ok")));
        assert_eq!(call.content, vec![AcpToolContent::text("3 passed")]);
        assert_eq!(call.updated_at, millis(3_004));
        // The tool and its updates each closed the text group around them.
        assert_eq!(acp.activity[0].text.as_deref(), Some("I will "));
        assert_eq!(acp.activity[2].text.as_deref(), Some("wait."));
        assert_eq!(acp.activity[3].text.as_deref(), Some("Done."));
    }

    /// A call first seen in an update, already finished, is a call; a
    /// failed call keeps its failure; a repeated terminal update is one
    /// entry.
    #[test]
    fn a_completion_first_and_a_failed_call_are_kept() {
        let done = acp_event(
            STAGE,
            1,
            3_000,
            &tool(
                "s",
                1,
                &json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
                    "title": "Read a.rs",
                }),
            ),
        );
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            done.clone(),
            done,
            acp_event(
                STAGE,
                1,
                3_001,
                &tool(
                    "s",
                    2,
                    &json!({
                        "sessionUpdate": "tool_call", "toolCallId": "t2", "kind": "execute",
                    }),
                ),
            ),
            acp_event(
                STAGE,
                1,
                3_002,
                &tool(
                    "s",
                    3,
                    &json!({
                        "sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": "failed",
                        "rawOutput": { "error": "exit 1" },
                    }),
                ),
            ),
        ]);

        let acp = acp_of(&view, "build@1").expect("the stage has ACP activity");
        let calls = calls(&acp);
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].status, AcpToolStatus::Completed);
        assert_eq!(calls[0].title.as_deref(), Some("Read a.rs"));
        assert_eq!(calls[1].status, AcpToolStatus::Failed);
        assert_eq!(calls[1].tool_kind.as_deref(), Some("execute"));
        assert_eq!(calls[1].raw_output, Some(json!({ "error": "exit 1" })));
    }

    /// Two sessions of one attempt reuse a call id without sharing a call,
    /// and a permission exchange alone makes no call.
    #[test]
    fn a_call_id_is_scoped_to_its_session() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[acp_event(
            STAGE,
            1,
            3_000,
            &json!({
                "session_id": "a", "seq": 1, "tool_call_id": "t1",
                "method": "session/request_permission",
                "params": { "toolCall": { "toolCallId": "t1", "title": "rm -rf" } },
                "outcome": { "outcome": "selected", "optionId": "allow" },
            }),
        )]);
        assert_eq!(acp_of(&view, "build@1"), None);

        fold_all(&mut view, &[
            acp_event(
                STAGE,
                1,
                3_001,
                &tool(
                    "a",
                    2,
                    &json!({
                        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "first",
                    }),
                ),
            ),
            acp_event(
                STAGE,
                1,
                3_002,
                &tool(
                    "b",
                    1,
                    &json!({
                        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "second",
                    }),
                ),
            ),
            acp_event(
                STAGE,
                1,
                3_003,
                &tool(
                    "a",
                    3,
                    &json!({
                        "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
                    }),
                ),
            ),
        ]);
        let acp = acp_of(&view, "build@1").expect("the stage has ACP activity");
        let calls = calls(&acp);
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].title.as_deref(), Some("first"));
        assert_eq!(calls[0].status, AcpToolStatus::Completed);
        assert_eq!(calls[1].title.as_deref(), Some("second"));
        assert_eq!(calls[1].status, AcpToolStatus::Pending);
    }

    pub(crate) fn plan(seq: u64, entries: &Value) -> Value {
        json!({
            "session_id": "s", "seq": seq, "method": "session/update",
            "update": { "sessionUpdate": "plan", "entries": entries },
        })
    }

    fn plan_contents(view: &RunView) -> Vec<String> {
        acp_of(view, "build@1")
            .map(|acp| acp.plan.into_iter().map(|entry| entry.content).collect())
            .unwrap_or_default()
    }

    /// Each plan replaces the one before it whole, in reported order with
    /// the supplied statuses and priorities; a plan with no entries clears
    /// it.
    #[test]
    fn a_plan_replaces_the_previous_plan() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[acp_event(
            STAGE,
            1,
            3_000,
            &plan(
                1,
                &json!([
                    { "content": "Read", "status": "in_progress", "priority": "high" },
                    { "content": "Fix", "status": "pending", "priority": "medium" },
                    { "content": "Ship", "status": "pending" },
                ]),
            ),
        )]);
        let acp = acp_of(&view, "build@1").expect("the stage has a plan");
        assert_eq!(plan_contents(&view), ["Read", "Fix", "Ship"]);
        assert_eq!(acp.plan[0].status, Some(AcpPlanEntryStatus::InProgress));
        assert_eq!(acp.plan[0].priority, Some(AcpPlanEntryPriority::High));
        assert_eq!(acp.plan[2].priority, None);
        assert!(acp.activity.is_empty());

        fold_all(&mut view, &[acp_event(
            STAGE,
            1,
            3_001,
            &plan(
                2,
                &json!([
                    { "content": "Fix", "status": "completed", "priority": "medium" },
                    { "content": "Read", "status": "completed", "priority": "high" },
                ]),
            ),
        )]);
        assert_eq!(plan_contents(&view), ["Fix", "Read"]);

        fold_all(&mut view, &[acp_event(
            STAGE,
            1,
            3_002,
            &plan(3, &json!([])),
        )]);
        assert!(plan_contents(&view).is_empty());
    }

    /// A partial or malformed plan leaves the last valid plan readable and
    /// the open text group open; a valid plan closes the group.
    #[test]
    fn a_malformed_plan_keeps_the_last_valid_plan() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            acp_event(STAGE, 1, 3_000, &plan(1, &json!([{ "content": "Read" }]))),
            acp_event(STAGE, 1, 3_001, &chunk("s", 2, "agent_message_chunk", "a")),
            acp_event(
                STAGE,
                1,
                3_002,
                &plan(
                    3,
                    &json!([
                        { "content": "x" },
                        { "status": "pending" },
                    ]),
                ),
            ),
            acp_event(STAGE, 1, 3_003, &plan(4, &json!("nonsense"))),
            acp_event(STAGE, 1, 3_004, &chunk("s", 5, "agent_message_chunk", "b")),
        ]);
        assert_eq!(plan_contents(&view), ["Read"]);
        let acp = acp_of(&view, "build@1").expect("the stage has ACP activity");
        assert_eq!(texts(&acp), vec![(AcpActivityKind::Message, "s", 2, "ab")]);

        fold_all(&mut view, &[
            acp_event(STAGE, 1, 3_005, &plan(6, &json!([{ "content": "Fix" }]))),
            acp_event(STAGE, 1, 3_006, &chunk("s", 7, "agent_message_chunk", "c")),
        ]);
        assert_eq!(plan_contents(&view), ["Fix"]);
        let acp = acp_of(&view, "build@1").expect("the stage has ACP activity");
        assert_eq!(texts(&acp), vec![
            (AcpActivityKind::Message, "s", 2, "ab"),
            (AcpActivityKind::Message, "s", 7, "c"),
        ]);
    }

    /// A retry starts without the previous attempt's plan.
    #[test]
    fn a_retry_start_clears_the_plan() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            step_started(STAGE, 1, 2_500),
            acp_event(STAGE, 1, 3_000, &plan(1, &json!([{ "content": "Read" }]))),
            step_started(STAGE, 2, 4_000),
        ]);
        assert!(plan_contents(&view).is_empty());

        fold_all(&mut view, &[
            acp_event(STAGE, 1, 4_001, &plan(2, &json!([{ "content": "Late" }]))),
            acp_event(STAGE, 2, 4_002, &plan(1, &json!([{ "content": "Again" }]))),
        ]);
        assert_eq!(plan_contents(&view), ["Again"]);
    }

    pub(crate) fn usage_update(seq: u64, fields: &Value) -> Value {
        let mut update = fields.clone();
        update["sessionUpdate"] = json!("usage_update");
        json!({ "session_id": "s", "seq": seq, "method": "session/update", "update": update })
    }

    fn usd(amount: f64) -> Value {
        json!({ "cost": { "amount": amount, "currency": "USD" } })
    }

    fn stage(view: &RunView) -> StageProjection {
        let stage_id: StageId = "build@1".parse().expect("a stage id");
        view.projection()
            .expect("the run was created")
            .stage(&stage_id)
            .expect("the stage exists")
            .clone()
    }

    fn reported(usd_micros: u64) -> Cost {
        Cost {
            usd_micros,
            source: CostSource::Provider,
        }
    }

    /// The outcome of a finished ACP attempt carrying Petri's metrics.
    pub(crate) fn acp_outcome(status: Status, turns: u64, usage: &Usage) -> Outcome {
        let mut outcome = Outcome::new(status, json!("answer"));
        let custom = &mut outcome.metrics.custom;
        custom.insert("acp.turns".into(), json!(turns));
        custom.insert("acp.usage".into(), json!(usage));
        outcome
    }

    /// Token buckets with the cache and reasoning counters filled.
    pub(crate) fn tokens() -> TokenCounts {
        TokenCounts {
            input: 1_200,
            output: 300,
            reasoning: 40,
            cache_read: 5_000,
            cache_write: 700,
            ..TokenCounts::default()
        }
    }

    /// A live cost is the session's cumulative figure: the latest valid US
    /// dollar amount stands, repeats never add up, and an update in another
    /// currency or without a usable amount changes nothing. A usage update
    /// does not close a text group.
    #[test]
    fn the_latest_valid_live_cost_stands() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            acp_event(STAGE, 1, 3_000, &chunk("s", 1, "agent_message_chunk", "a")),
            acp_event(STAGE, 1, 3_001, &usage_update(2, &usd(0.25))),
            acp_event(STAGE, 1, 3_002, &chunk("s", 3, "agent_message_chunk", "b")),
        ]);
        assert_eq!(stage(&view).usage.cost, Some(reported(250_000)));
        assert_eq!(stage(&view).usage.tokens, TokenCounts::default());
        assert_eq!(
            acp_of(&view, "build@1")
                .and_then(|acp| acp.message_text())
                .as_deref(),
            Some("ab")
        );

        fold_all(&mut view, &[
            acp_event(STAGE, 1, 3_003, &usage_update(4, &usd(0.4))),
            acp_event(STAGE, 1, 3_004, &usage_update(5, &usd(0.4))),
            acp_event(
                STAGE,
                1,
                3_005,
                &usage_update(
                    6,
                    &json!({
                        "cost": { "amount": 9.0, "currency": "EUR" },
                    }),
                ),
            ),
            acp_event(STAGE, 1, 3_006, &usage_update(7, &usd(-1.0))),
            acp_event(
                STAGE,
                1,
                3_007,
                &usage_update(
                    8,
                    &json!({
                        "cost": { "amount": "1.5", "currency": "USD" },
                    }),
                ),
            ),
            acp_event(STAGE, 1, 3_008, &usage_update(9, &json!({ "cost": null }))),
        ]);
        assert_eq!(stage(&view).usage.cost, Some(reported(400_000)));

        fold_all(&mut view, &[acp_event(
            STAGE,
            1,
            3_009,
            &usage_update(10, &usd(0.0)),
        )]);
        assert_eq!(
            stage(&view).usage.cost,
            Some(reported(0)),
            "a reported zero is a cost"
        );
    }

    /// The finished attempt's metrics are authoritative: its turns, its
    /// token buckets and its cost replace what the live updates left.
    #[test]
    fn terminal_metrics_replace_the_live_figures() {
        let terminal = Usage {
            tokens: tokens(),
            cost:   Some(reported(900_000)),
        };
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            step_started(STAGE, 1, 2_500),
            acp_event(STAGE, 1, 3_000, &usage_update(1, &usd(0.25))),
            step_finished(STAGE, 1, 3_500, acp_outcome(Status::Success, 3, &terminal)),
        ]);

        let stage = stage(&view);
        assert_eq!(stage.usage, terminal);
        assert_eq!(stage.acp.as_ref().and_then(|acp| acp.turns), Some(3));
        assert!(stage.usage_by_model.is_empty());
        assert_eq!(
            stage.model, None,
            "the agent's model is not Fabro's to infer"
        );
    }

    /// A terminal usage without a cost keeps the last live cost; a reported
    /// zero cost and zero turns are values, and token counters the agent
    /// never filled stay zero.
    #[test]
    fn a_terminal_usage_without_cost_keeps_the_live_cost() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            step_started(STAGE, 1, 2_500),
            acp_event(STAGE, 1, 3_000, &usage_update(1, &usd(0.25))),
            step_finished(
                STAGE,
                1,
                3_500,
                acp_outcome(Status::Success, 0, &Usage {
                    tokens: tokens(),
                    cost:   None,
                }),
            ),
        ]);
        let finished = stage(&view);
        assert_eq!(finished.usage.tokens, tokens());
        assert_eq!(finished.usage.cost, Some(reported(250_000)));
        assert_eq!(finished.acp.as_ref().and_then(|acp| acp.turns), Some(0));

        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            step_started(STAGE, 1, 2_500),
            step_finished(
                STAGE,
                1,
                3_500,
                acp_outcome(Status::Success, 1, &Usage {
                    tokens: TokenCounts::default(),
                    cost:   Some(reported(0)),
                }),
            ),
        ]);
        let finished = stage(&view);
        assert_eq!(finished.usage.tokens, TokenCounts::default());
        assert_eq!(finished.usage.cost, Some(reported(0)));
    }

    /// A failed attempt keeps what it reported until the next attempt
    /// starts; the retry then begins with no usage and no turns.
    #[test]
    fn a_retry_start_clears_the_usage_and_turns() {
        let terminal = Usage {
            tokens: tokens(),
            cost:   Some(reported(900_000)),
        };
        let failed = Status::Failure(FailureInfo::new("the agent exited"));
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            step_started(STAGE, 1, 2_500),
            step_finished(STAGE, 1, 3_500, acp_outcome(failed, 2, &terminal)),
        ]);
        assert_eq!(stage(&view).usage, terminal);
        assert_eq!(stage(&view).acp.and_then(|acp| acp.turns), Some(2));

        fold_all(&mut view, &[step_started(STAGE, 2, 4_000)]);
        assert_eq!(stage(&view).usage, Usage::default());
        assert_eq!(stage(&view).acp, None);

        fold_all(&mut view, &[
            acp_event(STAGE, 1, 4_001, &usage_update(9, &usd(7.0))),
            acp_event(STAGE, 2, 4_002, &usage_update(1, &usd(0.1))),
        ]);
        assert_eq!(stage(&view).usage.cost, Some(reported(100_000)));
    }

    /// An ACP stage's usage counts toward the run's totals once, and under
    /// no model: the agent's actual model is not recorded.
    #[test]
    fn acp_usage_rolls_up_without_a_model() {
        let terminal = Usage {
            tokens: tokens(),
            cost:   Some(reported(900_000)),
        };
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            step_started(STAGE, 1, 2_500),
            acp_event(STAGE, 1, 3_000, &usage_update(1, &usd(0.25))),
            step_finished(STAGE, 1, 3_500, acp_outcome(Status::Success, 3, &terminal)),
        ]);

        let rollup = usage_rollup::usage_rollup_from_projection(
            view.projection().expect("the run was created"),
        );
        assert_eq!(rollup.totals, terminal);
        assert_eq!(rollup.usage_visit_count, 1);
        assert!(rollup.by_model.is_empty());
        assert_eq!(rollup.stages[0].model, None);
    }

    fn session_new(seq: u64, result: &Value) -> Value {
        json!({ "session_id": "s", "seq": seq, "method": "session/new", "result": result })
    }

    fn option(category: &str, value: &str) -> Value {
        json!({ "id": category, "category": category, "currentValue": value })
    }

    fn model_ref(provider: &str, model: &str) -> ModelRef {
        ModelRef::new(ProviderId::new(provider), ModelId::new(model))
    }

    /// The model `session/new` named is the stage's, so the run's usage
    /// goes under it: the stage row names it and the by-model table has
    /// its row.
    #[test]
    fn acp_usage_rolls_up_under_the_model_the_session_reported() {
        let terminal = Usage {
            tokens: tokens(),
            cost:   Some(reported(900_000)),
        };
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            step_started(STAGE, 1, 2_500),
            acp_event(
                STAGE,
                1,
                2_600,
                &session_new(
                    1,
                    &json!({
                        "agentInfo": { "name": "@agentclientprotocol/claude-agent-acp" },
                        "configOptions": [option("model", "fable"), option("thought_level", "default")],
                    }),
                ),
            ),
            acp_event(STAGE, 1, 3_000, &usage_update(2, &usd(0.25))),
            step_finished(STAGE, 1, 3_500, acp_outcome(Status::Success, 3, &terminal)),
        ]);

        let fable = model_ref("anthropic", "fable");
        assert_eq!(stage(&view).model, Some(fable.clone()));
        let used = stage(&view)
            .provider_used
            .expect("the model is the stage's");
        assert_eq!(used.mode, StageModelUsage::MODE_ACP);
        assert_eq!(used.provider.as_deref(), Some("anthropic"));
        assert_eq!(used.model.as_deref(), Some("fable"));
        assert_eq!(used.reasoning_effort, None);

        let rollup = usage_rollup::usage_rollup_from_projection(
            view.projection().expect("the run was created"),
        );
        assert_eq!(rollup.totals, terminal);
        assert_eq!(rollup.stages[0].model, Some(fable.clone()));
        assert_eq!(rollup.by_model.len(), 1);
        assert_eq!(rollup.by_model[0].model, fable);
        assert_eq!(rollup.by_model[0].stages, 1);
        assert_eq!(rollup.by_model[0].usage, terminal);
    }

    /// An agent that reports tokens but no cost (Codex, Antigravity) has
    /// its stage priced from the catalog at the model its session ran; a
    /// model the catalog does not price leaves the stage without a cost.
    #[test]
    fn tokens_without_a_reported_cost_are_priced_from_the_catalog() {
        let fold = |model: &str| {
            let mut view = view_with_stages(&[STAGE]);
            fold_all(&mut view, &[
                step_started(STAGE, 1, 2_500),
                acp_event(
                    STAGE,
                    1,
                    2_600,
                    &session_new(
                        1,
                        &json!({
                            "agentInfo": { "name": "codex-acp" },
                            "configOptions": [option("model", model), option("thought_level", "medium")],
                        }),
                    ),
                ),
                step_finished(
                    STAGE,
                    1,
                    3_500,
                    acp_outcome(Status::Success, 1, &Usage {
                        tokens: tokens(),
                        cost:   None,
                    }),
                ),
            ]);
            stage(&view).usage
        };

        // GPT-6.2 Sol: 1,200 in at $2, 340 out and reasoning at $10, 5,000
        // cached at $0.10, 700 cache writes at $2.50 per million.
        let priced = fold("gpt-6.2-sol");
        assert_eq!(priced.tokens, tokens());
        assert_eq!(
            priced.cost,
            Some(Cost {
                usd_micros: 8_050,
                source:     CostSource::Catalog,
            })
        );
        assert_eq!(fold("gpt-unlisted").cost, None);
    }

    /// The effort is part of the model the usage goes under, and named
    /// apart on the stage when Fabro knows the level. A change of model
    /// mid-session names no agent, so the provider stays.
    #[test]
    fn a_model_change_keeps_the_provider_and_names_the_effort() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[acp_event(
            STAGE,
            1,
            2_600,
            &session_new(
                1,
                &json!({
                    "agentInfo": { "name": "@agentclientprotocol/codex-acp" },
                    "models": { "currentModelId": "gpt-6.2-sol[medium]" },
                    "configOptions": [option("model", "gpt-6.2-sol"), option("thought_level", "medium")],
                }),
            ),
        )]);
        assert_eq!(
            stage(&view).model,
            Some(model_ref("openai", "gpt-6.2-sol[medium]"))
        );
        let used = stage(&view)
            .provider_used
            .expect("the model is the stage's");
        assert_eq!(used.model.as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(used.reasoning_effort, Some(ReasoningEffort::Medium));

        fold_all(&mut view, &[acp_event(
            STAGE,
            1,
            2_700,
            &json!({
                "session_id": "s", "seq": 2, "method": "session/update",
                "update": {
                    "sessionUpdate": "config_option_update",
                    "configOptions": [option("model", "gpt-6.1-terra"), option("thought_level", "turbo")],
                },
            }),
        )]);
        assert_eq!(
            stage(&view).model,
            Some(model_ref("openai", "gpt-6.1-terra[turbo]"))
        );
        let used = stage(&view)
            .provider_used
            .expect("the model is the stage's");
        assert_eq!(
            used.model.as_deref(),
            Some("gpt-6.1-terra[turbo]"),
            "an effort Fabro does not know stays in the name"
        );
        assert_eq!(used.reasoning_effort, None);
    }

    /// A retry's session names its own model; until it does, the stage
    /// names none.
    #[test]
    fn a_retry_start_clears_the_model() {
        let failed = Status::Failure(FailureInfo::new("the agent exited"));
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            step_started(STAGE, 1, 2_500),
            acp_event(
                STAGE,
                1,
                2_600,
                &session_new(1, &json!({ "models": { "currentModelId": "m-1" } })),
            ),
            step_finished(STAGE, 1, 3_500, acp_outcome(failed, 1, &Usage::default())),
        ]);
        assert_eq!(stage(&view).model, Some(model_ref("acp", "m-1")));

        fold_all(&mut view, &[step_started(STAGE, 2, 4_000)]);
        assert_eq!(stage(&view).model, None);
        assert_eq!(stage(&view).provider_used, None);
    }

    fn context(view: &RunView) -> Option<(u64, u64)> {
        let context = stage(view).acp?.context?;
        Some((context.used, context.size))
    }

    /// Context and cost update independently: the latest report that
    /// carries both figures stands through partial and unusable ones, and
    /// either figure may be zero.
    #[test]
    fn the_latest_whole_context_report_stands() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[acp_event(
            STAGE,
            1,
            3_000,
            &usage_update(
                1,
                &json!({
                    "used": 1_500, "size": 200_000,
                }),
            ),
        )]);
        assert_eq!(context(&view), Some((1_500, 200_000)));
        assert_eq!(stage(&view).usage.cost, None);

        fold_all(&mut view, &[
            acp_event(STAGE, 1, 3_001, &usage_update(2, &json!({ "used": 9_000 }))),
            acp_event(STAGE, 1, 3_002, &usage_update(3, &json!({ "size": 1 }))),
            acp_event(
                STAGE,
                1,
                3_003,
                &usage_update(4, &json!({ "used": -4, "size": 200_000 })),
            ),
            acp_event(
                STAGE,
                1,
                3_004,
                &usage_update(5, &json!({ "used": "many", "size": 1 })),
            ),
            acp_event(STAGE, 1, 3_005, &usage_update(6, &usd(0.5))),
        ]);
        assert_eq!(context(&view), Some((1_500, 200_000)));
        assert_eq!(stage(&view).usage.cost, Some(reported(500_000)));

        let mut both = usd(0.75);
        both["used"] = json!(0);
        both["size"] = json!(0);
        fold_all(&mut view, &[acp_event(
            STAGE,
            1,
            3_006,
            &usage_update(7, &both),
        )]);
        assert_eq!(context(&view), Some((0, 0)));
        assert_eq!(stage(&view).usage.cost, Some(reported(750_000)));
    }

    /// The finished attempt's own context report replaces the live one;
    /// without a usable one the last live report stays.
    #[test]
    fn a_terminal_context_replaces_the_live_one() {
        let live = acp_event(
            STAGE,
            1,
            3_000,
            &usage_update(
                1,
                &json!({
                    "used": 1_500, "size": 200_000,
                }),
            ),
        );
        let finished = |terminal: Option<Value>| {
            let mut outcome = acp_outcome(Status::Success, 1, &Usage::default());
            if let Some(terminal) = terminal {
                outcome
                    .metrics
                    .custom
                    .insert("acp.context".into(), terminal);
            }
            let mut view = view_with_stages(&[STAGE]);
            fold_all(&mut view, &[
                step_started(STAGE, 1, 2_500),
                live.clone(),
                step_finished(STAGE, 1, 3_500, outcome),
            ]);
            context(&view)
        };

        assert_eq!(
            finished(Some(json!({ "used": 80_000, "size": 200_000 }))),
            Some((80_000, 200_000))
        );
        assert_eq!(finished(None), Some((1_500, 200_000)));
        assert_eq!(
            finished(Some(json!({ "used": 80_000 }))),
            Some((1_500, 200_000))
        );
        assert_eq!(finished(Some(json!("garbled"))), Some((1_500, 200_000)));
    }

    /// A retry starts without the previous attempt's context.
    #[test]
    fn a_retry_start_clears_the_context() {
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            step_started(STAGE, 1, 2_500),
            acp_event(
                STAGE,
                1,
                3_000,
                &usage_update(1, &json!({ "used": 5, "size": 10 })),
            ),
            step_started(STAGE, 2, 4_000),
        ]);
        assert_eq!(context(&view), None);
    }

    /// A stage without ACP activity keeps no fold state, and state stored
    /// before the ACP fold existed still loads.
    #[test]
    fn fold_state_without_acp_still_deserializes() {
        let view = view_with_stages(&[STAGE]);
        let mut stored = serde_json::to_value(&view.state).expect("the state encodes");
        assert!(stored.get("acp").is_none());
        stored
            .as_object_mut()
            .expect("the state is an object")
            .remove("acp");

        let state: super::super::FoldState =
            serde_json::from_value(stored).expect("the old state decodes");
        assert!(state.acp.is_empty());
    }

    /// One Pebble assistant message of `(execution, firing)`.
    fn pebble_event((execution, firing): (u64, u64), recorded_at: u64, text: &str) -> RunEvent {
        engine_event(
            execution,
            firing,
            1,
            recorded_at,
            Event::StepProgressRecorded {
                firing: FiringId::new(firing),
                ev:     StepEvent::Custom(json!({
                    "kind": "pebble",
                    "event": {
                        "seq": recorded_at,
                        "stream_id": "pebble-1",
                        "session_id": "pebble-1",
                        "timestamp": "2026-12-12T10:00:00.000Z",
                        "event": { "AssistantMessage": {
                            "text": text,
                            "model": "claude-sonnet-5",
                            "usage": { "tokens": {
                                "input": 10, "output": 5, "reasoning": 0,
                                "cache_read": 0, "cache_write": 0,
                            } },
                            "tool_call_count": 0,
                        } },
                    },
                })),
            },
        )
    }

    /// The stored view, reloaded: what the projector hands the next pass.
    fn reloaded(view: &RunView) -> RunView {
        let state = serde_json::to_string(&view.state).expect("the state encodes");
        let projection = serde_json::to_string(&view.projection).expect("the projection encodes");
        RunView {
            projection: serde_json::from_str(&projection).expect("the projection decodes"),
            state:      serde_json::from_str(&state).expect("the state decodes"),
        }
    }

    /// An ACP stage and a Pebble stage interleaved in one run, through the
    /// ACP attempt's failure and its retry: folding the saved order one
    /// item at a time, with the view stored and reloaded between items,
    /// gives the view a single pass from scratch gives, and neither
    /// backend's activity reaches the other's stage.
    #[test]
    fn an_incremental_fold_equals_a_full_replay() {
        let acp = (1, 4);
        let pebble = (1, 5);
        let events = [
            step_started(acp, 1, 2_500),
            step_started(pebble, 1, 2_501),
            acp_event(acp, 1, 3_000, &chunk("s", 1, "agent_thought_chunk", "th")),
            pebble_event(pebble, 3_001, "from pebble"),
            acp_event(acp, 1, 3_002, &chunk("s", 2, "agent_thought_chunk", "ink")),
            acp_event(
                acp,
                1,
                3_003,
                &tool(
                    "s",
                    3,
                    &json!({
                        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run tests",
                    }),
                ),
            ),
            acp_event(acp, 1, 3_004, &chunk("s", 4, "agent_message_chunk", "an")),
            pebble_event(pebble, 3_005, "again"),
            acp_event(
                acp,
                1,
                3_006,
                &tool(
                    "s",
                    5,
                    &json!({
                        "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
                    }),
                ),
            ),
            acp_event(acp, 1, 3_007, &chunk("s", 6, "agent_message_chunk", "swer")),
            acp_event(acp, 1, 3_008, &plan(7, &json!([{ "content": "Read" }]))),
            acp_event(
                acp,
                1,
                3_009,
                &usage_update(
                    8,
                    &json!({
                        "used": 1_500, "size": 200_000,
                        "cost": { "amount": 0.25, "currency": "USD" },
                    }),
                ),
            ),
            step_finished(
                acp,
                1,
                3_500,
                acp_outcome(
                    Status::Failure(FailureInfo::new("the agent exited")),
                    2,
                    &Usage {
                        tokens: tokens(),
                        cost:   None,
                    },
                ),
            ),
            step_started(acp, 2, 4_000),
            acp_event(acp, 1, 4_001, &chunk("s", 9, "agent_message_chunk", "late")),
            acp_event(
                acp,
                2,
                4_002,
                &chunk("s", 1, "agent_message_chunk", "again"),
            ),
            acp_event(
                acp,
                2,
                4_003,
                &usage_update(2, &json!({ "used": 10, "size": 200_000 })),
            ),
        ];
        // Before the retry: the failed attempt's evidence, live figures
        // settled by its terminal metrics.
        let mut failed = view_with_stages(&[acp, pebble]);
        fold_all(&mut failed, &events[..13]);
        let before = stage(&failed);
        let reported_acp = before.acp.expect("the failed attempt's evidence");
        assert_eq!(reported_acp.plan.len(), 1);
        assert_eq!(reported_acp.turns, Some(2));
        assert_eq!(reported_acp.context.map(|window| window.used), Some(1_500));
        assert_eq!(before.usage.tokens, tokens());
        assert_eq!(before.usage.cost, Some(reported(250_000)));

        let mut whole = view_with_stages(&[acp, pebble]);
        fold_all(&mut whole, &events);

        let mut stepped = view_with_stages(&[acp, pebble]);
        for event in &events {
            stepped = reloaded(&stepped);
            fold_all(&mut stepped, std::slice::from_ref(event));
        }

        assert_eq!(
            serde_json::to_value(&stepped.projection).expect("the projection encodes"),
            serde_json::to_value(&whole.projection).expect("the projection encodes"),
        );
        assert_eq!(stepped.state.acp, whole.state.acp);
        let projection = whole.projection().expect("the run was created");
        let stage = |label: &str| {
            let stage_id: StageId = label.parse().expect("a stage id");
            projection.stage(&stage_id).expect("the stage exists")
        };
        let acp_stage = stage("build@1");
        let pebble_stage = stage("build/e1@1");
        assert!(acp_stage.agent.is_none());
        // After the retry: only the second attempt's evidence.
        let retried = acp_stage.acp.as_ref().expect("the retry's evidence");
        assert_eq!(retried.message_text().as_deref(), Some("again"));
        assert!(retried.plan.is_empty());
        assert_eq!(retried.turns, None);
        assert_eq!(retried.context.map(|window| window.used), Some(10));
        assert_eq!(acp_stage.usage, Usage::default());
        assert!(pebble_stage.acp.is_none());
        assert!(pebble_stage.agent.is_some());
    }
}
