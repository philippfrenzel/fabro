//! What an ACP agent's stage is doing, read off a run's stream for the
//! terminal: the observer the progress renderers and the readable event
//! replay share.
//!
//! Petri records every ACP `session/update` as its own stream item, most of
//! them fragments: a few characters of a message, one changed field of a
//! tool call. A terminal wants the message once and the tool call at its
//! start and its end. The observer keeps what is needed between items and
//! answers each item with the [`AcpNotice`]s it completes:
//!
//! - Assistant text is buffered per stage and released whole at the next
//!   activity boundary: a tool call, a plan, a thought, another session, the
//!   attempt's finish or the next attempt's start, the stage's completion, the
//!   run's finish, and [`AcpObserver::finish`] when the reader stops. The
//!   agent's thoughts are never released.
//! - A tool call is announced once when it is first seen and once when it first
//!   reports a terminal status, with its sparse updates merged.
//! - A plan, the live cost and the live context window are announced when they
//!   change.
//! - A finished attempt is summarized from Petri's terminal metrics, with the
//!   live cost and context as the fallback, also when it failed.
//!
//! It decodes through `fabro_petri::acp`, the decoder the run projection
//! uses, and follows the projection's correlation rules: state is kept per
//! `(execution, firing)`, never per label, so parallel branches that share
//! a node name, a session id and tool call ids stay apart; an envelope of an
//! earlier attempt is dropped; an envelope a session already delivered is
//! dropped. A reader that starts mid-attempt simply starts with what it
//! sees. Notices carry the agent's text as recorded: the renderer makes it
//! safe for a terminal ([`display_text`], [`display_label`]).

use std::collections::HashMap;

use chrono::{DateTime, TimeZone as _, Utc};
use fabro_petri::acp::{self, AcpStageMetrics, AcpUpdate};
use fabro_types::{
    AcpActivityKind, AcpContextWindow, AcpPlanEntry, AcpPlanEntryStatus, AcpToolCall,
    AcpToolStatus, RunStreamItem, RunStreamItemKind,
};
use fabro_util::text;
use lithos_llm::types::TokenCounts;
use serde_json::Value;

use crate::shared::{format_tokens_human, format_usd_micros};

/// The stage a notice is about, as the terminal names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AcpStage {
    /// The node's name: the key the progress display tracks a stage by.
    pub(crate) node_name: String,
    /// The node's label, with `@visit` past the first visit.
    pub(crate) label:     String,
}

/// One thing an ACP stage did, complete enough to show.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AcpNotice {
    pub(crate) stage: AcpStage,
    pub(crate) kind:  AcpNoticeKind,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum AcpNoticeKind {
    /// Assistant text, the chunks between two activity boundaries joined.
    Message { text: String },
    /// A tool call was first seen. `key` is unique within the run.
    ToolStarted {
        key:   String,
        title: String,
        at:    DateTime<Utc>,
    },
    /// A tool call reported its terminal status.
    ToolFinished {
        key:    String,
        title:  String,
        failed: bool,
        at:     DateTime<Utc>,
    },
    /// The agent's plan changed. No entries is the agent clearing it.
    Plan { entries: Vec<AcpPlanEntry> },
    /// The live cost or context window changed; both are the latest known.
    Usage {
        cost_usd_micros: Option<u64>,
        context:         Option<AcpContextWindow>,
    },
    /// An attempt finished: what it reported, as far as it reported it.
    Summary(AcpSummary),
}

/// A finished attempt's reported figures. Every field is `None` when the
/// agent did not report it; nothing is estimated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AcpSummary {
    pub(crate) turns:           Option<u64>,
    /// The token buckets, when at least one is non-zero.
    pub(crate) tokens:          Option<TokenCounts>,
    pub(crate) cost_usd_micros: Option<u64>,
    pub(crate) context:         Option<AcpContextWindow>,
}

