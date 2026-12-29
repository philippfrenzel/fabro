import type { Cost, Principal, Run, TokenCounts, Usage } from "@qltysh/fabro-api-client";

export const TEST_PRINCIPAL: Principal = {
  kind:        "user",
  identity:    { issuer: "fabro:test", subject: "test-user" },
  login:       "test",
  auth_method: "dev_token",
};

export function makeTokenCounts(overrides: Partial<TokenCounts> = {}): TokenCounts {
  return {
    input: 0,
    output: 0,
    reasoning: 0,
    cache_read: 0,
    cache_write: 0,
    ...overrides,
  };
}

/** A usage with the given token buckets and, when `cost` is given, a catalog cost. */
export function makeUsage(
  tokens: Partial<TokenCounts> = {},
  cost?: number | Cost,
): Usage {
  const usage: Usage = { tokens: makeTokenCounts(tokens) };
  if (typeof cost === "number") usage.cost = { usd_micros: cost, source: "catalog" };
  else if (cost) usage.cost = cost;
  return usage;
}

/** A run at work, as the server lists it. */
export function makeRun(overrides: Partial<Run> = {}): Run {
  const id = overrides.id ?? "run-1";
  return {
    id,
    children_count:   0,
    goal:             `Task ${id}`,
    title:            `Task ${id}`,
    workflow:         { slug: "release", name: "release", graph_name: null, node_count: 0, edge_count: 0 },
    automation:       null,
    repository:       { name: "qlty/fabro", origin_url: null, provider: "github" },
    created_by:       TEST_PRINCIPAL,
    origin:           { kind: "api" },
    labels:           {},
    lifecycle:        {
      status:          { kind: "running" },
      approval:        null,
      pending_control: null,
      queue_position:  null,
      error:           null,
      archived:        false,
      archived_at:     null,
    },
    sandbox:          null,
    models:           [],
    source_directory: null,
    timestamps:       {
      created_at:    "2026-04-19T12:00:00Z",
      started_at:    "2026-04-19T12:01:00Z",
      last_event_at: "2026-04-19T12:04:00Z",
      completed_at:  null,
    },
    timing:           null,
    usage:            makeUsage(),
    size:             "XS",
    ask_fabro:        { available: false, default_model: null, unavailable_reason: null },
    diff:             null,
    pull_request:     null,
    current_question: null,
    superseded_by:    null,
    retried_from:     null,
    links:            { web: null },
    ...overrides,
  };
}
