import { useId, useState } from "react";
import {
  ArchiveBoxIcon,
  FunnelIcon,
  ListBulletIcon,
  MagnifyingGlassIcon,
  ViewColumnsIcon,
} from "@heroicons/react/24/outline";
import type { BoardColumn } from "@qltysh/fabro-api-client";

import { ColumnPickerButton } from "../../components/runs-list/column-picker-button";
import { FILTER_BUTTON_CLASS, FilterButton } from "../../components/runs-list/filter-button";
import {
  STATUS_FILTER_OPTIONS,
  createdFilterOptions,
  type CreatedFilter,
  type ViewMode,
} from "../../components/runs-list/preferences";
import { useIsPhone } from "../../components/phone-disclosure";
import { StatusFilterButton } from "../../components/runs-list/status-filter-button";
import type { ToggleableColumn } from "../../components/runs-list/toggleable-column";
import { INPUT_CLASS, SECONDARY_BUTTON_CLASS } from "../../components/ui";

interface RunsToolbarProps {
  query: string;
  repoFilter: string;
  workflowFilter: string;
  createdFilter: CreatedFilter;
  statusFilter: Set<BoardColumn>;
  includeArchived: boolean;
  view: ViewMode;
  hiddenColumns: Set<ToggleableColumn>;
  allRepos: string[];
  allWorkflows: string[];
  onQueryChange: (value: string) => void;
  onRepoFilterChange: (value: string) => void;
  onWorkflowFilterChange: (value: string) => void;
  onCreatedFilterChange: (value: CreatedFilter) => void;
  onStatusFilterChange: (value: Set<BoardColumn>) => void;
  onIncludeArchivedChange: (value: boolean) => void;
  onViewChange: (value: ViewMode) => void;
  onHiddenColumnsChange: (value: Set<ToggleableColumn>) => void;
}

export function RunsToolbar({
  query,
  repoFilter,
  workflowFilter,
  createdFilter,
  statusFilter,
  includeArchived,
  view,
  hiddenColumns,
  allRepos,
  allWorkflows,
  onQueryChange,
  onRepoFilterChange,
  onWorkflowFilterChange,
  onCreatedFilterChange,
  onStatusFilterChange,
  onIncludeArchivedChange,
  onViewChange,
  onHiddenColumnsChange,
}: RunsToolbarProps) {
  // The list folds its columns away on a phone, so there are none to pick.
  const phone = useIsPhone();
  const filtersId = useId();
  const activeFilters = [
    statusFilter.size > 0 && statusFilter.size < STATUS_FILTER_OPTIONS.length,
    createdFilter !== "all",
    repoFilter !== "all",
    workflowFilter !== "all",
    includeArchived,
  ].filter(Boolean).length;
  const [filtersOpen, setFiltersOpen] = useState(false);

  return (
    <div className="space-y-3">
      <div className="flex items-center gap-2.5">
        <div className="relative min-w-0 flex-1 sm:max-w-80">
          <MagnifyingGlassIcon
            className="pointer-events-none absolute top-1/2 left-3.5 size-5 -translate-y-1/2 text-fg-3"
            aria-hidden="true"
          />
          <input
            type="search"
            name="search"
            aria-label="Find a task"
            placeholder="Find a task"
            value={query}
            onChange={(e) => onQueryChange(e.target.value)}
            className={`${INPUT_CLASS} pl-11`}
          />
        </div>

        <button
          type="button"
          onClick={() => setFiltersOpen((open) => !open)}
          aria-expanded={filtersOpen}
          aria-controls={filtersId}
          className={SECONDARY_BUTTON_CLASS}
        >
          <FunnelIcon className="size-5" aria-hidden="true" />
          <span className="max-sm:sr-only">Filter</span>
          {activeFilters > 0 && (
            <span className="grid size-5.5 place-items-center rounded-full bg-teal-500 text-xs font-medium tabular-nums text-on-primary">
              <span className="sr-only">Active: </span>
              {activeFilters}
            </span>
          )}
        </button>

        <div role="group" aria-label="View" className="ml-auto flex shrink-0 rounded-xl bg-card/55 p-0.75">
          <ViewButton icon={ViewColumnsIcon} label="Board" active={view === "columns"} onClick={() => onViewChange("columns")} />
          <ViewButton icon={ListBulletIcon} label="List" active={view === "list"} onClick={() => onViewChange("list")} />
        </div>
      </div>

      <div id={filtersId} className={filtersOpen ? "flex flex-wrap items-center gap-2" : "hidden"}>
        <StatusFilterButton value={statusFilter} onChange={onStatusFilterChange} />
        <FilterButton
          label="Time"
          value={createdFilter}
          allValue="all"
          options={createdFilterOptions}
          onChange={onCreatedFilterChange}
        />
        <FilterButton
          label="Project"
          value={repoFilter}
          allValue="all"
          options={[
            { value: "all", label: "All projects" },
            ...allRepos.map((repo) => ({ value: repo, label: repo })),
          ]}
          onChange={onRepoFilterChange}
        />
        <FilterButton
          label="Workflow"
          value={workflowFilter}
          allValue="all"
          options={[
            { value: "all", label: "All workflows" },
            ...allWorkflows.map((workflow) => ({ value: workflow, label: workflow })),
          ]}
          onChange={onWorkflowFilterChange}
        />
        <button
          type="button"
          onClick={() => onIncludeArchivedChange(!includeArchived)}
          aria-pressed={includeArchived}
          title={includeArchived ? "Hide archived tasks" : "Show archived tasks"}
          className={`${FILTER_BUTTON_CLASS} ${includeArchived ? "outline-teal-500 text-fg" : "outline-line-strong text-fg-2"}`}
        >
          <ArchiveBoxIcon className="size-5" aria-hidden="true" />
          <span>Show archived</span>
        </button>
        {view === "list" && !phone && (
          <ColumnPickerButton hidden={hiddenColumns} onChange={onHiddenColumnsChange} />
        )}
      </div>
    </div>
  );
}

/** One side of the Board/List switch. */
function ViewButton({
  icon: Icon,
  label,
  active,
  onClick,
}: {
  icon: typeof ListBulletIcon;
  label: string;
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={active}
      aria-label={`${label} view`}
      className={`flex min-h-10 min-w-11 items-center justify-center gap-2 rounded-lg px-3.5 text-sm font-medium transition-colors ${
        active ? "bg-card text-fg shadow-card" : "text-tint-sky-ink hover:bg-card/50"
      }`}
    >
      <Icon className="size-5" aria-hidden="true" />
      <span className="max-sm:hidden">{label}</span>
    </button>
  );
}
