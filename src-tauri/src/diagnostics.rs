use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 512 * 1024;

/// Returns the writable log file path for StackTray diagnostics.
/// On Windows: `%LOCALAPPDATA%\StackTray\stacktray.log` (falling back to `%TEMP%\StackTray\stacktray.log`).
pub fn log_file_path() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);

    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".local").join("share"))
        })
        .unwrap_or_else(std::env::temp_dir);

    base.join("StackTray").join("stacktray.log")
}

/// Formats a Unix timestamp in seconds as `YYYY-MM-DD HH:MM:SS UTC` without external date crates.
pub fn format_utc_timestamp(unix_secs: u64) -> String {
    let secs_of_day = unix_secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = (unix_secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}:{second:02} UTC")
}

fn current_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_utc_timestamp(secs)
}

fn append_log(level: &str, message: &str) {
    let path = log_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    // Rotate if log grows past 512 KB so diagnostics stay bounded
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_LOG_BYTES {
            let old = path.with_extension("log.old");
            let _ = fs::remove_file(&old);
            let _ = fs::rename(&path, &old);
        }
    }

    let line = format!(
        "[{}] [PID {}] [{}] {}\n",
        current_timestamp(),
        std::process::id(),
        level,
        message
    );

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(line.as_bytes());
    }
}

pub fn log_info(message: &str) {
    append_log("INFO", message);
}

pub fn log_warn(message: &str) {
    append_log("WARN", message);
}

pub fn log_error(message: &str) {
    append_log("ERROR", message);
}

/// Installs a global panic hook that writes diagnostics to `%LOCALAPPDATA%\StackTray\stacktray.log`
/// and displays a native OS error dialog so release builds never fail silently.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "Unknown panic payload".to_string()
        };

        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());

        let log_msg = format!("PANIC at {location}: {payload}");
        log_error(&log_msg);

        let log_path = log_file_path();
        let dialog_body = format!(
            "StackTray encountered an unexpected error and needs to close.\n\n\
             Details: {payload}\n\
             Location: {location}\n\n\
             Diagnostics saved to:\n{}",
            log_path.display()
        );
        show_error_dialog("StackTray Unexpected Error", &dialog_body);
    }));
}

pub fn is_webview2_error(err_text: &str) -> bool {
    let lower = err_text.to_lowercase();
    lower.contains("webview")
        || lower.contains("edge")
        || lower.contains("0x80070002")
        || lower.contains("createwebview")
}

/// Logs a fatal Tauri startup error and shows an actionable native dialog to the user.
pub fn report_startup_error(err: &tauri::Error) {
    let err_text = format!("{err:?}");
    log_error(&format!("Fatal startup error: {err_text}"));
    let log_path = log_file_path();

    let body = if is_webview2_error(&err_text) {
        format!(
            "StackTray could not initialize Microsoft Edge WebView2.\n\n\
             Please install or repair the Microsoft Edge WebView2 Runtime:\n\
             https://developer.microsoft.com/microsoft-edge/webview2/\n\n\
             Error details: {err}\n\n\
             Diagnostics log:\n{}",
            log_path.display()
        )
    } else {
        format!(
            "StackTray failed to start.\n\n\
             Error details: {err}\n\n\
             Diagnostics log:\n{}",
            log_path.display()
        )
    };

    show_error_dialog("StackTray Failed to Start", &body);
}

pub fn show_error_dialog(title: &str, message: &str) {
    #[cfg(windows)]
    {
        show_windows_message_box(title, message);
    }

    #[cfg(not(windows))]
    {
        eprintln!("[{title}] {message}");
    }
}

#[cfg(windows)]
fn show_windows_message_box(title: &str, message: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            hwnd: *mut core::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            utype: u32,
        ) -> i32;
    }

    const MB_OK: u32 = 0x0000_0000;
    const MB_ICONERROR: u32 = 0x0000_0010;
    const MB_TOPMOST: u32 = 0x0004_0000;

    let wide_msg: Vec<u16> = OsStr::new(message).encode_wide().chain(Some(0)).collect();
    let wide_title: Vec<u16> = OsStr::new(title).encode_wide().chain(Some(0)).collect();

    // SAFETY: Both buffers are valid, null-terminated UTF-16 slices for the duration of MessageBoxW.
    unsafe {
        MessageBoxW(
            core::ptr::null_mut(),
            wide_msg.as_ptr(),
            wide_title.as_ptr(),
            MB_OK | MB_ICONERROR | MB_TOPMOST,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_utc_timestamps_accurately() {
        assert_eq!(format_utc_timestamp(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(
            format_utc_timestamp(1_735_689_600),
            "2025-01-01 00:00:00 UTC"
        );
    }

    #[test]
    fn detects_webview2_errors() {
        assert!(is_webview2_error("Runtime(CreateWebview(WebView2Error))"));
        assert!(!is_webview2_error("Permission denied"));
    }
}
