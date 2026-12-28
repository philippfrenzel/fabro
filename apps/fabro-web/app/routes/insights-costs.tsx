/**
 * Cost insights: what finished runs cost per workflow and size, with a
 * per-stage breakdown and a forecast for a new run.
 *
 * The size is the run's size bucket (XS..XL), the one the runs list shows.
 * The server groups finished runs by workflow and size; this page shows the
 * groups and reads the forecast off the matching group (median as the
 * expected cost, 80th percentile as the budget).
 */
import { Fragment, useMemo, useState } from "react";
import { ChevronDownIcon, ChevronRightIcon } from "@heroicons/react/20/solid";

import { EmptyState, ErrorState } from "../components/state";
import {
  KNOWN_SIZES,
  completionTokens,
  costShare,
  forecastFor,
  groupByWorkflow,
  promptTokens,
  type WorkflowInsights,
} from "../lib/cost-insights";
import { formatDurationMs, formatTokenCount, formatUsdMicros } from "../lib/format";
import { useCostInsights } from "../lib/queries";
import type { CostInsightGroup, CostStatistics, TokenCounts } from "@qltysh/fabro-api-client";

export function meta({}: any) {
  return [{ title: "Cost insights — Fabro" }];
}

export const handle = { wide: true, hideHeader: true };

const EMPTY_VALUE = "—";
const NO_SIZE = "__none__";

function usd(micros: number | null | undefined): string {
  return formatUsdMicros(micros) ?? EMPTY_VALUE;
}

function tokens(value: number): string {
  return formatTokenCount(value, { compactDecimal: true });
}

function sizeLabel(size: string | null | undefined): string {
  return size ?? "no size";
}

function TokenSplit({ counts }: { counts: TokenCounts }) {
  return (
    <span title="prompt (incl. cache) / output (incl. reasoning)">
      {tokens(promptTokens(counts))} / {tokens(completionTokens(counts))}
    </span>
  );
}

export default function InsightsCostsRoute() {
  const [workflowFilter, setWorkflowFilter] = useState<string | null>(null);
  const [includeFailed, setIncludeFailed] = useState(false);
  const insightsQuery = useCostInsights(null, includeFailed);
  const workflows = useMemo(() => groupByWorkflow(insightsQuery.data), [insightsQuery.data]);
  const shown = workflowFilter
    ? workflows.filter((workflow) => workflow.key === workflowFilter)
    : workflows;

  return (
    <div className="mx-auto max-w-6xl space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-fg">Cost insights</h1>
          <p className="mt-1 max-w-2xl text-sm text-fg-3">
            Tokens and cost of finished runs per workflow and size (XS to XL, as in the
            runs list), with the stages they spent them in. Pick the size you expect a
            new run to have to see what it will likely cost.
          </p>
        </div>
        <div className="flex items-center gap-4 text-sm">
          <label className="flex items-center gap-2 text-fg-3">
            Workflow
            <select
              className="rounded-md border border-line bg-panel px-2 py-1 text-fg"
              value={workflowFilter ?? ""}
              onChange={(event) => setWorkflowFilter(event.target.value || null)}
            >
              <option value="">All</option>
              {workflows.map((workflow) => (
                <option key={workflow.key} value={workflow.key}>
                  {workflow.name}
                </option>
              ))}
            </select>
          </label>
          <label className="flex items-center gap-2 text-fg-3">
            <input
              type="checkbox"
              checked={includeFailed}
              onChange={(event) => setIncludeFailed(event.target.checked)}
            />
            Include failed runs
          </label>
        </div>
      </div>

      {insightsQuery.error ? (
        <ErrorState title="Couldn't load cost insights" description="Refresh the page to try again." />
      ) : insightsQuery.isLoading && !insightsQuery.data ? (
        <div className="py-12 text-center text-sm text-fg-muted">Loading…</div>
      ) : workflows.length === 0 ? (
        <div className="py-12">
          <EmptyState
            title="No finished runs yet"
            description="Cost insights appear once runs have finished."
          />
        </div>
      ) : (
        <>
          <ForecastPanel workflows={workflows} />
          {shown.map((workflow) => (
            <WorkflowTable key={workflow.key} workflow={workflow} />
          ))}
        </>
      )}
    </div>
  );
}

