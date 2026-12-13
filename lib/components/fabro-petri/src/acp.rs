//! Petri's ACP progress envelope, decoded.
//!
//! Petri's ACP agent step (Claude Code, Codex, Antigravity over the Agent
//! Client Protocol) records every notification the agent sends on the
//! step's progress channel as a `StepEvent::Custom` payload of `kind =
//! "acp"`: `{ kind, node, firing, attempt, scope, event }`, where `event`
//! is `{ session_id, seq, tool_call_id?, method, update }` for a
//! `session/update`. Petri masks the event before recording it. Permission
//! requests and other ACP methods travel under the same kind with `params`
//! in place of `update`. When `session/new` named the model the session
//! runs, Petri records that answer once as `{ method: "session/new",
//! result }`; a `config_option_update` later in the session reports a
//! change of model the same way an update reports anything else.
//!
//! This module is the one reader of that shape. The run projection, the
//! recorded tool reader and the CLI's progress renderers all decode through
//! [`decode`], so they agree on what an update is and which ones are
//! ignored. Decoding is lenient: a payload that is not an ACP envelope is
//! `None`, and an ACP exchange Fabro does not project (a permission
//! request, an unknown update, a content block that is not text) is
//! [`AcpUpdate::Other`], never an error.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use fabro_types::{
    AcpActivityKind, AcpContextWindow, AcpPlanEntry, AcpToolCall, AcpToolContent, AcpToolStatus,
};
use lithos_llm::types::Usage;
use serde_json::Value;
use smol_str::SmolStr;

/// The `kind` of the progress payload Petri records ACP exchanges under. A
/// test holds it to the constant the Attractor steps export.
pub const ENVELOPE_KIND: &str = "acp";

/// The most bytes of one tool detail (the input, the output, one content
/// text) the projection keeps. A stage's projection is rewritten on every
/// fold pass and served whole, so a tool that prints megabytes must not
/// ride in it; the whole value stays in the run's event stream.
pub const TOOL_DETAIL_LIMIT: usize = 16 * 1024;

/// One recorded ACP exchange, with the identity Petri stamped on it.
#[derive(Clone, Debug, PartialEq)]
pub struct AcpEnvelope {
    /// The firing the recording step served, as the envelope names it.
    pub firing:     Option<u64>,
    /// The attempt of the firing, 1-based, as the envelope names it.
    pub attempt:    Option<u64>,
    /// The ACP session, or the empty string before the agent named one.
    pub session_id: String,
    /// The envelope's sequence within its client connection.
    pub seq:        u64,
    pub update:     AcpUpdate,
}

/// What an envelope reports, as far as Fabro projects it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum AcpUpdate {
    /// One text chunk of an assistant message or of the agent's thoughts.
    Text {
        speaker: AcpActivityKind,
        text:    String,
    },
    /// A `tool_call` or `tool_call_update`: the fields this update carried
    /// for its call.
    ToolCall(Box<AcpToolPatch>),
    /// A valid `plan`: the agent's whole plan, replacing the one before
    /// it. No entries is the agent clearing its plan.
    Plan(Vec<AcpPlanEntry>),
    /// A `usage_update` with at least one figure Fabro can use.
    Usage(AcpUsageUpdate),
    /// The model the session runs: what `session/new` answered, or a
    /// `config_option_update` that names the model option.
    Model(AcpSessionModel),
    /// An exchange Fabro does not project: a permission request, another
    /// ACP method, an unknown update or an unsupported content block. Its
    /// record stays in the run's event stream.
    Other,
}

/// The usable figures of one live `usage_update`. Each is independent: an
/// update may carry one and not the other, and `None` keeps what an
/// earlier update reported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AcpUsageUpdate {
    /// The session's cumulative cost in millionths of a US dollar. A cost
    /// in another currency, or without a finite non-negative amount, is not
    /// a figure Fabro can use.
    pub cost_usd_micros: Option<u64>,
    /// The context window, when the update carried both of its figures as
    /// non-negative integers. Half a pair is not a report.
    pub context:         Option<AcpContextWindow>,
}

/// The model an ACP session runs, as the agent reported it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcpSessionModel {
    /// The provider behind the agent (`anthropic` for Claude Code, `openai`
    /// for Codex, `google` for Antigravity and Gemini), when the record
    /// names the agent: `session/new` does, a `config_option_update` does
    /// not.
    pub provider: Option<String>,
    /// The model, without its thought level: the `model` option's current
    /// value, else the session's `models.currentModelId`.
    pub model:    String,
    /// The `thought_level` option's current value, unless it is the agent's
    /// `default`.
    pub effort:   Option<String>,
}

impl AcpSessionModel {
    /// The provider a model on an agent nobody recognizes goes under.
    pub const UNKNOWN_PROVIDER: &'static str = "acp";

