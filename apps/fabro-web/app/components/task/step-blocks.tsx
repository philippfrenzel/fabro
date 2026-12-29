/** The steps of a task as coloured blocks; choosing one shows what happened there. */
import { useState } from "react";

import { STEP_STATE_LABELS, windowSteps, type StepState, type TaskStep } from "../../lib/task-steps";

/** Past this many, only the blocks around the current step show at first. */
const MAX_BLOCKS = 10;

const BLOCK_CLASS: Record<StepState, string> = {
  done:    "bg-tint-mint text-tint-mint-ink",
  active:  "bg-tint-sky text-tint-sky-ink",
  waiting: "bg-tint-amber text-tint-amber-ink",
  failed:  "bg-tint-rose text-tint-rose-ink",
  skipped: "bg-tint-sand text-tint-sand-ink",
  later:   "bg-tint-sand text-tint-sand-ink",
};

/** "3 before and 4 after", naming only the sides that hide something. */
function hiddenSummary(before: number, after: number): string {
  return [before && `${before} earlier`, after && `${after} later`].filter(Boolean).join(", ");
}

export function StepBlocks({
  steps,
  selectedId,
  onSelect,
}: {
  steps: readonly TaskStep[];
  selectedId: string | null;
  onSelect: (nodeId: string) => void;
}) {
  const [showAll, setShowAll] = useState(false);
  const { shown, before, after } = windowSteps(steps, showAll ? Infinity : MAX_BLOCKS);

  return (
    <section aria-label="Steps">
      <ol className="grid gap-2 sm:grid-cols-[repeat(auto-fit,minmax(9.5rem,1fr))]">
        {shown.map((step) => {
          const selected = step.nodeId === selectedId;
          return (
            <li key={step.nodeId} className="flex">
              <button
                type="button"
                onClick={() => onSelect(step.nodeId)}
                aria-pressed={selected}
                className={`flex min-h-14 w-full items-center justify-between gap-3 rounded-xl px-4 py-3 text-left outline-offset-2 transition-[outline-color,filter] hover:brightness-[0.97] focus-visible:outline-2 focus-visible:outline-teal-500 sm:min-h-28 sm:flex-col sm:items-start ${
                  BLOCK_CLASS[step.state]
                } ${selected ? "outline-2 outline-teal-500" : ""}`}
              >
                <span className="min-w-0 text-base/6 font-medium wrap-anywhere text-fg">{step.label}</span>
                <span className="shrink-0 text-sm/5 font-medium">{STEP_STATE_LABELS[step.state]}</span>
              </button>
            </li>
          );
        })}
      </ol>
      {(before > 0 || after > 0 || showAll) && (
        <button
          type="button"
          onClick={() => setShowAll((all) => !all)}
          className="mt-2 inline-flex min-h-11 items-center text-sm font-medium text-tint-sky-ink underline-offset-3 hover:underline"
        >
          {showAll ? "Show fewer steps" : `Show all ${steps.length} steps (${hiddenSummary(before, after)})`}
        </button>
      )}
    </section>
  );
}
