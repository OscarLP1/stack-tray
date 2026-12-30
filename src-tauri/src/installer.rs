use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

use crate::diagnostics;
use crate::placement::{save_mode, PlacementMode};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallerInfo {
    pub version: String,
    pub default_install_dir: String,
    pub existing_install_dir: Option<String>,
    pub existing_version: Option<String>,
    pub autostart_enabled: bool,
    pub binary_size_bytes: u64,
    pub initial_action: String,
    pub placement_mode: PlacementMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOptions {
    pub install_dir: String,
    pub start_with_windows: bool,
    pub start_in_background: bool,
    pub start_menu_shortcut: bool,
    pub desktop_shortcut: bool,
    pub add_to_path: bool,
    pub placement_mode: PlacementMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgress {
    pub percent: u8,
    pub step: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOutcome {
    pub success: bool,
    pub installed_exe: String,
    pub install_dir: String,
    pub message: String,
}

pub fn default_install_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("Programs").join("StackTray");
        }
        PathBuf::from(r"C:\Program Files\StackTray")
    }
    #[cfg(not(windows))]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".local").join("bin");
        }
        PathBuf::from("/usr/local/bin")
    }
}

pub fn get_installer_info(app: &AppHandle, initial_action: &str) -> InstallerInfo {
    let default_dir = default_install_dir();
    let (existing_dir, existing_ver) = detect_existing_install();
    let binary_size_bytes = std::env::current_exe()
        .ok()
        .and_then(|p| fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or(4_050_000);

    InstallerInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        default_install_dir: existing_dir
            .clone()
            .unwrap_or_else(|| default_dir.display().to_string()),
        existing_install_dir: existing_dir,
        existing_version: existing_ver,
        autostart_enabled: is_autostart_enabled(),
        binary_size_bytes,
        initial_action: initial_action.to_string(),
        placement_mode: crate::placement::load_saved_mode(app),
    }
}

fn emit_progress(app: &AppHandle, percent: u8, step: &str, detail: &str) {
    let _ = app.emit(
        "install-progress",
        InstallProgress {
            percent,
            step: step.to_string(),
            detail: detail.to_string(),
        },
    );
}

/// Terminates other running StackTray monitor instances (never killing the setup wizard PID itself).
fn stop_other_stacktray_instances() {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

    let self_pid = std::process::id();
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());

    for (pid, proc_) in sys.processes() {
        let pid_u32 = pid.as_u32();
        if pid_u32 == self_pid {
            continue;
        }
        let name = proc_.name().to_string_lossy().to_lowercase();
        if name == "stack-tray.exe"
            || name == "stacktray.exe"
            || name == "stacktray-windows-x64-portable.exe"
        {
            diagnostics::log_info(&format!(
                "Stopping running StackTray instance PID {pid_u32} before install/uninstall"
            ));
            let _ = proc_.kill();
        }
    }
    std::thread::sleep(Duration::from_millis(350));
}