function ForecastPanel({ workflows }: { workflows: WorkflowInsights[] }) {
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
    <section className="rounded-md border border-line bg-panel/60 p-4">
      <h2 className="text-sm font-semibold text-fg">Forecast a new run</h2>
      <div className="mt-3 flex flex-wrap items-center gap-3 text-sm">
        <select
          aria-label="Forecast workflow"
          className="rounded-md border border-line bg-panel px-2 py-1 text-fg"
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
          aria-label="Forecast size"
          className="rounded-md border border-line bg-panel px-2 py-1 text-fg"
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
          <Stat label="Expected cost (median)" value={usd(forecast.group.cost.median_usd_micros)} />
          <Stat label="Budget (80th percentile)" value={usd(forecast.group.cost.p80_usd_micros)} />
          <Stat
            label="Range"
            value={`${usd(forecast.group.cost.min_usd_micros)} – ${usd(forecast.group.cost.max_usd_micros)}`}
          />
          <Stat
            label="Typical duration"
            value={
              forecast.group.median_wall_time_ms != null
                ? formatDurationMs(forecast.group.median_wall_time_ms)
                : EMPTY_VALUE
            }
          />
          <p className="col-span-full text-xs text-fg-muted">
            {forecast.match === "exact"
              ? `Based on ${forecast.group.cost.count} priced ${sizeLabel(forecast.group.size)} run${forecast.group.cost.count === 1 ? "" : "s"} of ${forecast.group.workflow_name}.`
              : `No priced runs of this size yet: based on all ${forecast.group.cost.count} priced runs of ${forecast.group.workflow_name}, of every size.`}
            {forecast.group.cost.count < 3 ? " Few runs so far, so treat this as a rough guide." : ""}
          </p>
        </div>
      ) : (
        <p className="mt-4 text-sm text-fg-3">No priced runs of this workflow yet.</p>
      )}
    </section>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <div className="text-xs text-fg-muted">{label}</div>
      <div className="mt-1 font-mono text-base tabular-nums text-fg">{value}</div>
    </div>
  );
}

function WorkflowTable({ workflow }: { workflow: WorkflowInsights }) {
  const [open, setOpen] = useState<Set<string>>(() => new Set());
  const toggle = (key: string) =>
    setOpen((current) => {
      const next = new Set(current);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });

  return (
    <section>
      <h2 className="mb-3 text-sm font-semibold text-fg">{workflow.name}</h2>
      <div className="overflow-hidden rounded-md border border-line">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-line bg-panel/60 text-left text-xs font-medium text-fg-3">
              <th className="px-4 py-2.5 font-medium">Size</th>
              <th className="px-4 py-2.5 text-right font-medium">Runs</th>
              <th className="px-4 py-2.5 text-right font-medium">Median cost</th>
              <th className="px-4 py-2.5 text-right font-medium">P80</th>
              <th className="px-4 py-2.5 text-right font-medium">Mean</th>
              <th className="px-4 py-2.5 text-right font-medium">Tokens / run</th>
              <th className="px-4 py-2.5 text-right font-medium">Median duration</th>
            </tr>
          </thead>
          <tbody>
            {workflow.groups.map((group) => {
              const key = group.size ?? NO_SIZE;
              const expanded = open.has(key);
              return (
                <Fragment key={key}>
                  <tr
                    className="cursor-pointer border-b border-line last:border-b-0 hover:bg-overlay"
                    onClick={() => toggle(key)}
                  >
                    <td className="px-4 py-3 text-fg-2">
                      <span className="inline-flex items-center gap-1">
                        {expanded ? (
                          <ChevronDownIcon className="size-4 text-fg-muted" />
                        ) : (
                          <ChevronRightIcon className="size-4 text-fg-muted" />
                        )}
                        {sizeLabel(group.size)}
                      </span>
                    </td>
                    <td className="px-4 py-3 text-right font-mono text-xs tabular-nums text-fg-3">
                      {group.runs}
                      {group.priced_runs < group.runs ? (
                        <span className="text-fg-muted" title="Runs with a complete cost">
                          {" "}({group.priced_runs} priced)
                        </span>
                      ) : null}
                    </td>
                    <CostCells cost={group.cost} />
                    <td className="px-4 py-3 text-right font-mono text-xs tabular-nums text-fg-3">
                      <TokenSplit counts={group.mean_tokens} />
                    </td>
                    <td className="px-4 py-3 text-right font-mono text-xs text-fg-3">
                      {group.median_wall_time_ms != null
                        ? formatDurationMs(group.median_wall_time_ms)
                        : EMPTY_VALUE}
                    </td>
                  </tr>
                  {expanded ? (
                    <tr className="border-b border-line bg-page/40 last:border-b-0">
                      <td colSpan={7} className="px-4 py-3">
                        <StageTable group={group} />
                      </td>
                    </tr>
                  ) : null}
                </Fragment>
              );
            })}
          </tbody>
        </table>
      </div>
    </section>
  );
}

