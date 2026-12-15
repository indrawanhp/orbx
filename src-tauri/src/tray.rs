//! System tray icon: always reachable even if the docked widget is covered. Tooltip mirrors usage.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

use crate::poller::{ProviderUsage, Status};
use crate::taskbar::Rect;

const TRAY_ID: &str = "orbx";

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// One line per provider: "Claude: Session 11% | Weekly 6%".
pub fn tray_tooltip(list: &[ProviderUsage]) -> String {
    if list.is_empty() {
        return "ORBX".into();
    }
    list.iter()
        .map(|u| {
            let name = title_case(&u.provider);
            if u.status == Status::SignedOut {
                return format!("{name}: sign in to {}", crate::providers::sign_in_hint(&u.provider));
            }
            if u.tiers.is_empty() {
                return format!("{name}: no data");
            }
            let parts = u.tiers.iter().map(|t| format!("{} {}%", t.label, t.percent.round() as i64)).collect::<Vec<_>>().join(" | ");
            if u.status == Status::Stale { format!("{name}: {parts} (stale)") } else { format!("{name}: {parts}") }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

const ICON: u32 = 32;
const OK: [u8; 3] = [217, 98, 60];
const WARN: [u8; 3] = [245, 158, 11];
const CRIT: [u8; 3] = [239, 68, 68];
/// 3x5 pixel digits, one row per entry, bit 2 = left column.
const FONT: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// 32x32 RGBA tray icon: a rounded square (orange / amber / red by level) with the percent in white.
pub fn render_icon(percent: Option<u32>) -> Vec<u8> {
    let bg = match percent {
        Some(p) if p >= 95 => CRIT,
        Some(p) if p >= 80 => WARN,
        _ => OK,
    };
    let mut img = vec![0u8; (ICON * ICON * 4) as usize];
    let (r, n) = (7i32, ICON as i32);
    for y in 0..n {
        for x in 0..n {
            // Distance from the nearest corner-circle centre, only inside the corner squares.
            let cx = if x < r { r } else if x >= n - r { n - 1 - r } else { x };
            let cy = if y < r { r } else if y >= n - r { n - 1 - r } else { y };
            if (x - cx).pow(2) + (y - cy).pow(2) <= r * r {
                let i = ((y * n + x) * 4) as usize;
                img[i..i + 4].copy_from_slice(&[bg[0], bg[1], bg[2], 255]);
            }
        }
    }
    if let Some(p) = percent {
        let text = p.min(100).to_string();
        let count = text.len() as i32;
        let scale = ((30 - (count - 1)) / (3 * count)).clamp(1, 6);
        let width = count * 3 * scale + (count - 1);
        let (mut x0, y0) = ((n - width) / 2, (n - 5 * scale) / 2);
        for ch in text.bytes() {
            let glyph = FONT[(ch - b'0') as usize];
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..3 {
                    if bits & (4 >> col) != 0 {
                        for dy in 0..scale {
                            for dx in 0..scale {
                                let (x, y) = (x0 + col * scale + dx, y0 + row as i32 * scale + dy);
                                let i = ((y * n + x) * 4) as usize;
                                img[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                            }
                        }
                    }
                }
            }
            x0 += 3 * scale + 1;
        }
    }
    img
}

/// The percent the tray icon shows: the highest tier of the first provider that has data.
fn tray_percent(list: &[ProviderUsage]) -> Option<u32> {
    list.iter()
        .find(|u| u.status != Status::SignedOut && !u.tiers.is_empty())
        .and_then(|u| u.tiers.iter().map(|t| t.percent).fold(None, |m: Option<f64>, p| Some(m.map_or(p, |m| m.max(p)))))
        .map(|p| p.round().clamp(0.0, 100.0) as u32)
}

pub fn update(app: &AppHandle, list: &[ProviderUsage]) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(tray_tooltip(list)));
        let _ = tray.set_icon(Some(tauri::image::Image::new_owned(render_icon(tray_percent(list)), ICON, ICON)));
    }
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle_widget", "Show / hide taskbar widget (may get covered)", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit ORBX", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &quit])?;
    let mut b = TrayIconBuilder::with_id(TRAY_ID).tooltip("ORBX").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.on_menu_event(|app, event| match event.id.as_ref() {
        "quit" => app.exit(0),
        "toggle_widget" => {
            crate::taskbar::toggle_widget();
        }
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } = event {
            let p = rect.position.to_physical::<i32>(1.0);
            let s = rect.size.to_physical::<u32>(1.0);
            let anchor = Rect { left: p.x, top: p.y, right: p.x + s.width as i32, bottom: p.y + s.height as i32 };
            let _ = crate::flyout::toggle(tray.app_handle(), anchor);
        }
    })
    .build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poller::{ProviderUsage, Status};
    use crate::providers::UsageTier;

    fn tier(label: &str, p: f64) -> UsageTier {
        UsageTier { id: label.to_lowercase(), label: label.into(), percent: p, resets_at: None, window_seconds: None, detail: None }
    }
    fn usage(status: Status, tiers: Vec<UsageTier>) -> ProviderUsage {
        ProviderUsage { provider: "claude".into(), status, tiers, plan: None, fetched_at: None, message: None }
    }

    #[test]
    fn tooltip_signed_out_names_the_provider() {
        let mut u = usage(Status::SignedOut, vec![]);
        u.provider = "kiro".into();
        assert_eq!(tray_tooltip(&[u]), "Kiro: sign in to Kiro");
    }

    #[test]
    fn tooltip_lists_each_tier() {
        let t = tray_tooltip(&[usage(Status::Ok, vec![tier("Session", 11.4), tier("Weekly", 6.0)])]);
        assert_eq!(t, "Claude: Session 11% | Weekly 6%");
    }

    #[test]
    fn tooltip_marks_stale_data() {
        let t = tray_tooltip(&[usage(Status::Stale, vec![tier("Session", 40.0)])]);
        assert_eq!(t, "Claude: Session 40% (stale)");
    }

    #[test]
    fn tooltip_tells_signed_out_users_what_to_do() {
        assert_eq!(tray_tooltip(&[usage(Status::SignedOut, vec![])]), "Claude: sign in to Claude Code");
    }

    #[test]
    fn tooltip_with_no_data_is_just_the_app_name() {
        assert_eq!(tray_tooltip(&[]), "ORBX");
        assert_eq!(tray_tooltip(&[usage(Status::Error, vec![])]), "Claude: no data");
    }
}

