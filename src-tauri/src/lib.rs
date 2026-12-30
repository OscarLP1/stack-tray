mod commands;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_positioner::{Position, WindowExt};

use commands::AppState;

static LAST_BLUR_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn toggle_popover(app: &AppHandle, anchor_to_tray: bool) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
            return;
        }

        // Prevent immediate reopen if blur just fired from clicking the tray icon
        let elapsed = now_ms().saturating_sub(LAST_BLUR_MS.load(Ordering::Relaxed));
        if anchor_to_tray && elapsed < 220 {
            return;
        }

        if anchor_to_tray {
            let _ = window.move_window(Position::TrayCenter);
        } else {
            #[cfg(target_os = "macos")]
            let _ = window.move_window(Position::TopRight);
            #[cfg(not(target_os = "macos"))]
            let _ = window.move_window(Position::BottomRight);
        }

        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_popover(app, false);
                    }
                })
                .build(),
        )
        .setup(|app| {
            // Register Alt+Shift+S global hotkey (non-fatal if already bound by another app)
            let shortcut = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyS);
            let _ = app.global_shortcut().register(shortcut);

            // Build system tray context menu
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
                "Clean Zombie MCPs",
                true,
                None::<&str>,
            )?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit StackTray", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle_item, &clean_item, &sep, &quit_item])?;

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
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => toggle_popover(app, false),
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
                })
                .on_tray_icon_event(|tray, event| {
                    tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_popover(tray.app_handle(), true);
                    }
                })
                .build(app)?;

            // Auto-hide popover when clicking outside on desktop
            if let Some(window) = app.get_webview_window("main") {
                let win_clone = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::Focused(false) = event {
                        LAST_BLUR_MS.store(now_ms(), Ordering::Relaxed);
                        let _ = win_clone.hide();
                    }
                });

                // Show positioned nicely on initial startup so the user immediately sees StackTray
                #[cfg(target_os = "macos")]
                let _ = window.move_window(Position::TopRight);
                #[cfg(not(target_os = "macos"))]
                let _ = window.move_window(Position::BottomRight);
                let _ = window.show();
                let _ = window.set_focus();
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::kill_process,
            commands::clean_zombies,
            commands::docker_action,
            commands::hide_window,
            commands::quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running StackTray");
}
