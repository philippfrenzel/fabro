/**
 * The steps of a task as one line of blocks: what is done, what is happening
 * now, and what the workflow still has ahead.
 */
import type { RunGraph, StageState } from "@qltysh/fabro-api-client";

import { isVisibleStage } from "../data/runs";
import {
  IN_FLIGHT_STAGE_STATES,
  SUCCEEDED_STAGE_STATES,
  aggregateGraphNodeStatus,
  type Stage,
} from "./stage-sidebar";
import { stepLabel } from "./step-label";

export type StepState = "done" | "active" | "waiting" | "failed" | "skipped" | "later";

export interface TaskStep {
  nodeId: string;
  label: string;
  state: StepState;
  /** The latest visit, for opening the step; null while it hasn't started. */
  stageId: string | null;
}

/** A step the workflow plans, in the order it is drawn. */
export interface PlannedStep {
  id: string;
  label: string;
}

export const STEP_STATE_LABELS: Record<StepState, string> = {
  done:    "Done",
  active:  "Working on it",
  waiting: "Waiting for you",
  failed:  "Stopped here",
  skipped: "Skipped",
  later:   "Not started",
};

/**
 * What a stage's recorded state means for its block. A task that was cut off
 * can leave a stage recorded as running; nobody works on it any more.
 */
function stepState(state: StageState, waiting: boolean, ended: boolean): StepState {
  if (IN_FLIGHT_STAGE_STATES.has(state)) return ended ? "failed" : waiting ? "waiting" : "active";
  if (SUCCEEDED_STAGE_STATES.has(state)) return "done";
  return state === "failed" ? "failed" : "skipped";
}

/**
 * Every step that has started, in the order it first ran, then the planned
 * ones that haven't. A step that ran several times is one block showing its
 * latest state. Once the task has `ended`, what it never reached is left out:
 * a workflow can finish without taking every branch.
 */
export function buildTaskSteps({
  stages,
  planned = [],
  waitingNodeId = null,
  ended = false,
}: {
  stages: readonly Stage[];
  planned?: readonly PlannedStep[];
  /** The step whose question waits for a person. */
  waitingNodeId?: string | null;
  ended?: boolean;
}): TaskStep[] {
  const latest = aggregateGraphNodeStatus(stages);
  const names = new Map(planned.map((step) => [step.id, step.label]));
  const steps: TaskStep[] = [];
  const seen = new Set<string>();
  for (const stage of stages) {
    if (seen.has(stage.nodeId)) continue;
    seen.add(stage.nodeId);
    const { displayStatus, latestStageId } = latest.get(stage.nodeId)!;
    steps.push({
      nodeId:  stage.nodeId,
      label:   stepLabel(names.get(stage.nodeId) ?? stage.name),
      state:   stepState(displayStatus, stage.nodeId === waitingNodeId, ended),
      stageId: latestStageId,
    });
  }
  if (ended) return steps;
  for (const { id, label } of planned) {
    if (seen.has(id) || !isVisibleStage(id)) continue;
    seen.add(id);
    steps.push({ nodeId: id, label: stepLabel(label), state: "later", stageId: null });
  }
  return steps;
}

/**
 * The workflow's steps in the order its edges lead through them. Steps no
 * edge reaches come last, in the order they were written.
 */
export function plannedStepsFromGraph(graph: RunGraph | null | undefined): PlannedStep[] {
  const nodes = graph?.nodes ?? {};
  const next = new Map<string, string[]>();
  const reached = new Set<string>();
  for (const { from, to } of graph?.edges ?? []) {
    next.set(from, [...(next.get(from) ?? []), to]);
    if (from !== to) reached.add(to);
  }
  const ids = Object.keys(nodes);
  const queue = ids.filter((id) => !reached.has(id) && next.has(id));
  const order = new Set<string>(queue);
  // A Set visits what is added while it is being walked, so this is a
  // breadth-first walk without a separate queue.
  for (const id of order) for (const to of next.get(id) ?? []) order.add(to);
  for (const id of ids) order.add(id);
  return [...order].filter((id) => nodes[id]).map((id) => ({ id, label: nodes[id]!.label }));
}

/** The step to show first: the one that needs or gets attention, else the last that ran. */
export function currentStep(steps: readonly TaskStep[]): TaskStep | null {
  return (
    steps.find((step) => step.state === "waiting") ??
    steps.find((step) => step.state === "active") ??
    steps.filter((step) => step.state !== "later").at(-1) ??
    steps[0] ??
    null
  );
}

/** The blocks around the current step, for a task with more steps than fit. */
export function windowSteps(
  steps: readonly TaskStep[],
  limit: number,
): { shown: readonly TaskStep[]; before: number; after: number } {
  if (steps.length <= limit) return { shown: steps, before: 0, after: 0 };
  const current = currentStep(steps);
  const index = current ? steps.indexOf(current) : 0;
  const start = Math.max(0, Math.min(index - Math.floor(limit / 2), steps.length - limit));
  return {
    shown:  steps.slice(start, start + limit),
    before: start,
    after:  steps.length - start - limit,
  };
}
