mod alerts;
mod flyout;
mod poller;
mod providers;
mod taskbar;
mod tray;

use std::sync::Arc;

use tauri::{Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let store = Arc::new(poller::Store::new(vec![Arc::new(providers::claude::ClaudeProvider::new())]));
    tauri::Builder::default()
        // A second launch just focuses the first instead of creating a second widget and poller.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("widget") {
                let _ = w.show();
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .manage(store.clone())
        .manage(flyout::FlyoutState::default())
        .invoke_handler(tauri::generate_handler![poller::get_usage, poller::refresh_usage, flyout::toggle_flyout, flyout::fit_flyout])
        .on_window_event(|window, event| {
            if window.label() == "flyout" {
                if let WindowEvent::Focused(false) = event {
                    flyout::on_blur(window.app_handle());
                }
            }
        })
        .setup(move |app| {
            tray::setup(app.handle())?;
            poller::spawn(app.handle().clone(), store.clone());
            taskbar::start(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running ORBX");
}