impl AcpSummary {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The summary as one line of `·`-separated parts, available ones only.
    pub(crate) fn line(&self) -> String {
        let mut parts = Vec::new();
        if let Some(turns) = self.turns {
            let noun = if turns == 1 { "turn" } else { "turns" };
            parts.push(format!("{turns} {noun}"));
        }
        if let Some(tokens) = self.tokens {
            let input = tokens
                .input
                .saturating_add(tokens.cache_read)
                .saturating_add(tokens.cache_write);
            let output = tokens.output.saturating_add(tokens.reasoning);
            parts.push(format!(
                "{} in / {} out",
                format_tokens_human(input),
                format_tokens_human(output)
            ));
            if tokens.cache_read > 0 {
                parts.push(format!("{} cached", format_tokens_human(tokens.cache_read)));
            }
        }
        if let Some(cost) = self.cost_usd_micros {
            parts.push(format_usd_micros(cost));
        }
        if let Some(context) = self.context {
            parts.push(context_text(context));
        }
        parts.join(" \u{b7} ")
    }
}

/// A context window as `context <used> / <size> (<percent>%)`; the
/// percentage only for a window of positive size.
pub(crate) fn context_text(context: AcpContextWindow) -> String {
    let figures = format!(
        "context {} / {}",
        format_tokens_human(context.used),
        format_tokens_human(context.size)
    );
    match context.usage_percent() {
        Some(percent) => format!("{figures} ({percent:.0}%)"),
        None => figures,
    }
}

/// The live figures of an ACP stage as one `·`-separated text, available
/// ones only; empty when the agent reported neither.
pub(crate) fn live_usage_text(
    cost_usd_micros: Option<u64>,
    context: Option<AcpContextWindow>,
) -> String {
    let parts: Vec<String> = cost_usd_micros
        .map(format_usd_micros)
        .into_iter()
        .chain(context.map(context_text))
        .collect();
    parts.join(" \u{b7} ")
}

/// Multi-line agent text made safe for a terminal, line breaks kept.
pub(crate) fn display_text(text: &str) -> String {
    text::sanitize_display_text(text)
}

/// A short agent-supplied name (a tool title, a plan entry) made safe for a
/// terminal, on one line.
pub(crate) fn display_label(label: &str) -> String {
    text::sanitize_display_label(label)
}

/// How many of a plan's entries are completed, and the entry in progress.
pub(crate) fn plan_progress(entries: &[AcpPlanEntry]) -> (usize, Option<&AcpPlanEntry>) {
    let done = entries
        .iter()
        .filter(|entry| entry.status == Some(AcpPlanEntryStatus::Completed))
        .count();
    let current = entries
        .iter()
        .find(|entry| entry.status == Some(AcpPlanEntryStatus::InProgress));
    (done, current)
}

/// The mark a plan entry's status is written as.
pub(crate) fn plan_mark(entry: &AcpPlanEntry) -> &'static str {
    match entry.status {
        Some(AcpPlanEntryStatus::Completed) => "[x]",
        Some(AcpPlanEntryStatus::InProgress) => "[>]",
        Some(AcpPlanEntryStatus::Pending) | None => "[ ]",
    }
}

/// One tool call as the observer follows it.
struct ToolState {
    call:     AcpToolCall,
    finished: bool,
}

/// What the observer keeps for one firing's current attempt.
struct Attempt {
    stage:    AcpStage,
    /// The attempt's number within its firing, from 1.
    number:   u64,
    /// The last sequence seen per ACP session.
    sessions: HashMap<String, u64>,
    /// The session whose assistant text is buffered, and the text.
    text:     Option<(String, String)>,
    /// Tool calls by `(session, tool call id)`.
    tools:    HashMap<(String, String), ToolState>,
    plan:     Option<Vec<AcpPlanEntry>>,
    cost:     Option<u64>,
    context:  Option<AcpContextWindow>,
}

impl Attempt {
    fn new(stage: AcpStage, number: u64) -> Self {
        Self {
            stage,
            number,
            sessions: HashMap::new(),
            text: None,
            tools: HashMap::new(),
            plan: None,
            cost: None,
            context: None,
        }
    }

    fn notice(&self, kind: AcpNoticeKind) -> AcpNotice {
        AcpNotice {
            stage: self.stage.clone(),
            kind,
        }
    }

