/** The workflow drawing, machine facts and raw records, folded away until wanted. */
import { useState } from "react";
import { ChevronRightIcon } from "@heroicons/react/20/solid";
import { Link } from "react-router";

import { useTechnicalDetails } from "../../hooks/use-appearance";
import { RunGraphPanel } from "../run-graph-panel";
import { RunSummaryPanel } from "../run-summary-panel";
import { WORKFLOW_LINKS } from "../stage-sidebar";

export function TechnicalDetails({ runId }: { runId: string }) {
  const wanted = useTechnicalDetails();
  const [toggled, setToggled] = useState<boolean | null>(null);
  const open = toggled ?? wanted;

  return (
    <details
      open={open}
      onToggle={(event) => setToggled(event.currentTarget.open)}
      className="group self-start rounded-xl border border-line"
    >
      <summary className="flex min-h-12 cursor-pointer list-none items-center gap-2 rounded-xl px-4 font-medium text-fg hover:bg-overlay focus-visible:outline-2 focus-visible:outline-teal-500 [&::-webkit-details-marker]:hidden">
        <ChevronRightIcon className="size-5 text-fg-3 transition-transform group-open:rotate-90" aria-hidden="true" />
        Technical details
      </summary>
      {/* The drawing measures itself, so it is only made once it can be seen. */}
      {open && (
        <div className="space-y-5 px-4 pt-2 pb-4">
          <RunSummaryPanel runId={runId} />
          <RunGraphPanel runId={runId} />
          <ul className="flex flex-wrap gap-2">
            {WORKFLOW_LINKS.map(({ key, path, icon: Icon, label }) => (
              <li key={key}>
                <Link
                  to={`/runs/${runId}/${path}`}
                  className="inline-flex min-h-11 items-center gap-2 rounded-lg px-3.5 text-sm font-medium text-fg-2 outline-1 -outline-offset-1 outline-line-strong hover:outline-teal-500"
                >
                  <Icon className="size-5 text-fg-3" aria-hidden="true" />
                  {label}
                </Link>
              </li>
            ))}
          </ul>
        </div>
      )}
    </details>
  );
}
