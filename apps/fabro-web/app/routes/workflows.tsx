/**
 * Workflows: every workflow the server finds on disk (the project's
 * `.fabro/workflows/*` and the user's `~/.fabro/workflows/*`), whether or not
 * it has run yet.
 */
import { Link } from "react-router";
import { RectangleStackIcon } from "@heroicons/react/24/outline";
import type { WorkflowListItem } from "@qltysh/fabro-api-client";

import { PageHead } from "../components/page-head";
import { TechnicalNote } from "../components/technical-line";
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
    <div className="max-w-6xl space-y-6">
      <PageHead title="Workflows" description="The ways of working Fabro knows. Each task follows one of them." />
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
    <div className="overflow-x-auto rounded-xl border border-line bg-panel">
      <table className="w-full text-left text-sm">
        <thead className="border-b border-line text-sm text-fg-3">
          <tr>
            <th className="px-4 py-2.5 font-medium">Workflow</th>
            <th className="hidden px-4 py-2.5 font-medium md:table-cell">Description</th>
            <th className="hidden px-4 py-2.5 font-medium sm:table-cell">Belongs to</th>
            <th className="px-4 py-2.5 text-right font-medium">Last used</th>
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
          className="touch-target text-base/6 font-medium text-fg hover:underline"
        >
          {workflow.name}
        </Link>
        <TechnicalNote>{workflow.slug}</TechnicalNote>
      </td>
      <td className="hidden max-w-xl px-4 py-3 text-fg-3 md:table-cell">
        <span className="line-clamp-2">{workflow.description ?? "—"}</span>
      </td>
      <td className="hidden px-4 py-3 whitespace-nowrap text-fg-3 sm:table-cell">
        {workflow.source === "user" ? "You" : "This project"}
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
