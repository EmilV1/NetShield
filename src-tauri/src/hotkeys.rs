use crate::commands::{
    self, push_log, AppState,
};
use crate::models::HotkeyConfig;
use crate::tgproxy;
use crate::zapret;
use std::str::FromStr;
use std::sync::Arc;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub fn normalize_shortcut_str(raw: &str) -> String {
    raw.split('+')
        .map(|part| {
            let t = part.trim();
            match t.to_lowercase().as_str() {
                "ctrl" | "control" => "Ctrl".to_string(),
                "alt" => "Alt".to_string(),
                "shift" => "Shift".to_string(),
                "win" | "super" | "meta" => "Super".to_string(),
                _ => t.to_string(),
            }
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("+")
}

pub fn parse_shortcut(raw: &str) -> Result<Shortcut, String> {
    let norm = normalize_shortcut_str(raw);
    if norm.is_empty() {
        return Err("Пустая комбинация клавиш".to_string());
    }
    Shortcut::from_str(&norm).map_err(|e| format!("Некорректная клавиша «{raw}»: {e}"))
}

pub fn unregister_all_hotkeys(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
}

pub fn apply_hotkeys(
    app: &AppHandle,
    state: &Arc<AppState>,
    cfg: &HotkeyConfig,
) -> Result<(), String> {
    let _ = app.global_shortcut().unregister_all();
    if !cfg.enabled {
        return Ok(());
    }

    let bindings: [(&str, &str, &str); 5] = [
        ("toggle_vpn", "VPN", cfg.toggle_vpn.trim()),
        ("toggle_zapret", "Zapret", cfg.toggle_zapret.trim()),
        ("toggle_tg", "Telegram", cfg.toggle_tg.trim()),
        ("clean_internet", "Чистый интернет", cfg.clean_internet.trim()),
        ("toggle_window", "Окно", cfg.toggle_window.trim()),
    ];

    let mut errors: Vec<String> = Vec::new();
    for (action, label, raw) in bindings {
        if raw.is_empty() {
            continue;
        }
        let shortcut = match parse_shortcut(raw) {
            Ok(s) => s,
            Err(e) => {
                errors.push(format!("{label}: {e}"));
                continue;
            }
        };
        let st = state.clone();
        let act = action.to_string();
        if let Err(e) = app.global_shortcut().on_shortcut(shortcut, move |app, _sc, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let st_inner = st.clone();
            let app_handle = app.clone();
            match act.as_str() {
                "toggle_vpn" => {
                    tauri::async_runtime::spawn(async move {
                        let running = st_inner.xray_child.lock().await.is_some();
                        if running {
                            commands::stop_vpn_internal(&app_handle, &st_inner).await;
                        } else if let Err(e) =
                            commands::start_vpn_internal(&app_handle, &st_inner).await
                        {
                            push_log(&app_handle, &st_inner, "vpn", "error", e).await;
                        }
                    });
                }
                "toggle_zapret" => {
                    tauri::async_runtime::spawn(async move {
                        let (_, svc_running, _) = zapret::query_zapret_service();
                        let local_running = st_inner.winws_child.lock().await.is_some();
                        if svc_running || local_running {
                            commands::stop_zapret_internal(&app_handle, &st_inner).await;
                        } else if let Err(e) =
                            commands::start_zapret_internal(&app_handle, &st_inner, None).await
                        {
                            push_log(&app_handle, &st_inner, "zapret", "error", e).await;
                        }
                    });
                }
                "toggle_tg" => {
                    tauri::async_runtime::spawn(async move {
                        if tgproxy::is_tg_process_running() {
                            commands::stop_tg_internal(&app_handle, &st_inner).await;
                        } else if let Err(e) =
                            commands::start_tg_internal(&app_handle, &st_inner).await
                        {
                            push_log(&app_handle, &st_inner, "tg", "error", e).await;
                        }
                    });
                }
                "clean_internet" => {
                    tauri::async_runtime::spawn(async move {
                        commands::clean_internet_internal(&app_handle, &st_inner).await;
                    });
                }
                "toggle_window" => {
                    if let Some(win) = app_handle.get_webview_window("main") {
                        let visible = win.is_visible().unwrap_or(false);
                        let focused = win.is_focused().unwrap_or(false);
                        if visible && focused {
                            let _ = win.hide();
                        } else {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                }
                _ => {}
            }
        }) {
            errors.push(format!("{label} ({raw}): занята или не поддерживается ({e})"));
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}
