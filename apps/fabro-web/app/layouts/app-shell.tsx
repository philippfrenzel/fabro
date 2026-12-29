import { useState } from "react";
import { Menu, MenuButton, MenuItem, MenuItems } from "@headlessui/react";
import { Link, Outlet, useLocation, useMatches } from "react-router";
import { Logotype } from "../components/logotype";
import { PageHead, PageHeadSlotContext } from "../components/page-head";
import { ErrorState } from "../components/state";
import { TooltipProvider } from "../components/ui";
import { DemoModeProvider } from "../lib/demo-mode";
import { useAuthMe } from "../lib/queries";
import { isCurrentArea, navigation } from "./navigation";

function classNames(...classes: Array<string | false | null | undefined>) {
  return classes.filter(Boolean).join(" ");
}

/** One width and edge for the top bar, the page's head and its content. */
const SHELL_WIDTH = "mx-auto w-full max-w-[100rem] px-4 sm:px-6 lg:px-8";

export default function AppShell() {
  const { data: auth, error, isLoading } = useAuthMe();
  const { pathname } = useLocation();
  const matches = useMatches();
  const [headSlot, setHeadSlot] = useState<HTMLElement | null>(null);

  if (isLoading && !auth) {
    return <div className="min-h-full bg-page" />;
  }

  if (error || !auth) {
    return (
      <div className="min-h-full bg-page py-12">
        <ErrorState
          title="Couldn't load your session"
          description="Refresh the page or sign in again."
        />
      </div>
    );
  }

  const { user, provider, demoMode } = auth;
  const title = navigation.find((item) => isCurrentArea(item, pathname))?.name ?? "";
  const hasFlag = (flag: string) =>
    matches.some((m) => (m.handle as Record<string, unknown> | undefined)?.[flag]);
  const headerExtra = (matches.at(-1)?.handle as { headerExtra?: React.ReactNode } | undefined)?.headerExtra;
  const showTitle = !hasFlag("hideHeader") && !hasFlag("hideTitle");
  const wide = hasFlag("wide");
  const fullHeight = hasFlag("fullHeight");

  return (
    <DemoModeProvider value={demoMode}>
    <TooltipProvider>
    <div
      className={classNames(
        "isolate",
        fullHeight ? "flex h-dvh flex-col" : "min-h-full",
      )}
    >
      <a
        href="#main"
        className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-md focus:bg-teal-500 focus:px-4 focus:py-2 focus:text-sm focus:font-medium focus:text-on-primary"
      >
        Skip to content
      </a>

      <div className="shrink-0 bg-tint-sky">
        <div className={`${SHELL_WIDTH} flex h-16 items-center gap-7 md:h-19`}>
          <Link
            to={demoMode ? "/start" : "/runs"}
            aria-label="Fabro home"
            className="flex min-h-11 shrink-0 items-center rounded-md"
          >
            <Logotype className="h-8 w-auto" />
          </Link>
          <MainNavigation pathname={pathname} />
          <UserMenu
            name={user.name}
            email={user.email}
            avatarUrl={user.avatarUrl}
            canSignOut={provider !== "tailscale"}
          />
        </div>
        <header
          ref={setHeadSlot}
          className={`${SHELL_WIDTH} not-empty:pt-1 not-empty:pb-6 md:not-empty:pt-3 md:not-empty:pb-8`}
        />
      </div>
      <PageHeadSlotContext.Provider value={headSlot}>
        {(showTitle || headerExtra) && (
          <PageHead title={showTitle ? title : null} actions={headerExtra} />
        )}
        <ShellMain fullHeight={fullHeight} narrow={!wide} />
      </PageHeadSlotContext.Provider>
    </div>
    </TooltipProvider>
    </DemoModeProvider>
  );
}

/**
 * The main areas. A row in the top bar; on a phone the same links sit in a bar
 * at the bottom of the screen, within reach of a thumb. `--fabro-tab-bar` in
 * app.css is that bar's height, for whatever else docks at the bottom.
 */
