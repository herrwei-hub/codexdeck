pub mod commands;
pub mod models;
pub mod modules;
mod window_size;

use std::sync::OnceLock;
use tauri::{Emitter, Manager};

static APP_HANDLE: OnceLock<tauri::AppHandle> = OnceLock::new();

pub fn app_handle() -> Option<&'static tauri::AppHandle> {
    APP_HANDLE.get()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();
    if cfg!(any(windows, target_os = "linux")) {
        if let Some(main) = context.config_mut().app.windows.iter_mut().find(|w| w.label == "main") {
            main.decorations = false;
        }
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            modules::tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(window_size::LastSize::default())
        .setup(|app| {
            let _ = APP_HANDLE.set(app.handle().clone());
            if let Some(window) = app.get_webview_window("main") {
                window_size::restore(&window);
                window.show()?;
            }
            modules::tray::setup(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let tauri::WindowEvent::Resized(size) = event {
                window.state::<window_size::LastSize>().record(window, *size);
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                window.state::<window_size::LastSize>().save();
                match modules::config::load().close_behavior.as_str() {
                    "ask" => {
                        api.prevent_close();
                        let _ = window.app_handle().emit("codex:close-request", ());
                    }
                    "tray" => {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    _ => window.app_handle().exit(0),
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_accounts,
            commands::get_current_account,
            commands::switch_account,
            commands::add_account_with_token,
            commands::add_account_with_api_key,
            commands::import_auth_json,
            commands::import_from_local,
            commands::export_accounts,
            commands::update_account,
            commands::delete_account,
            commands::refresh_quota,
            commands::refresh_all_quotas,
            commands::oauth_start,
            commands::oauth_cancel,
            commands::get_config,
            commands::save_config,
            window_size::restore_default_window_size,
            commands::resolve_close,
            commands::get_storage_info,
            commands::open_data_folder,
            commands::restart_codex,
            commands::stop_codex,
        ])
        .build(context)
        .expect("error while building CodexDeck")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<window_size::LastSize>().save();
            }
        });
}