    /// The model with its thought level, `model[effort]`, the way Codex and
    /// Antigravity name a model and Fabro shows one: two levels of one
    /// model are two rows of a run's usage.
    #[must_use]
    pub fn model_id(&self) -> String {
        match &self.effort {
            Some(effort) => format!("{}[{effort}]", self.model),
            None => self.model.clone(),
        }
    }
}

/// The metrics Petri's ACP step puts on a finished attempt (`acp.turns`,
/// `acp.usage`, `acp.context`), each `None` when absent or unreadable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AcpStageMetrics {
    /// The prompt turns the attempt took.
    pub turns:   Option<u64>,
    /// The tokens the agent's usage extension reported and the session's
    /// last US dollar cost. Token counters the agent never reported are
    /// zero, which is how "not reported" reads here.
    pub usage:   Option<Usage>,
    /// The attempt's last context window report (`acp.context`).
    pub context: Option<AcpContextWindow>,
}

/// The ACP metrics among a finished attempt's custom metrics. `None` when
/// the attempt was not an ACP agent's.
#[must_use]
pub fn stage_metrics(custom: &BTreeMap<SmolStr, Value>) -> Option<AcpStageMetrics> {
    let metrics = AcpStageMetrics {
        turns:   custom.get("acp.turns").and_then(Value::as_u64),
        usage:   custom
            .get("acp.usage")
            .and_then(|usage| serde_json::from_value(usage.clone()).ok()),
        context: custom.get("acp.context").and_then(context_window),
    };
    (metrics != AcpStageMetrics::default()).then_some(metrics)
}

/// One sparse update of a tool call. `None` is a field the update did not
/// carry, which keeps what an earlier update reported.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AcpToolPatch {
    pub tool_call_id:        String,
    pub title:               Option<String>,
    pub tool_kind:           Option<String>,
    /// `_meta.claudeCode.toolName`.
    pub tool_name:           Option<String>,
    /// `_meta.claudeCode.parentToolUseId`.
    pub parent_tool_call_id: Option<String>,
    pub status:              Option<AcpToolStatus>,
    pub raw_input:           Option<Value>,
    pub raw_output:          Option<Value>,
    /// The update's text and diff content, when it carried a content list.
    pub content:             Option<Vec<AcpToolContent>>,
    /// Whether a detail of this update was cut to [`TOOL_DETAIL_LIMIT`].
    pub truncated:           bool,
}

impl AcpToolPatch {
    /// Apply the update to its call: every field it carries replaces the
    /// call's, every field it omits is retained. A call first seen in an
    /// update starts from [`AcpToolCall::new`], so the same merge serves a
    /// `tool_call` and a `tool_call_update` in either order.
    pub fn apply_to(&self, call: &mut AcpToolCall, at: DateTime<Utc>) {
        if let Some(title) = &self.title {
            call.title = Some(title.clone());
        }
        if let Some(kind) = &self.tool_kind {
            call.tool_kind = Some(kind.clone());
        }
        if let Some(name) = &self.tool_name {
            call.tool_name = Some(name.clone());
        }
        if let Some(parent) = &self.parent_tool_call_id {
            call.parent_tool_call_id = Some(parent.clone());
        }
        if let Some(status) = self.status {
            call.status = status;
        }
        if let Some(input) = &self.raw_input {
            call.raw_input = Some(input.clone());
        }
        if let Some(output) = &self.raw_output {
            call.raw_output = Some(output.clone());
        }
        if let Some(content) = &self.content {
            call.content.clone_from(content);
        }
        call.truncated |= self.truncated;
        call.updated_at = at;
    }
}

/// Decode a `step.progress.recorded` custom payload as an ACP envelope.
/// `None` when the payload is not one or carries no sequence.
#[must_use]
pub fn decode(payload: &Value) -> Option<AcpEnvelope> {
    if payload.get("kind").and_then(Value::as_str) != Some(ENVELOPE_KIND) {
        return None;
    }
    let event = payload.get("event")?;
    let seq = event.get("seq").and_then(Value::as_u64)?;
    let session_id = event
        .get("session_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let update = match event.get("method").and_then(Value::as_str) {
        Some("session/update") => event.get("update").map_or(AcpUpdate::Other, decode_update),
        Some("session/new") => event
            .get("result")
            .and_then(session_model)
            .map_or(AcpUpdate::Other, AcpUpdate::Model),
        _ => AcpUpdate::Other,
    };
    Some(AcpEnvelope {
        firing: payload.get("firing").and_then(Value::as_u64),
        attempt: payload.get("attempt").and_then(Value::as_u64),
        session_id,
        seq,
        update,
    })
}

