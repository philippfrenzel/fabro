import { Fragment, type ReactNode } from "react";
import {
  ArrowPathIcon,
  CheckIcon,
  ClockIcon,
  FolderIcon,
  RectangleStackIcon,
  SignalIcon,
} from "@heroicons/react/20/solid";

import { EditableRunTitle } from "../../components/editable-run-title";
import { GitPullRequestIcon } from "../../components/icons";
import { BackLink, PageHeadSlot } from "../../components/page-head";
import { SizeChip } from "../../components/size-chip";
import {
  HoverCard,
  PopoverHeader,
  PopoverRow,
  PopoverRows,
  PRIMARY_BUTTON_CLASS,
  SECONDARY_BUTTON_CLASS,
  Tooltip,
} from "../../components/ui";
import type {
  PullRequestDetails,
  RepositoryRef,
  RunLifecycle,
  RunTiming,
  WorkflowRef,
} from "@qltysh/fabro-api-client";
import type { Run } from "../../data/runs";
import {
  formatAbsoluteTs,
  formatDurationMs,
  formatRelativeTime,
} from "../../lib/format";
import { useTechnicalDetails } from "../../hooks/use-appearance";
import { taskSentence } from "../../lib/task-sentence";
import { useRunPullRequest } from "../../lib/queries";
import { sandboxRuntime } from "../../lib/run-sandbox-lifecycle";
import { ActionsMenu, type ActionsMenuProps } from "./actions";
import type { RunDetailRun } from "./model";

export interface RunDetailHeaderActions {
  approval: {
    visible: boolean;
    pending: boolean;
    onApprove: () => void;
  };
  menu: ActionsMenuProps;
  askTrigger: ReactNode;
}

/** The task's name, where it stands and what can be done with it, in the band. */
export function RunDetailHeader({
  runId,
  run,
  summary,
  now,
  actions,
  children,
}: {
  runId: string;
  run: RunDetailRun;
  summary: Run;
  now: number;
  actions: RunDetailHeaderActions;
  /** What follows inside the band: the question waiting for an answer, the tabs. */
  children?: ReactNode;
}) {
  const technical = useTechnicalDetails();

  return (
    <PageHeadSlot>
      <BackLink to="/runs">All tasks</BackLink>
      <div className="flex flex-wrap items-start justify-between gap-x-8 gap-y-4">
        <div className="min-w-0 flex-1 basis-full sm:basis-0">
          <EditableRunTitle runId={runId} title={run.title} />
          <p role="status" className="mt-1 text-base/6 text-tint-sky-ink">{taskSentence(run, now)}</p>
          {technical && <TechnicalChips run={run} summary={summary} now={now} />}
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          {actions.approval.visible && (
            <button
              type="button"
              onClick={actions.approval.onApprove}
              disabled={actions.approval.pending}
              className={PRIMARY_BUTTON_CLASS}
            >
              {actions.approval.pending ? (
                <ArrowPathIcon className="size-5 animate-spin" aria-hidden="true" />
              ) : (
                <CheckIcon className="size-5" aria-hidden="true" />
              )}
              {actions.approval.pending ? "Starting…" : "Let it start"}
            </button>
          )}
          {run.pullRequestUrl && run.number != null && (
            <HoverCard content={<PullRequestPopover runId={runId} />}>
              <a
                href={run.pullRequestUrl}
                target="_blank"
                rel="noopener noreferrer"
                className={SECONDARY_BUTTON_CLASS}
              >
                <GitPullRequestIcon className="size-5 text-mint" />
                Pull request #{run.number}
              </a>
            </HoverCard>
          )}
          {actions.askTrigger}
          <ActionsMenu {...actions.menu} />
        </div>
      </div>
      {children}
    </PageHeadSlot>
  );
}

