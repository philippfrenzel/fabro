import { useState } from "react";
import { Link } from "react-router";

import { Muted, Panel, PanelSkeleton, SettingsPageIntro } from "../components/settings-panel";
import { PageHead } from "../components/page-head";
import { ErrorState } from "../components/state";
import { INPUT_CLASS } from "../components/ui";
import { runStatusDisplay } from "../data/runs";
import { formatAbsoluteTs, formatRelativeTime } from "../lib/format";
import {
  useIssueHooks,
  type IssueHookEvent,
  type IssueHookOutcome,
  type IssueHookRepo,
  type IssueHooksStatus,
} from "../lib/issue-hooks";
import { useRun } from "../lib/queries";

const EVENTS_PAGE_SIZE = 20;
const RUN_REFRESH_INTERVAL_MS = 15_000;

const OUTCOMES: Record<IssueHookOutcome, { label: string; className: string }> = {
  queued:          { label: "Starting", className: "text-fg-3" },
  started:         { label: "Started", className: "text-mint" },
  already_running: { label: "Already running", className: "text-fg-3" },
  failed:          { label: "Failed to start", className: "text-coral" },
  ignored:         { label: "Not started", className: "text-amber" },
};

const REPO_STATES: Record<IssueHookRepo["state"], { label: string; className: string }> = {
  active:   { label: "Active", className: "text-mint" },
  disabled: { label: "Disabled on GitHub", className: "text-fg-muted" },
  error:    { label: "Check failed", className: "text-coral" },
};

export function meta() {
  return [{ title: "Tasks from GitHub — Fabro" }];
}

export const handle = { hideHeader: true };

export default function Hooks() {
  return (
    <>
      <PageHead
        title="Tasks from GitHub"
        description="Put the label “fabro” on a GitHub issue and Fabro starts a task for it."
        back={{ to: "/automations", label: "Automations" }}
      />
      <HooksStatus />
    </>
  );
}

function HooksStatus() {
  const { data, error, mutate } = useIssueHooks();

  if (!data) {
    return error ? (
      <ErrorState
        title="Couldn't load this page"
        description="The service that listens to GitHub did not answer."
        onRetry={() => void mutate()}
      />
    ) : (
      <PanelSkeleton />
    );
  }

  return (
    <div className="space-y-6">
      <SettingsPageIntro
        description="What each label did, and which repositories are connected."
      />
      {error ? (
        <p role="status" className="text-sm text-coral">
          The service that listens to GitHub is not answering. This is the last known state.
        </p>
      ) : null}
      <EventsPanel events={data.events} />
      <ReposPanel status={data} />
    </div>
  );
}

function EventsPanel({ events }: { events: IssueHookEvent[] }) {
  const [limit, setLimit] = useState(EVENTS_PAGE_SIZE);
  return (
    <Panel title="Recent labels">
      {events.length === 0 ? (
        <div className="px-4 py-6 text-sm text-fg-muted">No issue has been labelled yet.</div>
      ) : (
        events
          .slice(0, limit)
          .map((event) => <EventRow key={`${event.at} ${event.repo}#${event.issue}`} event={event} />)
      )}
      {events.length > limit ? (
        <button
          type="button"
          onClick={() => setLimit(limit + EVENTS_PAGE_SIZE)}
          className="w-full px-4 py-2.5 text-sm text-fg-3 hover:bg-overlay hover:text-fg"
        >
          Show more
        </button>
      ) : null}
    </Panel>
  );
}

function EventRow({ event }: { event: IssueHookEvent }) {
  const outcome = OUTCOMES[event.outcome];
  return (
    <div className="grid gap-x-4 gap-y-1 px-4 py-3 text-sm sm:grid-cols-[5rem_minmax(0,1fr)_minmax(0,1.4fr)_9rem] sm:items-center">
      <time dateTime={event.at} title={formatAbsoluteTs(event.at)} className="text-xs text-fg-muted">
        {formatRelativeTime(event.at)}
      </time>
      <a
        href={`https://github.com/${event.repo}/issues/${event.issue}`}
        target="_blank"
        rel="noreferrer"
        className="truncate text-fg hover:underline"
      >
        {shortName(event.repo)} #{event.issue}
      </a>
      <div className="min-w-0">
        <span className={outcome.className}>{outcome.label}</span>
        {event.detail ? (
          <div className="line-clamp-2 break-words text-xs/5 text-fg-3" title={event.detail}>
            {event.detail}
          </div>
        ) : null}
      </div>
      {event.run_id ? <RunLink id={event.run_id} /> : <Muted>No task</Muted>}
    </div>
  );
}

function RunLink({ id }: { id: string }) {
  const { data: run } = useRun(id, RUN_REFRESH_INTERVAL_MS);
  const status = run ? runStatusDisplay[run.lifecycle.status.kind] : undefined;
  return (
    <Link to={`/runs/${id}`} title={id} className="inline-flex items-center gap-2 text-fg hover:underline">
      {status ? <span aria-hidden="true" className={`size-2 shrink-0 rounded-full ${status.dot}`} /> : null}
      {status?.label ?? "Open task"}
    </Link>
  );
}

function ReposPanel({ status }: { status: IssueHooksStatus }) {
  const [filter, setFilter] = useState("");
  const latest = new Map<string, IssueHookEvent>();
  for (const event of status.events) {
    if (!latest.has(event.repo)) latest.set(event.repo, event);
  }
  const needle = filter.trim().toLowerCase();
  const repos = status.repos
    .filter((repo) => shortName(repo.name).toLowerCase().includes(needle))
    // Repositories used last come first; the others keep the service's order.
    .sort((a, b) => (latest.get(b.name)?.at ?? "").localeCompare(latest.get(a.name)?.at ?? ""));

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm text-fg-3">
          {status.repos.length} repositories
          {status.synced_at ? `, checked ${formatRelativeTime(status.synced_at)}` : ", not checked yet"}
        </p>
        <input
          type="search"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          placeholder="Filter repositories"
          aria-label="Filter repositories"
          className={`${INPUT_CLASS} max-w-60`}
        />
      </div>
      <Panel title="Repositories">
        {repos.length === 0 ? (
          <div className="px-4 py-6 text-sm text-fg-muted">
            {needle ? "No repository matches the filter." : "No repositories connected yet."}
          </div>
        ) : (
          repos.map((repo) => <RepoRow key={repo.name} repo={repo} last={latest.get(repo.name)} />)
        )}
      </Panel>
    </div>
  );
}

function RepoRow({ repo, last }: { repo: IssueHookRepo; last: IssueHookEvent | undefined }) {
  const state = REPO_STATES[repo.state];
  return (
    <div className="flex items-center justify-between gap-4 px-4 py-2.5 text-sm">
      <a
        href={`https://github.com/${repo.name}/issues`}
        target="_blank"
        rel="noreferrer"
        className="truncate text-fg hover:underline"
      >
        {shortName(repo.name)}
      </a>
      <div className="flex shrink-0 items-center gap-3 text-xs">
        {last ? <span className="text-fg-3">Last label {formatRelativeTime(last.at)}</span> : null}
        <span className={state.className}>{state.label}</span>
      </div>
    </div>
  );
}

function shortName(repo: string): string {
  return repo.slice(repo.indexOf("/") + 1);
}
