import { invoke } from "@tauri-apps/api/core";
import type {
  AppConfig,
  Bootstrap,
  BypassMode,
  DoctorReport,
  HelperInfo,
  LogsPage,
  ProbeResult,
  ProfilesResponse,
  Status,
  TelegramConfig,
  UpdateCheck,
} from "./types";

export const api = {
  bootstrap: () => invoke<Bootstrap>("get_bootstrap"),
  profiles: () => invoke<ProfilesResponse>("get_profiles"),
  config: () => invoke<AppConfig>("get_config"),
  saveConfig: (config: AppConfig) => invoke<AppConfig>("save_config", { config }),
  start: (id: string, mode: BypassMode) =>
    invoke<Status>("start_profile", { id, mode }),
  stop: () => invoke<Status>("stop_bypass"),
  status: () => invoke<Status>("get_status"),
  logs: (afterSeq: number, limit = 400) =>
    invoke<LogsPage>("get_logs", { afterSeq, limit }),
  clearLogs: () => invoke<void>("clear_logs"),
  doctor: () => invoke<DoctorReport>("run_doctor"),
  probe: (target: string, timeoutMs?: number) =>
    invoke<ProbeResult>("probe", { target, timeoutMs }),
  checkUpdates: () => invoke<UpdateCheck[]>("check_updates"),
  updateDetails: () => invoke<UpdateCheck[]>("get_update_details"),
  importUpdate: (sourceId: string) =>
    invoke<ProfilesResponse>("import_update", { sourceId }),
  installHelper: () => invoke<HelperInfo>("install_helper"),
  uninstallHelper: () => invoke<HelperInfo>("uninstall_helper"),
  setAutostart: (enabled: boolean) =>
    invoke<AppConfig>("set_autostart", { enabled }),
  openExternal: (url: string) => invoke<void>("open_external", { url }),
  saveTelegram: (telegram: TelegramConfig) =>
    invoke<AppConfig>("save_telegram_config", { telegram }),
  platformInfo: () => invoke<Record<string, string>>("platform_info"),
};

export function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return JSON.stringify(error);
}
