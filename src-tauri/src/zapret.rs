use crate::models::{
    ConnectivityTestResult, GameFilterMode, YoutubeWsMode, ZapretGameFilter, ZapretIpsetMode,
    ZapretUpdateInfo,
};
use crate::storage::zapret_resources_dir;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const AUTO_EXCLUDE_START: &str = "# netshield-vpn-auto-exclude";
pub const AUTO_EXCLUDE_END: &str = "# end-netshield-vpn-auto-exclude";

const USER_FILES_TO_PRESERVE: &[&str] = &[
    r"lists\list-general-user.txt",
    r"lists\list-exclude-user.txt",
    r"lists\ipset-exclude-user.txt",
    r"utils\game_filter.enabled",
    r"utils\youtube_ws.enabled",
];

fn natural_key(name: &str) -> Vec<(u8, String, u64)> {
    let mut parts = Vec::new();
    let lower = name.to_lowercase();
    let mut chars = lower.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            let mut num = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() {
                    num.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            parts.push((1, String::new(), num.parse::<u64>().unwrap_or(0)));
        } else {
            let mut text = String::new();
            while let Some(&t) = chars.peek() {
                if !t.is_ascii_digit() {
                    text.push(t);
                    chars.next();
                } else {
                    break;
                }
            }
            parts.push((0, text, 0));
        }
    }
    parts
}

pub fn get_zapret_version() -> String {
    let service_bat = zapret_resources_dir().join("service.bat");
    let Ok(content) = fs::read_to_string(&service_bat) else {
        return "unknown".to_string();
    };
    for line in content.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("set \"LOCAL_VERSION=") {
            if let Some(ver) = rest.split('"').next() {
                let v = ver.trim();
                if !v.is_empty() {
                    return v.to_string();
                }
            }
        }
    }
    "unknown".to_string()
}

/// Returns `(path_to_binary, is_v2)` preferring `winws2.exe` over `winws.exe`.
pub fn find_winws_binary(zapret_dir: &Path) -> Option<(PathBuf, bool)> {
    let v2 = zapret_dir.join("bin").join("winws2.exe");
    if v2.exists() {
        return Some((v2, true));
    }
    let v1 = zapret_dir.join("bin").join("winws.exe");
    if v1.exists() {
        return Some((v1, false));
    }
    None
}

pub fn ensure_user_lists(zapret_dir: &Path) {
    let lists = zapret_dir.join("lists");
    let _ = fs::create_dir_all(&lists);
    let ipset_excl = lists.join("ipset-exclude-user.txt");
    if !ipset_excl.exists() {
        let _ = fs::write(&ipset_excl, "203.0.113.113/32\n");
    }
    let list_gen = lists.join("list-general-user.txt");
    if !list_gen.exists() {
        let _ = fs::write(&list_gen, "# Never leave this file empty\ndomain.example.abc\n");
    }
    let list_excl = lists.join("list-exclude-user.txt");
    if !list_excl.exists() {
        let _ = fs::write(&list_excl, "domain.example.abc\n");
    }
}

pub fn list_strategies() -> Vec<String> {
    let dir = zapret_resources_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut items: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            if lower.ends_with(".bat") && !lower.starts_with("service") {
                Some(name)
            } else {
                None
            }
        })
        .collect();

    items.sort_by(|a, b| natural_key(a).cmp(&natural_key(b)));
    items
}

pub fn read_game_filter() -> ZapretGameFilter {
    let path = zapret_resources_dir().join("utils").join("game_filter.enabled");
    let mut gf = ZapretGameFilter::default();
    let Ok(content) = fs::read_to_string(&path) else {
        return gf;
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().to_lowercase();
            let val = v.trim();
            match key.as_str() {
                "mode" => {
                    gf.mode = match val.to_lowercase().as_str() {
                        "all" => GameFilterMode::All,
                        "tcp" => GameFilterMode::Tcp,
                        "udp" => GameFilterMode::Udp,
                        _ => GameFilterMode::Disabled,
                    };
                }
                "tcp" if !val.is_empty() => gf.tcp_range = val.to_string(),
                "udp" if !val.is_empty() => gf.udp_range = val.to_string(),
                _ => {}
            }
        }
    }
    gf
}

