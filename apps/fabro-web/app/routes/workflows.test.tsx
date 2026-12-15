import { afterEach, beforeEach, describe, expect, mock, test } from "bun:test";
import type { PaginatedWorkflowListResponse } from "@qltysh/fabro-api-client";
import TestRenderer, { act } from "react-test-renderer";
import { MemoryRouter } from "react-router";

import { setupReactTestEnv } from "../lib/test-utils";

let workflows: PaginatedWorkflowListResponse | undefined;
let workflowsError: Error | undefined;
let teardownReactTestEnv: (() => void) | undefined;

mock.module("../lib/queries", () => ({
  useWorkflows: () => ({ data: workflows, error: workflowsError, mutate: () => {} }),
}));

const { default: Workflows } = await import("./workflows");

const mountedRenderers: TestRenderer.ReactTestRenderer[] = [];

function renderWorkflows() {
  let renderer: TestRenderer.ReactTestRenderer | undefined;
  act(() => {
    renderer = TestRenderer.create(
      <MemoryRouter initialEntries={["/workflows"]}>
        <Workflows />
      </MemoryRouter>,
    );
  });
  mountedRenderers.push(renderer!);
  return renderer!;
}

function textContent(node: ReturnType<TestRenderer.ReactTestRenderer["toJSON"]>): string {
  if (node == null || typeof node === "boolean") return "";
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(textContent).join("");
  return node.children?.map(textContent).join("") ?? "";
}

describe("Workflows route", () => {
  beforeEach(() => {
    teardownReactTestEnv = setupReactTestEnv();
  });

  afterEach(() => {
    act(() => {
      for (const renderer of mountedRenderers.splice(0)) {
        renderer.unmount();
      }
    });
    workflows = undefined;
    workflowsError = undefined;
    teardownReactTestEnv?.();
    teardownReactTestEnv = undefined;
  });

  test("lists workflows, including ones that never ran, with links to their pages", () => {
    workflows = {
      data: [
        {
          name:        "agent-skills",
          slug:        "agent-skills",
          filename:    ".fabro/workflows/agent-skills/workflow.fabro",
          description: "Triage -> Ship",
          source:      "project",
          last_run:    { ran_at: "2026-12-12T10:00:00Z" },
          schedule:    null,
        },
        {
          name:        "GSD",
          slug:        "gsd",
          filename:    ".fabro/workflows/gsd/workflow.fabro",
          description: null,
          source:      "user",
          last_run:    null,
          schedule:    null,
        },
      ],
      pagination: { has_more: false, total: 2 },
    };

    const renderer = renderWorkflows();
    const text = textContent(renderer.toJSON());

    expect(text).toContain("agent-skills");
    expect(text).toContain("Triage -> Ship");
    expect(text).toContain("GSD");
    expect(text).toContain("never");
    expect(text).toContain("user");

    const links = renderer.root.findAll(
      (node) => node.type === "a" && typeof node.props.href === "string",
    );
    expect(links.map((link) => link.props.href)).toEqual([
      "/workflows/agent-skills",
      "/workflows/gsd",
    ]);
  });

  test("shows an empty state when the server finds no workflows", () => {
    workflows = { data: [], pagination: { has_more: false, total: 0 } };

    const text = textContent(renderWorkflows().toJSON());

    expect(text).toContain("No workflows found");
  });

  test("shows an error state when the list fails", () => {
    workflowsError = new Error("boom");

    const text = textContent(renderWorkflows().toJSON());

    expect(text).toContain("Couldn't load workflows");
  });
});
