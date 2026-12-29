import { describe, expect, test } from "bun:test";

import { isCurrentArea, navigation } from "./navigation";

/** Names of the entries marked as current for a path. */
function currentAreas(pathname: string): string[] {
  return navigation.filter((item) => isCurrentArea(item, pathname)).map((item) => item.name);
}

describe("isCurrentArea", () => {
  test("marks the area a page belongs to", () => {
    expect(currentAreas("/runs")).toEqual(["Tasks"]);
    expect(currentAreas("/runs/01ABC/stages")).toEqual(["Tasks"]);
    expect(currentAreas("/insights/costs")).toEqual(["Costs"]);
  });

  test("hooks belong to Automations", () => {
    expect(currentAreas("/hooks")).toEqual(["Automations"]);
  });

  test("a page outside every area marks none", () => {
    expect(currentAreas("/profile")).toEqual([]);
    expect(currentAreas("/runsheet")).toEqual([]);
  });
});
