import { describe, expect, test } from "bun:test";
import type { RouteObject } from "react-router";

import { routes } from "./router";

function collectPaths(routeObjects: RouteObject[], prefix = ""): string[] {
  return routeObjects.flatMap((route) => {
    const path = route.index
      ? prefix || "/"
      : route.path
        ? route.path.startsWith("/")
          ? route.path
          : `${prefix}/${route.path}`.replace(/\/+/g, "/")
        : prefix;

    const childPaths = route.children ? collectPaths(route.children, path) : [];
    return route.path || route.index ? [path, ...childPaths] : childPaths;
  });
}

/** Every route object in the tree, parents first. */
function flatten(routeObjects: RouteObject[]): RouteObject[] {
  return routeObjects.flatMap((route) => [route, ...flatten(route.children ?? [])]);
}

describe("browser router", () => {
  test("uses /login for the sign-in page instead of the backend auth namespace", () => {
    const paths = collectPaths(routes);

    expect(paths).toContain("/login");
    expect(paths).not.toContain("/auth/login");
  });

  test("exposes /setup but not the removed /setup/complete route", () => {
    const paths = collectPaths(routes);

    expect(paths).toContain("/setup");
    expect(paths).not.toContain("/setup/complete");
  });

  test("exposes the monitoring settings page", () => {
    const paths = collectPaths(routes);

    expect(paths).toContain("/settings/monitoring");
  });

  test("exposes MCP server settings pages", () => {
    const paths = collectPaths(routes);

    expect(paths).toContain("/settings/mcps");
    expect(paths).toContain("/settings/mcps/new");
    expect(paths).toContain("/settings/mcps/:id/edit");
  });

  test("every page that loads on demand resolves to a component", async () => {
    const lazyRoutes = flatten(routes).filter((route) => route.lazy);
    expect(lazyRoutes.length).toBeGreaterThan(0);

    for (const route of lazyRoutes) {
      const loaded = await (route.lazy as () => Promise<RouteObject>)();
      expect(loaded.Component).toBeFunction();
    }
  });

  test("keeps the landing pages in the entry bundle", () => {
    const eager = flatten(routes).filter((route) => !route.lazy).map((route) => route.path);

    expect(eager).toContain("runs");
    expect(eager).toContain("login");
  });
});
