/** The forecast on the costs page. */
import { useMemo, useState } from "react";

import { KNOWN_SIZES, forecastFor, type WorkflowInsights } from "../../lib/cost-insights";
import { formatDurationMs } from "../../lib/format";
import { EMPTY_VALUE, SELECT_CLASS, sizeLabel, usd } from "./format";

/** What a new task will likely cost, read off finished ones of the same size. */
export function ForecastPanel({ workflows }: { workflows: WorkflowInsights[] }) {
  const [workflowKey, setWorkflowKey] = useState(workflows[0]?.key ?? "");
  const [size, setSize] = useState<string>("M");
  const workflow = workflows.find((entry) => entry.key === workflowKey) ?? workflows[0];
  const forecast = forecastFor(workflow, size);
  const sizes = useMemo(() => {
    const extra = (workflow?.groups ?? [])
      .map((group) => group.size)
      .filter((value): value is string => !!value && !KNOWN_SIZES.includes(value as never));
    return [...KNOWN_SIZES, ...extra];
  }, [workflow]);

  return (
    <section className="rounded-2xl bg-tint-sand p-5 sm:p-6">
      <h2 className="text-xl/7 font-semibold text-fg">What will a new task cost?</h2>
      <div className="mt-4 flex flex-wrap items-center gap-3 text-sm">
        <select
          aria-label="Workflow of the task"
          className={SELECT_CLASS}
          value={workflow?.key ?? ""}
          onChange={(event) => setWorkflowKey(event.target.value)}
        >
          {workflows.map((entry) => (
            <option key={entry.key} value={entry.key}>
              {entry.name}
            </option>
          ))}
        </select>
        <select
          aria-label="Size of the task"
          className={SELECT_CLASS}
          value={size}
          onChange={(event) => setSize(event.target.value)}
        >
          {sizes.map((value) => (
            <option key={value} value={value}>
              {value}
            </option>
          ))}
        </select>
      </div>
      {forecast?.group.cost ? (
        <div className="mt-4 grid grid-cols-2 gap-4 sm:grid-cols-4">
          <Stat label="Most likely" value={usd(forecast.group.cost.median_usd_micros)} />
          <Stat label="To be safe" value={usd(forecast.group.cost.p80_usd_micros)} />
          <Stat
            label="Cheapest and dearest so far"
            value={`${usd(forecast.group.cost.min_usd_micros)} – ${usd(forecast.group.cost.max_usd_micros)}`}
          />
          <Stat
            label="Usually takes"
            value={
              forecast.group.median_wall_time_ms != null
                ? formatDurationMs(forecast.group.median_wall_time_ms)
                : EMPTY_VALUE
            }
          />
          <p className="col-span-full text-sm text-fg-2">
            {forecast.match === "exact"
              ? `Based on ${forecast.group.cost.count} finished task${forecast.group.cost.count === 1 ? "" : "s"} of “${forecast.group.workflow_name}” in size ${sizeLabel(forecast.group.size)}.`
              : `No finished task of this size yet, so this is based on all ${forecast.group.cost.count} tasks of “${forecast.group.workflow_name}”, of every size.`}
            {forecast.group.cost.count < 3 ? " Few tasks so far, so treat this as a rough guide." : ""}
          </p>
        </div>
      ) : (
        <p className="mt-4 text-sm text-fg-3">No finished task of this workflow yet.</p>
      )}
    </section>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <div className="text-sm text-tint-sand-ink">{label}</div>
      <div className="mt-1 text-lg font-semibold tabular-nums text-fg">{value}</div>
    </div>
  );
}
