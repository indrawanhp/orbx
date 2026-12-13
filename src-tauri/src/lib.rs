mod alerts;
mod poller;
mod providers;
mod taskbar;

use std::sync::Arc;

use taskbar::{flyout_rect, Rect};
use tauri::{Manager, PhysicalPosition, WindowEvent};

/// Show the flyout above the widget (or hide it if already visible).
#[tauri::command]
fn toggle_flyout(app: tauri::AppHandle) -> Result<(), String> {
    let flyout = app.get_webview_window("flyout").ok_or("no flyout window")?;
    if flyout.is_visible().unwrap_or(false) {
        return flyout.hide().map_err(|e| e.to_string());
    }
    if let Some(widget) = app.get_webview_window("widget") {
        let p = widget.outer_position().map_err(|e| e.to_string())?;
        let s = widget.outer_size().map_err(|e| e.to_string())?;
        let f = flyout.outer_size().map_err(|e| e.to_string())?;
        let wr = Rect { left: p.x, top: p.y, right: p.x + s.width as i32, bottom: p.y + s.height as i32 };
        let work = match widget.current_monitor().map_err(|e| e.to_string())? {
            Some(m) => {
                let a = m.work_area();
                Rect { left: a.position.x, top: a.position.y, right: a.position.x + a.size.width as i32, bottom: a.position.y + a.size.height as i32 }
            }
            None => wr,
        };
        let r = flyout_rect(wr, work, (f.width as i32, f.height as i32));
        flyout.set_position(PhysicalPosition::new(r.left, r.top)).map_err(|e| e.to_string())?;
    }
    flyout.show().map_err(|e| e.to_string())?;
    flyout.set_focus().map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let store = Arc::new(poller::Store::new(vec![Arc::new(providers::claude::ClaudeProvider::new())]));
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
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
            taskbar::start(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running ORBX");
}
