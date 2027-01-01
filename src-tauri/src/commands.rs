use crate::hotkeys;
use crate::models::{
    AppData, AppSettings, AppUpdateInfo, BenchmarkProgress, BenchmarkStateSnapshot,
    ConnectivityTestResult, LogEntry, RoutingRule, RuntimeStatus, ServerNode, SplitTunnelConfig,
    StartupToastState, StrategyBenchmarkItem, Subscription, TgProxyConfig, TgProxyUpdateInfo,
    VpnMode, YoutubeWsMode, ZapretGameFilter, ZapretIpsetMode, ZapretStartupMode,
    ZapretUpdateInfo,
};
use crate::parser;
use crate::storage::{self, runtime_dir, tg_resources_dir, vpn_resources_dir, zapret_resources_dir};
use crate::tgproxy;
use crate::updater;
use crate::vpn;
use crate::zapret;
use chrono::Local;
use std::collections::VecDeque;
use std::fs;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use uuid::Uuid;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub struct AppState {
    pub data: Mutex<AppData>,
    pub xray_child: Mutex<Option<Child>>,
    pub singbox_child: Mutex<Option<Child>>,
    pub winws_child: Mutex<Option<Child>>,
    pub tg_child: Mutex<Option<Child>>,
    pub active_server_id: Mutex<Option<String>>,
    pub active_server_ip: Mutex<Option<String>>,
    pub excluded_vpn_ips: Mutex<Vec<String>>,
    pub active_zapret_strategy: Mutex<Option<String>>,
    pub warnings: Mutex<Vec<String>>,
    pub logs: Mutex<VecDeque<LogEntry>>,
    pub benchmark_cancel: Arc<AtomicBool>,
    pub benchmark_running: Arc<AtomicBool>,
    pub benchmark_skip_restore: Arc<AtomicBool>,
    pub benchmark_items: Mutex<Vec<StrategyBenchmarkItem>>,
    pub benchmark_progress: Mutex<Option<BenchmarkProgress>>,
    pub startup_toast: Mutex<StartupToastState>,
}

impl AppState {
    pub fn new() -> Self {
        let mut data = storage::load_app_data();
        if data.selected_zapret_strategy.is_none() {
            let list = zapret::list_strategies();
            if list.iter().any(|s| s == "general.bat") {
                data.selected_zapret_strategy = Some("general.bat".to_string());
            } else {
                data.selected_zapret_strategy = list.into_iter().next();
            }
        }
        // Repair stale selected_server_id (e.g. after subscription refresh)
        let sel_valid = data
            .selected_server_id
            .as_deref()
            .map(|id| data.servers.iter().any(|s| s.id == id))
            .unwrap_or(false);
        if !sel_valid && !data.servers.is_empty() {
            data.selected_server_id = Some(data.servers[0].id.clone());
            let _ = storage::save_app_data(&data);
        }
        Self {
            data: Mutex::new(data),
            xray_child: Mutex::new(None),
            singbox_child: Mutex::new(None),
            winws_child: Mutex::new(None),
            tg_child: Mutex::new(None),
            active_server_id: Mutex::new(None),
            active_server_ip: Mutex::new(None),
            excluded_vpn_ips: Mutex::new(Vec::new()),
            active_zapret_strategy: Mutex::new(None),
            warnings: Mutex::new(Vec::new()),
            logs: Mutex::new(VecDeque::with_capacity(500)),
            benchmark_cancel: Arc::new(AtomicBool::new(false)),
            benchmark_running: Arc::new(AtomicBool::new(false)),
            benchmark_skip_restore: Arc::new(AtomicBool::new(false)),
            benchmark_items: Mutex::new(Vec::new()),
            benchmark_progress: Mutex::new(None),
            startup_toast: Mutex::new(StartupToastState::default()),
        }
    }
}

pub async fn push_log(
    app: &AppHandle,
    state: &AppState,
    source: &str,
    level: &str,
    message: impl Into<String>,
) {
    let entry = LogEntry {
        timestamp: Local::now().format("%H:%M:%S").to_string(),
        source: source.to_string(),
        level: level.to_string(),
        message: message.into(),
    };
    {
        let mut logs = state.logs.lock().await;
        if logs.len() >= 500 {
            logs.pop_front();
        }
        logs.push_back(entry.clone());
    }
    let _ = app.emit("app-log", &entry);
}

#[cfg(target_os = "windows")]
pub fn is_process_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            size,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(target_os = "windows"))]
pub fn is_process_elevated() -> bool {
    false
}

fn spawn_log_reader<R: tokio::io::AsyncRead + Unpin + Send + 'static>(
    app: AppHandle,
    state: Arc<AppState>,
    reader: R,
    source: &'static str,
    level: &'static str,
) {
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                push_log(&app, &state, source, level, trimmed.to_string()).await;
            }
        }
    });
}

fn check_child_running(child: &mut Option<Child>) -> bool {
    if let Some(c) = child.as_mut() {
        match c.try_wait() {
            Ok(Some(_)) => {
                *child = None;
                false
            }
            Ok(None) => true,
            Err(_) => {
                *child = None;
                false
            }
        }
    } else {
        false
    }
}

