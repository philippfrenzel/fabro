import {
  BoltIcon,
  ChartBarSquareIcon,
  CircleStackIcon,
  CodeBracketIcon,
  Cog6ToothIcon,
  CpuChipIcon,
  CubeTransparentIcon,
  KeyIcon,
  PuzzlePieceIcon,
  ShieldCheckIcon,
  Square3Stack3DIcon,
  SwatchIcon,
} from "@heroicons/react/24/outline";
import { Fragment } from "react";

import { PageHead } from "../components/page-head";
import { PhoneDisclosure } from "../components/phone-disclosure";
import { Link, Outlet, useLocation, useMatches } from "react-router";

export function meta({}: any) {
  return [{ title: "Settings — Fabro" }];
}

export const handle = { hideHeader: true };

export type NavItem = {
  name: string;
  href: string;
  icon: typeof Cog6ToothIcon;
  description: string;
  match: (pathname: string) => boolean;
};

export type NavSection = {
  key: string;
  label?: string;
  items: NavItem[];
};

export const navSections: NavSection[] = [
  {
    key: "general",
    label: "General",
    items: [
      {
        name: "Appearance",
        href: "/settings/appearance",
        icon: SwatchIcon,
        description: "Light or dark, and how much detail you see.",
        match: (p) => p.startsWith("/settings/appearance"),
      },
      {
        name: "Models",
        href: "/settings/models",
        icon: CpuChipIcon,
        description: "The AI models Fabro can use.",
        match: (p) => p.startsWith("/settings/models"),
      },
      {
        name: "Integrations",
        href: "/settings/integrations",
        icon: PuzzlePieceIcon,
        description: "GitHub, Slack and other services.",
        match: (p) => p.startsWith("/settings/integrations"),
      },
      {
        name: "Sandboxes",
        href: "/settings/sandboxes",
        icon: CubeTransparentIcon,
        description: "Where Fabro does its work.",
        match: (p) => p.startsWith("/settings/sandboxes"),
      },
    ],
  },
  {
    key: "workflows",
    label: "Workflows",
    items: [
      {
        name: "Environments",
        href: "/settings/environments",
        icon: Square3Stack3DIcon,
        description: "What a task gets to work with: programs, size and network.",
        match: (p) => p.startsWith("/settings/environments"),
      },
      {
        name: "MCP servers",
        href: "/settings/mcps",
        icon: PuzzlePieceIcon,
        description: "Extra tools that workflows can use.",
        match: (p) => p.startsWith("/settings/mcps"),
      },
      {
        name: "Variables",
        href: "/settings/variables",
        icon: CodeBracketIcon,
        description: "Values workflows can read. Not for passwords.",
        match: (p) => p.startsWith("/settings/variables"),
      },
      {
        name: "Keys and passwords",
        href: "/settings/secrets",
        icon: KeyIcon,
        description: "Once saved, nobody can read them here.",
        match: (p) => p.startsWith("/settings/secrets"),
      },
    ],
  },
  {
    key: "administration",
    label: "Administration",
    items: [
      {
        name: "Server",
        href: "/settings/server",
        icon: Cog6ToothIcon,
        description: "Addresses, and how many tasks run at once.",
        match: (p) => p.startsWith("/settings/server"),
      },
      {
        name: "Security",
        href: "/settings/security",
        icon: ShieldCheckIcon,
        description: "Who can sign in, and how.",
        match: (p) => p.startsWith("/settings/security"),
      },
      {
        name: "Storage",
        href: "/settings/storage",
        icon: CircleStackIcon,
        description: "Where Fabro keeps tasks and files.",
        match: (p) => p.startsWith("/settings/storage"),
      },
      {
        name: "Monitoring",
        href: "/settings/monitoring",
        icon: ChartBarSquareIcon,
        description: "Processor, memory, disk and tasks at work.",
        match: (p) => p.startsWith("/settings/monitoring"),
      },
    ],
  },
  {
    key: "diagnostics",
    items: [
      {
        name: "Live events",
        href: "/settings/live-events",
        icon: BoltIcon,
        description: "Everything the server does, as it happens.",
        match: (p) => p.startsWith("/settings/live-events"),
      },
    ],
  },
];

const allItems = navSections.flatMap((s) => s.items);

function classNames(...classes: Array<string | false | null | undefined>) {
  return classes.filter(Boolean).join(" ");
}

export default function SettingsLayout() {
  const { pathname } = useLocation();
  const matches = useMatches();
  const onIndex = pathname.replace(/\/$/, "") === "/settings";
  const currentName =
    allItems.find((item) => item.match(pathname))?.name ?? "Settings";
  const fullHeight = matches.some(
    (m) => (m.handle as { fullHeight?: boolean } | undefined)?.fullHeight,
  );

  return (
    <div
      className={classNames(
        "flex flex-col gap-6 lg:flex-row",
        fullHeight && "min-h-0 flex-1",
      )}
    >
      <PageHead title="Settings" />
      <aside className="lg:w-56 lg:shrink-0">
        <nav className="sticky top-6" aria-label="Settings">
          <PhoneDisclosure label="Settings" summary={currentName}>
            <ul className="flex flex-col gap-0.5 md:flex-row md:gap-1 md:overflow-x-auto lg:flex-col lg:gap-0.5">
              {navSections.map((section, sectionIdx) => (
                <Fragment key={section.key}>
                  {section.label ? (
                    <li
                      className={classNames(
                        "px-2.5 pb-1 text-sm font-medium text-fg-3 md:hidden lg:block",
                        sectionIdx === 0 ? "pt-0" : "pt-4",
                      )}
                    >
                      {section.label}
                    </li>
                  ) : sectionIdx > 0 ? (
                    <li
                      aria-hidden="true"
                      className="mx-1 self-stretch border-l border-line lg:mx-0 lg:my-2 lg:self-auto lg:border-l-0 lg:border-t"
                    />
                  ) : null}
                  {section.items.map((item) => {
                    const current = item.match(pathname);
                    return (
                      <li key={item.href}>
                        <Link
                          to={item.href}
                          aria-current={current ? "page" : undefined}
                          className={classNames(
                            "flex min-h-10 items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm whitespace-nowrap transition-colors",
                            current
                              ? "bg-tint-sky font-medium text-tint-sky-ink"
                              : "text-fg-3 hover:bg-overlay hover:text-fg",
                          )}
                        >
                          <item.icon className="size-5 shrink-0" aria-hidden="true" />
                          {item.name}
                        </Link>
                      </li>
                    );
                  })}
                </Fragment>
              ))}
            </ul>
          </PhoneDisclosure>
        </nav>
      </aside>

      <div
        className={classNames(
          "min-w-0 flex-1",
          fullHeight && "flex min-h-0 flex-col",
        )}
      >
        {onIndex ? null : (
          <h2 className="mb-2 text-xl font-semibold tracking-tight text-fg">
            {currentName}
          </h2>
        )}
        <Outlet />
      </div>
    </div>
  );
}
