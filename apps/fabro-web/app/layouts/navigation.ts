import {
  AdjustmentsHorizontalIcon,
  ChartBarIcon,
  ClipboardDocumentCheckIcon,
  ClockIcon,
  RectangleStackIcon,
} from "@heroicons/react/24/outline";

export interface NavigationItem {
  name: string;
  href: string;
  icon: typeof ClockIcon;
  /** Path prefixes that belong to this entry. Without it, only `href`. */
  prefixes?: string[];
}

/**
 * The main areas, in the top bar and in a phone's bottom bar. Five is what
 * the bottom bar holds, so GitHub hooks are reached from Automations.
 */
export const navigation: NavigationItem[] = [
  { name: "Tasks", href: "/runs", icon: ClipboardDocumentCheckIcon },
  { name: "Workflows", href: "/workflows", icon: RectangleStackIcon },
  { name: "Automations", href: "/automations", icon: ClockIcon, prefixes: ["/automations", "/hooks"] },
  { name: "Costs", href: "/insights/costs", icon: ChartBarIcon },
  { name: "Settings", href: "/settings", icon: AdjustmentsHorizontalIcon },
];

/** Whether `pathname` lies in the area an entry stands for. */
export function isCurrentArea(item: NavigationItem, pathname: string): boolean {
  return (item.prefixes ?? [item.href]).some(
    (prefix) => pathname === prefix || pathname.startsWith(`${prefix}/`),
  );
}
