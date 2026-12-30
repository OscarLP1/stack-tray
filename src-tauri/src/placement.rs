use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

pub const MAIN_WIDTH: f64 = 424.0;
pub const MAIN_HEIGHT: f64 = 632.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlacementMode {
    #[default]
    Tray,
    BottomPill,
    RightEdge,
    TopNotchRight,
    TopNotchCenter,
}

impl PlacementMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Tray => "tray",
            Self::BottomPill => "bottom_pill",
            Self::RightEdge => "right_edge",
            Self::TopNotchRight => "top_notch_right",
            Self::TopNotchCenter => "top_notch_center",
        }
    }

    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s.trim() {
            "tray" => Some(Self::Tray),
            "bottom_pill" => Some(Self::BottomPill),
            "right_edge" => Some(Self::RightEdge),
            "top_notch_right" => Some(Self::TopNotchRight),
            "top_notch_center" => Some(Self::TopNotchCenter),
            _ => None,
        }
    }

    pub fn all() -> &'static [PlacementMode] {
        &[
            Self::Tray,
            Self::BottomPill,
            Self::RightEdge,
            Self::TopNotchRight,
            Self::TopNotchCenter,
        ]
    }

    pub fn menu_id(&self) -> &'static str {
        match self {
            Self::Tray => "mode_tray",
            Self::BottomPill => "mode_bottom_pill",
            Self::RightEdge => "mode_right_edge",
            Self::TopNotchRight => "mode_top_notch_right",
            Self::TopNotchCenter => "mode_top_notch_center",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Tray => "System Tray Only (Default)",
            Self::BottomPill => "Bottom-Right Mini Pill",
            Self::RightEdge => "Right Edge Slide-Over",
            Self::TopNotchRight => "Top Notch (Right of Center)",
            Self::TopNotchCenter => "Top Notch (Center)",
        }
    }

    pub fn from_menu_id(id: &str) -> Option<Self> {
        match id {
            "mode_tray" => Some(Self::Tray),
            "mode_bottom_pill" => Some(Self::BottomPill),
            "mode_right_edge" => Some(Self::RightEdge),
            "mode_top_notch_right" => Some(Self::TopNotchRight),
            "mode_top_notch_center" => Some(Self::TopNotchCenter),
            _ => None,
        }
    }
}

fn config_file_path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_config_dir().ok()?;
    Some(dir.join("placement.txt"))
}

pub fn load_saved_mode(app: &AppHandle) -> PlacementMode {
    config_file_path(app)
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|raw| PlacementMode::from_str_opt(&raw))
        .unwrap_or(PlacementMode::Tray)
}

pub fn save_mode(app: &AppHandle, mode: PlacementMode) {
    if let Some(path) = config_file_path(app) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, mode.as_str());
    }
}

struct ScreenRect {
    work_x: f64,
    work_y: f64,
    work_w: f64,
    work_h: f64,
}

fn primary_logical_screen(app: &AppHandle) -> ScreenRect {
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let scale = monitor.scale_factor().max(0.5);
        let wa = monitor.work_area();
        let work_w = wa.size.width as f64 / scale;
        let work_h = wa.size.height as f64 / scale;
        if work_w > 100.0 && work_h > 100.0 {
            return ScreenRect {
                work_x: wa.position.x as f64 / scale,
                work_y: wa.position.y as f64 / scale,
                work_w,
                work_h,
            };
        }
        let pos = monitor.position();
        let size = monitor.size();
        return ScreenRect {
            work_x: pos.x as f64 / scale,
            work_y: pos.y as f64 / scale,
            work_w: size.width as f64 / scale,
            work_h: size.height as f64 / scale,
        };
    }
    ScreenRect {
        work_x: 0.0,
        work_y: 0.0,
        work_w: 1920.0,
        work_h: 1040.0,
    }
}

fn clamp_pos(x: f64, y: f64, w: f64, h: f64, screen: &ScreenRect, margin: f64) -> (f64, f64) {
    let min_x = screen.work_x + margin;
    let max_x = (screen.work_x + screen.work_w - w - margin).max(min_x);
    let min_y = screen.work_y + margin;
    let max_y = (screen.work_y + screen.work_h - h - margin).max(min_y);
    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

fn ensure_dock_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(existing) = app.get_webview_window("dock") {
        return Some(existing);
    }
    let dock =
        WebviewWindowBuilder::new(app, "dock", WebviewUrl::App("index.html?view=dock".into()))
            .title("StackTray Dock")
            .inner_size(244.0, 42.0)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .shadow(false)
            .focused(false)
            .visible(false)
            .build()
            .ok()?;

    let dock_clone = dock.clone();
    dock.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = dock_clone.hide();
        }
    });

    Some(dock)
}

