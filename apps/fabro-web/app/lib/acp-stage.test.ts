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

  test("a tool call is one turn with its latest status and supplied details", () => {
    const turns = acpStageTurns(
      acp([
        {
          kind: "tool_call",
          session_id: "s",
          seq: 2,
          at: AT,
          tool_call: {
            tool_call_id: "t1",
            title: "Run tests",
            tool_kind: "execute",
            status: "failed",
            raw_input: { command: "cargo test" },
            raw_output: "exit 1",
            updated_at: "2026-12-12T10:00:04Z",
          },
        },
      ]),
    );

    expect(turns).toEqual([
      {
        kind: "tool",
        ts: AT,
        toolName: "Run tests",
        input: '{"command":"cargo test"}',
        result: "exit 1",
        isError: true,
        durationMs: 4000,
        status: "failed",
        truncated: false,
      },
    ]);
  });

  test("a call still in flight has no duration and falls back to its kind for a name", () => {
    const [turn] = acpStageTurns(
      acp([
        {
          kind: "tool_call",
          session_id: "s",
          seq: 2,
          at: AT,
          tool_call: { tool_call_id: "t1", tool_kind: "read", status: "running", updated_at: "2026-12-12T10:00:09Z" },
        },
      ]),
    );

    expect(turn).toMatchObject({
      kind: "tool",
      toolName: "read",
      input: "",
      result: "",
      isError: false,
      durationMs: 0,
      status: "running",
    });
  });

  test("text and diff content stand in for a missing raw output", () => {
    const [turn] = acpStageTurns(
      acp([
        {
          kind: "tool_call",
          session_id: "s",
          seq: 2,
          at: AT,
          tool_call: {
            tool_call_id: "t1",
            status: "completed",
            content: [
              { kind: "text", text: "wrote 1 file" },
              { kind: "diff", path: "src/a.rs", old_text: "old", new_text: "new" },
              { kind: "sculpture" as never },
            ],
            truncated: true,
            updated_at: AT,
          },
        },
      ]),
    );

    expect(turn).toMatchObject({
      toolName: "tool",
      result: "wrote 1 file\n\nsrc/a.rs\n--- before\nold\n+++ after\nnew",
      truncated: true,
    });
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
