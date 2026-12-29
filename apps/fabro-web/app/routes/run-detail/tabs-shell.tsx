import { Link, Outlet, type UIMatch } from "react-router";

import { sandboxTabVisible, type MaybeSandbox } from "../../lib/run-sandbox-lifecycle";

interface RunDetailTabDefinition {
  name: string;
  path: string;
  count: number | null;
  requiresSandbox?: boolean;
}

const allTabs: RunDetailTabDefinition[] = [
  { name: "Overview", path: "", count: null },
  { name: "Steps", path: "/stages", count: null },
  { name: "Changes", path: "/files", count: null },
  { name: "Subtasks", path: "/children", count: null },
  { name: "Workspace", path: "/sandbox", count: null, requiresSandbox: true },
  { name: "Costs", path: "/usage", count: null },
];

export type RunDetailTab = RunDetailTabDefinition;

export function runHasSandbox(runState: unknown): boolean {
  if (!runState || typeof runState !== "object" || !("sandbox" in runState)) {
    return false;
  }
  return sandboxTabVisible((runState as { sandbox?: MaybeSandbox }).sandbox);
}

export function buildRunDetailTabs({
  hasSandbox,
  filesCount,
  childrenCount,
}: {
  hasSandbox: boolean;
  filesCount: number | null;
  childrenCount: number | null;
}) {
  const tabs: RunDetailTab[] = [];
  for (const tab of allTabs) {
    if (tab.requiresSandbox && !hasSandbox) continue;
    if (tab.name === "Changes") {
      tabs.push({ ...tab, count: filesCount });
    } else if (tab.name === "Subtasks") {
      tabs.push({ ...tab, count: childrenCount });
    } else {
      tabs.push(tab);
    }
  }
  return tabs;
}

export function childRouteLayoutFlags(matches: UIMatch[]) {
  return {
    fullHeight: matches.some(
      (m) => (m.handle as { fullHeight?: boolean } | undefined)?.fullHeight,
    ),
    hideSteerBar: matches.some(
      (m) => (m.handle as { hideSteerBar?: boolean } | undefined)?.hideSteerBar,
    ),
    // The page shows a waiting question at the top instead of docked below.
    answersInHead: matches.some(
      (m) => (m.handle as { answersInHead?: boolean } | undefined)?.answersInHead,
    ),
  };
}

/**
 * Scrolls the open tab into view where the row is wider than the screen.
 * Module-level so React only calls it when a tab becomes active, and never
 * pulls the row back while someone scrolls it.
 */
function revealTab(tab: HTMLAnchorElement | null) {
  tab?.scrollIntoView?.({ block: "nearest", inline: "center" });
}

/** The task's pages, as folder tabs that open into the page below the band. */
export function RunDetailTabs({
  tabs,
  basePath,
  pathname,
}: {
  tabs: RunDetailTab[];
  basePath: string;
  pathname: string;
}) {
  // A step's own page and the raw records beside it all belong to Steps.
  const openPath = allTabs.find((tab) => pathname === `${basePath}${tab.path}`)?.path ?? "/stages";
  return (
    <nav
      aria-label="Task"
      className="-mx-4 mt-4 -mb-6 flex gap-1 overflow-x-auto px-4 [scrollbar-width:none] sm:mx-0 sm:px-0 md:mt-5 md:-mb-8"
    >
      {tabs.map((tab) => {
        const tabPath = `${basePath}${tab.path}`;
        const isActive = tab.path === openPath;
        return (
          <Link
            key={tab.name}
            to={tabPath}
            ref={isActive ? revealTab : undefined}
            aria-current={isActive ? "page" : undefined}
            className={`flex min-h-11 shrink-0 items-center rounded-t-xl px-4 text-base font-medium whitespace-nowrap transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-teal-500 ${
              isActive ? "bg-page text-fg" : "text-tint-sky-ink hover:bg-card/50"
            }`}
          >
            {tab.name}
            {tab.count != null && tab.count > 0 && (
              <span className="ml-1.5 text-sm font-normal tabular-nums">{tab.count}</span>
            )}
          </Link>
        );
      })}
    </nav>
  );
}

/** The open tab's page, kept clear of whatever docks at the bottom. */
export function RunDetailOutlet({
  fullHeight,
  docked,
}: {
  fullHeight: boolean;
  docked: boolean;
}) {
  return (
    <div
      className={
        fullHeight
          ? "flex min-h-0 flex-1 flex-col"
          : docked
            ? "pb-[var(--fabro-interview-dock-clearance)]"
            : undefined
      }
    >
      <Outlet />
    </div>
  );
}
