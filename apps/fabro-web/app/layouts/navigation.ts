import {
  ChartBarIcon,
  ClockIcon,
  Cog6ToothIcon,
  PlayIcon,
} from "@heroicons/react/24/outline";

export const navigation = [
  { name: "Automations", href: "/automations", icon: ClockIcon },
  { name: "Runs", href: "/runs", icon: PlayIcon },
  { name: "Insights", href: "/insights/costs", icon: ChartBarIcon },
  { name: "Settings", href: "/settings", icon: Cog6ToothIcon },
];
