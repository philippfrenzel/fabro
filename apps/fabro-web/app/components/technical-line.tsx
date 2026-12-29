/** IDs and original names of a task, shown where someone asked for them. */
import type { ReactNode } from "react";

import { useTechnicalDetails } from "../hooks/use-appearance";
import type { RunItem } from "../data/runs";
import { formatUsdMicros } from "../lib/format";

/** One internal name, such as a slug or an id, for people who asked for it. */
export function TechnicalNote({ children }: { children: ReactNode }) {
  if (!useTechnicalDetails()) return null;
  return <p className="mt-0.5 font-mono text-xs/5 wrap-anywhere text-fg-3">{children}</p>;
}

export function TechnicalLine({ run, className = "" }: { run: RunItem; className?: string }) {
  if (!useTechnicalDetails()) return null;
  const parts = [
    run.id,
    run.lifecycleStatus,
    run.workflow,
    run.elapsed,
    run.size && `size ${run.size}`,
    formatUsdMicros(run.totalUsdMicros),
    (run.additions || run.deletions) && `+${run.additions ?? 0} -${run.deletions ?? 0}`,
  ];
  return (
    <p className={`font-mono text-xs/5 wrap-anywhere text-fg-3 ${className}`}>
      {parts.filter(Boolean).join(" · ")}
    </p>
  );
}