/// Applies the selected placement mode to the companion dock window
/// and repositions the main popover if currently visible.
pub fn apply_placement_mode(app: &AppHandle, mode: PlacementMode) {
    save_mode(app, mode);

    let screen = primary_logical_screen(app);
    let main_was_visible = app
        .get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    // Protect `main` from transient blur events while creating/showing the dock companion window
    if main_was_visible {
        crate::mark_main_shown();
    }

    if mode == PlacementMode::Tray {
        if let Some(dock) = app.get_webview_window("dock") {
            let _ = dock.hide();
        }
    } else if let Some(dock) = ensure_dock_window(app) {
        let (w, h, x, y) = match mode {
            PlacementMode::BottomPill => {
                let w = 248.0;
                let h = 42.0;
                (
                    w,
                    h,
                    screen.work_x + screen.work_w - w - 16.0,
                    screen.work_y + screen.work_h - h - 14.0,
                )
            }
            PlacementMode::RightEdge => {
                let w = 30.0;
                let h = 92.0;
                (
                    w,
                    h,
                    screen.work_x + screen.work_w - w,
                    screen.work_y + (screen.work_h - h) / 2.0,
                )
            }
            PlacementMode::TopNotchRight => {
                let w = 216.0;
                let h = 32.0;
                // Offset 176px from right edge so it stays clear of window close/min/max controls
                (
                    w,
                    h,
                    screen.work_x + screen.work_w - w - 176.0,
                    screen.work_y,
                )
            }
            PlacementMode::TopNotchCenter => {
                let w = 220.0;
                let h = 32.0;
                (
                    w,
                    h,
                    screen.work_x + (screen.work_w - w) / 2.0,
                    screen.work_y,
                )
            }
            PlacementMode::Tray => unreachable!(),
        };

        let _ = dock.set_size(LogicalSize::new(w, h));
        let _ = dock.set_position(LogicalPosition::new(x, y));
        let _ = dock.show();
    }

    // Reposition main popover if visible so mode switch feels instant and keeps focus on main
    if main_was_visible {
        if let Some(main_win) = app.get_webview_window("main") {
            position_main_popover(app, &main_win, mode);
            crate::mark_main_shown();
            let _ = main_win.show();
            let _ = main_win.set_focus();
        }
    }

    let _ = app.emit("placement-mode-changed", mode);
}

/// Positions the main StackTray Liquid Glass popover cleanly inside the primary monitor's
/// visible work area relative to the active mode.
pub fn position_main_popover(app: &AppHandle, window: &WebviewWindow, mode: PlacementMode) {
    let screen = primary_logical_screen(app);

    let (raw_x, raw_y) = match mode {
        PlacementMode::Tray => {
            #[cfg(target_os = "macos")]
            {
                (
                    screen.work_x + screen.work_w - MAIN_WIDTH - 14.0,
                    screen.work_y + 12.0,
                )
            }
            #[cfg(not(target_os = "macos"))]
            {
                (
                    screen.work_x + screen.work_w - MAIN_WIDTH - 14.0,
                    screen.work_y + screen.work_h - MAIN_HEIGHT - 14.0,
                )
            }
        }
        PlacementMode::BottomPill => (
            screen.work_x + screen.work_w - MAIN_WIDTH - 16.0,
            screen.work_y + screen.work_h - MAIN_HEIGHT - 64.0,
        ),
        PlacementMode::RightEdge => (
            screen.work_x + screen.work_w - MAIN_WIDTH - 38.0,
            screen.work_y + (screen.work_h - MAIN_HEIGHT) / 2.0,
        ),
        PlacementMode::TopNotchRight => (
            screen.work_x + screen.work_w - MAIN_WIDTH - 72.0,
            screen.work_y + 40.0,
        ),
        PlacementMode::TopNotchCenter => (
            screen.work_x + (screen.work_w - MAIN_WIDTH) / 2.0,
            screen.work_y + 40.0,
        ),
    };

    let (x, y) = clamp_pos(raw_x, raw_y, MAIN_WIDTH, MAIN_HEIGHT, &screen, 8.0);
    let _ = window.set_position(LogicalPosition::new(x, y));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_window_inside_work_area_on_small_or_scaled_displays() {
        let screen = ScreenRect {
            work_x: 0.0,
            work_y: 28.0,
            work_w: 1536.0,
            work_h: 836.0,
        };
        let (x, y) = clamp_pos(1400.0, 900.0, MAIN_WIDTH, MAIN_HEIGHT, &screen, 8.0);
        assert!(x >= screen.work_x + 8.0);
        assert!(x + MAIN_WIDTH <= screen.work_x + screen.work_w - 8.0);
        assert!(y >= screen.work_y + 8.0);
        assert!(y + MAIN_HEIGHT <= screen.work_y + screen.work_h - 8.0);
    }
}
