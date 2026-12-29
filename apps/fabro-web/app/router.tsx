import { createElement } from "react";
import { type RouteObject, useParams } from "react-router";

import Root, { ErrorBoundary as RootErrorBoundary } from "./root";
import * as RedirectHome from "./routes/redirect-home";
import * as AuthLogin from "./routes/auth-login";
import * as Runs from "./routes/runs";
import * as Workflows from "./routes/workflows";
import AppShellModule from "./layouts/app-shell";
import { importChunk } from "./lib/import-chunk";

type RouteModule = {
  default: React.ComponentType<any>;
  meta?: (args: any) => Array<{ title?: string }>;
  handle?: RouteObject["handle"];
  ErrorBoundary?: React.ComponentType<any>;
};

/**
 * The route's handle, with the page title from the module's `meta` added so
 * that the root route can apply it. A module that sets `ownsTitle` in its
 * handle names the document itself.
 */
function routeHandle(module: RouteModule): RouteObject["handle"] {
  const title = module.meta?.({}).find((entry) => entry.title)?.title;
  return title ? { title, ...module.handle } : module.handle;
}

function withRouteModule(module: RouteModule) {
  return function WrappedRouteComponent() {
    const params = useParams();
    return createElement(module.default, { params });
  };
}

function route(
  path: string,
  module: RouteModule,
  extra: Omit<RouteObject, "path" | "Component" | "index"> = {},
): RouteObject {
  return {
    path,
    handle: routeHandle(module),
    Component: withRouteModule(module),
    ErrorBoundary: module.ErrorBoundary,
    ...extra,
  };
}

function indexRoute(module: RouteModule): RouteObject {
  return {
    index: true,
    handle: routeHandle(module),
    Component: withRouteModule(module),
    ErrorBoundary: module.ErrorBoundary,
  };
}

type RouteLoader = () => Promise<RouteModule>;

/**
 * Loads a page's code when the page is first opened, so the entry bundle holds
 * only the shell and the landing pages. The current page stays on screen until
 * the new one has arrived.
 */
function lazyModule(load: RouteLoader): RouteObject["lazy"] {
  return async () => {
    const module = await importChunk(load);
    return {
      handle:        routeHandle(module),
      Component:     withRouteModule(module),
      ErrorBoundary: module.ErrorBoundary,
    };
  };
}

/** Like `route`, for a page whose code loads on demand. */
function lazyRoute(
  path: string,
  load: RouteLoader,
  extra: Pick<RouteObject, "children"> = {},
): RouteObject {
  return { path, lazy: lazyModule(load), ...extra } as RouteObject;
}

/** Like `indexRoute`, for a page whose code loads on demand. */
function lazyIndexRoute(load: RouteLoader): RouteObject {
  return { index: true, lazy: lazyModule(load) };
}

export const routes: RouteObject[] = [
  {
    path: "/",
    Component: Root,
    ErrorBoundary: RootErrorBoundary,
    // Shown while the first page's code loads; the page background is enough.
    HydrateFallback: () => null,
    children: [
      indexRoute(RedirectHome),
      lazyRoute("setup", () => import("./routes/setup")),
      route("login", AuthLogin),
      lazyRoute("runs/:id/terminal", () => import("./routes/run-terminal")),
      {
        Component: withRouteModule({
          default: AppShellModule,
        }),
        children: [
          lazyRoute("start", () => import("./routes/start")),
          lazyRoute("chats", () => import("./routes/chats-layout"), {
            children: [
              lazyRoute("new", () => import("./routes/chats-new")),
              lazyRoute(":chatId", () => import("./routes/chats-detail")),
            ],
          }),
          lazyRoute("ask-fabro", () => import("./routes/ask-fabro")),
          lazyRoute("automations", () => import("./routes/automations")),
          lazyRoute("automations/new", () => import("./routes/automations-new")),
          lazyRoute("automations/:id/edit", () => import("./routes/automations-edit")),
          lazyRoute("automations/:id", () => import("./routes/automation-detail")),
          // Backwards-compatible singular automation route used by older links.
          lazyRoute("automation/:id", () => import("./routes/automation-detail")),
          lazyRoute("hooks", () => import("./routes/hooks")),
          route("workflows", Workflows),
          lazyRoute("workflows/:name", () => import("./routes/workflow-detail")),
          route("runs", Runs),
          lazyRoute("runs/:id", () => import("./routes/run-detail"), {
            children: [
              lazyIndexRoute(() => import("./routes/run-overview")),
              lazyRoute("stages", () => import("./routes/run-stages")),
              lazyRoute("stages/:stageId", () => import("./routes/run-stages")),
              lazyRoute("settings", () => import("./routes/run-settings")),
              lazyRoute("source", () => import("./routes/run-source")),
              lazyRoute("logs", () => import("./routes/run-logs")),
              lazyRoute("events", () => import("./routes/run-events")),
              lazyRoute("artifacts", () => import("./routes/run-artifacts")),
              lazyRoute("files", () => import("./routes/run-files")),
              lazyRoute("children", () => import("./routes/run-children")),
              lazyRoute("sandbox", () => import("./routes/run-sandbox")),
              lazyRoute("usage", () => import("./routes/run-usage")),
            ],
          }),
          lazyRoute("insights/costs", () => import("./routes/insights-costs")),
          lazyRoute("insights", () => import("./routes/insights"), {
            children: [
              lazyIndexRoute(() => import("./routes/insights-editor")),
              lazyRoute("new", () => import("./routes/insights-new")),
            ],
          }),
          lazyRoute("settings", () => import("./routes/settings"), {
            children: [
              lazyIndexRoute(() => import("./routes/settings-index")),
              lazyRoute("appearance", () => import("./routes/settings-appearance")),
              lazyRoute("models", () => import("./routes/settings-models")),
              lazyRoute("integrations", () => import("./routes/settings-integrations")),
              lazyRoute("sandboxes", () => import("./routes/settings-sandboxes")),
              lazyRoute("security", () => import("./routes/settings-security")),
              lazyRoute("environments", () => import("./routes/settings-environments")),
              lazyRoute("environments/new", () => import("./routes/settings-environments-new")),
              lazyRoute("environments/:id/edit", () => import("./routes/settings-environments-edit")),
              lazyRoute("mcps", () => import("./routes/settings-mcps")),
              lazyRoute("mcps/new", () => import("./routes/settings-mcps-new")),
              lazyRoute("mcps/:id/edit", () => import("./routes/settings-mcps-edit")),
              lazyRoute("variables", () => import("./routes/settings-variables")),
              lazyRoute("variables/new", () => import("./routes/settings-variables-new")),
              lazyRoute("variables/:name/edit", () => import("./routes/settings-variables-edit")),
              lazyRoute("secrets", () => import("./routes/settings-secrets")),
              lazyRoute("secrets/new", () => import("./routes/settings-secrets-new")),
              lazyRoute("server", () => import("./routes/settings-general")),
              lazyRoute("storage", () => import("./routes/settings-storage")),
              lazyRoute("monitoring", () => import("./routes/settings-monitoring")),
              lazyRoute("live-events", () => import("./routes/settings-live-events")),
            ],
          }),
          lazyRoute("profile", () => import("./routes/profile"), {
            children: [
              lazyIndexRoute(() => import("./routes/profile-overview")),
              lazyRoute("sessions", () => import("./routes/profile-sessions")),
            ],
          }),
        ],
      },
    ],
  },
];
