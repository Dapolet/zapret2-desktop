import { useEffect, useState } from "react";
import { Check, Loader2, Split } from "lucide-react";
import { useI18n } from "../i18n";
import type { AppConfig, SplitConfig } from "../types";
import { Card, SectionTitle } from "../components/Card";

export function SplitTunnel({
  config,
  onSave,
  notify,
}: {
  config: AppConfig;
  onSave: (config: AppConfig) => Promise<unknown>;
  notify: (message: string) => void;
}) {
  const { t } = useI18n();
  const [draft, setDraft] = useState<SplitConfig>(config.split);
  const [saving, setSaving] = useState(false);

  useEffect(() => setDraft(config.split), [config.split]);

  const save = async () => {
    setSaving(true);
    try {
      await onSave({ ...config, split: draft });
      notify(t("toast.saved"));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-5">
      <SectionTitle title={t("split.title")} subtitle={t("split.subtitle")} />

      <Card className="space-y-4">
        <div>
          <label className="muted mb-1.5 block text-xs font-medium uppercase tracking-wider">
            {t("split.mode")}
          </label>
          <select
            className="input"
            value={draft.mode}
            onChange={(event) => setDraft({ ...draft, mode: event.target.value })}
          >
            <option value="off">{t("split.off")}</option>
            <option value="include">{t("split.include")}</option>
            <option value="exclude">{t("split.exclude")}</option>
          </select>
        </div>

        <div>
          <label className="muted mb-1.5 block text-xs font-medium uppercase tracking-wider">
            {t("split.apps")}
          </label>
          <textarea
            className="input mono min-h-[160px] resize-y"
            value={draft.apps.join("\n")}
            onChange={(event) =>
              setDraft({
                ...draft,
                apps: event.target.value
                  .split("\n")
                  .map((line) => line.trim())
                  .filter(Boolean),
              })
            }
            placeholder={"Discord\nGoogle Chrome\nTelegram"}
            spellCheck={false}
          />
          <p className="muted mt-2 text-xs">One application name or executable path per line.</p>
        </div>

        <div className="flex items-center gap-2">
          <button className="btn btn-primary" onClick={save} disabled={saving}>
            {saving ? <Loader2 className="h-4 w-4 animate-spin" /> : <Check className="h-4 w-4" />}
            {t("action.save")}
          </button>
        </div>
      </Card>

      <div className="flex gap-3 rounded-2xl border border-[var(--border)] bg-[var(--panel)] p-4 text-sm">
        <Split className="mt-0.5 h-4 w-4 shrink-0 text-accent-300" />
        <p className="muted">{t("split.note")}</p>
      </div>
    </div>
  );
}