#[cfg(test)]
mod icon_tests {
    use super::*;

    const W: u32 = 32;
    fn px(img: &[u8], x: u32, y: u32) -> [u8; 4] {
        let i = ((y * W + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    }
    fn white(img: &[u8]) -> usize {
        img.chunks(4).filter(|p| p[0] == 255 && p[1] == 255 && p[2] == 255 && p[3] == 255).count()
    }

    #[test]
    fn icon_is_32x32_rgba() {
        assert_eq!(render_icon(Some(72)).len(), (W * W * 4) as usize);
    }

    #[test]
    fn digits_are_drawn_in_white_and_none_draws_none() {
        assert!(white(&render_icon(Some(72))) > 40);
        assert_eq!(white(&render_icon(None)), 0);
    }

    #[test]
    fn background_color_follows_the_alert_level() {
        assert_eq!(px(&render_icon(Some(42)), 1, 16), [217, 98, 60, 255]);
        assert_eq!(px(&render_icon(Some(85)), 1, 16), [245, 158, 11, 255]);
        assert_eq!(px(&render_icon(Some(96)), 1, 16), [239, 68, 68, 255]);
    }

    #[test]
    fn corners_are_transparent_for_a_rounded_square() {
        assert_eq!(px(&render_icon(Some(42)), 0, 0)[3], 0);
    }

    #[test]
    fn three_digits_fit_inside_the_icon_with_a_margin() {
        let img = render_icon(Some(100));
        assert!(white(&img) > 30);
        for y in 0..W {
            assert_ne!(px(&img, 0, y), [255, 255, 255, 255]);
            assert_ne!(px(&img, W - 1, y), [255, 255, 255, 255]);
        }
        for x in 0..W {
            assert_ne!(px(&img, x, 0), [255, 255, 255, 255]);
            assert_ne!(px(&img, x, W - 1), [255, 255, 255, 255]);
        }
    }
}
