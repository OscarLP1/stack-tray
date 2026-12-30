use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State};

use stack_tray_core::models::{CleanupReport, DockerAction, KillResult, SystemSnapshot};
use stack_tray_core::StackMonitor;

pub struct AppState {
    pub monitor: Arc<Mutex<StackMonitor>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            monitor: Arc::new(Mutex::new(StackMonitor::new())),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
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

    update_tray_tooltip(&app, &snapshot);
    Ok(snapshot)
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
