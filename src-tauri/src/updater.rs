use crate::models::AppUpdateInfo;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn parse_semver(v: &str) -> (u32, u32, u32) {
    let cleaned = v.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = cleaned
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u32>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(0);
    let patch = parts.next().unwrap_or(0);
    (major, minor, patch)
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub async fn check_app_update() -> Result<AppUpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("NetShield-Updater/1.0")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let resp = client
        .get("https://api.github.com/repos/EmilV1/NetShield/releases/latest")
        .send()
        .await
        .map_err(|e| format!("Не удалось проверить обновления NetShield: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API вернул HTTP {}", resp.status()));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора ответа GitHub API: {e}"))?;

    let raw_tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let latest = raw_tag.trim_start_matches('v').to_string();
    let release_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/EmilV1/NetShield/releases/latest")
        .to_string();
    let published_at = json
        .get("published_at")
        .and_then(|v| v.as_str())
        .map(|s| s.chars().take(10).collect::<String>());
    let notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let download_url = json
        .get("assets")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|asset| {
                let name = asset.get("name").and_then(|n| n.as_str())?.to_lowercase();
                if name.ends_with(".zip") {
                    asset
                        .get("browser_download_url")
                        .and_then(|u| u.as_str())
                        .map(|s| s.to_string())
                } else {
                    None
                }
            })
        });

    let has_update = !latest.is_empty() && is_newer_version(&latest, &current);

    Ok(AppUpdateInfo {
        current_version: current,
        latest_version: latest,
        has_update,
        release_url,
        download_url,
        published_at,
        notes,
    })
}

fn find_extracted_app_root(dir: &Path) -> Option<PathBuf> {
    if dir.join("NetShield.exe").exists() || dir.join("netshield.exe").exists() {
        return Some(dir.to_path_buf());
    }
    let entries = fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() && (p.join("NetShield.exe").exists() || p.join("netshield.exe").exists()) {
            return Some(p);
        }
    }
    None
}

pub fn build_apply_update_script(
    pid: u32,
    new_exe: &Path,
    current_exe: &Path,
    src_res: &Path,
    dst_res: &Path,
    current_dir: &Path,
    log_path: &Path,
) -> String {
    let esc = |p: &Path| p.to_string_lossy().replace('\'', "''");
    format!(
        r#"$ErrorActionPreference = 'Continue'
$log = '{log_path}'
function Write-Log($msg) {{
    try {{
        Add-Content -LiteralPath $log -Value ("[" + (Get-Date -Format 'HH:mm:ss') + "] " + $msg) -Encoding UTF8
    }} catch {{}}
}}

Write-Log "Waiting for PID {pid} to exit..."
$pidToWait = {pid}
for ($i = 0; $i -lt 60; $i++) {{
    if (-not (Get-Process -Id $pidToWait -ErrorAction SilentlyContinue)) {{ break }}
    Start-Sleep -Milliseconds 250
}}
Start-Sleep -Milliseconds 350

$copied = $false
for ($try = 1; $try -le 25; $try++) {{
    try {{
        Copy-Item -Force -LiteralPath '{new_exe}' -Destination '{current_exe}' -ErrorAction Stop
        $copied = $true
        Write-Log "Copied new exe on attempt $try"
        break
    }} catch {{
        Write-Log "Copy attempt $try failed: $($_.Exception.Message)"
        Start-Sleep -Milliseconds 300
    }}
}}

$srcRes = '{src_res}'
$dstRes = '{dst_res}'
if (Test-Path -LiteralPath $srcRes) {{
    Write-Log "Syncing resources with robocopy..."
    robocopy $srcRes $dstRes /E /R:0 /W:0 /XF WinDivert64.sys WinDivert.dll list-general-user.txt list-exclude-user.txt ipset-exclude-user.txt game_filter.enabled youtube_ws.enabled /NFL /NDL /NJH /NJS /nc /ns /np | Out-Null
    Write-Log "robocopy exit code: $LASTEXITCODE"
}}

$launched = $false
for ($tryLaunch = 1; $tryLaunch -le 5; $tryLaunch++) {{
    try {{
        $p = Start-Process -FilePath '{current_exe}' -ArgumentList '--updated' -WorkingDirectory '{current_dir}' -WindowStyle Normal -PassThru -ErrorAction Stop
        if ($p) {{
            $launched = $true
            Write-Log "Launched updated app PID $($p.Id) on attempt $tryLaunch"
            break
        }}
    }} catch {{
        Write-Log "Launch attempt $tryLaunch failed: $($_.Exception.Message)"
        Start-Sleep -Milliseconds 300
    }}
}}

if (-not $launched) {{
    try {{
        Start-Process -FilePath '{current_exe}' -ArgumentList '--updated' -WorkingDirectory '{current_dir}' -Verb RunAs -WindowStyle Normal -ErrorAction Stop
        Write-Log "Launched updated app via RunAs fallback"
    }} catch {{
        Write-Log "RunAs fallback failed: $($_.Exception.Message)"
    }}
}}
"#,
        pid = pid,
        log_path = esc(log_path),
        new_exe = esc(new_exe),
        current_exe = esc(current_exe),
        src_res = esc(src_res),
        dst_res = esc(dst_res),
        current_dir = esc(current_dir),
    )
}

