use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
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
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn primary_logical_screen(app: &AppHandle) -> ScreenRect {
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let scale = monitor.scale_factor();
        let pos = monitor.position();
        let size = monitor.size();
        return ScreenRect {
            x: pos.x as f64 / scale,
            y: pos.y as f64 / scale,
            w: size.width as f64 / scale,
            h: size.height as f64 / scale,
        };
    }
    ScreenRect {
        x: 0.0,
        y: 0.0,
        w: 1920.0,
        h: 1080.0,
    }
}

fn ensure_dock_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(existing) = app.get_webview_window("dock") {
        return Some(existing);
    }
    WebviewWindowBuilder::new(app, "dock", WebviewUrl::App("index.html?view=dock".into()))
        .title("StackTray Dock")
        .inner_size(244.0, 42.0)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .build()
        .ok()
}

/// Applies the selected placement mode to the companion dock window
/// and repositions the main popover if currently visible.
pub fn apply_placement_mode(app: &AppHandle, mode: PlacementMode) {
    save_mode(app, mode);

    let screen = primary_logical_screen(app);

    if mode == PlacementMode::Tray {
        if let Some(dock) = app.get_webview_window("dock") {
            let _ = dock.hide();
        }
    } else if let Some(dock) = ensure_dock_window(app) {
        let (w, h, x, y) = match mode {
            PlacementMode::BottomPill => {
                let w = 248.0;
                let h = 42.0;
                #[cfg(target_os = "macos")]
                let bottom_margin = 20.0;
                #[cfg(not(target_os = "macos"))]
                let bottom_margin = 60.0; // sits cleanly above Windows 11 taskbar
                (
                    w,
                    h,
                    screen.x + screen.w - w - 16.0,
                    screen.y + screen.h - h - bottom_margin,
                )
            }
            PlacementMode::RightEdge => {
                let w = 30.0;
                let h = 92.0;
                (
                    w,
                    h,
                    screen.x + screen.w - w,
                    screen.y + (screen.h - h) / 2.0,
                )
            }
            PlacementMode::TopNotchRight => {
                let w = 216.0;
                let h = 32.0;
                // Offset 176px from right edge so it stays clear of window close/min/max controls
                (w, h, screen.x + screen.w - w - 176.0, screen.y)
            }
            PlacementMode::TopNotchCenter => {
                let w = 220.0;
                let h = 32.0;
                (w, h, screen.x + (screen.w - w) / 2.0, screen.y)
            }
            PlacementMode::Tray => unreachable!(),
        };

        let _ = dock.set_size(LogicalSize::new(w, h));
        let _ = dock.set_position(LogicalPosition::new(x, y));
        let _ = dock.show();
    }

    // Reposition main popover if visible so mode switch feels instant
    if let Some(main_win) = app.get_webview_window("main") {
        if main_win.is_visible().unwrap_or(false) {
            position_main_popover(app, &main_win, mode);
        }
    }

    let _ = app.emit("placement-mode-changed", mode);
}

/// Positions the main StackTray Liquid Glass popover cleanly relative to the active mode.
pub fn position_main_popover(app: &AppHandle, window: &WebviewWindow, mode: PlacementMode) {
    let screen = primary_logical_screen(app);

    #[cfg(target_os = "macos")]
    let taskbar_offset = 16.0;
    #[cfg(not(target_os = "macos"))]
    let taskbar_offset = 60.0;

    let (x, y) = match mode {
        PlacementMode::Tray => {
            #[cfg(target_os = "macos")]
            {
                (screen.x + screen.w - MAIN_WIDTH - 14.0, screen.y + 36.0)
            }
            #[cfg(not(target_os = "macos"))]
            {
                (
                    screen.x + screen.w - MAIN_WIDTH - 14.0,
                    (screen.y + screen.h - MAIN_HEIGHT - taskbar_offset).max(screen.y + 12.0),
                )
            }
        }
        PlacementMode::BottomPill => (
            screen.x + screen.w - MAIN_WIDTH - 16.0,
            (screen.y + screen.h - MAIN_HEIGHT - taskbar_offset - 52.0).max(screen.y + 12.0),
        ),
        PlacementMode::RightEdge => (
            screen.x + screen.w - MAIN_WIDTH - 40.0,
            (screen.y + (screen.h - MAIN_HEIGHT) / 2.0).max(screen.y + 16.0),
        ),
        PlacementMode::TopNotchRight => (
            (screen.x + screen.w - MAIN_WIDTH - 72.0).max(screen.x + 12.0),
            screen.y + 40.0,
        ),
        PlacementMode::TopNotchCenter => {
            (screen.x + (screen.w - MAIN_WIDTH) / 2.0, screen.y + 40.0)
        }
    };

    let _ = window.set_position(LogicalPosition::new(x, y));
}
