// What an ACP agent stage (Claude Code, Codex, Antigravity) shows in the
// stage Chat and Thread: the projection's recorded activity
// (`StageProjection.acp`) as the turns those views already render. The text
// is the agent's own and is untrusted; it is only ever rendered as text.

import type { AcpActivity, StageAcpProjection } from "@qltysh/fabro-api-client";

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

export type AcpTurn = AcpThoughtTurn | AcpAssistantTurn;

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