pub fn save_game_filter(gf: &ZapretGameFilter) -> Result<(), String> {
    let dir = zapret_resources_dir().join("utils");
    fs::create_dir_all(&dir).map_err(|e| format!("Ошибка создания utils/: {e}"))?;
    let path = dir.join("game_filter.enabled");
    let mode_str = match gf.mode {
        GameFilterMode::Disabled => "disabled",
        GameFilterMode::All => "all",
        GameFilterMode::Tcp => "tcp",
        GameFilterMode::Udp => "udp",
    };
    let content = format!(
        "mode={mode_str}\ntcp={}\nudp={}\n",
        gf.tcp_range.trim(),
        gf.udp_range.trim()
    );
    fs::write(&path, content).map_err(|e| format!("Ошибка записи game_filter.enabled: {e}"))
}

pub fn compute_game_filter_vars(gf: &ZapretGameFilter) -> (String, String, String) {
    match gf.mode {
        GameFilterMode::All => (
            gf.tcp_range.clone(),
            gf.tcp_range.clone(),
            gf.udp_range.clone(),
        ),
        GameFilterMode::Tcp => (gf.tcp_range.clone(), gf.tcp_range.clone(), "12".to_string()),
        GameFilterMode::Udp => (gf.udp_range.clone(), "12".to_string(), gf.udp_range.clone()),
        GameFilterMode::Disabled => ("12".to_string(), "12".to_string(), "12".to_string()),
    }
}

pub fn read_youtube_ws_mode() -> YoutubeWsMode {
    let path = zapret_resources_dir().join("utils").join("youtube_ws.enabled");
    let Ok(content) = fs::read_to_string(&path) else {
        return YoutubeWsMode::WsDisorder;
    };
    for line in content.lines() {
        let t = line.trim();
        if let Some((k, v)) = t.split_once('=') {
            if k.trim().eq_ignore_ascii_case("mode") {
                return match v.trim().to_lowercase().as_str() {
                    "disabled" => YoutubeWsMode::Disabled,
                    "ws-fake" => YoutubeWsMode::WsFake,
                    "ws-disorder2" => YoutubeWsMode::WsDisorder2,
                    _ => YoutubeWsMode::WsDisorder,
                };
            }
        }
    }
    YoutubeWsMode::WsDisorder
}

pub fn save_youtube_ws_mode(mode: &YoutubeWsMode) -> Result<(), String> {
    let dir = zapret_resources_dir().join("utils");
    fs::create_dir_all(&dir).map_err(|e| format!("Ошибка создания utils/: {e}"))?;
    let path = dir.join("youtube_ws.enabled");
    let mode_str = match mode {
        YoutubeWsMode::Disabled => "disabled",
        YoutubeWsMode::WsFake => "ws-fake",
        YoutubeWsMode::WsDisorder => "ws-disorder",
        YoutubeWsMode::WsDisorder2 => "ws-disorder2",
    };
    fs::write(&path, format!("mode={mode_str}\n"))
        .map_err(|e| format!("Ошибка записи youtube_ws.enabled: {e}"))
}

pub fn compute_youtube_ws_vars(mode: &YoutubeWsMode) -> (String, String) {
    let (actions, extra) = match mode {
        YoutubeWsMode::Disabled => return (String::new(), String::new()),
        YoutubeWsMode::WsFake => (
            "--lua-desync=fake:blob=gz:tcp_seq=-10000:tcp_ack=-66000:ip_id=zero:repeats=5 --lua-desync=multidisorder:pos=1,midsld:ip_id=zero",
            "--blob=gz:0x00000000",
        ),
        YoutubeWsMode::WsDisorder => (
            "--lua-desync=multidisorder:pos=1,midsld-1:ip_id=zero",
            "",
        ),
        YoutubeWsMode::WsDisorder2 => (
            "--lua-desync=multidisorder:pos=1,sld+2,midsld+2,endhost-3:ip_id=zero",
            "",
        ),
    };
    let mut options = "--wf-tcp-empty=1 --ipcache-hostname=1 --lua-init=@\"..\\lua\\wssize-compensate.lua\" --lua-init=@\"..\\lua\\wssize-retry.lua\"".to_string();
    if !extra.is_empty() {
        options.push(' ');
        options.push_str(extra);
    }
    let profile = format!(
        "--name=GooglevideoWS --filter-tcp=443 --hostlist-domains=googlevideo.com --payload=all --in-range=-s1 --lua-desync=wssize_first_retry --lua-desync=wssize_compensate --in-range=x --lua-desync=wssize:wsize=1:scale=1 --payload=tls_client_hello {actions} --new"
    );
    (options, profile)
}

