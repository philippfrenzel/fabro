/**
 * Costs: what finished tasks cost so far, per workflow, with a forecast for a
 * new one and a breakdown by size and step.
 *
 * The size is the task's size bucket (XS to XL). The server groups finished
 * tasks by workflow and size; this page adds the groups up and reads the
 * forecast off the matching one (median as the expected cost, 80th percentile
 * as the budget).
 */
import { useMemo, useState } from "react";

import { SELECT_CLASS, usd } from "../components/costs/format";
import { ForecastPanel } from "../components/costs/forecast-panel";
import { SpendingBars } from "../components/costs/spending-bars";
import { WorkflowCostTable } from "../components/costs/workflow-cost-table";
import { PageHead } from "../components/page-head";
import { EmptyState, ErrorState, LoadingState } from "../components/state";
import { ToggleSwitch } from "../components/toggle-switch";
import { groupByWorkflow, spendingByWorkflow, spendingSentence } from "../lib/cost-insights";
import { useCostInsights } from "../lib/queries";

export function meta({}: any) {
  return [{ title: "Costs — Fabro" }];
}

export const handle = { wide: true, hideHeader: true };

export default function InsightsCostsRoute() {
  const [workflowFilter, setWorkflowFilter] = useState<string | null>(null);
  const [includeFailed, setIncludeFailed] = useState(false);
  const insightsQuery = useCostInsights(null, includeFailed);
  const workflows = useMemo(() => groupByWorkflow(insightsQuery.data), [insightsQuery.data]);
  const shown = workflowFilter
    ? workflows.filter((workflow) => workflow.key === workflowFilter)
    : workflows;
  const spending = useMemo(() => spendingByWorkflow(workflows), [workflows]);
  const total = spending.reduce((sum, entry) => sum + entry.usdMicros, 0);

  return (
    <div className="space-y-12 pt-2">
      <PageHead
        title={total > 0 ? `${usd(total)} so far` : "Costs"}
        description={total > 0 ? spendingSentence(spending) : "What Fabro’s work costs, once tasks are finished."}
        actions={
          <label className="flex min-h-11 items-center gap-3 text-sm font-medium text-tint-sky-ink">
            <ToggleSwitch checked={includeFailed} onChange={setIncludeFailed} label="Count tasks that didn’t work out" />
            <span aria-hidden="true">Count tasks that didn’t work out</span>
          </label>
        }
      />
      {insightsQuery.error ? (
        <ErrorState
          title="Couldn't load the costs"
          description="Fabro didn't answer."
          onRetry={() => void insightsQuery.mutate()}
        />
      ) : insightsQuery.isLoading && !insightsQuery.data ? (
        <LoadingState label="Loading costs…" />
      ) : workflows.length === 0 ? (
        <EmptyState title="No costs yet" description="They show up here once the first task is finished." />
      ) : (
        <>
          {total > 0 && <SpendingBars spending={spending} />}
          <ForecastPanel workflows={workflows} />
          <section aria-labelledby="by-size" className="space-y-6">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <h2 id="by-size" className="text-xl/7 font-semibold text-fg">In detail</h2>
              {workflows.length > 1 && (
                <select
                  aria-label="Workflow to show"
                  className={SELECT_CLASS}
                  value={workflowFilter ?? ""}
                  onChange={(event) => setWorkflowFilter(event.target.value || null)}
                >
                  <option value="">All workflows</option>
                  {workflows.map((workflow) => (
                    <option key={workflow.key} value={workflow.key}>{workflow.name}</option>
                  ))}
                </select>
              )}
            </div>
            {shown.map((workflow) => (
              <WorkflowCostTable key={workflow.key} workflow={workflow} />
            ))}
          </section>
        </>
      )}
    </div>
  );
}
