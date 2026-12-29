/**
 * Helpers for the cost-insights page: picking the group a forecast comes
 * from and summarising token counts. Kept free of React so they can be
 * unit-tested on their own.
 */
import type {
  CostInsightGroup,
  CostInsights,
  TokenCounts,
} from "@qltysh/fabro-api-client";

/** The sizes in their natural order, as the server sorts them. */
export const KNOWN_SIZES = ["XS", "S", "M", "L", "XL"] as const;

/** One workflow and the groups (one per size) of its finished runs. */
export interface WorkflowInsights {
  key:    string;
  name:   string;
  slug:   string | null;
  groups: CostInsightGroup[];
}

/** A stable key for a workflow: its slug, else its name. */
export function workflowKey(group: CostInsightGroup): string {
  return group.workflow_slug ?? group.workflow_name;
}

/** Group the server's per-size groups by workflow, keeping the server's order. */
export function groupByWorkflow(insights: CostInsights | undefined): WorkflowInsights[] {
  const workflows = new Map<string, WorkflowInsights>();
  for (const group of insights?.groups ?? []) {
    const key = workflowKey(group);
    let workflow = workflows.get(key);
    if (!workflow) {
      workflow = {
        key,
        name:   group.workflow_name,
        slug:   group.workflow_slug ?? null,
        groups: [],
      };
      workflows.set(key, workflow);
    }
    workflow.groups.push(group);
  }
  return [...workflows.values()];
}

/** What a workflow's finished tasks cost together. */
export interface WorkflowSpending {
  key: string;
  name: string;
  usdMicros: number;
  /** Tasks whose cost is known. */
  tasks: number;
}

/** Adds each workflow's groups up, largest amount first, without the free ones. */
export function spendingByWorkflow(workflows: readonly WorkflowInsights[]): WorkflowSpending[] {
  return workflows
    .map(({ key, name, groups }) => ({
      key,
      name,
      usdMicros: Math.round(sum(groups.map(({ cost }) => (cost ? cost.mean_usd_micros * cost.count : 0)))),
      tasks:     sum(groups.map(({ cost }) => cost?.count ?? 0)),
    }))
    .filter((entry) => entry.usdMicros > 0)
    .sort((a, b) => b.usdMicros - a.usdMicros);
}

/** One line on how many tasks the total covers and where most of it went. */
export function spendingSentence(spending: readonly WorkflowSpending[]): string {
  const tasks = sum(spending.map((entry) => entry.tasks));
  const covers = `For ${tasks} finished ${tasks === 1 ? "task" : "tasks"}.`;
  const total = sum(spending.map((entry) => entry.usdMicros));
  const top = spending[0];
  if (!top || spending.length < 2 || top.usdMicros * 2 <= total) return covers;
  return `${covers} More than half of it went into “${top.name}”.`;
}

/** The basis of a forecast: the group it reads from and how well it matches. */
export interface Forecast {
  group: CostInsightGroup;
  /** `exact` when the group has the asked size; `all` when it pools every size. */
  match: "exact" | "all";
}

/**
 * The forecast for a new run of `workflow` at `size`: that size's group
 * when it has priced runs, else the workflow's runs of every size pooled,
 * else nothing.
 */
export function forecastFor(
  workflow: WorkflowInsights | undefined,
  size: string | null,
): Forecast | null {
  if (!workflow) return null;
  const exact = workflow.groups.find((group) => (group.size ?? null) === size);
  if (exact?.cost) return { group: exact, match: "exact" };
  const pooled = poolGroups(workflow.groups);
  return pooled?.cost ? { group: pooled, match: "all" } : null;
}

/**
 * The workflow's groups pooled into one, for when the asked size has no
 * data. Costs are pooled by weighting each group's mean by its priced
 * runs; percentiles are taken as the worst group's, a cautious budget.
 */
export function poolGroups(groups: CostInsightGroup[]): CostInsightGroup | null {
  if (groups.length === 0) return null;
  if (groups.length === 1) return groups[0];
  const priced = groups.filter((group) => group.cost);
  const runs = sum(groups.map((group) => group.runs));
  const pricedRuns = sum(priced.map((group) => group.cost!.count));
  const weightedMean = (pick: (group: CostInsightGroup) => number) =>
    pricedRuns === 0
      ? 0
      : Math.round(sum(priced.map((group) => pick(group) * group.cost!.count)) / pricedRuns);
  return {
    workflow_slug: groups[0].workflow_slug,
    workflow_name: groups[0].workflow_name,
    size:          null,
    runs,
    priced_runs:   sum(groups.map((group) => group.priced_runs)),
    cost:
      priced.length === 0
        ? null
        : {
            count:             pricedRuns,
            mean_usd_micros:   weightedMean((group) => group.cost!.mean_usd_micros),
            median_usd_micros: weightedMean((group) => group.cost!.median_usd_micros),
            p80_usd_micros:    Math.max(...priced.map((group) => group.cost!.p80_usd_micros)),
            min_usd_micros:    Math.min(...priced.map((group) => group.cost!.min_usd_micros)),
            max_usd_micros:    Math.max(...priced.map((group) => group.cost!.max_usd_micros)),
          },
    mean_tokens:   groups[0].mean_tokens,
    median_wall_time_ms: null,
    stages:        [],
  };
}

/** Input tokens as a prompt sees them: uncached plus cache reads and writes. */
export function promptTokens(tokens: TokenCounts): number {
  return tokens.input + tokens.cache_read + tokens.cache_write;
}

/** Output tokens as they are priced: completion plus reasoning. */
export function completionTokens(tokens: TokenCounts): number {
  return tokens.output + tokens.reasoning;
}

/** A stage's share of its group's mean cost, 0..1; null without costs. */
export function costShare(stageMeanMicros: number | undefined, groupMeanMicros: number | undefined): number | null {
  if (stageMeanMicros == null || !groupMeanMicros) return null;
  return stageMeanMicros / groupMeanMicros;
}

function sum(values: number[]): number {
  return values.reduce((total, value) => total + value, 0);
}
