import {
  ChartBarIcon,
  ClockIcon,
  Cog6ToothIcon,
  LinkIcon,
  PlayIcon,
  RectangleStackIcon,
} from "@heroicons/react/24/outline";

export const navigation = [
  { name: "Runs", href: "/runs", icon: PlayIcon },
  { name: "Workflows", href: "/workflows", icon: RectangleStackIcon },
  { name: "Automations", href: "/automations", icon: ClockIcon },
  { name: "Hooks", href: "/hooks", icon: LinkIcon },
  { name: "Insights", href: "/insights/costs", icon: ChartBarIcon },
  { name: "Settings", href: "/settings", icon: Cog6ToothIcon },
];
