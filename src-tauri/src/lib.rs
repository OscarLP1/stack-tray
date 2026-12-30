mod commands;
mod diagnostics;
mod installer;
mod placement;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use commands::{switch_placement_mode, update_tray_tooltip, AppState};
use placement::{apply_placement_mode, load_saved_mode, position_main_popover, PlacementMode};

static LAST_BLUR_MS: AtomicU64 = AtomicU64::new(0);
static LAST_SHOW_MS: AtomicU64 = AtomicU64::new(0);

/// Grace period after explicitly showing `main` (or switching placement mode) during which
/// transient Windows 11 focus bounces (Explorer, Start Menu, tray overflow, dock show)
/// will NOT immediately hide the popover.
const SHOW_FOCUS_GRACE_MS: u64 = 850;
/// Debounce after clicking outside onto the tray icon or dock widget so a single click hides
/// rather than immediately reopening the popover.
const BLUR_REOPEN_DEBOUNCE_MS: u64 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LaunchMode {
    Normal,
    Background,
    Setup,
    Uninstall,
}

fn detect_launch_mode() -> LaunchMode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for arg in &args {
        let lower = arg.to_lowercase();
        if lower == "--uninstall" {
            return LaunchMode::Uninstall;
        }
        if lower == "--setup" || lower == "--install" {
            return LaunchMode::Setup;
        }
        if lower == "--background" || lower == "--minimized" {
            return LaunchMode::Background;
        }
    }

    // Launching StackTray-Setup.exe (or any filename containing "setup" / "installer")
    // opens the interactive Apple-style Setup Wizard automatically!
    if let Ok(exe) = std::env::current_exe() {
        if let Some(stem) = exe.file_stem().and_then(|s| s.to_str()) {
            let lower = stem.to_lowercase();
            if lower.contains("setup") || lower.contains("installer") {
                return LaunchMode::Setup;
            }
        }
    }

    LaunchMode::Normal
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn mark_main_shown() {
    LAST_SHOW_MS.store(now_ms(), Ordering::Relaxed);
}

/// Unconditionally positions, shows, and focuses the main StackTray popover.
pub fn show_popover(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let mode = app.state::<AppState>().current_mode();
        position_main_popover(app, &window, mode);
        mark_main_shown();
        let _ = window.unminimize();
        if let Err(err) = window.show() {
            diagnostics::log_error(&format!("Failed to show main window: {err}"));
        }
        let _ = window.set_focus();
    } else {
        diagnostics::log_warn("show_popover called but main window was not found");
    }
}

