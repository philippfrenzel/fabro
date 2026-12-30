/** Tasks: what waits for you, and everything Fabro works on. */
import { useMemo } from "react";
import { Navigate } from "react-router";

import { BoardView } from "../components/board/board-view";
import { WaitingList } from "../components/board/waiting-list";
import { PageHead } from "../components/page-head";
import { ResourceHoldNotice } from "../components/resource-hold-notice";
import { createdCutoffMsFor } from "../components/runs-list/preferences";
import { RunsListView } from "../components/runs-list/runs-list-view";
import { RunsLandingEmpty } from "../components/runs-landing";
import { EmptyState, ErrorState, LoadingState } from "../components/state";
import { SECONDARY_BUTTON_CLASS } from "../components/ui";
import { mapRunListItem, type RunItem } from "../data/runs";
import { shouldRefreshBoardForEvent, useBoardEvents } from "../lib/board-events";
import { buildBoard, filterBoard, lanesForStatuses, type Board, type Lane } from "../lib/board-lanes";
import { useAllRuns, useAuthConfig, useRunsPage, useSystemInfo } from "../lib/queries";
import { RunsToolbar } from "./runs/toolbar";
import { useRunsWorkspacePreferences } from "./runs/workspace-preferences";

export { runsQuickStartCommands } from "../components/runs-landing";
export { shouldRefreshBoardForEvent };
export {
  loadStoredRunsWorkspaceSearchParams,
  persistRunsWorkspacePreferences,
  RUNS_PREFERENCES_STORAGE_KEY,
} from "../components/runs-list/preferences";

export function meta({}: any) {
  return [{ title: "Tasks — Fabro" }];
}

export const handle = { wide: true, hideHeader: true };

export function buildFilterOptions(
  items: RunItem[],
  pick: (item: RunItem) => string,
  selected: string,
): string[] {
  const values = new Set(items.map(pick));
  // Keep the active selection visible even when no loaded run matches it,
  // e.g. a stored repo filter while paginating the list view.
  if (selected !== "all") values.add(selected);
  return Array.from(values).sort();
}

const sumItems = (lanes: readonly Lane[]) => lanes.reduce((sum, lane) => sum + lane.items.length, 0);

/** The line under the title: how much is going on right now. */
export function workingSentence(board: Board): string {
  const running = board.lanes.find((lane) => lane.id === "running")?.items.length ?? 0;
  if (running === 0) return "Nothing is being worked on right now.";
  return running === 1 ? "One task is being worked on." : `${running} tasks are being worked on.`;
}

