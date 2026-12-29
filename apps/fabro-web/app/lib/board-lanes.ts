/**
 * Sorts runs onto the board: what waits for a person goes above it, the rest
 * into lanes named after what is happening, not after the server's states.
 */
import type { BoardColumn, Run } from "@qltysh/fabro-api-client";

import { columnForRun, mapRunListItem, type RunItem } from "../data/runs";

export type LaneId = "next" | "running" | "failed" | "succeeded" | "archived";

export interface Lane {
  id: LaneId;
  items: RunItem[];
}

export interface Board {
  /** Blocked on a question or on someone's go-ahead. */
  waiting: RunItem[];
  lanes: Lane[];
}

/** Lane titles, in the order the board shows them. */
export const LANE_TITLES: Record<LaneId, string> = {
  next:      "Up next",
  running:   "In progress",
  failed:    "Needs a look",
  succeeded: "Done",
  archived:  "Archived",
};

const LANE_ORDER = Object.keys(LANE_TITLES) as LaneId[];

const LANE_FOR_COLUMN: Partial<Record<BoardColumn, LaneId>> = {
  pending:      "next",
  runnable:     "next",
  initializing: "next",
  running:      "running",
  failed:       "failed",
  succeeded:    "succeeded",
  archived:     "archived",
};

/** Builds the board. Runs being deleted are left out, as are archived ones unless asked for. */
export function buildBoard(runs: readonly Run[], includeArchived: boolean): Board {
  const waiting: RunItem[] = [];
  const lanes = new Map<LaneId, RunItem[]>();
  for (const id of LANE_ORDER) {
    if (id !== "archived" || includeArchived) lanes.set(id, []);
  }
  for (const run of runs) {
    const column = columnForRun(run);
    if (column == null) continue;
    const item = mapRunListItem(run);
    if (column === "blocked" || (column === "pending" && item.pendingApproval)) {
      waiting.push(item);
      continue;
    }
    const lane = LANE_FOR_COLUMN[column];
    if (lane) lanes.get(lane)?.push(item);
  }
  return { waiting, lanes: Array.from(lanes, ([id, items]) => ({ id, items })) };
}

/** Keeps the runs `keep` accepts, and every lane, empty or not. */
export function filterBoard(board: Board, keep: (item: RunItem) => boolean): Board {
  return {
    waiting: board.waiting.filter(keep),
    lanes:   board.lanes.map((lane) => ({ ...lane, items: lane.items.filter(keep) })),
  };
}

/** Lanes that can hold a run in one of `statuses`; all of them for an empty filter. */
export function lanesForStatuses(lanes: Lane[], statuses: ReadonlySet<BoardColumn>): Lane[] {
  if (statuses.size === 0) return lanes;
  const wanted = new Set(Array.from(statuses, (status) => LANE_FOR_COLUMN[status]));
  return lanes.filter((lane) => lane.id === "archived" || wanted.has(lane.id));
}