fn decode_update(update: &Value) -> AcpUpdate {
    match update.get("sessionUpdate").and_then(Value::as_str) {
        Some("agent_message_chunk") => text_chunk(AcpActivityKind::Message, update),
        Some("agent_thought_chunk") => text_chunk(AcpActivityKind::Thought, update),
        Some("tool_call" | "tool_call_update") => tool_patch(update)
            .map_or(AcpUpdate::Other, |patch| {
                AcpUpdate::ToolCall(Box::new(patch))
            }),
        Some("plan") => plan(update).map_or(AcpUpdate::Other, AcpUpdate::Plan),
        Some("usage_update") => usage_update(update).map_or(AcpUpdate::Other, AcpUpdate::Usage),
        Some("config_option_update") => {
            session_model(update).map_or(AcpUpdate::Other, AcpUpdate::Model)
        }
        _ => AcpUpdate::Other,
    }
}

/// A plan update's entries, in reported order. `None` when the update is
/// not a whole plan: `entries` is missing or not a list, or an entry has no
/// text. A plan replaces its predecessor whole, so half of one is not a
/// plan; the reader keeps the last valid one. A status or priority Fabro
/// does not know is one the entry did not supply.
fn plan(update: &Value) -> Option<Vec<AcpPlanEntry>> {
    update
        .get("entries")?
        .as_array()?
        .iter()
        .map(|entry| {
            let field = |key: &str| entry.get(key).and_then(Value::as_str);
            Some(AcpPlanEntry {
                content:  field("content")?.to_string(),
                status:   field("status").and_then(|status| status.parse().ok()),
                priority: field("priority").and_then(|priority| priority.parse().ok()),
            })
        })
        .collect()
}

/// The model a `session/new` answer or a `config_option_update` names:
/// the current value of the option of category `model`, else
/// `models.currentModelId`, with the `thought_level` option's current value
/// beside it. `None` when it names no model.
fn session_model(value: &Value) -> Option<AcpSessionModel> {
    let options = value
        .get("configOptions")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let current = |category: &str| {
        options
            .iter()
            .find(|option| option.get("category").and_then(Value::as_str) == Some(category))
            .and_then(|option| option.get("currentValue"))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
    };
    let model = current("model").or_else(|| {
        value
            .pointer("/models/currentModelId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
    })?;
    let provider = value
        .pointer("/agentInfo/name")
        .and_then(Value::as_str)
        .map(agent_provider);
    Some(AcpSessionModel {
        provider,
        model: model.to_string(),
        effort: current("thought_level")
            .filter(|effort| *effort != "default")
            .map(str::to_string),
    })
}

/// The provider behind an ACP agent, read off the name it gives in
/// `agentInfo`.
fn agent_provider(agent: &str) -> String {
    let agent = agent.to_ascii_lowercase();
    let provider = if agent.contains("claude") {
        "anthropic"
    } else if agent.contains("codex") {
        "openai"
    } else if agent.contains("antigravity") || agent.contains("gemini") {
        "google"
    } else {
        AcpSessionModel::UNKNOWN_PROVIDER
    };
    provider.to_string()
}

/// A `usage_update`'s usable figures; `None` when it carries none.
fn usage_update(update: &Value) -> Option<AcpUsageUpdate> {
    let usage = AcpUsageUpdate {
        cost_usd_micros: update.get("cost").and_then(usd_micros),
        context:         context_window(update),
    };
    (usage != AcpUsageUpdate::default()).then_some(usage)
}

/// The `{ used, size }` pair of a usage update or of the `acp.context`
/// metric: both figures or nothing, as Petri's own tally reads it.
fn context_window(value: &Value) -> Option<AcpContextWindow> {
    Some(AcpContextWindow {
        used: value.get("used").and_then(Value::as_u64)?,
        size: value.get("size").and_then(Value::as_u64)?,
    })
}

/// An ACP cost (`{ amount, currency }`) in millionths of a US dollar, by
/// the rule Petri's own tally applies: US dollars only, a finite
/// non-negative amount, rounded to the micro.
fn usd_micros(cost: &Value) -> Option<u64> {
    if cost.get("currency").and_then(Value::as_str) != Some("USD") {
        return None;
    }
    let amount = cost.get("amount").and_then(Value::as_f64)?;
    if !amount.is_finite() || amount < 0.0 {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "rounded and non-negative; the cast saturates on an absurd amount"
    )]
    let micros = (amount * 1_000_000.0).round() as u64;
    Some(micros)
}

/// A chunk's text, when its content block is a text block.
fn text_chunk(speaker: AcpActivityKind, update: &Value) -> AcpUpdate {
    let content = update.get("content");
    let is_text = content
        .and_then(|content| content.get("type"))
        .and_then(Value::as_str)
        == Some("text");
    match content
        .and_then(|content| content.get("text"))
        .and_then(Value::as_str)
    {
        Some(text) if is_text => AcpUpdate::Text {
            speaker,
            text: text.to_string(),
        },
        _ => AcpUpdate::Other,
    }
}

