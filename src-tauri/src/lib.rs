mod commands;
mod placement;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use commands::{switch_placement_mode, update_tray_tooltip, AppState};
use placement::{apply_placement_mode, load_saved_mode, position_main_popover, PlacementMode};

static LAST_BLUR_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn toggle_popover(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
            return;
        }

        // Prevent immediate reopen if blur just fired from clicking the tray icon or dock pill
        let elapsed = now_ms().saturating_sub(LAST_BLUR_MS.load(Ordering::Relaxed));
        if elapsed < 220 {
            return;
        }

        let mode = app.state::<AppState>().current_mode();
        position_main_popover(app, &window, mode);

        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_popover(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let initial_mode = load_saved_mode(app.handle());
            app.manage(AppState::new(initial_mode));

            // Register Alt+Shift+S global hotkey (non-fatal if already bound)
            let shortcut = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyS);
            let _ = app.global_shortcut().register(shortcut);

            // Build Placement Mode submenu with checkmarks
            let mode_tray = CheckMenuItem::with_id(
                app,
                PlacementMode::Tray.menu_id(),
                PlacementMode::Tray.label(),
                true,
                initial_mode == PlacementMode::Tray,
                None::<&str>,
            )?;
            let mode_pill = CheckMenuItem::with_id(
                app,
                PlacementMode::BottomPill.menu_id(),
                PlacementMode::BottomPill.label(),
                true,
                initial_mode == PlacementMode::BottomPill,
                None::<&str>,
            )?;
            let mode_edge = CheckMenuItem::with_id(
                app,
                PlacementMode::RightEdge.menu_id(),
                PlacementMode::RightEdge.label(),
                true,
                initial_mode == PlacementMode::RightEdge,
                None::<&str>,
            )?;
            let mode_notch_r = CheckMenuItem::with_id(
                app,
                PlacementMode::TopNotchRight.menu_id(),
                PlacementMode::TopNotchRight.label(),
                true,
                initial_mode == PlacementMode::TopNotchRight,
                None::<&str>,
            )?;
            let mode_notch_c = CheckMenuItem::with_id(
                app,
                PlacementMode::TopNotchCenter.menu_id(),
                PlacementMode::TopNotchCenter.label(),
                true,
                initial_mode == PlacementMode::TopNotchCenter,
                None::<&str>,
            )?;

            if let Ok(mut map) = app.state::<AppState>().mode_menu_items.lock() {
                map.insert(PlacementMode::Tray.menu_id().to_string(), mode_tray.clone());
                map.insert(
                    PlacementMode::BottomPill.menu_id().to_string(),
                    mode_pill.clone(),
                );
                map.insert(
                    PlacementMode::RightEdge.menu_id().to_string(),
                    mode_edge.clone(),
                );
                map.insert(
                    PlacementMode::TopNotchRight.menu_id().to_string(),
                    mode_notch_r.clone(),
                );
                map.insert(
                    PlacementMode::TopNotchCenter.menu_id().to_string(),
                    mode_notch_c.clone(),
                );
            }

            let placement_submenu = Submenu::with_items(
                app,
                "Placement Mode",
                true,
                &[
                    &mode_tray,
                    &mode_pill,
                    &mode_edge,
                    &mode_notch_r,
                    &mode_notch_c,
                ],
            )?;

            let toggle_item = MenuItem::with_id(
                app,
                "toggle",
                "Toggle StackTray (Alt+Shift+S)",
                true,
                None::<&str>,
            )?;
            let clean_item = MenuItem::with_id(
                app,
                "clean_zombies",
                "Sweep Zombie MCPs",
                true,
                None::<&str>,
            )?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit StackTray", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[
                    &toggle_item,
                    &clean_item,
                    &sep1,
                    &placement_submenu,
                    &sep2,
                    &quit_item,
                ],
            )?;

            let tray_icon =
                Image::from_bytes(include_bytes!("../icons/32x32.png")).unwrap_or_else(|_| {
                    app.default_window_icon()
                        .cloned()
                        .expect("missing app icon")
                });

            let _tray = TrayIconBuilder::with_id("main-tray")
                .icon(tray_icon)
                .tooltip("StackTray · Local AI, Ports & Docker Monitor")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    let id = event.id.as_ref();
                    if let Some(mode) = PlacementMode::from_menu_id(id) {
                        switch_placement_mode(app, mode);
                        return;
                    }
                    match id {
                        "toggle" => toggle_popover(app),
                        "clean_zombies" => {
                            let state = app.state::<AppState>();
                            let monitor = state.monitor.clone();
                            tauri::async_runtime::spawn_blocking(move || {
                                if let Ok(mut guard) = monitor.lock() {
                                    let _ = guard.clean_zombies();
                                }
                            });
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_popover(tray.app_handle());
                    }
                })
                .build(app)?;

            // Auto-hide popover when clicking outside
            if let Some(window) = app.get_webview_window("main") {
                let win_clone = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::Focused(false) = event {
                        LAST_BLUR_MS.store(now_ms(), Ordering::Relaxed);
                        let _ = win_clone.hide();
                    }
                });

                apply_placement_mode(app.handle(), initial_mode);
                position_main_popover(app.handle(), &window, initial_mode);
                let _ = window.show();
                let _ = window.set_focus();
            }

            // Lightweight background heartbeat (every 6s) so tray tooltip & dock pill stay fresh even while main popover is hidden
            let bg_handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(6));
                let main_visible = bg_handle
                    .get_webview_window("main")
                    .and_then(|w| w.is_visible().ok())
                    .unwrap_or(false);
                // When main popover is open, frontend polling already refreshes every 3.5s
                if main_visible {
                    continue;
                }
                let state = bg_handle.state::<AppState>();
                let monitor = state.monitor.clone();
                let maybe_snap = monitor.lock().ok().map(|mut guard| guard.snapshot(false));
                if let Some(snap) = maybe_snap {
                    if let Ok(mut cached) = state.last_summary.lock() {
                        *cached = Some(snap.summary.clone());
                    }
                    update_tray_tooltip(&bg_handle, &snap);
                    let _ = bg_handle.emit("stack-summary-updated", &snap.summary);
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::get_cached_summary,
            commands::get_placement_mode,
            commands::set_placement_mode,
            commands::toggle_main_popover,
            commands::sync_theme,
            commands::get_theme,
            commands::kill_process,
            commands::clean_zombies,
            commands::docker_action,
            commands::hide_window,
            commands::quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running StackTray");
}