pub fn run_install(app: &AppHandle, opts: InstallOptions) -> Result<InstallOutcome, String> {
    let target_dir = PathBuf::from(opts.install_dir.trim());
    if target_dir.as_os_str().is_empty() {
        return Err("Please select a valid installation directory.".to_string());
    }

    emit_progress(
        app,
        10,
        "Preparing installation",
        &format!("Checking {}", target_dir.display()),
    );
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Cannot create folder '{}': {e}", target_dir.display()))?;
    std::thread::sleep(Duration::from_millis(160));

    emit_progress(
        app,
        24,
        "Checking running instances",
        "Closing active StackTray background processes…",
    );
    stop_other_stacktray_instances();

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Unable to locate current installer executable: {e}"))?;

    #[cfg(windows)]
    let exe_name = "stack-tray.exe";
    #[cfg(not(windows))]
    let exe_name = "stack-tray";

    let dest_exe = target_dir.join(exe_name);

    emit_progress(
        app,
        46,
        "Installing StackTray binary",
        &format!("Copying to {}", dest_exe.display()),
    );

    let same_file = current_exe
        .canonicalize()
        .ok()
        .zip(dest_exe.canonicalize().ok())
        .map(|(a, b)| a == b)
        .unwrap_or(false);

    if !same_file {
        // Retry briefly in case Windows still releases file lock from stopped instance
        let mut last_err = None;
        for _ in 0..5 {
            match fs::copy(&current_exe, &dest_exe) {
                Ok(_) => {
                    last_err = None;
                    break;
                }
                Err(e) => {
                    last_err = Some(e);
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        }
        if let Some(e) = last_err {
            return Err(format!(
                "Failed to copy executable to '{}': {e}",
                dest_exe.display()
            ));
        }
    }
    std::thread::sleep(Duration::from_millis(180));

    emit_progress(
        app,
        64,
        "Configuring preferences",
        &format!(
            "Placement: {} · Startup: {}",
            opts.placement_mode.label(),
            if opts.start_with_windows {
                "Enabled"
            } else {
                "Manual"
            }
        ),
    );
    save_mode(app, opts.placement_mode);
    set_autostart_for_exe(opts.start_with_windows, &dest_exe, opts.start_in_background)?;
    std::thread::sleep(Duration::from_millis(160));

    emit_progress(
        app,
        80,
        "Creating shortcuts",
        "Writing Start Menu & Desktop entries natively…",
    );
    create_shortcuts(
        &dest_exe,
        &target_dir,
        opts.start_menu_shortcut,
        opts.desktop_shortcut,
    )?;
    std::thread::sleep(Duration::from_millis(160));

    emit_progress(
        app,
        92,
        "Registering with Windows",
        "Updating PATH & Apps & Features entry…",
    );
    if opts.add_to_path {
        let _ = update_user_path(&target_dir, true);
    } else {
        let _ = update_user_path(&target_dir, false);
    }
    register_windows_uninstaller(&target_dir, &dest_exe)?;
    std::thread::sleep(Duration::from_millis(160));

    emit_progress(
        app,
        100,
        "Installation complete",
        "StackTray is installed and ready to launch.",
    );

    diagnostics::log_info(&format!(
        "Installed StackTray v{} to {}",
        env!("CARGO_PKG_VERSION"),
        dest_exe.display()
    ));

    Ok(InstallOutcome {
        success: true,
        installed_exe: dest_exe.display().to_string(),
        install_dir: target_dir.display().to_string(),
        message: format!("Installed cleanly to {}", target_dir.display()),
    })
}

pub fn run_uninstall(
    app: &AppHandle,
    install_dir_override: Option<String>,
) -> Result<String, String> {
    let target_dir = install_dir_override
        .map(PathBuf::from)
        .or_else(|| detect_existing_install().0.map(PathBuf::from))
        .unwrap_or_else(default_install_dir);

    emit_progress(
        app,
        15,
        "Stopping StackTray",
        "Closing running background processes…",
    );
    stop_other_stacktray_instances();

    emit_progress(
        app,
        38,
        "Removing startup & PATH entries",
        "Cleaning Windows Registry Run & Environment entries…",
    );
    let _ = disable_autostart();
    let _ = update_user_path(&target_dir, false);
    std::thread::sleep(Duration::from_millis(180));

    emit_progress(
        app,
        62,
        "Removing shortcuts",
        "Deleting Start Menu & Desktop shortcuts…",
    );
    remove_shortcuts();
    std::thread::sleep(Duration::from_millis(160));

    emit_progress(
        app,
        82,
        "Removing application files",
        &format!("Cleaning {}", target_dir.display()),
    );
    unregister_windows_uninstaller();

    let installed_exe = target_dir.join("stack-tray.exe");
    let current_exe = std::env::current_exe().ok();
    let is_self = current_exe
        .as_ref()
        .and_then(|a| a.canonicalize().ok())
        .zip(installed_exe.canonicalize().ok())
        .map(|(a, b)| a == b)
        .unwrap_or(false);

    if installed_exe.exists() {
        if is_self {
            // Windows allows renaming/moving a running executable on the same drive without spawning any shell!
            let tmp_name = format!("stack-tray-removed-{}.tmp", std::process::id());
            let tmp_dest = std::env::temp_dir().join(tmp_name);
            let _ = fs::rename(&installed_exe, &tmp_dest);
        } else {
            let _ = fs::remove_file(&installed_exe);
        }
    }
    let _ = fs::remove_dir(&target_dir);
    std::thread::sleep(Duration::from_millis(180));

    emit_progress(
        app,
        100,
        "Uninstalled cleanly",
        "StackTray has been removed from your PC.",
    );

    diagnostics::log_info(&format!(
        "Uninstalled StackTray from {}",
        target_dir.display()
    ));
    Ok(format!("Removed StackTray from {}", target_dir.display()))
}

pub fn launch_installed_app(exe_path: &str, background: bool) -> Result<(), String> {
    let mut cmd = Command::new(exe_path);
    if background {
        cmd.arg("--background");
    }
    cmd.spawn()
        .map_err(|e| format!("Failed to launch '{}': {e}", exe_path))?;
    Ok(())
}

pub fn set_autostart_current(enabled: bool) -> Result<bool, String> {
    if !enabled {
        disable_autostart()?;
        return Ok(false);
    }
    let exe = detect_existing_install()
        .0
        .map(|d| PathBuf::from(d).join("stack-tray.exe"))
        .filter(|p| p.exists())
        .or_else(|| std::env::current_exe().ok())
        .ok_or_else(|| "Could not determine StackTray executable path".to_string())?;
    set_autostart_for_exe(true, &exe, true)?;
    Ok(true)
}

// ============================================================================
// Windows native COM & Registry implementation (ZERO PowerShell subprocesses!)
// ============================================================================

#[cfg(windows)]
const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const UNINSTALL_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\StackTray";
#[cfg(windows)]
const RUN_VALUE_NAME: &str = "StackTray";

#[cfg(windows)]
pub fn is_autostart_enabled() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY_PATH)
        .ok()
        .and_then(|key| key.get_value::<String, _>(RUN_VALUE_NAME).ok())
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(windows)]
fn disable_autostart() -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    if let Ok(key) =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY_PATH, KEY_SET_VALUE)
    {
        let _ = key.delete_value(RUN_VALUE_NAME);
    }
    Ok(())
}

