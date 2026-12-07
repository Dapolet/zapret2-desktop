import { useCallback, useEffect, useRef, useState } from "react";
import { AlertTriangle, Loader2, Zap } from "lucide-react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { api, errorText } from "./api";
import { useI18n } from "./i18n";
import type { Tab } from "./navigation";
import type {
  AppConfig,
  BypassMode,
  DoctorReport,
  HelperInfo,
  LogEntry,
  ProbeResult,
  Profile,
  Status,
  TelegramConfig,
  UpdateCheck,
} from "./types";
import { Sidebar } from "./components/Sidebar";
import { TopBar } from "./components/TopBar";
import { Dashboard } from "./pages/Dashboard";
import { Strategies } from "./pages/Strategies";
import { Updates } from "./pages/Updates";
import { Telegram } from "./pages/Telegram";
import { Dns } from "./pages/Dns";
import { SplitTunnel } from "./pages/SplitTunnel";
import { Doctor } from "./pages/Doctor";
import { Logs } from "./pages/Logs";
import { Settings } from "./pages/Settings";

type Toast = { id: number; message: string; tone: "ok" | "error" };

export default function App() {
  const { t, lang, setLang } = useI18n();
  const [tab, setTab] = useState<Tab>("dashboard");
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [status, setStatus] = useState<Status | null>(null);
  const [updates, setUpdates] = useState<UpdateCheck[]>([]);
  const [helper, setHelper] = useState<HelperInfo | null>(null);
  const [platformInfo, setPlatformInfo] = useState<Record<string, string>>({});
  const [probe, setProbe] = useState<ProbeResult | null>(null);
  const [doctor, setDoctor] = useState<DoctorReport | null>(null);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [checking, setChecking] = useState(false);
  const [importingId, setImportingId] = useState<string | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);
  const lastSeq = useRef(0);

  const notify = useCallback((message: string, tone: "ok" | "error" = "ok") => {
    setToast({ id: Date.now(), message, tone });
  }, []);

  const showError = useCallback(
    (error: unknown) => notify(errorText(error), "error"),
    [notify],
  );

  const loadBootstrap = useCallback(async () => {
    const boot = await api.bootstrap();
    setConfig(boot.config);
    setProfiles(boot.profiles);
    setWarnings(boot.warnings);
    setStatus(boot.status);
    setUpdates(boot.updates);
    setHelper(boot.helper);
    if (boot.config.ui.language !== lang) setLang(boot.config.ui.language);
    setLoading(false);
  }, [lang, setLang]);

  useEffect(() => {
    loadBootstrap().catch((error) => {
      showError(error);
      setLoading(false);
    });
    api.platformInfo().then(setPlatformInfo).catch(() => undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const id = window.setInterval(() => {
      api
        .status()
        .then((next) => {
          setStatus(next);
          setHelper((current) =>
            current ? { ...current, elevated: next.elevated } : current,
          );
        })
        .catch(() => undefined);
    }, 2500);
    return () => window.clearInterval(id);
  }, []);

  useEffect(() => {
    let cancelled = false;
    const tick = async () => {
      try {
        const page = await api.logs(lastSeq.current);
        if (cancelled) return;
        if (page.entries.length > 0) {
          lastSeq.current = page.next_seq;
          setLogs((current) => [...current, ...page.entries].slice(-1500));
        }
      } catch {
        // daemon not running yet
      }
    };
    const id = window.setInterval(tick, 1300);
    tick();
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, []);

  useEffect(() => {
    const unlisteners: Promise<UnlistenFn>[] = [];
    unlisteners.push(
      listen("updates-changed", () => {
        api.updateDetails().then(setUpdates).catch(() => undefined);
      }),
    );
    unlisteners.push(
      listen("profiles-changed", () => {
        api
          .profiles()
          .then((response) => {
            setProfiles(response.profiles);
            setWarnings(response.warnings);
          })
          .catch(() => undefined);
      }),
    );
    unlisteners.push(
      listen("status-changed", () => {
        api.status().then(setStatus).catch(() => undefined);
      }),
    );
    unlisteners.push(
      listen("helper-changed", () => {
        loadBootstrap().catch(() => undefined);
      }),
    );
    unlisteners.push(
      listen("config-changed", () => {
        loadBootstrap().catch(() => undefined);
      }),
    );
    return () => {
      for (const unlisten of unlisteners) {
        unlisten.then((fn) => fn()).catch(() => undefined);
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (config && config.ui.language !== lang) setLang(config.ui.language);
  }, [config?.ui.language, lang, setLang]);

  useEffect(() => {
    if (!config) return;
    const root = document.documentElement;
    const apply = () => {
      const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
      const dark = config.ui.theme === "dark" || (config.ui.theme === "system" && prefersDark);
      root.classList.toggle("light", !dark);
      root.classList.toggle("dark", dark);
    };
    apply();
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [config?.ui.theme]);

  useEffect(() => {
    if (!toast) return;
    const id = window.setTimeout(() => setToast(null), 3200);
    return () => window.clearTimeout(id);
  }, [toast]);

  const saveConfig = useCallback(
    async (next: AppConfig) => {
      const saved = await api.saveConfig(next);
      setConfig(saved);
      if (saved.ui.language !== lang) setLang(saved.ui.language);
    },
    [lang, setLang],
  );

  const startProfile = useCallback(
    async (profile: Profile) => {
      if (!config) return;
      setBusy(true);
      try {
        const next = await api.start(profile.id, config.engine.mode);
        setStatus(next);
        notify(t("toast.started"));
      } catch (error) {
        showError(error);
      } finally {
        setBusy(false);
      }
    },
    [config, notify, showError, t],
  );

  const startDefault = useCallback(() => {
    if (!config) return;
    const preferred = ["builtin-macos-balanced", "builtin-winws2-flowseal", "builtin-nfqws2-flowseal"];
    const profile =
      profiles.find((item) => item.id === config.engine.active_profile) ??
      profiles.find((item) => item.id === status?.profile_id) ??
      profiles.find((item) => preferred.includes(item.id)) ??
      profiles.find((item) => item.builtin);
    if (!profile) {
      setTab("strategies");
      notify(t("dashboard.no_profile"), "error");
      return;
    }
    void startProfile(profile);
  }, [config, notify, profiles, startProfile, status?.profile_id, t]);

  const stop = useCallback(async () => {
    setBusy(true);
    try {
      const next = await api.stop();
      setStatus(next);
      notify(t("toast.stopped"));
    } catch (error) {
      showError(error);
    } finally {
      setBusy(false);
    }
  }, [notify, showError, t]);

  const applyMode = useCallback(
    async (mode: BypassMode) => {
      if (!config) return;
      const next = structuredClone(config);
      next.engine.mode = mode;
      try {
        await saveConfig(next);
        if (status?.running && status.profile_id) {
          setBusy(true);
          await api.stop();
          const restarted = await api.start(status.profile_id, mode);
          setStatus(restarted);
          setBusy(false);
        }
      } catch (error) {
        setBusy(false);
        showError(error);
      }
    },
    [config, saveConfig, showError, status?.profile_id, status?.running],
  );

  const runProbe = useCallback(
    async (target: string) => {
      setBusy(true);
      try {
        setProbe(await api.probe(target));
      } catch (error) {
        showError(error);
      } finally {
        setBusy(false);
      }
    },
    [showError],
  );

  const checkUpdates = useCallback(async () => {
    setChecking(true);
    try {
      setUpdates(await api.checkUpdates());
      notify(t("toast.checked"));
    } catch (error) {
      showError(error);
    } finally {
      setChecking(false);
    }
  }, [notify, showError, t]);

  const importUpdate = useCallback(
    async (sourceId: string) => {
      setImportingId(sourceId);
      try {
        const response = await api.importUpdate(sourceId);
        setProfiles(response.profiles);
        setWarnings(response.warnings);
        setUpdates(await api.updateDetails());
        notify(t("toast.update_imported"));
      } catch (error) {
        showError(error);
      } finally {
        setImportingId(null);
      }
    },
    [notify, showError, t],
  );

  const installHelper = useCallback(async () => {
    try {
      setHelper(await api.installHelper());
      await loadBootstrap();
    } catch (error) {
      showError(error);
    }
  }, [loadBootstrap, showError]);

  const uninstallHelper = useCallback(async () => {
    try {
      setHelper(await api.uninstallHelper());
      await loadBootstrap();
    } catch (error) {
      showError(error);
    }
  }, [loadBootstrap, showError]);

  const runDoctor = useCallback(async () => {
    setBusy(true);
    try {
      setDoctor(await api.doctor());
    } catch (error) {
      showError(error);
    } finally {
      setBusy(false);
    }
  }, [showError]);

  const openExternal = useCallback(
    (url: string) => {
      api.openExternal(url).catch(showError);
    },
    [showError],
  );

  if (loading || !config || !status || !helper) {
    return (
      <div className="grid h-full place-items-center">
        <div className="flex flex-col items-center gap-4">
          <div className="grid h-16 w-16 place-items-center rounded-3xl bg-accent-400/10 ring-1 ring-accent-400/25">
            <Zap className="h-7 w-7 text-accent-300" />
          </div>
          <div className="muted flex items-center gap-2 text-sm">
            <Loader2 className="h-4 w-4 animate-spin" />
            {t("common.loading")}
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-full">
      <Sidebar
        active={tab}
        onChange={setTab}
        helper={helper}
        version={platformInfo.version ?? "0.1.0"}
      />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar
          status={status}
          busy={busy}
          onStart={startDefault}
          onStop={stop}
          onRefresh={() => loadBootstrap().catch(showError)}
        />
        {!helper.installed ? (
          <button
            className="flex items-center gap-2 border-b border-amber-400/20 bg-amber-400/5 px-6 py-2 text-left text-xs text-amber-200"
            onClick={() => setTab("settings")}
          >
            <AlertTriangle className="h-3.5 w-3.5" />
            {t("status.helper_missing")} — {t("action.install_helper")}
          </button>
        ) : null}
        {warnings.length > 0 ? (
          <div className="border-b border-amber-400/20 bg-amber-400/5 px-6 py-2 text-xs text-amber-200">
            {warnings.join(" · ")}
          </div>
        ) : null}

        <main className="scrollbar min-h-0 flex-1 overflow-auto p-6">
          {tab === "dashboard" && (
            <Dashboard
              status={status}
              profiles={profiles}
              updates={updates}
              helper={helper}
              probe={probe}
              busy={busy}
              currentMode={config.engine.mode}
              onStart={startDefault}
              onStop={stop}
              onProbe={runProbe}
              onMode={applyMode}
              onTab={setTab}
            />
          )}
          {tab === "strategies" && (
            <Strategies
              profiles={profiles}
              status={status}
              busy={busy}
              onStart={startProfile}
              onTab={setTab}
            />
          )}
          {tab === "updates" && (
            <Updates
              updates={updates}
              busy={checking}
              importingId={importingId}
              onCheck={checkUpdates}
              onImport={importUpdate}
              onOpen={openExternal}
            />
          )}
          {tab === "telegram" && (
            <Telegram
              config={config}
              notify={(message) => notify(message)}
              onSave={async (telegram: TelegramConfig) => {
                const saved = await api.saveTelegram(telegram);
                setConfig(saved);
              }}
            />
          )}
          {tab === "dns" && <Dns config={config} onSave={saveConfig} notify={notify} />}
          {tab === "split" && (
            <SplitTunnel config={config} onSave={saveConfig} notify={notify} />
          )}
          {tab === "doctor" && <Doctor report={doctor} busy={busy} onRun={runDoctor} />}
          {tab === "logs" && (
            <div className="h-[calc(100vh-7rem)] min-h-[420px]">
              <Logs
                entries={logs}
                busy={busy}
                onClear={async () => {
                  await api.clearLogs();
                  setLogs([]);
                  lastSeq.current = 0;
                }}
                onRefresh={() => undefined}
              />
            </div>
          )}
          {tab === "settings" && (
            <Settings
              config={config}
              helper={helper}
              platformInfo={platformInfo}
              onSave={saveConfig}
              onInstall={installHelper}
              onUninstall={uninstallHelper}
              onAutostart={async (enabled) => {
                const saved = await api.setAutostart(enabled);
                setConfig(saved);
              }}
              onOpen={openExternal}
              notify={(message) => notify(message)}
            />
          )}
        </main>
      </div>

      {toast ? (
        <div className="pointer-events-none fixed bottom-5 right-5 z-50 animate-fade-up">
          <div
            className={`rounded-xl border px-4 py-3 text-sm shadow-card backdrop-blur ${
              toast.tone === "error"
                ? "border-rose-400/30 bg-rose-500/10 text-rose-200"
                : "border-accent-400/30 bg-accent-400/10 text-accent-200"
            }`}
          >
            {toast.message}
          </div>
        </div>
      ) : null}
    </div>
  );
}
