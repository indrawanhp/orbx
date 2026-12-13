//! Docks the widget onto the native Windows taskbar, next to the notification area.
//! The taskbar itself is untouched: no appbar is registered and no space is reserved.

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};

const GAP: i32 = 8;
const NO_TRAY_OFFSET: i32 = 300;
const HIDDEN_THICKNESS: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

impl Edge {
    fn vertical(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

/// Where the widget sits (physical px): beside the tray on a horizontal taskbar, above it on a vertical one.
pub fn widget_rect(taskbar: Rect, edge: Edge, tray: Option<Rect>, size: (i32, i32)) -> Rect {
    let (w, h) = size;
    if edge.vertical() {
        let bottom = tray.map_or(taskbar.bottom - NO_TRAY_OFFSET, |t| t.top - GAP);
        let left = taskbar.left + (taskbar.width() - w) / 2;
        Rect { left, top: bottom - h, right: left + w, bottom }
    } else {
        let right = tray.map_or(taskbar.right - NO_TRAY_OFFSET, |t| t.left - GAP);
        let top = taskbar.top + (taskbar.height() - h) / 2;
        Rect { left: right - w, top, right, bottom: top + h }
    }
}

/// Flyout placement: above the widget if it fits in the work area, else below; kept inside the work area.
pub fn flyout_rect(widget: Rect, work_area: Rect, size: (i32, i32)) -> Rect {
    let (w, h) = size;
    let left = (widget.right - w).clamp(work_area.left, (work_area.right - w).max(work_area.left));
    let above = widget.top - GAP - h;
    let top = if above >= work_area.top { above } else { (widget.bottom + GAP).min(work_area.bottom - h) };
    Rect { left, top, right: left + w, bottom: top + h }
}

/// An auto-hidden taskbar leaves only a thin strip on screen.
pub fn is_hidden(taskbar: Rect) -> bool {
    taskbar.width().min(taskbar.height()) < HIDDEN_THICKNESS
}

#[cfg(windows)]
fn read_taskbar() -> Option<(Rect, Edge, Option<Rect>)> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETTASKBARPOS, APPBARDATA};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, GetWindowRect};

    let to_rect = |r: RECT| Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    unsafe {
        let mut abd = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        if SHAppBarMessage(ABM_GETTASKBARPOS, &mut abd) == 0 {
            return None;
        }
        let edge = match abd.uEdge {
            0 => Edge::Left,
            1 => Edge::Top,
            2 => Edge::Right,
            _ => Edge::Bottom,
        };
        let tray = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null())
            .ok()
            .and_then(|tb| FindWindowExW(Some(tb), None, w!("TrayNotifyWnd"), PCWSTR::null()).ok())
            .and_then(|h| {
                let mut r = RECT::default();
                GetWindowRect(h, &mut r).ok().map(|_| to_rect(r))
            })
            .filter(|t| t.width() > 0 && t.height() > 0);
        Some((to_rect(abd.rc), edge, tray))
    }
}

#[cfg(not(windows))]
fn read_taskbar() -> Option<(Rect, Edge, Option<Rect>)> {
    None
}

type Key = (Rect, Edge, Option<Rect>, u64);

/// One docking pass. Re-places the widget only when `last` differs from the current inputs.
fn dock_once(app: &AppHandle, last: Option<Key>) -> Option<Key> {
    let widget = app.get_webview_window("widget")?;
    let (tb, edge, tray) = read_taskbar()?;
    let (cx, cy) = ((tb.left + tb.right) / 2, (tb.top + tb.bottom) / 2);
    let scale = app.monitor_from_point(cx as f64, cy as f64).ok().flatten().map_or(1.0, |m| m.scale_factor());
    let key = (tb, edge, tray, scale.to_bits());
    if is_hidden(tb) {
        if last != Some(key) {
            let _ = widget.hide();
        }
        return Some(key);
    }
    if last != Some(key) {
        let vertical = edge.vertical();
        let logical = if vertical { (40.0, 40.0) } else { (124.0, 44.0) };
        let w = ((logical.0 * scale).round() as i32).min(if vertical { tb.width() } else { i32::MAX });
        let h = ((logical.1 * scale).round() as i32).min(if vertical { i32::MAX } else { tb.height() });
        let r = widget_rect(tb, edge, tray, (w, h));
        let _ = widget.set_size(PhysicalSize::new(r.width() as u32, r.height() as u32));
        let _ = widget.set_position(PhysicalPosition::new(r.left, r.top));
        let _ = widget.show();
    }
    // The taskbar raises itself when clicked; keep the widget above it.
    let _ = widget.set_always_on_top(true);
    Some(key)
}

/// Dock now, then re-check every 2 s (display/DPI change, taskbar moved, auto-hide, Explorer restart).
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last = None;
        loop {
            last = dock_once(&app, last);
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: fn(i32, i32, i32, i32) -> Rect = |l, t, r, b| Rect { left: l, top: t, right: r, bottom: b };

    #[test]
    fn bottom_taskbar_puts_widget_left_of_tray_centered_vertically() {
        let w = widget_rect(R(0, 1040, 1920, 1080), Edge::Bottom, Some(R(1600, 1040, 1920, 1080)), (160, 30));
        assert_eq!(w, R(1432, 1045, 1592, 1075));
    }

    #[test]
    fn top_taskbar_uses_the_same_horizontal_rule() {
        let w = widget_rect(R(0, 0, 1920, 40), Edge::Top, Some(R(1600, 0, 1920, 40)), (160, 40));
        assert_eq!(w, R(1432, 0, 1592, 40));
    }

    #[test]
    fn vertical_taskbar_puts_widget_above_tray_centered_horizontally() {
        let w = widget_rect(R(0, 0, 48, 1080), Edge::Left, Some(R(0, 900, 48, 1080)), (40, 40));
        assert_eq!(w, R(4, 852, 44, 892));
        let w = widget_rect(R(1872, 0, 1920, 1080), Edge::Right, Some(R(1872, 900, 1920, 1080)), (40, 40));
        assert_eq!(w, R(1876, 852, 1916, 892));
    }

    #[test]
    fn without_tray_rect_anchors_300px_from_the_taskbar_end() {
        let w = widget_rect(R(0, 1040, 1920, 1080), Edge::Bottom, None, (160, 40));
        assert_eq!(w.right, 1620);
        let w = widget_rect(R(0, 0, 48, 1080), Edge::Left, None, (40, 40));
        assert_eq!(w.bottom, 780);
    }

    #[test]
    fn flyout_opens_above_a_bottom_widget_right_aligned() {
        let f = flyout_rect(R(1432, 1045, 1592, 1075), R(0, 0, 1920, 1040), (340, 380));
        assert_eq!(f, R(1252, 657, 1592, 1037));
    }

    #[test]
    fn flyout_opens_below_a_top_widget() {
        let f = flyout_rect(R(1432, 0, 1592, 40), R(0, 40, 1920, 1080), (340, 380));
        assert_eq!(f.top, 48);
    }

    #[test]
    fn flyout_is_clamped_inside_a_monitor_with_negative_coordinates() {
        // Second monitor to the left of the primary: x runs from -1920 to 0.
        let f = flyout_rect(R(-1900, 1045, -1740, 1075), R(-1920, 0, 0, 1040), (340, 380));
        assert_eq!(f.left, -1920);
        assert_eq!(f.right, -1580);
    }

    #[test]
    fn thin_taskbar_strip_counts_as_auto_hidden() {
        assert!(is_hidden(R(0, 1078, 1920, 1080)));
        assert!(!is_hidden(R(0, 1040, 1920, 1080)));
    }
}
