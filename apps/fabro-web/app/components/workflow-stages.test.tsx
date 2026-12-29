import { afterEach, beforeEach, describe, expect, test } from "bun:test";
import TestRenderer, { act } from "react-test-renderer";

import { saveTechnicalDetails } from "../lib/appearance";
import { setupReactTestEnv } from "../lib/test-utils";
import { StageList } from "./workflow-stages";

let teardownReactTestEnv: (() => void) | undefined;
const mounted: TestRenderer.ReactTestRenderer[] = [];

function render(element: React.ReactElement) {
  let renderer: TestRenderer.ReactTestRenderer | undefined;
  act(() => {
    renderer = TestRenderer.create(element);
  });
  mounted.push(renderer!);
  return renderer!;
}

function textContent(node: ReturnType<TestRenderer.ReactTestRenderer["toJSON"]>): string {
  if (node == null || typeof node === "boolean") return "";
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(textContent).join(" ");
  return node.children?.map(textContent).join(" ") ?? "";
}

describe("StageList", () => {
  beforeEach(() => {
    teardownReactTestEnv = setupReactTestEnv();
  });

  afterEach(() => {
    act(() => {
      for (const renderer of mounted.splice(0)) renderer.unmount();
    });
    teardownReactTestEnv?.();
  });

  test("lists the skills the prompts follow and each stage with its agent and prompt", () => {
    const renderer = render(
      <StageList
        stages={[
          { id: "setup", label: "Install skills", script: "git clone skills" },
          {
            id: "build",
            label: "Build",
            agent: "claude-agent-acp",
            prompt_file: "prompts/build.md",
            prompt: "Follow the skill **incremental-implementation**.",
          },
          {
            id: "code_reviewer",
            label: "Code reviewer",
            agent: "agy acp",
            class: "specialist",
            prompt_file: "prompts/persona-code-reviewer.md",
            prompt: "Act as `agents/code-reviewer.md`.",
          },
          { id: "approve", label: "Approve?", shape: "hexagon" },
        ]}
      />,
    );

    const skills = renderer.root.findByProps({ "aria-label": "Skills" });
    expect(textContent(skills.children as never)).toContain("incremental-implementation");

    const text = textContent(renderer.toJSON());
    for (const expected of [
      "Install skills",
      "Command",
      "Specialist",
      "Asks you",
    ]) {
      expect(text).toContain(expected);
    }
    // File names and agents are for people who asked for technical details.
    expect(text).not.toContain("claude-agent-acp");
    expect(text).not.toContain("prompts/build.md");
    act(() => saveTechnicalDetails(true));
    const technical = textContent(renderer.toJSON());
    act(() => saveTechnicalDetails(false));
    for (const expected of ["claude-agent-acp", "prompts/build.md", "code-reviewer"]) {
      expect(technical).toContain(expected);
    }
    // Stages with a prompt or script expand to it; the gate has nothing to show.
    expect(renderer.root.findAllByType("details")).toHaveLength(3);
  });

  test("says so when the graph has no stages", () => {
    const renderer = render(<StageList stages={[]} />);
    expect(textContent(renderer.toJSON())).toContain("No steps");
  });
});