function CostCells({ cost }: { cost: CostStatistics | null | undefined }) {
  return (
    <>
      <td className="px-4 py-3 text-right font-mono text-xs text-fg-2">
        {usd(cost?.median_usd_micros)}
      </td>
      <td className="px-4 py-3 text-right font-mono text-xs text-fg-3">
        {usd(cost?.p80_usd_micros)}
      </td>
      <td className="px-4 py-3 text-right font-mono text-xs text-fg-3">
        {usd(cost?.mean_usd_micros)}
      </td>
    </>
  );
}

function StageTable({ group }: { group: CostInsightGroup }) {
  if (group.stages.length === 0) {
    return <p className="text-xs text-fg-muted">No stage used tokens.</p>;
  }
  return (
    <table className="w-full text-xs">
      <thead>
        <tr className="text-left text-fg-muted">
          <th className="py-1.5 pr-4 font-medium">Stage</th>
          <th className="py-1.5 pr-4 font-medium">Models</th>
          <th className="py-1.5 pr-4 text-right font-medium">Runs</th>
          <th className="py-1.5 pr-4 text-right font-medium">Visits / run</th>
          <th className="py-1.5 pr-4 text-right font-medium">Tokens / run</th>
          <th className="py-1.5 pr-4 text-right font-medium">Median cost</th>
          <th className="py-1.5 text-right font-medium">Share</th>
        </tr>
      </thead>
      <tbody>
        {group.stages.map((stage) => {
          // A stage's cost is per run that visited it; scale to the group's runs.
          const perGroupRun =
            stage.cost != null && group.runs > 0
              ? (stage.cost.mean_usd_micros * stage.runs) / group.runs
              : undefined;
          const share = costShare(perGroupRun, group.cost?.mean_usd_micros);
          return (
            <tr key={stage.node_id} className="border-t border-line/60">
              <td className="py-1.5 pr-4 text-fg-2">{stage.node_id}</td>
              <td className="py-1.5 pr-4 font-mono text-fg-3">
                {stage.models.length ? stage.models.join(", ") : EMPTY_VALUE}
              </td>
              <td className="py-1.5 pr-4 text-right font-mono tabular-nums text-fg-3">
                {stage.runs}/{group.runs}
              </td>
              <td className="py-1.5 pr-4 text-right font-mono tabular-nums text-fg-3">
                {stage.mean_visits.toFixed(1)}
              </td>
              <td className="py-1.5 pr-4 text-right font-mono tabular-nums text-fg-3">
                <TokenSplit counts={stage.mean_tokens} />
              </td>
              <td className="py-1.5 pr-4 text-right font-mono text-fg-3">
                {usd(stage.cost?.median_usd_micros)}
              </td>
              <td className="py-1.5 text-right font-mono tabular-nums text-fg-3">
                {share != null ? `${Math.round(share * 100)}%` : EMPTY_VALUE}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
