/**
 * Workflows: every workflow the server finds on disk (the project's
 * `.fabro/workflows/*` and the user's `~/.fabro/workflows/*`), whether or not
 * it has run yet.
 */
import { Link } from "react-router";
import { RectangleStackIcon } from "@heroicons/react/24/outline";
import type { WorkflowListItem } from "@qltysh/fabro-api-client";

import { Badge } from "../components/settings-panel";
import { EmptyState, ErrorState, LoadingState } from "../components/state";
import { formatAbsoluteTs, formatRelativeTime } from "../lib/format";
import { useWorkflows } from "../lib/queries";

export function meta({}: any) {
  return [{ title: "Workflows — Fabro" }];
}

export const handle = { wide: true, hideHeader: true };

export default function WorkflowsRoute() {
  const query = useWorkflows();
  const workflows = query.data?.data ?? [];

  return (
    <div className="mx-auto max-w-6xl space-y-6">
      <div>
        <h1 className="text-xl font-semibold tracking-tight text-fg">Workflows</h1>
        <p className="mt-1 max-w-2xl text-sm text-fg-3">
          The workflows in this server&apos;s project (<code>.fabro/workflows</code>) and in
          your <code>~/.fabro/workflows</code>, including ones that have never run.
        </p>
      </div>
      {query.error ? (
        <ErrorState
          title="Couldn't load workflows"
          description="The server could not list its workflows."
          onRetry={() => void query.mutate()}
        />
      ) : query.data === undefined ? (
        <LoadingState label="Loading workflows…" />
      ) : workflows.length === 0 ? (
        <EmptyState
          icon={RectangleStackIcon}
          title="No workflows found"
          description="Add a directory with a workflow.toml under .fabro/workflows in the server's project, or under ~/.fabro/workflows."
        />
      ) : (
        <WorkflowTable workflows={workflows} />
      )}
    </div>
  );
}

export function WorkflowTable({ workflows }: { workflows: WorkflowListItem[] }) {
  return (
    <div className="overflow-x-auto rounded-md border border-line bg-panel">
      <table className="w-full text-left text-sm">
        <thead className="border-b border-line text-xs text-fg-muted">
          <tr>
            <th className="px-4 py-2.5 font-medium">Workflow</th>
            <th className="hidden px-4 py-2.5 font-medium md:table-cell">Description</th>
            <th className="hidden px-4 py-2.5 font-medium sm:table-cell">Source</th>
            <th className="px-4 py-2.5 text-right font-medium">Last run</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-line">
          {workflows.map((workflow) => (
            <WorkflowRow key={workflow.slug} workflow={workflow} />
          ))}
        </tbody>
      </table>
    </div>
  );
}

function WorkflowRow({ workflow }: { workflow: WorkflowListItem }) {
  const ranAt = workflow.last_run?.ran_at ?? null;
  return (
    <tr className="align-top transition-colors hover:bg-overlay">
      <td className="px-4 py-3">
        <Link
          to={`/workflows/${encodeURIComponent(workflow.slug)}`}
          className="font-medium text-fg hover:text-teal-500"
        >
          {workflow.name}
        </Link>
        {workflow.name !== workflow.slug ? (
          <div className="mt-0.5 font-mono text-xs text-fg-muted break-all">{workflow.slug}</div>
        ) : null}
      </td>
      <td className="hidden max-w-xl px-4 py-3 text-fg-3 md:table-cell">
        <span className="line-clamp-2">{workflow.description ?? "—"}</span>
      </td>
      <td className="hidden px-4 py-3 sm:table-cell">
        <Badge>{workflow.source === "user" ? "user" : "project"}</Badge>
      </td>
      <td className="px-4 py-3 text-right text-fg-3 whitespace-nowrap">
        {ranAt ? (
          <span title={formatAbsoluteTs(ranAt)}>{formatRelativeTime(ranAt)}</span>
        ) : (
          <span className="text-fg-muted">never</span>
        )}
      </td>
    </tr>
  );
}
