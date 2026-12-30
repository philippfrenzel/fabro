import type { SystemResourceHold, SystemResourceKind } from "@qltysh/fabro-api-client";
import { PauseCircleIcon } from "@heroicons/react/24/outline";

const RESOURCE_NAMES: Record<SystemResourceKind, string> = {
  cpu:    "The processor",
  memory: "Memory",
  disk:   "The disk",
};

/** One reached limit as a sentence, e.g. "Memory is at 92%, the limit is 85%." */
function describeHold(hold: SystemResourceHold): string {
  return `${RESOURCE_NAMES[hold.resource]} is at ${Math.round(hold.used_percent)}%, the limit is ${hold.limit_percent}%.`;
}

/**
 * Says why new tasks don't start: the server reached one of its resource
 * limits. Renders nothing while tasks may start.
 */
export function ResourceHoldNotice({ holds }: { holds: SystemResourceHold[] | undefined }) {
  if (!holds?.length) return null;
  return (
    <div
      role="status"
      className="flex items-start gap-3 rounded-xl border border-line bg-panel/40 px-4 py-3 text-sm"
    >
      <PauseCircleIcon className="mt-0.5 size-5 shrink-0 text-fg-3" aria-hidden="true" />
      <div>
        <p className="font-medium text-fg">New tasks wait until the server has room again.</p>
        <p className="mt-0.5 text-fg-3">
          {holds.map(describeHold).join(" ")} Tasks already at work carry on.
        </p>
      </div>
    </div>
  );
}
