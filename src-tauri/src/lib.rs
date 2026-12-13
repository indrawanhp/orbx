mod poller;
mod providers;

use std::sync::Arc;

use tauri::{Manager, PhysicalPosition, WindowEvent};

/// Show the flyout above the widget (or hide it if already visible).
#[tauri::command]
fn toggle_flyout(app: tauri::AppHandle) -> Result<(), String> {
    let flyout = app.get_webview_window("flyout").ok_or("no flyout window")?;
    if flyout.is_visible().unwrap_or(false) {
        return flyout.hide().map_err(|e| e.to_string());
    }
    if let Some(widget) = app.get_webview_window("widget") {
        let wp = widget.outer_position().map_err(|e| e.to_string())?;
        let ws = widget.outer_size().map_err(|e| e.to_string())?;
        let fs = flyout.outer_size().map_err(|e| e.to_string())?;
        let x = wp.x + ws.width as i32 - fs.width as i32;
        let y = wp.y - fs.height as i32 - 8;
        flyout.set_position(PhysicalPosition::new(x, y.max(0))).map_err(|e| e.to_string())?;
    }
    flyout.show().map_err(|e| e.to_string())?;
    flyout.set_focus().map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let store = Arc::new(poller::Store::new(vec![Arc::new(providers::claude::ClaudeProvider::new())]));
    tauri::Builder::default()
        .manage(store.clone())
        .invoke_handler(tauri::generate_handler![poller::get_usage, poller::refresh_usage, toggle_flyout])
        .on_window_event(|window, event| {
            if window.label() == "flyout" {
                if let WindowEvent::Focused(false) = event {
                    let _ = window.hide();
                }
            }
        })
        .setup(move |app| {
            poller::spawn(app.handle().clone(), store.clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running ORBX");
}
