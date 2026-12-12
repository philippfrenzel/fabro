import { afterEach, beforeEach, describe, expect, mock, test } from "bun:test";
import type {
  AcpAgentList,
  AcpAgentStatus,
  Provider,
  ProviderList,
} from "@qltysh/fabro-api-client";
import { MemoryRouter } from "react-router";
import TestRenderer, { act } from "react-test-renderer";
import { DemoModeProvider } from "../lib/demo-mode";
import { setupReactTestEnv } from "../lib/test-utils";

type AcpAgentsQuery = {
  data?:     AcpAgentList;
  error?:    unknown;
  isLoading: boolean;
  mutate:    () => void;
};

let providers: ProviderList | undefined;
let acpAgentsQuery: AcpAgentsQuery;
let acpAgentsEnabledCalls: boolean[];
let acpAgentsRetries: number;
let teardownReactTestEnv: (() => void) | undefined;

mock.module("../lib/queries", () => ({
  useProviders: () => ({ data: providers }),
  useModels:    () => ({ data: { data: [] }, isLoading: false }),
  useAcpAgents: ({ enabled = true }: { enabled?: boolean } = {}) => {
    acpAgentsEnabledCalls.push(enabled);
    return enabled
      ? acpAgentsQuery
      : { data: undefined, error: undefined, isLoading: false, mutate: () => {} };
  },
}));

const { default: SettingsModels } = await import("./settings-models");

const PANEL_TITLE = "Subscription CLI agents (ACP)";

const CATALOGUE: AcpAgentStatus[] = [
  {
    name:         "Claude Code",
    acp_command:  "claude-agent-acp",
    installed:    true,
    install_hint: "install with `npm install -g @agentclientprotocol/claude-agent-acp`",
    login_hint:   "sign in with `claude auth login`",
  },
  {
    name:         "OpenAI Codex",
    acp_command:  "codex-acp",
    installed:    false,
    install_hint: "install with `npm install -g @agentclientprotocol/codex-acp`",
    login_hint:   "sign in with `codex login`",
  },
  {
    name:         "Google Antigravity",
    acp_command:  "agy acp",
    installed:    false,
    install_hint: "install the Antigravity CLI (agy 1.5.0 or later)",
    login_hint:   "sign in with `agy acp --login`",
  },
  {
    name:         "Gemini CLI",
    acp_command:  "gemini --acp",
    installed:    true,
    install_hint: "install with `npm install -g @google/gemini-cli`",
    login_hint:   'run `gemini` and choose "Login with Google"',
  },
];

function sampleProvider(overrides: Partial<Provider> = {}): Provider {
  return {
    id:           "anthropic",
    display_name: "Anthropic",
    configured:   true,
    priority:     10,
    model_count:  3,
    ...overrides,
  } as Provider;
}

function loaded(agents: AcpAgentStatus[]): AcpAgentsQuery {
  return {
    data:      { data: agents },
    isLoading: false,
    mutate:    () => {
      acpAgentsRetries += 1;
    },
  };
}

const mountedRenderers: TestRenderer.ReactTestRenderer[] = [];

function renderSettingsModels({ demo = false }: { demo?: boolean } = {}) {
  let renderer: TestRenderer.ReactTestRenderer | undefined;
  act(() => {
    renderer = TestRenderer.create(
      <MemoryRouter>
        <DemoModeProvider value={demo}>
          <SettingsModels />
        </DemoModeProvider>
      </MemoryRouter>,
    );
  });
  mountedRenderers.push(renderer!);
  return renderer!;
}

type Json = ReturnType<TestRenderer.ReactTestRenderer["toJSON"]>;

function textContent(node: Json): string {
  if (node == null || typeof node === "boolean") return "";
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(textContent).join("");
  return node.children?.map(textContent).join("") ?? "";
}

function instanceText(node: TestRenderer.ReactTestInstance | string): string {
  if (typeof node === "string") return node;
  return node.children.map(instanceText).join("");
}

/** The `<section>` of the panel whose heading is `title`. */
function panel(renderer: TestRenderer.ReactTestRenderer, title: string) {
  const [section] = renderer.root.findAll(
    (node) =>
      node.type === "section" &&
      node.findAll((child) => child.type === "h2" && instanceText(child) === title)
        .length > 0,
  );
  if (!section) throw new Error(`no panel titled ${title}`);
  return section;
}

