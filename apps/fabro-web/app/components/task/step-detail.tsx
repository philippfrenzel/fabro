/** What came out of the chosen step, with the way to everything that happened in it. */
import { ArrowRightIcon } from "@heroicons/react/20/solid";
import { Link } from "react-router";
import type { StageProjection } from "@qltysh/fabro-api-client";

import { stagePath } from "../../lib/stage-routes";
import { plainDuration } from "../../lib/task-sentence";
import type { StepState, TaskStep } from "../../lib/task-steps";
import { Markdown } from "../markdown";
import { ExpandableText } from "./expandable-text";

const STATE_SENTENCES: Record<StepState, string> = {
  done:    "Finished",
  active:  "Fabro is working on this step right now",
  waiting: "Fabro asked you a question and paused",
  failed:  "This step didn’t work out",
  skipped: "This step wasn’t needed or was stopped",
  later:   "This step hasn’t started yet",
};

/**
 * The step's result where it reads as text. Structured answers and results
 * stored elsewhere are for the step's own page.
 */
export function readableResult(stage: StageProjection | undefined): string | null {
  const text = (stage?.response ?? "").trim();
  if (!text || /^(?:[{[]|blob:\/\/|<\?xml)/.test(text)) return null;
  return text;
}

export function StepDetail({
  runId,
  step,
  stage,
}: {
  runId: string;
  step: TaskStep;
  stage: StageProjection | undefined;
}) {
  const result = readableResult(stage);
  const took = stage?.timing?.wall_time_ms;
  const sentence =
    step.state === "done" && took != null
      ? `Finished in ${plainDuration(took)}`
      : STATE_SENTENCES[step.state];

  return (
    <section aria-label={step.label} className="min-w-0">
      <h2 className="text-xl/7 font-semibold text-fg">{step.label}</h2>
      <p className="mt-1.5 text-base/6 text-fg-2">{sentence}.</p>
      {result && (
        <div className="mt-4">
          <ExpandableText key={step.stageId} length={result.length}>
            <Markdown content={result} />
          </ExpandableText>
        </div>
      )}
      {step.stageId && (
        <Link
          to={stagePath(runId, step.stageId)}
          className="mt-2 inline-flex min-h-11 items-center gap-1.5 text-sm font-medium text-tint-sky-ink underline-offset-3 hover:underline"
        >
          See everything in this step
          <ArrowRightIcon className="size-4" aria-hidden="true" />
        </Link>
      )}
    </section>
  );
}
