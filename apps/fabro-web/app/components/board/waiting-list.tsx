/** Everything that waits for a person, above the board. */
import { useState } from "react";
import { CheckIcon } from "@heroicons/react/24/outline";

import type { RunItem } from "../../data/runs";
import { WaitingTask } from "../waiting-task";

/** More than this many at once would push the board off the screen. */
const SHOWN = 3;

export function WaitingList({ runs }: { runs: RunItem[] }) {
  const [showAll, setShowAll] = useState(false);
  if (runs.length === 0) {
    return (
      <p className="mt-5 flex items-center gap-2.5 rounded-2xl bg-tint-mint px-4.5 py-4 font-medium text-tint-mint-ink sm:px-6">
        <CheckIcon className="size-5 shrink-0" aria-hidden="true" />
        Nothing is waiting for you.
      </p>
    );
  }
  const shown = showAll ? runs : runs.slice(0, SHOWN);
  const hidden = runs.length - shown.length;
  return (
    <section aria-label="Waiting for you" className="mt-5 space-y-3">
      {shown.map((run) => (
        <WaitingTask key={`${run.id}:${run.currentQuestion?.id ?? ""}`} run={run} linked />
      ))}
      {hidden > 0 && (
        <button
          type="button"
          onClick={() => setShowAll(true)}
          className="min-h-11 px-2 text-sm font-medium text-tint-sky-ink underline underline-offset-3"
        >
          Show {hidden} more waiting for you
        </button>
      )}
    </section>
  );
}
