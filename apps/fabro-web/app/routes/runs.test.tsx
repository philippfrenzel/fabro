import { describe, expect, test } from "bun:test";
import type { BoardColumn, Run } from "@qltysh/fabro-api-client";

import {
  buildFilterOptions,
  loadStoredRunsWorkspaceSearchParams,
  persistRunsWorkspacePreferences,
  RUNS_PREFERENCES_STORAGE_KEY,
  runsQuickStartCommands,
  shouldRefreshBoardForEvent,
  workingSentence,
} from "./runs";
import { summarizeBatchLifecycleAction } from "../components/runs-list/batch-lifecycle";
import { buildBoard } from "../lib/board-lanes";
import { mapRunListItem } from "../data/runs";
import { TEST_PRINCIPAL, makeUsage } from "../lib/test-fixtures";

function boardRun(id: string, column: BoardColumn): Run {
  const status =
    column === "blocked"
      ? { kind: "blocked" as const, blocked_reason: "human_input_required" as const }
      : column === "succeeded"
        ? { kind: "succeeded" as const, reason: "completed" }
      : column === "failed"
        ? { kind: "failed" as const, reason: "workflow_error" as const }
        : column === "pending"
          ? { kind: "pending" as const, reason: "approval_required" as const }
          : column === "runnable"
            ? { kind: "runnable" as const }
            : column === "initializing"
              ? { kind: "starting" as const }
              : { kind: "running" as const };
  return {
    id,
    goal:             `Run ${id}`,
    title:            `Run ${id}`,
    workflow:         { slug: "test", name: "Test", graph_name: null, node_count: 0, edge_count: 0 },
    automation:       null,
    repository:       { name: "repo", origin_url: null, provider: "unknown" },
    created_by:       TEST_PRINCIPAL,
    origin:           { kind: "api" },
    labels:           {},
    lifecycle:        {
      status,
      approval: null,
      pending_control: null,
      queue_position:  null,
      error:           null,
      archived:        column === "archived",
      archived_at:     column === "archived" ? "2026-04-19T12:05:00Z" : null,
    },
    sandbox:          null,
    models:           [],
    source_directory: null,
    timestamps:       {
      created_at:     "2026-04-19T12:00:00Z",
      started_at:     null,
      last_event_at:  null,
      completed_at:   null,
    },
    usage:          makeUsage(),
    size:             "XS",
    diff:             null,
    pull_request:     null,
    current_question: null,
    superseded_by:    null,
    retried_from:     null,
    links:            { web: null },
  };
}

describe("runs route", () => {
  test("refreshes for the lifecycle, the blocking question and the answer", () => {
    expect(shouldRefreshBoardForEvent("run.created")).toBe(true);
    expect(shouldRefreshBoardForEvent("run.lifecycle")).toBe(true);
    expect(shouldRefreshBoardForEvent("invocation.cancel.requested")).toBe(true);
    expect(shouldRefreshBoardForEvent("run.archived")).toBe(true);
    expect(shouldRefreshBoardForEvent("run.unarchived")).toBe(true);
    expect(shouldRefreshBoardForEvent("run.title")).toBe(true);
    expect(shouldRefreshBoardForEvent("wait.state.changed")).toBe(true);
    expect(shouldRefreshBoardForEvent("interview.answered")).toBe(true);
    expect(shouldRefreshBoardForEvent("step.progress.recorded")).toBe(false);
  });

  test("includes the configured server argument for GitHub-auth quick starts", () => {
    expect(runsQuickStartCommands(true, "http://127.0.0.1:32276")).toEqual([
      "fabro auth login --server http://127.0.0.1:32276",
      "fabro repo init",
      "fabro run hello",
    ]);
  });

  test("does not show a placeholder server when system info is unavailable", () => {
    expect(runsQuickStartCommands(true)).toEqual([
      "fabro repo init",
      "fabro run hello",
    ]);
  });

  test("summarizes successful batch archive and unarchive actions", () => {
    expect(
      summarizeBatchLifecycleAction("Archive", { requested: 2, succeeded: 2, failed: 0 }),
    ).toEqual({ message: "Archived 2 tasks." });
    expect(
      summarizeBatchLifecycleAction("Unarchive", { requested: 1, succeeded: 1, failed: 0 }),
    ).toEqual({ message: "Unarchived 1 task." });
    expect(
      summarizeBatchLifecycleAction("Delete", { requested: 3, succeeded: 3, failed: 0 }),
    ).toEqual({ message: "Deleted 3 tasks." });
  });

  test("summarizes partial and failed batch lifecycle actions", () => {
    expect(
      summarizeBatchLifecycleAction("Archive", { requested: 3, succeeded: 2, failed: 1 }),
    ).toEqual({
      message: "Archived 2 of 3 tasks. 1 failed.",
      tone:    "error",
    });
    expect(
      summarizeBatchLifecycleAction("Unarchive", { requested: 2, succeeded: 0, failed: 2 }),
    ).toEqual({
      message: "Couldn't unarchive 2 tasks. Try again.",
      tone:    "error",
    });
    expect(
      summarizeBatchLifecycleAction("Delete", { requested: 4, succeeded: 3, failed: 1 }),
    ).toEqual({
      message: "Deleted 3 of 4 tasks. 1 failed.",
      tone:    "error",
    });
    expect(
      summarizeBatchLifecycleAction("Delete", { requested: 2, succeeded: 0, failed: 2 }),
    ).toEqual({
      message: "Couldn't delete 2 tasks. Try again.",
      tone:    "error",
    });
  });
});