function MainNavigation({ pathname }: { pathname: string }) {
  return (
    <nav
      aria-label="Main"
      className="flex max-md:fixed max-md:inset-x-0 max-md:bottom-0 max-md:z-40 max-md:h-(--fabro-tab-bar) max-md:border-t max-md:border-line max-md:bg-panel max-md:px-1 max-md:pt-1.5 max-md:pb-[calc(0.375rem+env(safe-area-inset-bottom))] md:gap-1"
    >
      {navigation.map((item) => {
        const current = isCurrentArea(item, pathname);
        return (
          <Link
            key={item.name}
            to={item.href}
            aria-current={current ? "page" : undefined}
            className={classNames(
              "flex min-h-11 items-center gap-2 rounded-lg font-medium transition-colors",
              "max-md:flex-1 max-md:flex-col max-md:justify-center max-md:gap-0.5 max-md:text-xs md:px-3 md:text-base",
              current
                ? "max-md:bg-tint-sky max-md:text-tint-sky-ink md:bg-card md:text-fg"
                : "text-fg-3 md:text-tint-sky-ink md:hover:bg-card/50",
            )}
          >
            <item.icon className="size-5 md:max-lg:hidden" aria-hidden="true" />
            {item.name}
          </Link>
        );
      })}
    </nav>
  );
}

const USER_MENU_ITEM =
  "flex min-h-11 w-full items-center px-4 text-left text-sm text-fg-2 data-focus:bg-overlay data-focus:text-fg data-focus:outline-hidden";

/** Who is signed in, their pages, and signing out. */
function UserMenu({
  name,
  email,
  avatarUrl,
  canSignOut,
}: {
  name: string;
  email: string;
  avatarUrl: string;
  canSignOut: boolean;
}) {
  return (
    <Menu as="div" className="relative ml-auto">
      <MenuButton className="flex size-11 items-center justify-center rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-500">
        <span className="sr-only">Open user menu</span>
        <img alt="" src={avatarUrl} className="size-10 rounded-full bg-card outline -outline-offset-1 outline-line-strong" />
      </MenuButton>
      <MenuItems
        transition
        anchor={{ to: "bottom end", gap: 8 }}
        className="z-50 w-60 origin-top-right rounded-xl bg-panel py-1.5 shadow-xl shadow-shade/30 outline-1 -outline-offset-1 outline-line-strong transition data-closed:scale-95 data-closed:opacity-0 data-enter:duration-150 data-enter:ease-out data-leave:duration-100 data-leave:ease-in"
      >
        <div className="border-b border-line px-4 pt-1.5 pb-3">
          <div className="truncate text-sm font-medium text-fg">{name}</div>
          <div className="truncate text-xs text-fg-3">{email}</div>
        </div>
        <MenuItem>
          <Link to="/profile" className={USER_MENU_ITEM}>Profile</Link>
        </MenuItem>
        <MenuItem>
          <Link to="/settings/appearance" className={USER_MENU_ITEM}>Appearance</Link>
        </MenuItem>
        {canSignOut && (
          <MenuItem>
            <form method="POST" action="/auth/logout">
              <button type="submit" className={USER_MENU_ITEM}>Sign out</button>
            </form>
          </MenuItem>
        )}
      </MenuItems>
    </Menu>
  );
}

/**
 * The scrollable content region. Inset on the right by the docked Ask Fabro
 * sidebar's width so opening the sidebar shifts the page content left rather
 * than covering it.
 */
function ShellMain({
  fullHeight,
  narrow,
}: {
  fullHeight: boolean;
  /** Keeps text and forms at a readable width. */
  narrow: boolean;
}) {
  return (
    <main
      id="main"
      tabIndex={-1}
      className={classNames(
        "outline-none",
        fullHeight && "min-h-0 flex-1",
      )}
      style={{
        paddingRight: "var(--fabro-ask-sidebar-width, 0px)",
        transition:
          "var(--fabro-ask-sidebar-transition, padding 300ms cubic-bezier(0.16, 1, 0.3, 1))",
      }}
    >
      <div
        className={classNames(
          `${SHELL_WIDTH} pt-6 pb-[calc(1.5rem+var(--fabro-tab-bar))]`,
          fullHeight && "box-border flex h-full min-h-0 flex-col",
        )}
      >
        {narrow ? <div className={fullHeight ? "flex min-h-0 max-w-5xl flex-1 flex-col" : "max-w-5xl"}><Outlet /></div> : <Outlet />}
      </div>
    </main>
  );
}
