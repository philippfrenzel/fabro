import { afterEach, beforeEach, describe, expect, mock, test } from "bun:test";
import TestRenderer, { act } from "react-test-renderer";
import { MemoryRouter, Route, Routes } from "react-router";
import type { Run } from "@qltysh/fabro-api-client";

import { makeRun, makeUsage } from "../lib/test-fixtures";
import { setupReactTestEnv } from "../lib/test-utils";

let run: Run;
let stages: Array<Record<string, unknown>> = [];
let state: Record<string, unknown> | undefined;

mock.module("../lib/queries", () => ({
  useRun:            () => ({ data: run }),
  useRunState:       () => ({ data: state }),
  useRunStages:      () => ({ data: { data: stages } }),
  useRunQuestions:   () => ({ data: [{ stage: "gate" }] }),
  useWorkflowStages: () => ({ data: undefined }),
}));
mock.module("../components/task/technical-details", () => ({
  TechnicalDetails: () => <div>Technical details</div>,
}));

const { default: RunOverview } = await import("./run-overview");

let renderer: TestRenderer.ReactTestRenderer;
let teardown: () => void;

function render() {
  act(() => {
    renderer = TestRenderer.create(
      <MemoryRouter initialEntries={["/runs/run-1"]}>
        <Routes>
          <Route path="/runs/:id" element={<RunOverview />} />
        </Routes>
      </MemoryRouter>,
    );
  });
}

function stage(nodeId: string, status: string) {
  return { id: `${nodeId}@1`, name: nodeId, node_id: nodeId, handler: "agent", status, visit: 1, usage: makeUsage() };
}

const heading = () =>
  renderer.root.findAllByType("h2").map((node) => node.children.join(""))[0];
const steps = () =>
  renderer.root
    .findAll((node) => node.type === "button" && node.props["aria-pressed"] !== undefined)
    .map((node) => node.findAllByType("span").map((span) => span.children.join("")));

beforeEach(() => {
  teardown = setupReactTestEnv();
  run = makeRun({ goal: "Write **three** tests" });
  stages = [stage("make_plan", "succeeded"), stage("build", "running")];
  state = {
    spec:   {
      graph: {
        name:  "demo",
        nodes: Object.fromEntries(
          ["make_plan", "build", "hand_over"].map((id) => [id, { label: id, kind: "agent" }]),
        ),
        edges: [{ from: "make_plan", to: "build" }, { from: "build", to: "hand_over" }],
      },
    },
    stages: {
      "make_plan@1": { response: "First the form, then the mail.", timing: { wall_time_ms: 120_000 } },
      "build@1":     { response: '{"files": 3}' },
    },
  };
});
afterEach(() => {
  act(() => renderer.unmount());
  teardown();
});

describe("RunOverview", () => {
  test("shows every step with its state and opens on the one under way", () => {
    render();
    expect(steps()).toEqual([
      ["Make plan", "Done"],
      ["Build", "Working on it"],
      ["Hand over", "Not started"],
    ]);
    expect(heading()).toBe("Build");
    // An answer meant for a program is for the step's own page.
    expect(JSON.stringify(renderer.toJSON())).not.toContain("files");
  });

  test("shows what came out of a step once it is chosen", () => {
    render();
    act(() => {
      renderer.root.findAll((node) => node.type === "button" && node.props["aria-pressed"] === false)[0]!.props.onClick();
    });
    const page = JSON.stringify(renderer.toJSON());
    expect(heading()).toBe("Make plan");
    expect(page).toContain("Finished in 2 minutes");
    expect(page).toContain("First the form, then the mail.");
  });

  test("marks the step whose question waits for you", () => {
    run = makeRun({ lifecycle: { ...run.lifecycle, status: { kind: "blocked", blocked_reason: "human_input_required" } } });
    stages = [stage("gate", "running")];
    render();
    expect(steps()[0]).toEqual(["Gate", "Waiting for you"]);
  });

  test("leaves the goal out when it only repeats the title", () => {
    render();
    expect(JSON.stringify(renderer.toJSON())).toContain("What Fabro was asked");
    act(() => renderer.unmount());
    run = makeRun();
    render();
    expect(JSON.stringify(renderer.toJSON())).not.toContain("What Fabro was asked");
  });
});
