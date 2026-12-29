/**
 * One workflow from the server's workflow catalog: its description, how to
 * start it, its graph or metro map, its stages with the prompts and skills
 * they use, and its recent runs.
 */
import { Link } from "react-router";
import { ChevronLeftIcon } from "@heroicons/react/20/solid";
import type { Run } from "@qltysh/fabro-api-client";

import { Badge } from "../components/settings-panel";
import { EmptyState, ErrorState, LoadingState } from "../components/state";
import { CopyButton } from "../components/ui";
import { WorkflowPlan } from "../components/workflow-plan";
import { WorkflowStages } from "../components/workflow-stages";
import { useDocumentTitle } from "../hooks/effects";
import { formatAbsoluteTs, formatRelativeTime } from "../lib/format";
import { useWorkflow, useWorkflowRuns } from "../lib/queries";

export const handle = { wide: true, hideHeader: true, ownsTitle: true };

export default function WorkflowDetailRoute({ params }: { params: { name?: string } }) {
  const name = params.name;
  const workflowQuery = useWorkflow(name);
  const workflow = workflowQuery.data;
  useDocumentTitle(`${workflow?.name ?? "Workflow"} — Fabro`);

  // A 404 arrives as null rather than as an error.
  if (workflowQuery.error || workflow === null) {
    return (
      <div className="mx-auto max-w-6xl space-y-6">
        <BackLink />
        <h1 className="sr-only">Workflow {name}</h1>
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
      <div className="mx-auto max-w-6xl space-y-6">
        <BackLink />
        <LoadingState label="Loading workflow…" />
      </div>
    );
  }

  const command = `fabro run ${workflow.slug}`;
  return (
    <div className="mx-auto max-w-6xl space-y-6">
      <BackLink />
      <div className="space-y-2">
        <div className="flex flex-wrap items-center gap-2">
          <h1 className="text-xl font-semibold tracking-tight text-fg">{workflow.name}</h1>
          <Badge>{workflow.source === "user" ? "user" : "project"}</Badge>
        </div>
        {workflow.description ? (
          <p className="max-w-3xl text-sm text-fg-3">{workflow.description}</p>
        ) : null}
        <dl className="grid max-w-3xl grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
          <dt className="text-fg-muted">Graph</dt>
          <dd className="truncate font-mono text-xs/5 text-fg-2" title={workflow.filename}>
            {workflow.filename}
          </dd>
          <dt className="text-fg-muted">Start</dt>
          <dd className="flex items-center gap-2 font-mono text-xs/5 text-fg-2">
            <span>{command}</span>
            <CopyButton value={command} label="Copy command" />
          </dd>
        </dl>
      </div>

      <WorkflowPlan name={workflow.slug} source={workflow.graph} />

      <WorkflowStages name={workflow.slug} />

      <section className="space-y-2">
        <h2 className="text-sm font-semibold text-fg">Recent runs</h2>
        <WorkflowRuns name={workflow.slug} />
      </section>
    </div>
  );
}

function BackLink() {
  return (
    <Link
      to="/workflows"
      className="inline-flex items-center gap-1 text-sm text-fg-3 hover:text-fg"
    >
      <ChevronLeftIcon className="size-4" aria-hidden="true" />
      Workflows
    </Link>
  );
}

function WorkflowRuns({ name }: { name: string }) {
  const runsQuery = useWorkflowRuns(name);
  if (runsQuery.error) {
    return <ErrorState title="Couldn't load runs" onRetry={() => void runsQuery.mutate()} />;
  }
  if (runsQuery.data === undefined) {
    return <LoadingState label="Loading runs…" />;
  }
  const runs = runsQuery.data?.data ?? [];
  if (runs.length === 0) {
    return (
      <EmptyState
        title="Not run yet"
        description="Runs of this workflow show up here once it has been started."
      />
    );
  }
  return (
    <div className="divide-y divide-line overflow-hidden rounded-md border border-line bg-panel">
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
      className="flex items-center justify-between gap-4 px-4 py-3 text-sm transition-colors hover:bg-overlay"
    >
      <span className="min-w-0 truncate text-fg">{run.title}</span>
      <span className="flex shrink-0 items-center gap-3 text-fg-3">
        <Badge>{run.lifecycle.status.kind}</Badge>
        <span title={formatAbsoluteTs(createdAt)}>{formatRelativeTime(createdAt)}</span>
      </span>
    </Link>
  );
}
