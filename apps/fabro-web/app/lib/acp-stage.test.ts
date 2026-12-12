import { describe, expect, test } from "bun:test";
import type { StageAcpProjection } from "@qltysh/fabro-api-client";

import { acpStageTurns, hasAcpAssistantText } from "./acp-stage";

const AT = "2026-12-12T10:00:00Z";

function acp(activity: StageAcpProjection["activity"]): StageAcpProjection {
  return { activity };
}

describe("acpStageTurns", () => {
  test("messages and thoughts become turns in recorded order, whitespace intact", () => {
    const turns = acpStageTurns(
      acp([
        { kind: "thought", session_id: "s", seq: 1, at: AT, text: "Read first." },
        { kind: "message", session_id: "s", seq: 3, at: "2026-12-12T10:00:02Z", text: "Done:\n  two  spaces " },
      ]),
    );

    expect(turns).toEqual([
      { kind: "thought", ts: AT, content: "Read first." },
      {
        kind: "assistant",
        ts: "2026-12-12T10:00:02Z",
        content: "Done:\n  two  spaces ",
        inputTokens: 0,
        outputTokens: 0,
        toolCallCount: null,
        reasoning: null,
      },
    ]);
  });

  test("an entry of a kind this client does not know is skipped", () => {
    const turns = acpStageTurns(
      acp([
        { kind: "hologram" as never, session_id: "s", seq: 1, at: AT },
        { kind: "message", session_id: "s", seq: 2, at: AT, text: "hi" },
      ]),
    );

    expect(turns.map((turn) => turn.kind)).toEqual(["assistant"]);
  });

  test("a stage without an ACP projection has no ACP turns", () => {
    expect(acpStageTurns(undefined)).toEqual([]);
    expect(acpStageTurns(null)).toEqual([]);
    expect(acpStageTurns(acp([]))).toEqual([]);
  });
});

describe("hasAcpAssistantText", () => {
  test("is true once a message group carries visible text", () => {
    expect(
      hasAcpAssistantText(acp([{ kind: "message", session_id: "s", seq: 1, at: AT, text: "hi" }])),
    ).toBe(true);
  });

  test("thoughts and blank messages are not an answer", () => {
    expect(
      hasAcpAssistantText(
        acp([
          { kind: "thought", session_id: "s", seq: 1, at: AT, text: "hm" },
          { kind: "message", session_id: "s", seq: 2, at: AT, text: " \n" },
        ]),
      ),
    ).toBe(false);
    expect(hasAcpAssistantText(undefined)).toBe(false);
  });
});