pub async fn start_vpn_internal(app: &AppHandle, state: &Arc<AppState>) -> Result<(), String> {
    let data = state.data.lock().await.clone();
    let server_id = data
        .selected_server_id
        .clone()
        .ok_or_else(|| "Не выбран сервер VPN".to_string())?;
    let node = data
        .servers
        .iter()
        .find(|s| s.id == server_id)
        .cloned()
        .ok_or_else(|| "Выбранный сервер не найден".to_string())?;

    // Stop any previous VPN instance cleanly
    stop_vpn_internal(app, state).await;

    // Exclusive mode: stop Zapret before starting VPN
    if data.settings.exclusive_mode {
        let (_, svc_running, _) = zapret::query_zapret_service();
        let local_running = check_child_running(&mut *state.winws_child.lock().await);
        if svc_running || local_running {
            stop_zapret_internal(app, state).await;
            push_log(
                app,
                state,
                "system",
                "info",
                "Только один обход: Zapret автоматически отключён перед запуском VPN",
            )
            .await;
        }
    }

    let vpn_dir = vpn_resources_dir();
    let xray_exe = vpn_dir.join("xray.exe");
    if !xray_exe.exists() {
        return Err(format!("Не найден xray.exe по пути {}", xray_exe.display()));
    }

    let rt_dir = runtime_dir();
    let xray_cfg_path = rt_dir.join("xray.json");
    let xray_cfg = vpn::build_xray_config(&node, &data.settings, &data.routing_rules);
    fs::write(
        &xray_cfg_path,
        serde_json::to_string_pretty(&xray_cfg).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Ошибка записи xray.json: {e}"))?;

    // Resolve server IP(s) for TUN bypass & smart Zapret coexistence
    let hosts = vpn::extract_xray_outbound_hosts(&node);
    let mut resolved_ips: Vec<String> = Vec::new();
    for h in hosts.iter().take(12) {
        for ip in vpn::resolve_host_ips(h).await {
            if !resolved_ips.contains(&ip) {
                resolved_ips.push(ip);
            }
        }
    }
    let primary_ip = resolved_ips.first().cloned();

    // Start Xray
    let mut cmd = Command::new(&xray_exe);
    cmd.args(["run", "-c", &xray_cfg_path.to_string_lossy()])
        .env("XRAY_LOCATION_ASSET", &vpn_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить xray.exe: {e}"))?;

    if let Some(stdout) = child.stdout.take() {
        spawn_log_reader(app.clone(), state.clone(), stdout, "vpn", "info");
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_log_reader(app.clone(), state.clone(), stderr, "vpn", "warn");
    }
    *state.xray_child.lock().await = Some(child);
    *state.active_server_id.lock().await = Some(node.id.clone());
    *state.active_server_ip.lock().await = primary_ip.clone();

    push_log(
        app,
        state,
        "vpn",
        "info",
        format!(
            "Xray запущен: {} ({}:{})",
            node.name, node.address, node.port
        ),
    )
    .await;

    // Wait briefly to detect immediate startup crash
    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
    if !check_child_running(&mut *state.xray_child.lock().await) {
        stop_vpn_internal(app, state).await;
        return Err("Xray завершился сразу после запуска. Проверьте вкладку «Логи».".to_string());
    }

    // Apply mode: System Proxy or TUN
    let mut new_warnings = Vec::new();
    match data.vpn_mode {
        VpnMode::SystemProxy => {
            vpn::set_system_proxy(true, data.settings.http_port)?;
            push_log(
                app,
                state,
                "vpn",
                "info",
                format!(
                    "Системный прокси включён: 127.0.0.1:{} (SOCKS5: {})",
                    data.settings.http_port, data.settings.socks_port
                ),
            )
            .await;
        }
        VpnMode::Tun => {
            let singbox_exe = vpn_dir.join("sing-box.exe");
            if !singbox_exe.exists() {
                stop_vpn_internal(app, state).await;
                return Err(format!(
                    "Не найден sing-box.exe по пути {}",
                    singbox_exe.display()
                ));
            }
            // Ensure system proxy is off in TUN mode
            let _ = vpn::set_system_proxy(false, data.settings.http_port);

            let sb_cfg_path = rt_dir.join("sing-box.json");
            let sb_cfg = vpn::build_singbox_tun_config(
                data.settings.socks_port,
                primary_ip.as_deref(),
                &data.split_tunnel,
            );
            fs::write(
                &sb_cfg_path,
                serde_json::to_string_pretty(&sb_cfg).map_err(|e| e.to_string())?,
            )
            .map_err(|e| format!("Ошибка записи sing-box.json: {e}"))?;

            let mut sb_cmd = Command::new(&singbox_exe);
            sb_cmd
                .args(["run", "-c", &sb_cfg_path.to_string_lossy()])
                .current_dir(&vpn_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(target_os = "windows")]
            sb_cmd.creation_flags(CREATE_NO_WINDOW);

            let mut sb_child = sb_cmd
                .spawn()
                .map_err(|e| format!("Не удалось запустить sing-box.exe (TUN): {e}"))?;

            if let Some(stdout) = sb_child.stdout.take() {
                spawn_log_reader(app.clone(), state.clone(), stdout, "vpn", "info");
            }
            if let Some(stderr) = sb_child.stderr.take() {
                spawn_log_reader(app.clone(), state.clone(), stderr, "vpn", "warn");
            }
            *state.singbox_child.lock().await = Some(sb_child);

            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            if !check_child_running(&mut *state.singbox_child.lock().await) {
                stop_vpn_internal(app, state).await;
                return Err(
                    "sing-box (TUN) завершился сразу после запуска. Проверьте права администратора и логи."
                        .to_string(),
                );
            }
            push_log(app, state, "vpn", "info", "TUN-режим (sing-box) запущен").await;
        }
    }

    // Smart coexistence: exclude VPN server IP from Zapret
    if data.settings.smart_coexistence && !resolved_ips.is_empty() {
        if let Err(e) = zapret::update_auto_excluded_vpn_ips(&resolved_ips) {
            push_log(app, state, "system", "warn", e).await;
        } else {
            *state.excluded_vpn_ips.lock().await = resolved_ips.clone();
            let zapret_is_running = check_child_running(&mut *state.winws_child.lock().await);
            if zapret_is_running {
                push_log(
                    app,
                    state,
                    "system",
                    "info",
                    format!(
                        "Умная защита: IP VPN ({}) добавлен в исключения Zapret, перезапуск winws.exe...",
                        resolved_ips.join(", ")
                    ),
                )
                .await;
                let _ = restart_zapret_internal(app, state).await;
            }
        }
    } else if data.vpn_mode == VpnMode::Tun
        && check_child_running(&mut *state.winws_child.lock().await)
    {
        new_warnings.push(
            "VPN в TUN-режиме и Zapret запущены одновременно без авто-исключения IP.".to_string(),
        );
    }

    *state.warnings.lock().await = new_warnings;
    let _ = app.emit("status-changed", ());

    // Measure true end-to-end delay through the newly connected VPN
    let app_ping = app.clone();
    let state_ping = state.clone();
    let active_id = server_id.clone();
    let http_port = data.settings.http_port;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(450)).await;
        let still_active = state_ping.active_server_id.lock().await.as_deref() == Some(&active_id);
        if !still_active {
            return;
        }
        let ping = vpn::http_proxy_ping(http_port, 4500).await;
        let still_active = state_ping.active_server_id.lock().await.as_deref() == Some(&active_id);
        if !still_active {
            return;
        }
        {
            let mut d = state_ping.data.lock().await;
            if let Some(n) = d.servers.iter_mut().find(|s| s.id == active_id) {
                n.ping_ms = ping;
            }
            let _ = storage::save_app_data(&d);
        }
        let _ = app_ping.emit(
            "server-ping-update",
            serde_json::json!({ "id": active_id, "ping_ms": ping }),
        );
    });

    Ok(())
}

pub async fn stop_vpn_internal(app: &AppHandle, state: &Arc<AppState>) {
    let http_port = state.data.lock().await.settings.http_port;
    let _ = vpn::set_system_proxy(false, http_port);

    if let Some(mut sb) = state.singbox_child.lock().await.take() {
        let _ = sb.kill().await;
        push_log(app, state, "vpn", "info", "TUN-режим (sing-box) остановлен").await;
    }
    if let Some(mut xr) = state.xray_child.lock().await.take() {
        let _ = xr.kill().await;
        push_log(app, state, "vpn", "info", "Xray остановлен").await;
    }

    let had_excluded = !state.excluded_vpn_ips.lock().await.is_empty();
    if had_excluded {
        let _ = zapret::update_auto_excluded_vpn_ips(&[]);
        state.excluded_vpn_ips.lock().await.clear();
    }

    *state.active_server_id.lock().await = None;
    *state.active_server_ip.lock().await = None;
    state.warnings.lock().await.clear();
    let _ = app.emit("status-changed", ());
}

