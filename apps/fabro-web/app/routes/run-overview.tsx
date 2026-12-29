/** A task at a glance: its steps, what came out of them, and the facts about it. */
import { useMemo, useState } from "react";
import { useParams } from "react-router";

import { ErrorState } from "../components/state";
import { Markdown } from "../components/markdown";
import { ExpandableText } from "../components/task/expandable-text";
import { StepBlocks } from "../components/task/step-blocks";
import { StepDetail } from "../components/task/step-detail";
import { TaskFacts } from "../components/task/task-facts";
import { TechnicalDetails } from "../components/task/technical-details";
import { useRun, useRunQuestions, useRunStages, useRunState, useWorkflowStages } from "../lib/queries";
import { isTerminalRunStatus } from "../lib/run-actions";
import { mapRunStagesToSidebarStages } from "../lib/stage-sidebar";
import { buildTaskSteps, currentStep, plannedStepsFromGraph } from "../lib/task-steps";
import { useTickingNow } from "../lib/time";

export const handle = { wide: true, answersInHead: true };

/** Time on this page is told in minutes. */
const CLOCK_MS = 30_000;

export default function RunOverview() {
  const { id } = useParams();
  const run = useRun(id).data;
  const state = useRunState(id).data;
  const stagesQuery = useRunStages(id);
  const blocked = run?.lifecycle.status.kind === "blocked";
  const questions = useRunQuestions(id, blocked).data;
  const now = useTickingNow(run != null && run.timestamps.completed_at == null, CLOCK_MS);
  const [chosenId, setChosenId] = useState<string | null>(null);

  const ownPlan = useMemo(() => plannedStepsFromGraph(state?.spec?.graph), [state]);
  // Only a task whose own plan isn't known yet borrows the workflow's.
  const workflowPlan = useWorkflowStages(
    state && ownPlan.length === 0 ? run?.workflow.slug ?? undefined : undefined,
  ).data?.data;
  const planned = ownPlan.length > 0 ? ownPlan : workflowPlan;
  const ended = isTerminalRunStatus(run?.lifecycle.status.kind);
  const waitingNodeId = blocked ? questions?.[0]?.stage ?? null : null;
  const steps = useMemo(
    () =>
      buildTaskSteps({
        stages: mapRunStagesToSidebarStages(stagesQuery.data),
        planned,
        waitingNodeId,
        ended,
      }),
    [stagesQuery.data, planned, waitingNodeId, ended],
  );
  // Until someone picks a step, the view follows the task.
  const selected = steps.find((step) => step.nodeId === chosenId) ?? currentStep(steps);
  const goal = run?.goal?.trim();

  return (
    <div className="space-y-8 pt-3">
      {stagesQuery.error && steps.length === 0 ? (
        <ErrorState
          title="Couldn't load the steps"
          description="Fabro didn't answer. The task itself is not affected."
          onRetry={() => void stagesQuery.mutate()}
        />
      ) : (
        steps.length > 0 && (
          <StepBlocks steps={steps} selectedId={selected?.nodeId ?? null} onSelect={setChosenId} />
        )
      )}
      <div className="grid gap-x-12 gap-y-10 lg:grid-cols-[minmax(0,1fr)_18.75rem] lg:grid-rows-[auto_1fr]">
        <div className="min-w-0 space-y-10">
          {selected && (
            <StepDetail
              runId={id!}
              step={selected}
              stage={selected.stageId ? state?.stages?.[selected.stageId] : undefined}
            />
          )}
          {goal && goal !== run?.title.trim() && (
            <section aria-labelledby="task-goal">
              <h2 id="task-goal" className="mb-2 text-xl/7 font-semibold text-fg">What Fabro was asked</h2>
              <ExpandableText length={goal.length}>
                <Markdown content={goal} />
              </ExpandableText>
            </section>
          )}
        </div>
        <div className="lg:row-span-2">{run && <TaskFacts run={run} now={now} />}</div>
        <TechnicalDetails runId={id!} />
      </div>
    </div>
  );
}
