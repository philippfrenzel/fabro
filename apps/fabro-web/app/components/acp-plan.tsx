import { ArrowPathIcon, CheckCircleIcon } from "@heroicons/react/24/solid";
import { AcpPlanEntryPriority, AcpPlanEntryStatus } from "@qltysh/fabro-api-client";
import type { AcpPlanEntry } from "@qltysh/fabro-api-client";

const STATUS_LABEL: Record<AcpPlanEntryStatus, string> = {
  [AcpPlanEntryStatus.PENDING]:     "Pending",
  [AcpPlanEntryStatus.IN_PROGRESS]: "In progress",
  [AcpPlanEntryStatus.COMPLETED]:   "Completed",
};

const PRIORITY_LABEL: Record<AcpPlanEntryPriority, string> = {
  [AcpPlanEntryPriority.HIGH]:   "High priority",
  [AcpPlanEntryPriority.MEDIUM]: "Medium priority",
  [AcpPlanEntryPriority.LOW]:    "Low priority",
};

/** How many of a plan's entries the agent reports completed. */
export function countCompletedPlanEntries(plan: readonly AcpPlanEntry[]): number {
  return plan.filter((entry) => entry.status === AcpPlanEntryStatus.COMPLETED).length;
}

/**
 * An ACP agent's current plan, in the order the agent reported it. Each
 * entry's status and priority are written out beside their icon, so neither
 * is carried by color alone; an entry that supplied neither shows only its
 * text. The plan is replaced whole on every report, so an entry has no
 * identity beyond its position.
 */
export function AcpPlanList({ plan }: { plan: readonly AcpPlanEntry[] }) {
  return (
    <ol className="space-y-1.5">
      {plan.map((entry, index) => (
        <AcpPlanRow key={index} entry={entry} />
      ))}
    </ol>
  );
}

function AcpPlanRow({ entry }: { entry: AcpPlanEntry }) {
  const done = entry.status === AcpPlanEntryStatus.COMPLETED;
  const meta = [
    entry.status ? STATUS_LABEL[entry.status] : null,
    entry.priority ? PRIORITY_LABEL[entry.priority] : null,
  ].filter((label): label is string => label != null);
  return (
    <li className="flex items-start gap-1.5">
      <PlanStatusIcon status={entry.status} />
      <div className="min-w-0">
        <p className={`text-xs break-words ${done ? "text-fg-muted line-through" : "text-fg-2"}`}>
          {entry.content}
        </p>
        {meta.length > 0 && <p className="text-[11px] text-fg-muted">{meta.join(" · ")}</p>}
      </div>
    </li>
  );
}

/** Decorative: the status is the text under the entry. */
function PlanStatusIcon({ status }: { status: AcpPlanEntryStatus | undefined }) {
  const className = "mt-0.5 size-3.5 shrink-0";
  if (status === AcpPlanEntryStatus.COMPLETED) {
    return <CheckCircleIcon className={`${className} text-mint`} aria-hidden="true" />;
  }
  if (status === AcpPlanEntryStatus.IN_PROGRESS) {
    return (
      <ArrowPathIcon
        className={`${className} text-teal-500 motion-safe:animate-spin`}
        aria-hidden="true"
      />
    );
  }
  return (
    <span
      className={`${className} inline-block rounded-full border border-current text-fg-muted`}
      aria-hidden="true"
    />
  );
}
