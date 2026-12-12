//! Petri's ACP progress envelopes folded into their stage
//! (`StageProjection.acp`): the agent's messages and thoughts as display
//! groups, in the order they were recorded.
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

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use fabro_types::{AcpActivity, StageAcpProjection};
use petri_execution::ExecutionId;
use petri_execution::events::RunEvent;
use serde::{Deserialize, Serialize};
use tracing::debug;

use super::{FiringKey, RunView};
use crate::acp::{AcpEnvelope, AcpUpdate};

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
                stage.acp = None;
            }
            if envelope.update != AcpUpdate::Other {
                let acp = stage.acp.get_or_insert_default();
                apply(acp, &mut text_open, envelope, at);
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
        let Some(fold) = self.state.acp.get_mut(&key) else {
            return;
        };
        if attempt <= fold.attempt {
            return;
        }
        *fold = AcpFold::for_attempt(attempt);
        if let Some(stage) = self.stage_of(execution, event.subject.as_ref()) {
            stage.acp = None;
            stage.response = None;
        }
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
        AcpUpdate::Other => {}
    }
}

#[cfg(test)]
pub(super) mod tests {
    use fabro_store::platform_records::{PlatformRecord, RunCreatedRecord, StoredPlatformRecord};
    use fabro_types::{AcpActivityKind, StageId, test_support as types_support};
    use petri_execution::StoredEngineRecord;
    use petri_execution::events::{
        Context, EventId, EventSource, NodeRef, Record, RecordOrigin, Subject,
    };
    use petri_runtime::driver::BranchRole;
    use petri_runtime::engine::{Event, EventOrigin};
    use petri_runtime::ir::{Attempt, FiringId, NodeId, Outcome, Status, StepEvent};
    use serde_json::{Value, json};

    use super::super::{Item, millis};
    use super::*;

