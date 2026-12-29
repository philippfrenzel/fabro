import { describe, expect, mock, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";

import * as queries from "../lib/queries";

let workflowQuery: { data?: unknown; error?: unknown; mutate: () => void };

mock.module("../lib/queries", () => ({
  ...queries,
  useWorkflow: () => workflowQuery,
}));

const { default: WorkflowDetailRoute } = await import("./workflow-detail");

/** The page's markup while its workflow query is in the given state. */
function render(query: { data?: unknown; error?: unknown }): string {
  workflowQuery = { ...query, mutate: () => undefined };
  return renderToStaticMarkup(
    <MemoryRouter>
      <WorkflowDetailRoute params={{ name: "gone" }} />
    </MemoryRouter>,
  );
}

describe("workflow detail", () => {
  test("says so when the workflow does not exist", () => {
    const html = render({ data: null });

    expect(html).toContain("Workflow not found");
    expect(html).not.toContain("Loading workflow");
  });

  test("offers a retry when loading fails for another reason", () => {
    const html = render({ error: new Error("boom") });

    expect(html).toContain("load the workflow");
    expect(html).toContain("Try again");
  });

  test("shows the loading state until an answer arrives", () => {
    expect(render({})).toContain("Loading workflow");
  });
});
