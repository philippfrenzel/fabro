import { describe, expect, test } from "bun:test";
import type { AcpActivity, AcpToolCall } from "@qltysh/fabro-api-client";

import { acpToolUsage } from "./acp-tool-usage";

const AT = "2026-12-14T08:00:00Z";
let seq = 0;

function call(fields: Partial<AcpToolCall>): AcpActivity {
  seq += 1;
  return {
    kind: "tool_call",
    session_id: "s",
    seq,
    at: AT,
    tool_call: { tool_call_id: `t${seq}`, status: "completed", updated_at: AT, ...fields },
  };
}

describe("acpToolUsage", () => {
  test("no ACP projection gives null, an empty one empty lists", () => {
    expect(acpToolUsage(undefined)).toBeNull();
    expect(acpToolUsage({ activity: [] })).toEqual({
      totalCalls: 0,
      tools: [],
      mcpServers: [],
      mcpCalls: 0,
      skills: [],
    });
  });

  test("Claude Code calls count by tool name, MCP tools by server, the Skill tool as a skill", () => {
    const usage = acpToolUsage({
      activity: [
        { kind: "message", session_id: "s", seq: 0, at: AT, text: "Looking." },
        call({ tool_name: "Bash", tool_kind: "execute" }),
        call({ tool_name: "Bash", tool_kind: "execute", status: "failed" }),
        call({ tool_name: "Read", tool_kind: "read" }),
        call({ tool_name: "Skill", tool_kind: "other", raw_input: { skill: "superpowers:writing-plans" } }),
        call({ tool_name: "mcp__plugin_playwright_playwright__browser_navigate", tool_kind: "other" }),
        call({ tool_name: "mcp__plugin_playwright_playwright__browser_close", tool_kind: "other" }),
        call({ tool_name: "mcp__plugin_playwright_playwright__browser_navigate", tool_kind: "other" }),
      ],
    });

    expect(usage).toEqual({
      totalCalls: 7,
      tools: [
        { name: "Bash", calls: 2, failed: 1 },
        { name: "Read", calls: 1, failed: 0 },
        { name: "Skill", calls: 1, failed: 0 },
      ],
      mcpServers: [
        {
          server: "plugin_playwright_playwright",
          calls: 3,
          failed: 0,
          tools: [
            { name: "browser_navigate", calls: 2, failed: 0 },
            { name: "browser_close", calls: 1, failed: 0 },
          ],
        },
      ],
      mcpCalls: 3,
      skills: [{ name: "superpowers:writing-plans", source: "tool", calls: 1 }],
    });
  });

  test("Codex and Antigravity calls count by kind, MCP calls by their server input, SKILL.md reads as skills", () => {
    const usage = acpToolUsage({
      activity: [
        call({ tool_kind: "execute", raw_input: { command: "cat ~/.superpowers-skills/skills/writing-plans/SKILL.md" } }),
        call({ tool_kind: "execute", raw_input: { command: "git status" } }),
        call({ tool_kind: "read", raw_input: { Path: "/home/u/.superpowers-skills/skills/requesting-code-review/SKILL.md" } }),
        call({ tool_kind: "execute", raw_input: { command: "sed -n 1,40p skills/writing-plans/SKILL.md" } }),
        call({ tool_kind: "execute", raw_input: { server: "serena", tool: "initial_instructions", arguments: {} } }),
        call({ tool_kind: "execute", raw_input: { server: "codex_apps", tool: "github.fetch_issue", arguments: {} } }),
        call({ tool_kind: "execute", raw_input: { server: "serena", tool: "serena_repl", arguments: {} } }),
      ],
    });

    expect(usage?.totalCalls).toBe(7);
    expect(usage?.tools).toEqual([
      { name: "execute", calls: 3, failed: 0 },
      { name: "read", calls: 1, failed: 0 },
    ]);
    expect(usage?.mcpCalls).toBe(3);
    expect(usage?.mcpServers.map((s) => [s.server, s.calls])).toEqual([
      ["serena", 2],
      ["codex_apps", 1],
    ]);
    expect(usage?.skills).toEqual([
      { name: "writing-plans", source: "read", calls: 2 },
      { name: "requesting-code-review", source: "read", calls: 1 },
    ]);
  });
});