    /// A run with one agent stage per `(execution, firing)` given, every
    /// one named `build` and started.
    pub(in super::super) fn view_with_stages(firings: &[(u64, u64)]) -> RunView {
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
    pub(in super::super) fn engine_event(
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
    pub(in super::super) fn acp_event(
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

    pub(in super::super) fn step_started(
        (execution, firing): (u64, u64),
        attempt: u32,
        recorded_at: u64,
    ) -> RunEvent {
        engine_event(execution, firing, attempt, recorded_at, Event::StepStarted {
            firing:  FiringId::new(firing),
            attempt: Attempt::new(attempt),
        })
    }

    pub(in super::super) fn step_finished(
        (execution, firing): (u64, u64),
        attempt: u32,
        recorded_at: u64,
        outcome: Outcome,
    ) -> RunEvent {
        engine_event(execution, firing, attempt, recorded_at, Event::StepFinished {
            firing: FiringId::new(firing),
            attempt: Attempt::new(attempt),
            outcome,
        })
    }

    pub(in super::super) fn chunk(session: &str, seq: u64, kind: &str, text: &str) -> Value {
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

    pub(in super::super) fn fold_all(view: &mut RunView, events: &[RunEvent]) {
        for (index, event) in events.iter().enumerate() {
            view.fold(&Item::Petri(event), index as u64 + 2);
        }
    }

    pub(in super::super) fn acp_of(view: &RunView, label: &str) -> Option<StageAcpProjection> {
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
            acp_event(STAGE, 1, 3_000, &chunk("s", 1, "agent_thought_chunk", "Read ")),
            acp_event(STAGE, 1, 3_001, &chunk("s", 2, "agent_thought_chunk", "first.")),
            acp_event(STAGE, 1, 3_002, &chunk("s", 3, "agent_message_chunk", "Done:\n")),
            acp_event(STAGE, 1, 3_003, &chunk("s", 4, "agent_message_chunk", "  two  spaces ")),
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
            acp_event(STAGE, 1, 3_000, &chunk("a", 1, "agent_message_chunk", "one")),
            acp_event(STAGE, 1, 3_001, &chunk("b", 1, "agent_message_chunk", "two")),
            acp_event(STAGE, 1, 3_002, &chunk("a", 2, "agent_message_chunk", "three")),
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
        let first = acp_event(STAGE, 1, 3_000, &chunk("s", 1, "agent_message_chunk", "one "));
        let second = acp_event(STAGE, 1, 3_001, &chunk("s", 2, "agent_message_chunk", "two"));
        let mut view = view_with_stages(&[STAGE]);
        fold_all(&mut view, &[
            first.clone(),
            second.clone(),
            first,
            second,
        ]);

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
            acp_event(left, 1, 3_000, &chunk("s", 1, "agent_message_chunk", "left ")),
            acp_event(right, 1, 3_001, &chunk("s", 1, "agent_message_chunk", "right ")),
            acp_event(left, 1, 3_002, &chunk("s", 2, "agent_message_chunk", "one")),
            acp_event(right, 1, 3_003, &chunk("s", 2, "agent_message_chunk", "two")),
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
        fold_all(&mut view, &[
            acp_event(STAGE, 1, 3_000, &json!({
                "session_id": "s", "seq": 1, "method": "session/request_permission",
                "params": { "toolCall": { "toolCallId": "t1" } },
                "outcome": { "outcome": "selected", "optionId": "allow" },
            })),
        ]);
        assert_eq!(acp_of(&view, "build@1"), None);

        fold_all(&mut view, &[
            acp_event(STAGE, 1, 3_001, &chunk("s", 2, "agent_message_chunk", "a")),
            acp_event(STAGE, 1, 3_002, &json!({
                "session_id": "s", "seq": 3, "method": "session/update",
                "update": { "sessionUpdate": "agent_message_chunk",
                            "content": { "type": "image", "data": "…" } },
            })),
            acp_event(STAGE, 1, 3_003, &json!({
                "session_id": "s", "seq": 4, "method": "session/update",
                "update": { "sessionUpdate": "available_commands_update" },
            })),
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
            acp_event(STAGE, 1, 3_000, &chunk("s", 1, "agent_message_chunk", "first")),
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
            acp_event(STAGE, 1, 4_001, &chunk("s", 2, "agent_message_chunk", " late")),
            acp_event(STAGE, 2, 4_002, &chunk("s", 1, "agent_message_chunk", "second")),
        ]);
        let acp = acp_of(&view, "build@1").expect("the retry has ACP activity");
        assert_eq!(texts(&acp), vec![(
            AcpActivityKind::Message,
            "s",
            1,
            "second"
        )]);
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

    /// Folding the events one view at a time, with the state stored and
    /// reloaded between every item, gives the view a single pass gives.
    #[test]
    fn an_incremental_fold_equals_a_full_replay() {
        let events = [
            step_started(STAGE, 1, 2_500),
            acp_event(STAGE, 1, 3_000, &chunk("s", 1, "agent_thought_chunk", "th")),
            acp_event(STAGE, 1, 3_001, &chunk("s", 2, "agent_thought_chunk", "ink")),
            acp_event(STAGE, 1, 3_002, &chunk("s", 3, "agent_message_chunk", "an")),
            acp_event(STAGE, 1, 3_003, &chunk("s", 4, "agent_message_chunk", "swer")),
        ];
        let mut whole = view_with_stages(&[STAGE]);
        fold_all(&mut whole, &events);

        let mut stepped = view_with_stages(&[STAGE]);
        for event in &events {
            let state = serde_json::to_string(&stepped.state).expect("the state encodes");
            let projection =
                serde_json::to_string(&stepped.projection).expect("the projection encodes");
            stepped = RunView {
                projection: serde_json::from_str(&projection).expect("the projection decodes"),
                state:      serde_json::from_str(&state).expect("the state decodes"),
            };
            fold_all(&mut stepped, std::slice::from_ref(event));
        }

        assert_eq!(acp_of(&stepped, "build@1"), acp_of(&whole, "build@1"));
        assert_eq!(stepped.state.acp, whole.state.acp);
        assert!(acp_of(&whole, "build@1").is_some());
    }
}