/// A tool update's fields. `None` when it names no call. The running wire
/// status is `in_progress`; a status Fabro does not know leaves the call's
/// status where it was, like any other unrecognized metadata.
fn tool_patch(update: &Value) -> Option<AcpToolPatch> {
    let text = |key: &str| update.get(key).and_then(Value::as_str).map(str::to_string);
    // Claude Code's own metadata: the tool's name, and for a call a
    // subagent made, the subagent call's id.
    let claude_code = |key: &str| {
        update
            .pointer(&format!("/_meta/claudeCode/{key}"))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    let mut truncated = false;
    let mut detail = |key: &str| {
        let value = update.get(key).filter(|value| !value.is_null())?;
        Some(bounded_value(value, &mut truncated))
    };
    let raw_input = detail("rawInput");
    let raw_output = detail("rawOutput");
    let content = update
        .get("content")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| tool_content(item, &mut truncated))
                .collect()
        });
    Some(AcpToolPatch {
        tool_call_id: text("toolCallId")?,
        title: text("title"),
        tool_kind: text("kind"),
        tool_name: claude_code("toolName"),
        parent_tool_call_id: claude_code("parentToolUseId"),
        status: match update.get("status").and_then(Value::as_str) {
            Some("pending") => Some(AcpToolStatus::Pending),
            Some("in_progress") => Some(AcpToolStatus::Running),
            Some("completed") => Some(AcpToolStatus::Completed),
            Some("failed") => Some(AcpToolStatus::Failed),
            _ => None,
        },
        raw_input,
        raw_output,
        content,
        truncated,
    })
}

/// One item of a tool update's content list: a text block or a diff. A
/// terminal, an image and anything newer are not projected.
fn tool_content(item: &Value, truncated: &mut bool) -> Option<AcpToolContent> {
    let field =
        |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
    match item.get("type").and_then(Value::as_str) {
        Some("content") => {
            let block = item.get("content")?;
            if block.get("type").and_then(Value::as_str) != Some("text") {
                return None;
            }
            Some(AcpToolContent::text(bounded_text(
                &field(block, "text")?,
                truncated,
            )))
        }
        Some("diff") => Some(AcpToolContent::diff(
            field(item, "path")?,
            field(item, "oldText").map(|text| bounded_text(&text, truncated)),
            bounded_text(&field(item, "newText")?, truncated),
        )),
        _ => None,
    }
}

/// `text`, or its leading [`TOOL_DETAIL_LIMIT`] bytes on a character
/// boundary.
fn bounded_text(text: &str, truncated: &mut bool) -> String {
    if text.len() <= TOOL_DETAIL_LIMIT {
        return text.to_string();
    }
    *truncated = true;
    let mut end = TOOL_DETAIL_LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}

/// `value`, or the leading part of its JSON text when that is over the
/// limit: a cut JSON document is no longer JSON, so it is kept as a string.
fn bounded_value(value: &Value, truncated: &mut bool) -> Value {
    let Value::String(text) = value else {
        let json = value.to_string();
        if json.len() <= TOOL_DETAIL_LIMIT {
            return value.clone();
        }
        return Value::String(bounded_text(&json, truncated));
    };
    Value::String(bounded_text(text, truncated))
}

/// The output a finished tool call reported, as text: its `raw_output`
/// when it has one (a string as it is, anything else as JSON), else its
/// text content joined by newlines.
#[must_use]
pub fn tool_output_text(call: &AcpToolCall) -> Option<String> {
    match &call.raw_output {
        Some(Value::String(text)) => return Some(text.clone()),
        Some(value) => return Some(value.to_string()),
        None => {}
    }
    let texts: Vec<&str> = call
        .content
        .iter()
        .filter_map(|item| item.text.as_deref())
        .collect();
    (!texts.is_empty()).then(|| texts.join("\n"))
}

#[cfg(test)]
mod tests {
    use fabro_types::{AcpPlanEntryPriority, AcpPlanEntryStatus};
    use petri_attractor_steps::acp as petri_acp;
    use serde_json::json;

    use super::*;

    fn envelope(event: &Value) -> Value {
        json!({
            "kind": petri_acp::ENVELOPE_KIND,
            "node": "build",
            "firing": 4,
            "attempt": 2,
            "scope": 1,
            "event": event,
        })
    }

    /// The kind the decoder matches is the one the Attractor step records.
    #[test]
    fn the_envelope_kind_is_petris() {
        assert_eq!(ENVELOPE_KIND, petri_acp::ENVELOPE_KIND);
        assert_eq!(
            decode(&json!({ "kind": "pebble", "event": { "seq": 1 } })),
            None
        );
    }

