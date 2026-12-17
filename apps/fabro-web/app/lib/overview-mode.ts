/**
 * Shared choices for how a workflow is drawn: the remembered Graph/metro map
 * mode (one preference for the run Overview and the workflow page) and the
 * direction a graph's source asks for.
 */
import type { OverviewMode } from "../components/graph-toolbar";

export type Direction = "LR" | "TB";

// Mirrors fabro-graphviz's RANKDIR_RE (lib/components/fabro-graphviz/src/render.rs) —
// keep the accepted `rankdir=` syntax in sync with that regex.
const RANKDIR_RE = /rankdir\s*=\s*(\w+)/;

/** The `rankdir` a DOT source sets, when it is one the graph views support. */
export function parseSourceDirection(source: string | null | undefined): Direction | undefined {
  const value = source?.match(RANKDIR_RE)?.[1];
  return value === "LR" || value === "TB" ? value : undefined;
}

const OVERVIEW_MODE_STORAGE_KEY = "fabro:overview-mode:v1";

/** The mode last chosen in this browser; the graph when none was. */
export function loadOverviewMode(): OverviewMode {
  try {
    return window.localStorage.getItem(OVERVIEW_MODE_STORAGE_KEY) === "metro" ? "metro" : "graph";
  } catch {
    return "graph";
  }
}

/** Remember `mode` for the next visit. */
export function saveOverviewMode(mode: OverviewMode) {
  try {
    window.localStorage.setItem(OVERVIEW_MODE_STORAGE_KEY, mode);
  } catch {
    // Storage may be unavailable (private mode); the choice then lasts for this visit.
  }
}
