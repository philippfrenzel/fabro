// What an ACP agent stage (Claude Code, Codex, Antigravity) used, read off
// the tool calls in its recorded activity (`StageProjection.acp`): the
// tools it called, the MCP servers those calls went to and the skills it
// loaded. An ACP agent reports no tool catalog, MCP server list or skill
// list, so only what was used is known. Every name is the agent's own and
// is untrusted display data.

import type { AcpToolCall, StageAcpProjection } from "@qltysh/fabro-api-client";

/** One tool the agent called, with how often and how often it failed. */
export interface AcpToolUse {
  name: string;
  calls: number;
  failed: number;
}

/** One MCP server the agent called, with the tools it called on it. */
export interface AcpMcpServerUse {
  server: string;
  calls: number;
  failed: number;
  tools: AcpToolUse[];
}

/**
 * How the agent loaded a skill: through its skill tool (Claude Code's
 * `Skill`), or by reading the skill's `SKILL.md` itself, which is how a
 * skill reaches Codex or Antigravity.
 */
export type AcpSkillSource = "tool" | "read";

/** One skill the agent loaded. */
export interface AcpSkillUse {
  name: string;
  source: AcpSkillSource;
  calls: number;
}

/** What the stage's tool calls add up to. */
export interface AcpToolUsage {
  /** Every tool call, MCP calls included. */
  totalCalls: number;
  /** The calls that were not MCP calls, by tool, most used first. */
  tools: AcpToolUse[];
  /** The MCP calls, by server, most used first. */
  mcpServers: AcpMcpServerUse[];
  mcpCalls: number;
  /** The skills the agent loaded, in the order it first loaded them. */
  skills: AcpSkillUse[];
}

/** Claude Code's name for the tool that loads a skill. */
const SKILL_TOOL_NAME = "Skill";

/** Claude Code names an MCP tool `mcp__<server>__<tool>`. */
const CLAUDE_MCP_TOOL = /^mcp__(.+?)__(.+)$/;

/** A skill's file: the skill is the directory that holds `SKILL.md`. */
const SKILL_FILE = /([A-Za-z0-9][\w.:-]*)\/SKILL\.md\b/;

/** The input keys a read or a shell command names a file under. */
const PATH_INPUT_KEYS = ["file_path", "path", "Path", "AbsolutePath", "command", "CommandLine", "cmd"];

/**
 * Fold an ACP stage's tool calls into what it used, or null when the stage
 * has no ACP projection. A stage with no calls yet gives empty lists.
 */
export function acpToolUsage(acp: StageAcpProjection | null | undefined): AcpToolUsage | null {
  if (!acp) return null;
  const tools = new Map<string, AcpToolUse>();
  const servers = new Map<string, AcpMcpServerUse>();
  const skills = new Map<string, AcpSkillUse>();
  let totalCalls = 0;
  let mcpCalls = 0;

  for (const entry of acp.activity) {
    const call = entry.tool_call;
    if (entry.kind !== "tool_call" || !call) continue;
    totalCalls += 1;
    const failed = call.status === "failed";

    const mcp = mcpTarget(call);
    if (mcp) {
      mcpCalls += 1;
      const server = servers.get(mcp.server) ?? { server: mcp.server, calls: 0, failed: 0, tools: [] };
      server.calls += 1;
      if (failed) server.failed += 1;
      countUse(server.tools, mcp.tool, failed);
      servers.set(mcp.server, server);
    } else {
      const name = toolLabel(call);
      const use = tools.get(name) ?? { name, calls: 0, failed: 0 };
      use.calls += 1;
      if (failed) use.failed += 1;
      tools.set(name, use);
    }

    const skill = skillLoad(call);
    if (skill) {
      const use = skills.get(skill.name) ?? { ...skill, calls: 0 };
      use.calls += 1;
      skills.set(skill.name, use);
    }
  }

  const byUse = <T extends { calls: number }>(a: T, b: T) => b.calls - a.calls;
  const serverList = [...servers.values()].sort(byUse);
  for (const server of serverList) server.tools.sort(byUse);
  return {
    totalCalls,
    tools: [...tools.values()].sort(byUse),
    mcpServers: serverList,
    mcpCalls,
    skills: [...skills.values()],
  };
}

function countUse(list: AcpToolUse[], name: string, failed: boolean) {
  let use = list.find((item) => item.name === name);
  if (!use) {
    use = { name, calls: 0, failed: 0 };
    list.push(use);
  }
  use.calls += 1;
  if (failed) use.failed += 1;
}

/**
 * The MCP server and tool a call went to. Claude Code names the tool
 * `mcp__<server>__<tool>`; Codex reports `{server, tool, arguments}` as the
 * input of an MCP call.
 */
function mcpTarget(call: AcpToolCall): { server: string; tool: string } | null {
  const match = call.tool_name ? CLAUDE_MCP_TOOL.exec(call.tool_name) : null;
  if (match) return { server: match[1], tool: match[2] };
  const server = inputString(call.raw_input, "server");
  const tool = inputString(call.raw_input, "tool");
  return server && tool ? { server, tool } : null;
}

/**
 * A call's tool: the agent's own name for it where it gives one (Claude
 * Code), else the category it reported (Codex and Antigravity report no
 * name).
 */
function toolLabel(call: AcpToolCall): string {
  return call.tool_name ?? call.tool_kind ?? "other";
}

/** The skill a call loaded, if it loaded one. */
function skillLoad(call: AcpToolCall): { name: string; source: AcpSkillSource } | null {
  if (call.tool_name === SKILL_TOOL_NAME) {
    const name = inputString(call.raw_input, "skill") ?? inputString(call.raw_input, "command");
    return name ? { name: name.replace(/^\//, ""), source: "tool" } : null;
  }
  for (const key of PATH_INPUT_KEYS) {
    const value = inputString(call.raw_input, key);
    const match = value ? SKILL_FILE.exec(value) : null;
    if (match) return { name: match[1], source: "read" };
  }
  return null;
}

function inputString(input: unknown, key: string): string | null {
  if (input == null || typeof input !== "object" || Array.isArray(input)) return null;
  const value = (input as Record<string, unknown>)[key];
  return typeof value === "string" && value.trim() !== "" ? value.trim() : null;
}
