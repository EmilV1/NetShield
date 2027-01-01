use crate::models::{TgProxyConfig, TgProxyStats, TgProxyUpdateInfo};
use crate::storage::tg_resources_dir;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::Duration;
use uuid::Uuid;

pub fn tg_config_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("TgWsProxy");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn tg_config_path() -> PathBuf {
    tg_config_dir().join("config.json")
}

pub fn tg_log_path() -> PathBuf {
    tg_config_dir().join("proxy.log")
}

pub fn generate_secret() -> String {
    Uuid::new_v4().simple().to_string()
}

pub fn ensure_first_run_marker() {
    let marker = tg_config_dir().join(".first_run_done_mtproto");
    if !marker.exists() {
        let _ = fs::write(&marker, "");
    }
}

pub fn load_config() -> TgProxyConfig {
    let path = tg_config_path();
    let mut cfg = if path.exists() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<TgProxyConfig>(&s).ok())
            .unwrap_or_default()
    } else {
        TgProxyConfig::default()
    };
    if cfg.secret.trim().is_empty() {
        cfg.secret = generate_secret();
        let _ = save_config(&cfg);
    }
    cfg
}

pub fn save_config(cfg: &TgProxyConfig) -> Result<(), String> {
    let dir = tg_config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку TgWsProxy: {e}"))?;
    let path = tg_config_path();
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Ошибка сериализации config.json: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Ошибка записи config.json: {e}"))
}

pub fn build_tg_link(cfg: &TgProxyConfig) -> String {
    let secret = cfg.secret.trim();
    let full_secret = if cfg.no_secure {
        secret.to_string()
    } else if secret.to_lowercase().starts_with("dd") && secret.len() == 34 {
        secret.to_string()
    } else {
        format!("dd{secret}")
    };
    format!(
        "tg://proxy?server={}&port={}&secret={}",
        cfg.host.trim(),
        cfg.port,
        full_secret
    )
}

pub fn get_tg_version() -> String {
    let ver_file = tg_resources_dir().join("version.txt");
    fs::read_to_string(&ver_file)
        .ok()
        .map(|s| s.trim().trim_start_matches('v').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "1.12.0".to_string())
}

#[cfg(target_os = "windows")]
pub fn is_tg_process_running() -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let out = Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq TgWsProxy.exe", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .to_lowercase()
            .contains("tgwsproxy.exe"),
        Err(_) => false,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn is_tg_process_running() -> bool {
    false
}

