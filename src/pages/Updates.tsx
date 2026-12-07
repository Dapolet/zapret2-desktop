import { useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  ExternalLink,
  RefreshCw,
  Rss,
} from "lucide-react";
import { useI18n } from "../i18n";
import type { UpdateCheck } from "../types";
import { Badge } from "../components/Badge";
import { Card, SectionTitle } from "../components/Card";

export function Updates({
  updates,
  busy,
  importingId,
  onCheck,
  onImport,
  onOpen,
}: {
  updates: UpdateCheck[];
  busy: boolean;
  importingId: string | null;
  onCheck: () => void;
  onImport: (sourceId: string) => void;
  onOpen: (url: string) => void;
}) {
  const { t } = useI18n();
  const [expanded, setExpanded] = useState<string | null>(null);

  return (
    <div className="space-y-5">
      <SectionTitle
        title={t("updates.title")}
        subtitle={t("updates.subtitle")}
        action={
          <button className="btn btn-primary" onClick={onCheck} disabled={busy}>
            <RefreshCw className={`h-4 w-4 ${busy ? "animate-spin" : ""}`} />
            {t("updates.check_now")}
          </button>
        }
      />

      <div className="flex items-center gap-2 rounded-2xl border border-[var(--border)] bg-[var(--panel)] px-4 py-3 text-xs">
        <Rss className="h-4 w-4 text-accent-300" />
        <span className="muted">{t("updates.notify_hint")}</span>
      </div>

      {updates.length === 0 ? (
        <Card>
          <p className="muted text-sm">{t("updates.no_release")}</p>
        </Card>
      ) : (
        <div className="space-y-3">
          {updates.map((update) => {
            const isStrategy = update.kind === "strategy";
            const canImport = isStrategy && update.update_available;
            const importing = importingId === update.source_id;
            return (
              <Card key={update.source_id} className="p-4">
                <div className="flex flex-col gap-3 lg:flex-row lg:items-start lg:justify-between">
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <h3 className="text-sm font-semibold">{update.source_label}</h3>
                      <Badge>{update.kind}</Badge>
                      {update.update_available ? (
                        <Badge tone="ok">{t("updates.available")}</Badge>
                      ) : update.error ? (
                        <Badge tone="fail">{t("updates.error")}</Badge>
                      ) : (
                        <Badge tone="neutral">{t("updates.up_to_date")}</Badge>
                      )}
                      {update.from_cache ? <Badge tone="warn">cache</Badge> : null}
                    </div>
                    <div className="muted mono mt-1 truncate text-xs">{update.repo}</div>
                    <div className="mt-2 flex flex-wrap items-center gap-3 text-xs">
                      <span className="muted">
                        {t("updates.current")}: {update.current_tag ?? "—"}
                      </span>
                      <span className="text-accent-300">
                        {t("updates.latest")}: {update.latest_tag || "—"}
                      </span>
                      {update.release.published_at ? (
                        <span className="muted">{update.release.published_at.slice(0, 10)}</span>
                      ) : null}
                    </div>
                    {update.error ? (
                      <div className="mt-2 flex items-start gap-2 rounded-xl border border-rose-400/25 bg-rose-500/5 px-3 py-2 text-xs text-rose-300">
                        <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                        <span>{update.error}</span>
                      </div>
                    ) : null}
                  </div>

                  <div className="flex shrink-0 flex-wrap items-center gap-2">
                    {update.release.html_url ? (
                      <button className="btn" onClick={() => onOpen(update.release.html_url)}>
                        <ExternalLink className="h-4 w-4" />
                        {t("action.open_release")}
                      </button>
                    ) : null}
                    {canImport ? (
                      <button
                        className="btn btn-primary"
                        onClick={() => onImport(update.source_id)}
                        disabled={importing || busy}
                      >
                        <Download className="h-4 w-4" />
                        {importing ? t("updates.importing") : t("action.import")}
                      </button>
                    ) : (
                      <span className="badge">
                        <CheckCircle2 className="h-3.5 w-3.5" />
                        {t("updates.up_to_date")}
                      </span>
                    )}
                  </div>
                </div>

                {update.release.body ? (
                  <div className="mt-3 border-t border-[var(--border)] pt-3">
                    <button
                      className="text-xs font-medium text-accent-300"
                      onClick={() =>
                        setExpanded(expanded === update.source_id ? null : update.source_id)
                      }
                    >
                      {t("updates.release_notes")}
                    </button>
                    {expanded === update.source_id ? (
                      <pre className="mono scrollbar mt-2 max-h-64 overflow-auto whitespace-pre-wrap rounded-xl bg-black/20 p-3 text-[11px] leading-relaxed text-slate-300">
                        {update.release.body}
                      </pre>
                    ) : null}
                  </div>
                ) : null}
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
