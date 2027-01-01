pub mod commands;
pub mod hotkeys;
pub mod models;
pub mod parser;
pub mod storage;
#[cfg(test)]
mod tests;
pub mod tgproxy;
pub mod updater;
pub mod vpn;
pub mod zapret;

use commands::AppState;
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, WindowEvent,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state = Arc::new(AppState::new());

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
            if let Some(link) = args.into_iter().skip(1).find(|a| commands::is_supported_deep_link(a)) {
                let st = app.state::<Arc<AppState>>().inner().clone();
                let app_handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    commands::handle_deep_link_internal(&app_handle, &st, &link).await;
                });
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(state.clone())
        .setup(move |app| {
            // Register global hotkeys
            let hotkeys_cfg = tauri::async_runtime::block_on(async {
                state.data.lock().await.settings.hotkeys.clone()
            });
            if let Err(e) = hotkeys::apply_hotkeys(app.handle(), &state, &hotkeys_cfg) {
                let st = state.clone();
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    commands::push_log(
                        &app_handle,
                        &st,
                        "system",
                        "warn",
                        format!("Горячие клавиши: {e}"),
                    )
                    .await;
                });
            }

            // Register/refresh happ:// protocol handler if enabled
            let intercept_happ = tauri::async_runtime::block_on(async {
                state.data.lock().await.settings.intercept_happ_links
            });
            if intercept_happ {
                let _ = updater::set_happ_protocol_handler(true);
            }

            // Handle relaunch immediately after self-update
            let was_updated = std::env::args().any(|a| a == "--updated");
            if was_updated {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
                let st = state.clone();
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    if let Some(win) = app_handle.get_webview_window("main") {
                        let _ = win.show();
                        let _ = win.unminimize();
                        let _ = win.set_focus();
                    }
                    commands::push_log(
                        &app_handle,
                        &st,
                        "system",
                        "info",
                        format!("NetShield успешно обновлён до v{}", env!("CARGO_PKG_VERSION")),
                    )
                    .await;
                });
            }

            // Handle cold-start deep-link argument (e.g. opened from browser via happ://)
            if let Some(link) = std::env::args()
                .skip(1)
                .find(|a| commands::is_supported_deep_link(a))
            {
                let st = state.clone();
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                    commands::handle_deep_link_internal(&app_handle, &st, &link).await;
                });
            }

            // Handle elevated autostart launch & Zapret startup check
            let is_autostart = std::env::args().any(|a| a == "--autostart");
            let (autostart_enabled, startup_mode) = tauri::async_runtime::block_on(async {
                let d = state.data.lock().await;
                (d.settings.autostart, d.settings.zapret_startup_mode.clone())
            });
            if is_autostart {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }
            if autostart_enabled || startup_mode != models::ZapretStartupMode::Off {
                let _ = commands::apply_autostart(autostart_enabled, &startup_mode);
            }
            if is_autostart && startup_mode != models::ZapretStartupMode::Off {
                let st = state.clone();
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    commands::run_zapret_startup_check(app_handle, st, 5000).await;
                });
            }

            // Migrate/refresh Telegram WS Proxy autostart task & auto-heal if stopped
            if tgproxy::is_tg_autostart_enabled() {
                let _ = tgproxy::set_tg_autostart(true);
                if !tgproxy::is_tg_process_running() {
                    let st = state.clone();
                    let app_handle = app.handle().clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = commands::start_tg_internal(&app_handle, &st).await;
                    });
                }
            }
            let open_item = MenuItem::with_id(app, "open", "Открыть NetShield", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let toggle_vpn = MenuItem::with_id(app, "toggle_vpn", "Переключить VPN", true, None::<&str>)?;
            let toggle_zapret =
                MenuItem::with_id(app, "toggle_zapret", "Переключить Zapret", true, None::<&str>)?;
            let toggle_tg =
                MenuItem::with_id(app, "toggle_tg", "Переключить Telegram", true, None::<&str>)?;
            let clean_net =
                MenuItem::with_id(app, "clean_net", "Чистый интернет (выкл. всё)", true, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[
                    &open_item,
                    &sep1,
                    &toggle_vpn,
                    &toggle_zapret,
                    &toggle_tg,
                    &clean_net,
                    &sep2,
                    &quit_item,
                ],
            )?;

            let tray_state = state.clone();
            let mut builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("NetShield — VPN & Zapret")
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| {
                    let st = tray_state.clone();
                    match event.id.as_ref() {
                        "open" => {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.unminimize();
                                let _ = win.set_focus();
                            }
                        }
                        "toggle_vpn" => {
                            let app_handle = app.clone();
                            tauri::async_runtime::spawn(async move {
                                let running = st.xray_child.lock().await.is_some();
                                if running {
                                    commands::stop_vpn_internal(&app_handle, &st).await;
                                } else if let Err(e) =
                                    commands::start_vpn_internal(&app_handle, &st).await
                                {
                                    commands::push_log(&app_handle, &st, "vpn", "error", e).await;
                                }
                            });
                        }
                        "toggle_zapret" => {
                            let app_handle = app.clone();
                            tauri::async_runtime::spawn(async move {
                                let (_, svc_running, _) = zapret::query_zapret_service();
                                let local_running = st.winws_child.lock().await.is_some();
                                if svc_running || local_running {
                                    commands::stop_zapret_internal(&app_handle, &st).await;
                                } else if let Err(e) =
                                    commands::start_zapret_internal(&app_handle, &st, None).await
                                {
                                    commands::push_log(&app_handle, &st, "zapret", "error", e).await;
                                }
                            });
                        }
                        "toggle_tg" => {
                            let app_handle = app.clone();
                            tauri::async_runtime::spawn(async move {
                                if tgproxy::is_tg_process_running() {
                                    commands::stop_tg_internal(&app_handle, &st).await;
                                } else if let Err(e) =
                                    commands::start_tg_internal(&app_handle, &st).await
                                {
                                    commands::push_log(&app_handle, &st, "tg", "error", e).await;
                                }
                            });
                        }
                        "clean_net" => {
                            let app_handle = app.clone();
                            tauri::async_runtime::spawn(async move {
                                commands::clean_internet_internal(&app_handle, &st).await;
                            });
                        }
                        "quit" => {
                            let app_handle = app.clone();
                            tauri::async_runtime::spawn(async move {
                                commands::shutdown_all(&app_handle, &st).await;
                                app_handle.exit(0);
                            });
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                builder = builder.icon(icon);
            }
            let _ = builder.build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Arc<AppState>>().inner().clone();
                let close_to_tray = tauri::async_runtime::block_on(async {
                    state.data.lock().await.settings.close_to_tray
                });
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    let app_handle = window.app_handle().clone();
                    tauri::async_runtime::block_on(async {
                        commands::shutdown_all(&app_handle, &state).await;
                    });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_data,
            commands::get_runtime_status,
            commands::clean_internet,
            commands::add_subscription,
            commands::refresh_subscription,
            commands::delete_subscription,
            commands::add_servers_from_text,
            commands::delete_server,
            commands::select_server,
            commands::ping_server,
            commands::ping_all_servers,
            commands::set_vpn_mode,
            commands::start_vpn,
            commands::stop_vpn,
            commands::get_generated_configs,
            commands::save_routing,
            commands::save_split_tunnel,
            commands::save_settings,
            commands::list_zapret_strategies,
            commands::select_zapret_strategy,
            commands::start_zapret,
            commands::stop_zapret,
            commands::get_zapret_game_filter,
            commands::set_zapret_game_filter,
            commands::get_zapret_ipset_mode,
            commands::set_zapret_ipset_mode,
            commands::read_zapret_user_list,
            commands::write_zapret_user_list,
            commands::install_zapret_service,
            commands::remove_zapret_service,
            commands::test_zapret_connectivity,
            commands::open_zapret_ps_test,
            commands::get_zapret_youtube_ws,
            commands::set_zapret_youtube_ws,
            commands::check_zapret_update,
            commands::update_zapret_from_github,
            commands::update_zapret_from_folder,
            commands::start_zapret_benchmark,
            commands::cancel_zapret_benchmark,
            commands::get_zapret_benchmark_state,
            commands::get_startup_toast_state,
            commands::close_startup_toast,
            commands::open_main_window_tab,
            commands::trigger_zapret_startup_check,
            commands::start_zapret_fast_autopick,
            commands::check_app_update,
            commands::install_app_update,
            commands::set_hotkeys_paused,
            commands::get_tg_config,
            commands::save_tg_config,
            commands::generate_tg_secret,
            commands::start_tg_proxy,
            commands::stop_tg_proxy,
            commands::open_tg_in_telegram,
            commands::check_tg_update,
            commands::update_tg_from_github,
            commands::get_logs,
            commands::clear_logs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running NetShield");
}
