/**
 * Colours that mark a stage's state on a drawn workflow graph. The values are
 * CSS variables from `app.css`, so a drawing follows the light or dark theme
 * without being rendered again.
 */
export interface GraphStateColors {
  fill: string;
  line: string;
  text: string;
}

export const graphStateColors: Record<"done" | "running" | "failed", GraphStateColors> = {
  done:    { fill: "var(--graph-done-fill)", line: "var(--graph-done-line)", text: "var(--graph-done-text)" },
  running: { fill: "var(--graph-running-fill)", line: "var(--graph-running-line)", text: "var(--graph-running-text)" },
  failed:  { fill: "var(--graph-failed-fill)", line: "var(--graph-failed-line)", text: "var(--graph-failed-text)" },
};
