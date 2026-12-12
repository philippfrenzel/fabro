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

/** The stage's ACP activity as turns, in the order it was recorded. */
export function acpStageTurns(
  acp: StageAcpProjection | null | undefined,
): AcpTurn[] {
  const turns: AcpTurn[] = [];
  for (const entry of acp?.activity ?? []) {
    const turn = turnOf(entry);
    if (turn) turns.push(turn);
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