#[cfg(not(windows))]
fn disable_autostart() -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn set_autostart_for_exe(enabled: bool, exe_path: &Path, background: bool) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    if !enabled {
        return disable_autostart();
    }

    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(RUN_KEY_PATH)
        .map_err(|e| format!("Failed to open Windows Run key: {e}"))?;

    let value = if background {
        format!("\"{}\" --background", exe_path.display())
    } else {
        format!("\"{}\"", exe_path.display())
    };
    key.set_value(RUN_VALUE_NAME, &value)
        .map_err(|e| format!("Failed to enable Windows startup: {e}"))?;
    Ok(())
}

#[cfg(not(windows))]
fn set_autostart_for_exe(
    _enabled: bool,
    _exe_path: &Path,
    _background: bool,
) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn detect_existing_install() -> (Option<String>, Option<String>) {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(UNINSTALL_KEY_PATH) {
        let loc = key.get_value::<String, _>("InstallLocation").ok();
        let ver = key.get_value::<String, _>("DisplayVersion").ok();
        if let Some(ref dir) = loc {
            if Path::new(dir).join("stack-tray.exe").exists() {
                return (loc, ver);
            }
        }
    }

    let fallback = default_install_dir();
    if fallback.join("stack-tray.exe").exists() {
        return (Some(fallback.display().to_string()), None);
    }
    (None, None)
}

#[cfg(not(windows))]
fn detect_existing_install() -> (Option<String>, Option<String>) {
    (None, None)
}