/** One agent's row inside the ACP panel, found by its `data-agent` name. */
function agentRow(renderer: TestRenderer.ReactTestRenderer, name: string) {
  return panel(renderer, PANEL_TITLE).find(
    (node) => node.props["data-agent"] === name,
  );
}

function codeTexts(node: TestRenderer.ReactTestInstance): string[] {
  return node.findAllByType("code").map(instanceText);
}

describe("SettingsModels subscription CLI agents panel", () => {
  beforeEach(() => {
    teardownReactTestEnv = setupReactTestEnv();
    providers = { data: [sampleProvider()] };
    acpAgentsQuery = loaded(CATALOGUE);
    acpAgentsEnabledCalls = [];
    acpAgentsRetries = 0;
  });

  afterEach(() => {
    act(() => {
      for (const renderer of mountedRenderers.splice(0)) {
        renderer.unmount();
      }
    });
    providers = undefined;
    teardownReactTestEnv?.();
    teardownReactTestEnv = undefined;
  });

  test("sits immediately below the Providers panel", () => {
    const renderer = renderSettingsModels();

    const titles = renderer.root.findAllByType("h2").map(instanceText);

    expect(titles).toEqual(["Providers", PANEL_TITLE, "Models"]);
  });

  test("lists all four agents in catalogue order with their exact acp.command", () => {
    const renderer = renderSettingsModels();

    const rows = panel(renderer, PANEL_TITLE).findAll(
      (node) => typeof node.props["data-agent"] === "string",
    );

    expect(rows.map((row) => row.props["data-agent"])).toEqual([
      "Claude Code",
      "OpenAI Codex",
      "Google Antigravity",
      "Gemini CLI",
    ]);
    expect(rows.map((row) => codeTexts(row)[0])).toEqual([
      "claude-agent-acp",
      "codex-acp",
      "agy acp",
      "gemini --acp",
    ]);
  });

  test("labels each agent's status in text, not by colour alone", () => {
    const renderer = renderSettingsModels();

    expect(instanceText(agentRow(renderer, "Claude Code"))).toContain("Installed");
    expect(instanceText(agentRow(renderer, "OpenAI Codex"))).toContain(
      "Not found on server PATH",
    );
    expect(instanceText(agentRow(renderer, "Claude Code"))).not.toContain(
      "Not found on server PATH",
    );
  });

  test("shows install and sign-in hints, with commands as code, for a missing agent", () => {
    const renderer = renderSettingsModels();

    const codex = agentRow(renderer, "OpenAI Codex");

    expect(instanceText(codex)).toContain("Install with npm install -g @agentclientprotocol/codex-acp");
    expect(instanceText(codex)).toContain("Sign in with codex login");
    expect(codeTexts(codex)).toEqual([
      "codex-acp",
      "npm install -g @agentclientprotocol/codex-acp",
      "codex login",
    ]);
  });

  test("renders a hint without a command as plain text", () => {
    const renderer = renderSettingsModels();

    const antigravity = agentRow(renderer, "Google Antigravity");

    expect(instanceText(antigravity)).toContain(
      "Install the Antigravity CLI (agy 1.5.0 or later)",
    );
    expect(codeTexts(antigravity)).toEqual(["agy acp", "agy acp --login"]);
  });

  test("does not show setup hints for an installed agent", () => {
    const renderer = renderSettingsModels();

    const claude = agentRow(renderer, "Claude Code");

    expect(codeTexts(claude)).toEqual(["claude-agent-acp"]);
    expect(instanceText(claude)).not.toContain("npm install");
  });

  test("shows every hint when no agent is installed", () => {
    acpAgentsQuery = loaded(
      CATALOGUE.map((agent) => ({ ...agent, installed: false })),
    );

    const renderer = renderSettingsModels();
    const text = instanceText(panel(renderer, PANEL_TITLE));

    expect(text.split("Not found on server PATH").length - 1).toBe(4);
    expect(text).toContain('Run gemini and choose "Login with Google"');
    expect(text).toContain("Install with npm install -g @google/gemini-cli");
  });

  test("offers no API-key controls for agents", () => {
    const renderer = renderSettingsModels();
    const section = panel(renderer, PANEL_TITLE);

    expect(section.findAllByType("input")).toHaveLength(0);
    expect(section.findAllByType("a")).toHaveLength(0);
    expect(instanceText(section)).not.toContain("Add secret");
    expect(instanceText(section)).not.toContain("Get API key");
  });

  test("shows the agents when no API provider is configured", () => {
    providers = { data: [sampleProvider({ configured: false })] };

    const renderer = renderSettingsModels();

    expect(
      panel(renderer, PANEL_TITLE).findAll(
        (node) => typeof node.props["data-agent"] === "string",
      ),
    ).toHaveLength(4);
  });

  test("shows a loading state without any agent rows while fetching", () => {
    acpAgentsQuery = { isLoading: true, mutate: () => {} };

    const renderer = renderSettingsModels();
    const section = panel(renderer, PANEL_TITLE);

    expect(section.findAll((node) => node.props.role === "status")).toHaveLength(1);
    expect(instanceText(section)).toContain("Checking the server PATH");
    expect(instanceText(section)).not.toContain("Not found on server PATH");
  });

  test("reports a failed fetch at panel level and never as missing agents", () => {
    acpAgentsQuery = {
      error:     new Error("boom"),
      isLoading: false,
      mutate:    () => {
        acpAgentsRetries += 1;
      },
    };

    const renderer = renderSettingsModels();
    const section = panel(renderer, PANEL_TITLE);

    expect(section.findAll((node) => node.props.role === "alert")).toHaveLength(1);
    expect(instanceText(section)).toContain(
      "Couldn't load subscription CLI agent status",
    );
    expect(instanceText(section)).not.toContain("Not found on server PATH");
    expect(
      section.findAll((node) => typeof node.props["data-agent"] === "string"),
    ).toHaveLength(0);
  });

  test("retries the request from the failure state", () => {
    acpAgentsQuery = {
      error:     new Error("boom"),
      isLoading: false,
      mutate:    () => {
        acpAgentsRetries += 1;
      },
    };
    const renderer = renderSettingsModels();

    const retry = panel(renderer, PANEL_TITLE).findByType("button");
    act(() => {
      retry.props.onClick();
    });

    expect(instanceText(retry)).toBe("Try again");
    expect(acpAgentsRetries).toBe(1);
  });

  test("keeps provider and model controls usable when the agent fetch fails", () => {
    acpAgentsQuery = { error: new Error("boom"), isLoading: false, mutate: () => {} };

    const renderer = renderSettingsModels();

    expect(instanceText(panel(renderer, "Providers"))).toContain("Anthropic");
    expect(
      renderer.root.findAll(
        (node) => node.type === "input" && node.props["aria-label"] === "Search models",
      ),
    ).toHaveLength(1);
    expect(textContent(renderer.toJSON())).toContain("Test models");
  });

  test("shows the agents panel while providers are still loading", () => {
    providers = undefined;

    const renderer = renderSettingsModels();

    expect(
      panel(renderer, PANEL_TITLE).findAll(
        (node) => typeof node.props["data-agent"] === "string",
      ),
    ).toHaveLength(4);
  });

  test("explains that status is unavailable in demo mode and skips the request", () => {
    const renderer = renderSettingsModels({ demo: true });
    const section = panel(renderer, PANEL_TITLE);

    expect(instanceText(section)).toContain(
      "Host installation status is unavailable in demo mode",
    );
    expect(
      section.findAll((node) => typeof node.props["data-agent"] === "string"),
    ).toHaveLength(0);
    expect(acpAgentsEnabledCalls.length).toBeGreaterThan(0);
    expect(acpAgentsEnabledCalls.every((enabled) => !enabled)).toBe(true);
  });

  test("requests agent status outside demo mode", () => {
    renderSettingsModels();

    expect(acpAgentsEnabledCalls.every((enabled) => enabled)).toBe(true);
    expect(acpAgentsEnabledCalls.length).toBeGreaterThan(0);
  });
});