    /// Release the buffered assistant text, if any.
    fn flush(&mut self, notices: &mut Vec<AcpNotice>) {
        if let Some((_, text)) = self.text.take()
            && !text.trim().is_empty()
        {
            notices.push(self.notice(AcpNoticeKind::Message { text }));
        }
    }
}

/// The stateful reader of a run's ACP stream items.
#[derive(Default)]
pub(crate) struct AcpObserver {
    /// Attempts by `(execution, firing)`.
    attempts: HashMap<(u64, u64), Attempt>,
}

impl AcpObserver {
    /// The notices one stream item completes, in order.
    pub(crate) fn observe(&mut self, item: &RunStreamItem) -> Vec<AcpNotice> {
        let mut notices = Vec::new();
        if item.kind != RunStreamItemKind::Petri {
            // The run's terminal lifecycle record ends every attempt.
            let terminal = item
                .item
                .pointer("/record/kind")
                .and_then(Value::as_str)
                .is_some_and(|kind| kind == "run.lifecycle")
                && item
                    .item
                    .pointer("/record/status/kind")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "succeeded" | "failed" | "dead"));
            if terminal {
                self.flush_all(&mut notices);
            }
            return notices;
        }
        let Some(name) = item.name() else {
            return notices;
        };
        if name == "run.finished" {
            self.flush_all(&mut notices);
            return notices;
        }
        let Some(key) = firing_key(item) else {
            return notices;
        };
        match name {
            "step.progress.recorded" => {
                let envelope = item
                    .item
                    .pointer("/record/body/ev/custom")
                    .and_then(acp::decode);
                if let Some(envelope) = envelope {
                    self.on_envelope(key, item, &envelope, &mut notices);
                }
            }
            "step.started" => {
                let attempt = attempt_of(item).unwrap_or(1);
                if let Some(state) = self.attempts.get_mut(&key)
                    && attempt > state.number
                {
                    state.flush(&mut notices);
                    *state = Attempt::new(state.stage.clone(), attempt);
                }
            }
            "step.finished" => self.on_finished(key, item, &mut notices),
            "visit.completed" => {
                if let Some(mut state) = self.attempts.remove(&key) {
                    state.flush(&mut notices);
                }
            }
            _ => {}
        }
        notices
    }

    /// The reader stops (the run ended, or a bounded replay reached its
    /// last item): release every stage's buffered text, in stage order.
    pub(crate) fn finish(&mut self) -> Vec<AcpNotice> {
        let mut notices = Vec::new();
        self.flush_all(&mut notices);
        notices
    }

    fn flush_all(&mut self, notices: &mut Vec<AcpNotice>) {
        let mut keys: Vec<(u64, u64)> = self.attempts.keys().copied().collect();
        keys.sort_unstable();
        for key in keys {
            if let Some(state) = self.attempts.get_mut(&key) {
                state.flush(notices);
            }
        }
    }

    fn on_envelope(
        &mut self,
        key: (u64, u64),
        item: &RunStreamItem,
        envelope: &acp::AcpEnvelope,
        notices: &mut Vec<AcpNotice>,
    ) {
        if envelope.firing.is_some_and(|firing| firing != key.1) {
            return;
        }
        let attempt = envelope.attempt.or_else(|| attempt_of(item)).unwrap_or(1);
        let state = self
            .attempts
            .entry(key)
            .or_insert_with(|| Attempt::new(stage_of(item), attempt));
        if attempt < state.number {
            return;
        }
        if attempt > state.number {
            state.flush(notices);
            *state = Attempt::new(state.stage.clone(), attempt);
        }
        if state
            .sessions
            .get(&envelope.session_id)
            .is_some_and(|last| envelope.seq <= *last)
        {
            return;
        }
        state
            .sessions
            .insert(envelope.session_id.clone(), envelope.seq);
        let at = recorded_at(item);
        match &envelope.update {
            AcpUpdate::Text { speaker, text } => {
                let same_session = state
                    .text
                    .as_ref()
                    .is_some_and(|(session, _)| *session == envelope.session_id);
                if *speaker != AcpActivityKind::Message || !same_session {
                    state.flush(notices);
                }
                if *speaker == AcpActivityKind::Message {
                    state
                        .text
                        .get_or_insert_with(|| (envelope.session_id.clone(), String::new()))
                        .1
                        .push_str(text);
                }
            }
            AcpUpdate::ToolCall(patch) => {
                state.flush(notices);
                let tool_key = format!(
                    "acp:{}:{}:{}:{}",
                    key.0, key.1, envelope.session_id, patch.tool_call_id
                );
                let id = (envelope.session_id.clone(), patch.tool_call_id.clone());
                let first_seen = !state.tools.contains_key(&id);
                let tool = state.tools.entry(id).or_insert_with(|| ToolState {
                    call:     AcpToolCall::new(patch.tool_call_id.clone(), at),
                    finished: false,
                });
                patch.apply_to(&mut tool.call, at);
                let title = tool_title(&tool.call);
                let finishes = tool.call.status.is_terminal() && !tool.finished;
                tool.finished |= finishes;
                let failed = tool.call.status == AcpToolStatus::Failed;
                if first_seen {
                    notices.push(state.notice(AcpNoticeKind::ToolStarted {
                        key: tool_key.clone(),
                        title: title.clone(),
                        at,
                    }));
                }
                if finishes {
                    notices.push(state.notice(AcpNoticeKind::ToolFinished {
                        key: tool_key,
                        title,
                        failed,
                        at,
                    }));
                }
            }
            AcpUpdate::Plan(entries) => {
                state.flush(notices);
                if state.plan.as_ref() != Some(entries) {
                    state.plan = Some(entries.clone());
                    notices.push(state.notice(AcpNoticeKind::Plan {
                        entries: entries.clone(),
                    }));
                }
            }
            AcpUpdate::Usage(usage) => {
                let cost = usage.cost_usd_micros.or(state.cost);
                let context = usage.context.or(state.context);
                if (cost, context) != (state.cost, state.context) {
                    state.cost = cost;
                    state.context = context;
                    notices.push(state.notice(AcpNoticeKind::Usage {
                        cost_usd_micros: cost,
                        context,
                    }));
                }
            }
            // A permission exchange, an update Fabro does not project, and
            // whatever a later decoder adds: nothing to show.
            _ => {}
        }
    }

    /// An attempt finished: release its text and summarize what it
    /// reported. An attempt no ACP agent ran (no envelope seen, no ACP
    /// metrics) says nothing.
    fn on_finished(&mut self, key: (u64, u64), item: &RunStreamItem, notices: &mut Vec<AcpNotice>) {
        let metrics = item
            .item
            .pointer("/record/body/outcome/metrics/custom")
            .and_then(|custom| serde_json::from_value(custom.clone()).ok())
            .and_then(|custom| acp::stage_metrics(&custom));
        if metrics.is_none() && !self.attempts.contains_key(&key) {
            return;
        }
        let attempt = attempt_of(item).unwrap_or(1);
        let state = self
            .attempts
            .entry(key)
            .or_insert_with(|| Attempt::new(stage_of(item), attempt));
        if attempt < state.number {
            return;
        }
        state.flush(notices);
        let AcpStageMetrics {
            turns,
            usage,
            context,
        } = metrics.unwrap_or_default();
        let summary = AcpSummary {
            turns,
            tokens: usage
                .map(|usage| usage.tokens)
                .filter(|tokens| *tokens != TokenCounts::default()),
            cost_usd_micros: usage
                .and_then(|usage| usage.cost)
                .map(|cost| cost.usd_micros)
                .or(state.cost),
            context: context.or(state.context),
        };
        if !summary.is_empty() {
            notices.push(state.notice(AcpNoticeKind::Summary(summary)));
        }
    }
}

