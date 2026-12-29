/** Where the money went, one bar per workflow, largest first. */
import type { WorkflowSpending } from "../../lib/cost-insights";
import { usd } from "./format";

export function SpendingBars({ spending }: { spending: readonly WorkflowSpending[] }) {
  const most = Math.max(...spending.map((entry) => entry.usdMicros), 1);
  return (
    <section aria-labelledby="spending">
      <h2 id="spending" className="mb-4 text-xl/7 font-semibold text-fg">By workflow</h2>
      <dl className="space-y-3.5">
        {spending.map((entry) => (
          <div
            key={entry.key}
            className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-6 gap-y-1 sm:grid-cols-[11rem_minmax(0,1fr)_6rem]"
          >
            <dt className="truncate text-base/6 text-fg" title={entry.name}>{entry.name}</dt>
            <dd aria-hidden="true" className="max-sm:order-last max-sm:col-span-2">
              <div
                className="h-7.5 min-w-1.5 rounded-lg bg-brand-mark max-sm:h-3"
                style={{ width: `${(entry.usdMicros / most) * 100}%` }}
              />
            </dd>
            <dd className="text-right text-base/6 font-medium tabular-nums text-fg">{usd(entry.usdMicros)}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}
