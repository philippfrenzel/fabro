import { describe, expect, test } from "bun:test";

import { findTrain, layoutMetro, parseGraphvizSvg, stationLabel, trackPath } from "./metro-map";

/** Graphviz-shaped markup for an LR graph; `x` is the rank coordinate. */
function svgOf(nodes: Array<[id: string, label: string, x: number, y: number]>, edges: Array<[string, string]>): string {
  const nodeMarkup = nodes.map(
    ([id, label, x, y], i) =>
      `<g id="node${i}" class="node ${id}">\n<title>${id}</title>\n<ellipse fill="none" cx="${x}" cy="${y}" rx="30" ry="18"/>\n<text x="${x}" y="${y}">${label}</text>\n</g>`,
  );
  const edgeMarkup = edges.map(
    ([a, b], i) => `<g id="edge${i}" class="edge">\n<title>${a}&#45;&gt;${b}</title>\n<path d="M0,0"/>\n</g>`,
  );
  return `<svg><g id="graph0" class="graph"><title>G</title>${[...nodeMarkup, ...edgeMarkup].join("\n")}</g></svg>`;
}

// start → plan → build → exit, with a review branch build → review → exit,
// a shortcut plan → exit, and a fix loop review → build.
const SVG = svgOf(
  [
    ["start", "Start", 0, 0],
    ["plan", "Plan", 100, 0],
    ["build", "Build &amp; test", 200, 0],
    ["review", "Review", 300, 40],
    ["exit", "Exit", 400, 0],
  ],
  [
    ["start", "plan"],
    ["plan", "build"],
    ["build", "review"],
    ["build", "review"],
    ["review", "exit"],
    ["plan", "exit"],
    ["review", "build"],
  ],
);

describe("parseGraphvizSvg", () => {
  test("reads nodes with decoded labels and centres, and de-duplicates edges", () => {
    const graph = parseGraphvizSvg(SVG);
    expect(graph.nodes.map((n) => n.id)).toEqual(["start", "plan", "build", "review", "exit"]);
    expect(graph.nodes[2]).toEqual({ id: "build", label: "Build & test", x: 200, y: 0 });
    expect(graph.edges).toHaveLength(6);
    expect(graph.edges).toContainEqual({ from: "review", to: "build" });
  });

  test("strips ports from edge endpoints", () => {
    const graph = parseGraphvizSvg(
      '<g id="edge1" class="edge"><title>a:out&#45;&gt;b:in:n</title></g>',
    );
    expect(graph.edges).toEqual([{ from: "a", to: "b" }]);
  });
});

describe("layoutMetro", () => {
  const layout = layoutMetro(parseGraphvizSvg(SVG), "LR");

  test("runs the main line along the longest path from start to exit", () => {
    expect(layout.lines[0]!.stations).toEqual(["start", "plan", "build", "review", "exit"]);
    expect(layout.lines[0]!.lane).toBe(0);
    expect([...layout.stations.values()].every((s) => s.lane === 0)).toBe(true);
  });

  test("gives a shortcut between two placed stations its own lane", () => {
    const shortcut = layout.lines.find((l) => l.stations.join(">") === "plan>exit");
    expect(shortcut).toBeDefined();
    expect(shortcut!.lane).not.toBe(0);
  });

  test("treats backwards edges as loops", () => {
    expect(layout.loops).toEqual([{ from: "review", to: "build" }]);
    expect(layout.columns).toBe(5);
  });

  test("places stations a branch brings on the branch's lane", () => {
    const branched = layoutMetro(
      parseGraphvizSvg(
        svgOf(
          [
            ["start", "Start", 0, 0],
            ["a", "A", 100, 0],
            ["b", "B", 100, 60],
            ["exit", "Exit", 200, 0],
          ],
          [
            ["start", "a"],
            ["start", "b"],
            ["a", "exit"],
            ["b", "exit"],
          ],
        ),
      ),
      "LR",
    );
    expect(branched.lines).toHaveLength(2);
    expect(branched.lines[1]!.stations).toEqual(["start", "b", "exit"]);
    expect(branched.stations.get("b")!.lane).toBe(1);
    expect(branched.stations.get("b")!.col).toBe(1);
  });
});

describe("stationLabel", () => {
  test("keeps short labels and shortens long gate prompts", () => {
    expect(stationLabel({ id: "plan", label: "Plan" })).toBe("Plan");
    expect(stationLabel({ id: "ship_gate", label: "Ship this change?" })).toBe("Ship this change?");
    expect(stationLabel({ id: "adr_gate", label: "ADR: accept the proposed decision record above" })).toBe("ADR");
    expect(stationLabel({ id: "answer", label: "Your answer to the question above (free text = your own answer)" })).toBe(
      "answer",
    );
  });
});

describe("trackPath", () => {
  test("bends off the station onto the track at 45 degrees", () => {
    expect(trackPath({ x: 0, y: 0 }, { x: 200, y: 0 }, 60)).toBe("M 0 0 L 60 60 L 140 60 L 200 0");
    expect(trackPath({ x: 0, y: 0 }, { x: 200, y: 60 }, 60)).toBe("M 0 0 L 60 60 L 200 60");
  });

  test("draws an S-curve when the columns are too close for the bends", () => {
    expect(trackPath({ x: 0, y: 0 }, { x: 50, y: 0 }, 60)).toBe("M 0 0 C 25 0, 25 0, 50 0");
  });
});

describe("findTrain", () => {
  const edges = [
    { from: "plan", to: "build" },
    { from: "review", to: "build" },
    { from: "build", to: "review" },
  ];
  const visit = (nodeId: string, status: string, startedAt: string, n = 1) => ({ nodeId, status, startedAt, visit: n });

  test("runs from the predecessor that started last to the running stage", () => {
    const train = findTrain(edges, [
      visit("plan", "succeeded", "2026-12-13T10:00:00Z"),
      visit("build", "succeeded", "2026-12-13T10:05:00Z"),
      visit("review", "succeeded", "2026-12-13T10:10:00Z"),
      visit("build", "running", "2026-12-13T10:15:00Z", 2),
    ]);
    expect(train).toEqual({ from: "review", to: "build" });
  });

  test("is null when nothing runs", () => {
    expect(findTrain(edges, [visit("plan", "succeeded", "2026-12-13T10:00:00Z")])).toBeNull();
  });

  test("waits at the station when no predecessor ran", () => {
    expect(findTrain(edges, [visit("plan", "running", "2026-12-13T10:00:00Z")])).toEqual({ from: null, to: "plan" });
  });
});

describe("layoutMetro lane bounds", () => {
  test("include lanes that only carry a connector track", () => {
    const layout = layoutMetro(parseGraphvizSvg(SVG), "LR");
    const shortcut = layout.lines.find((l) => l.stations.join(">") === "plan>exit")!;
    expect(layout.minLane).toBeLessThanOrEqual(shortcut.lane);
    expect(layout.maxLane).toBeGreaterThanOrEqual(shortcut.lane);
    expect(layout.maxLane - layout.minLane).toBeGreaterThan(0);
  });
});
