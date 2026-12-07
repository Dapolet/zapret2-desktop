export type EngineKind = "winws2" | "nfqws2" | "tpws";
export type BypassMode = "full" | "strict" | "gaming";
export type LogLevel = "trace" | "debug" | "info" | "warn" | "error";
export type CheckStatus = "pass" | "warn" | "fail" | "skip";
export type UpdateSourceKind = "strategy" | "engine" | "bridge";

export interface PortRange {
  from: number;
  to: number;
}

export interface CaptureSpec {
  tcp: PortRange[];
  udp: PortRange[];
}

export type ProfileSource =
  | { kind: "builtin" }
  | { kind: "flowseal"; version: string; file: string }
  | { kind: "custom" };

export interface Profile {
  id: string;
  name: string;
  description: string;
  source: ProfileSource;
  engine: EngineKind;
  mode: BypassMode;
  args: string[];
  capture: CaptureSpec;
  hostlists: string[];
  ipsets: string[];
  exclusions: string[];
  builtin: boolean;
}

export interface Status {
  running: boolean;
  profile_id: string | null;
  profile_name: string | null;
  engine: EngineKind | null;
  pid: number | null;
  uptime_seconds: number;
  started_at: string | null;
  last_error: string | null;
  elevated: boolean;
}

export interface LogEntry {
  seq: number;
  timestamp: string;
  level: LogLevel;
  target: string;
  message: string;
}

export interface LogsPage {
  entries: LogEntry[];
  next_seq: number;
}

export interface ProbeResult {
  target: string;
  ok: boolean;
  status: number | null;
  latency_ms: number;
  detail: string;
}

export interface DoctorCheck {
  id: string;
  title: string;
  status: CheckStatus;
  detail: string;
  fix_hint: string | null;
}

export interface DoctorReport {
  generated_at: string;
  checks: DoctorCheck[];
}

export interface ReleaseAsset {
  name: string;
  size: number;
  download_url: string;
}

export interface ReleaseInfo {
  tag: string;
  name: string;
  published_at: string;
  html_url: string;
  body: string;
  prerelease: boolean;
  assets: ReleaseAsset[];
}

export interface UpdateCheck {
  source_id: string;
  source_label: string;
  repo: string;
  kind: UpdateSourceKind;
  latest_tag: string;
  current_tag: string | null;
  update_available: boolean;
  release: ReleaseInfo;
  checked_at: string;
  from_cache: boolean;
  error: string | null;
}

export interface UpdateSource {
  id: string;
  label: string;
  repo: string;
  kind: UpdateSourceKind;
  enabled: boolean;
}

export interface UiConfig {
  language: string;
  theme: string;
  close_to_tray: boolean;
  autostart: boolean;
  notifications: boolean;
  minimize_on_start: boolean;
  check_updates_on_start: boolean;
}

export interface UpdatesConfig {
  interval_hours: number;
  notify: boolean;
  check_on_start: boolean;
  include_prerelease: boolean;
  sources: UpdateSource[];
}

export interface EngineConfig {
  mode: BypassMode;
  active_profile: string | null;
  auto_tune: boolean;
  watchdog: boolean;
  watchdog_interval_seconds: number;
  game_filter_tcp: string;
  game_filter_udp: string;
  quic_to_tcp: boolean;
  monkey_driver: boolean;
  debug_logs: boolean;
}

export interface TelegramConfig {
  enabled: boolean;
  mode: string;
  allow_lan: boolean;
  secret: string;
  domains: string[];
  port: number;
}

export interface DnsConfig {
  mode: string;
  primary: string;
  secondary: string;
  split_blocked: string;
  split_other: string;
}

export interface SplitConfig {
  mode: string;
  apps: string[];
}

export interface DiagnosticsConfig {
  speedtest_url: string;
  probe_timeout_ms: number;
}

export interface AppConfig {
  schema: number;
  ui: UiConfig;
  updates: UpdatesConfig;
  engine: EngineConfig;
  telegram: TelegramConfig;
  dns: DnsConfig;
  split: SplitConfig;
  diagnostics: DiagnosticsConfig;
}

export interface HelperInfo {
  installed: boolean;
  elevated: boolean;
  socket: string;
  daemon_version: string | null;
  platform: string;
}

export interface Bootstrap {
  config: AppConfig;
  profiles: Profile[];
  warnings: string[];
  status: Status;
  updates: UpdateCheck[];
  helper: HelperInfo;
  platform: string;
  version: string;
}

export interface ProfilesResponse {
  profiles: Profile[];
  warnings: string[];
}
