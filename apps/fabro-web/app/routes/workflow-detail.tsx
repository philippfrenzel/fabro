/**
 * One workflow from the server's workflow catalog: its description, how to
 * start it, its graph or metro map, its stages with the prompts and skills
 * they use, and its recent runs.
 */
import { Link } from "react-router";
import type { Run } from "@qltysh/fabro-api-client";

import { PageHead } from "../components/page-head";
import { StatusTag } from "../components/status-tag";
import { EmptyState, ErrorState, LoadingState } from "../components/state";
import { CopyButton } from "../components/ui";
import { WorkflowPlan } from "../components/workflow-plan";
import { WorkflowStages } from "../components/workflow-stages";
import { mapRunToRunItem } from "../data/runs";
import { useDocumentTitle } from "../hooks/effects";
import { formatAbsoluteTs, formatRelativeTime } from "../lib/format";
import { useWorkflow, useWorkflowRuns } from "../lib/queries";

const BACK = { to: "/workflows", label: "All workflows" };

export const handle = { wide: true, hideHeader: true, ownsTitle: true };

export default function WorkflowDetailRoute({ params }: { params: { name?: string } }) {
  const name = params.name;
  const workflowQuery = useWorkflow(name);
  const workflow = workflowQuery.data;
  useDocumentTitle(`${workflow?.name ?? "Workflow"} — Fabro`);

  // A 404 arrives as null rather than as an error.
  if (workflowQuery.error || workflow === null) {
    return (
      <div className="max-w-6xl space-y-10">
        <PageHead title="Workflow" back={BACK} />
        <ErrorState
          title={workflow === null ? "Workflow not found" : "Couldn't load the workflow"}
          description={
            workflow === null
              ? `No workflow named “${name ?? ""}” is in this server's catalog.`
              : "Something went wrong while loading this workflow."
          }
          onRetry={workflow === null ? undefined : () => void workflowQuery.mutate()}
        />
      </div>
    );
  }
  if (!workflow) {
    return (
      <div className="max-w-6xl space-y-10">
        <PageHead title="Workflow" back={BACK} />
        <LoadingState label="Loading workflow…" />
      </div>
    );
  }

  const command = `fabro run ${workflow.slug}`;
  return (
    <div className="max-w-6xl space-y-10">
      <PageHead title={workflow.name} description={workflow.description} back={BACK} />
      <div>
        <dl className="grid max-w-3xl grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
          <dt className="text-fg-3">File</dt>
          <dd className="truncate font-mono text-xs/5 text-fg-2" title={workflow.filename}>
            {workflow.filename}
          </dd>
          <dt className="text-fg-3">Start it with</dt>
          <dd className="flex items-center gap-2 font-mono text-xs/5 text-fg-2">
            <span>{command}</span>
            <CopyButton value={command} label="Copy command" />
          </dd>
        </dl>
      </div>

      <WorkflowPlan name={workflow.slug} source={workflow.graph} />

      <WorkflowStages name={workflow.slug} />

      <section className="space-y-2">
        <h2 className="text-xl/7 font-semibold text-fg">Recent tasks</h2>
        <WorkflowRuns name={workflow.slug} />
      </section>
    </div>
  );
}

function WorkflowRuns({ name }: { name: string }) {
  const runsQuery = useWorkflowRuns(name);
  if (runsQuery.error) {
    return <ErrorState title="Couldn't load the tasks" onRetry={() => void runsQuery.mutate()} />;
  }
  if (runsQuery.data === undefined) {
    return <LoadingState label="Loading tasks…" />;
  }
  const runs = runsQuery.data?.data ?? [];
  if (runs.length === 0) {
    return (
      <EmptyState
        title="Not used yet"
        description="Tasks that follow this workflow show up here."
      />
    );
  }
  return (
    <div className="divide-y divide-line overflow-hidden rounded-xl border border-line bg-panel">
      {runs.map((run) => (
        <RunRow key={run.id} run={run} />
      ))}
    </div>
  );
}

function RunRow({ run }: { run: Run }) {
  const createdAt = run.timestamps.created_at;
  return (
    <Link
      to={`/runs/${encodeURIComponent(run.id)}`}
      className="flex items-center justify-between gap-4 px-4 py-3 text-base/6 transition-colors hover:bg-overlay"
    >
      <span className="min-w-0 truncate font-medium text-fg">{run.title}</span>
      <span className="flex shrink-0 items-center gap-3 text-fg-3">
        <StatusTag status={mapRunToRunItem(run).column ?? "pending"} />
        <span className="text-sm max-sm:hidden" title={formatAbsoluteTs(createdAt)}>{formatRelativeTime(createdAt)}</span>
      </span>
    </Link>
  );
}
