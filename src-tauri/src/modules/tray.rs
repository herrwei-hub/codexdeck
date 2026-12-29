//! System tray icon and menu for CodexDeck.

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Runtime,
};

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        if window.is_minimized().unwrap_or(false) {
            let _ = window.unminimize();
        }
        let _ = window.set_focus();
    }
}

pub fn hide_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

pub fn setup<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let show_item = MenuItem::with_id(app, "show", "显示 CodexDeck", true, None::<&str>)
        .map_err(|e| format!("创建托盘菜单失败: {e}"))?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 CodexDeck", true, None::<&str>)
        .map_err(|e| format!("创建托盘菜单失败: {e}"))?;
    let menu = Menu::new(app).map_err(|e| format!("创建托盘菜单失败: {e}"))?;
    menu.append(&show_item)
        .and_then(|_| menu.append(&PredefinedMenuItem::separator(app)?))
        .and_then(|_| menu.append(&quit_item))
        .map_err(|e| format!("装配托盘菜单失败: {e}"))?;

    let icon = app
        .default_window_icon()
        .ok_or_else(|| "未找到默认窗口图标".to_string())?
        .clone();

    let tray = TrayIconBuilder::with_id("codexdeck-tray")
        .icon(icon)
        .tooltip("CodexDeck")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    if window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false) {
                        let _ = window.hide();
                    } else {
                        show_main_window(app);
                    }
                }
            }
        })
        .build(app)
        .map_err(|e| format!("创建系统托盘失败: {e}"))?;

    app.manage(tray);
    Ok(())
}
