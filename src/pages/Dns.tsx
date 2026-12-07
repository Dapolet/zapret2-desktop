import { useEffect, useState } from "react";
import { Check, Globe2, Loader2 } from "lucide-react";
import { useI18n } from "../i18n";
import type { AppConfig, DnsConfig } from "../types";
import { Card, SectionTitle } from "../components/Card";

export function Dns({
  config,
  onSave,
  notify,
}: {
  config: AppConfig;
  onSave: (config: AppConfig) => Promise<unknown>;
  notify: (message: string) => void;
}) {
  const { t } = useI18n();
  const [draft, setDraft] = useState<DnsConfig>(config.dns);
  const [saving, setSaving] = useState(false);

  useEffect(() => setDraft(config.dns), [config.dns]);

  const save = async () => {
    setSaving(true);
    try {
      await onSave({ ...config, dns: draft });
      notify(t("toast.saved"));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-5">
      <SectionTitle title={t("dns.title")} subtitle={t("dns.subtitle")} />

      <div className="grid gap-4 lg:grid-cols-[1.1fr_0.9fr]">
        <Card className="space-y-4">
          <div>
            <label className="muted mb-1.5 block text-xs font-medium uppercase tracking-wider">
              {t("dns.mode")}
            </label>
            <select
              className="input"
              value={draft.mode}
              onChange={(event) => setDraft({ ...draft, mode: event.target.value })}
            >
              <option value="system">{t("dns.system")}</option>
              <option value="custom">{t("dns.custom")}</option>
              <option value="split">{t("dns.split")}</option>
            </select>
          </div>

          {draft.mode !== "system" ? (
            <div className="grid gap-3 sm:grid-cols-2">
              <Field
                label={t("dns.primary")}
                value={draft.primary}
                onChange={(primary) => setDraft({ ...draft, primary })}
              />
              <Field
                label={t("dns.secondary")}
                value={draft.secondary}
                onChange={(secondary) => setDraft({ ...draft, secondary })}
              />
            </div>
          ) : null}

          {draft.mode === "split" ? (
            <div className="grid gap-3 sm:grid-cols-2">
              <Field
                label={`${t("dns.split")} — blocked`}
                value={draft.split_blocked}
                onChange={(split_blocked) => setDraft({ ...draft, split_blocked })}
              />
              <Field
                label={`${t("dns.split")} — other`}
                value={draft.split_other}
                onChange={(split_other) => setDraft({ ...draft, split_other })}
              />
            </div>
          ) : null}

          <div className="flex items-center gap-2">
            <button className="btn btn-primary" onClick={save} disabled={saving}>
              {saving ? <Loader2 className="h-4 w-4 animate-spin" /> : <Check className="h-4 w-4" />}
              {t("dns.apply")}
            </button>
          </div>
          <p className="muted text-xs">{t("dns.note")}</p>
        </Card>

        <Card>
          <div className="mb-3 flex items-center gap-2 text-sm font-semibold">
            <Globe2 className="h-4 w-4 text-accent-300" />
            {t("dns.title")}
          </div>
          <div className="space-y-2 text-xs">
            {[
              ["Cloudflare", "1.1.1.1 / 1.0.0.1"],
              ["Google", "8.8.8.8 / 8.8.4.4"],
              ["Quad9", "9.9.9.9 / 149.112.112.112"],
              ["AdGuard", "94.140.14.14 / 94.140.15.15"],
            ].map(([name, servers]) => (
              <button
                key={name}
                className="flex w-full items-center justify-between rounded-xl border border-[var(--border)] px-3 py-2 text-left transition hover:bg-white/5"
                onClick={() =>
                  setDraft({
                    ...draft,
                    mode: "custom",
                    primary: servers.split(" / ")[0],
                    secondary: servers.split(" / ")[1],
                  })
                }
              >
                <span>{name}</span>
                <span className="mono muted">{servers}</span>
              </button>
            ))}
          </div>
        </Card>
      </div>
    </div>
  );
}

function Field({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <div>
      <label className="muted mb-1.5 block text-xs font-medium uppercase tracking-wider">
        {label}
      </label>
      <input className="input mono" value={value} onChange={(event) => onChange(event.target.value)} />
    </div>
  );
}
