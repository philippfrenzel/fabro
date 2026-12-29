import { describe, expect, test } from "bun:test";
import type { CostInsightGroup, CostInsights } from "@qltysh/fabro-api-client";

import {
  costShare,
  forecastFor,
  groupByWorkflow,
  poolGroups,
  spendingByWorkflow,
  spendingSentence,
} from "./cost-insights";

const TOKENS = { input: 100, output: 10, reasoning: 0, cache_read: 0, cache_write: 0 };

function group(
  size: string | null,
  cost: { count: number; mean: number; median: number; p80: number } | null,
  workflow = "agent-skills",
): CostInsightGroup {
  return {
    workflow_slug: workflow,
    workflow_name: workflow,
    size,
    runs:          cost?.count ?? 1,
    priced_runs:   cost?.count ?? 0,
    cost:          cost
      ? {
          count:             cost.count,
          mean_usd_micros:   cost.mean,
          median_usd_micros: cost.median,
          p80_usd_micros:    cost.p80,
          min_usd_micros:    cost.median / 2,
          max_usd_micros:    cost.p80 * 2,
        }
      : null,
    mean_tokens:   TOKENS,
    stages:        [],
  };
}

describe("groupByWorkflow", () => {
  test("keeps the server order and groups sizes under their workflow", () => {
    const insights: CostInsights = {
      runs_considered: 3,
      groups:          [
        group("S", null, "agent-skills"),
        group("M", null, "agent-skills"),
        group(null, null, "superpowers"),
      ],
    };
    const workflows = groupByWorkflow(insights);
    expect(workflows.map((workflow) => workflow.key)).toEqual(["agent-skills", "superpowers"]);
    expect(workflows[0].groups.map((entry) => entry.size)).toEqual(["S", "M"]);
  });
});

describe("forecastFor", () => {
  const workflow = {
    key:    "agent-skills",
    name:   "agent-skills",
    slug:   "agent-skills",
    groups: [
      group("S", { count: 2, mean: 2_000_000, median: 2_000_000, p80: 3_000_000 }),
      group("L", { count: 2, mean: 8_000_000, median: 8_000_000, p80: 9_000_000 }),
    ],
  };

  test("uses the asked size when it has priced runs", () => {
    const forecast = forecastFor(workflow, "L");
    expect(forecast?.match).toBe("exact");
    expect(forecast?.group.cost?.median_usd_micros).toBe(8_000_000);
  });

  test("pools every size when the asked size has no runs", () => {
    const forecast = forecastFor(workflow, "M");
    expect(forecast?.match).toBe("all");
    expect(forecast?.group.cost?.count).toBe(4);
    expect(forecast?.group.cost?.mean_usd_micros).toBe(5_000_000);
    expect(forecast?.group.cost?.p80_usd_micros).toBe(9_000_000);
  });

  test("has nothing to say without priced runs", () => {
    expect(forecastFor({ ...workflow, groups: [group("M", null)] }, "M")).toBeNull();
    expect(forecastFor(undefined, "M")).toBeNull();
  });
});

describe("poolGroups", () => {
  test("returns a single group unchanged", () => {
    const only = group("S", null);
    expect(poolGroups([only])).toBe(only);
    expect(poolGroups([])).toBeNull();
  });
});

describe("costShare", () => {
  test("divides the stage cost by the run cost", () => {
    expect(costShare(250, 1_000)).toBe(0.25);
    expect(costShare(undefined, 1_000)).toBeNull();
    expect(costShare(250, 0)).toBeNull();
  });
});

describe("spendingByWorkflow", () => {
  const cost = (count: number, mean: number) => ({ count, mean, median: mean, p80: mean });
  const workflows = groupByWorkflow({
    runs_considered: 5,
    groups:          [
      group("S", cost(2, 1_000_000), "small"),
      group("S", cost(1, 3_000_000), "large"),
      group("L", cost(1, 5_000_000), "large"),
      group("M", null, "free"),
    ],
  });

  test("adds sizes up, largest first, without workflows that cost nothing", () => {
    expect(spendingByWorkflow(workflows).map(({ key, usdMicros, tasks }) => [key, usdMicros, tasks])).toEqual([
      ["large", 8_000_000, 2],
      ["small", 2_000_000, 2],
    ]);
  });

  test("names the workflow that took more than half", () => {
    const spending = spendingByWorkflow(workflows);
    expect(spendingSentence(spending)).toBe("For 4 finished tasks. More than half of it went into “large”.");
    expect(spendingSentence(spending.slice(1))).toBe("For 2 finished tasks.");
  });
});
