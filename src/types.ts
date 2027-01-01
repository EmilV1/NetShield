export type VpnProtocol = 'vless' | 'vmess' | 'trojan' | 'shadowsocks' | 'xray_json';
export type VpnMode = 'system_proxy' | 'tun';
export type RuleMatchType = 'domain' | 'ip';
export type RuleAction = 'proxy' | 'direct' | 'block';
export type SplitTunnelMode = 'exclude' | 'include';
export type GameFilterMode = 'disabled' | 'all' | 'tcp' | 'udp';
export type ZapretIpsetMode = 'none' | 'loaded' | 'any';
export type YoutubeWsMode = 'disabled' | 'ws-fake' | 'ws-disorder' | 'ws-disorder2';
export type UiStyle = 'obsidian' | 'emerald' | 'amber' | 'mono';
export type ZapretStartupMode = 'off' | 'notify' | 'auto';

export interface StartupToastState {
  stage: 'idle' | 'prompt' | 'benchmarking' | 'done' | 'error' | string;
  title: string;
  message: string;
  failed_services: string[];
  current_strategy: string | null;
  selected_strategy: string | null;
  progress_current: number;
  progress_total: number;
  progress_strategy: string;
  latency_ms: number | null;
}

export interface ZapretUpdateInfo {
  current_version: string;
  latest_version: string;
  has_update: boolean;
  release_url: string;
  download_url: string | null;
  published_at: string | null;
}

export interface ServerNode {
  id: string;
  name: string;
  protocol: VpnProtocol;
  address: string;
  port: number;
  raw_uri: string;
  subscription_id: string | null;
  ping_ms: number | null;
  params: Record<string, unknown>;
}

export interface Subscription {
  id: string;
  name: string;
  url: string;
  updated_at: string | null;
  upload: number | null;
  download: number | null;
  total: number | null;
  expire: number | null;
  auto_update: boolean;
}

export interface RoutingRule {
  id: string;
  pattern: string;
  match_type: RuleMatchType;
  action: RuleAction;
  enabled: boolean;
}

export interface SplitTunnelConfig {
  enabled: boolean;
  mode: SplitTunnelMode;
  apps: string[];
}

export interface ZapretGameFilter {
  mode: GameFilterMode;
  tcp_range: string;
  udp_range: string;
}

export interface HotkeyConfig {
  enabled: boolean;
  toggle_vpn: string;
  toggle_zapret: string;
  toggle_tg: string;
  clean_internet: string;
  toggle_window: string;
}

export interface AppSettings {
  theme: 'dark' | 'light';
  ui_style: UiStyle;
  autostart: boolean;
  close_to_tray: boolean;
  socks_port: number;
  http_port: number;
  bypass_ru: boolean;
  bypass_lan: boolean;
  smart_coexistence: boolean;
  exclusive_mode: boolean;
  keep_tg_on_exit: boolean;
  intercept_happ_links: boolean;
  animations_enabled: boolean;
  zapret_startup_mode: ZapretStartupMode;
  hotkeys: HotkeyConfig;
}

export interface AppData {
  subscriptions: Subscription[];
  servers: ServerNode[];
  selected_server_id: string | null;
  vpn_mode: VpnMode;
  routing_rules: RoutingRule[];
  split_tunnel: SplitTunnelConfig;
  selected_zapret_strategy: string | null;
  settings: AppSettings;
}

export interface RuntimeStatus {
  vpn_running: boolean;
  vpn_mode: VpnMode;
  active_server_id: string | null;
  active_server_name: string | null;
  active_server_ip: string | null;
  zapret_running: boolean;
  zapret_service_installed: boolean;
  zapret_service_running: boolean;
  zapret_service_strategy: string | null;
  active_zapret_strategy: string | null;
  zapret_version: string;
  tg_running: boolean;
  tg_autostart: boolean;
  tg_port: number;
  tg_version: string;
  tg_link: string;
  tg_stats: TgProxyStats;
  socks_port: number;
  http_port: number;
  is_admin: boolean;
  warnings: string[];
  excluded_vpn_ips: string[];
}

export interface LogEntry {
  timestamp: string;
  source: 'vpn' | 'zapret' | 'system' | string;
  level: 'info' | 'warn' | 'error' | string;
  message: string;
}

export interface ConnectivityTestResult {
  name: string;
  url: string;
  ok: boolean;
  status_code: number | null;
  latency_ms: number;
  error: string | null;
}

export interface StrategyBenchmarkItem {
  strategy: string;
  discord_ok: boolean;
  youtube_ok: boolean;
  passed: number;
  total: number;
  avg_latency_ms: number;
  results: ConnectivityTestResult[];
}

export interface BenchmarkProgress {
  current: number;
  total: number;
  current_strategy: string;
  item: StrategyBenchmarkItem | null;
  done: boolean;
  cancelled: boolean;
}

export interface GeneratedConfigs {
  xray: Record<string, unknown>;
  singbox: Record<string, unknown>;
}

export interface TgProxyConfig {
  host: string;
  port: number;
  secret: string;
  dc_ip: string[];
  cfproxy: boolean;
  cfproxy_priority: boolean;
  cfproxy_user_domain: string;
  cfproxy_user_domain_enabled: boolean;
  h2: boolean;
  pool_size: number;
  buf_kb: number;
  no_secure: boolean;
  verbose: boolean;
  autostart: boolean;
  check_updates: boolean;
  language: string;
  [key: string]: unknown;
}

export interface TgProxyStats {
  active_sessions: number;
  total_sessions: number;
  ws_count: number;
  cf_count: number;
  upload: string;
  download: string;
  last_line: string | null;
}

export interface TgProxyUpdateInfo {
  current_version: string;
  latest_version: string;
  has_update: boolean;
  release_url: string;
  download_url: string | null;
  published_at: string | null;
}

export interface AppUpdateInfo {
  current_version: string;
  latest_version: string;
  has_update: boolean;
  release_url: string;
  download_url: string | null;
  published_at: string | null;
  notes: string | null;
}

export interface AppUpdateProgress {
  stage: 'checking' | 'downloading' | 'extracting' | 'installing' | 'error' | string;
  downloaded_bytes: number;
  total_bytes: number;
  percent: number;
  message: string;
}

export interface BenchmarkStateSnapshot {
  running: boolean;
  progress: BenchmarkProgress | null;
  items: StrategyBenchmarkItem[];
}
