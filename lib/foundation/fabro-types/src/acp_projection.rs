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
    /// The agent's current plan in reported order: the latest valid plan,
    /// which replaced the one before it whole. Empty when the agent has
    /// reported none or has cleared it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plan:     Vec<AcpPlanEntry>,
    /// The prompt turns the attempt took, known once it has finished. Zero
    /// is a reported value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns:    Option<u64>,
    /// The context window the agent last reported for the attempt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context:  Option<AcpContextWindow>,
}

/// The context window an ACP agent reported: the tokens in its context and
/// the window's size. The agent reports the pair and nothing behind it (no
/// model, count method or breakdown). Either may be zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AcpContextWindow {
    pub used: u64,
    pub size: u64,
}

impl AcpContextWindow {
    /// The share of the window in use, in percent. `None` for a window of
    /// no size, which has no meaningful share.
    #[must_use]
    pub fn usage_percent(self) -> Option<f64> {
        #[expect(
            clippy::cast_precision_loss,
            reason = "token counts are far below f64's exact integer range"
        )]
        (self.size > 0).then(|| self.used as f64 / self.size as f64 * 100.0)
    }
}

/// Where a plan entry stands.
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
pub enum AcpPlanEntryStatus {
    Pending,
    InProgress,
    Completed,
}

/// How important the agent considers a plan entry.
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
pub enum AcpPlanEntryPriority {
    High,
    Medium,
    Low,
}

/// One entry of the agent's plan. `status` and `priority` are `None` when
/// the agent supplied none or a value Fabro does not know.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AcpPlanEntry {
    /// What the entry is about, as the agent worded it.
    pub content:  String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status:   Option<AcpPlanEntryStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<AcpPlanEntryPriority>,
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
    /// One tool call across its lifecycle.
    ToolCall,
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
    /// The call, for a `tool_call` entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call:  Option<AcpToolCall>,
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
            tool_call: None,
        }
    }

    /// A tool call at the position of its first update.
    #[must_use]
    pub fn tool_call(
        session_id: impl Into<String>,
        seq: u64,
        at: DateTime<Utc>,
        tool_call: AcpToolCall,
    ) -> Self {
        Self {
            kind: AcpActivityKind::ToolCall,
            session_id: session_id.into(),
            seq,
            at,
            text: None,
            tool_call: Some(tool_call),
        }
    }
}

/// Where a tool call stands. `Completed` and `Failed` are terminal.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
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
pub enum AcpToolStatus {
    /// Reported, not yet running; also a call that has reported no status.
    #[default]
    Pending,
    /// The agent reported the call in progress.
    Running,
    /// The call finished and the agent reported success.
    Completed,
    /// The call finished and the agent reported an error.
    Failed,
}

impl AcpToolStatus {
    /// Whether the call has finished, either way.
    #[must_use]
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed)
    }
}

/// One tool call of an ACP session, folded from its sparse updates.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AcpToolCall {
    /// The call's id, unique within its ACP session.
    pub tool_call_id:        String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title:               Option<String>,
    /// The agent's category for the tool (`read`, `edit`, `execute`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_kind:           Option<String>,
    /// The agent's own name for the tool (`Bash`, `Agent`, ...), from the
    /// update's `_meta.claudeCode.toolName`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name:           Option<String>,
    /// The subagent call (same session) that made this call, from the
    /// update's `_meta.claudeCode.parentToolUseId`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_tool_call_id: Option<String>,
    pub status:              AcpToolStatus,
    /// The reported input, bounded to the projection's per-field limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_input:           Option<serde_json::Value>,
    /// The reported output, bounded like `raw_input`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_output:          Option<serde_json::Value>,
    /// The text and diff content of the latest update that carried content.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content:             Vec<AcpToolContent>,
    /// Whether a detail was cut to the per-field limit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated:           bool,
    /// When the call's latest update was recorded.
    pub updated_at:          DateTime<Utc>,
}

impl AcpToolCall {
    /// A call that has reported nothing but its id.
    #[must_use]
    pub fn new(tool_call_id: impl Into<String>, at: DateTime<Utc>) -> Self {
        Self {
            tool_call_id:        tool_call_id.into(),
            title:               None,
            tool_kind:           None,
            tool_name:           None,
            parent_tool_call_id: None,
            status:              AcpToolStatus::default(),
            raw_input:           None,
            raw_output:          None,
            content:             Vec::new(),
            truncated:           false,
            updated_at:          at,
        }
    }
}

/// What a tool content item is.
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
pub enum AcpToolContentKind {
    Text,
    Diff,
}

/// One piece of content a tool call produced: text, or one file's diff.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AcpToolContent {
    pub kind:     AcpToolContentKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text:     Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path:     Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_text: Option<String>,
}

impl AcpToolContent {
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            kind:     AcpToolContentKind::Text,
            text:     Some(text.into()),
            path:     None,
            old_text: None,
            new_text: None,
        }
    }

    #[must_use]
    pub fn diff(path: impl Into<String>, old_text: Option<String>, new_text: String) -> Self {
        Self {
            kind: AcpToolContentKind::Diff,
            text: None,
            path: Some(path.into()),
            old_text,
            new_text: Some(new_text),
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
