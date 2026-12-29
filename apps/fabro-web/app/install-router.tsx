import type { RouteObject } from "react-router";

import Root, { ErrorBoundary as RootErrorBoundary } from "./root";
import { importChunk } from "./lib/import-chunk";

/** Loads the setup wizard on demand, so the normal app doesn't ship it. */
async function loadInstallApp() {
  const module = await importChunk(() => import("./install-app"));
  return { Component: module.default };
}

export const installRoutes: RouteObject[] = [
  {
    path: "/",
    Component: Root,
    ErrorBoundary: RootErrorBoundary,
    HydrateFallback: () => null,
    children: [
      {
        index: true,
        lazy: loadInstallApp,
      },
      {
        path: "*",
        lazy: loadInstallApp,
      },
    ],
  },
];
