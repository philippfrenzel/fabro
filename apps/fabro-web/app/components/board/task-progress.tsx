/** How far a task at work has come: one block per step, as far as known. */
import { useMemo } from "react";

import type { RunItem } from "../../data/runs";
import { useRunStages, useWorkflowStages } from "../../lib/queries";
import { mapRunStagesToSidebarStages } from "../../lib/stage-sidebar";
import { buildTaskSteps, type StepState } from "../../lib/task-steps";

/** Steps finish between the events that refresh the board. */
const REFRESH_MS = 15_000;
/** Past this many the blocks are too thin to count. */
const MAX_BLOCKS = 14;

const BLOCK_CLASS: Record<StepState, string> = {
  done:    "bg-brand-mark",
  active:  "bg-tint-sky inset-ring-2 inset-ring-brand-mark",
  waiting: "bg-tint-amber",
  failed:  "bg-tint-rose",
  skipped: "bg-tint-sand",
  later:   "bg-tint-sand",
};

/** The blocks and the name of the step under way. Shows nothing until it knows. */
export function TaskProgress({ run }: { run: RunItem }) {
  const stagesQuery = useRunStages(run.id, REFRESH_MS);
  const planQuery = useWorkflowStages(run.workflowSlug);
  const steps = useMemo(
    () =>
      buildTaskSteps({
        stages:  mapRunStagesToSidebarStages(stagesQuery.data),
        planned: planQuery.data?.data,
      }),
    [stagesQuery.data, planQuery.data],
  );
  const current = steps.findIndex((step) => step.state === "active");
  if (current === -1) return null;

  return (
    <div className="mt-3">
      {steps.length <= MAX_BLOCKS && (
        <div className="flex gap-1" aria-hidden="true">
          {steps.map((step) => (
            <span key={step.nodeId} className={`h-2.5 flex-1 rounded-sm ${BLOCK_CLASS[step.state]}`} />
          ))}
        </div>
      )}
      <p className="mt-2 text-sm text-fg-2">Now: {steps[current]!.label}</p>
    </div>
  );
}
