// The sidebar rows for what an ACP agent stage used: its tools, the MCP
// servers it called and the skills it loaded, as `acpToolUsage` folds them
// from the stage's tool calls.

import { CommandLineIcon, DocumentTextIcon } from "@heroicons/react/24/outline";

import type { AcpMcpServerUse, AcpSkillUse, AcpToolUse } from "../lib/acp-tool-usage";

const NAME = "min-w-0 flex-1 truncate text-xs text-fg-2";
const COUNT = "font-mono text-[10px] tabular-nums text-fg-muted";

/** The tools an ACP agent called, most used first. */
export function AcpToolsRows({ tools }: { tools: AcpToolUse[] }) {
  if (tools.length === 0) return <p className="text-xs text-fg-muted">No tool calls yet.</p>;
  return (
    <ul className="space-y-1">
      {tools.map((tool) => (
        <li key={tool.name} className="flex items-center gap-1.5" title={callsTitle(tool)}>
          <span className={NAME}>{tool.name}</span>
          <UseCount use={tool} />
        </li>
      ))}
    </ul>
  );
}

/** The MCP servers an ACP agent called, each with the tools it called on it. */
export function AcpMcpRows({ servers }: { servers: AcpMcpServerUse[] }) {
  if (servers.length === 0) return <p className="text-xs text-fg-muted">No MCP calls.</p>;
  return (
    <ul className="space-y-1.5">
      {servers.map((server) => (
        <li key={server.server}>
          <div className="flex items-center gap-1.5" title={callsTitle(server)}>
            <span className={NAME}>{server.server}</span>
            <UseCount use={server} />
          </div>
          <ul className="mt-0.5 space-y-0.5 pl-3">
            {server.tools.map((tool) => (
              <li key={tool.name} className="flex items-center gap-1.5" title={callsTitle(tool)}>
                <span className="min-w-0 flex-1 truncate text-[11px] text-fg-3">{tool.name}</span>
                <UseCount use={tool} />
              </li>
            ))}
          </ul>
        </li>
      ))}
    </ul>
  );
}

/** The skills an ACP agent loaded, in the order it first loaded them. */
export function AcpSkillsRows({ skills }: { skills: AcpSkillUse[] }) {
  if (skills.length === 0) return <p className="text-xs text-fg-muted">No skills loaded.</p>;
  return (
    <ul className="space-y-1">
      {skills.map((skill) => {
        const Icon = skill.source === "tool" ? CommandLineIcon : DocumentTextIcon;
        const how = skill.source === "tool" ? "Loaded with the skill tool" : "Read from its SKILL.md";
        return (
          <li key={skill.name} className="flex items-center gap-1.5" title={how}>
            <Icon className="size-3.5 shrink-0 text-fg-muted" />
            <span className={NAME}>{skill.name}</span>
            {skill.calls > 1 && <span className={COUNT}>×{skill.calls}</span>}
          </li>
        );
      })}
    </ul>
  );
}

function UseCount({ use }: { use: { calls: number; failed: number } }) {
  return (
    <span className={COUNT}>
      {use.calls}
      {use.failed > 0 && <span className="text-coral"> · {use.failed} failed</span>}
    </span>
  );
}

function callsTitle(use: { calls: number; failed: number }): string {
  const calls = `${use.calls} ${use.calls === 1 ? "call" : "calls"}`;
  return use.failed > 0 ? `${calls}, ${use.failed} failed` : calls;
}
