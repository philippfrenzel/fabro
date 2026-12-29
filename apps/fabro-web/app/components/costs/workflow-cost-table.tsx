/** What one workflow's finished tasks cost, by size and by step. */
import { Fragment, useState } from "react";
import { ChevronDownIcon, ChevronRightIcon } from "@heroicons/react/20/solid";
import type { CostInsightGroup, CostStatistics, TokenCounts } from "@qltysh/fabro-api-client";

import { completionTokens, costShare, promptTokens, type WorkflowInsights } from "../../lib/cost-insights";
import { formatDurationMs } from "../../lib/format";
import { stepLabel } from "../../lib/step-label";
import { EMPTY_VALUE, sizeLabel, tokens, usd } from "./format";

const NO_SIZE = "__none__";

function TokenSplit({ counts }: { counts: TokenCounts }) {
  return (
    <span title="prompt (incl. cache) / output (incl. reasoning)">
      {tokens(promptTokens(counts))} / {tokens(completionTokens(counts))}
    </span>
  );
}

/** One row per size, opening into the steps that spent the money. */
export function WorkflowCostTable({ workflow }: { workflow: WorkflowInsights }) {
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
      <h2 className="mb-3 text-base font-semibold text-fg">{workflow.name}</h2>
      <div className="overflow-x-auto rounded-xl border border-line">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-line text-left text-sm font-medium text-fg-3">
              <th className="px-4 py-2.5 font-medium">Size</th>
              <th className="px-4 py-2.5 text-right font-medium">Tasks</th>
              <th className="px-4 py-2.5 text-right font-medium">Usual cost</th>
              <th className="px-4 py-2.5 text-right font-medium">At most, mostly</th>
              <th className="px-4 py-2.5 text-right font-medium">Average</th>
              <th className="px-4 py-2.5 text-right font-medium">Tokens per task</th>
              <th className="px-4 py-2.5 text-right font-medium">Usual time</th>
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
                    <td className="px-4 py-3 text-right text-sm tabular-nums text-fg-3">
                      {group.runs}
                      {group.priced_runs < group.runs ? (
                        <span className="text-fg-muted" title="Tasks with a known cost">
                          {" "}({group.priced_runs} with a cost)
                        </span>
                      ) : null}
                    </td>
                    <CostCells cost={group.cost} />
                    <td className="px-4 py-3 text-right text-sm tabular-nums text-fg-3">
                      <TokenSplit counts={group.mean_tokens} />
                    </td>
                    <td className="px-4 py-3 text-right text-xs text-fg-3">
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
      <td className="px-4 py-3 text-right text-xs text-fg-2">
        {usd(cost?.median_usd_micros)}
      </td>
      <td className="px-4 py-3 text-right text-xs text-fg-3">
        {usd(cost?.p80_usd_micros)}
      </td>
      <td className="px-4 py-3 text-right text-xs text-fg-3">
        {usd(cost?.mean_usd_micros)}
      </td>
    </>
  );
}

function StageTable({ group }: { group: CostInsightGroup }) {
  if (group.stages.length === 0) {
    return <p className="text-xs text-fg-muted">No step used AI.</p>;
  }
  return (
    <table className="w-full text-sm">
      <thead>
        <tr className="text-left text-fg-muted">
          <th className="py-1.5 pr-4 font-medium">Step</th>
          <th className="py-1.5 pr-4 font-medium">Models</th>
          <th className="py-1.5 pr-4 text-right font-medium">Tasks</th>
          <th className="py-1.5 pr-4 text-right font-medium">Times per task</th>
          <th className="py-1.5 pr-4 text-right font-medium">Tokens per task</th>
          <th className="py-1.5 pr-4 text-right font-medium">Usual cost</th>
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
              <td className="py-1.5 pr-4 text-fg-2">{stepLabel(stage.node_id)}</td>
              <td className="py-1.5 pr-4 text-fg-3">
                {stage.models.length ? stage.models.join(", ") : EMPTY_VALUE}
              </td>
              <td className="py-1.5 pr-4 text-right tabular-nums text-fg-3">
                {stage.runs}/{group.runs}
              </td>
              <td className="py-1.5 pr-4 text-right tabular-nums text-fg-3">
                {stage.mean_visits.toFixed(1)}
              </td>
              <td className="py-1.5 pr-4 text-right tabular-nums text-fg-3">
                <TokenSplit counts={stage.mean_tokens} />
              </td>
              <td className="py-1.5 pr-4 text-right text-fg-3">
                {usd(stage.cost?.median_usd_micros)}
              </td>
              <td className="py-1.5 text-right tabular-nums text-fg-3">
                {share != null ? `${Math.round(share * 100)}%` : EMPTY_VALUE}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
