/**
 * The "Subscription CLI agents (ACP)" panel on Settings → Models.
 *
 * Lists the CLI agents Fabro can run through the ACP backend (Claude Code,
 * Codex, Antigravity, Gemini CLI), whether the Fabro server finds each one on
 * its `PATH`, and the `acp.command` a workflow node needs. These agents sign in
 * with the user's own subscription, so unlike the Providers panel there are no
 * API-key controls here: a missing agent gets install and sign-in hints.
 *
 * The panel owns its own request, so a failure here never affects the provider
 * and model controls beside it.
 */
import type { ReactNode } from "react";
import type { AcpAgentStatus } from "@qltysh/fabro-api-client";
import { useDemoMode } from "../lib/demo-mode";
import { useAcpAgents } from "../lib/queries";
import { Dot, Panel, Row } from "./settings-panel";
import { SECONDARY_BUTTON_CLASS } from "./ui";

const PANEL_TITLE = "Subscription CLI agents (ACP)";

const CODE_CLASS =
  "rounded-sm bg-overlay-strong px-1.5 py-0.5 font-mono text-[11px] text-fg-2 break-words select-all";

/**
 * Fetch and render the panel. Demo mode shows an explanation instead of
 * fetching, because the demo must not report on the host that serves it.
 */
export function AcpAgentsPanel() {
  const demoMode = useDemoMode();
  const query = useAcpAgents({ enabled: !demoMode });

  return (
    <Panel title={PANEL_TITLE}>
      <AcpAgentsPanelBody
        demoMode={demoMode}
        agents={query.data?.data}
        failed={Boolean(query.error)}
        onRetry={() => void query.mutate()}
      />
    </Panel>
  );
}

/**
 * Pick the one state the panel is in. Stale data wins over a later refetch
 * error; a failure with no data is reported as such and never as "missing".
 */
function AcpAgentsPanelBody({
  demoMode,
  agents,
  failed,
  onRetry,
}: {
  demoMode: boolean;
  agents:   AcpAgentStatus[] | undefined;
  failed:   boolean;
  onRetry:  () => void;
}) {
  if (demoMode) {
    return (
      <PanelMessage>
        Host installation status is unavailable in demo mode.
      </PanelMessage>
    );
  }

  if (agents) {
    return (
      <>
        <ul role="list" className="divide-y divide-line">
          {agents.map((agent) => (
            <AcpAgentRow key={agent.acp_command} agent={agent} />
          ))}
        </ul>
        <PanelMessage>
          These agents sign in with your own subscription, so they need no API
          key. Status only shows whether the Fabro server finds the command on
          its PATH; it does not check the agent's version or sign-in.
        </PanelMessage>
      </>
    );
  }

  if (failed) {
    return (
      <div
        role="alert"
        className="flex flex-wrap items-center justify-between gap-3 px-4 py-4"
      >
        <p className="text-sm text-fg-3">
          Couldn't load subscription CLI agent status.
        </p>
        <button type="button" onClick={onRetry} className={SECONDARY_BUTTON_CLASS}>
          Try again
        </button>
      </div>
    );
  }

  return (
    <div role="status" className="px-4 py-4 text-sm text-fg-muted">
      Checking the server PATH…
    </div>
  );
}

function PanelMessage({ children }: { children: ReactNode }) {
  return (
    <p className="max-w-[80ch] px-4 py-3 text-xs/5 text-fg-3 text-pretty">
      {children}
    </p>
  );
}

function AcpAgentRow({ agent }: { agent: AcpAgentStatus }) {
  return (
    <li data-agent={agent.name}>
      <Row
        title={agent.name}
        help={
          <span className="flex flex-wrap items-center gap-x-1.5 gap-y-1">
            <span className="font-mono">acp.command</span>
            <code className={CODE_CLASS}>{agent.acp_command}</code>
          </span>
        }
      >
        <span className="inline-flex items-center gap-2">
          <Dot on={agent.installed} />
          <span className={agent.installed ? "text-fg" : "text-fg-muted"}>
            {agent.installed ? "Installed" : "Not found on server PATH"}
          </span>
        </span>
        {agent.installed ? null : (
          <ul role="list" className="mt-1.5 space-y-1 text-xs/5 text-fg-3">
            <li>
              <Hint text={agent.install_hint} />
            </li>
            <li>
              <Hint text={agent.login_hint} />
            </li>
          </ul>
        )}
      </Row>
    </li>
  );
}

/**
 * Render a catalogue hint such as ``install with `npm i -g x` `` as a
 * sentence: the first letter capitalised and each backticked command set as
 * selectable, wrapping code.
 */
function Hint({ text }: { text: string }) {
  const sentence = text.charAt(0).toUpperCase() + text.slice(1);
  return (
    <>
      {sentence.split("`").map((segment, index) =>
        index % 2 === 1 ? (
          <code key={index} className={CODE_CLASS}>
            {segment}
          </code>
        ) : (
          segment
        ),
      )}
    </>
  );
}
