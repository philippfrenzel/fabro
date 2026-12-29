import { describe, expect, test } from "bun:test";
import { StageState, type StageHandler } from "@qltysh/fabro-api-client";

import type { Stage } from "./stage-sidebar";
import {
  buildTaskSteps,
  currentStep,
  plannedStepsFromGraph,
  windowSteps,
  type StepState,
  type TaskStep,
} from "./task-steps";
import { makeUsage } from "./test-fixtures";

function stage(nodeId: string, status: StageState, visit = 1): Stage {
  return {
    id:                  `${nodeId}@${visit}`,
    name:                nodeId,
    handler:             "agent" as StageHandler,
    status,
    duration:            "--",
    visit,
    nodeId,
    graphVisit:          null,
    resumedFromStageId:  null,
    parallelGroupId:     null,
    parallelBranchIndex: null,
    startedAt:           null,
    providerUsed:        null,
    usage:               makeUsage(),
  };
}

function step(nodeId: string, state: StepState): TaskStep {
  return { nodeId, label: nodeId, state, stageId: state === "later" ? null : `${nodeId}@1` };
}

const PLAN = [
  { id: "start", label: "Start" },
  { id: "plan", label: "Make a plan" },
  { id: "build_it", label: "build_it" },
  { id: "exit", label: "Exit" },
];

describe("buildTaskSteps", () => {
  test("lists what ran first and what the workflow still plans, in plain words", () => {
    const steps = buildTaskSteps({ stages: [stage("plan", StageState.SUCCEEDED)], planned: PLAN });
    expect(steps.map(({ label, state, stageId }) => [label, state, stageId])).toEqual([
      ["Make a plan", "done", "plan@1"],
      ["Build it", "later", null],
    ]);
  });

  test("shows a step that ran twice as one block with its latest visit", () => {
    const steps = buildTaskSteps({
      stages: [stage("verify", StageState.FAILED), stage("verify", StageState.RUNNING, 2)],
    });
    expect(steps).toEqual([
      { nodeId: "verify", label: "Verify", state: "active", stageId: "verify@2" },
    ]);
  });

  test("marks the step whose question waits for a person", () => {
    const steps = buildTaskSteps({
      stages:        [stage("gate", StageState.RUNNING)],
      waitingNodeId: "gate",
    });
    expect(steps[0]!.state).toBe("waiting");
  });

  test("leaves out what a finished task never reached", () => {
    const steps = buildTaskSteps({
      stages:  [stage("plan", StageState.CANCELLED)],
      planned: PLAN,
      ended:   true,
    });
    expect(steps.map((entry) => entry.state)).toEqual(["skipped"]);
  });
});

test("a step cut off with its task is not shown as work in progress", () => {
  const steps = buildTaskSteps({ stages: [stage("build", StageState.RUNNING)], ended: true });
  expect(steps[0]!.state).toBe("failed");
});

describe("plannedStepsFromGraph", () => {
  const node = (label: string) => ({ label, kind: "agent" as StageHandler });

  test("follows the edges, not the order the steps were written in", () => {
    const planned = plannedStepsFromGraph({
      name:  "demo",
      nodes: { exit: node("Exit"), build: node("Build"), start: node("Start"), notes: node("Notes") },
      edges: [
        { from: "start", to: "build" },
        { from: "build", to: "build" },
        { from: "build", to: "exit" },
      ],
    });
    expect(planned.map((entry) => entry.id)).toEqual(["start", "build", "exit", "notes"]);
  });

  test("still lists the steps of a loop without a beginning", () => {
    const planned = plannedStepsFromGraph({
      name:  "loop",
      nodes: { a: node("A"), b: node("B") },
      edges: [{ from: "a", to: "b" }, { from: "b", to: "a" }],
    });
    expect(planned.map((entry) => entry.id)).toEqual(["a", "b"]);
  });

  test("is empty for a graph that isn't known", () => {
    expect(plannedStepsFromGraph(undefined)).toEqual([]);
  });
});

describe("currentStep", () => {
  test("prefers a question, then work in progress, then the last step that ran", () => {
    expect(currentStep([step("a", "active"), step("b", "waiting")])?.nodeId).toBe("b");
    expect(currentStep([step("a", "done"), step("b", "active"), step("c", "later")])?.nodeId).toBe("b");
    expect(currentStep([step("a", "done"), step("b", "failed"), step("c", "later")])?.nodeId).toBe("b");
    expect(currentStep([step("a", "later"), step("b", "later")])?.nodeId).toBe("a");
    expect(currentStep([])).toBeNull();
  });
});

describe("windowSteps", () => {
  const many = Array.from({ length: 20 }, (_, i) => step(`s${i}`, i < 12 ? "done" : i === 12 ? "active" : "later"));

  test("shows every step while they fit", () => {
    expect(windowSteps(many.slice(0, 3), 10)).toMatchObject({ before: 0, after: 0 });
  });

  test("keeps the current step in view and counts what is hidden on each side", () => {
    const { shown, before, after } = windowSteps(many, 10);
    expect(shown).toHaveLength(10);
    expect(shown.some((entry) => entry.state === "active")).toBe(true);
    expect(before + after).toBe(10);
  });

  test("ends with the last step when the task is at its end", () => {
    const done = many.map((entry) => ({ ...entry, state: "done" as const }));
    expect(windowSteps(done, 10)).toMatchObject({ before: 10, after: 0 });
  });
});