/** Repository, workflow, timings and size, for people who asked for them. */
function TechnicalChips({
  run,
  summary,
  now,
}: {
  run: RunDetailRun;
  summary: Run;
  now: number;
}) {
  return (
    <div className="mt-2 flex flex-wrap items-center gap-x-5 gap-y-2 text-sm text-tint-sky-ink">
      <HoverCard content={<StatusPopover lifecycle={summary.lifecycle} />}>
        <span className="font-mono text-xs">{summary.id.slice(0, 8)} {summary.lifecycle.status.kind}</span>
      </HoverCard>
      {summary.repository && (
        <HoverCard
          content={
            <RepositoryPopover
              repository={summary.repository}
              cloneBranch={sandboxRuntime(summary.sandbox)?.clone_branch}
            />
          }
        >
          <span className="flex items-center gap-1.5 font-mono text-xs">
            <FolderIcon className="size-3.5" aria-hidden="true" />
            {run.repo}
          </span>
        </HoverCard>
      )}
      <HoverCard content={<WorkflowPopover workflow={summary.workflow} labels={summary.labels} />}>
        <span className="flex items-center gap-1.5 font-mono text-xs">
          <RectangleStackIcon className="size-3.5" aria-hidden="true" />
          {run.workflow}
        </span>
      </HoverCard>
      {run.elapsed && summary.timing && (
        <HoverCard
          content={
            <DurationPopover
              timing={summary.timing}
              createdAt={summary.timestamps.created_at}
              completedAt={summary.timestamps.completed_at}
              now={now}
            />
          }
        >
          <span className="flex items-center gap-1.5 font-mono text-xs">
            <ClockIcon className="size-3.5" aria-hidden="true" />
            {run.elapsed}
          </span>
        </HoverCard>
      )}
      {run.lastEventAt && (
        <Tooltip label={`Last event ${formatAbsoluteTs(run.lastEventAt)}`}>
          <span className="flex items-center gap-1.5 font-mono text-xs">
            <SignalIcon className="size-3.5" aria-hidden="true" />
            {formatRelativeTime(run.lastEventAt, now)}
          </span>
        </Tooltip>
      )}
      <SizeChip size={summary.size} totalUsdMicros={summary.usage.cost?.usd_micros} />
    </div>
  );
}

function humanizeFailureReason(reason: string): string {
  const spaced = reason.replace(/_/g, " ");
  return spaced.charAt(0).toUpperCase() + spaced.slice(1);
}

function StatusPopover({ lifecycle }: { lifecycle: RunLifecycle }) {
  const status = lifecycle.status;
  return (
    <>
      <PopoverHeader>Status</PopoverHeader>
      <PopoverRows>
        <PopoverRow label="Recorded as">{status.kind}</PopoverRow>
        {status.kind === "failed" && (
          <PopoverRow label="Reason">{humanizeFailureReason(status.reason)}</PopoverRow>
        )}
        {lifecycle.error && (
          <PopoverRow label="Error">
            <span className="break-words">{lifecycle.error.message}</span>
          </PopoverRow>
        )}
        {lifecycle.archived && (
          <PopoverRow label="Archived">
            {lifecycle.archived_at ? formatAbsoluteTs(lifecycle.archived_at) : "Yes"}
          </PopoverRow>
        )}
      </PopoverRows>
    </>
  );
}

function RepositoryPopover({
  repository,
  cloneBranch,
}: {
  repository: RepositoryRef;
  cloneBranch: string | null | undefined;
}) {
  return (
    <>
      <PopoverHeader>Repository</PopoverHeader>
      <PopoverRows>
        <PopoverRow label="Name">
          <span className="font-mono break-all">{repository.name}</span>
        </PopoverRow>
        {cloneBranch && (
          <PopoverRow label="Branch">
            <span className="font-mono break-all">{cloneBranch}</span>
          </PopoverRow>
        )}
      </PopoverRows>
    </>
  );
}

