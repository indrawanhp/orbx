//! The flyout window: placement next to its anchor (widget or tray icon), toggling, auto-fit height.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;

use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition};

use crate::taskbar::{flyout_rect, Rect};

/// A click on the widget while the flyout is open first blurs (hides) it, then toggles: ignore that second step.
const IGNORE_TOGGLE_MS: i64 = 400;
/// Opening from the tray overflow popup: that popup closes and grabs focus right after we show,
/// which would blur-hide us instantly. Ignore blurs this soon after showing, then take focus back.
const IGNORE_BLUR_MS: i64 = 300;

#[derive(Default)]
pub struct FlyoutState {
    anchor: Mutex<Option<Rect>>,
    last_blur_hide_ms: AtomicI64,
    last_show_ms: AtomicI64,
}

pub fn should_ignore_blur(last_show_ms: Option<i64>, now_ms: i64) -> bool {
    last_show_ms.is_some_and(|t| now_ms - t < IGNORE_BLUR_MS)
}

pub fn should_ignore_toggle(last_blur_hide_ms: Option<i64>, now_ms: i64) -> bool {
    last_blur_hide_ms.is_some_and(|t| now_ms - t < IGNORE_TOGGLE_MS)
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn on_blur(app: &AppHandle) {
    let shown = app.state::<FlyoutState>().last_show_ms.load(Ordering::Relaxed);
    if should_ignore_blur((shown != 0).then_some(shown), now_ms()) {
        return;
    }
    if let Some(f) = app.get_webview_window("flyout") {
        let _ = f.hide();
        app.state::<FlyoutState>().last_blur_hide_ms.store(now_ms(), Ordering::Relaxed);
    }
}

fn place(app: &AppHandle, anchor: Rect) -> Result<(), String> {
    let flyout = app.get_webview_window("flyout").ok_or("no flyout window")?;
    let size = flyout.outer_size().map_err(|e| e.to_string())?;
    let work = app
        .monitor_from_point(((anchor.left + anchor.right) / 2) as f64, ((anchor.top + anchor.bottom) / 2) as f64)
        .ok()
        .flatten()
        .map_or(anchor, |m| {
            let a = m.work_area();
            Rect { left: a.position.x, top: a.position.y, right: a.position.x + a.size.width as i32, bottom: a.position.y + a.size.height as i32 }
        });
    let r = flyout_rect(anchor, work, (size.width as i32, size.height as i32));
    flyout.set_position(PhysicalPosition::new(r.left, r.top)).map_err(|e| e.to_string())
}

pub fn toggle(app: &AppHandle, anchor: Rect) -> Result<(), String> {
    let flyout = app.get_webview_window("flyout").ok_or("no flyout window")?;
    if flyout.is_visible().unwrap_or(false) {
        return flyout.hide().map_err(|e| e.to_string());
    }
    let last = app.state::<FlyoutState>().last_blur_hide_ms.load(Ordering::Relaxed);
    if should_ignore_toggle((last != 0).then_some(last), now_ms()) {
        return Ok(());
    }
    *app.state::<FlyoutState>().anchor.lock().unwrap() = Some(anchor);
    place(app, anchor)?;
    app.state::<FlyoutState>().last_show_ms.store(now_ms(), Ordering::Relaxed);
    flyout.show().map_err(|e| e.to_string())?;
    let _ = flyout.set_focus();
    // Take focus back once whatever popup we were opened from has finished closing.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let _ = flyout.set_focus();
    });
    Ok(())
}

/// Opened from the docked widget: anchor to the widget's rectangle.
#[tauri::command]
pub fn toggle_flyout(app: AppHandle) -> Result<(), String> {
    let widget = app.get_webview_window("widget").ok_or("no widget window")?;
    let p = widget.outer_position().map_err(|e| e.to_string())?;
    let s = widget.outer_size().map_err(|e| e.to_string())?;
    toggle(&app, Rect { left: p.x, top: p.y, right: p.x + s.width as i32, bottom: p.y + s.height as i32 })
}

/// The page reports its content height so the window hugs the card (no floating gap).
#[tauri::command]
pub fn fit_flyout(app: AppHandle, height: f64) -> Result<(), String> {
    let flyout = app.get_webview_window("flyout").ok_or("no flyout window")?;
    flyout.set_size(LogicalSize::new(340.0, height.clamp(80.0, 700.0))).map_err(|e| e.to_string())?;
    let anchor = *app.state::<FlyoutState>().anchor.lock().unwrap();
    if let (Some(a), true) = (anchor, flyout.is_visible().unwrap_or(false)) {
        place(&app, a)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_right_after_showing_is_ignored_but_later_blur_hides() {
        assert!(should_ignore_blur(Some(1_000), 1_100));
        assert!(!should_ignore_blur(Some(1_000), 1_400));
        assert!(!should_ignore_blur(None, 1_000));
    }

    #[test]
    fn click_right_after_a_blur_hide_is_ignored() {
        assert!(should_ignore_toggle(Some(1_000), 1_200));
        assert!(!should_ignore_toggle(Some(1_000), 1_500));
        assert!(!should_ignore_toggle(None, 1_000));
    }
}
