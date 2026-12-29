/**
 * The workflow page's drawing of a workflow: its Graphviz graph or, at the
 * switch's other setting, the same graph as a metro map (the plan the run
 * Overview draws, without a run on it). The choice is the one the run
 * Overview remembers, so both pages open the same way.
 */
import { useCallback, useMemo, useState } from "react";

import type { OverviewMode } from "./graph-toolbar";
import { MetroMap } from "./metro-map";
import { ErrorState, LoadingState } from "./state";
import { layoutMetro, parseGraphvizSvg } from "../lib/metro-map";
import { loadOverviewMode, parseSourceDirection, saveOverviewMode } from "../lib/overview-mode";
import { useWorkflowGraph } from "../lib/queries";

const MODES: { mode: OverviewMode; label: string }[] = [
  { mode: "graph", label: "Diagram" },
  { mode: "metro", label: "Metro map" },
];

export function WorkflowPlan({ name, source }: { name: string; source: string }) {
  const [mode, setModeState] = useState<OverviewMode>(loadOverviewMode);
  const setMode = useCallback((next: OverviewMode) => {
    setModeState(next);
    saveOverviewMode(next);
  }, []);
  return (
    <section className="space-y-2">
      <div className="flex items-center justify-between gap-4">
        <h2 className="text-xl/7 font-semibold text-fg">How it works</h2>
        <ModeSwitch mode={mode} onChange={setMode} />
      </div>
      <WorkflowDrawing name={name} source={source} mode={mode} />
    </section>
  );
}

function ModeSwitch({ mode, onChange }: { mode: OverviewMode; onChange: (mode: OverviewMode) => void }) {
  return (
    <div role="group" aria-label="Show workflow as" className="flex rounded-lg border border-line bg-panel p-0.75 text-sm">
      {MODES.map((option) => (
        <button
          key={option.mode}
          type="button"
          aria-pressed={mode === option.mode}
          onClick={() => onChange(option.mode)}
          className={`min-h-9 rounded-md px-3 transition-colors focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-teal-500 ${
            mode === option.mode ? "bg-overlay-strong text-fg" : "text-fg-muted hover:bg-overlay hover:text-fg-3"
          }`}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

/** Graphviz output follows the device's colour scheme; the app's theme can differ. */
export function withoutDeviceTheme(svg: string): string {
  return svg.replace(/<style>[^<]*<\/style>/g, "");
}

function WorkflowDrawing({ name, source, mode }: { name: string; source: string; mode: OverviewMode }) {
  const graphQuery = useWorkflowGraph(name);
  const svg = graphQuery.data;
  const layout = useMemo(() => {
    if (mode !== "metro" || !svg) return null;
    const graph = parseGraphvizSvg(svg);
    return graph.nodes.length > 0 ? layoutMetro(graph, parseSourceDirection(source) ?? "TB") : null;
  }, [mode, svg, source]);

  if (svg && mode === "metro" && layout) {
    return (
      <div className="graph-svg overflow-auto rounded-md border border-line bg-panel-alt p-4">
        <div className="flex min-w-fit justify-center">
          <MetroMap layout={layout} stages={[]} train={null} terminalOutcome={null} plan />
        </div>
      </div>
    );
  }
  if (svg) {
    return (
      <div
        className="graph-svg overflow-auto rounded-xl border border-line bg-panel p-4 [&_svg]:mx-auto [&_svg]:h-auto [&_svg]:max-w-full"
        // The SVG comes from the server's own Graphviz render, as on the run page.
        dangerouslySetInnerHTML={{ __html: withoutDeviceTheme(svg) }}
      />
    );
  }
  if (graphQuery.error) {
    return source ? (
      <pre className="max-h-96 overflow-auto rounded-md border border-line bg-panel p-4 font-mono text-xs text-fg-2">
        {source}
      </pre>
    ) : (
      <ErrorState title="Couldn't draw this workflow" />
    );
  }
  return <LoadingState label="Drawing the workflow…" />;
}