#[cfg(target_os = "windows")]
pub async fn download_and_schedule_update(download_url: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x08000000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;

    let temp_root = std::env::temp_dir().join("netshield_self_update");
    let _ = fs::remove_dir_all(&temp_root);
    fs::create_dir_all(&temp_root).map_err(|e| e.to_string())?;

    let zip_path = temp_root.join("update.zip");
    let extract_dir = temp_root.join("extracted");

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .user_agent("NetShield-Updater/1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(download_url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки обновления: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Ошибка скачивания архива: HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() < 1_000_000 {
        return Err("Скачанный архив обновления слишком мал".to_string());
    }
    fs::write(&zip_path, &bytes).map_err(|e| e.to_string())?;

    let ps_extract = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                zip_path.to_string_lossy().replace('\'', "''"),
                extract_dir.to_string_lossy().replace('\'', "''")
            ),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Ошибка запуска распаковки: {e}"))?;

    if !ps_extract.status.success() {
        return Err(format!(
            "Ошибка распаковки обновления: {}",
            String::from_utf8_lossy(&ps_extract.stderr).trim()
        ));
    }

    let new_root = find_extracted_app_root(&extract_dir)
        .ok_or_else(|| "В архиве обновления не найден NetShield.exe".to_string())?;
    let new_exe = if new_root.join("NetShield.exe").exists() {
        new_root.join("NetShield.exe")
    } else {
        new_root.join("netshield.exe")
    };

    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let current_dir = current_exe
        .parent()
        .ok_or_else(|| "Не удалось определить папку приложения".to_string())?;
    let pid = std::process::id();

    let script_path = temp_root.join("apply_update.ps1");
    let log_path = temp_root.join("apply_update.log");
    let script = build_apply_update_script(
        pid,
        &new_exe,
        &current_exe,
        &new_root.join("resources"),
        &current_dir.join("resources"),
        current_dir,
        &log_path,
    );
    fs::write(&script_path, format!("\u{FEFF}{script}")).map_err(|e| e.to_string())?;

    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
            &script_path.to_string_lossy(),
        ])
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map_err(|e| format!("Не удалось запустить скрипт обновления: {e}"))?;

    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub async fn download_and_schedule_update(_download_url: &str) -> Result<(), String> {
    Err("Доступно только на Windows".to_string())
}

// ==================== HAPP:// PROTOCOL HANDLER ====================

#[cfg(target_os = "windows")]
pub fn set_happ_protocol_handler(enabled: bool) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let command = format!("\"{}\" \"%1\"", exe.to_string_lossy());
        let (base_key, _) = hkcu
            .create_subkey(r"Software\Classes\happ")
            .map_err(|e| format!("Не удалось зарегистрировать happ://: {e}"))?;
        let _ = base_key.set_value("", &"URL:Happ Protocol");
        let _ = base_key.set_value("URL Protocol", &"");

        let (cmd_key, _) = hkcu
            .create_subkey(r"Software\Classes\happ\shell\open\command")
            .map_err(|e| format!("Не удалось записать команду happ://: {e}"))?;
        cmd_key
            .set_value("", &command)
            .map_err(|e| format!("Ошибка записи команды happ://: {e}"))?;
    } else {
        let _ = hkcu.delete_subkey_all(r"Software\Classes\happ");
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn set_happ_protocol_handler(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn is_happ_protocol_registered() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let exe_str = exe.to_string_lossy().to_lowercase();
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Classes\happ\shell\open\command")
        .ok()
        .and_then(|k| k.get_value::<String, _>("").ok())
        .map(|val| val.to_lowercase().contains(&exe_str))
        .unwrap_or(false)
}

#[cfg(not(target_os = "windows"))]
pub fn is_happ_protocol_registered() -> bool {
    false
}