function WorkflowPopover({
  workflow,
  labels,
}: {
  workflow: WorkflowRef;
  labels: Record<string, string>;
}) {
  const labelEntries = Object.entries(labels);
  const hasCounts = workflow.node_count > 0 || workflow.edge_count > 0;
  return (
    <>
      <PopoverHeader>Workflow</PopoverHeader>
      {hasCounts && (
        <div className="text-fg">
          {workflow.node_count} {workflow.node_count === 1 ? "node" : "nodes"}
          <span className="text-fg-muted"> · </span>
          {workflow.edge_count} {workflow.edge_count === 1 ? "edge" : "edges"}
        </div>
      )}
      {labelEntries.length > 0 && (
        <div className={hasCounts ? "mt-2" : undefined}>
          <div className="mb-1 text-fg-3">Labels</div>
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
            {labelEntries.map(([key, value]) => (
              <Fragment key={key}>
                <dt className="font-mono text-fg-3">{key}</dt>
                <dd className="min-w-0 font-mono break-all text-fg">{value}</dd>
              </Fragment>
            ))}
          </dl>
        </div>
      )}
    </>
  );
}

function DurationPopover({
  timing,
  createdAt,
  completedAt,
  now,
}: {
  timing: RunTiming;
  createdAt: string;
  completedAt: string | null;
  now: number;
}) {
  const endMs = completedAt != null ? Date.parse(completedAt) : now;
  const sinceCreatedMs = Math.max(0, endMs - Date.parse(createdAt));
  const isRunning = completedAt == null;
  return (
    <>
      <PopoverHeader>Duration</PopoverHeader>
      <dl className="space-y-2">
        <div>
          <dt className="text-fg-3">Wall-clock since created</dt>
          <dd className="mt-0.5 font-mono text-fg">{formatDurationMs(sinceCreatedMs)}</dd>
        </div>
        <div>
          <dt className="text-fg-3">
            Active (inference + tools){isRunning ? " — estimated" : ""}
          </dt>
          <dd className="mt-0.5 font-mono text-fg">{formatDurationMs(timing.active_time_ms)}</dd>
          <dd className="mt-0.5 text-fg-3">
            {formatDurationMs(timing.inference_time_ms)} inference ·{" "}
            {formatDurationMs(timing.tool_time_ms)} tools
          </dd>
        </div>
      </dl>
    </>
  );
}

function prStateBadge(details: PullRequestDetails): { label: string; className: string } {
  if (details.merged) return { label: "Merged", className: "bg-mint/15 text-mint" };
  if (details.draft) return { label: "Draft", className: "bg-overlay-strong text-fg-3" };
  if (details.state === "closed") {
    return { label: "Closed", className: "bg-coral/15 text-coral" };
  }
  return { label: "Open", className: "bg-teal-500/15 text-teal-300" };
}

/** Fetches live PR details on hover — mounted only while the card is open. */
function PullRequestPopover({ runId }: { runId: string }) {
  const prQuery = useRunPullRequest(runId);
  const response = prQuery.data;
  const details =
    response?.meta.details_status === "available" ? response.data.details : null;

  let body: ReactNode;
  if (prQuery.isLoading) {
    body = <div className="text-fg-3">Loading…</div>;
  } else if (!details) {
    body = <div className="text-fg-3">Live details unavailable.</div>;
  } else {
    const badge = prStateBadge(details);
    body = (
      <div className="space-y-2">
        <div className="break-words text-fg">{details.title}</div>
        <div className="flex items-center gap-2">
          <span
            className={`shrink-0 rounded px-1.5 py-0.5 text-xs font-medium ${badge.className}`}
          >
            {badge.label}
          </span>
          <span className="flex min-w-0 items-center gap-1 font-mono text-fg-3">
            <span className="truncate">{details.head_branch}</span>
            <span className="shrink-0 text-fg-muted">→</span>
            <span className="truncate">{details.base_branch}</span>
          </span>
        </div>
      </div>
    );
  }
  return (
    <>
      <PopoverHeader>Pull request</PopoverHeader>
      {body}
    </>
  );
}