describe("workingSentence", () => {
  test("counts what is in progress in words", () => {
    const board = (count: number) =>
      buildBoard(Array.from({ length: count }, (_, i) => boardRun(`run-${i}`, "running")), false);
    expect(workingSentence(board(0))).toBe("Nothing is being worked on right now.");
    expect(workingSentence(board(1))).toBe("One task is being worked on.");
    expect(workingSentence(board(3))).toBe("3 tasks are being worked on.");
  });
});

describe("runs route filter options", () => {
  function runWith(id: string, repoName: string, workflowName: string): Run {
    const run = boardRun(id, "running");
    return {
      ...run,
      repository: { ...run.repository, name: repoName },
      workflow:   { ...run.workflow, name: workflowName },
    };
  }

  test("derives sorted unique options from run items", () => {
    const items = [
      runWith("a", "qlty/beta", "release"),
      runWith("b", "qlty/alpha", "hello"),
      runWith("c", "qlty/beta", "release"),
    ].map(mapRunListItem);

    expect(buildFilterOptions(items, (item) => item.repo, "all")).toEqual(["alpha", "beta"]);
    expect(buildFilterOptions(items, (item) => item.workflow, "all")).toEqual([
      "hello",
      "release",
    ]);
  });

  test("keeps the active selection when no loaded run matches it", () => {
    const items = [runWith("a", "qlty/beta", "release")].map(mapRunListItem);

    expect(buildFilterOptions(items, (item) => item.repo, "gamma")).toEqual(["beta", "gamma"]);
    expect(buildFilterOptions([], (item) => item.workflow, "release")).toEqual(["release"]);
  });
});

describe("runs route workspace preferences", () => {
  class MemoryStorage {
    values = new Map<string, string>();

    getItem(key: string) {
      return this.values.get(key) ?? null;
    }

    setItem(key: string, value: string) {
      this.values.set(key, value);
    }
  }

  test("missing storage returns default search params", () => {
    expect(loadStoredRunsWorkspaceSearchParams(null).toString()).toBe("");
  });

  test("invalid stored values are ignored", () => {
    const storage = new MemoryStorage();
    storage.setItem(
      RUNS_PREFERENCES_STORAGE_KEY,
      JSON.stringify({
        version:   1,
        view:      "table",
        created:   "tomorrow",
        archived:  "yes",
        sort:      "branch",
        direction: "sideways",
        size:      999,
        hide:      "repo,unknown,elapsed",
        page:      12,
      }),
    );

    expect(loadStoredRunsWorkspaceSearchParams(storage).toString()).toBe("hide=repo%2Celapsed");
  });

  test("valid stored preferences produce canonical URL params", () => {
    const storage = new MemoryStorage();
    storage.setItem(
      RUNS_PREFERENCES_STORAGE_KEY,
      JSON.stringify({
        version:   1,
        view:      "list",
        search:    "retry failures",
        repo:      "qlty/fabro",
        workflow:  "release",
        created:   "7d",
        status:    "blocked,running",
        archived:  true,
        sort:      "updated_at",
        direction: "asc",
        size:      50,
        hide:      "repo,changes",
        page:      4,
      }),
    );

    expect(loadStoredRunsWorkspaceSearchParams(storage).toString()).toBe(
      "view=list&search=retry+failures&repo=qlty%2Ffabro&workflow=release&created=7d&status=blocked%2Crunning&archived=1&sort=updated_at&direction=asc&size=50&hide=repo%2Cchanges",
    );
  });

  test("stored archived in a status string migrates into the standalone archived toggle", () => {
    const storage = new MemoryStorage();
    storage.setItem(
      RUNS_PREFERENCES_STORAGE_KEY,
      JSON.stringify({ version: 1, view: "list", status: "running,archived" }),
    );

    const params = loadStoredRunsWorkspaceSearchParams(storage);
    expect(params.get("view")).toBe("list");
    // The "archived" token is stripped out of the status filter and flipped
    // into the separate archived toggle so the two controls don't entangle.
    expect(params.get("status")).toBe("running");
    expect(params.get("archived")).toBe("1");
  });

  test("persisting preferences omits page and stores canonical values", () => {
    const storage = new MemoryStorage();

    persistRunsWorkspacePreferences(
      {
        version:   1,
        view:      "columns",
        search:    "abc",
        repo:      "all",
        workflow:  "all",
        created:   "1d",
        status:    new Set<BoardColumn>(["running", "blocked"]),
        archived:  false,
        sort:      "created_at",
        direction: "asc",
        size:      100,
        hide:      "repo,workflow",
        page:      9,
      },
      storage,
    );

    expect(JSON.parse(storage.getItem(RUNS_PREFERENCES_STORAGE_KEY) ?? "{}")).toEqual({
      version:   1,
      view:      "columns",
      search:    "abc",
      repo:      "all",
      workflow:  "all",
      created:   "1d",
      status:    "blocked,running",
      archived:  false,
      sort:      "created_at",
      direction: "asc",
      size:      100,
      hide:      "repo,workflow",
    });
  });
});
