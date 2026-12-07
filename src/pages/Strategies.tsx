import { useMemo, useState } from "react";
import { AlertTriangle, CheckCircle2, Play, Sparkles } from "lucide-react";
import { useI18n } from "../i18n";
import type { Profile, Status } from "../types";
import { Badge } from "../components/Badge";
import { SectionTitle } from "../components/Card";

export function Strategies({
  profiles,
  status,
  busy,
  onStart,
  onTab,
}: {
  profiles: Profile[];
  status: Status | null;
  busy: boolean;
  onStart: (profile: Profile) => void;
  onTab: (tab: "updates" | "dashboard") => void;
}) {
  const { t } = useI18n();
  const [filter, setFilter] = useState<"all" | "builtin" | "imported" | "custom">("all");
  const isMac = status?.engine === "tpws" || navigator.userAgent.includes("Mac");

  const visible = useMemo(() => {
    return profiles.filter((profile) => {
      if (filter === "builtin") return profile.builtin;
      if (filter === "imported") return profile.source.kind === "flowseal";
      if (filter === "custom") return profile.source.kind === "custom";
      return true;
    });
  }, [profiles, filter]);

  return (
    <div className="space-y-5">
      <SectionTitle
        title={t("strategies.title")}
        subtitle={t("strategies.subtitle")}
        action={
          <button className="btn" onClick={() => onTab("updates")}>
            <Sparkles className="h-4 w-4" />
            {t("nav.updates")}
          </button>
        }
      />

      {isMac ? (
        <div className="flex gap-3 rounded-2xl border border-amber-400/25 bg-amber-400/5 p-4 text-sm text-amber-200">
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
          <p>{t("strategies.macos_warning")}</p>
        </div>
      ) : null}

      <div className="flex flex-wrap gap-2">
        {(["all", "builtin", "imported", "custom"] as const).map((value) => (
          <button
            key={value}
            className={`btn ${filter === value ? "btn-primary" : "btn-ghost"}`}
            onClick={() => setFilter(value)}
          >
            {value === "all"
              ? t("common.none")
              : value === "builtin"
                ? t("strategies.builtin")
                : value === "imported"
                  ? t("strategies.imported")
                  : t("strategies.custom")}
          </button>
        ))}
      </div>

      {visible.length === 0 ? (
        <div className="card p-8 text-center">
          <p className="muted text-sm">{t("strategies.empty")}</p>
          <button className="btn btn-primary mt-4" onClick={() => onTab("updates")}>
            {t("updates.check_now")}
          </button>
        </div>
      ) : (
        <div className="grid gap-4 xl:grid-cols-2">
          {visible.map((profile) => {
            const running = status?.running && status.profile_id === profile.id;
            const incompatible = isMac && profile.engine !== "tpws";
            return (
              <article key={profile.id} className="card flex flex-col p-5">
                <div className="mb-3 flex items-start justify-between gap-3">
                  <div className="min-w-0">
                    <h3 className="truncate text-base font-semibold">{profile.name}</h3>
                    <div className="muted mt-1 text-xs">{profile.description}</div>
                  </div>
                  {running ? (
                    <Badge tone="ok">
                      <CheckCircle2 className="h-3.5 w-3.5" />
                      {t("strategies.running")}
                    </Badge>
                  ) : (
                    <Badge tone={profile.builtin ? "ok" : "neutral"}>
                      {profile.builtin
                        ? t("strategies.builtin")
                        : profile.source.kind === "flowseal"
                          ? t("strategies.imported")
                          : t("strategies.custom")}
                    </Badge>
                  )}
                </div>

                <div className="mb-4 flex flex-wrap gap-1.5">
                  <Badge>{t(`engine.${profile.engine}`)}</Badge>
                  <Badge>{t(`mode.${profile.mode}`)}</Badge>
                  <Badge>{profile.args.length} args</Badge>
                  {profile.source.kind === "flowseal" ? (
                    <Badge tone="warn">{profile.source.file}</Badge>
                  ) : null}
                </div>

                {incompatible ? (
                  <p className="mb-4 rounded-xl border border-amber-400/20 bg-amber-400/5 px-3 py-2 text-xs text-amber-200">
                    winws2 only — imported for reference, not runnable on this Mac.
                  </p>
                ) : null}

                <div className="mt-auto flex items-center gap-2">
                  <button
                    className="btn btn-primary"
                    disabled={busy || incompatible}
                    onClick={() => onStart(profile)}
                  >
                    <Play className="h-4 w-4" />
                    {running ? t("common.success") : t("strategies.start")}
                  </button>
                  <button className="btn btn-ghost" onClick={() => onTab("dashboard")}>
                    {t("nav.dashboard")}
                  </button>
                </div>
              </article>
            );
          })}
        </div>
      )}
    </div>
  );
}
