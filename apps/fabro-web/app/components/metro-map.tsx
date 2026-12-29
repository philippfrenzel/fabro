/**
 * The Overview's metro map: the workflow drawn as a transit network plan, in
 * the style of bookly's storyline map. Lines are coloured capsules, stages are
 * stations, interchanges are ringed, loops are dashed return tracks under the
 * plan, and the run's train travels between the stage it left and the stage
 * that is running now.
 */
import { useMemo, type Ref } from "react";

import {
  loopPath,
  trackPath,
  type MetroLayout,
  type MetroStation,
  type MetroTrain,
  type Point,
} from "../lib/metro-map";
import {
  ACTIVE_STAGE_STATES,
  SUCCEEDED_STAGE_STATES,
  aggregateGraphNodeStatus,
  type Stage,
} from "../lib/stage-sidebar";
import type { RunGraphNodeHover } from "../hooks/use-annotated-run-graph-svg";

const COLUMN_WIDTH = 132;
const LANE_HEIGHT = 60;
const PAD_X = 72;
const PAD_Y = 44;
const LINE_WIDTH = 7;
const LOOP_DEPTH = 36;

const INK = "var(--metro-ink)";
const GROUND = "var(--metro-ground)";
const SUCCEEDED = "var(--color-mint)";
const FAILED = "var(--color-coral)";
const RUNNING = "var(--color-teal-500)";
const LABEL = "var(--metro-label)";
const MUTED = "var(--metro-muted)";

type StationTone = "succeeded" | "failed" | "running" | "visited" | "unvisited";

/** Position of a station on the plan. */
function stationPoint(s: MetroStation, minLane: number): Point {
  return { x: PAD_X + s.col * COLUMN_WIDTH, y: PAD_Y + (s.lane - minLane) * LANE_HEIGHT };
}

/** Key of the track between two stations, used to find where the train runs. */
const edgeKey = (from: string, to: string) => `${from}\u0000${to}`;

interface Track {
  key: string;
  d: string;
  color: string;
  travelled: boolean;
}

/** Track geometry of every line segment and loop, plus the plan's size. */
function useTracks(layout: MetroLayout, visited: ReadonlySet<string>) {
  return useMemo(() => {
    const at = (id: string) => stationPoint(layout.stations.get(id)!, layout.minLane);
    const trackY = (lane: number) => PAD_Y + (lane - layout.minLane) * LANE_HEIGHT;
    const tracks: Track[] = [];
    const pathByEdge = new Map<string, string>();
    for (const line of layout.lines) {
      for (let i = 0; i + 1 < line.stations.length; i++) {
        const from = line.stations[i]!;
        const to = line.stations[i + 1]!;
        const d = trackPath(at(from), at(to), trackY(line.lane));
        pathByEdge.set(edgeKey(from, to), d);
        tracks.push({ key: `${line.index}:${i}`, d, color: line.color, travelled: visited.has(from) && visited.has(to) });
      }
    }
    const planBottom = trackY(layout.maxLane);
    const loops = layout.loops.map((e, i) => {
      const a = at(e.from);
      const b = at(e.to);
      const span = Math.abs(a.x - b.x) / COLUMN_WIDTH;
      const d = loopPath(a, b, planBottom + LOOP_DEPTH + Math.min(span, 8) * 10);
      pathByEdge.set(edgeKey(e.from, e.to), d);
      return { key: `loop:${i}`, d, travelled: visited.has(e.from) && visited.has(e.to) };
    });
    const width = PAD_X * 2 + Math.max(0, layout.columns - 1) * COLUMN_WIDTH;
    const height = planBottom + LOOP_DEPTH + 8 * 10 + PAD_Y;
    return { tracks, loops, pathByEdge, width, height };
  }, [layout, visited]);
}

