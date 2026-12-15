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
    let store = Arc::new(poller::Store::new(vec![Arc::new(providers::claude::ClaudeProvider::new()), Arc::new(providers::kiro::KiroProvider::new())]));
    tauri::Builder::default()
        // A second launch is ignored: the tray icon is already there, and showing the widget here
        // would pop it up undocked in the middle of the screen when the taskbar widget is off.
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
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
            // Run at login (installed builds only, so `tauri dev` doesn't register the debug exe).
            #[cfg(not(debug_assertions))]
            {
                use tauri_plugin_autostart::ManagerExt;
                let launcher = app.autolaunch();
                if !launcher.is_enabled().unwrap_or(false) {
                    let _ = launcher.enable();
                }
            }
            tray::setup(app.handle())?;
            poller::spawn(app.handle().clone(), store.clone());
            taskbar::start(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running ORBX");
}