#[cfg(windows)]
fn register_windows_uninstaller(install_dir: &Path, exe_path: &Path) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(UNINSTALL_KEY_PATH)
        .map_err(|e| format!("Failed to register uninstaller in registry: {e}"))?;

    let size_kb = fs::metadata(exe_path)
        .map(|m| (m.len() / 1024) as u32)
        .unwrap_or(4000);

    let _ = key.set_value("DisplayName", &"StackTray");
    let _ = key.set_value("DisplayVersion", &env!("CARGO_PKG_VERSION"));
    let _ = key.set_value("Publisher", &"OscarLP1");
    let _ = key.set_value("URLInfoAbout", &"https://github.com/OscarLP1/stack-tray");
    let _ = key.set_value("DisplayIcon", &format!("{},0", exe_path.display()));
    let _ = key.set_value("InstallLocation", &install_dir.display().to_string());
    let _ = key.set_value(
        "UninstallString",
        &format!("\"{}\" --uninstall", exe_path.display()),
    );
    let _ = key.set_value("EstimatedSize", &size_kb);
    let _ = key.set_value("NoModify", &1u32);
    let _ = key.set_value("NoRepair", &1u32);
    Ok(())
}

#[cfg(not(windows))]
fn register_windows_uninstaller(_install_dir: &Path, _exe_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn unregister_windows_uninstaller() {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINSTALL_KEY_PATH);
}

#[cfg(not(windows))]
fn unregister_windows_uninstaller() {}

#[cfg(windows)]
fn update_user_path(dir: &Path, add: bool) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, REG_EXPAND_SZ};
    use winreg::{RegKey, RegValue};

    let (env_key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey("Environment")
        .map_err(|e| format!("Failed to open Environment key: {e}"))?;

    let current: String = env_key.get_value("Path").unwrap_or_default();
    let target_norm = dir.display().to_string().trim_end_matches('\\').to_string();

    let mut entries: Vec<String> = current
        .split(';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let exists = entries
        .iter()
        .any(|e| e.trim_end_matches('\\').eq_ignore_ascii_case(&target_norm));

    let changed = if add && !exists {
        entries.push(target_norm);
        true
    } else if !add && exists {
        entries.retain(|e| !e.trim_end_matches('\\').eq_ignore_ascii_case(&target_norm));
        true
    } else {
        false
    };

    if changed {
        let joined = entries.join(";");
        let mut wide: Vec<u16> = joined.encode_utf16().collect();
        wide.push(0);
        let bytes: Vec<u8> = wide.iter().flat_map(|u| u.to_le_bytes()).collect();
        let val = RegValue {
            bytes: bytes.into(),
            vtype: REG_EXPAND_SZ,
        };
        env_key
            .set_raw_value("Path", &val)
            .map_err(|e| format!("Failed to update user PATH: {e}"))?;
        broadcast_env_change();
    }

    Ok(())
}

#[cfg(not(windows))]
fn update_user_path(_dir: &Path, _add: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn broadcast_env_change() {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };

    let wide: Vec<u16> = "Environment\0".encode_utf16().collect();
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(PCWSTR(wide.as_ptr()).0 as isize),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        );
    }
}

#[cfg(windows)]
fn start_menu_shortcut_path() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|appdata| {
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("StackTray.lnk")
    })
}

#[cfg(windows)]
fn desktop_shortcut_path() -> Option<PathBuf> {
    std::env::var("USERPROFILE")
        .ok()
        .map(|home| PathBuf::from(home).join("Desktop").join("StackTray.lnk"))
}

#[cfg(windows)]
fn create_shortcuts(
    exe_path: &Path,
    working_dir: &Path,
    start_menu: bool,
    desktop: bool,
) -> Result<(), String> {
    if let Some(p) = start_menu_shortcut_path() {
        if start_menu {
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            create_lnk_com(
                &p,
                exe_path,
                working_dir,
                "StackTray - Local AI, Ports & Docker Monitor",
            )?;
        } else {
            let _ = fs::remove_file(&p);
        }
    }

    if let Some(p) = desktop_shortcut_path() {
        if desktop {
            create_lnk_com(
                &p,
                exe_path,
                working_dir,
                "StackTray - Local AI, Ports & Docker Monitor",
            )?;
        } else {
            let _ = fs::remove_file(&p);
        }
    }

    Ok(())
}

