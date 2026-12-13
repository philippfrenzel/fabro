/**
 * Pure model for the Overview's metro map: the workflow graph drawn as a transit
 * network plan. Stages are stations, paths through the graph are coloured lines,
 * stages where lines meet are interchanges, and edges that run backwards (retry
 * and feedback loops) are drawn as dashed return tracks.
 *
 * The graph is read off the Graphviz SVG the server already renders for the
 * Overview, so the metro map needs no extra request. Graphviz's own ranking
 * decides the column of every station and which edges count as loops.
 */

/** A stage of the workflow graph as Graphviz laid it out. */
export interface MetroGraphNode {
  id: string;
  label: string;
  /** Centre of the node's shape in Graphviz coordinates. */
  x: number;
  y: number;
}

export interface MetroGraphEdge {
  from: string;
  to: string;
}

export interface MetroGraph {
  nodes: MetroGraphNode[];
  edges: MetroGraphEdge[];
}

export type MetroDirection = "LR" | "TB";

/** A station on the plan: its column along the run and its lane (0 is the main line). */
export interface MetroStation {
  id: string;
  label: string;
  col: number;
  lane: number;
}

/**
 * One coloured line. `lane` is the lane its own stations sit on; the first and
 * last station may sit on another line's lane, where this line branches off or
 * joins it.
 */
export interface MetroLine {
  index: number;
  color: string;
  lane: number;
  stations: string[];
}

export interface MetroLayout {
  stations: Map<string, MetroStation>;
  lines: MetroLine[];
  /** Edges that run backwards or stay in their column: retry and feedback loops. */
  loops: MetroGraphEdge[];
  columns: number;
  minLane: number;
  maxLane: number;
}

/** Line colours of the network plan, taken over from bookly's storyline map. */
export const METRO_LINE_COLORS = [
  "#2B59C3",
  "#00A651",
  "#9B3D97",
  "#E07B00",
  "#00838F",
  "#5AA5DC",
  "#7CC48B",
  "#E3B54A",
  "#B794C9",
  "#7DC4C9",
  "#8D5524",
] as const;

const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'" };

function decodeEntities(text: string): string {
  return text.replace(/&(#x[0-9a-f]+|#\d+|\w+);/gi, (whole, code: string) => {
    if (code[0] === "#") {
      const n = code[1] === "x" || code[1] === "X" ? parseInt(code.slice(2), 16) : parseInt(code.slice(1), 10);
      return Number.isFinite(n) ? String.fromCodePoint(n) : whole;
    }
    return ENTITIES[code.toLowerCase()] ?? whole;
  });
}

/** Strips a Graphviz port (`node:port:compass`) from an edge endpoint. */
function endpointId(raw: string): string {
  return raw.trim().split(":")[0]!.trim();
}

/** Centre of the first shape in a node's markup, from an ellipse or the bounding box of a polygon. */
function shapeCentre(markup: string): { x: number; y: number } | null {
  const ellipse = /<ellipse\b[^>]*\bcx="(-?[\d.]+)"[^>]*\bcy="(-?[\d.]+)"/.exec(markup);
  if (ellipse) return { x: Number(ellipse[1]), y: Number(ellipse[2]) };
  const polygon = /<(?:polygon|polyline)\b[^>]*\bpoints="([^"]+)"/.exec(markup);
  if (polygon) {
    const nums = polygon[1]!.trim().split(/[\s,]+/).map(Number);
    const xs = nums.filter((_, i) => i % 2 === 0);
    const ys = nums.filter((_, i) => i % 2 === 1);
    return { x: (Math.min(...xs) + Math.max(...xs)) / 2, y: (Math.min(...ys) + Math.max(...ys)) / 2 };
  }
  const text = /<text\b[^>]*\bx="(-?[\d.]+)"[^>]*\by="(-?[\d.]+)"/.exec(markup);
  if (text) return { x: Number(text[1]), y: Number(text[2]) };
  return null;
}

/**
 * Reads nodes and edges out of Graphviz SVG markup. Each `<g class="node|edge">`
 * starts with a `<title>` naming the node or `a->b`; a node's markup runs until
 * the next node, edge or cluster group. Duplicate edges (several labelled
 * conditions between the same two stages) are kept once.
 */