pub fn get_ipset_mode() -> ZapretIpsetMode {
    let path = zapret_resources_dir().join("lists").join("ipset-all.txt");
    let Ok(content) = fs::read_to_string(&path) else {
        return ZapretIpsetMode::Any;
    };
    let trimmed = content.trim();
    if trimmed.is_empty() {
        ZapretIpsetMode::Any
    } else if trimmed.contains("203.0.113.113/32") {
        ZapretIpsetMode::None
    } else {
        ZapretIpsetMode::Loaded
    }
}

pub fn set_ipset_mode(mode: &ZapretIpsetMode) -> Result<(), String> {
    let lists_dir = zapret_resources_dir().join("lists");
    fs::create_dir_all(&lists_dir).map_err(|e| format!("Ошибка создания lists/: {e}"))?;
    let list_file = lists_dir.join("ipset-all.txt");
    let backup_file = lists_dir.join("ipset-all.txt.backup");

    if let Ok(content) = fs::read_to_string(&list_file) {
        let trimmed = content.trim();
        if !trimmed.is_empty() && !trimmed.contains("203.0.113.113/32") && !backup_file.exists() {
            let _ = fs::copy(&list_file, &backup_file);
        }
    }

    match mode {
        ZapretIpsetMode::None => {
            fs::write(&list_file, "203.0.113.113/32\n")
                .map_err(|e| format!("Ошибка записи ipset-all.txt: {e}"))
        }
        ZapretIpsetMode::Any => {
            fs::write(&list_file, "").map_err(|e| format!("Ошибка записи ipset-all.txt: {e}"))
        }
        ZapretIpsetMode::Loaded => {
            if backup_file.exists() {
                fs::copy(&backup_file, &list_file)
                    .map_err(|e| format!("Не удалось восстановить ipset-all.txt.backup: {e}"))?;
                Ok(())
            } else {
                Err("Файл резервной копии ipset-all.txt.backup не найден".to_string())
            }
        }
    }
}

fn allowed_user_list(name: &str) -> Result<PathBuf, String> {
    match name {
        "list-general-user.txt" | "list-exclude-user.txt" | "ipset-exclude-user.txt" => {
            Ok(zapret_resources_dir().join("lists").join(name))
        }
        _ => Err(format!("Недопустимый файл списка: {name}")),
    }
}

pub fn read_user_list(name: &str) -> Result<String, String> {
    let path = allowed_user_list(name)?;
    if !path.exists() {
        return Ok(String::new());
    }
    fs::read_to_string(&path).map_err(|e| format!("Ошибка чтения {name}: {e}"))
}

pub fn write_user_list(name: &str, content: &str) -> Result<(), String> {
    let path = allowed_user_list(name)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Ошибка создания lists/: {e}"))?;
    }
    fs::write(&path, content).map_err(|e| format!("Ошибка записи {name}: {e}"))
}

pub fn update_auto_excluded_vpn_ips(ips: &[String]) -> Result<(), String> {
    let path = zapret_resources_dir()
        .join("lists")
        .join("ipset-exclude-user.txt");
    let existing = fs::read_to_string(&path).unwrap_or_default();

    let mut kept_lines: Vec<String> = Vec::new();
    let mut in_managed = false;
    for line in existing.lines() {
        let t = line.trim();
        if t == AUTO_EXCLUDE_START {
            in_managed = true;
            continue;
        }
        if t == AUTO_EXCLUDE_END {
            in_managed = false;
            continue;
        }
        if !in_managed {
            kept_lines.push(line.to_string());
        }
    }

    while kept_lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        kept_lines.pop();
    }

    if !ips.is_empty() {
        kept_lines.push(AUTO_EXCLUDE_START.to_string());
        for ip in ips {
            let trimmed = ip.trim();
            if !trimmed.is_empty() {
                if trimmed.contains('/') {
                    kept_lines.push(trimmed.to_string());
                } else if trimmed.contains(':') {
                    kept_lines.push(format!("{trimmed}/128"));
                } else {
                    kept_lines.push(format!("{trimmed}/32"));
                }
            }
        }
        kept_lines.push(AUTO_EXCLUDE_END.to_string());
    }

    if kept_lines.is_empty() {
        kept_lines.push("203.0.113.113/32".to_string());
    }

    let output = format!("{}\n", kept_lines.join("\n"));
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&path, output).map_err(|e| format!("Ошибка обновления ipset-exclude-user.txt: {e}"))
}

