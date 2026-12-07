import { useEffect, useState } from "react";
import { Check, Copy, Loader2, QrCode, Send, Wifi } from "lucide-react";
import { QRCodeSVG } from "qrcode.react";
import { useI18n } from "../i18n";
import type { AppConfig, TelegramConfig } from "../types";
import { Badge, Toggle } from "../components/Badge";
import { Card, SectionTitle } from "../components/Card";

export function Telegram({
  config,
  onSave,
  notify,
}: {
  config: AppConfig;
  onSave: (telegram: TelegramConfig) => Promise<void>;
  notify: (message: string) => void;
}) {
  const { t } = useI18n();
  const [draft, setDraft] = useState<TelegramConfig>(config.telegram);
  const [saving, setSaving] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    setDraft(config.telegram);
  }, [config.telegram]);

  const link =
    draft.secret && draft.port
      ? `tg://proxy?server=127.0.0.1&port=${draft.port}&secret=${encodeURIComponent(draft.secret)}`
      : "";

  const save = async () => {
    setSaving(true);
    try {
      await onSave(draft);
      notify(t("toast.saved"));
    } finally {
      setSaving(false);
    }
  };

  const copy = async () => {
    if (!link) return;
    await navigator.clipboard.writeText(link);
    setCopied(true);
    notify(t("toast.copied"));
    setTimeout(() => setCopied(false), 1600);
  };

  return (
    <div className="space-y-5">
      <SectionTitle title={t("telegram.title")} subtitle={t("telegram.subtitle")} />

      <Card>
        <div className="flex items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="grid h-10 w-10 place-items-center rounded-xl bg-accent-400/10">
              <Send className="h-5 w-5 text-accent-300" />
            </div>
            <div>
              <div className="text-sm font-semibold">{t("telegram.enable")}</div>
              <div className="muted text-xs">{t("telegram.coming_soon")}</div>
            </div>
          </div>
          <Toggle
            checked={draft.enabled}
            onChange={(enabled) => setDraft({ ...draft, enabled })}
            label={t("telegram.enable")}
          />
        </div>
      </Card>

      <div className="grid gap-4 lg:grid-cols-[1.2fr_0.8fr]">
        <Card className="space-y-4">
          <div>
            <label className="muted mb-1.5 block text-xs font-medium uppercase tracking-wider">
              {t("telegram.mode")}
            </label>
            <select
              className="input"
              value={draft.mode}
              onChange={(event) => setDraft({ ...draft, mode: event.target.value })}
            >
              <option value="auto">auto</option>
              <option value="direct">direct</option>
              <option value="cf">cloudflare</option>
            </select>
          </div>
          <div className="grid gap-3 sm:grid-cols-2">
            <div>
              <label className="muted mb-1.5 block text-xs font-medium uppercase tracking-wider">
                {t("telegram.secret")}
              </label>
              <input
                className="input mono"
                value={draft.secret}
                onChange={(event) => setDraft({ ...draft, secret: event.target.value })}
                spellCheck={false}
              />
            </div>
            <div>
              <label className="muted mb-1.5 block text-xs font-medium uppercase tracking-wider">
                Port
              </label>
              <input
                className="input mono"
                type="number"
                min={0}
                max={65535}
                value={draft.port}
                onChange={(event) =>
                  setDraft({ ...draft, port: Number(event.target.value) || 0 })
                }
              />
            </div>
          </div>
          <div className="flex items-center justify-between gap-4 rounded-xl border border-[var(--border)] px-3 py-2.5">
            <div className="flex items-center gap-2 text-sm">
              <Wifi className="h-4 w-4 text-slate-400" />
              {t("telegram.allow_lan")}
            </div>
            <Toggle
              checked={draft.allow_lan}
              onChange={(allow_lan) => setDraft({ ...draft, allow_lan })}
            />
          </div>
          <div className="flex flex-wrap gap-2">
            <button className="btn btn-primary" onClick={save} disabled={saving}>
              {saving ? <Loader2 className="h-4 w-4 animate-spin" /> : <Check className="h-4 w-4" />}
              {t("telegram.save")}
            </button>
            <button className="btn" onClick={copy} disabled={!link}>
              {copied ? <Check className="h-4 w-4" /> : <Copy className="h-4 w-4" />}
              {t("telegram.copy_link")}
            </button>
          </div>
        </Card>

        <Card className="flex flex-col items-center justify-center gap-4 text-center">
          <div className="grid h-52 w-52 place-items-center rounded-3xl border border-[var(--border)] bg-white p-4">
            {link ? (
              <QRCodeSVG value={link} size={180} bgColor="#ffffff" fgColor="#07101d" />
            ) : (
              <QrCode className="h-16 w-16 text-slate-300" />
            )}
          </div>
          <p className="muted max-w-[240px] text-xs">{t("telegram.qr_hint")}</p>
          <Badge tone={link ? "ok" : "warn"}>{link ? "link ready" : "no secret"}</Badge>
        </Card>
      </div>
    </div>
  );
}