export function parseGraphvizSvg(svg: string): MetroGraph {
  const groupRe = /<g\b[^>]*\bclass="(node|edge|cluster)(?:\s[^"]*)?"[^>]*>\s*<title>([\s\S]*?)<\/title>/g;
  const matches = [...svg.matchAll(groupRe)];
  const nodes: MetroGraphNode[] = [];
  const edges: MetroGraphEdge[] = [];
  const seenEdges = new Set<string>();
  matches.forEach((match, i) => {
    const kind = match[1];
    const title = decodeEntities(match[2]!).trim();
    const start = match.index! + match[0].length;
    const end = i + 1 < matches.length ? matches[i + 1]!.index! : svg.length;
    const body = svg.slice(start, end);
    if (kind === "node") {
      const texts = [...body.matchAll(/<text\b[^>]*>([\s\S]*?)<\/text>/g)].map((t) => decodeEntities(t[1]!).trim());
      const centre = shapeCentre(body) ?? { x: 0, y: 0 };
      nodes.push({ id: title, label: texts.filter(Boolean).join(" ") || title, ...centre });
    } else if (kind === "edge") {
      const parts = title.split(/->|--/);
      if (parts.length !== 2) return;
      const from = endpointId(parts[0]!);
      const to = endpointId(parts[1]!);
      const key = `${from}\u0000${to}`;
      if (seenEdges.has(key)) return;
      seenEdges.add(key);
      edges.push({ from, to });
    }
  });
  return { nodes, edges };
}

/** Longest label that still fits under a station before we fall back to a shorter name. */
const MAX_LABEL = 22;

/**
 * Short station name for the plan. Long gate prompts are cut at their first
 * question mark or colon when that is short enough, otherwise the node id
 * stands in (`triage_gate` → `triage gate`).
 */
export function stationLabel(node: { id: string; label: string }): string {
  const label = node.label.replace(/\s+/g, " ").trim();
  if (label.length <= MAX_LABEL) return label;
  const head = /^[^:?]+[:?]?/.exec(label)?.[0].replace(/:$/, "").trim();
  if (head && head.length <= MAX_LABEL) return head;
  return node.id.replace(/[_-]+/g, " ");
}

/** Groups Graphviz rank coordinates into columns; nodes of one rank share a centre line. */
function columnsByRank(nodes: MetroGraphNode[], direction: MetroDirection): Map<string, number> {
  const coord = (n: MetroGraphNode) => (direction === "LR" ? n.x : n.y);
  const values = [...new Set(nodes.map((n) => Math.round(coord(n))))].sort((a, b) => a - b);
  const colOfValue = new Map<number, number>();
  let col = -1;
  let prev = Number.NEGATIVE_INFINITY;
  for (const v of values) {
    if (v - prev > 2) col += 1;
    colOfValue.set(v, col);
    prev = v;
  }
  return new Map(nodes.map((n) => [n.id, colOfValue.get(Math.round(coord(n)))!]));
}

/** Lane search order away from the main line, starting on the side of `side` (+1 below, -1 above). */
function laneCandidates(side: number): number[] {
  const first = side < 0 ? -1 : 1;
  const out: number[] = [];
  for (let d = 1; d <= 64; d++) out.push(first * d, -first * d);
  return out;
}

/**
 * Lays the graph out as a network plan. The main line is the longest forward
 * path from `start` to `exit`; every remaining forward edge becomes part of a
 * branch line that leaves an existing station, runs on its own lane through any
 * stations not yet placed and rejoins the network where it reaches a placed
 * station. Branch lanes alternate below and above the main line and are reused
 * where their column spans do not overlap.
 */