export function MetroMap({
  layout,
  stages,
  train,
  terminalOutcome,
  onStageClick,
  onHoverChange,
  svgRef,
  plan = false,
}: {
  layout: MetroLayout;
  stages: Stage[];
  train: MetroTrain | null;
  terminalOutcome: "succeeded" | "failed" | "dead" | null;
  onStageClick?: (stageId: string) => void;
  onHoverChange?: (hover: RunGraphNodeHover | null) => void;
  svgRef?: Ref<SVGSVGElement>;
  /** Draw the network itself, outside any run: every line in full colour. */
  plan?: boolean;
}) {
  const nodeState = useMemo(() => aggregateGraphNodeStatus(stages), [stages]);
  const stageById = useMemo(() => new Map(stages.map((s) => [s.id, s])), [stages]);
  const visited = useMemo(() => {
    if (plan) return new Set(layout.stations.keys());
    const ids = new Set(nodeState.keys());
    if (terminalOutcome) ids.add("exit");
    if (ids.size > 0) ids.add("start");
    return ids;
  }, [plan, layout.stations, nodeState, terminalOutcome]);
  const { tracks, loops, pathByEdge, width, height } = useTracks(layout, visited);

  const interchanges = useMemo(() => {
    const count = new Map<string, number>();
    for (const line of layout.lines) for (const id of line.stations) count.set(id, (count.get(id) ?? 0) + 1);
    return new Set([...count].filter(([, n]) => n > 1).map(([id]) => id));
  }, [layout.lines]);

  const toneOf = (id: string): StationTone => {
    if (id === "exit" && terminalOutcome) return terminalOutcome === "succeeded" ? "succeeded" : "failed";
    const state = nodeState.get(id);
    if (!state) return visited.has(id) ? "visited" : "unvisited";
    if (ACTIVE_STAGE_STATES.has(state.displayStatus)) return "running";
    if (state.displayStatus === "failed") return "failed";
    if (SUCCEEDED_STAGE_STATES.has(state.displayStatus)) return "succeeded";
    return "visited";
  };

  const trainPath = train?.from ? pathByEdge.get(edgeKey(train.from, train.to)) : undefined;
  const trainStop = train ? layout.stations.get(train.to) : undefined;

  return (
    <svg
      ref={svgRef}
      role="img"
      aria-label="Workflow as a metro map"
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
      className="metro-map max-w-none shrink-0 select-none"
    >
      <g fill="none" strokeLinecap="round" strokeLinejoin="round">
        {loops.map((l) => (
          <path
            key={l.key}
            d={l.d}
            stroke={l.travelled ? INK : MUTED}
            strokeOpacity={l.travelled ? 0.5 : 0.6}
            strokeWidth={1.5}
            strokeDasharray="5 5"
          />
        ))}
        {tracks.map((t) => (
          <path key={t.key} d={t.d} stroke={t.color} strokeWidth={LINE_WIDTH} strokeOpacity={t.travelled ? 1 : 0.35} />
        ))}
        {trainPath && (
          <path d={trainPath} stroke={INK} strokeWidth={2} strokeDasharray="2 6" className="metro-train-track" />
        )}
      </g>

      {[...layout.stations.values()].map((station) => {
        const p = stationPoint(station, layout.minLane);
        const tone = toneOf(station.id);
        const terminus = station.id === "start" || station.id === "exit";
        const big = terminus || interchanges.has(station.id);
        const state = nodeState.get(station.id);
        const stage = state ? stageById.get(state.latestStageId) : undefined;
        const fill = tone === "succeeded" ? SUCCEEDED : tone === "failed" ? FAILED : tone === "running" ? RUNNING : GROUND;
        const labelAbove = station.lane < 0;
        return (
          <g
            key={station.id}
            className="metro-station"
            style={{ cursor: state ? "pointer" : "default" }}
            onClick={state && onStageClick ? () => onStageClick(state.latestStageId) : undefined}
            onMouseEnter={
              stage
                ? (e) => onHoverChange?.({ stage, rect: e.currentTarget.getBoundingClientRect() })
                : undefined
            }
            onMouseLeave={stage ? () => onHoverChange?.(null) : undefined}
          >
            <title>{station.label}</title>
            {tone === "running" && (
              <circle cx={p.x} cy={p.y} r={10} fill="none" stroke={RUNNING} strokeWidth={2}>
                <animate attributeName="r" values="9;17;9" dur="1.6s" repeatCount="indefinite" />
                <animate attributeName="stroke-opacity" values="0.9;0;0.9" dur="1.6s" repeatCount="indefinite" />
              </circle>
            )}
            <circle
              cx={p.x}
              cy={p.y}
              r={big ? 8 : 5.5}
              fill={fill}
              stroke={tone === "unvisited" ? MUTED : INK}
              strokeWidth={big ? 3 : 2.5}
            />
            <text
              x={p.x}
              y={labelAbove ? p.y - 15 : p.y + 24}
              textAnchor="middle"
              fontSize={11.5}
              fontWeight={big ? 700 : 500}
              fill={tone === "unvisited" ? LABEL : INK}
              fillOpacity={tone === "unvisited" ? 0.7 : 1}
            >
              {station.label}
            </text>
          </g>
        );
      })}

      {trainStop && (
        <g className="metro-train" pointerEvents="none">
          <rect x={-11} y={-5} width={22} height={10} rx={5} fill={INK} stroke={GROUND} strokeWidth={2} />
          <rect x={4} y={-2.5} width={4} height={5} rx={1} fill={RUNNING} />
          {trainPath ? (
            <animateMotion dur="2.4s" repeatCount="indefinite" rotate="auto" path={trainPath} />
          ) : (
            <animateTransform
              attributeName="transform"
              type="translate"
              values={(() => {
                const p = stationPoint(trainStop, layout.minLane);
                return `${p.x} ${p.y - 18};${p.x} ${p.y - 22};${p.x} ${p.y - 18}`;
              })()}
              dur="1.6s"
              repeatCount="indefinite"
            />
          )}
        </g>
      )}
    </svg>
  );
}

/** One-line caption naming the train's last and next stop, shown over the plan. */
export function MetroTrainCaption({ train, layout }: { train: MetroTrain | null; layout: MetroLayout }) {
  if (!train) return null;
  const name = (id: string) => layout.stations.get(id)?.label ?? id;
  return (
    <div className="pointer-events-none absolute left-3 top-3 z-10 flex items-center gap-2 rounded-md border border-line bg-panel px-2.5 py-1.5 text-xs text-fg-2">
      <span className="size-2 animate-pulse rounded-full bg-teal-500" aria-hidden="true" />
      {train.from ? (
        <span>
          Train from <strong className="font-semibold text-fg">{name(train.from)}</strong> to{" "}
          <strong className="font-semibold text-fg">{name(train.to)}</strong>
        </span>
      ) : (
        <span>
          Train at <strong className="font-semibold text-fg">{name(train.to)}</strong>
        </span>
      )}
    </div>
  );
}
