import { useState, type ReactNode } from "react";
import {
  Activity,
  ArrowRight,
  Clock3,
  Download,
  Gauge,
  ListChecks,
  Play,
  ScrollText,
  Square,
  Stethoscope,
  Wifi,
} from "lucide-react";
import { useI18n } from "../i18n";
import type { BypassMode, HelperInfo, ProbeResult, Profile, Status, UpdateCheck } from "../types";
import type { Tab } from "../navigation";
import { Badge } from "../components/Badge";
import { Card, SectionTitle } from "../components/Card";
import { StatusOrb } from "../components/StatusOrb";

export function Dashboard({
  status,
  profiles,
  updates,
  helper,
  probe,
  busy,
  currentMode,
  onStart,
  onStop,
  onProbe,
  onMode,
  onTab,
}: {
  status: Status | null;
  profiles: Profile[];
  updates: UpdateCheck[];
  helper: HelperInfo | null;
  probe: ProbeResult | null;
  busy: boolean;
  currentMode: BypassMode;
  onStart: () => void;
  onStop: () => void;
  onProbe: (target: string) => void;
  onMode: (mode: BypassMode) => void;
  onTab: (tab: Tab) => void;
}) {
  const { t } = useI18n();
  const [target, setTarget] = useState("https://www.youtube.com/generate_204");
  const running = status?.running ?? false;
  const mode = (["full", "strict", "gaming"] as BypassMode[]);
  const preferred = ["builtin-macos-balanced", "builtin-winws2-flowseal", "builtin-nfqws2-flowseal"];
  const activeProfile =
    profiles.find((profile) => profile.id === status?.profile_id) ??
    profiles.find((profile) => preferred.includes(profile.id)) ??
    profiles.find((profile) => profile.builtin);
  const available = updates.filter((update) => update.update_available);

  return (
    <div className="space-y-6">
      <section className="card relative overflow-hidden p-7">
        <div className="pointer-events-none absolute -right-24 -top-32 h-72 w-72 rounded-full bg-accent-400/10 blur-3xl" />
        <div className="relative flex flex-col gap-8 lg:flex-row lg:items-center">
          <div className="flex shrink-0 justify-center lg:w-[260px]">
            <StatusOrb active={running} />
          </div>
          <div className="min-w-0 flex-1">
            <div className="mb-2 flex flex-wrap items-center gap-2">
              <Badge tone={running ? "ok" : "neutral"}>
                {running ? t("status.running") : t("status.stopped")}
              </Badge>
              {helper?.installed ? (
                <Badge tone="ok">{t("status.helper_installed")}</Badge>
              ) : (
                <Badge tone="warn">{t("status.helper_missing")}</Badge>
              )}
            </div>
            <h1 className="max-w-2xl text-3xl font-semibold leading-tight tracking-tight">
              {t("dashboard.title")}
            </h1>
            <p className="muted mt-2 max-w-2xl text-sm">{t("dashboard.subtitle")}</p>

            <div className="mt-5 flex flex-wrap items-center gap-2">
              {running ? (
                <button className="btn btn-danger" onClick={onStop} disabled={busy}>
                  <Square className="h-4 w-4" />
                  {t("action.stop")}
                </button>
              ) : (
                <button className="btn btn-primary" onClick={onStart} disabled={busy}>
                  <Play className="h-4 w-4" />
                  {t("action.start")}
                </button>
              )}
              <button className="btn" onClick={() => onTab("strategies")}>
                <ListChecks className="h-4 w-4" />
                {t("dashboard.select_strategy")}
              </button>
              <div className="ml-1 flex rounded-xl border border-[var(--border)] p-0.5">
                {mode.map((value) => (
                  <button
                    key={value}
                    className={`rounded-lg px-2.5 py-1.5 text-xs font-medium transition ${
                      value === currentMode
                        ? "bg-accent-400/15 text-accent-300"
                        : "muted hover:text-[var(--text)]"
                    }`}
                    onClick={() => onMode(value)}
                  >
                    {t(`mode.${value}`)}
                  </button>
                ))}
              </div>
            </div>
            {status?.last_error && helper?.installed ? (
              <p className="mt-4 rounded-xl border border-rose-400/25 bg-rose-500/5 px-3 py-2 text-xs text-rose-300">
                {status.last_error}
              </p>
            ) : null}
          </div>
        </div>
      </section>

      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
        <Stat
          icon={<ListChecks className="h-4 w-4" />}
          label={t("dashboard.active_profile")}
          value={
            status?.profile_name ??
            activeProfile?.name ??
            t("dashboard.no_profile")
          }
          hint={activeProfile ? activeProfile.source.kind : undefined}
        />
        <Stat
          icon={<Clock3 className="h-4 w-4" />}
          label={t("dashboard.uptime")}
          value={running ? formatUptime(status?.uptime_seconds ?? 0) : "—"}
          hint={status?.pid ? `pid ${status.pid}` : undefined}
        />
        <Stat
          icon={<Gauge className="h-4 w-4" />}
          label={t("dashboard.latency")}
          value={probe ? `${probe.latency_ms} ms` : "—"}
          hint={probe?.status ? `HTTP ${probe.status}` : undefined}
          tone={probe ? (probe.ok ? "ok" : "fail") : undefined}
        />
        <Stat
          icon={<Wifi className="h-4 w-4" />}
          label={t("dashboard.helper")}
          value={helper?.installed ? t("common.yes") : t("common.no")}
          hint={helper?.daemon_version ? `v${helper.daemon_version}` : helper?.socket}
          tone={helper?.installed ? "ok" : "warn"}
        />
      </div>

      <div className="grid gap-4 lg:grid-cols-[1.15fr_0.85fr]">
        <Card>
          <SectionTitle title={t("dashboard.probe_title")} subtitle={t("dashboard.probe_hint")} />
          <div className="flex flex-col gap-2 sm:flex-row">
            <input
              className="input mono"
              value={target}
              onChange={(event) => setTarget(event.target.value)}
              placeholder="https://www.youtube.com/generate_204"
              spellCheck={false}
            />
            <button className="btn btn-primary shrink-0" onClick={() => onProbe(target)} disabled={busy}>
              <Activity className="h-4 w-4" />
              {t("action.probe")}
            </button>
          </div>
          {probe ? (
            <div className="mt-4 flex flex-wrap items-center gap-3 rounded-xl border border-[var(--border)] px-3 py-2 text-sm">
              <Badge tone={probe.ok ? "ok" : "fail"}>
                {probe.ok ? "OK" : "FAIL"}
              </Badge>
              <span className="mono text-xs">{probe.latency_ms} ms</span>
              <span className="muted text-xs">{probe.detail}</span>
            </div>
          ) : null}
        </Card>

        <Card>
          <SectionTitle title={t("dashboard.quick_actions")} />
          <div className="space-y-2">
            <QuickAction icon={<Stethoscope className="h-4 w-4" />} label={t("dashboard.run_doctor")} onClick={() => onTab("doctor")} />
            <QuickAction icon={<ScrollText className="h-4 w-4" />} label={t("dashboard.open_logs")} onClick={() => onTab("logs")} />
            <QuickAction icon={<Download className="h-4 w-4" />} label={t("nav.updates")} onClick={() => onTab("updates")} />
          </div>
        </Card>
      </div>

      <Card>
        <SectionTitle
          title={t("nav.updates")}
          subtitle={t("updates.notify_hint")}
          action={
            <button className="btn btn-ghost" onClick={() => onTab("updates")}>
              {t("nav.updates")}
              <ArrowRight className="h-4 w-4" />
            </button>
          }
        />
        {available.length === 0 ? (
          <p className="muted text-sm">{t("dashboard.no_update")}</p>
        ) : (
          <div className="space-y-2">
            {available.slice(0, 4).map((update) => (
              <div
                key={update.source_id}
                className="flex items-center justify-between gap-3 rounded-xl border border-[var(--border)] px-3 py-2"
              >
                <div className="min-w-0">
                  <div className="truncate text-sm font-medium">{update.source_label}</div>
                  <div className="muted text-xs">
                    {update.current_tag ?? "—"} → {update.latest_tag}
                  </div>
                </div>
                <Badge tone="ok">{t("updates.available")}</Badge>
              </div>
            ))}
          </div>
        )}
      </Card>
    </div>
  );
}

function Stat({
  icon,
  label,
  value,
  hint,
  tone,
}: {
  icon: ReactNode;
  label: string;
  value: string;
  hint?: string;
  tone?: "ok" | "warn" | "fail";
}) {
  return (
    <div className="card p-4">
      <div className="muted mb-2 flex items-center gap-2 text-[11px] font-medium uppercase tracking-wider">
        {icon}
        {label}
      </div>
      <div className="truncate text-base font-semibold">{value}</div>
      {hint ? (
        <div className={`mt-1 truncate text-xs ${tone === "fail" ? "text-rose-300" : tone === "warn" ? "text-amber-300" : "muted"}`}>
          {hint}
        </div>
      ) : null}
    </div>
  );
}

function QuickAction({
  icon,
  label,
  onClick,
}: {
  icon: ReactNode;
  label: string;
  onClick: () => void;
}) {
  return (
    <button className="nav-item justify-between" onClick={onClick}>
      <span className="flex items-center gap-2">
        {icon}
        {label}
      </span>
      <ArrowRight className="h-4 w-4" />
    </button>
  );
}

function formatUptime(seconds: number): string {
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ${seconds % 60}s`;
  const hours = Math.floor(minutes / 60);
  return `${hours}h ${minutes % 60}m`;
}