/// Parses a zapret `.bat` strategy file (both v1.x `winws.exe` and v2.0+ `winws2.exe`).
/// When `for_service` is true and the file targets `winws2.exe`, uses `--chdir` and relative paths
/// (`.\`, `..\lists\`, `..\lua\`) matching `service.bat` 2.0.0.
pub fn parse_bat_to_args_ex(
    bat_path: &Path,
    zapret_dir: &Path,
    gf: &ZapretGameFilter,
    yt_ws: &YoutubeWsMode,
    for_service: bool,
) -> Result<Vec<String>, String> {
    let content = fs::read_to_string(bat_path)
        .map_err(|e| format!("Не удалось прочитать {}: {e}", bat_path.display()))?;

    let mut is_v2 = false;
    let mut joined = String::new();
    let mut capturing = false;

    for raw_line in content.lines() {
        let line = raw_line.trim_end_matches('\r').trim();
        if !capturing {
            let lower = line.to_lowercase();
            let found = if let Some(idx) = lower.find("winws2.exe") {
                is_v2 = true;
                Some((idx, "winws2.exe".len()))
            } else if let Some(idx) = lower.find("winws.exe") {
                is_v2 = false;
                Some((idx, "winws.exe".len()))
            } else {
                None
            };
            if let Some((idx, kw_len)) = found {
                capturing = true;
                let after = line[idx + kw_len..].trim_start_matches('"').trim_start();
                let (part, cont) = strip_bat_continuation(after);
                joined.push_str(part);
                joined.push(' ');
                if !cont {
                    break;
                }
            }
        } else {
            // In zapret 2.0.0 there are blank lines between `--new ^` blocks!
            if line.is_empty() {
                continue;
            }
            let (part, cont) = strip_bat_continuation(line);
            joined.push_str(part);
            joined.push(' ');
            if !cont {
                break;
            }
        }
    }

    if joined.trim().is_empty() {
        return Err(format!(
            "В файле {} не найдена команда запуска winws/winws2.exe",
            bat_path.display()
        ));
    }

    let (bin_dir, lists_dir, lua_dir) = if for_service && is_v2 {
        (".\\".to_string(), "..\\lists\\".to_string(), "..\\lua\\".to_string())
    } else {
        (
            format!("{}\\", zapret_dir.join("bin").to_string_lossy().trim_end_matches('\\')),
            format!("{}\\", zapret_dir.join("lists").to_string_lossy().trim_end_matches('\\')),
            format!("{}\\", zapret_dir.join("lua").to_string_lossy().trim_end_matches('\\')),
        )
    };

    let (gf_all, gf_tcp, gf_udp) = compute_game_filter_vars(gf);
    let (yt_opts, yt_profile) = if is_v2 {
        compute_youtube_ws_vars(yt_ws)
    } else {
        (String::new(), String::new())
    };

    let expanded = joined
        .replace("%YoutubeWSOptions%", &yt_opts)
        .replace("%YoutubeWSProfile%", &yt_profile)
        .replace("%BIN%", &bin_dir)
        .replace("%LISTS%", &lists_dir)
        .replace("%LUA%", &lua_dir)
        .replace("%GameFilterTCP%", &gf_tcp)
        .replace("%GameFilterUDP%", &gf_udp)
        .replace("%GameFilter%", &gf_all)
        .replace("^!", "!");

    let mut args = Vec::new();
    if for_service && is_v2 {
        args.push("--chdir".to_string());
    }
    args.extend(tokenize_windows_args(&expanded));
    Ok(args)
}

pub fn parse_bat_to_args(
    bat_path: &Path,
    zapret_dir: &Path,
    gf: &ZapretGameFilter,
) -> Result<Vec<String>, String> {
    parse_bat_to_args_ex(bat_path, zapret_dir, gf, &read_youtube_ws_mode(), false)
}