    #[test]
    fn a_message_chunk_decodes_with_its_identity_and_whitespace() {
        let decoded = decode(&envelope(&json!({
            "session_id": "sess-1",
            "seq": 7,
            "method": "session/update",
            "update": {
                "sessionUpdate": "agent_message_chunk",
                "content": { "type": "text", "text": "  two\n lines " },
            },
        })))
        .expect("an ACP envelope decodes");

        assert_eq!(decoded, AcpEnvelope {
            firing:     Some(4),
            attempt:    Some(2),
            session_id: "sess-1".to_string(),
            seq:        7,
            update:     AcpUpdate::Text {
                speaker: AcpActivityKind::Message,
                text:    "  two\n lines ".to_string(),
            },
        });
    }

    #[test]
    fn a_thought_chunk_decodes_as_a_thought() {
        let decoded = decode(&envelope(&json!({
            "session_id": "sess-1",
            "seq": 1,
            "method": "session/update",
            "update": {
                "sessionUpdate": "agent_thought_chunk",
                "content": { "type": "text", "text": "hm" },
            },
        })))
        .expect("an ACP envelope decodes");

        assert_eq!(decoded.update, AcpUpdate::Text {
            speaker: AcpActivityKind::Thought,
            text:    "hm".to_string(),
        });
    }

    /// A permission exchange, another method, an unknown update and a
    /// non-text block all decode, as exchanges Fabro does not project.
    #[test]
    fn what_fabro_does_not_project_decodes_as_other() {
        for event in [
            json!({ "session_id": "s", "seq": 1, "method": "session/request_permission",
                    "params": { "toolCall": { "toolCallId": "t1" } },
                    "outcome": { "outcome": "selected", "optionId": "allow" } }),
            json!({ "session_id": "s", "seq": 2, "method": "session/other", "params": {} }),
            json!({ "session_id": "s", "seq": 3, "method": "session/update",
                    "update": { "sessionUpdate": "current_mode_update", "modeId": "code" } }),
            json!({ "session_id": "s", "seq": 4, "method": "session/update",
                    "update": { "sessionUpdate": "agent_message_chunk",
                                "content": { "type": "image", "data": "…" } } }),
            json!({ "session_id": null, "seq": 5, "method": "session/update", "update": null }),
        ] {
            let decoded = decode(&envelope(&event)).expect("an ACP envelope decodes");
            assert_eq!(decoded.update, AcpUpdate::Other, "{event}");
        }
    }

    fn tool_update(update: &Value) -> AcpUpdate {
        decode(&envelope(&json!({
            "session_id": "s",
            "seq": 1,
            "tool_call_id": update["toolCallId"],
            "method": "session/update",
            "update": update,
        })))
        .expect("an ACP envelope decodes")
        .update
    }

    fn at(second: u32) -> DateTime<Utc> {
        format!("2026-12-12T10:00:{second:02}Z")
            .parse()
            .expect("a timestamp")
    }

