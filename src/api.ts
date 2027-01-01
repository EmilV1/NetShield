import { invoke } from '@tauri-apps/api/core';
import type {
  AppData,
  AppSettings,
  AppUpdateInfo,
  BenchmarkStateSnapshot,
  ConnectivityTestResult,
  GeneratedConfigs,
  LogEntry,
  RoutingRule,
  RuntimeStatus,
  ServerNode,
  SplitTunnelConfig,
  StartupToastState,
  TgProxyConfig,
  TgProxyUpdateInfo,
  VpnMode,
  YoutubeWsMode,
  ZapretGameFilter,
  ZapretIpsetMode,
  ZapretUpdateInfo,
} from './types';

export const api = {
  getAppData: () => invoke<AppData>('get_app_data'),
  getRuntimeStatus: () => invoke<RuntimeStatus>('get_runtime_status'),
  cleanInternet: () => invoke<void>('clean_internet'),

  // VPN Subscriptions & Servers
  addSubscription: (url: string, name?: string) =>
    invoke<AppData>('add_subscription', { url, name: name || null }),
  refreshSubscription: (id: string) => invoke<AppData>('refresh_subscription', { id }),
  deleteSubscription: (id: string) => invoke<AppData>('delete_subscription', { id }),
  addServersFromText: (text: string) => invoke<AppData>('add_servers_from_text', { text }),
  deleteServer: (id: string) => invoke<AppData>('delete_server', { id }),
  selectServer: (id: string) => invoke<AppData>('select_server', { id }),
  pingServer: (id: string) => invoke<number | null>('ping_server', { id }),
  pingAllServers: () => invoke<ServerNode[]>('ping_all_servers'),
  setVpnMode: (mode: VpnMode) => invoke<AppData>('set_vpn_mode', { mode }),
  startVpn: () => invoke<void>('start_vpn'),
  stopVpn: () => invoke<void>('stop_vpn'),
  getGeneratedConfigs: (serverId?: string) =>
    invoke<GeneratedConfigs>('get_generated_configs', { serverId: serverId || null }),

  // Routing & Split tunnel
  saveRouting: (rules: RoutingRule[], bypassRu: boolean, bypassLan: boolean) =>
    invoke<AppData>('save_routing', { rules, bypassRu, bypassLan }),
  saveSplitTunnel: (config: SplitTunnelConfig) =>
    invoke<AppData>('save_split_tunnel', { config }),

  // Settings
  saveSettings: (settings: AppSettings) => invoke<AppData>('save_settings', { settings }),

  // Zapret
  listZapretStrategies: () => invoke<string[]>('list_zapret_strategies'),
  selectZapretStrategy: (strategy: string) =>
    invoke<AppData>('select_zapret_strategy', { strategy }),
  startZapret: (strategy?: string) =>
    invoke<void>('start_zapret', { strategy: strategy || null }),
  stopZapret: () => invoke<void>('stop_zapret'),
  getZapretGameFilter: () => invoke<ZapretGameFilter>('get_zapret_game_filter'),
  setZapretGameFilter: (filter: ZapretGameFilter) =>
    invoke<void>('set_zapret_game_filter', { filter }),
  getZapretIpsetMode: () => invoke<ZapretIpsetMode>('get_zapret_ipset_mode'),
  setZapretIpsetMode: (mode: ZapretIpsetMode) =>
    invoke<void>('set_zapret_ipset_mode', { mode }),
  readZapretUserList: (name: string) => invoke<string>('read_zapret_user_list', { name }),
  writeZapretUserList: (name: string, content: string) =>
    invoke<void>('write_zapret_user_list', { name, content }),
  installZapretService: (strategy: string) =>
    invoke<void>('install_zapret_service', { strategy }),
  removeZapretService: () => invoke<void>('remove_zapret_service'),
  testZapretConnectivity: () => invoke<ConnectivityTestResult[]>('test_zapret_connectivity'),
  openZapretPsTest: () => invoke<void>('open_zapret_ps_test'),
  getZapretYoutubeWs: () => invoke<YoutubeWsMode>('get_zapret_youtube_ws'),
  setZapretYoutubeWs: (mode: YoutubeWsMode) =>
    invoke<void>('set_zapret_youtube_ws', { mode }),
  checkZapretUpdate: () => invoke<ZapretUpdateInfo>('check_zapret_update'),
  updateZapretFromGithub: () => invoke<string>('update_zapret_from_github'),
  updateZapretFromFolder: (folderPath: string) =>
    invoke<string>('update_zapret_from_folder', { folderPath }),
  startZapretBenchmark: () => invoke<void>('start_zapret_benchmark'),
  cancelZapretBenchmark: () => invoke<void>('cancel_zapret_benchmark'),
  getZapretBenchmarkState: () => invoke<BenchmarkStateSnapshot>('get_zapret_benchmark_state'),
  getStartupToastState: () => invoke<StartupToastState>('get_startup_toast_state'),
  closeStartupToast: () => invoke<void>('close_startup_toast'),
  openMainWindowTab: (tab: string) => invoke<void>('open_main_window_tab', { tab }),
  triggerZapretStartupCheck: () => invoke<void>('trigger_zapret_startup_check'),
  startZapretFastAutopick: () => invoke<void>('start_zapret_fast_autopick'),

  // Self-update
  checkAppUpdate: () => invoke<AppUpdateInfo>('check_app_update'),
  installAppUpdate: () => invoke<void>('install_app_update'),
  setHotkeysPaused: (paused: boolean) => invoke<void>('set_hotkeys_paused', { paused }),

  // Telegram WS Proxy
  getTgConfig: () => invoke<TgProxyConfig>('get_tg_config'),
  saveTgConfig: (config: TgProxyConfig, restartIfRunning: boolean) =>
    invoke<TgProxyConfig>('save_tg_config', { config, restartIfRunning }),
  generateTgSecret: () => invoke<string>('generate_tg_secret'),
  startTgProxy: () => invoke<void>('start_tg_proxy'),
  stopTgProxy: () => invoke<void>('stop_tg_proxy'),
  openTgInTelegram: () => invoke<void>('open_tg_in_telegram'),
  checkTgUpdate: () => invoke<TgProxyUpdateInfo>('check_tg_update'),
  updateTgFromGithub: () => invoke<string>('update_tg_from_github'),

  // Logs
  getLogs: () => invoke<LogEntry[]>('get_logs'),
  clearLogs: () => invoke<void>('clear_logs'),
};
