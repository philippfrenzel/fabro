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

function call(
  session: string,
  seq: number,
  id: string,
  fields: Partial<NonNullable<StageAcpProjection["activity"][number]["tool_call"]>>,
): StageAcpProjection["activity"][number] {
  return {
    kind: "tool_call",
    session_id: session,
    seq,
    at: AT,
    tool_call: { tool_call_id: id, status: "completed", updated_at: AT, ...fields },
  };
}

describe("acpStageTurns subagents", () => {
  test("a subagent call carries its type, description and the calls it made", () => {
    const turns = acpStageTurns(
      acp([
        call("s", 1, "a1", {
          title: "Verify licence",
          tool_name: "Agent",
          status: "running",
          raw_input: { description: "Verify licence", subagent_type: "web-fetch", prompt: "…" },
        }),
        call("s", 2, "a2", { title: "Check schema", tool_name: "Agent", raw_input: { description: "Check schema" } }),
        call("s", 3, "c1", { title: "Fetch", tool_name: "WebFetch", parent_tool_call_id: "a1" }),
        call("s", 4, "c2", { title: "Read a.rs", tool_name: "Read", parent_tool_call_id: "a2" }),
        call("s", 5, "c3", { title: "Fetch again", tool_name: "WebFetch", parent_tool_call_id: "a1" }),
        call("s", 6, "m1", { title: "Run tests", tool_name: "Bash" }),
      ]),
    );

    expect(turns.map((turn) => turn.kind === "tool" && turn.toolName)).toEqual([
      "Verify licence",
      "Check schema",
      "Run tests",
    ]);
    const [first, second, main] = turns;
    if (first.kind !== "tool" || second.kind !== "tool" || main.kind !== "tool") {
      throw new Error("expected tool turns");
    }
    expect(first.status).toBe("running");
    expect(first.subagent?.agentType).toBe("web-fetch");
    expect(first.subagent?.description).toBe("Verify licence");
    expect(first.subagent?.calls.map((c) => c.toolName)).toEqual(["Fetch", "Fetch again"]);
    expect(second.subagent?.agentType).toBeNull();
    expect(second.subagent?.calls.map((c) => c.toolName)).toEqual(["Read a.rs"]);
    expect(main.subagent).toBeUndefined();
  });

  test("a call whose subagent is unknown, or in another session, stays a turn", () => {
    const turns = acpStageTurns(
      acp([
        call("s", 1, "a1", { title: "Sub", tool_name: "Task" }),
        call("other", 1, "c1", { title: "Elsewhere", parent_tool_call_id: "a1" }),
        call("s", 2, "c2", { title: "Orphan", parent_tool_call_id: "missing" }),
      ]),
    );

    expect(turns.map((turn) => turn.kind === "tool" && turn.toolName)).toEqual([
      "Sub",
      "Elsewhere",
      "Orphan",
    ]);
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
