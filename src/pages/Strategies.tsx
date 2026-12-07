import { useMemo, useState } from "react";
import { AlertTriangle, CheckCircle2, Play, Search, Sparkles } from "lucide-react";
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
  const [filter, setFilter] = useState<"builtin" | "imported" | "custom" | "all">("builtin");
  const [search, setSearch] = useState("");
  const [fileFilter, setFileFilter] = useState("all");
  const [showAll, setShowAll] = useState(false);
  const isMac = status?.engine === "tpws" || navigator.userAgent.includes("Mac");

  const files = useMemo(() => {
    const set = new Set<string>();
    for (const profile of profiles) {
      if (profile.source.kind === "flowseal") set.add(profile.source.file);
    }
    return Array.from(set).sort();
  }, [profiles]);

  const visible = useMemo(() => {
    const needle = search.trim().toLowerCase();
    return profiles.filter((profile) => {
      if (filter === "builtin" && !profile.builtin) return false;
      if (filter === "imported" && profile.source.kind !== "flowseal") return false;
      if (filter === "custom" && profile.source.kind !== "custom") return false;
      if (
        fileFilter !== "all" &&
        (profile.source.kind !== "flowseal" || profile.source.file !== fileFilter)
      ) {
        return false;
      }
      if (!needle) return true;
      return (
        profile.name.toLowerCase().includes(needle) ||
        profile.description.toLowerCase().includes(needle) ||
        profile.id.toLowerCase().includes(needle)
      );
    });
  }, [profiles, filter, fileFilter, search]);

  const shown = showAll ? visible : visible.slice(0, 60);

  const reset = (next: typeof filter) => {
    setFilter(next);
    setFileFilter("all");
    setShowAll(false);
  };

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

      <div className="flex flex-wrap items-center gap-2">
        {(["builtin", "imported", "custom", "all"] as const).map((value) => (
          <button
            key={value}
            className={`btn ${filter === value ? "btn-primary" : "btn-ghost"}`}
            onClick={() => reset(value)}
          >
            {value === "all"
              ? "All"
              : value === "builtin"
                ? t("strategies.builtin")
                : value === "imported"
                  ? t("strategies.imported")
                  : t("strategies.custom")}
          </button>
        ))}
        <span className="muted ml-auto text-xs">{visible.length} profiles</span>
      </div>

      <div className="flex flex-wrap gap-2">
        <div className="relative min-w-[220px] flex-1">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-500" />
          <input
            className="input pl-9"
            placeholder="Search profiles…"
            value={search}
            onChange={(event) => {
              setSearch(event.target.value);
              setShowAll(false);
            }}
          />
        </div>
        {files.length > 0 ? (
          <select
            className="input w-auto max-w-[260px]"
            value={fileFilter}
            onChange={(event) => {
              setFileFilter(event.target.value);
              setShowAll(false);
            }}
          >
            <option value="all">All Flowseal files</option>
            {files.map((file) => (
              <option key={file} value={file}>
                {file}
              </option>
            ))}
          </select>
        ) : null}
      </div>

      {visible.length === 0 ? (
        <div className="card p-8 text-center">
          <p className="muted text-sm">{t("strategies.empty")}</p>
          <button className="btn btn-primary mt-4" onClick={() => onTab("updates")}>
            {t("updates.check_now")}
          </button>
        </div>
      ) : (
        <>
          <div className="grid gap-4 xl:grid-cols-2">
            {shown.map((profile) => {
              const running = status?.running && status.profile_id === profile.id;
              const incompatible = isMac && profile.engine !== "tpws";
              return (
                <article key={profile.id} className="card flex flex-col p-5">
                  <div className="mb-3 flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <h3 className="truncate text-base font-semibold">{profile.name}</h3>
                      <div className="muted mt-1 line-clamp-2 text-xs">
                        {profile.description}
                      </div>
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
          {visible.length > shown.length ? (
            <div className="flex justify-center">
              <button className="btn" onClick={() => setShowAll(true)}>
                Show all {visible.length}
              </button>
            </div>
          ) : null}
        </>
      )}
    </div>
  );
}
