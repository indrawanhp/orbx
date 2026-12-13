mod poller;
mod providers;

use std::sync::Arc;


#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let store = Arc::new(poller::Store::new(vec![Arc::new(providers::claude::ClaudeProvider::new())]));
    tauri::Builder::default()
        .manage(store.clone())
        .invoke_handler(tauri::generate_handler![poller::get_usage, poller::refresh_usage])
        .setup(move |app| {
            poller::spawn(app.handle().clone(), store.clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running ORBX");
}