pub async fn start_zapret_internal(
    app: &AppHandle,
    state: &Arc<AppState>,
    strategy_override: Option<String>,
) -> Result<(), String> {
    // If auto-benchmark is currently running, cancel it and don't let it restore the old service
    if state.benchmark_running.load(Ordering::SeqCst) {
        state.benchmark_skip_restore.store(true, Ordering::SeqCst);
        state.benchmark_cancel.store(true, Ordering::SeqCst);
        for _ in 0..30 {
            if !state.benchmark_running.load(Ordering::SeqCst) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    }

    let strategy = match strategy_override {
        Some(s) => {
            let mut data = state.data.lock().await;
            data.selected_zapret_strategy = Some(s.clone());
            let _ = storage::save_app_data(&data);
            s
        }
        None => state
            .data
            .lock()
            .await
            .selected_zapret_strategy
            .clone()
            .ok_or_else(|| "Не выбрана стратегия (.bat)".to_string())?,
    };

    let exclusive_mode = state.data.lock().await.settings.exclusive_mode;
    if exclusive_mode && check_child_running(&mut *state.xray_child.lock().await) {
        stop_vpn_internal(app, state).await;
        push_log(
            app,
            state,
            "system",
            "info",
            "Только один обход: VPN автоматически отключён перед запуском Zapret",
        )
        .await;
    }

    if let Some(mut w) = state.winws_child.lock().await.take() {
        let _ = w.kill().await;
    }

    zapret::ensure_user_lists(&zapret_resources_dir());
    zapret::install_zapret_service(&strategy)?;
    *state.active_zapret_strategy.lock().await = Some(strategy.clone());

    let ver = zapret::get_zapret_version();
    push_log(
        app,
        state,
        "zapret",
        "info",
        format!("Zapret v{ver} запущен в фоне (служба автозапуска Windows): {strategy}"),
    )
    .await;
    let _ = app.emit("status-changed", ());
    Ok(())
}

pub async fn restart_zapret_internal(app: &AppHandle, state: &Arc<AppState>) -> Result<(), String> {
    let (_, svc_running, svc_strategy) = zapret::query_zapret_service();
    let strategy = state
        .active_zapret_strategy
        .lock()
        .await
        .clone()
        .or_else(|| svc_strategy.map(|s| if s.ends_with(".bat") { s } else { format!("{s}.bat") }));
    if svc_running || state.winws_child.lock().await.is_some() {
        start_zapret_internal(app, state, strategy).await
    } else {
        Ok(())
    }
}

pub async fn stop_zapret_internal(app: &AppHandle, state: &Arc<AppState>) {
    if let Some(mut w) = state.winws_child.lock().await.take() {
        let _ = w.kill().await;
    }
    let _ = zapret::remove_zapret_service();
    *state.active_zapret_strategy.lock().await = None;
    push_log(
        app,
        state,
        "zapret",
        "info",
        "Zapret и служба Windows полностью остановлены",
    )
    .await;
    let _ = app.emit("status-changed", ());
}

pub async fn start_tg_internal(app: &AppHandle, state: &Arc<AppState>) -> Result<(), String> {
    let exe = tg_resources_dir().join("TgWsProxy.exe");
    if !exe.exists() {
        return Err(format!("Не найден TgWsProxy.exe по пути {}", exe.display()));
    }

    let mut cfg = tgproxy::load_config();
    cfg.check_updates = false;
    cfg.autostart = false;
    tgproxy::save_config(&cfg)?;
    tgproxy::ensure_first_run_marker();

    // Stop previous instance if running (without removing autostart yet)
    if let Some(mut c) = state.tg_child.lock().await.take() {
        let _ = c.kill().await;
    }
    if tgproxy::is_tg_process_running() {
        tgproxy::kill_tg_process();
    }
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;

    let mut cmd = Command::new(&exe);
    cmd.current_dir(tg_resources_dir())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить TgWsProxy.exe: {e}"))?;
    *state.tg_child.lock().await = Some(child);

    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    if !tgproxy::is_tg_process_running() {
        return Err("TgWsProxy.exe не остался запущенным. Проверьте порт и логи.".to_string());
    }

    // Enable persistent autostart with Windows (just like Zapret service)
    if let Err(e) = tgproxy::set_tg_autostart(true) {
        push_log(app, state, "tg", "warn", e).await;
    }

    let ver = tgproxy::get_tg_version();
    push_log(
        app,
        state,
        "tg",
        "info",
        format!(
            "Telegram WS-прокси v{ver} запущен в фоне (автозапуск с Windows): {}:{}",
            cfg.host, cfg.port
        ),
    )
    .await;
    let _ = app.emit("status-changed", ());
    Ok(())
}

pub async fn stop_tg_internal(app: &AppHandle, state: &Arc<AppState>) {
    let _ = tgproxy::set_tg_autostart(false);
    if let Some(mut c) = state.tg_child.lock().await.take() {
        let _ = c.kill().await;
    }
    if tgproxy::is_tg_process_running() {
        tgproxy::kill_tg_process();
    }
    push_log(
        app,
        state,
        "tg",
        "info",
        "Telegram WS-прокси остановлен и убран из автозапуска",
    )
    .await;
    let _ = app.emit("status-changed", ());
}

pub async fn clean_internet_internal(app: &AppHandle, state: &Arc<AppState>) {
    stop_vpn_internal(app, state).await;
    stop_zapret_internal(app, state).await;
    stop_tg_internal(app, state).await;
    push_log(
        app,
        state,
        "system",
        "info",
        "Режим «Чистый интернет»: VPN, системный прокси, Zapret и Telegram-прокси полностью отключены",
    )
    .await;
    let _ = app.emit("status-changed", ());
}

/// Called when exiting NetShield: stop VPN & restore system proxy,
/// keep both Zapret service and Telegram WS proxy running in background.
pub async fn shutdown_all(app: &AppHandle, state: &Arc<AppState>) {
    stop_vpn_internal(app, state).await;
    if let Some(mut w) = state.winws_child.lock().await.take() {
        let _ = w.kill().await;
    }
}

// ==================== TAURI COMMANDS ====================

#[tauri::command]
pub async fn get_app_data(state: State<'_, Arc<AppState>>) -> Result<AppData, String> {
    Ok(state.data.lock().await.clone())
}

#[tauri::command]
pub async fn get_runtime_status(state: State<'_, Arc<AppState>>) -> Result<RuntimeStatus, String> {
    let vpn_running = check_child_running(&mut *state.xray_child.lock().await);
    let local_zapret_running = check_child_running(&mut *state.winws_child.lock().await);
    let (svc_installed, svc_running, svc_strategy) = zapret::query_zapret_service();
    let zapret_running = svc_running || local_zapret_running;
    let data = state.data.lock().await.clone();
    let active_server_id = state.active_server_id.lock().await.clone();
    let active_server_name = active_server_id
        .as_ref()
        .and_then(|id| data.servers.iter().find(|s| &s.id == id))
        .map(|s| s.name.clone());
    let active_server_ip = state.active_server_ip.lock().await.clone();
    let active_zapret_strategy = state
        .active_zapret_strategy
        .lock()
        .await
        .clone()
        .or_else(|| {
            svc_strategy.as_ref().map(|s| {
                if s.ends_with(".bat") {
                    s.clone()
                } else {
                    format!("{s}.bat")
                }
            })
        });
    let excluded_vpn_ips = state.excluded_vpn_ips.lock().await.clone();
    let warnings = state.warnings.lock().await.clone();
    let tg_cfg = tgproxy::load_config();
    let tg_running = check_child_running(&mut *state.tg_child.lock().await)
        || tgproxy::is_tg_process_running();

    Ok(RuntimeStatus {
        vpn_running,
        vpn_mode: data.vpn_mode,
        active_server_id,
        active_server_name,
        active_server_ip,
        zapret_running,
        zapret_service_installed: svc_installed,
        zapret_service_running: svc_running,
        zapret_service_strategy: svc_strategy,
        active_zapret_strategy,
        zapret_version: zapret::get_zapret_version(),
        tg_running,
        tg_autostart: tgproxy::is_tg_autostart_enabled(),
        tg_port: tg_cfg.port,
        tg_version: tgproxy::get_tg_version(),
        tg_link: tgproxy::build_tg_link(&tg_cfg),
        tg_stats: tgproxy::read_latest_stats(),
        socks_port: data.settings.socks_port,
        http_port: data.settings.http_port,
        is_admin: is_process_elevated(),
        warnings,
        excluded_vpn_ips,
    })
}

#[tauri::command]
pub async fn clean_internet(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    clean_internet_internal(&app, &state).await;
    Ok(())
}

#[tauri::command]
pub async fn add_subscription(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    url: String,
    name: Option<String>,
) -> Result<AppData, String> {
    let trimmed = parser::normalize_subscription_url(&url);
    if trimmed.is_empty() {
        return Err("Введите URL подписки".to_string());
    }
    let sub_id = Uuid::new_v4().to_string();
    let fetched = parser::fetch_subscription(&trimmed, &sub_id).await?;
    let count = fetched.servers.len();
    let sub_name = name
        .filter(|s| !s.trim().is_empty())
        .or(fetched.title)
        .unwrap_or_else(|| "Подписка".to_string());

    let sub = Subscription {
        id: sub_id,
        name: sub_name.clone(),
        url: trimmed,
        updated_at: Some(Local::now().format("%d.%m.%Y %H:%M").to_string()),
        upload: fetched.userinfo.upload,
        download: fetched.userinfo.download,
        total: fetched.userinfo.total,
        expire: fetched.userinfo.expire,
        auto_update: true,
    };

    let snapshot = {
        let mut data = state.data.lock().await;
        data.subscriptions.push(sub);
        let first_id = fetched.servers.first().map(|s| s.id.clone());
        data.servers.extend(fetched.servers);
        if data.selected_server_id.is_none() {
            data.selected_server_id = first_id;
        }
        storage::save_app_data(&data)?;
        data.clone()
    };

    push_log(
        &app,
        &state,
        "vpn",
        "info",
        format!("Подписка «{sub_name}» добавлена ({count} серв.)"),
    )
    .await;
    Ok(snapshot)
}

#[tauri::command]
pub async fn refresh_subscription(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<AppData, String> {
    let url = {
        let data = state.data.lock().await;
        data.subscriptions
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.url.clone())
            .ok_or_else(|| "Подписка не найдена".to_string())?
    };

    let fetched = parser::fetch_subscription(&url, &id).await?;
    let count = fetched.servers.len();

    let snapshot = {
        let mut data = state.data.lock().await;
        if let Some(sub) = data.subscriptions.iter_mut().find(|s| s.id == id) {
            if let Some(title) = fetched.title {
                sub.name = title;
            }
            sub.updated_at = Some(Local::now().format("%d.%m.%Y %H:%M").to_string());
            sub.upload = fetched.userinfo.upload;
            sub.download = fetched.userinfo.download;
            sub.total = fetched.userinfo.total;
            sub.expire = fetched.userinfo.expire;
        }
        let prev_selected_name = data
            .selected_server_id
            .as_deref()
            .and_then(|sel| data.servers.iter().find(|s| s.id == sel))
            .map(|s| s.name.clone());
        data.servers.retain(|s| s.subscription_id.as_deref() != Some(id.as_str()));
        data.servers.extend(fetched.servers);
        let sel_still_exists = data
            .selected_server_id
            .as_deref()
            .map(|sel| data.servers.iter().any(|s| s.id == sel))
            .unwrap_or(false);
        if !sel_still_exists {
            data.selected_server_id = prev_selected_name
                .and_then(|n| data.servers.iter().find(|s| s.name == n).map(|s| s.id.clone()))
                .or_else(|| data.servers.first().map(|s| s.id.clone()));
        }
        storage::save_app_data(&data)?;
        data.clone()
    };

    push_log(
        &app,
        &state,
        "vpn",
        "info",
        format!("Подписка обновлена ({count} серв.)"),
    )
    .await;
    Ok(snapshot)
}

#[tauri::command]
pub async fn delete_subscription(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<AppData, String> {
    let mut data = state.data.lock().await;
    data.subscriptions.retain(|s| s.id != id);
    data.servers
        .retain(|s| s.subscription_id.as_deref() != Some(id.as_str()));
    if let Some(sel) = &data.selected_server_id {
        if !data.servers.iter().any(|s| &s.id == sel) {
            data.selected_server_id = data.servers.first().map(|s| s.id.clone());
        }
    }
    storage::save_app_data(&data)?;
    Ok(data.clone())
}

#[tauri::command]
pub async fn add_servers_from_text(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    text: String,
) -> Result<AppData, String> {
    let parsed = parser::parse_multiple_uris(&text, None);
    if parsed.is_empty() {
        return Err("Не найдено ни одной валидной ссылки (vless://, vmess://, trojan://, ss://)".to_string());
    }
    let count = parsed.len();
    let snapshot = {
        let mut data = state.data.lock().await;
        let first_id = parsed.first().map(|s| s.id.clone());
        data.servers.extend(parsed);
        if data.selected_server_id.is_none() {
            data.selected_server_id = first_id;
        }
        storage::save_app_data(&data)?;
        data.clone()
    };
    push_log(&app, &state, "vpn", "info", format!("Добавлено серверов: {count}")).await;
    Ok(snapshot)
}

#[tauri::command]
pub async fn delete_server(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<AppData, String> {
    let mut data = state.data.lock().await;
    data.servers.retain(|s| s.id != id);
    if data.selected_server_id.as_deref() == Some(id.as_str()) {
        data.selected_server_id = data.servers.first().map(|s| s.id.clone());
    }
    storage::save_app_data(&data)?;
    Ok(data.clone())
}

#[tauri::command]
pub async fn select_server(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<AppData, String> {
    let mut data = state.data.lock().await;
    if !data.servers.iter().any(|s| s.id == id) {
        return Err("Сервер не найден".to_string());
    }
    data.selected_server_id = Some(id);
    storage::save_app_data(&data)?;
    Ok(data.clone())
}

#[tauri::command]
pub async fn ping_server(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<Option<u32>, String> {
    let (node, http_port, is_active) = {
        let data = state.data.lock().await;
        let node = data
            .servers
            .iter()
            .find(|s| s.id == id)
            .cloned()
            .ok_or_else(|| "Сервер не найден".to_string())?;
        let vpn_running = check_child_running(&mut *state.xray_child.lock().await);
        let active_id = state.active_server_id.lock().await.clone();
        let is_active = vpn_running && active_id.as_deref() == Some(id.as_str());
        (node, data.settings.http_port, is_active)
    };
    let ping = if is_active {
        vpn::http_proxy_ping(http_port, 4500).await
    } else {
        vpn::real_server_ping(&node, 4500).await
    };
    {
        let mut data = state.data.lock().await;
        if let Some(n) = data.servers.iter_mut().find(|s| s.id == id) {
            n.ping_ms = ping;
        }
        let _ = storage::save_app_data(&data);
    }
    let _ = app.emit(
        "server-ping-update",
        serde_json::json!({ "id": id, "ping_ms": ping }),
    );
    Ok(ping)
}

#[tauri::command]
pub async fn ping_all_servers(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<ServerNode>, String> {
    let (servers, http_port, vpn_running, active_id) = {
        let data = state.data.lock().await;
        let running = check_child_running(&mut *state.xray_child.lock().await);
        let active = state.active_server_id.lock().await.clone();
        (data.servers.clone(), data.settings.http_port, running, active)
    };

    let sem = Arc::new(tokio::sync::Semaphore::new(6));
    let mut handles = Vec::new();
    for node in servers {
        let sem = sem.clone();
        let app = app.clone();
        let is_active = vpn_running && active_id.as_deref() == Some(node.id.as_str());
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok();
            let id = node.id.clone();
            let ms = if is_active {
                vpn::http_proxy_ping(http_port, 4500).await
            } else {
                vpn::real_server_ping(&node, 4500).await
            };
            let _ = app.emit(
                "server-ping-update",
                serde_json::json!({ "id": id, "ping_ms": ms }),
            );
            (id, ms)
        }));
    }

    let mut results = Vec::new();
    for h in handles {
        if let Ok(r) = h.await {
            results.push(r);
        }
    }

    let mut data = state.data.lock().await;
    for (id, ms) in results {
        if let Some(node) = data.servers.iter_mut().find(|s| s.id == id) {
            node.ping_ms = ms;
        }
    }
    let _ = storage::save_app_data(&data);
    Ok(data.servers.clone())
}

#[tauri::command]
pub async fn set_vpn_mode(
    state: State<'_, Arc<AppState>>,
    mode: VpnMode,
) -> Result<AppData, String> {
    let mut data = state.data.lock().await;
    data.vpn_mode = mode;
    storage::save_app_data(&data)?;
    Ok(data.clone())
}

#[tauri::command]
pub async fn start_vpn(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    start_vpn_internal(&app, &state).await
}

#[tauri::command]
pub async fn stop_vpn(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    stop_vpn_internal(&app, &state).await;
    Ok(())
}

#[tauri::command]
pub async fn get_generated_configs(
    state: State<'_, Arc<AppState>>,
    server_id: Option<String>,
) -> Result<serde_json::Value, String> {
    let data = state.data.lock().await.clone();
    let target_id = server_id
        .or(data.selected_server_id.clone())
        .ok_or_else(|| "Не выбран сервер для генерации конфига".to_string())?;
    let node = data
        .servers
        .iter()
        .find(|s| s.id == target_id)
        .ok_or_else(|| "Сервер не найден".to_string())?;
    let xray = vpn::build_xray_config(node, &data.settings, &data.routing_rules);
    let ip = vpn::resolve_host_ips(&node.address).await.into_iter().next();
    let singbox =
        vpn::build_singbox_tun_config(data.settings.socks_port, ip.as_deref(), &data.split_tunnel);
    Ok(serde_json::json!({
        "xray": xray,
        "singbox": singbox,
    }))
}

#[tauri::command]
pub async fn save_routing(
    state: State<'_, Arc<AppState>>,
    rules: Vec<RoutingRule>,
    bypass_ru: bool,
    bypass_lan: bool,
) -> Result<AppData, String> {
    let mut data = state.data.lock().await;
    data.routing_rules = rules;
    data.settings.bypass_ru = bypass_ru;
    data.settings.bypass_lan = bypass_lan;
    storage::save_app_data(&data)?;
    Ok(data.clone())
}

#[tauri::command]
pub async fn save_split_tunnel(
    state: State<'_, Arc<AppState>>,
    config: SplitTunnelConfig,
) -> Result<AppData, String> {
    let mut data = state.data.lock().await;
    data.split_tunnel = config;
    storage::save_app_data(&data)?;
    Ok(data.clone())
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    settings: AppSettings,
) -> Result<AppData, String> {
    #[cfg(target_os = "windows")]
    apply_autostart(settings.autostart, &settings.zapret_startup_mode)?;

    #[cfg(target_os = "windows")]
    if let Err(e) = updater::set_happ_protocol_handler(settings.intercept_happ_links) {
        push_log(&app, &state, "system", "warn", e).await;
    }

    let hotkey_res = hotkeys::apply_hotkeys(&app, &state, &settings.hotkeys);
    let exclusive = settings.exclusive_mode;
    let snapshot = {
        let mut data = state.data.lock().await;
        data.settings = settings;
        storage::save_app_data(&data)?;
        data.clone()
    };

    if let Err(e) = hotkey_res {
        push_log(&app, &state, "system", "warn", format!("Горячие клавиши: {e}")).await;
    }

    if exclusive {
        let vpn_running = check_child_running(&mut *state.xray_child.lock().await);
        let (_, svc_running, _) = zapret::query_zapret_service();
        let local_zapret = check_child_running(&mut *state.winws_child.lock().await);
        if vpn_running && (svc_running || local_zapret) {
            stop_zapret_internal(&app, &state).await;
            push_log(
                &app,
                &state,
                "system",
                "info",
                "Только один обход включён: Zapret остановлен, чтобы оставить активным VPN",
            )
            .await;
            let _ = app.emit("status-changed", ());
        }
    }

    Ok(snapshot)
}

#[cfg(target_os = "windows")]
pub fn apply_autostart(enabled: bool, startup_mode: &ZapretStartupMode) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    // Clean up legacy HKCU Run entry so we don't launch twice
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        winreg::enums::KEY_SET_VALUE,
    ) {
        let _ = key.delete_value("NetShield");
    }

    let should_run = enabled || *startup_mode != ZapretStartupMode::Off;
    if should_run {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let dir = exe
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".to_string());
        let exe_esc = exe.to_string_lossy().replace('\'', "''");
        let dir_esc = dir.replace('\'', "''");
        let ps_cmd = format!(
            "$action = New-ScheduledTaskAction -Execute '{exe_esc}' -Argument '--autostart' -WorkingDirectory '{dir_esc}'; \
             $trigger = New-ScheduledTaskTrigger -AtLogOn; \
             $principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest; \
             $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew; \
             Register-ScheduledTask -TaskName 'NetShieldAutostart' -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null"
        );
        let ps_out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        let ok = ps_out.map(|o| o.status.success()).unwrap_or(false);
        if !ok {
            let tr = format!("\"{}\" --autostart", exe.to_string_lossy());
            let out = std::process::Command::new("schtasks.exe")
                .args([
                    "/Create",
                    "/F",
                    "/TN",
                    "NetShieldAutostart",
                    "/SC",
                    "ONLOGON",
                    "/RL",
                    "HIGHEST",
                    "/TR",
                    &tr,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Не удалось создать задачу автозапуска: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "Ошибка настройки автозапуска (нужны права администратора): {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
        }
    } else {
        let _ = std::process::Command::new("schtasks.exe")
            .args(["/Delete", "/F", "/TN", "NetShieldAutostart"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn apply_autostart(_enabled: bool, _startup_mode: &ZapretStartupMode) -> Result<(), String> {
    Ok(())
}

// ==================== ZAPRET COMMANDS ====================

#[tauri::command]
pub async fn list_zapret_strategies() -> Result<Vec<String>, String> {
    Ok(zapret::list_strategies())
}

#[tauri::command]
pub async fn select_zapret_strategy(
    state: State<'_, Arc<AppState>>,
    strategy: String,
) -> Result<AppData, String> {
    let mut data = state.data.lock().await;
    data.selected_zapret_strategy = Some(strategy);
    storage::save_app_data(&data)?;
    Ok(data.clone())
}

#[tauri::command]
pub async fn start_zapret(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    strategy: Option<String>,
) -> Result<(), String> {
    start_zapret_internal(&app, &state, strategy).await
}

#[tauri::command]
pub async fn stop_zapret(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    stop_zapret_internal(&app, &state).await;
    Ok(())
}

#[tauri::command]
pub async fn get_zapret_game_filter() -> Result<ZapretGameFilter, String> {
    Ok(zapret::read_game_filter())
}

#[tauri::command]
pub async fn set_zapret_game_filter(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    filter: ZapretGameFilter,
) -> Result<(), String> {
    zapret::save_game_filter(&filter)?;
    push_log(&app, &state, "zapret", "info", "Настройки Game Filter сохранены").await;
    Ok(())
}

#[tauri::command]
pub async fn get_zapret_ipset_mode() -> Result<ZapretIpsetMode, String> {
    Ok(zapret::get_ipset_mode())
}

#[tauri::command]
pub async fn set_zapret_ipset_mode(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mode: ZapretIpsetMode,
) -> Result<(), String> {
    zapret::set_ipset_mode(&mode)?;
    push_log(
        &app,
        &state,
        "zapret",
        "info",
        format!("IPSet Filter переключён в режим {:?}", mode),
    )
    .await;
    Ok(())
}

#[tauri::command]
pub async fn read_zapret_user_list(name: String) -> Result<String, String> {
    zapret::read_user_list(&name)
}

#[tauri::command]
pub async fn write_zapret_user_list(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    name: String,
    content: String,
) -> Result<(), String> {
    zapret::write_user_list(&name, &content)?;
    push_log(&app, &state, "zapret", "info", format!("Список {name} сохранён")).await;
    Ok(())
}

#[tauri::command]
pub async fn install_zapret_service(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    strategy: String,
) -> Result<(), String> {
    stop_zapret_internal(&app, &state).await;
    zapret::install_zapret_service(&strategy)?;
    push_log(
        &app,
        &state,
        "zapret",
        "info",
        format!("Служба Windows «zapret» установлена ({strategy})"),
    )
    .await;
    let _ = app.emit("status-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn remove_zapret_service(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    zapret::remove_zapret_service()?;
    push_log(&app, &state, "zapret", "info", "Служба Windows «zapret» удалена").await;
    let _ = app.emit("status-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn test_zapret_connectivity() -> Result<Vec<ConnectivityTestResult>, String> {
    Ok(zapret::run_connectivity_tests().await)
}

#[tauri::command]
pub async fn open_zapret_ps_test() -> Result<(), String> {
    zapret::open_powershell_zapret_test()
}

#[tauri::command]
pub async fn get_zapret_youtube_ws() -> Result<YoutubeWsMode, String> {
    Ok(zapret::read_youtube_ws_mode())
}

#[tauri::command]
pub async fn set_zapret_youtube_ws(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mode: YoutubeWsMode,
) -> Result<(), String> {
    zapret::save_youtube_ws_mode(&mode)?;
    push_log(
        &app,
        &state,
        "zapret",
        "info",
        format!("YouTube WS переключён в режим {:?}", mode),
    )
    .await;
    Ok(())
}

#[tauri::command]
pub async fn check_zapret_update() -> Result<ZapretUpdateInfo, String> {
    zapret::check_zapret_update().await
}

#[tauri::command]
pub async fn update_zapret_from_github(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    let info = zapret::check_zapret_update().await?;
    let download_url = info
        .download_url
        .ok_or_else(|| "В последнем релизе нет .zip архива. Скачайте релиз вручную и обновите через «Из папки».".to_string())?;

    push_log(
        &app,
        &state,
        "zapret",
        "info",
        format!("Скачивание Zapret v{} с GitHub…", info.latest_version),
    )
    .await;

    let extracted = zapret::download_and_extract_zapret_zip(&download_url).await?;
    let (_, was_running, prev_strategy) = zapret::query_zapret_service();
    if was_running {
        stop_zapret_internal(&app, &state).await;
    }

    let new_ver = zapret::apply_zapret_update_from_dir(&extracted)?;
    let _ = fs::remove_dir_all(extracted.parent().unwrap_or(&extracted));

    push_log(
        &app,
        &state,
        "zapret",
        "info",
        format!("Zapret обновлён до версии v{new_ver} (пользовательские списки сохранены)"),
    )
    .await;

    if was_running {
        let strat = prev_strategy
            .map(|s| if s.ends_with(".bat") { s } else { format!("{s}.bat") })
            .or_else(|| Some("general.bat".to_string()));
        let _ = start_zapret_internal(&app, &state, strat).await;
    }
    let _ = app.emit("status-changed", ());
    Ok(new_ver)
}

#[tauri::command]
pub async fn update_zapret_from_folder(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    folder_path: String,
) -> Result<String, String> {
    let path = std::path::PathBuf::from(folder_path.trim());
    if !path.exists() {
        return Err("Указанная папка не существует".to_string());
    }
    let (_, was_running, prev_strategy) = zapret::query_zapret_service();
    if was_running {
        stop_zapret_internal(&app, &state).await;
    }

    let new_ver = zapret::apply_zapret_update_from_dir(&path)?;
    push_log(
        &app,
        &state,
        "zapret",
        "info",
        format!("Zapret обновлён из папки до версии v{new_ver} (пользовательские списки сохранены)"),
    )
    .await;

    if was_running {
        let strat = prev_strategy
            .map(|s| if s.ends_with(".bat") { s } else { format!("{s}.bat") })
            .or_else(|| Some("general.bat".to_string()));
        let _ = start_zapret_internal(&app, &state, strat).await;
    }
    let _ = app.emit("status-changed", ());
    Ok(new_ver)
}

// ==================== TELEGRAM PROXY ====================

#[tauri::command]
pub async fn get_tg_config() -> Result<TgProxyConfig, String> {
    Ok(tgproxy::load_config())
}

#[tauri::command]
pub async fn save_tg_config(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    config: TgProxyConfig,
    restart_if_running: bool,
) -> Result<TgProxyConfig, String> {
    let mut cfg = config;
    if cfg.secret.trim().is_empty() {
        cfg.secret = tgproxy::generate_secret();
    }
    cfg.check_updates = false;
    tgproxy::save_config(&cfg)?;
    push_log(&app, &state, "tg", "info", "Настройки Telegram WS-прокси сохранены").await;
    if restart_if_running && tgproxy::is_tg_process_running() {
        start_tg_internal(&app, &state).await?;
    }
    let _ = app.emit("status-changed", ());
    Ok(cfg)
}

#[tauri::command]
pub async fn generate_tg_secret() -> Result<String, String> {
    Ok(tgproxy::generate_secret())
}

#[tauri::command]
pub async fn start_tg_proxy(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    start_tg_internal(&app, &state).await
}

#[tauri::command]
pub async fn stop_tg_proxy(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    stop_tg_internal(&app, &state).await;
    Ok(())
}

#[tauri::command]
pub async fn open_tg_in_telegram() -> Result<(), String> {
    let cfg = tgproxy::load_config();
    let link = tgproxy::build_tg_link(&cfg);
    tgproxy::open_tg_link(&link)
}

#[tauri::command]
pub async fn check_tg_update() -> Result<TgProxyUpdateInfo, String> {
    tgproxy::check_tg_update().await
}

#[tauri::command]
pub async fn update_tg_from_github(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    let info = tgproxy::check_tg_update().await?;
    let url = info
        .download_url
        .ok_or_else(|| "В релизе не найден TgWsProxy_windows.exe".to_string())?;
    let was_running = tgproxy::is_tg_process_running();
    if was_running {
        stop_tg_internal(&app, &state).await;
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
    let ver = tgproxy::download_tg_update(&url, &info.latest_version).await?;
    push_log(
        &app,
        &state,
        "tg",
        "info",
        format!("TG WS Proxy обновлён до v{ver}"),
    )
    .await;
    if was_running {
        let _ = start_tg_internal(&app, &state).await;
    }
    let _ = app.emit("status-changed", ());
    Ok(ver)
}

// ==================== SELF-UPDATE & DEEP LINKS ====================

#[tauri::command]
pub async fn check_app_update() -> Result<AppUpdateInfo, String> {
    updater::check_app_update().await
}

#[tauri::command]
pub async fn install_app_update(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let _ = app.emit(
        "app-update-progress",
        crate::models::AppUpdateProgress {
            stage: "checking".to_string(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 0,
            message: "Проверка релиза на GitHub…".to_string(),
        },
    );
    let info = match updater::check_app_update().await {
        Ok(i) => i,
        Err(e) => {
            let _ = app.emit(
                "app-update-progress",
                crate::models::AppUpdateProgress {
                    stage: "error".to_string(),
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    percent: 0,
                    message: e.clone(),
                },
            );
            return Err(e);
        }
    };
    let download_url = match info.download_url {
        Some(u) => u,
        None => {
            let msg = "В релизе на GitHub не найден .zip архив".to_string();
            let _ = app.emit(
                "app-update-progress",
                crate::models::AppUpdateProgress {
                    stage: "error".to_string(),
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    percent: 0,
                    message: msg.clone(),
                },
            );
            return Err(msg);
        }
    };
    push_log(
        &app,
        &state,
        "system",
        "info",
        format!("Загрузка обновления NetShield v{}…", info.latest_version),
    )
    .await;
    let app_prog = app.clone();
    if let Err(e) = updater::download_and_schedule_update(&download_url, |p| {
        let _ = app_prog.emit("app-update-progress", p);
    })
    .await
    {
        let _ = app.emit(
            "app-update-progress",
            crate::models::AppUpdateProgress {
                stage: "error".to_string(),
                downloaded_bytes: 0,
                total_bytes: 0,
                percent: 0,
                message: e.clone(),
            },
        );
        return Err(e);
    }
    // Cleanly stop VPN & reset system proxy before restarting into new binary
    stop_vpn_internal(&app, &state).await;
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        app_handle.exit(0);
    });
    Ok(())
}

pub fn is_supported_deep_link(arg: &str) -> bool {
    let lower = arg.trim().to_lowercase();
    lower.starts_with("happ://")
        || lower.starts_with("v2raytun://")
        || lower.starts_with("hiddify://")
        || lower.starts_with("v2box://")
        || lower.starts_with("vless://")
        || lower.starts_with("vmess://")
        || lower.starts_with("trojan://")
        || lower.starts_with("ss://")
}

pub async fn handle_deep_link_internal(app: &AppHandle, state: &Arc<AppState>, raw: &str) {
    let trimmed = raw.trim();
    if !is_supported_deep_link(trimmed) {
        return;
    }
    let lower = trimmed.to_lowercase();

    let result: Result<(String, AppData), String> = if lower.starts_with("happ://")
        || lower.starts_with("v2raytun://")
        || lower.starts_with("hiddify://")
        || lower.starts_with("v2box://")
    {
        let url = parser::normalize_subscription_url(trimmed);
        let existing_id = {
            let data = state.data.lock().await;
            data.subscriptions
                .iter()
                .find(|s| parser::normalize_subscription_url(&s.url) == url)
                .map(|s| s.id.clone())
        };

        if let Some(id) = existing_id {
            match parser::fetch_subscription(&url, &id).await {
                Ok(fetched) => {
                    let count = fetched.servers.len();
                    let mut data = state.data.lock().await;
                    if let Some(sub) = data.subscriptions.iter_mut().find(|s| s.id == id) {
                        if let Some(title) = fetched.title {
                            sub.name = title;
                        }
                        sub.updated_at = Some(Local::now().format("%d.%m.%Y %H:%M").to_string());
                        sub.upload = fetched.userinfo.upload;
                        sub.download = fetched.userinfo.download;
                        sub.total = fetched.userinfo.total;
                        sub.expire = fetched.userinfo.expire;
                    }
                    let prev_name = data
                        .selected_server_id
                        .as_deref()
                        .and_then(|sel| data.servers.iter().find(|s| s.id == sel))
                        .map(|s| s.name.clone());
                    data.servers
                        .retain(|s| s.subscription_id.as_deref() != Some(id.as_str()));
                    data.servers.extend(fetched.servers);
                    if !data
                        .selected_server_id
                        .as_deref()
                        .map(|sel| data.servers.iter().any(|s| s.id == sel))
                        .unwrap_or(false)
                    {
                        data.selected_server_id = prev_name
                            .and_then(|n| {
                                data.servers
                                    .iter()
                                    .find(|s| s.name == n)
                                    .map(|s| s.id.clone())
                            })
                            .or_else(|| data.servers.first().map(|s| s.id.clone()));
                    }
                    match storage::save_app_data(&data) {
                        Ok(()) => Ok((
                            format!("Подписка обновлена по ссылке happ:// ({count} серв.)"),
                            data.clone(),
                        )),
                        Err(e) => Err(e),
                    }
                }
                Err(e) => Err(e),
            }
        } else {
            let sub_id = Uuid::new_v4().to_string();
            match parser::fetch_subscription(&url, &sub_id).await {
                Ok(fetched) => {
                    let count = fetched.servers.len();
                    let sub_name = fetched.title.unwrap_or_else(|| "Подписка".to_string());
                    let sub = Subscription {
                        id: sub_id,
                        name: sub_name.clone(),
                        url,
                        updated_at: Some(Local::now().format("%d.%m.%Y %H:%M").to_string()),
                        upload: fetched.userinfo.upload,
                        download: fetched.userinfo.download,
                        total: fetched.userinfo.total,
                        expire: fetched.userinfo.expire,
                        auto_update: true,
                    };
                    let mut data = state.data.lock().await;
                    data.subscriptions.push(sub);
                    let first_id = fetched.servers.first().map(|s| s.id.clone());
                    data.servers.extend(fetched.servers);
                    if data.selected_server_id.is_none() {
                        data.selected_server_id = first_id;
                    }
                    match storage::save_app_data(&data) {
                        Ok(()) => Ok((
                            format!("Подписка «{sub_name}» добавлена из happ:// ({count} серв.)"),
                            data.clone(),
                        )),
                        Err(e) => Err(e),
                    }
                }
                Err(e) => Err(e),
            }
        }
    } else {
        let parsed = parser::parse_multiple_uris(trimmed, None);
        if parsed.is_empty() {
            Err("Не удалось разобрать ссылку сервера".to_string())
        } else {
            let count = parsed.len();
            let mut data = state.data.lock().await;
            let first_id = parsed.first().map(|s| s.id.clone());
            data.servers.extend(parsed);
            if data.selected_server_id.is_none() {
                data.selected_server_id = first_id;
            }
            match storage::save_app_data(&data) {
                Ok(()) => Ok((format!("Добавлено серверов: {count}"), data.clone())),
                Err(e) => Err(e),
            }
        }
    };

    match result {
        Ok((msg, data)) => {
            push_log(app, state, "vpn", "info", msg.clone()).await;
            let _ = app.emit(
                "deep-link-imported",
                serde_json::json!({ "ok": true, "message": msg, "data": data }),
            );
        }
        Err(err) => {
            push_log(app, state, "vpn", "error", format!("Ошибка импорта ссылки: {err}")).await;
            let _ = app.emit(
                "deep-link-imported",
                serde_json::json!({ "ok": false, "message": err }),
            );
        }
    }
}

#[tauri::command]
pub async fn set_hotkeys_paused(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    paused: bool,
) -> Result<(), String> {
    if paused {
        hotkeys::unregister_all_hotkeys(&app);
    } else {
        let cfg = state.data.lock().await.settings.hotkeys.clone();
        let _ = hotkeys::apply_hotkeys(&app, &state, &cfg);
    }
    Ok(())
}

// ==================== LOGS ====================

#[tauri::command]
pub async fn get_zapret_benchmark_state(
    state: State<'_, Arc<AppState>>,
) -> Result<BenchmarkStateSnapshot, String> {
    Ok(BenchmarkStateSnapshot {
        running: state.benchmark_running.load(Ordering::SeqCst),
        progress: state.benchmark_progress.lock().await.clone(),
        items: state.benchmark_items.lock().await.clone(),
    })
}

#[tauri::command]
pub async fn cancel_zapret_benchmark(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.benchmark_cancel.store(true, Ordering::SeqCst);
    Ok(())
}

pub fn show_startup_toast_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("startup-toast") {
        let _ = win.show();
        return;
    }

    let builder = tauri::WebviewWindowBuilder::new(
        app,
        "startup-toast",
        tauri::WebviewUrl::App("index.html?toast=1".into()),
    )
    .title("NetShield — Zapret")
    .inner_size(400.0, 188.0)
    .resizable(false)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .focused(false)
    .shadow(true);

    if let Ok(win) = builder.build() {
        if let Ok(Some(monitor)) = app.primary_monitor() {
            let scale = monitor.scale_factor();
            let area = monitor.work_area();
            let win_w = (400.0 * scale) as i32;
            let win_h = (188.0 * scale) as i32;
            let pad = (16.0 * scale) as i32;
            let x = area.position.x + area.size.width as i32 - win_w - pad;
            let y = area.position.y + area.size.height as i32 - win_h - pad;
            let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
        }
        let _ = win.show();
    }
}

async fn update_startup_toast(
    app: &AppHandle,
    state: &Arc<AppState>,
    toast: StartupToastState,
    open_window: bool,
) {
    *state.startup_toast.lock().await = toast.clone();
    if open_window {
        show_startup_toast_window(app);
    }
    let _ = app.emit("zapret-startup-toast", &toast);
}

#[tauri::command]
pub async fn get_startup_toast_state(
    state: State<'_, Arc<AppState>>,
) -> Result<StartupToastState, String> {
    Ok(state.startup_toast.lock().await.clone())
}

#[tauri::command]
pub async fn close_startup_toast(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("startup-toast") {
        let _ = win.close();
    }
    Ok(())
}

#[tauri::command]
pub async fn open_main_window_tab(app: AppHandle, tab: String) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
    let _ = app.emit("navigate-tab", tab);
    if let Some(toast) = app.get_webview_window("startup-toast") {
        let _ = toast.close();
    }
    Ok(())
}

#[tauri::command]
pub async fn trigger_zapret_startup_check(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    let st = state.inner().clone();
    tokio::spawn(async move {
        run_zapret_startup_check(app, st, 0).await;
    });
    Ok(())
}

#[tauri::command]
pub async fn start_zapret_fast_autopick(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    let st = state.inner().clone();
    let current_strat = st.data.lock().await.selected_zapret_strategy.clone();
    update_startup_toast(
        &app,
        &st,
        StartupToastState {
            stage: "benchmarking".to_string(),
            title: "Подбор рабочего батника Zapret".to_string(),
            message: "Подготовка к автоподбору…".to_string(),
            failed_services: vec![],
            current_strategy: current_strat.clone(),
            selected_strategy: None,
            progress_current: 0,
            progress_total: 0,
            progress_strategy: String::new(),
            latency_ms: None,
        },
        true,
    )
    .await;
    run_zapret_benchmark_internal(app, st, true, true, current_strat).await
}

pub async fn run_zapret_startup_check(app: AppHandle, st: Arc<AppState>, delay_ms: u64) {
    if delay_ms > 0 {
        tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
    }

    let (mode, current_strat) = {
        let d = st.data.lock().await;
        (
            d.settings.zapret_startup_mode.clone(),
            d.selected_zapret_strategy.clone(),
        )
    };
    if mode == ZapretStartupMode::Off {
        return;
    }

    if check_child_running(&mut *st.xray_child.lock().await) {
        push_log(
            &app,
            &st,
            "zapret",
            "info",
            "Проверка Zapret при запуске пропущена: активен VPN",
        )
        .await;
        return;
    }

    let results = zapret::run_fast_benchmark_probe().await;
    let discord_ok = results
        .iter()
        .find(|r| r.name == "Discord")
        .map(|r| r.ok)
        .unwrap_or(false);
    let youtube_ok = results
        .iter()
        .find(|r| r.name == "YouTube")
        .map(|r| r.ok)
        .unwrap_or(false);

    if discord_ok && youtube_ok {
        push_log(
            &app,
            &st,
            "zapret",
            "info",
            "Проверка Zapret: текущая стратегия работает (Discord и YouTube доступны)",
        )
        .await;
        if delay_ms == 0 {
            update_startup_toast(
                &app,
                &st,
                StartupToastState {
                    stage: "done".to_string(),
                    title: "Zapret работает отлично".to_string(),
                    message: "Discord и YouTube доступны".to_string(),
                    failed_services: vec![],
                    current_strategy: current_strat.clone(),
                    selected_strategy: current_strat,
                    progress_current: 0,
                    progress_total: 0,
                    progress_strategy: String::new(),
                    latency_ms: None,
                },
                true,
            )
            .await;
        }
        return;
    }

    let mut failed_services = Vec::new();
    if !discord_ok {
        failed_services.push("Discord".to_string());
    }
    if !youtube_ok {
        failed_services.push("YouTube".to_string());
    }

    match mode {
        ZapretStartupMode::Notify => {
            update_startup_toast(
                &app,
                &st,
                StartupToastState {
                    stage: "prompt".to_string(),
                    title: "Zapret: требуется замена батника".to_string(),
                    message: format!("Не работает: {}", failed_services.join(", ")),
                    failed_services,
                    current_strategy: current_strat,
                    selected_strategy: None,
                    progress_current: 0,
                    progress_total: 0,
                    progress_strategy: String::new(),
                    latency_ms: None,
                },
                true,
            )
            .await;
        }
        ZapretStartupMode::Auto => {
            update_startup_toast(
                &app,
                &st,
                StartupToastState {
                    stage: "benchmarking".to_string(),
                    title: "Автоподбор батника Zapret".to_string(),
                    message: format!(
                        "Не работает: {}. Ищу рабочий батник…",
                        failed_services.join(", ")
                    ),
                    failed_services,
                    current_strategy: current_strat.clone(),
                    selected_strategy: None,
                    progress_current: 0,
                    progress_total: 0,
                    progress_strategy: String::new(),
                    latency_ms: None,
                },
                true,
            )
            .await;
            let _ = run_zapret_benchmark_internal(app, st, true, true, current_strat).await;
        }
        ZapretStartupMode::Off => {}
    }
}

#[tauri::command]
pub async fn start_zapret_benchmark(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    run_zapret_benchmark_internal(app, state.inner().clone(), false, false, None).await
}

pub async fn run_zapret_benchmark_internal(
    app: AppHandle,
    st: Arc<AppState>,
    stop_on_first_working: bool,
    update_toast: bool,
    skip_strategy: Option<String>,
) -> Result<(), String> {
    if st
        .benchmark_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Автоподбор уже выполняется".to_string());
    }
    st.benchmark_cancel.store(false, Ordering::SeqCst);
    st.benchmark_skip_restore.store(false, Ordering::SeqCst);
    st.benchmark_items.lock().await.clear();
    *st.benchmark_progress.lock().await = None;

    tokio::spawn(async move {
        let (_, was_svc_running, prev_strategy) = zapret::query_zapret_service();
        let prev_bat = prev_strategy.map(|s| {
            if s.ends_with(".bat") {
                s
            } else {
                format!("{s}.bat")
            }
        });

        let zapret_dir = zapret_resources_dir();
        zapret::ensure_user_lists(&zapret_dir);

        let mut strategies = zapret::list_strategies();
        if stop_on_first_working {
            if let Some(ref skip) = skip_strategy {
                if let Some(pos) = strategies.iter().position(|s| s == skip) {
                    let s = strategies.remove(pos);
                    strategies.push(s);
                }
            }
        }
        let total = strategies.len();
        let gf = zapret::read_game_filter();
        let yt_ws = zapret::read_youtube_ws_mode();

        // Stop running service so temporary winws2/winws instances don't conflict
        let _ = zapret::remove_zapret_service();
        if let Some(mut w) = st.winws_child.lock().await.take() {
            let _ = w.kill().await;
        }
        push_log(
            &app,
            &st,
            "zapret",
            "info",
            format!("Начат автоподбор среди {total} батников…"),
        )
        .await;

        let mut cancelled = false;
        let mut winner: Option<(String, u32)> = None;
        let mut best_partial: Option<StrategyBenchmarkItem> = None;
        let winws_info = zapret::find_winws_binary(&zapret_dir);

        for (idx, strat) in strategies.iter().enumerate() {
            if st.benchmark_cancel.load(Ordering::SeqCst) {
                cancelled = true;
                break;
            }

            let start_prog = BenchmarkProgress {
                current: idx + 1,
                total,
                current_strategy: strat.clone(),
                item: None,
                done: false,
                cancelled: false,
            };
            *st.benchmark_progress.lock().await = Some(start_prog.clone());
            let _ = app.emit("zapret-benchmark-progress", &start_prog);

            if update_toast {
                update_startup_toast(
                    &app,
                    &st,
                    StartupToastState {
                        stage: "benchmarking".to_string(),
                        title: "Подбор рабочего батника Zapret".to_string(),
                        message: format!("Проверяю {} ({}/{})…", strat, idx + 1, total),
                        failed_services: vec![],
                        current_strategy: skip_strategy.clone(),
                        selected_strategy: None,
                        progress_current: idx + 1,
                        progress_total: total,
                        progress_strategy: strat.clone(),
                        latency_ms: None,
                    },
                    false,
                )
                .await;
            }

            let mut item_opt = None;
            if let Some((ref bin_path, is_v2)) = winws_info {
                let bat_path = zapret_dir.join(strat);
                if let Ok(args) =
                    zapret::parse_bat_to_args_ex(&bat_path, &zapret_dir, &gf, &yt_ws, is_v2)
                {
                    let mut cmd = Command::new(bin_path);
                    cmd.args(&args)
                        .current_dir(zapret_dir.join("bin"))
                        .stdout(Stdio::null())
                        .stderr(Stdio::null());
                    #[cfg(target_os = "windows")]
                    cmd.creation_flags(CREATE_NO_WINDOW);

                    if let Ok(mut child) = cmd.spawn() {
                        tokio::time::sleep(std::time::Duration::from_millis(450)).await;
                        let results = zapret::run_fast_benchmark_probe().await;

                        let _ = child.kill().await;
                        let _ = child.wait().await;
                        #[cfg(target_os = "windows")]
                        {
                            use std::os::windows::process::CommandExt;
                            let _ = std::process::Command::new("taskkill")
                                .args(["/IM", "winws2.exe", "/F"])
                                .creation_flags(CREATE_NO_WINDOW)
                                .output();
                            let _ = std::process::Command::new("taskkill")
                                .args(["/IM", "winws.exe", "/F"])
                                .creation_flags(CREATE_NO_WINDOW)
                                .output();
                        }

                        let passed = results.iter().filter(|r| r.ok).count() as u8;
                        let probe_total = results.len() as u8;
                        let discord_ok = results
                            .iter()
                            .find(|r| r.name == "Discord")
                            .map(|r| r.ok)
                            .unwrap_or(false);
                        let youtube_ok = results
                            .iter()
                            .find(|r| r.name == "YouTube")
                            .map(|r| r.ok)
                            .unwrap_or(false);
                        let ok_latencies: Vec<u32> = results
                            .iter()
                            .filter(|r| r.ok)
                            .map(|r| r.latency_ms)
                            .collect();
                        let avg_latency_ms = if ok_latencies.is_empty() {
                            0
                        } else {
                            ok_latencies.iter().sum::<u32>() / ok_latencies.len() as u32
                        };

                        item_opt = Some(StrategyBenchmarkItem {
                            strategy: strat.clone(),
                            discord_ok,
                            youtube_ok,
                            passed,
                            total: probe_total,
                            avg_latency_ms,
                            results,
                        });
                    }
                }
            }

            if let Some(ref item) = item_opt {
                st.benchmark_items.lock().await.push(item.clone());
                if item.passed > 0 {
                    let replace = match &best_partial {
                        None => true,
                        Some(prev) => {
                            item.passed > prev.passed
                                || (item.passed == prev.passed
                                    && item.avg_latency_ms > 0
                                    && (prev.avg_latency_ms == 0
                                        || item.avg_latency_ms < prev.avg_latency_ms))
                        }
                    };
                    if replace {
                        best_partial = Some(item.clone());
                    }
                }
            }

            let step_prog = BenchmarkProgress {
                current: idx + 1,
                total,
                current_strategy: strat.clone(),
                item: item_opt.clone(),
                done: false,
                cancelled: false,
            };
            *st.benchmark_progress.lock().await = Some(step_prog.clone());
            let _ = app.emit("zapret-benchmark-progress", &step_prog);

            if stop_on_first_working {
                if let Some(ref item) = item_opt {
                    if item.discord_ok && item.youtube_ok {
                        {
                            let mut d = st.data.lock().await;
                            d.selected_zapret_strategy = Some(strat.clone());
                            let _ = storage::save_app_data(&d);
                        }
                        let _ = zapret::install_zapret_service(strat);
                        *st.active_zapret_strategy.lock().await = Some(strat.clone());
                        st.benchmark_skip_restore.store(true, Ordering::SeqCst);
                        winner = Some((strat.clone(), item.avg_latency_ms));
                        break;
                    }
                }
            }
        }

        if stop_on_first_working && winner.is_none() && !cancelled {
            if let Some(best) = best_partial {
                {
                    let mut d = st.data.lock().await;
                    d.selected_zapret_strategy = Some(best.strategy.clone());
                    let _ = storage::save_app_data(&d);
                }
                let _ = zapret::install_zapret_service(&best.strategy);
                *st.active_zapret_strategy.lock().await = Some(best.strategy.clone());
                st.benchmark_skip_restore.store(true, Ordering::SeqCst);
                if update_toast {
                    update_startup_toast(
                        &app,
                        &st,
                        StartupToastState {
                            stage: "done".to_string(),
                            title: "Zapret: выбран лучший доступный".to_string(),
                            message: format!(
                                "Запущен {} (частично: {}/{})",
                                best.strategy, best.passed, best.total
                            ),
                            failed_services: vec![],
                            current_strategy: skip_strategy.clone(),
                            selected_strategy: Some(best.strategy),
                            progress_current: total,
                            progress_total: total,
                            progress_strategy: String::new(),
                            latency_ms: if best.avg_latency_ms > 0 {
                                Some(best.avg_latency_ms)
                            } else {
                                None
                            },
                        },
                        false,
                    )
                    .await;
                }
            } else if update_toast {
                update_startup_toast(
                    &app,
                    &st,
                    StartupToastState {
                        stage: "error".to_string(),
                        title: "Рабочий батник не найден".to_string(),
                        message: "Проверьте подключение к интернету или попробуйте сменить режим YouTube WS".to_string(),
                        failed_services: vec![],
                        current_strategy: skip_strategy.clone(),
                        selected_strategy: None,
                        progress_current: total,
                        progress_total: total,
                        progress_strategy: String::new(),
                        latency_ms: None,
                    },
                    false,
                )
                .await;
            }
        } else if let Some((ref strat, lat)) = winner {
            if update_toast {
                update_startup_toast(
                    &app,
                    &st,
                    StartupToastState {
                        stage: "done".to_string(),
                        title: "Zapret: выбран лучший батник".to_string(),
                        message: format!("Запущен {} (Discord ✓ · YouTube ✓)", strat),
                        failed_services: vec![],
                        current_strategy: skip_strategy.clone(),
                        selected_strategy: Some(strat.clone()),
                        progress_current: total,
                        progress_total: total,
                        progress_strategy: String::new(),
                        latency_ms: if lat > 0 { Some(lat) } else { None },
                    },
                    false,
                )
                .await;
            }
        } else if cancelled && update_toast {
            update_startup_toast(
                &app,
                &st,
                StartupToastState {
                    stage: "error".to_string(),
                    title: "Автоподбор остановлен".to_string(),
                    message: "Поиск батника отменён пользователем".to_string(),
                    failed_services: vec![],
                    current_strategy: skip_strategy.clone(),
                    selected_strategy: None,
                    progress_current: 0,
                    progress_total: total,
                    progress_strategy: String::new(),
                    latency_ms: None,
                },
                false,
            )
            .await;
        }

        // Restore previous service only if the user didn't pick a new strategy explicitly
        let skip_restore = st.benchmark_skip_restore.load(Ordering::SeqCst);
        if was_svc_running && !skip_restore {
            if let Some(strat) = prev_bat {
                let _ = zapret::install_zapret_service(&strat);
                *st.active_zapret_strategy.lock().await = Some(strat);
            }
        }

        st.benchmark_running.store(false, Ordering::SeqCst);
        let done_prog = BenchmarkProgress {
            current: total,
            total,
            current_strategy: String::new(),
            item: None,
            done: true,
            cancelled,
        };
        *st.benchmark_progress.lock().await = Some(done_prog.clone());
        let _ = app.emit("zapret-benchmark-progress", &done_prog);
        let _ = app.emit("status-changed", ());
        push_log(
            &app,
            &st,
            "zapret",
            "info",
            if cancelled {
                "Автоподбор остановлен".to_string()
            } else if let Some((ref strat, _)) = winner {
                format!("Автоподбор завершён: запущен {strat}")
            } else {
                "Автоподбор батников завершён".to_string()
            },
        )
        .await;
    });

    Ok(())
}

#[tauri::command]
pub async fn get_logs(state: State<'_, Arc<AppState>>) -> Result<Vec<LogEntry>, String> {
    Ok(state.logs.lock().await.iter().cloned().collect())
}

#[tauri::command]
pub async fn clear_logs(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.logs.lock().await.clear();
    Ok(())
}