export function layoutMetro(graph: MetroGraph, direction: MetroDirection): MetroLayout {
  const colOf = columnsByRank(graph.nodes, direction);
  const nodeById = new Map(graph.nodes.map((n) => [n.id, n]));
  const known = graph.edges.filter((e) => nodeById.has(e.from) && nodeById.has(e.to));
  const forward = known.filter((e) => colOf.get(e.to)! > colOf.get(e.from)!);
  const loops = known.filter((e) => colOf.get(e.to)! <= colOf.get(e.from)!);
  const byCol = [...graph.nodes].sort((a, b) => colOf.get(a.id)! - colOf.get(b.id)!);
  const outOf = new Map<string, MetroGraphEdge[]>();
  for (const e of forward) outOf.set(e.from, [...(outOf.get(e.from) ?? []), e]);

  // Longest forward path still ahead of each node, to keep branches on their longest route.
  const ahead = new Map<string, number>();
  for (const n of [...byCol].reverse()) {
    ahead.set(n.id, Math.max(0, ...(outOf.get(n.id) ?? []).map((e) => 1 + ahead.get(e.to)!)));
  }

  const stations = new Map<string, MetroStation>();
  const usedLabels = new Set<string>();
  const place = (id: string, lane: number) => {
    const node = nodeById.get(id)!;
    // Two stations of one name (a stage and its gate) are told apart by the gate's id.
    let label = stationLabel(node);
    if (usedLabels.has(label)) label = id.replace(/[_-]+/g, " ");
    usedLabels.add(label);
    stations.set(id, { id, label, col: colOf.get(id)!, lane });
  };
  const covered = new Set<MetroGraphEdge>();
  const lines: MetroLine[] = [];
  const addLine = (lane: number, ids: string[]) => {
    const index = lines.length;
    lines.push({ index, color: METRO_LINE_COLORS[index % METRO_LINE_COLORS.length]!, lane, stations: ids });
  };

  // Column spans already taken by a horizontal track, per lane.
  const occupied = new Map<number, Array<[number, number]>>();
  const laneFree = (lane: number, s: number, e: number) =>
    (occupied.get(lane) ?? []).every(([a, b]) => e <= a || s >= b) &&
    ![...stations.values()].some((st) => st.lane === lane && st.col > s && st.col < e);

  // Main line: longest forward path from start to exit (or to the farthest node).
  const origin = nodeById.has("start") ? "start" : byCol[0]?.id;
  if (origin) {
    const dist = new Map<string, number>([[origin, 0]]);
    const pred = new Map<string, MetroGraphEdge>();
    for (const n of byCol) {
      const d = dist.get(n.id);
      if (d === undefined) continue;
      for (const e of outOf.get(n.id) ?? []) {
        if ((dist.get(e.to) ?? -1) < d + 1) {
          dist.set(e.to, d + 1);
          pred.set(e.to, e);
        }
      }
    }
    let terminus = dist.has("exit") ? "exit" : origin;
    if (terminus === origin) {
      for (const [id, d] of dist) if (d > dist.get(terminus)!) terminus = id;
    }
    const ids = [terminus];
    for (let e = pred.get(terminus); e; e = pred.get(e.from)) {
      covered.add(e);
      ids.unshift(e.from);
    }
    for (const id of ids) place(id, 0);
    addLine(0, ids);
    occupied.set(0, [[colOf.get(ids[0]!)!, colOf.get(terminus)!]]);
  }

  for (;;) {
    const open = forward.filter((e) => !covered.has(e));
    if (open.length === 0) break;
    // Branches that bring new stations go first, so they get the lanes nearest the main line.
    const rank = (e: MetroGraphEdge) => (stations.has(e.to) ? 1 : 0);
    open.sort(
      (a, b) =>
        rank(a) - rank(b) || colOf.get(a.from)! - colOf.get(b.from)! || colOf.get(a.to)! - colOf.get(b.to)!,
    );
    const first = open.find((e) => stations.has(e.from)) ?? open[0]!;
    covered.add(first);
    const ids = [first.from, first.to];
    let cur = first.to;
    while (!stations.has(cur)) {
      const next = (outOf.get(cur) ?? [])
        .filter((e) => !covered.has(e))
        .sort((a, b) => ahead.get(b.to)! - ahead.get(a.to)! || colOf.get(a.to)! - colOf.get(b.to)!)[0];
      if (!next) break;
      covered.add(next);
      ids.push(next.to);
      cur = next.to;
    }
    const s = colOf.get(ids[0]!)!;
    const e = colOf.get(ids[ids.length - 1]!)!;
    const fromLane = stations.get(ids[0]!)?.lane ?? 0;
    const toLane = stations.get(ids[ids.length - 1]!)?.lane;
    const connector = ids.every((id) => stations.has(id));
    let lane: number;
    if (connector && e - s <= 1) {
      // Neighbouring columns: a single diagonal, no track of its own.
      lane = toLane!;
    } else {
      const preferred = connector ? [toLane!, fromLane] : [];
      lane = [...preferred, ...laneCandidates(fromLane)].find((l) => laneFree(l, s, e))!;
      occupied.set(lane, [...(occupied.get(lane) ?? []), [s, e]]);
    }
    for (const id of ids) if (!stations.has(id)) place(id, lane);
    addLine(lane, ids);
  }

  // Nodes no forward edge reaches or leaves (isolated stages) still get a station.
  for (const n of byCol) {
    if (stations.has(n.id)) continue;
    const col = colOf.get(n.id)!;
    const lane = laneCandidates(1).find((l) => laneFree(l, col, col))!;
    occupied.set(lane, [...(occupied.get(lane) ?? []), [col, col]]);
    place(n.id, lane);
  }

  // Connector lines own a lane without stations on it, so their tracks count too.
  const lanes = [...[...stations.values()].map((s) => s.lane), ...lines.map((l) => l.lane)];
  return {
    stations,
    lines,
    loops,
    columns: Math.max(0, ...colOf.values()) + 1,
    minLane: Math.min(0, ...lanes),
    maxLane: Math.max(0, ...lanes),
  };
}