#[cfg(target_os = "windows")]
pub fn kill_tg_process() {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let _ = Command::new("taskkill")
        .args(["/IM", "TgWsProxy.exe", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

#[cfg(not(target_os = "windows"))]
pub fn kill_tg_process() {}

#[cfg(target_os = "windows")]
pub fn set_tg_autostart(enabled: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    // Clean up legacy HKCU\Run entries so two instances never fight over port 1443
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        KEY_SET_VALUE,
    ) {
        let _ = key.delete_value("NetShieldTgProxy");
        let _ = key.delete_value("TgWsProxy");
    }

    if enabled {
        let dir = tg_resources_dir();
        let exe = dir.join("TgWsProxy.exe");
        let exe_esc = exe.to_string_lossy().replace('\'', "''");
        let dir_esc = dir.to_string_lossy().replace('\'', "''");
        let ps_cmd = format!(
            "$action = New-ScheduledTaskAction -Execute '{exe_esc}' -WorkingDirectory '{dir_esc}'; \
             $trigger = New-ScheduledTaskTrigger -AtLogOn; \
             $principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest; \
             $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1) -MultipleInstances IgnoreNew; \
             Register-ScheduledTask -TaskName 'NetShieldTgProxy' -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null"
        );
        let ps_out = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        let ok = ps_out.map(|o| o.status.success()).unwrap_or(false);
        if !ok {
            let tr = format!("\"{}\"", exe.to_string_lossy());
            let out = Command::new("schtasks.exe")
                .args([
                    "/Create",
                    "/F",
                    "/TN",
                    "NetShieldTgProxy",
                    "/SC",
                    "ONLOGON",
                    "/RL",
                    "HIGHEST",
                    "/TR",
                    &tr,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Ошибка создания задачи автозапуска TG-прокси: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "Не удалось настроить автозапуск TG-прокси: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
        }
    } else {
        let _ = Command::new("schtasks.exe")
            .args(["/Delete", "/F", "/TN", "NetShieldTgProxy"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn set_tg_autostart(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn is_tg_autostart_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let task_exists = Command::new("schtasks.exe")
        .args(["/Query", "/TN", "NetShieldTgProxy"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if task_exists {
        return true;
    }

    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .ok()
        .and_then(|k| k.get_value::<String, _>("NetShieldTgProxy").ok())
        .is_some()
}

#[cfg(not(target_os = "windows"))]
pub fn is_tg_autostart_enabled() -> bool {
    false
}

pub fn parse_stats_line(line: &str) -> Option<TgProxyStats> {
    let idx = line.find("stats:")?;
    let rest = line[idx + "stats:".len()..].trim();
    let mut stats = TgProxyStats {
        upload: "0B".to_string(),
        download: "0B".to_string(),
        last_line: Some(line.trim().to_string()),
        ..Default::default()
    };
    for token in rest.split_whitespace() {
        if let Some((k, v)) = token.split_once('=') {
            match k {
                "total" => stats.total_sessions = v.parse().unwrap_or(0),
                "active" => stats.active_sessions = v.parse().unwrap_or(0),
                "ws" => stats.ws_count = v.parse().unwrap_or(0),
                "cf" => stats.cf_count = v.parse().unwrap_or(0),
                "up" => stats.upload = v.to_string(),
                "down" => stats.download = v.to_string(),
                _ => {}
            }
        }
    }
    Some(stats)
}

pub fn read_latest_stats() -> TgProxyStats {
    let path = tg_log_path();
    let Ok(mut file) = fs::File::open(&path) else {
        return TgProxyStats::default();
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let read_from = len.saturating_sub(32 * 1024);
    if file.seek(SeekFrom::Start(read_from)).is_err() {
        return TgProxyStats::default();
    }
    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).is_err() {
        return TgProxyStats::default();
    }
    let text = String::from_utf8_lossy(&buf);
    for line in text.lines().rev() {
        if let Some(stats) = parse_stats_line(line) {
            return stats;
        }
    }
    TgProxyStats::default()
}

#[cfg(target_os = "windows")]
pub fn open_tg_link(link: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    Command::new("cmd")
        .args(["/C", "start", "", link])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Не удалось открыть ссылку в Telegram: {e}"))?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn open_tg_link(_link: &str) -> Result<(), String> {
    Err("Доступно только на Windows".to_string())
}

pub async fn check_tg_update() -> Result<TgProxyUpdateInfo, String> {
    let current = get_tg_version();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("NetShield/1.0")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let resp = client
        .get("https://api.github.com/repos/Flowseal/tg-ws-proxy/releases/latest")
        .send()
        .await
        .map_err(|e| format!("Не удалось проверить обновления TG WS Proxy: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API вернул HTTP {}", resp.status()));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора ответа GitHub API: {e}"))?;

    let latest = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .trim_start_matches('v')
        .to_string();
    let release_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/Flowseal/tg-ws-proxy/releases/latest")
        .to_string();
    let published_at = json
        .get("published_at")
        .and_then(|v| v.as_str())
        .map(|s| s.chars().take(10).collect::<String>());

    let download_url = json
        .get("assets")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|asset| {
                let name = asset.get("name").and_then(|n| n.as_str())?;
                if name.eq_ignore_ascii_case("TgWsProxy_windows.exe") {
                    asset
                        .get("browser_download_url")
                        .and_then(|u| u.as_str())
                        .map(|s| s.to_string())
                } else {
                    None
                }
            })
        });

    let has_update = !latest.is_empty() && latest != current;

    Ok(TgProxyUpdateInfo {
        current_version: current,
        latest_version: latest,
        has_update,
        release_url,
        download_url,
        published_at,
    })
}

pub async fn download_tg_update(download_url: &str, new_version: &str) -> Result<String, String> {
    let dir = tg_resources_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let exe_path = dir.join("TgWsProxy.exe");
    let tmp_path = dir.join("TgWsProxy.exe.new");

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .user_agent("NetShield/1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(download_url)
        .send()
        .await
        .map_err(|e| format!("Ошибка скачивания TG WS Proxy: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Ошибка скачивания: HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() < 1_000_000 {
        return Err("Скачанный файл подозрительно мал — обновление отменено".to_string());
    }

    fs::write(&tmp_path, &bytes).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&exe_path);
    fs::rename(&tmp_path, &exe_path)
        .map_err(|e| format!("Не удалось заменить TgWsProxy.exe: {e}"))?;
    fs::write(dir.join("version.txt"), format!("{new_version}\n")).map_err(|e| e.to_string())?;
    Ok(new_version.to_string())
}
