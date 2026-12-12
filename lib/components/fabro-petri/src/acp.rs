//! Petri's ACP progress envelope, decoded.
//!
//! Petri's ACP agent step (Claude Code, Codex, Antigravity over the Agent
//! Client Protocol) records every notification the agent sends on the
//! step's progress channel as a `StepEvent::Custom` payload of `kind =
//! "acp"`: `{ kind, node, firing, attempt, scope, event }`, where `event`
//! is `{ session_id, seq, tool_call_id?, method, update }` for a
//! `session/update`. Petri masks the event before recording it. Permission
//! requests and other ACP methods travel under the same kind with `params`
//! in place of `update`.
//!
//! This module is the one reader of that shape. The run projection, the
//! recorded tool reader and the CLI's progress renderers all decode through
//! [`decode`], so they agree on what an update is and which ones are
//! ignored. Decoding is lenient: a payload that is not an ACP envelope is
//! `None`, and an ACP exchange Fabro does not project (a permission
//! request, an unknown update, a content block that is not text) is
//! [`AcpUpdate::Other`], never an error.

use fabro_types::AcpActivityKind;
use serde_json::Value;

/// The `kind` of the progress payload Petri records ACP exchanges under. A
/// test holds it to the constant the Attractor steps export.
pub const ENVELOPE_KIND: &str = "acp";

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
    /// An exchange Fabro does not project: a permission request, another
    /// ACP method, an unknown update or an unsupported content block. Its
    /// record stays in the run's event stream.
    Other,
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
    let update = if event.get("method").and_then(Value::as_str) == Some("session/update") {
        event.get("update").map_or(AcpUpdate::Other, decode_update)
    } else {
        AcpUpdate::Other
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
        _ => AcpUpdate::Other,
    }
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

#[cfg(test)]
mod tests {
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
        assert_eq!(decode(&json!({ "kind": "pebble", "event": { "seq": 1 } })), None);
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

    #[test]
    fn an_envelope_without_a_sequence_is_not_decoded() {
        assert_eq!(
            decode(&envelope(&json!({ "session_id": "s", "method": "session/update" }))),
            None
        );
        assert_eq!(decode(&json!({ "kind": "acp" })), None);
    }
}
