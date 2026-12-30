use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Emitter, Manager, State, Wry};

use stack_tray_core::models::{
    CleanupReport, DockerAction, KillResult, StackSummary, SystemSnapshot,
};
use stack_tray_core::StackMonitor;

use crate::installer::{self, InstallOptions, InstallOutcome, InstallerInfo};
use crate::placement::{apply_placement_mode, PlacementMode};
use crate::toggle_popover;

pub struct AppState {
    pub monitor: Arc<Mutex<StackMonitor>>,
    pub placement: Mutex<PlacementMode>,
    pub last_summary: Mutex<Option<StackSummary>>,
    pub theme: Mutex<String>,
    pub mode_menu_items: Mutex<HashMap<String, CheckMenuItem<Wry>>>,
    pub setup_action: String,
}

impl AppState {
    pub fn new(initial_mode: PlacementMode, setup_action: String) -> Self {
        Self {
            monitor: Arc::new(Mutex::new(StackMonitor::new())),
            placement: Mutex::new(initial_mode),
            last_summary: Mutex::new(None),
            theme: Mutex::new("dark".to_string()),
            mode_menu_items: Mutex::new(HashMap::new()),
            setup_action,
        }
    }

    pub fn current_mode(&self) -> PlacementMode {
        self.placement
            .lock()
            .map(|g| *g)
            .unwrap_or(PlacementMode::Tray)
    }

    pub fn sync_menu_checks(&self, active: PlacementMode) {
        if let Ok(items) = self.mode_menu_items.lock() {
            for mode in PlacementMode::all() {
                if let Some(item) = items.get(mode.menu_id()) {
                    let _ = item.set_checked(*mode == active);
                }
            }
        }
    }
}

fn format_bytes_short(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else {
        format!("{:.0} MB", b / MB)
    }
}

pub fn update_tray_tooltip(app: &AppHandle, snap: &SystemSnapshot) {
    if let Some(tray) = app.tray_by_id("main-tray") {
        let mut tooltip = format!(
            "StackTray · {} AI/MCP · {} Ports · {} Docker · {}",
            snap.summary.ai_count,
            snap.summary.dev_port_count,
            snap.summary.docker_running_count,
            format_bytes_short(snap.summary.tracked_memory_bytes)
        );
        if snap.summary.zombie_count > 0 {
            tooltip.push_str(&format!(" · {} zombie(s)!", snap.summary.zombie_count));
        }
        let _ = tray.set_tooltip(Some(&tooltip));
    }
}

pub fn switch_placement_mode(app: &AppHandle, mode: PlacementMode) {
    let state = app.state::<AppState>();
    if let Ok(mut guard) = state.placement.lock() {
        *guard = mode;
    }
    state.sync_menu_checks(mode);
    apply_placement_mode(app, mode);
}

#[tauri::command]
pub async fn get_snapshot(
    include_docker_stats: bool,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<SystemSnapshot, String> {
    let monitor = Arc::clone(&state.monitor);
    let snapshot = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = monitor
            .lock()
            .map_err(|_| "Monitor lock poisoned".to_string())?;
        Ok::<SystemSnapshot, String>(guard.snapshot(include_docker_stats))
    })
    .await
    .map_err(|e| format!("Background scan failed: {e}"))??;

    if let Ok(mut guard) = state.last_summary.lock() {
        *guard = Some(snapshot.summary.clone());
    }
    update_tray_tooltip(&app, &snapshot);
    let _ = app.emit("stack-summary-updated", &snapshot.summary);
    Ok(snapshot)
}

#[tauri::command]
pub fn get_cached_summary(state: State<'_, AppState>) -> Option<StackSummary> {
    state.last_summary.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
pub fn get_placement_mode(state: State<'_, AppState>) -> PlacementMode {
    state.current_mode()
}

#[tauri::command]
pub fn set_placement_mode(mode: PlacementMode, app: AppHandle) {
    switch_placement_mode(&app, mode);
}

#[tauri::command]
pub fn toggle_main_popover(app: AppHandle) {
    toggle_popover(&app);
}

#[tauri::command]
pub fn sync_theme(theme: String, state: State<'_, AppState>, app: AppHandle) {
    if let Ok(mut guard) = state.theme.lock() {
        *guard = theme.clone();
    }
    let _ = app.emit("theme-changed", theme);
}

#[tauri::command]
pub fn get_theme(state: State<'_, AppState>) -> String {
    state
        .theme
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| "dark".to_string())
}

#[tauri::command]
pub async fn kill_process(
    pid: u32,
    include_children: bool,
    state: State<'_, AppState>,
) -> Result<KillResult, String> {
    let monitor = Arc::clone(&state.monitor);
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = monitor
            .lock()
            .map_err(|_| "Monitor lock poisoned".to_string())?;
        Ok(guard.kill_process(pid, include_children))
    })
    .await
    .map_err(|e| format!("Kill task failed: {e}"))?
}

#[tauri::command]
pub async fn clean_zombies(state: State<'_, AppState>) -> Result<CleanupReport, String> {
    let monitor = Arc::clone(&state.monitor);
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = monitor
            .lock()
            .map_err(|_| "Monitor lock poisoned".to_string())?;
        Ok(guard.clean_zombies())
    })
    .await
    .map_err(|e| format!("Cleanup task failed: {e}"))?
}

#[tauri::command]
pub async fn docker_action(
    container_id: String,
    action: DockerAction,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let monitor = Arc::clone(&state.monitor);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = monitor
            .lock()
            .map_err(|_| "Monitor lock poisoned".to_string())?;
        guard.docker_action(&container_id, action)
    })
    .await
    .map_err(|e| format!("Docker action failed: {e}"))?
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

// ============================================================================
// Installer & Windows Background Autostart Commands
// ============================================================================

#[tauri::command]
pub fn get_autostart() -> bool {
    installer::is_autostart_enabled()
}

#[tauri::command]
pub fn set_autostart(enabled: bool) -> Result<bool, String> {
    installer::set_autostart_current(enabled)
}

#[tauri::command]
pub fn get_installer_info(state: State<'_, AppState>, app: AppHandle) -> InstallerInfo {
    installer::get_installer_info(&app, &state.setup_action)
}

#[tauri::command]
pub async fn pick_install_folder(initial_dir: Option<String>) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || installer::pick_install_folder(initial_dir))
        .await
        .map_err(|e| format!("Folder dialog failed: {e}"))?
}

#[tauri::command]
pub async fn run_install(
    options: InstallOptions,
    app: AppHandle,
) -> Result<InstallOutcome, String> {
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || installer::run_install(&app_clone, options))
        .await
        .map_err(|e| format!("Installer task failed: {e}"))?
}

#[tauri::command]
pub async fn run_uninstall(install_dir: Option<String>, app: AppHandle) -> Result<String, String> {
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || installer::run_uninstall(&app_clone, install_dir))
        .await
        .map_err(|e| format!("Uninstaller task failed: {e}"))?
}

#[tauri::command]
pub fn launch_installed_app(
    exe_path: String,
    background: bool,
    app: AppHandle,
) -> Result<(), String> {
    installer::launch_installed_app(&exe_path, background)?;
    app.exit(0);
    Ok(())
}
