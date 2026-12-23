import {
  ChartBarIcon,
  ClockIcon,
  Cog6ToothIcon,
  LinkIcon,
  PlayIcon,
  RectangleStackIcon,
} from "@heroicons/react/24/outline";

export const navigation = [
  { name: "Automations", href: "/automations", icon: ClockIcon },
  { name: "Hooks", href: "/hooks", icon: LinkIcon },
  { name: "Workflows", href: "/workflows", icon: RectangleStackIcon },
  { name: "Runs", href: "/runs", icon: PlayIcon },
  { name: "Insights", href: "/insights/costs", icon: ChartBarIcon },
  { name: "Settings", href: "/settings", icon: Cog6ToothIcon },
];