fn strip_bat_continuation(line: &str) -> (&str, bool) {
    let trimmed = line.trim_end();
    if let Some(without_caret) = trimmed.strip_suffix('^') {
        (without_caret.trim_end(), true)
    } else {
        (trimmed, false)
    }
}

fn tokenize_windows_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut has_token = false;

    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    args.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            c => {
                current.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        args.push(current);
    }
    args
}

#[cfg(target_os = "windows")]
pub fn query_zapret_service() -> (bool, bool, Option<String>) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let output = Command::new("sc")
        .args(["query", "zapret"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let (installed, running) = match output {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout).to_uppercase();
            (true, text.contains("RUNNING"))
        }
        _ => (false, false),
    };

    let strategy = if installed {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SYSTEM\CurrentControlSet\Services\zapret")
            .ok()
            .and_then(|k| k.get_value::<String, _>("zapret-discord-youtube").ok())
    } else {
        None
    };

    (installed, running, strategy)
}

#[cfg(not(target_os = "windows"))]
pub fn query_zapret_service() -> (bool, bool, Option<String>) {
    (false, false, None)
}

#[cfg(target_os = "windows")]
fn decode_oem866(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        let ch = match b {
            0x00..=0x7F => b as char,
            0x80..=0xAF => char::from_u32(0x0410 + (b as u32 - 0x80)).unwrap_or('?'), // А..п
            0xE0..=0xEF => char::from_u32(0x0440 + (b as u32 - 0xE0)).unwrap_or('?'), // р..я
            0xF0 => 'Ё',
            0xF1 => 'ё',
            0xF2 => 'Є',
            0xF3 => 'є',
            0xF4 => 'Ї',
            0xF5 => 'ї',
            0xF6 => 'Ў',
            0xF7 => 'ў',
            0xF8 => '°',
            0xF9 => '∙',
            0xFA => '·',
            0xFB => '√',
            0xFC => '№',
            0xFD => '¤',
            0xFE => '■',
            0xFF => '\u{00A0}',
            _ => '?',
        };
        out.push(ch);
    }
    out
}