#[cfg(not(windows))]
fn create_shortcuts(
    _exe_path: &Path,
    _working_dir: &Path,
    _start_menu: bool,
    _desktop: bool,
) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn remove_shortcuts() {
    if let Some(p) = start_menu_shortcut_path() {
        let _ = fs::remove_file(p);
    }
    if let Some(p) = desktop_shortcut_path() {
        let _ = fs::remove_file(p);
    }
}

#[cfg(not(windows))]
fn remove_shortcuts() {}

#[cfg(windows)]
fn create_lnk_com(
    lnk_path: &Path,
    target_exe: &Path,
    working_dir: &Path,
    description: &str,
) -> Result<(), String> {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let target_w = to_wide(&target_exe.display().to_string());
    let dir_w = to_wide(&working_dir.display().to_string());
    let desc_w = to_wide(description);
    let lnk_w = to_wide(&lnk_path.display().to_string());

    unsafe {
        let init_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> Result<(), String> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("Failed to instantiate ShellLink COM object: {e}"))?;
            link.SetPath(PCWSTR(target_w.as_ptr()))
                .map_err(|e| format!("SetPath failed: {e}"))?;
            link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()))
                .map_err(|e| format!("SetWorkingDirectory failed: {e}"))?;
            link.SetDescription(PCWSTR(desc_w.as_ptr()))
                .map_err(|e| format!("SetDescription failed: {e}"))?;
            link.SetIconLocation(PCWSTR(target_w.as_ptr()), 0)
                .map_err(|e| format!("SetIconLocation failed: {e}"))?;

            let persist: IPersistFile = link
                .cast()
                .map_err(|e| format!("QueryInterface IPersistFile failed: {e}"))?;
            persist
                .Save(PCWSTR(lnk_w.as_ptr()), true)
                .map_err(|e| format!("Failed to save shortcut '{}': {e}", lnk_path.display()))?;
            Ok(())
        })();

        if init_hr.is_ok() {
            CoUninitialize();
        }
        res
    }
}

/// Opens the native Windows 11 Folder Picker dialog (`IFileOpenDialog` + `FOS_PICKFOLDERS`).
#[cfg(windows)]
pub fn pick_install_folder(initial_dir: Option<String>) -> Result<Option<String>, String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
    };

    unsafe {
        let init_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> Result<Option<String>, String> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)
                .map_err(|e| format!("Unable to open folder picker: {e}"))?;

            let opts = dialog
                .GetOptions()
                .map_err(|e| format!("GetOptions failed: {e}"))?;
            dialog
                .SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                .map_err(|e| format!("SetOptions failed: {e}"))?;

            let title: Vec<u16> = "Choose StackTray Installation Folder\0"
                .encode_utf16()
                .collect();
            let _ = dialog.SetTitle(PCWSTR(title.as_ptr()));

            if let Some(ref init) = initial_dir {
                if Path::new(init).exists() {
                    let wide: Vec<u16> = init.encode_utf16().chain(std::iter::once(0)).collect();
                    if let Ok(item) =
                        SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(wide.as_ptr()), None)
                    {
                        let _ = dialog.SetFolder(&item);
                    }
                }
            }

            match dialog.Show(None) {
                Ok(()) => {
                    let item = dialog
                        .GetResult()
                        .map_err(|e| format!("GetResult failed: {e}"))?;
                    let pwstr = item
                        .GetDisplayName(SIGDN_FILESYSPATH)
                        .map_err(|e| format!("GetDisplayName failed: {e}"))?;
                    let path = pwstr.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pwstr.0 as *const _));
                    if path.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(path))
                    }
                }
                Err(_) => Ok(None), // User cancelled dialog
            }
        })();

        if init_hr.is_ok() {
            CoUninitialize();
        }
        res
    }
}

#[cfg(not(windows))]
pub fn pick_install_folder(_initial_dir: Option<String>) -> Result<Option<String>, String> {
    Ok(None)
}
