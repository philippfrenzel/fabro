import { describe, expect, test } from "bun:test";
import { matchRoutes, type RouteObject } from "react-router";

import InstallApp from "./install-app";
import { installRoutes } from "./install-router";

/** The page component that `path` loads in install mode. */
async function pageComponent(path: string) {
  const page = matchRoutes(installRoutes, path)?.at(-1)?.route;
  const loaded = await (page?.lazy as () => Promise<RouteObject>)();
  return loaded.Component;
}

describe("install router", () => {
  test("mounts the install app for the root and install paths", async () => {
    expect(await pageComponent("/")).toBe(InstallApp);
    expect(await pageComponent("/install")).toBe(InstallApp);
    expect(await pageComponent("/install/welcome")).toBe(InstallApp);
  });
});
