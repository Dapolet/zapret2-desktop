import { useState, type ReactNode } from "react";
import {
  Download,
  ExternalLink,
  Languages,
  Loader2,
  MonitorCog,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { useI18n } from "../i18n";
import type { AppConfig, HelperInfo } from "../types";
import { Badge, Toggle } from "../components/Badge";
import { Card, SectionTitle } from "../components/Card";

export function Settings({
  config,
  helper,
  platformInfo,
  onSave,
  onInstall,
  onUninstall,
  onAutostart,
  onOpen,
  notify,
}: {
  config: AppConfig;
  helper: HelperInfo | null;
  platformInfo: Record<string, string>;
  onSave: (config: AppConfig) => Promise<unknown>;
  onInstall: () => Promise<void>;
  onUninstall: () => Promise<void>;
  onAutostart: (enabled: boolean) => Promise<unknown>;
  onOpen: (url: string) => void;
  notify: (message: string) => void;
}) {
  const { t, lang, setLang } = useI18n();
  const [saving, setSaving] = useState(false);
  const [helperBusy, setHelperBusy] = useState(false);

  const patch = async (updater: (draft: AppConfig) => void) => {
    const draft = structuredClone(config);
    updater(draft);
    setSaving(true);
    try {
      await onSave(draft);
    } finally {
      setSaving(false);
    }
  };

  const install = async () => {
    setHelperBusy(true);
    try {
      await onInstall();
      notify(t("toast.helper_installed"));
    } finally {
      setHelperBusy(false);
    }
  };

  const uninstall = async () => {
    setHelperBusy(true);
    try {
      await onUninstall();
      notify(t("toast.helper_removed"));
    } finally {
      setHelperBusy(false);
    }
  };

  return (
    <div className="space-y-5">
      <SectionTitle title={t("settings.title")} subtitle={t("settings.subtitle")} />

      <div className="grid gap-4 lg:grid-cols-2">
        <Card className="space-y-4">
          <div className="flex items-center gap-2 text-sm font-semibold">
            <Languages className="h-4 w-4 text-accent-300" />
            {t("settings.language")}
          </div>
          <div className="grid gap-2 sm:grid-cols-3">
            {[
              ["en", "English"],
              ["ru", "Русский"],
              ["uk", "Українська"],
            ].map(([code, label]) => (
              <button
                key={code}
                className={`btn ${lang === code ? "btn-primary" : ""}`}
                onClick={() => {
                  setLang(code);
                  patch((draft) => {
                    draft.ui.language = code;
                  });
                }}
              >
                {label}
              </button>
            ))}
          </div>

          <div className="flex items-center gap-2 pt-2 text-sm font-semibold">
            <MonitorCog className="h-4 w-4 text-accent-300" />
            {t("settings.theme")}
          </div>
          <select
            className="input"
            value={config.ui.theme}
            onChange={(event) =>
              patch((draft) => {
                draft.ui.theme = event.target.value;
              })
            }
          >
            <option value="dark">{t("settings.theme_dark")}</option>
            <option value="light">{t("settings.theme_light")}</option>
            <option value="system">{t("settings.theme_system")}</option>
          </select>
        </Card>

        <Card className="space-y-3">
          <Row
            title={t("settings.autostart")}
            control={
              <Toggle
                checked={config.ui.autostart}
                onChange={async (enabled) => {
                  await onAutostart(enabled);
                  notify(t("toast.saved"));
                }}
              />
            }
          />
          <Row
            title={t("settings.close_to_tray")}
            control={
              <Toggle
                checked={config.ui.close_to_tray}
                onChange={(value) =>
                  patch((draft) => {
                    draft.ui.close_to_tray = value;
                  })
                }
              />
            }
          />
          <Row
            title={t("settings.notifications")}
            control={
              <Toggle
                checked={config.updates.notify}
                onChange={(value) =>
                  patch((draft) => {
                    draft.updates.notify = value;
                  })
                }
              />
            }
          />
          <div className="flex items-center justify-between gap-4 rounded-xl border border-[var(--border)] px-3 py-2.5">
            <span className="text-sm">{t("settings.interval")}</span>
            <input
              className="input mono w-24"
              type="number"
              min={1}
              max={168}
              value={config.updates.interval_hours}
              onChange={(event) =>
                patch((draft) => {
                  draft.updates.interval_hours = Number(event.target.value) || 6;
                })
              }
            />
          </div>
          {saving ? (
            <div className="muted flex items-center gap-2 text-xs">
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
              {t("common.loading")}
            </div>
          ) : null}
        </Card>
      </div>

      <Card className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2 text-sm font-semibold">
            <ShieldCheck className="h-4 w-4 text-accent-300" />
            {t("settings.helper")}
          </div>
          <div className="flex flex-wrap gap-2">
            {helper?.installed ? (
              <button className="btn btn-danger" onClick={uninstall} disabled={helperBusy}>
                {helperBusy ? <Loader2 className="h-4 w-4 animate-spin" /> : <Trash2 className="h-4 w-4" />}
                {t("action.uninstall_helper")}
              </button>
            ) : (
              <button className="btn btn-primary" onClick={install} disabled={helperBusy}>
                {helperBusy ? <Loader2 className="h-4 w-4 animate-spin" /> : <Download className="h-4 w-4" />}
                {t("action.install_helper")}
              </button>
            )}
          </div>
        </div>

        <div className="grid gap-3 text-xs sm:grid-cols-2 lg:grid-cols-4">
          <Info label={t("helper.status")} value={helper?.installed ? t("common.yes") : t("common.no")} tone={helper?.installed ? "ok" : "warn"} />
          <Info label={t("status.elevated")} value={helper?.elevated ? t("common.yes") : t("common.no")} tone={helper?.elevated ? "ok" : "warn"} />
          <Info label={t("settings.platform")} value={helper?.platform ?? platformInfo.platform ?? "—"} />
          <Info label="daemon" value={helper?.daemon_version ? `v${helper.daemon_version}` : "—"} />
        </div>
        <div className="mono muted truncate text-[11px]">{helper?.socket}</div>
      </Card>

      <Card className="space-y-3">
        <div className="text-sm font-semibold">{t("settings.about")}</div>
        <div className="grid gap-3 text-xs sm:grid-cols-3">
          <Info label={t("settings.version")} value={platformInfo.version ?? "—"} />
          <Info label={t("settings.platform")} value={`${platformInfo.platform ?? "—"} · ${platformInfo.arch ?? ""}`} />
          <Info label={t("settings.engine")} value={platformInfo.engine ?? "—"} />
        </div>
        <div className="flex flex-wrap gap-3 pt-1 text-xs">
          <button
            className="text-accent-300 inline-flex items-center gap-1 hover:underline"
            onClick={() => onOpen("https://github.com/bol-van/zapret2")}
          >
            bol-van/zapret2 <ExternalLink className="h-3 w-3" />
          </button>
          <button
            className="text-accent-300 inline-flex items-center gap-1 hover:underline"
            onClick={() => onOpen("https://github.com/Flowseal/zapret-discord-youtube")}
          >
            Flowseal strategies <ExternalLink className="h-3 w-3" />
          </button>
          <button
            className="text-accent-300 inline-flex items-center gap-1 hover:underline"
            onClick={() => onOpen("https://github.com/valnesfjord/tg-ws-proxy-rs")}
          >
            tg-ws-proxy-rs <ExternalLink className="h-3 w-3" />
          </button>
        </div>
      </Card>
    </div>
  );
}

function Row({ title, control }: { title: string; control: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4 rounded-xl border border-[var(--border)] px-3 py-2.5">
      <span className="text-sm">{title}</span>
      {control}
    </div>
  );
}

function Info({
  label,
  value,
  tone,
}: {
  label: string;
  value: string;
  tone?: "ok" | "warn" | "fail";
}) {
  return (
    <div className="rounded-xl border border-[var(--border)] px-3 py-2">
      <div className="muted text-[10px] uppercase tracking-wider">{label}</div>
      <div className="mt-1 truncate">
        {tone ? (
          <Badge tone={tone}>{value}</Badge>
        ) : (
          <span className="font-medium">{value}</span>
        )}
      </div>
    </div>
  );
}
