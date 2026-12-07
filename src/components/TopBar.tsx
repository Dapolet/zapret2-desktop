import { Play, RefreshCw, ShieldCheck, ShieldOff, Square } from "lucide-react";
import { useI18n } from "../i18n";
import type { Status } from "../types";
import { Badge } from "./Badge";

export function TopBar({
  status,
  busy,
  onStart,
  onStop,
  onRefresh,
}: {
  status: Status | null;
  busy: boolean;
  onStart: () => void;
  onStop: () => void;
  onRefresh: () => void;
}) {
  const { t } = useI18n();
  const running = status?.running ?? false;
  return (
    <header className="flex h-16 shrink-0 items-center justify-between border-b border-[var(--border)] px-6">
      <div className="flex items-center gap-3">
        <Badge tone={running ? "ok" : "neutral"}>
          {running ? <ShieldCheck className="h-3.5 w-3.5" /> : <ShieldOff className="h-3.5 w-3.5" />}
          {running ? t("status.running") : t("status.stopped")}
        </Badge>
        {status?.elevated ? (
          <Badge tone="ok">{t("status.elevated")}</Badge>
        ) : (
          <Badge tone="warn">{t("status.not_elevated")}</Badge>
        )}
        {status?.profile_name ? (
          <span className="muted hidden text-xs md:inline">{status.profile_name}</span>
        ) : null}
      </div>
      <div className="flex items-center gap-2">
        <button className="btn btn-ghost" onClick={onRefresh} disabled={busy} title={t("action.refresh")}>
          <RefreshCw className={`h-4 w-4 ${busy ? "animate-spin" : ""}`} />
        </button>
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
      </div>
    </header>
  );
}