    #[test]
    fn a_tool_call_decodes_its_reported_fields() {
        let update = tool_update(&json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "t1",
            "title": "Run tests",
            "kind": "execute",
            "status": "in_progress",
            "rawInput": { "command": "cargo test" },
            "locations": [{ "path": "/w/src" }],
            "content": [
                { "type": "content", "content": { "type": "text", "text": "running" } },
                { "type": "diff", "path": "a.rs", "oldText": null, "newText": "fn a() {}" },
                { "type": "terminal", "terminalId": "term-1" },
                { "type": "content", "content": { "type": "image", "data": "…" } },
            ],
        }));

        assert_eq!(
            update,
            AcpUpdate::ToolCall(Box::new(AcpToolPatch {
                tool_call_id:        "t1".to_string(),
                title:               Some("Run tests".to_string()),
                tool_kind:           Some("execute".to_string()),
                tool_name:           None,
                parent_tool_call_id: None,
                status:              Some(AcpToolStatus::Running),
                raw_input:           Some(json!({ "command": "cargo test" })),
                raw_output:          None,
                content:             Some(vec![
                    AcpToolContent::text("running"),
                    AcpToolContent::diff("a.rs", None, "fn a() {}".to_string()),
                ]),
                truncated:           false,
            }))
        );
    }

    /// Claude Code names its tool and, for a call a subagent made, the
    /// subagent call, under `_meta.claudeCode`; the rest of its metadata
    /// is not projected.
    #[test]
    fn claude_codes_tool_name_and_subagent_parent_decode() {
        let AcpUpdate::ToolCall(launch) = tool_update(&json!({
            "_meta": { "claudeCode": { "toolName": "Agent" } },
            "sessionUpdate": "tool_call", "toolCallId": "toolu_a",
            "title": "Task", "kind": "think", "status": "pending",
        })) else {
            panic!("not a tool update");
        };
        assert_eq!(launch.tool_name.as_deref(), Some("Agent"));
        assert_eq!(launch.parent_tool_call_id, None);

        let AcpUpdate::ToolCall(child) = tool_update(&json!({
            "_meta": { "claudeCode": {
                "toolName": "WebFetch",
                "parentToolUseId": "toolu_a",
                "toolResponse": { "code": 200 },
            } },
            "sessionUpdate": "tool_call_update", "toolCallId": "toolu_b",
            "status": "completed",
        })) else {
            panic!("not a tool update");
        };
        assert_eq!(child.tool_name.as_deref(), Some("WebFetch"));
        assert_eq!(child.parent_tool_call_id.as_deref(), Some("toolu_a"));

        let mut call = AcpToolCall::new("toolu_b", at(1));
        child.apply_to(&mut call, at(2));
        let AcpUpdate::ToolCall(bare) = tool_update(&json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "toolu_b", "rawOutput": "ok",
        })) else {
            panic!("not a tool update");
        };
        bare.apply_to(&mut call, at(3));
        assert_eq!(call.tool_name.as_deref(), Some("WebFetch"));
        assert_eq!(
            call.parent_tool_call_id.as_deref(),
            Some("toolu_a"),
            "an update without metadata keeps the parent"
        );
    }

    /// A sparse update carries only what changed; an unknown status and a
    /// null detail are fields it did not carry.
    #[test]
    fn a_sparse_tool_update_decodes_only_what_it_carries() {
        let update = tool_update(&json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "t1",
            "status": "hibernating",
            "rawOutput": null,
        }));

        assert_eq!(
            update,
            AcpUpdate::ToolCall(Box::new(AcpToolPatch {
                tool_call_id: "t1".to_string(),
                ..AcpToolPatch::default()
            }))
        );
        assert_eq!(
            tool_update(&json!({ "sessionUpdate": "tool_call_update", "status": "completed" })),
            AcpUpdate::Other,
            "an update that names no call is not a call"
        );
    }

    /// Omitted fields keep their value, in whichever order the call's
    /// updates arrive.
    #[test]
    fn a_patch_retains_what_it_omits() {
        let AcpUpdate::ToolCall(first) = tool_update(&json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "t1",
            "status": "completed", "rawOutput": "ok",
        })) else {
            panic!("not a tool update");
        };
        let AcpUpdate::ToolCall(second) = tool_update(&json!({
            "sessionUpdate": "tool_call", "toolCallId": "t1",
            "title": "Read file", "kind": "read", "rawInput": { "path": "a" },
        })) else {
            panic!("not a tool update");
        };
        let mut call = AcpToolCall::new("t1", at(1));
        assert_eq!(call.status, AcpToolStatus::Pending);

        first.apply_to(&mut call, at(2));
        second.apply_to(&mut call, at(3));

        assert_eq!(call.status, AcpToolStatus::Completed);
        assert_eq!(call.title.as_deref(), Some("Read file"));
        assert_eq!(call.tool_kind.as_deref(), Some("read"));
        assert_eq!(call.raw_input, Some(json!({ "path": "a" })));
        assert_eq!(call.raw_output, Some(json!("ok")));
        assert_eq!(call.updated_at, at(3));
        assert_eq!(tool_output_text(&call).as_deref(), Some("ok"));
    }

    /// A detail over the limit is cut on a character boundary and marked;
    /// cut JSON is kept as text.
    #[test]
    fn an_oversized_tool_detail_is_bounded() {
        let long = "é".repeat(TOOL_DETAIL_LIMIT);
        let AcpUpdate::ToolCall(patch) = tool_update(&json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "t1",
            "rawOutput": { "stdout": long },
            "rawInput": "short",
            "content": [{ "type": "content", "content": { "type": "text", "text": long } }],
        })) else {
            panic!("not a tool update");
        };

        assert!(patch.truncated);
        assert_eq!(patch.raw_input, Some(json!("short")));
        let Some(Value::String(output)) = &patch.raw_output else {
            panic!("a cut output is text");
        };
        assert!(output.len() <= TOOL_DETAIL_LIMIT);
        assert!(output.starts_with("{\"stdout\":\"é"));
        let text = patch.content.expect("content")[0]
            .text
            .clone()
            .expect("text");
        assert!(text.len() <= TOOL_DETAIL_LIMIT);
        assert!(text.chars().all(|c| c == 'é'));
    }

    fn plan_update(update: &Value) -> AcpUpdate {
        decode(&envelope(&json!({
            "session_id": "s", "seq": 1, "method": "session/update", "update": update,
        })))
        .expect("an ACP envelope decodes")
        .update
    }

    /// A plan decodes whole, in order; a status or priority Fabro does not
    /// know is absent, and no entries is still a plan.
    #[test]
    fn a_plan_decodes_its_entries_in_order() {
        let update = plan_update(&json!({
            "sessionUpdate": "plan",
            "entries": [
                { "content": "Read", "status": "completed", "priority": "high" },
                { "content": "Fix", "status": "in_progress", "priority": "urgent" },
                { "content": "Ship", "status": "blocked" },
            ],
        }));

        let entry = |content: &str, status, priority| AcpPlanEntry {
            content: content.to_string(),
            status,
            priority,
        };
        assert_eq!(
            update,
            AcpUpdate::Plan(vec![
                entry(
                    "Read",
                    Some(AcpPlanEntryStatus::Completed),
                    Some(AcpPlanEntryPriority::High)
                ),
                entry("Fix", Some(AcpPlanEntryStatus::InProgress), None),
                entry("Ship", None, None),
            ])
        );
        assert_eq!(
            plan_update(&json!({ "sessionUpdate": "plan", "entries": [] })),
            AcpUpdate::Plan(Vec::new())
        );
    }

    /// A plan without a list of entries, or with an entry that has no
    /// text, is not a plan.
    #[test]
    fn a_partial_or_malformed_plan_is_not_a_plan() {
        for update in [
            json!({ "sessionUpdate": "plan" }),
            json!({ "sessionUpdate": "plan", "entries": null }),
            json!({ "sessionUpdate": "plan", "entries": { "content": "x" } }),
            json!({ "sessionUpdate": "plan",
                    "entries": [{ "content": "a" }, { "status": "pending" }] }),
            json!({ "sessionUpdate": "plan", "entries": [{ "content": 7 }] }),
            json!({ "sessionUpdate": "plan", "entries": ["a"] }),
        ] {
            assert_eq!(plan_update(&update), AcpUpdate::Other, "{update}");
        }
    }

    /// A usage update decodes the cost by Petri's rule; one without a
    /// usable figure is not projected.
    #[test]
    fn a_usage_update_decodes_a_us_dollar_cost() {
        let cost = |cost: Value| {
            plan_update(&json!({ "sessionUpdate": "usage_update", "used": 1, "cost": cost }))
        };
        let usage = |cost_usd_micros| {
            AcpUpdate::Usage(AcpUsageUpdate {
                cost_usd_micros,
                context: None,
            })
        };
        assert_eq!(
            cost(json!({ "amount": 0.123_456_7, "currency": "USD" })),
            usage(Some(123_457))
        );
        assert_eq!(
            cost(json!({ "amount": 0, "currency": "USD" })),
            usage(Some(0))
        );
        for unusable in [
            json!({ "amount": 1.0, "currency": "EUR" }),
            json!({ "amount": 1.0 }),
            json!({ "amount": -0.5, "currency": "USD" }),
            json!({ "amount": "1.0", "currency": "USD" }),
            json!({ "currency": "USD" }),
            json!(null),
        ] {
            assert_eq!(cost(unusable.clone()), AcpUpdate::Other, "{unusable}");
        }
    }

    /// A context report is both figures or nothing, independent of the
    /// cost beside it.
    #[test]
    fn a_usage_update_decodes_a_whole_context_pair() {
        let update = |fields: Value| {
            let mut update = fields;
            update["sessionUpdate"] = json!("usage_update");
            plan_update(&update)
        };
        let window = |used, size| Some(AcpContextWindow { used, size });
        assert_eq!(
            update(json!({ "used": 1_500, "size": 200_000 })),
            AcpUpdate::Usage(AcpUsageUpdate {
                cost_usd_micros: None,
                context:         window(1_500, 200_000),
            })
        );
        assert_eq!(
            update(json!({ "used": 0, "size": 0,
                           "cost": { "amount": 1, "currency": "USD" } })),
            AcpUpdate::Usage(AcpUsageUpdate {
                cost_usd_micros: Some(1_000_000),
                context:         window(0, 0),
            })
        );
        for partial in [
            json!({ "used": 5 }),
            json!({ "size": 5 }),
            json!({ "used": -1, "size": 5 }),
            json!({ "used": 1.5, "size": 5 }),
            json!({ "used": "5", "size": 5 }),
            json!({}),
        ] {
            assert_eq!(update(partial.clone()), AcpUpdate::Other, "{partial}");
        }
    }

    /// The terminal metrics read as Petri writes them, and an attempt
    /// without them is not an ACP agent's.
    #[test]
    fn stage_metrics_read_petris_terminal_metrics() {
        let mut custom: BTreeMap<SmolStr, Value> = BTreeMap::new();
        custom.insert("pebble.usage".into(), json!({}));
        assert_eq!(stage_metrics(&custom), None);

        custom.insert("acp.turns".into(), json!(0));
        custom.insert(
            "acp.usage".into(),
            json!({
                "tokens": { "input": 10, "output": 2, "reasoning": 0,
                            "cache_read": 0, "cache_write": 0 },
                "cost": { "usd_micros": 1_500, "source": "provider" },
            }),
        );
        let metrics = stage_metrics(&custom).expect("ACP metrics");
        assert_eq!(metrics.turns, Some(0));
        let usage = metrics.usage.expect("a usage");
        assert_eq!(usage.tokens.input, 10);
        assert_eq!(usage.cost.map(|cost| cost.usd_micros), Some(1_500));

        assert_eq!(metrics.context, None);

        custom.insert("acp.context".into(), json!({ "used": 7, "size": 9 }));
        assert_eq!(
            stage_metrics(&custom).and_then(|metrics| metrics.context),
            Some(AcpContextWindow { used: 7, size: 9 })
        );
        custom.insert("acp.usage".into(), json!("garbled"));
        assert_eq!(
            stage_metrics(&custom).and_then(|metrics| metrics.usage),
            None
        );
    }

    fn session_new(result: &Value) -> AcpUpdate {
        decode(&envelope(&json!({
            "session_id": "s", "seq": 1, "method": "session/new", "result": result,
        })))
        .expect("an envelope")
        .update
    }

    fn session_model(provider: Option<&str>, model: &str, effort: Option<&str>) -> AcpUpdate {
        AcpUpdate::Model(AcpSessionModel {
            provider: provider.map(str::to_string),
            model:    model.to_string(),
            effort:   effort.map(str::to_string),
        })
    }

    /// What Petri records of `session/new` for the three agents Fabro
    /// runs, in the shapes they answer with: Claude Code names its model
    /// only as an option (an alias, at the agent's default effort), Codex
    /// and Antigravity also name a current model id that folds the effort
    /// in. The model is the option's value and the effort stands beside it.
    #[test]
    fn session_new_decodes_the_model_each_agent_runs() {
        let option = |category: &str, value: &str| json!({ "id": category, "category": category, "currentValue": value });
        assert_eq!(
            session_new(&json!({
                "agentInfo": { "name": "@agentclientprotocol/claude-agent-acp" },
                "configOptions": [option("model", "fable"), option("thought_level", "default")],
            })),
            session_model(Some("anthropic"), "fable", None)
        );
        assert_eq!(
            session_new(&json!({
                "agentInfo": { "name": "@agentclientprotocol/codex-acp" },
                "models": { "currentModelId": "gpt-6.2-sol[medium]" },
                "configOptions": [option("model", "gpt-6.2-sol"), option("thought_level", "medium")],
            })),
            session_model(Some("openai"), "gpt-6.2-sol", Some("medium"))
        );
        assert_eq!(
            session_new(&json!({
                "agentInfo": { "name": "Antigravity ACP Server" },
                "models": { "currentModelId": "gemini-4-neon-high" },
                "configOptions": [option("model", "gemini-4-neon"), option("thought_level", "high")],
            })),
            session_model(Some("google"), "gemini-4-neon", Some("high"))
        );
    }

    /// An agent that names only a current model id, or no agent, still
    /// names its model; one that names no model reports nothing.
    #[test]
    fn session_new_falls_back_to_the_current_model_id() {
        assert_eq!(
            session_new(&json!({ "models": { "currentModelId": "m-1" } })),
            session_model(None, "m-1", None)
        );
        assert_eq!(
            session_new(&json!({
                "agentInfo": { "name": "some-agent" },
                "models": { "currentModelId": "m-1" },
            })),
            session_model(Some(AcpSessionModel::UNKNOWN_PROVIDER), "m-1", None)
        );
        assert_eq!(
            session_new(&json!({ "agentInfo": { "name": "x" } })),
            AcpUpdate::Other
        );
        assert_eq!(session_new(&json!(null)), AcpUpdate::Other);
    }

    /// A model change mid-session arrives as a `config_option_update`,
    /// which names no agent.
    #[test]
    fn a_config_option_update_naming_the_model_decodes_as_the_model() {
        assert_eq!(
            plan_update(&json!({
                "sessionUpdate": "config_option_update",
                "configOptions": [{ "id": "model", "category": "model", "currentValue": "opus" }],
            })),
            session_model(None, "opus", None)
        );
        assert_eq!(
            plan_update(&json!({
                "sessionUpdate": "config_option_update",
                "configOptions": [{ "id": "mode", "category": "mode", "currentValue": "plan" }],
            })),
            AcpUpdate::Other
        );
    }

    #[test]
    fn a_model_id_carries_the_effort() {
        let model = |effort: Option<&str>| AcpSessionModel {
            provider: None,
            model:    "gpt-6.2-sol".into(),
            effort:   effort.map(str::to_string),
        };
        assert_eq!(model(None).model_id(), "gpt-6.2-sol");
        assert_eq!(model(Some("high")).model_id(), "gpt-6.2-sol[high]");
    }

    #[test]
    fn an_envelope_without_a_sequence_is_not_decoded() {
        assert_eq!(
            decode(&envelope(
                &json!({ "session_id": "s", "method": "session/update" })
            )),
            None
        );
        assert_eq!(decode(&json!({ "kind": "acp" })), None);
    }
}
