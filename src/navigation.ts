import {
  Activity,
  Globe2,
  LayoutDashboard,
  ListChecks,
  ScrollText,
  Send,
  Settings,
  Split,
  Stethoscope,
  type LucideIcon,
} from "lucide-react";

export type Tab =
  | "dashboard"
  | "strategies"
  | "updates"
  | "telegram"
  | "dns"
  | "split"
  | "doctor"
  | "logs"
  | "settings";

export const NAV: Array<{ id: Tab; labelKey: string; icon: LucideIcon }> = [
  { id: "dashboard", labelKey: "nav.dashboard", icon: LayoutDashboard },
  { id: "strategies", labelKey: "nav.strategies", icon: ListChecks },
  { id: "updates", labelKey: "nav.updates", icon: Activity },
  { id: "telegram", labelKey: "nav.telegram", icon: Send },
  { id: "dns", labelKey: "nav.dns", icon: Globe2 },
  { id: "split", labelKey: "nav.split", icon: Split },
  { id: "doctor", labelKey: "nav.doctor", icon: Stethoscope },
  { id: "logs", labelKey: "nav.logs", icon: ScrollText },
  { id: "settings", labelKey: "nav.settings", icon: Settings },
];
