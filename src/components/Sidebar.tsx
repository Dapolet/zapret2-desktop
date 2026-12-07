import { CircleHelp, Zap } from "lucide-react";
import { useI18n } from "../i18n";
import { NAV, type Tab } from "../navigation";
import type { HelperInfo } from "../types";
import { Badge } from "./Badge";

export function Sidebar({
  active,
  onChange,
  helper,
  version,
}: {
  active: Tab;
  onChange: (tab: Tab) => void;
  helper: HelperInfo | null;
  version: string;
}) {
  const { t } = useI18n();
  return (
    <aside className="flex h-full w-[248px] shrink-0 flex-col border-r border-[var(--border)] bg-[var(--bg-soft)]/60 px-3 py-4">
      <div className="mb-6 flex items-center gap-3 px-2">
        <div className="grid h-10 w-10 place-items-center rounded-2xl bg-accent-400/12 ring-1 ring-accent-400/25">
          <Zap className="h-5 w-5 text-accent-300" />
        </div>
        <div className="min-w-0">
          <div className="truncate text-sm font-semibold">{t("app.name")}</div>
          <div className="muted truncate text-[11px]">v{version}</div>
        </div>
      </div>

      <nav className="space-y-1">
        {NAV.map((item) => {
          const Icon = item.icon;
          return (
            <button
              key={item.id}
              type="button"
              className="nav-item"
              data-active={active === item.id}
              onClick={() => onChange(item.id)}
            >
              <Icon className="h-4 w-4" />
              <span>{t(item.labelKey)}</span>
            </button>
          );
        })}
      </nav>

      <div className="mt-auto space-y-3 px-1">
        <div className="rounded-xl border border-[var(--border)] p-3">
          <div className="mb-2 flex items-center justify-between gap-2">
            <span className="muted text-[11px] font-medium uppercase tracking-wider">
              {t("dashboard.helper")}
            </span>
            <Badge tone={helper?.installed ? "ok" : "warn"}>
              {helper?.installed ? t("common.yes") : t("common.no")}
            </Badge>
          </div>
          <div className="mono truncate text-[10px] text-slate-500" title={helper?.socket}>
            {helper?.socket ?? "—"}
          </div>
        </div>
        <a
          className="muted flex items-center gap-2 px-2 text-[11px] hover:text-[var(--text)]"
          href="https://github.com/bol-van/zapret2"
          target="_blank"
          rel="noreferrer"
        >
          <CircleHelp className="h-3.5 w-3.5" />
          bol-van/zapret2 · MIT
        </a>
      </div>
    </aside>
  );
}
