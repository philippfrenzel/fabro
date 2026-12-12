//! What an ACP agent (Claude Code, Codex, Antigravity) reported during a
//! stage attempt, as the run projection and the API carry it
//! (`StageProjection.acp`). The fold that fills it reads Petri's recorded,
//! masked `kind = "acp"` progress envelopes and lives in `fabro-petri`;
//! these are the wire types. Everything in them is reported by the agent
//! and is untrusted display data.

use chrono::{DateTime, Utc};
use strum::{Display, EnumString, IntoStaticStr};

/// The fold of one stage attempt's ACP `session/update` notifications.
/// Absent fields were not reported; an old stored projection without the
/// whole value still deserializes.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StageAcpProjection {
    /// The attempt's activity in the order it was first recorded.
    #[serde(default)]
    pub activity: Vec<AcpActivity>,
}

/// What an activity entry is.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    Display,
    EnumString,
    IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum AcpActivityKind {
    /// Assistant text.
    Message,
    /// The agent's reasoning text.
    Thought,
}

/// One entry of an ACP stage's activity. A `message` or `thought` entry is
/// a display group: the consecutive text chunks one session sent as the
/// same speaker. The agent reports no message boundary, so a group is not a
/// turn.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AcpActivity {
    pub kind:       AcpActivityKind,
    /// The ACP session that reported the entry.
    pub session_id: String,
    /// The recorded sequence of the entry's first update within its
    /// session's connection.
    pub seq:        u64,
    /// When the entry's first update was recorded.
    pub at:         DateTime<Utc>,
    /// The group's text, for `message` and `thought` entries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text:       Option<String>,
}

impl AcpActivity {
    /// A text group opened by its first chunk.
    #[must_use]
    pub fn text(
        kind: AcpActivityKind,
        session_id: impl Into<String>,
        seq: u64,
        at: DateTime<Utc>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            session_id: session_id.into(),
            seq,
            at,
            text: Some(text.into()),
        }
    }
}

impl StageAcpProjection {
    /// The assistant text the attempt reported, every `message` group in
    /// order; `None` when the agent reported none.
    #[must_use]
    pub fn message_text(&self) -> Option<String> {
        let mut text = String::new();
        for entry in &self.activity {
            if entry.kind == AcpActivityKind::Message
                && let Some(chunk) = entry.text.as_deref()
            {
                text.push_str(chunk);
            }
        }
        (!text.is_empty()).then_some(text)
    }
}