#[cfg(target_os = "windows")]
pub fn install_zapret_service(strategy_file: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let zapret_dir = zapret_resources_dir();
    ensure_user_lists(&zapret_dir);

    let (winws, is_v2) = find_winws_binary(&zapret_dir)
        .ok_or_else(|| "Не найден bin\\winws2.exe или bin\\winws.exe".to_string())?;
    let bat_path = zapret_dir.join(strategy_file);
    let gf = read_game_filter();
    let yt_ws = read_youtube_ws_mode();
    let args = parse_bat_to_args_ex(&bat_path, &zapret_dir, &gf, &yt_ws, is_v2)?;

    let mut quoted_args = Vec::with_capacity(args.len());
    for a in args {
        if a.contains(' ') {
            quoted_args.push(format!("\"{a}\""));
        } else {
            quoted_args.push(a);
        }
    }
    let bin_path = format!("\"{}\" {}", winws.to_string_lossy(), quoted_args.join(" "));

    let _ = remove_zapret_service();

    let _ = Command::new("netsh")
        .args(["interface", "tcp", "set", "global", "timestamps=enabled"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let create_out = Command::new("sc")
        .args([
            "create",
            "zapret",
            "binPath=",
            &bin_path,
            "DisplayName=",
            "zapret",
            "start=",
            "auto",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Ошибка вызова sc create: {e}"))?;

    if !create_out.status.success() {
        let out_txt = decode_oem866(&create_out.stdout);
        let err_txt = decode_oem866(&create_out.stderr);
        return Err(format!(
            "Не удалось создать службу zapret (нужны права администратора): {} {}",
            out_txt.trim(),
            err_txt.trim()
        ));
    }

    let _ = Command::new("sc")
        .args(["description", "zapret", "Zapret DPI bypass software"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let start_out = Command::new("sc")
        .args(["start", "zapret"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Ошибка запуска службы zapret: {e}"))?;

    if !start_out.status.success() {
        let msg = decode_oem866(&start_out.stdout);
        return Err(format!("Служба создана, но не запустилась: {}", msg.trim()));
    }

    let stem = strategy_file.trim_end_matches(".bat");
    if let Ok((key, _)) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .create_subkey(r"SYSTEM\CurrentControlSet\Services\zapret")
    {
        let _ = key.set_value("zapret-discord-youtube", &stem);
    }

    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn install_zapret_service(_strategy_file: &str) -> Result<(), String> {
    Err("Доступно только на Windows".to_string())
}

#[cfg(target_os = "windows")]
pub fn remove_zapret_service() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let _ = Command::new("sc").args(["stop", "zapret"]).creation_flags(CREATE_NO_WINDOW).output();
    let _ = Command::new("sc").args(["delete", "zapret"]).creation_flags(CREATE_NO_WINDOW).output();
    let _ = Command::new("taskkill").args(["/IM", "winws2.exe", "/F"]).creation_flags(CREATE_NO_WINDOW).output();
    let _ = Command::new("taskkill").args(["/IM", "winws.exe", "/F"]).creation_flags(CREATE_NO_WINDOW).output();
    let _ = Command::new("net").args(["stop", "WinDivert"]).creation_flags(CREATE_NO_WINDOW).output();
    let _ = Command::new("sc").args(["delete", "WinDivert"]).creation_flags(CREATE_NO_WINDOW).output();
    let _ = Command::new("net").args(["stop", "WinDivert14"]).creation_flags(CREATE_NO_WINDOW).output();
    let _ = Command::new("sc").args(["delete", "WinDivert14"]).creation_flags(CREATE_NO_WINDOW).output();
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn remove_zapret_service() -> Result<(), String> {
    Ok(())
}

// ==================== UPDATE ZAPRET ====================

pub async fn check_zapret_update() -> Result<ZapretUpdateInfo, String> {
    let current = get_zapret_version();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("NetShield/1.0")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let resp = client
        .get("https://api.github.com/repos/Flowseal/zapret-discord-youtube/releases/latest")
        .send()
        .await
        .map_err(|e| format!("Не удалось проверить обновления на GitHub: {e}"))?;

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
        .unwrap_or("https://github.com/Flowseal/zapret-discord-youtube/releases/latest")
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

    let has_update = !latest.is_empty() && latest != current;

    Ok(ZapretUpdateInfo {
        current_version: current,
        latest_version: latest,
        has_update,
        release_url,
        download_url,
        published_at,
    })
}

fn find_zapret_root(dir: &Path) -> Option<PathBuf> {
    if find_winws_binary(dir).is_some() {
        return Some(dir.to_path_buf());
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() && find_winws_binary(&p).is_some() {
            return Some(p);
        }
    }
    None
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst)
        .map_err(|e| format!("Не удалось создать папку {}: {e}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|e| format!("Ошибка чтения {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path).map_err(|e| {
                format!(
                    "Ошибка копирования {} -> {}: {e}",
                    src_path.display(),
                    dst_path.display()
                )
            })?;
        }
    }
    Ok(())
}

pub fn apply_zapret_update_from_dir(source_dir: &Path) -> Result<String, String> {
    let root = find_zapret_root(source_dir).ok_or_else(|| {
        "В выбранной папке не найден bin\\winws2.exe или bin\\winws.exe".to_string()
    })?;
    let target = zapret_resources_dir();

    // Backup user files
    let mut backups: Vec<(&str, Vec<u8>)> = Vec::new();
    for rel in USER_FILES_TO_PRESERVE {
        let p = target.join(rel);
        if let Ok(bytes) = fs::read(&p) {
            backups.push((*rel, bytes));
        }
    }

    // Clear target directory
    if target.exists() {
        fs::remove_dir_all(&target)
            .map_err(|e| format!("Не удалось очистить старую папку zapret: {e}"))?;
    }
    fs::create_dir_all(&target)
        .map_err(|e| format!("Не удалось создать папку zapret: {e}"))?;

    // Copy folders and root .bat files
    for sub in ["bin", "lists", "lua", "utils"] {
        let s = root.join(sub);
        if s.exists() && s.is_dir() {
            copy_dir_recursive(&s, &target.join(sub))?;
        }
    }
    for entry in fs::read_dir(&root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let p = entry.path();
        if p.is_file() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.to_lowercase().ends_with(".bat") {
                let _ = fs::copy(&p, target.join(&name));
            }
        }
    }

    // Restore user files
    for (rel, bytes) in backups {
        let dest = target.join(rel);
        if let Some(parent) = dest.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&dest, bytes);
    }
    ensure_user_lists(&target);

    Ok(get_zapret_version())
}

#[cfg(target_os = "windows")]
pub async fn download_and_extract_zapret_zip(download_url: &str) -> Result<PathBuf, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let temp_root = std::env::temp_dir().join("netshield_zapret_update");
    let _ = fs::remove_dir_all(&temp_root);
    fs::create_dir_all(&temp_root).map_err(|e| e.to_string())?;

    let zip_path = temp_root.join("zapret.zip");
    let extract_dir = temp_root.join("extracted");

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("NetShield/1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(download_url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки архива: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Ошибка скачивания архива: HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    fs::write(&zip_path, &bytes).map_err(|e| e.to_string())?;

    let ps = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                zip_path.to_string_lossy(),
                extract_dir.to_string_lossy()
            ),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Не удалось распаковать архив: {e}"))?;

    if !ps.status.success() {
        return Err(format!(
            "Ошибка распаковки архива: {}",
            String::from_utf8_lossy(&ps.stderr).trim()
        ));
    }

    Ok(extract_dir)
}

#[cfg(not(target_os = "windows"))]
pub async fn download_and_extract_zapret_zip(_download_url: &str) -> Result<PathBuf, String> {
    Err("Доступно только на Windows".to_string())
}

async fn probe_targets(targets: Vec<(&'static str, &'static str)>, timeout_ms: u64) -> Vec<ConnectivityTestResult> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(timeout_ms))
        .redirect(reqwest::redirect::Policy::none())
        .danger_accept_invalid_certs(false)
        .build()
        .unwrap_or_default();

    let mut handles = Vec::new();
    for (name, url) in targets {
        let c = client.clone();
        handles.push(tokio::spawn(async move {
            let start = Instant::now();
            match c.get(url).send().await {
                Ok(resp) => ConnectivityTestResult {
                    name: name.to_string(),
                    url: url.to_string(),
                    ok: true,
                    status_code: Some(resp.status().as_u16()),
                    latency_ms: start.elapsed().as_millis().max(1) as u32,
                    error: None,
                },
                Err(e) => ConnectivityTestResult {
                    name: name.to_string(),
                    url: url.to_string(),
                    ok: false,
                    status_code: None,
                    latency_ms: start.elapsed().as_millis() as u32,
                    error: Some(e.to_string()),
                },
            }
        }));
    }

    let mut results = Vec::new();
    for h in handles {
        if let Ok(r) = h.await {
            results.push(r);
        }
    }
    results
}

pub async fn run_connectivity_tests() -> Vec<ConnectivityTestResult> {
    probe_targets(
        vec![
            ("Discord", "https://discord.com"),
            ("Discord Gateway", "https://gateway.discord.gg"),
            ("Discord CDN", "https://cdn.discordapp.com"),
            ("YouTube", "https://www.youtube.com"),
            ("YouTube Медиа", "https://i.ytimg.com/generate_204"),
        ],
        4000,
    )
    .await
}

pub async fn run_fast_benchmark_probe() -> Vec<ConnectivityTestResult> {
    probe_targets(
        vec![
            ("Discord", "https://discord.com"),
            ("Discord Gateway", "https://gateway.discord.gg"),
            ("YouTube", "https://www.youtube.com"),
            ("YouTube Медиа", "https://i.ytimg.com/generate_204"),
        ],
        3500,
    )
    .await
}

#[cfg(target_os = "windows")]
pub fn open_powershell_zapret_test() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NEW_CONSOLE: u32 = 0x00000010;

    let zapret_dir = zapret_resources_dir();
    let script = zapret_dir.join("utils").join("test zapret.ps1");
    if !script.exists() {
        return Err("Файл utils\\test zapret.ps1 не найден".to_string());
    }
    Command::new("powershell.exe")
        .args([
            "-NoExit",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script.to_string_lossy(),
        ])
        .current_dir(&zapret_dir)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map_err(|e| format!("Не удалось открыть PowerShell тест: {e}"))?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn open_powershell_zapret_test() -> Result<(), String> {
    Err("Доступно только на Windows".to_string())
}
