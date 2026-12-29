use crate::modules::{config, paths};
use codexdeck_base::modules::atomic_write;
use std::sync::Mutex;
use tauri::{LogicalSize, Manager, PhysicalSize, WebviewWindow, Window};

// Keep resize events in memory. Closing the window or quitting from the tray
// flushes the last normal size independently of the settings form.
#[derive(Default)]
pub struct LastSize(Mutex<Option<LogicalSize<u32>>>);

impl LastSize {
    pub fn record(&self, window: &Window, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0
            || window.is_minimized().unwrap_or(true)
            || window.is_maximized().unwrap_or(true)
            || window.is_fullscreen().unwrap_or(true)
        {
            return;
        }
        if let Ok(scale) = window.scale_factor() {
            *self.0.lock().unwrap() = Some(size.to_logical(scale));
        }
    }

    pub fn save(&self) {
        let mut pending = self.0.lock().unwrap();
        let Some(size) = *pending else { return };
        let Ok(dir) = paths::data_dir() else { return };
        let json = serde_json::json!({"width": size.width, "height": size.height});
        if atomic_write::write_string_atomic(&dir.join("window-size.json"), &json.to_string()).is_ok() {
            *pending = None;
        }
    }
}

pub fn restore(window: &WebviewWindow) {
    let Ok(dir) = paths::data_dir() else { return };
    let Ok(bytes) = std::fs::read(dir.join("window-size.json")) else { return };
    let Ok(saved) = serde_json::from_slice::<LogicalSize<u32>>(&bytes) else { return };
    let _ = apply_size(window, saved);
}

#[tauri::command]
pub async fn restore_default_window_size(window: WebviewWindow) -> Result<(), String> {
    let size = match config::load().default_window_size {
        Some(size) => size,
        None => {
            let main = window.config().app.windows.iter()
                .find(|w| w.label == window.label())
                .ok_or("Missing window configuration")?;
            LogicalSize::new(main.width as u32, main.height as u32)
        }
    };
    if window.is_maximized().map_err(|e| e.to_string())? {
        window.unmaximize().map_err(|e| e.to_string())?;
    }
    apply_size(&window, size).map_err(|e| e.to_string())
}

fn apply_size(window: &WebviewWindow, saved: LogicalSize<u32>) -> tauri::Result<()> {
    if saved.width == 0 || saved.height == 0 {
        return Ok(());
    }
    let Some(monitor) = window.current_monitor()? else { return window.set_size(saved) };
    let scale = monitor.scale_factor();
    let area = monitor.work_area().size;
    let (outer, inner) = (window.outer_size()?, window.inner_size()?);
    let available = PhysicalSize::new(
        area.width.saturating_sub(outer.width.saturating_sub(inner.width)),
        area.height.saturating_sub(outer.height.saturating_sub(inner.height)),
    ).to_logical::<u32>(scale);
    // Tauri also enforces the minimum dimensions from tauri.conf.json.
    let size = LogicalSize::new(saved.width.min(available.width), saved.height.min(available.height));
    window.set_size(size)?;
    window.center()
}
