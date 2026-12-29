export const TOGGLEABLE_COLUMNS = [
  "created_by",
  "repo",
  "workflow",
  "created",
  "updated",
  "elapsed",
  "size",
  "changes",
  "pr",
] as const;

const TOGGLEABLE_COLUMN_SET = new Set<string>(TOGGLEABLE_COLUMNS);

export type ToggleableColumn = (typeof TOGGLEABLE_COLUMNS)[number];

export const toggleableColumnLabels: Record<ToggleableColumn, string> = {
  repo:       "Project",
  workflow:   "Workflow",
  created_by: "Started by",
  created:    "Started",
  updated:    "Last change",
  elapsed:    "Time taken",
  size:       "Size",
  changes:    "Changes",
  pr:         "Pull request",
};

export function parseHiddenColumns(raw: string | null): Set<ToggleableColumn> {
  const hidden = new Set<ToggleableColumn>();
  if (!raw) return hidden;
  for (const value of raw.split(",")) {
    const trimmed = value.trim();
    if (TOGGLEABLE_COLUMN_SET.has(trimmed)) {
      hidden.add(trimmed as ToggleableColumn);
    }
  }
  return hidden;
}

export function serializeHiddenColumns(hidden: Set<ToggleableColumn>): string | null {
  if (hidden.size === 0) return null;
  return TOGGLEABLE_COLUMNS.filter((col) => hidden.has(col)).join(",");
}