export default function Runs() {
  const {
    hydratedSearch,
    query,
    repoFilter,
    workflowFilter,
    createdFilter,
    statusFilter,
    includeArchived,
    view,
    sort,
    direction,
    page,
    pageSize,
    hiddenColumns,
    setQuery,
    setRepoFilter,
    setWorkflowFilter,
    setCreatedFilter,
    setStatusFilter,
    setIncludeArchived,
    setView,
    clearFilters,
    setPage,
    setPageSize,
    setHiddenColumns,
    handleSortClick,
  } = useRunsWorkspacePreferences();

  const boardRuns = useAllRuns({ includeArchived }, view === "columns");
  const listRunsPage = useRunsPage(
    {
      includeArchived,
      sort,
      direction,
      limit:  pageSize,
      offset: (page - 1) * pageSize,
    },
    view === "list",
  );
  const activeQuery = view === "columns" ? boardRuns : listRunsPage;
  const clearFiltersButton = (
    <button type="button" onClick={clearFilters} className={SECONDARY_BUTTON_CLASS}>
      Clear filters
    </button>
  );
  const authConfig = useAuthConfig();
  const systemInfo = useSystemInfo(15_000);
  const isLandingReady =
    boardRuns.data !== undefined &&
    authConfig.data !== undefined &&
    systemInfo.data !== undefined;
  const board = useMemo(
    () => buildBoard(boardRuns.data?.data ?? [], includeArchived),
    [boardRuns.data, includeArchived],
  );
  const hasGitHubAuth = authConfig.data?.methods.includes("github") === true;
  const serverUrl = systemInfo.data?.server_url;
  useBoardEvents();

  // Options come from the loaded tasks: all of them on the board, the current
  // page in the list (until a facets endpoint provides the full set).
  const loadedItems = (view === "list" ? listRunsPage.data?.data : boardRuns.data?.data)?.map(mapRunListItem) ?? [];
  const allRepos = buildFilterOptions(loadedItems, (item) => item.repo, repoFilter);
  const allWorkflows = buildFilterOptions(loadedItems, (item) => item.workflow, workflowFilter);

  const lowerQuery = query.toLowerCase();
  const createdCutoffMs = createdCutoffMsFor(createdFilter);
  const matches = (item: RunItem) =>
    (statusFilter.size === 0 || item.column == null || item.column === "archived" || statusFilter.has(item.column)) &&
    (repoFilter === "all" || item.repo === repoFilter) &&
    (workflowFilter === "all" || item.workflow === workflowFilter) &&
    (createdCutoffMs == null ||
      (item.createdAt != null && Date.parse(item.createdAt) >= createdCutoffMs)) &&
    (!query ||
      item.title.toLowerCase().includes(lowerQuery) ||
      item.repo.toLowerCase().includes(lowerQuery) ||
      item.id.toLowerCase() === lowerQuery ||
      item.lifecycleStatusLabel?.toLowerCase().includes(lowerQuery) ||
      (item.number != null && `#${item.number}`.includes(lowerQuery)));
  const visible = filterBoard(board, matches);
  const visibleLanes = lanesForStatuses(visible.lanes, statusFilter);
  const visibleCount = visible.waiting.length + sumItems(visible.lanes);
  const totalCount = board.waiting.length + sumItems(board.lanes);
  const loadedBoard = view === "columns" && boardRuns.data !== undefined;

  return (
    <>
      {hydratedSearch ? <Navigate to={{ search: hydratedSearch }} replace /> : null}
      <PageHead
        title="Tasks"
        description={loadedBoard && totalCount > 0 ? workingSentence(board) : undefined}
      >
        <div className="mt-5">
          <RunsToolbar
            query={query}
            repoFilter={repoFilter}
            workflowFilter={workflowFilter}
            createdFilter={createdFilter}
            statusFilter={statusFilter}
            includeArchived={includeArchived}
            view={view}
            hiddenColumns={hiddenColumns}
            allRepos={allRepos}
            allWorkflows={allWorkflows}
            onQueryChange={setQuery}
            onRepoFilterChange={setRepoFilter}
            onWorkflowFilterChange={setWorkflowFilter}
            onCreatedFilterChange={setCreatedFilter}
            onStatusFilterChange={setStatusFilter}
            onIncludeArchivedChange={setIncludeArchived}
            onViewChange={setView}
            onHiddenColumnsChange={setHiddenColumns}
          />
        </div>
        {systemInfo.data?.resource_holds?.length ? (
          <div className="mt-5">
            <ResourceHoldNotice holds={systemInfo.data.resource_holds} />
          </div>
        ) : null}
        {loadedBoard && totalCount > 0 && (visibleCount > 0 || board.waiting.length === 0) && (
          <WaitingList runs={visible.waiting} />
        )}
      </PageHead>

      {activeQuery.data === undefined && activeQuery.error ? (
        <div className="py-8">
          <ErrorState
            title="Couldn’t load your tasks"
            description="The Fabro server didn’t answer as expected."
            onRetry={() => void activeQuery.mutate()}
          />
        </div>
      ) : view === "columns" && boardRuns.data === undefined ? (
        <div className="py-8" role="status">
          <LoadingState label="Loading tasks…" />
        </div>
      ) : view === "columns" ? (
        isLandingReady && totalCount === 0 ? (
          <RunsLandingEmpty hasGitHubAuth={hasGitHubAuth} serverUrl={serverUrl} />
        ) : totalCount > 0 && visibleCount === 0 ? (
          <div className="py-8">
            <EmptyState
              title="No task matches"
              description="Try another word, or clear the filters."
              action={clearFiltersButton}
            />
          </div>
        ) : totalCount > 0 ? (
          <BoardView lanes={visibleLanes} />
        ) : null
      ) : (
        <RunsListView
          data={listRunsPage.data}
          isLoading={listRunsPage.data === undefined && listRunsPage.isLoading}
          emptyState={
            <RunsLandingEmpty hasGitHubAuth={hasGitHubAuth} serverUrl={serverUrl} />
          }
          sort={sort}
          direction={direction}
          page={page}
          pageSize={pageSize}
          hiddenColumns={hiddenColumns}
          onSortClick={handleSortClick}
          onPageChange={setPage}
          onPageSizeChange={setPageSize}
          query={lowerQuery}
          repoFilter={repoFilter}
          workflowFilter={workflowFilter}
          statusFilter={statusFilter}
          createdCutoffMs={createdCutoffMs}
          clearFiltersAction={clearFiltersButton}
        />
      )}
    </>
  );
}