/// A tool call's name for the terminal: its title, else its kind.
fn tool_title(call: &AcpToolCall) -> String {
    call.title
        .as_deref()
        .or(call.tool_kind.as_deref())
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .unwrap_or("tool")
        .to_string()
}

fn firing_key(item: &RunStreamItem) -> Option<(u64, u64)> {
    Some((
        item.item.pointer("/context/execution")?.as_u64()?,
        item.item.pointer("/subject/firing")?.as_u64()?,
    ))
}

fn attempt_of(item: &RunStreamItem) -> Option<u64> {
    item.item
        .pointer("/record/body/attempt")
        .or_else(|| item.item.pointer("/subject/attempt"))
        .and_then(Value::as_u64)
}

fn stage_of(item: &RunStreamItem) -> AcpStage {
    let node = item.item.pointer("/subject/node");
    let name = node
        .and_then(|node| node.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("?");
    let label = node
        .and_then(|node| node.pointer("/meta/label"))
        .and_then(Value::as_str)
        .filter(|label| !label.is_empty())
        .unwrap_or(name);
    let visit = item
        .item
        .pointer("/subject/visit")
        .and_then(Value::as_u64)
        .unwrap_or(1);
    AcpStage {
        node_name: name.to_string(),
        label:     if visit > 1 {
            format!("{label}@{visit}")
        } else {
            label.to_string()
        },
    }
}

fn recorded_at(item: &RunStreamItem) -> DateTime<Utc> {
    Utc.timestamp_millis_opt(i64::try_from(item.recorded_at).unwrap_or(i64::MAX))
        .single()
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    use fabro_types::fixtures;
    use serde_json::json;

    use super::*;

    /// A Petri engine record of `(execution, firing)` on the node `work`.
    pub(crate) fn engine_item(
        seq: u64,
        (execution, firing): (u64, u64),
        attempt: u64,
        body: &Value,
    ) -> RunStreamItem {
        RunStreamItem {
            run_id:      fixtures::RUN_1,
            stream_seq:  seq,
            kind:        RunStreamItemKind::Petri,
            id:          seq.to_string(),
            recorded_at: 1_789_706_579_000 + seq * 1000,
            item:        json!({
                "origin": "external",
                "context": { "invocation": 0, "execution": execution },
                "subject": {
                    "node": { "id": 2, "name": "work", "kind": "attractor/agent",
                              "meta": { "label": "work", "kind": "agent" } },
                    "firing": firing, "visit": 1, "attempt": attempt,
                    "generation": 0, "branch": { "role": "none" }
                },
                "record": { "seq": seq, "body": body }
            }),
        }
    }

    /// One recorded ACP `session/update` of `stage` at `attempt`.
    pub(crate) fn acp_item(
        seq: u64,
        stage: (u64, u64),
        attempt: u64,
        session: &str,
        session_seq: u64,
        update: &Value,
    ) -> RunStreamItem {
        engine_item(
            seq,
            stage,
            attempt,
            &json!({
                "event": "step.progress.recorded",
                "firing": stage.1,
                "ev": { "custom": {
                    "kind": "acp", "node": "work", "firing": stage.1, "attempt": attempt,
                    "scope": 1,
                    "event": {
                        "session_id": session, "seq": session_seq,
                        "method": "session/update", "update": update,
                    },
                } },
            }),
        )
    }

    pub(crate) fn text_chunk(kind: &str, text: &str) -> Value {
        json!({ "sessionUpdate": kind, "content": { "type": "text", "text": text } })
    }

    pub(crate) fn message(text: &str) -> Value {
        text_chunk("agent_message_chunk", text)
    }

    pub(crate) fn step(seq: u64, stage: (u64, u64), attempt: u64, event: &str) -> RunStreamItem {
        engine_item(
            seq,
            stage,
            attempt,
            &json!({ "event": event, "firing": stage.1, "attempt": attempt }),
        )
    }

    /// A `step.finished` carrying Petri's ACP metrics.
    pub(crate) fn finished(
        seq: u64,
        stage: (u64, u64),
        attempt: u64,
        status: &str,
        custom: &Value,
    ) -> RunStreamItem {
        engine_item(
            seq,
            stage,
            attempt,
            &json!({
                "event": "step.finished", "firing": stage.1, "attempt": attempt,
                "outcome": { "status": status, "metrics": { "custom": custom } },
            }),
        )
    }

    const STAGE: (u64, u64) = (0, 2);

    fn kinds(notices: Vec<AcpNotice>) -> Vec<AcpNoticeKind> {
        notices.into_iter().map(|notice| notice.kind).collect()
    }

    fn observe_all(observer: &mut AcpObserver, items: &[RunStreamItem]) -> Vec<AcpNoticeKind> {
        items
            .iter()
            .flat_map(|item| kinds(observer.observe(item)))
            .collect()
    }

    fn said(text: &str) -> AcpNoticeKind {
        AcpNoticeKind::Message {
            text: text.to_string(),
        }
    }

    /// Chunks are held until an activity boundary and released as one
    /// message; thoughts are a boundary and are never released.
    #[test]
    fn message_chunks_are_released_whole_at_a_boundary() {
        let mut observer = AcpObserver::default();
        let notices = observe_all(&mut observer, &[
            acp_item(1, STAGE, 1, "s", 1, &message("I will ")),
            acp_item(2, STAGE, 1, "s", 2, &message("run the tests.")),
        ]);
        assert_eq!(notices, vec![], "nothing is shown mid-message");

        let notices = observe_all(&mut observer, &[
            acp_item(
                3,
                STAGE,
                1,
                "s",
                3,
                &text_chunk("agent_thought_chunk", "secret"),
            ),
            acp_item(
                4,
                STAGE,
                1,
                "s",
                4,
                &text_chunk("agent_thought_chunk", " plan"),
            ),
            acp_item(5, STAGE, 1, "s", 5, &message("Done.")),
        ]);
        assert_eq!(notices, vec![said("I will run the tests.")]);
        assert_eq!(kinds(observer.finish()), vec![said("Done.")]);
        assert_eq!(kinds(observer.finish()), vec![], "a flush is not repeated");
    }

    /// A tool call is announced at its first update and at its first
    /// terminal status, sparse patches merged; text around it is flushed.
    #[test]
    fn a_tool_call_is_announced_at_its_start_and_its_end() {
        let mut observer = AcpObserver::default();
        let notices = observe_all(&mut observer, &[
            acp_item(1, STAGE, 1, "s", 1, &message("Checking.")),
            acp_item(
                2,
                STAGE,
                1,
                "s",
                2,
                &json!({
                    "sessionUpdate": "tool_call", "toolCallId": "t1", "kind": "execute",
                    "rawInput": { "command": "cargo test" },
                }),
            ),
            acp_item(
                3,
                STAGE,
                1,
                "s",
                3,
                &json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": "t1",
                    "title": "Run tests", "status": "in_progress",
                }),
            ),
            acp_item(
                4,
                STAGE,
                1,
                "s",
                4,
                &json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed",
                }),
            ),
            acp_item(
                5,
                STAGE,
                1,
                "s",
                5,
                &json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed",
                }),
            ),
        ]);

        let key = "acp:0:2:s:t1".to_string();
        assert_eq!(notices.len(), 3, "{notices:?}");
        assert_eq!(notices[0], said("Checking."));
        assert!(matches!(
            &notices[1],
            AcpNoticeKind::ToolStarted { key: started, title, .. }
                if *started == key && title == "execute"
        ));
        assert!(matches!(
            &notices[2],
            AcpNoticeKind::ToolFinished { key: ended, title, failed: true, .. }
                if *ended == key && title == "Run tests"
        ));
    }

    /// A call first seen already finished is announced both ways at once.
    #[test]
    fn a_call_first_seen_finished_starts_and_ends() {
        let mut observer = AcpObserver::default();
        let notices = observe_all(&mut observer, &[acp_item(
            1,
            STAGE,
            1,
            "s",
            1,
            &json!({
                "sessionUpdate": "tool_call_update", "toolCallId": "t9", "status": "completed",
            }),
        )]);
        assert!(matches!(
            notices.as_slice(),
            [
                AcpNoticeKind::ToolStarted { title, .. },
                AcpNoticeKind::ToolFinished { failed: false, .. },
            ] if title == "tool"
        ));
    }

    /// Two parallel firings of one node share the label, the session id,
    /// the sequences and the tool call id without sharing state.
    #[test]
    fn interleaved_firings_with_identical_ids_stay_apart() {
        let (left, right) = ((1, 2), (2, 2));
        let call = json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Edit" });
        let done = json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
        });
        let mut observer = AcpObserver::default();
        let notices = observe_all(&mut observer, &[
            acp_item(1, left, 1, "s", 1, &message("left ")),
            acp_item(2, right, 1, "s", 1, &message("right ")),
            acp_item(3, left, 1, "s", 2, &message("one")),
            acp_item(4, right, 1, "s", 2, &message("two")),
            acp_item(5, left, 1, "s", 3, &call),
            acp_item(6, right, 1, "s", 3, &call),
            acp_item(7, right, 1, "s", 4, &done),
        ]);

        assert_eq!(notices[0], said("left one"));
        assert!(matches!(
            &notices[1],
            AcpNoticeKind::ToolStarted { key, .. } if key == "acp:1:2:s:t1"
        ));
        assert_eq!(notices[2], said("right two"));
        assert!(matches!(
            &notices[3],
            AcpNoticeKind::ToolStarted { key, .. } if key == "acp:2:2:s:t1"
        ));
        assert!(matches!(
            &notices[4],
            AcpNoticeKind::ToolFinished { key, .. } if key == "acp:2:2:s:t1"
        ));
        assert_eq!(notices.len(), 5);
    }

    /// A plan is announced when it changes, an unusable one never; the
    /// live cost and context are announced when either changes.
    #[test]
    fn plans_and_live_usage_are_announced_on_change() {
        let plan = |entries: Value| json!({ "sessionUpdate": "plan", "entries": entries });
        let read = json!([{ "content": "Read", "status": "in_progress" }]);
        let mut observer = AcpObserver::default();
        let notices = observe_all(&mut observer, &[
            acp_item(1, STAGE, 1, "s", 1, &plan(read.clone())),
            acp_item(2, STAGE, 1, "s", 2, &plan(read)),
            acp_item(3, STAGE, 1, "s", 3, &plan(json!("nonsense"))),
            acp_item(
                4,
                STAGE,
                1,
                "s",
                4,
                &json!({
                    "sessionUpdate": "usage_update", "used": 1_500, "size": 200_000,
                }),
            ),
            acp_item(
                5,
                STAGE,
                1,
                "s",
                5,
                &json!({
                    "sessionUpdate": "usage_update", "used": 1_500, "size": 200_000,
                    "cost": { "amount": 0.25, "currency": "USD" },
                }),
            ),
            acp_item(
                6,
                STAGE,
                1,
                "s",
                6,
                &json!({
                    "sessionUpdate": "usage_update", "cost": { "amount": 9, "currency": "EUR" },
                }),
            ),
            acp_item(7, STAGE, 1, "s", 7, &plan(json!([]))),
        ]);

        let window = Some(AcpContextWindow {
            used: 1_500,
            size: 200_000,
        });
        assert_eq!(notices.len(), 4, "{notices:?}");
        assert!(matches!(
            &notices[0],
            AcpNoticeKind::Plan { entries } if entries.len() == 1 && entries[0].content == "Read"
        ));
        assert_eq!(notices[1], AcpNoticeKind::Usage {
            cost_usd_micros: None,
            context:         window,
        });
        assert_eq!(notices[2], AcpNoticeKind::Usage {
            cost_usd_micros: Some(250_000),
            context:         window,
        });
        assert_eq!(notices[3], AcpNoticeKind::Plan {
            entries: Vec::new(),
        });
    }

    /// A finished attempt flushes its text and is summarized from the
    /// terminal metrics, the live figures filling what those lack; a
    /// failed attempt is summarized too, and the retry starts clean.
    #[test]
    fn a_finished_attempt_is_summarized_and_a_retry_starts_clean() {
        let mut observer = AcpObserver::default();
        let notices = observe_all(&mut observer, &[
            step(1, STAGE, 1, "step.started"),
            acp_item(
                2,
                STAGE,
                1,
                "s",
                1,
                &json!({
                    "sessionUpdate": "usage_update", "used": 1_500, "size": 200_000,
                    "cost": { "amount": 0.25, "currency": "USD" },
                }),
            ),
            acp_item(3, STAGE, 1, "s", 2, &message("It broke")),
            finished(
                4,
                STAGE,
                1,
                "failure",
                &json!({
                    "acp.turns": 2,
                    "acp.usage": { "tokens": { "input": 1_200, "output": 300, "reasoning": 40,
                                               "cache_read": 5_000, "cache_write": 0 } },
                }),
            ),
        ]);

        let summary = AcpSummary {
            turns:           Some(2),
            tokens:          Some(TokenCounts {
                input: 1_200,
                output: 300,
                reasoning: 40,
                cache_read: 5_000,
                ..TokenCounts::default()
            }),
            cost_usd_micros: Some(250_000),
            context:         Some(AcpContextWindow {
                used: 1_500,
                size: 200_000,
            }),
        };
        assert_eq!(notices[1..], [
            said("It broke"),
            AcpNoticeKind::Summary(summary)
        ]);
        assert_eq!(
            summary.line(),
            "2 turns \u{b7} 6.2k in / 340 out \u{b7} 5.0k cached \u{b7} $0.25 \u{b7} context 1.5k \
             / 200.0k (1%)"
        );

        let notices = observe_all(&mut observer, &[
            step(5, STAGE, 2, "step.started"),
            acp_item(6, STAGE, 1, "s", 3, &message(" late")),
            acp_item(7, STAGE, 2, "s", 1, &message("Again")),
            finished(
                8,
                STAGE,
                2,
                "success",
                &json!({
                    "acp.turns": 0, "acp.usage": { "tokens": {
                        "input": 0, "output": 0, "reasoning": 0, "cache_read": 0, "cache_write": 0,
                    } },
                }),
            ),
        ]);
        assert_eq!(notices, vec![
            said("Again"),
            AcpNoticeKind::Summary(AcpSummary {
                turns: Some(0),
                ..AcpSummary::default()
            }),
        ]);
    }

    /// A stage no ACP agent ran is never summarized, and a summary shows
    /// only what was reported.
    #[test]
    fn missing_evidence_invents_nothing() {
        let mut observer = AcpObserver::default();
        let notices = observe_all(&mut observer, &[
            step(1, STAGE, 1, "step.started"),
            finished(
                2,
                STAGE,
                1,
                "success",
                &json!({ "pebble.usage": { "tokens": {} } }),
            ),
        ]);
        assert_eq!(notices, vec![]);

        assert_eq!(AcpSummary::default().line(), "");
        let cost_only = AcpSummary {
            cost_usd_micros: Some(0),
            context: Some(AcpContextWindow { used: 3, size: 0 }),
            ..AcpSummary::default()
        };
        assert_eq!(cost_only.line(), "$0.00 \u{b7} context 3 / 0");
    }

    /// A reader that starts mid-attempt and mid-call works with what it
    /// sees; the run's finish releases what is still buffered.
    #[test]
    fn a_cursor_that_starts_mid_attempt_is_usable() {
        let mut observer = AcpObserver::default();
        let notices = observe_all(&mut observer, &[
            acp_item(40, STAGE, 3, "s", 17, &message("lo.")),
            acp_item(
                41,
                STAGE,
                3,
                "s",
                18,
                &json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": "t4", "status": "completed",
                }),
            ),
            acp_item(42, STAGE, 3, "s", 19, &message("Bye")),
            RunStreamItem {
                item: json!({ "record": { "body": { "event": "run.finished" } } }),
                ..step(43, STAGE, 3, "run.finished")
            },
        ]);
        assert_eq!(notices[0], said("lo."));
        assert!(matches!(notices[1], AcpNoticeKind::ToolStarted { .. }));
        assert!(matches!(notices[2], AcpNoticeKind::ToolFinished { .. }));
        assert_eq!(notices[3], said("Bye"));
    }

    /// Agent text reaches the terminal without its escapes.
    #[test]
    fn display_helpers_strip_what_moves_the_cursor() {
        assert_eq!(display_text("\u{1b}[2Jone\r\ntwo\u{7}"), "one\ntwo");
        assert_eq!(display_label("Run\u{1b}[31m tests\n"), "Run tests");
    }
}
