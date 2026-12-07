import {
  AlertTriangle,
  CheckCircle2,
  Loader2,
  MinusCircle,
  Stethoscope,
  XCircle,
} from "lucide-react";
import { useI18n } from "../i18n";
import type { CheckStatus, DoctorReport } from "../types";
import { Badge } from "../components/Badge";
import { Card, SectionTitle } from "../components/Card";

export function Doctor({
  report,
  busy,
  onRun,
}: {
  report: DoctorReport | null;
  busy: boolean;
  onRun: () => void;
}) {
  const { t } = useI18n();
  return (
    <div className="space-y-5">
      <SectionTitle
        title={t("doctor.title")}
        subtitle={t("doctor.subtitle")}
        action={
          <button className="btn btn-primary" onClick={onRun} disabled={busy}>
            {busy ? <Loader2 className="h-4 w-4 animate-spin" /> : <Stethoscope className="h-4 w-4" />}
            {t("doctor.run")}
          </button>
        }
      />

      {!report ? (
        <Card>
          <p className="muted text-sm">{t("doctor.no_report")}</p>
        </Card>
      ) : (
        <>
          <div className="flex flex-wrap items-center gap-2">
            <Badge tone={report.checks.some((check) => check.status === "fail") ? "fail" : "ok"}>
              {report.checks.filter((check) => check.status === "pass").length} pass ·{" "}
              {report.checks.filter((check) => check.status === "warn").length} warn ·{" "}
              {report.checks.filter((check) => check.status === "fail").length} fail
            </Badge>
            <span className="muted text-xs">{report.generated_at}</span>
          </div>

          <div className="space-y-2">
            {report.checks.map((check) => (
              <Card key={check.id} className="p-4">
                <div className="flex items-start gap-3">
                  <StatusIcon status={check.status} />
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <h3 className="text-sm font-semibold">{check.title}</h3>
                      <Badge tone={tone(check.status)}>{t(`doctor.${check.status}`)}</Badge>
                    </div>
                    <p className="muted mono mt-1 whitespace-pre-wrap text-xs">{check.detail}</p>
                    {check.fix_hint ? (
                      <p className="mt-2 text-xs text-accent-300">{check.fix_hint}</p>
                    ) : null}
                  </div>
                </div>
              </Card>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

function StatusIcon({ status }: { status: CheckStatus }) {
  if (status === "pass") return <CheckCircle2 className="mt-0.5 h-5 w-5 shrink-0 text-accent-300" />;
  if (status === "warn") return <AlertTriangle className="mt-0.5 h-5 w-5 shrink-0 text-amber-300" />;
  if (status === "fail") return <XCircle className="mt-0.5 h-5 w-5 shrink-0 text-rose-400" />;
  return <MinusCircle className="mt-0.5 h-5 w-5 shrink-0 text-slate-500" />;
}

function tone(status: CheckStatus): "ok" | "warn" | "fail" | "neutral" {
  if (status === "pass") return "ok";
  if (status === "warn") return "warn";
  if (status === "fail") return "fail";
  return "neutral";
}