pub fn toggle_popover(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
            return;
        }

        let elapsed = now_ms().saturating_sub(LAST_BLUR_MS.load(Ordering::Relaxed));
        if elapsed < BLUR_REOPEN_DEBOUNCE_MS {
            return;
        }

        show_popover(app);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    diagnostics::install_panic_hook();

    let launch_mode = detect_launch_mode();
    let is_wizard = matches!(launch_mode, LaunchMode::Setup | LaunchMode::Uninstall);

    let exe_display = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "<unknown>".to_string());
    diagnostics::log_info(&format!(
        "Starting StackTray v{} ({} {}, mode={:?}) from {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        launch_mode,
        exe_display
    ));

    let mut builder = tauri::Builder::default();

    // Only enforce single-instance for normal/background monitor runs so Setup/Uninstall
    // wizards can always launch cleanly even when StackTray is running in the tray.
    if !is_wizard {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            diagnostics::log_info("Second instance launched; focusing existing StackTray window");
            show_popover(app);
        }));
    }

    let builder = builder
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
        .setup(move |app| {
            let initial_mode = load_saved_mode(app.handle());
            let setup_action = match launch_mode {
                LaunchMode::Uninstall => "uninstall".to_string(),
                _ => "install".to_string(),
            };
            app.manage(AppState::new(initial_mode, setup_action.clone()));

            // Setup / Uninstall Wizard Mode
            if is_wizard {
                // Close unused tray popover window cleanly
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.close();
                }

                let url = format!("index.html?view=setup&action={setup_action}");
                let wizard = WebviewWindowBuilder::new(app, "setup", WebviewUrl::App(url.into()))
                    .title("StackTray Setup")
                    .inner_size(510.0, 650.0)
                    .resizable(false)
                    .decorations(false)
                    .transparent(true)
                    .shadow(false)
                    .center()
                    .skip_taskbar(false)
                    .visible(true)
                    .build()?;

                let handle = app.handle().clone();
                wizard.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { .. } = event {
                        handle.exit(0);
                    }
                });
                let _ = wizard.set_focus();
                diagnostics::log_info("Opened StackTray Setup Wizard window");
                return Ok(());
            }

            // Normal / Background System Tray Monitor Mode
            diagnostics::log_info(&format!("Loaded placement mode: {}", initial_mode.as_str()));

            let shortcut = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyS);
            if let Err(err) = app.global_shortcut().register(shortcut) {
                diagnostics::log_warn(&format!(
                    "Could not register Alt+Shift+S global shortcut (non-fatal): {err}"
                ));
            }

            // Placement Mode submenu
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

            let autostart_item = CheckMenuItem::with_id(
                app,
                "autostart",
                "Run at Windows Startup (Background)",
                true,
                installer::is_autostart_enabled(),
                None::<&str>,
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
                    &autostart_item,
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

            let autostart_handle = autostart_item.clone();
            let _tray = TrayIconBuilder::with_id("main-tray")
                .icon(tray_icon)
                .tooltip("StackTray · Local AI, Ports & Docker Monitor")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| {
                    let id = event.id.as_ref();
                    if let Some(mode) = PlacementMode::from_menu_id(id) {
                        switch_placement_mode(app, mode);
                        return;
                    }
                    match id {
                        "toggle" => toggle_popover(app),
                        "autostart" => {
                            let next = !installer::is_autostart_enabled();
                            if let Ok(actual) = installer::set_autostart_current(next) {
                                let _ = autostart_handle.set_checked(actual);
                                let _ = app.emit("autostart-changed", actual);
                            }
                        }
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

            diagnostics::log_info("System tray icon initialized");

            if let Some(window) = app.get_webview_window("main") {
                let win_clone = window.clone();
                window.on_window_event(move |event| match event {
                    WindowEvent::Focused(false) => {
                        let since_show =
                            now_ms().saturating_sub(LAST_SHOW_MS.load(Ordering::Relaxed));
                        if since_show < SHOW_FOCUS_GRACE_MS {
                            return;
                        }
                        if win_clone.is_visible().unwrap_or(false) {
                            LAST_BLUR_MS.store(now_ms(), Ordering::Relaxed);
                            let _ = win_clone.hide();
                        }
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                    _ => {}
                });

                apply_placement_mode(app.handle(), initial_mode);
                if launch_mode == LaunchMode::Background {
                    diagnostics::log_info(
                        "Started silently in background mode (--background); main window kept hidden",
                    );
                } else {
                    show_popover(app.handle());
                    diagnostics::log_info("Main StackTray window positioned and shown");
                }
            } else {
                diagnostics::log_error("Main webview window missing during setup");
            }

            // Lightweight background heartbeat (every 6s)
            let bg_handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(6));
                let main_visible = bg_handle
                    .get_webview_window("main")
                    .and_then(|w| w.is_visible().ok())
                    .unwrap_or(false);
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
            commands::get_autostart,
            commands::set_autostart,
            commands::get_installer_info,
            commands::pick_install_folder,
            commands::run_install,
            commands::run_uninstall,
            commands::launch_installed_app,
        ]);

    if let Err(err) = builder.run(tauri::generate_context!()) {
        diagnostics::report_startup_error(&err);
    }
}