export interface Point {
  x: number;
  y: number;
}

/**
 * Octilinear track from `a` to `b` that runs horizontally on `trackY`: a 45°
 * diagonal leaves `a` when it sits off the track, a second one reaches `b`.
 * Falls back to a smooth S-curve when the columns are too close for both bends.
 */
export function trackPath(a: Point, b: Point, trackY: number): string {
  const up = Math.abs(a.y - trackY);
  const down = Math.abs(b.y - trackY);
  if (b.x - a.x < up + down) {
    const mid = (b.x - a.x) / 2;
    return `M ${a.x} ${a.y} C ${a.x + mid} ${a.y}, ${b.x - mid} ${b.y}, ${b.x} ${b.y}`;
  }
  const pts: Point[] = [a];
  if (up > 0) pts.push({ x: a.x + up, y: trackY });
  if (down > 0) pts.push({ x: b.x - down, y: trackY });
  pts.push(b);
  return pts.map((p, i) => `${i === 0 ? "M" : "L"} ${p.x} ${p.y}`).join(" ");
}

/** Return track for a loop edge: a U-shaped curve under the plan from `a` back to `b`. */
export function loopPath(a: Point, b: Point, bottomY: number): string {
  if (a.x === b.x && a.y === b.y) {
    return `M ${a.x} ${a.y} C ${a.x + 18} ${a.y + 26}, ${a.x - 18} ${a.y + 26}, ${a.x} ${a.y}`;
  }
  return `M ${a.x} ${a.y} C ${a.x} ${bottomY}, ${b.x} ${bottomY}, ${b.x} ${b.y}`;
}

/** The minimum a stage needs to say where the train is. */
export interface MetroStageVisit {
  nodeId: string;
  status: string;
  startedAt: string | null;
  visit: number;
}

/** Where the run's train is: travelling from one stage to the stage that is running now. */
export interface MetroTrain {
  from: string | null;
  to: string;
}

const RUNNING = new Set(["running", "retrying"]);

/**
 * Locates the train: the most recently started running stage is its next stop;
 * it departed from the graph predecessor of that stage which started last
 * before it. Returns null when no stage is running.
 */
export function findTrain(edges: readonly MetroGraphEdge[], stages: readonly MetroStageVisit[]): MetroTrain | null {
  const time = (s: MetroStageVisit) => (s.startedAt ? Date.parse(s.startedAt) : Number.NEGATIVE_INFINITY);
  const running = stages
    .filter((s) => RUNNING.has(s.status))
    .sort((a, b) => time(b) - time(a) || b.visit - a.visit)[0];
  if (!running) return null;
  const preds = new Set(edges.filter((e) => e.to === running.nodeId).map((e) => e.from));
  const departed = stages
    .filter((s) => s !== running && preds.has(s.nodeId) && time(s) <= time(running))
    .sort((a, b) => time(b) - time(a) || b.visit - a.visit)[0];
  return { from: departed?.nodeId ?? null, to: running.nodeId };
}
