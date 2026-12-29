import { afterEach, beforeEach, describe, expect, mock, test } from "bun:test";
import TestRenderer, { act } from "react-test-renderer";
import { MemoryRouter } from "react-router";
import { SWRConfig } from "swr";

import type { IssueHookEvent, IssueHooksStatus } from "../lib/issue-hooks";
import { setupReactTestEnv, textContent } from "../lib/test-utils";

mock.module("../lib/queries", () => ({
  useRun: () => ({ data: { lifecycle: { status: { kind: "running" } } } }),
}));

const { default: Hooks } = await import("./hooks");
mock.restore();

const realFetch = globalThis.fetch;
let teardown: () => void;
let renderer: TestRenderer.ReactTestRenderer;

function event(overrides: Partial<IssueHookEvent> = {}): IssueHookEvent {
  return {
    at:      "2026-12-23T12:08:01+00:00",
    repo:    "example/app",
    issue:   3,
    outcome: "started",
    detail:  null,
    run_id:  "01RUN",
    ...overrides,
  };
}

function status(overrides: Partial<IssueHooksStatus> = {}): IssueHooksStatus {
  return {
    synced_at: "2026-12-23T12:14:53+00:00",
    repos:     [{ name: "example/other", state: "disabled" }, { name: "example/app", state: "active" }],
    events:    [event()],
    ...overrides,
  };
}

async function renderHooks(response: Response): Promise<string> {
  globalThis.fetch = mock(() => Promise.resolve(response)) as unknown as typeof fetch;
  await act(async () => {
    renderer = TestRenderer.create(
      <SWRConfig value={{ provider: () => new Map(), shouldRetryOnError: false }}>
        <MemoryRouter><Hooks /></MemoryRouter>
      </SWRConfig>,
    );
  });
  return textContent(renderer.root);
}

function hrefs(): string[] {
  return renderer.root.findAllByType("a").map((link) => link.props.href);
}

describe("Hooks", () => {
  beforeEach(() => { teardown = setupReactTestEnv(); });
  afterEach(() => {
    act(() => renderer.unmount());
    globalThis.fetch = realFetch;
    teardown();
  });

  test("links a started issue to its run and shows the run's status", async () => {
    const text = await renderHooks(Response.json(status()));
    expect(text).toContain("Started");
    expect(text).toContain("In progress");
    expect(hrefs()).toContain("https://github.com/example/app/issues/3");
    expect(hrefs()).toContain("/runs/01RUN");
  });

  test("says why a label started nothing", async () => {
    const text = await renderHooks(Response.json(status({
      events: [event({ outcome: "ignored", detail: "The issue was written by someone else.", run_id: null })],
    })));
    expect(text).toContain("Not started");
    expect(text).toContain("The issue was written by someone else.");
    expect(text).toContain("No task");
  });

  test("lists recently used repositories first and filters them", async () => {
    const text = await renderHooks(Response.json(status()));
    expect(text).toContain("2 repositories");
    expect(text).toContain("Disabled on GitHub");
    const issueLists = () => hrefs().filter((href) => href.endsWith("/issues"));
    expect(issueLists()).toEqual([
      "https://github.com/example/app/issues",
      "https://github.com/example/other/issues",
    ]);
    act(() => renderer.root.findByType("input").props.onChange({ target: { value: "OTH" } }));
    expect(issueLists()).toEqual(["https://github.com/example/other/issues"]);
  });

  test("shows empty states", async () => {
    const text = await renderHooks(Response.json(status({ events: [], repos: [], synced_at: null })));
    expect(text).toContain("No issue has been labelled yet.");
    expect(text).toContain("No repositories connected yet.");
  });

  test("shows an error when Fabro's own page answers instead of the service", async () => {
    const text = await renderHooks(new Response("<html></html>", { headers: { "content-type": "text/html" } }));
    expect(text).toContain("Couldn't load this page");
  });
});
