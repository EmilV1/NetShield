use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VpnProtocol {
    Vless,
    Vmess,
    Trojan,
    Shadowsocks,
    XrayJson,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerNode {
    pub id: String,
    pub name: String,
    pub protocol: VpnProtocol,
    pub address: String,
    pub port: u16,
    pub raw_uri: String,
    pub subscription_id: Option<String>,
    pub ping_ms: Option<u32>,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub name: String,
    pub url: String,
    pub updated_at: Option<String>,
    pub upload: Option<u64>,
    pub download: Option<u64>,
    pub total: Option<u64>,
    pub expire: Option<i64>,
    #[serde(default = "default_true")]
    pub auto_update: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VpnMode {
    SystemProxy,
    Tun,
}

impl Default for VpnMode {
    fn default() -> Self {
        Self::SystemProxy
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RuleMatchType {
    Domain,
    Ip,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    Proxy,
    Direct,
    Block,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingRule {
    pub id: String,
    pub pattern: String,
    pub match_type: RuleMatchType,
    pub action: RuleAction,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SplitTunnelMode {
    Exclude,
    Include,
}

impl Default for SplitTunnelMode {
    fn default() -> Self {
        Self::Exclude
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SplitTunnelConfig {
    pub enabled: bool,
    pub mode: SplitTunnelMode,
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GameFilterMode {
    Disabled,
    All,
    Tcp,
    Udp,
}

impl Default for GameFilterMode {
    fn default() -> Self {
        Self::Disabled
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZapretGameFilter {
    pub mode: GameFilterMode,
    pub tcp_range: String,
    pub udp_range: String,
}

impl Default for ZapretGameFilter {
    fn default() -> Self {
        Self {
            mode: GameFilterMode::Disabled,
            tcp_range: "1024-65535".to_string(),
            udp_range: "1024-65535".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ZapretIpsetMode {
    None,
    Loaded,
    Any,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum YoutubeWsMode {
    Disabled,
    WsFake,
    WsDisorder,
    WsDisorder2,
}

impl Default for YoutubeWsMode {
    fn default() -> Self {
        Self::WsDisorder
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZapretUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub published_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_hk_vpn")]
    pub toggle_vpn: String,
    #[serde(default = "default_hk_zapret")]
    pub toggle_zapret: String,
    #[serde(default = "default_hk_tg")]
    pub toggle_tg: String,
    #[serde(default = "default_hk_clean")]
    pub clean_internet: String,
    #[serde(default)]
    pub toggle_window: String,
}

fn default_hk_vpn() -> String {
    "Ctrl+Alt+V".to_string()
}
fn default_hk_zapret() -> String {
    "Ctrl+Alt+Z".to_string()
}
fn default_hk_tg() -> String {
    "Ctrl+Alt+T".to_string()
}
fn default_hk_clean() -> String {
    "Ctrl+Alt+C".to_string()
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            toggle_vpn: default_hk_vpn(),
            toggle_zapret: default_hk_zapret(),
            toggle_tg: default_hk_tg(),
            clean_internet: default_hk_clean(),
            toggle_window: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ZapretStartupMode {
    Off,
    Notify,
    Auto,
}

impl Default for ZapretStartupMode {
    fn default() -> Self {
        Self::Off
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StartupToastState {
    pub stage: String, // "idle" | "prompt" | "benchmarking" | "done" | "error"
    pub title: String,
    pub message: String,
    pub failed_services: Vec<String>,
    pub current_strategy: Option<String>,
    pub selected_strategy: Option<String>,
    pub progress_current: usize,
    pub progress_total: usize,
    pub progress_strategy: String,
    pub latency_ms: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_ui_style")]
    pub ui_style: String,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_socks_port")]
    pub socks_port: u16,
    #[serde(default = "default_http_port")]
    pub http_port: u16,
    #[serde(default = "default_true")]
    pub bypass_ru: bool,
    #[serde(default = "default_true")]
    pub bypass_lan: bool,
    #[serde(default = "default_true")]
    pub smart_coexistence: bool,
    #[serde(default)]
    pub exclusive_mode: bool,
    #[serde(default = "default_true")]
    pub keep_tg_on_exit: bool,
    #[serde(default = "default_true")]
    pub intercept_happ_links: bool,
    #[serde(default = "default_true")]
    pub animations_enabled: bool,
    #[serde(default)]
    pub zapret_startup_mode: ZapretStartupMode,
    #[serde(default)]
    pub hotkeys: HotkeyConfig,
}

fn default_theme() -> String {
    "dark".to_string()
}
fn default_ui_style() -> String {
    "obsidian".to_string()
}
fn default_socks_port() -> u16 {
    10808
}
fn default_http_port() -> u16 {
    10809
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            ui_style: default_ui_style(),
            autostart: false,
            close_to_tray: true,
            socks_port: default_socks_port(),
            http_port: default_http_port(),
            bypass_ru: true,
            bypass_lan: true,
            smart_coexistence: true,
            exclusive_mode: false,
            keep_tg_on_exit: true,
            intercept_happ_links: true,
            animations_enabled: true,
            zapret_startup_mode: ZapretStartupMode::Off,
            hotkeys: HotkeyConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppData {
    pub subscriptions: Vec<Subscription>,
    pub servers: Vec<ServerNode>,
    pub selected_server_id: Option<String>,
    #[serde(default)]
    pub vpn_mode: VpnMode,
    #[serde(default)]
    pub routing_rules: Vec<RoutingRule>,
    #[serde(default)]
    pub split_tunnel: SplitTunnelConfig,
    pub selected_zapret_strategy: Option<String>,
    #[serde(default)]
    pub settings: AppSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeStatus {
    pub vpn_running: bool,
    pub vpn_mode: VpnMode,
    pub active_server_id: Option<String>,
    pub active_server_name: Option<String>,
    pub active_server_ip: Option<String>,
    pub zapret_running: bool,
    pub zapret_service_installed: bool,
    pub zapret_service_running: bool,
    pub zapret_service_strategy: Option<String>,
    pub active_zapret_strategy: Option<String>,
    pub zapret_version: String,
    pub tg_running: bool,
    pub tg_autostart: bool,
    pub tg_port: u16,
    pub tg_version: String,
    pub tg_link: String,
    pub tg_stats: TgProxyStats,
    pub socks_port: u16,
    pub http_port: u16,
    pub is_admin: bool,
    pub warnings: Vec<String>,
    pub excluded_vpn_ips: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub source: String, // "vpn" | "zapret" | "system"
    pub level: String,  // "info" | "warn" | "error"
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectivityTestResult {
    pub name: String,
    pub url: String,
    pub ok: bool,
    pub status_code: Option<u16>,
    pub latency_ms: u32,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyBenchmarkItem {
    pub strategy: String,
    pub discord_ok: bool,
    pub youtube_ok: bool,
    pub passed: u8,
    pub total: u8,
    pub avg_latency_ms: u32,
    pub results: Vec<ConnectivityTestResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkProgress {
    pub current: usize,
    pub total: usize,
    pub current_strategy: String,
    pub item: Option<StrategyBenchmarkItem>,
    pub done: bool,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TgProxyConfig {
    #[serde(default = "default_tg_host")]
    pub host: String,
    #[serde(default = "default_tg_port")]
    pub port: u16,
    #[serde(default)]
    pub secret: String,
    #[serde(default = "default_tg_dc_ip")]
    pub dc_ip: Vec<String>,
    #[serde(default = "default_true")]
    pub cfproxy: bool,
    #[serde(default = "default_true")]
    pub cfproxy_priority: bool,
    #[serde(default)]
    pub cfproxy_user_domain: String,
    #[serde(default)]
    pub cfproxy_user_domain_enabled: bool,
    #[serde(default = "default_true")]
    pub h2: bool,
    #[serde(default = "default_tg_pool_size")]
    pub pool_size: u32,
    #[serde(default = "default_tg_buf_kb")]
    pub buf_kb: u32,
    #[serde(default)]
    pub no_secure: bool,
    #[serde(default)]
    pub verbose: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default)]
    pub check_updates: bool,
    #[serde(default = "default_tg_lang")]
    pub language: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

fn default_tg_host() -> String {
    "127.0.0.1".to_string()
}
fn default_tg_port() -> u16 {
    1443
}
fn default_tg_dc_ip() -> Vec<String> {
    vec![
        "2:149.154.167.220".to_string(),
        "4:149.154.167.220".to_string(),
    ]
}
fn default_tg_pool_size() -> u32 {
    4
}
fn default_tg_buf_kb() -> u32 {
    256
}
fn default_tg_lang() -> String {
    "ru".to_string()
}

impl Default for TgProxyConfig {
    fn default() -> Self {
        Self {
            host: default_tg_host(),
            port: default_tg_port(),
            secret: String::new(),
            dc_ip: default_tg_dc_ip(),
            cfproxy: true,
            cfproxy_priority: true,
            cfproxy_user_domain: String::new(),
            cfproxy_user_domain_enabled: false,
            h2: true,
            pool_size: default_tg_pool_size(),
            buf_kb: default_tg_buf_kb(),
            no_secure: false,
            verbose: false,
            autostart: false,
            check_updates: false,
            language: default_tg_lang(),
            extra: serde_json::Map::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TgProxyStats {
    pub active_sessions: u32,
    pub total_sessions: u32,
    pub ws_count: u32,
    pub cf_count: u32,
    pub upload: String,
    pub download: String,
    pub last_line: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TgProxyUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub published_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub published_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateProgress {
    pub stage: String, // "checking" | "downloading" | "extracting" | "installing" | "error"
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkStateSnapshot {
    pub running: bool,
    pub progress: Option<BenchmarkProgress>,
    pub items: Vec<StrategyBenchmarkItem>,
}
