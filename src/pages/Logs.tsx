import { useEffect, useMemo, useRef, useState } from "react";
import { Pause, Play, RefreshCw, Search, Trash2 } from "lucide-react";
import { useI18n } from "../i18n";
import type { LogEntry, LogLevel } from "../types";
import { Badge, Toggle } from "../components/Badge";
import { SectionTitle } from "../components/Card";

const LEVELS: Array<LogLevel | "all"> = ["all", "info", "warn", "error", "debug", "trace"];

export function Logs({
  entries,
  busy,
  onClear,
  onRefresh,
}: {
  entries: LogEntry[];
  busy: boolean;
  onClear: () => void;
  onRefresh: () => void;
}) {
  const { t } = useI18n();
  const [level, setLevel] = useState<LogLevel | "all">("all");
  const [query, setQuery] = useState("");
  const [follow, setFollow] = useState(true);
  const endRef = useRef<HTMLDivElement>(null);

  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return entries.filter((entry) => {
      if (level !== "all" && entry.level !== level) return false;
      if (!needle) return true;
      return (
        entry.message.toLowerCase().includes(needle) ||
        entry.target.toLowerCase().includes(needle)
      );
    });
  }, [entries, level, query]);

  useEffect(() => {
    if (follow) endRef.current?.scrollIntoView({ block: "end" });
  }, [visible.length, follow]);

  return (
    <div className="flex h-full min-h-0 flex-col gap-4">
      <SectionTitle
        title={t("logs.title")}
        subtitle={t("logs.subtitle")}
        action={
          <div className="flex items-center gap-2">
            <button className="btn btn-ghost" onClick={onRefresh} disabled={busy}>
              <RefreshCw className={`h-4 w-4 ${busy ? "animate-spin" : ""}`} />
            </button>
            <button className="btn btn-danger" onClick={onClear}>
              <Trash2 className="h-4 w-4" />
              {t("logs.clear")}
            </button>
          </div>
        }
      />

      <div className="flex flex-wrap items-center gap-2">
        <div className="relative min-w-[220px] flex-1">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-500" />
          <input
            className="input pl-9"
            placeholder="Filter…"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
        <select
          className="input w-auto"
          value={level}
          onChange={(event) => setLevel(event.target.value as LogLevel | "all")}
        >
          {LEVELS.map((value) => (
            <option key={value} value={value}>
              {value}
            </option>
          ))}
        </select>
        <div className="flex items-center gap-2 rounded-xl border border-[var(--border)] px-3 py-1.5 text-xs">
          {follow ? <Pause className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5" />}
          {t("logs.follow")}
          <Toggle checked={follow} onChange={setFollow} />
        </div>
      </div>

      <div className="card scrollbar min-h-0 flex-1 overflow-auto p-0">
        {visible.length === 0 ? (
          <p className="muted p-6 text-sm">{t("logs.empty")}</p>
        ) : (
          <div className="divide-y divide-[var(--border)]">
            {visible.map((entry) => (
              <div key={entry.seq} className="flex items-start gap-3 px-4 py-2 text-xs">
                <span className="mono muted w-[70px] shrink-0 pt-0.5">
                  {entry.timestamp.slice(11, 19)}
                </span>
                <Badge tone={badgeTone(entry.level)} className="shrink-0">
                  {entry.level}
                </Badge>
                <span className="mono w-[90px] shrink-0 truncate pt-0.5 text-slate-500">
                  {entry.target}
                </span>
                <span className="mono min-w-0 whitespace-pre-wrap break-words pt-0.5">
                  {entry.message}
                </span>
              </div>
            ))}
            <div ref={endRef} />
          </div>
        )}
      </div>
    </div>
  );
}

function badgeTone(level: LogLevel): "ok" | "warn" | "fail" | "neutral" {
  if (level === "error") return "fail";
  if (level === "warn") return "warn";
  if (level === "info") return "ok";
  return "neutral";
}
