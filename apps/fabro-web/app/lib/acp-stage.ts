// What an ACP agent stage (Claude Code, Codex, Antigravity) shows in the
// stage Chat and Thread: the projection's recorded activity
// (`StageProjection.acp`) as the turns those views already render. Every
// text and tool detail is the agent's own and is untrusted; it is only ever
// rendered as text.

import type {
  AcpActivity,
  AcpToolCall,
  AcpToolContent,
  AcpToolStatus,
  StageAcpProjection,
} from "@qltysh/fabro-api-client";

/** A thought group. Its text stays out of the page until the user asks. */
export interface AcpThoughtTurn {
  kind: "thought";
  ts: string;
  content: string;
}

/** A message group, in the shape of the views' assistant turn. */
export interface AcpAssistantTurn {
  kind: "assistant";
  ts: string;
  content: string;
  inputTokens: number;
  outputTokens: number;
  toolCallCount: number | null;
  reasoning: null;
}

/**
 * One tool call with its latest reported state, in the shape of the views'
 * tool turn. `status` marks the turn as an ACP call: its name is the title
 * the agent gave it and is shown as written.
 */
export interface AcpToolTurn {
  kind: "tool";
  ts: string;
  toolName: string;
  input: string;
  result: string;
  isError: boolean;
  durationMs: number;
  status: AcpToolStatus;
  /** Whether the projection cut a detail; the event stream has the rest. */
  truncated: boolean;
  /**
   * Set on a call that ran a subagent (Claude Code's `Agent` tool). The
   * subagent's own tool calls are here rather than in the stage's turns.
   */
  subagent?: AcpSubagent;
}

/** A subagent the agent launched, with the tool calls it made. */
export interface AcpSubagent {
  /** The subagent type the agent asked for, e.g. `general-purpose`. */
  agentType: string | null;
  /** The short task description the agent gave the subagent. */
  description: string | null;
  /** The subagent's tool calls, in recorded order. */
  calls: AcpToolTurn[];
}

/** Claude Code's names for the tool that runs a subagent. */
const SUBAGENT_TOOL_NAMES = new Set(["Agent", "Task"]);

function isSubagentCall(call: AcpToolCall): boolean {
  return call.tool_name != null && SUBAGENT_TOOL_NAMES.has(call.tool_name);
}

function inputString(input: unknown, key: string): string | null {
  if (input == null || typeof input !== "object" || Array.isArray(input)) {
    return null;
  }
  const value = (input as Record<string, unknown>)[key];
  return typeof value === "string" && value.trim() !== "" ? value : null;
}

export type AcpTurn = AcpThoughtTurn | AcpAssistantTurn | AcpToolTurn;

export const ACP_TOOL_STATUS_LABEL: Record<AcpToolStatus, string> = {
  pending: "Pending",
  running: "Running",
  completed: "Completed",
  failed: "Failed",
};

/** A reported detail as the text the views show: a string as it is. */
function detailText(value: unknown): string {
  if (value == null) return "";
  return typeof value === "string" ? value : JSON.stringify(value);
}

function contentText(item: AcpToolContent): string | null {
  switch (item.kind) {
    case "text":
      return item.text ?? "";
    case "diff":
      return [
        item.path ?? "",
        "--- before",
        item.old_text ?? "",
        "+++ after",
        item.new_text ?? "",
      ].join("\n");
    default:
      return null;
  }
}

/** The call's output: what it reported raw, else its text and diff content. */
function toolResult(call: AcpToolCall): string {
  if (call.raw_output != null) return detailText(call.raw_output);
  return (call.content ?? [])
    .map(contentText)
    .filter((text): text is string => text !== null)
    .join("\n\n");
}

function toolTurn(entry: AcpActivity, call: AcpToolCall): AcpToolTurn {
  const finished = call.status === "completed" || call.status === "failed";
  const elapsed = Date.parse(call.updated_at) - Date.parse(entry.at);
  return {
    kind: "tool",
    ts: entry.at,
    toolName: call.title || call.tool_kind || "tool",
    input: detailText(call.raw_input),
    result: toolResult(call),
    isError: call.status === "failed",
    // A call in flight has no duration yet; its last update is not its end.
    durationMs: finished && elapsed > 0 ? elapsed : 0,
    status: call.status,
    truncated: call.truncated === true,
  };
}

function turnOf(entry: AcpActivity): AcpTurn | null {
  switch (entry.kind) {
    case "thought":
      return { kind: "thought", ts: entry.at, content: entry.text ?? "" };
    case "message":
      // ACP reports tokens per session, never per message, so a message
      // turn carries none.
      return {
        kind: "assistant",
        ts: entry.at,
        content: entry.text ?? "",
        inputTokens: 0,
        outputTokens: 0,
        toolCallCount: null,
        reasoning: null,
      };
    case "tool_call":
      return entry.tool_call ? toolTurn(entry, entry.tool_call) : null;
    default:
      // A kind a newer server added: its record is still in the event
      // stream, and this client has no row for it.
      return null;
  }
}

/**
 * The stage's ACP activity as turns, in the order it was recorded. A call a
 * subagent made sits in its subagent's turn, not among the stage's turns;
 * one whose subagent call is not in the activity stays a turn of its own.
 */
export function acpStageTurns(
  acp: StageAcpProjection | null | undefined,
): AcpTurn[] {
  const turns: AcpTurn[] = [];
  // Subagent turns by session and call id: an id is unique per session.
  const subagents = new Map<string, AcpSubagent>();
  const key = (session: string, call: string) => `${session}\u0000${call}`;
  for (const entry of acp?.activity ?? []) {
    const turn = turnOf(entry);
    if (!turn) continue;
    const call = entry.tool_call;
    if (turn.kind === "tool" && call) {
      // A subagent may launch one of its own, which nests the same way.
      if (isSubagentCall(call)) {
        const subagent: AcpSubagent = {
          agentType: inputString(call.raw_input, "subagent_type"),
          description: inputString(call.raw_input, "description"),
          calls: [],
        };
        turn.subagent = subagent;
        subagents.set(key(entry.session_id, call.tool_call_id), subagent);
      }
      const parent = call.parent_tool_call_id
        ? subagents.get(key(entry.session_id, call.parent_tool_call_id))
        : undefined;
      if (parent) {
        parent.calls.push(turn);
        continue;
      }
    }
    turns.push(turn);
  }
  return turns;
}

/**
 * Whether the agent's own chunks already carry an answer, so the stage's
 * outcome response would only repeat it.
 */
export function hasAcpAssistantText(
  acp: StageAcpProjection | null | undefined,
): boolean {
  return (acp?.activity ?? []).some(
    (entry) => entry.kind === "message" && (entry.text ?? "").trim() !== "",
  );
}
