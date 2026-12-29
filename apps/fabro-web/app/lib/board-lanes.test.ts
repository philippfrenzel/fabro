import { describe, expect, test } from "bun:test";
import type { BoardColumn, Run, RunStatus } from "@qltysh/fabro-api-client";

import { applyOrder, moveWithinLane } from "../components/board/board-view";
import { buildBoard, filterBoard, lanesForStatuses, type Lane } from "./board-lanes";
import { makeRun } from "./test-fixtures";

function run(id: string, status: RunStatus, archived = false): Run {
  const base = makeRun({ id });
  return { ...base, lifecycle: { ...base.lifecycle, status, archived } };
}

const asking = run("asks", { kind: "pending", reason: "approval_required" });
asking.lifecycle.approval = {
  state:         "pending",
  requested_at:  "2026-04-19T12:00:00Z",
  decided_at:    null,
  denial_reason: null,
};

const RUNS = [
  run("ready", { kind: "runnable" }),
  asking,
  run("works", { kind: "running" }),
  run("question", { kind: "blocked", blocked_reason: "human_input_required" }),
  run("broken", { kind: "failed", reason: "workflow_error" }),
  run("good", { kind: "succeeded", reason: "completed" }),
  run("old", { kind: "succeeded", reason: "completed" }, true),
];

const ids = (lanes: Lane[]) => Object.fromEntries(lanes.map((lane) => [lane.id, lane.items.map((item) => item.id)]));

describe("buildBoard", () => {
  test("puts what waits for a person above the lanes and sorts the rest", () => {
    const board = buildBoard(RUNS, false);
    expect(board.waiting.map((item) => item.id)).toEqual(["asks", "question"]);
    expect(ids(board.lanes)).toEqual({
      next:      ["ready"],
      running:   ["works"],
      failed:    ["broken"],
      succeeded: ["good"],
    });
  });

  test("shows the archive last, and only when asked for", () => {
    const { lanes } = buildBoard(RUNS, true);
    expect(lanes.at(-1)).toMatchObject({ id: "archived" });
    expect(ids(lanes).archived).toEqual(["old"]);
  });
});

describe("filterBoard", () => {
  test("filters tasks but keeps empty lanes", () => {
    const board = filterBoard(buildBoard(RUNS, false), (item) => item.id === "works");
    expect(board.waiting).toEqual([]);
    expect(board.lanes).toHaveLength(4);
  });
});

describe("lanesForStatuses", () => {
  const lanes = buildBoard(RUNS, false).lanes;

  test("an empty filter shows every lane", () => {
    expect(lanesForStatuses(lanes, new Set())).toHaveLength(4);
  });

  test("shows only the lanes the chosen statuses fall into", () => {
    const chosen = new Set<BoardColumn>(["pending", "failed"]);
    expect(lanesForStatuses(lanes, chosen).map((lane) => lane.id)).toEqual(["next", "failed"]);
  });
});

describe("order by hand", () => {
  const lanes = buildBoard(["a", "b", "c"].map((id) => run(id, { kind: "running" })), false).lanes;

  test("moves a card within its lane and remembers the order", () => {
    const moved = moveWithinLane(lanes, "c", "a");
    expect(ids(moved).running).toEqual(["c", "a", "b"]);
    expect(ids(applyOrder(lanes, ["c", "a", "b"])).running).toEqual(["c", "a", "b"]);
  });

  test("ignores a drop on a card of another lane", () => {
    expect(ids(moveWithinLane(lanes, "c", "elsewhere")).running).toEqual(["a", "b", "c"]);
  });

  test("tasks that arrive later go to the end", () => {
    expect(ids(applyOrder(lanes, ["b"])).running).toEqual(["b", "a", "c"]);
  });
});
