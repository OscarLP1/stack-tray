use std::collections::HashMap;
use std::path::Path;
use sysinfo::{Pid, System};

use crate::models::PortEntry;

const NON_DEV_EXCLUSIONS: &[&str] = &[
    "system",
    "svchost.exe",
    "services.exe",
    "lsass.exe",
    "wininit.exe",
    "spoolsv.exe",
    "searchindexer.exe",
    "dashost.exe",
    "msdtc.exe",
    "sqlwriter.exe",
    "mdnsresponder",
    "systemd-resolved",
    "rapportd",
    "controlcenter",
    "vmms.exe",
    "teamviewer_service.exe",
    "teamviewer.exe",
    "spotify.exe",
    "fortisslvpndaemon.exe",
    "discord.exe",
    "steam.exe",
    "steamwebhelper.exe",
    "anydesk.exe",
    "onedrive.exe",
    "dropbox.exe",
    "epicgameslauncher.exe",
];

const NON_DEV_SUBSTRINGS: &[&str] = &[
    "asus_framework",
    "armourycrate",
    "armourysocket",
    "aacambient",
    "lightingservice",
    "nvidia",
    "razer",
    "logioptions",
    "icue",
    "forti",
    "nordvpn",
    "expressvpn",
    "wireguard",
    "adobe",
];

/// Scans listening network sockets using native OS APIs (`listeners` crate)
/// and enriches each port with framework inference, project directory, and RAM/CPU.
pub fn scan_listening_ports(system: &System, self_pid: u32) -> Vec<PortEntry> {
    let raw_listeners = match listeners::get_all() {
        Ok(list) => list,
        Err(_) => return Vec::new(),
    };

    // Deduplicate dual-stack IPv4/IPv6 listeners sharing the same (port, pid)
    let mut dedup: HashMap<(u16, u32), PortEntry> = HashMap::new();

    for l in raw_listeners {
        let pid = l.process.pid;
        let port = l.socket.port();

        if pid == 0 || pid == 4 || pid == self_pid || port == 0 {
            continue;
        }

        let protocol = format!("{:?}", l.protocol).to_uppercase();
        if !protocol.contains("TCP") {
            continue;
        }

        let bind_addr = l.socket.ip().to_string();
        let key = (port, pid);
        if let Some(existing) = dedup.get_mut(&key) {
            // Prefer IPv4 bind address display if dual-stack
            if existing.bind_addr.contains(':') && !bind_addr.contains(':') {
                existing.bind_addr = bind_addr;
            }
            continue;
        }

        let proc_info = system.process(Pid::from_u32(pid));
        let process_name = proc_info
            .map(|p| p.name().to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| l.process.name.clone());

        let cmd = proc_info
            .map(|p| {
                p.cmd()
                    .iter()
                    .map(|s| s.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();

        let cwd = proc_info
            .and_then(|p| p.cwd())
            .map(|p| p.to_string_lossy().to_string());

        let project_name = cwd
            .as_deref()
            .and_then(|p| Path::new(p).file_name())
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.is_empty() && !is_generic_dir(s));

        let memory_bytes = proc_info.map(|p| p.memory()).unwrap_or(0);
        let cpu_percent = proc_info.map(|p| p.cpu_usage()).unwrap_or(0.0);

        let framework = infer_framework(&process_name, &cmd, port);
        let display_name =
            build_display_name(&process_name, framework.as_deref(), project_name.as_deref());
        let is_dev = classify_is_dev_port(&process_name, &cmd, port, framework.is_some());
        let url = build_url(port, framework.as_deref());

        dedup.insert(
            key,
            PortEntry {
                port,
                protocol: "TCP".to_string(),
                bind_addr,
                pid,
                process_name,
                display_name,
                framework,
                project_dir: cwd,
                memory_bytes,
                cpu_percent,
                url,
                is_dev_port: is_dev,
            },
        );
    }

    let mut entries: Vec<PortEntry> = dedup.into_values().collect();
    // Sort: dev ports first, then port number ascending
    entries.sort_by(|a, b| {
        b.is_dev_port
            .cmp(&a.is_dev_port)
            .then_with(|| a.port.cmp(&b.port))
    });
    entries
}

fn is_generic_dir(name: &str) -> bool {
    let lower = name.to_lowercase();
    matches!(
        lower.as_str(),
        "system32"
            | "windows"
            | "bin"
            | "sbin"
            | "usr"
            | "program files"
            | "program files (x86)"
            | "users"
    )
}

pub fn infer_framework(process_name: &str, cmd: &str, port: u16) -> Option<String> {
    let proc_l = process_name.to_lowercase();
    let cmd_l = cmd.to_lowercase();

    if cmd_l.contains("next dev")
        || cmd_l.contains("next-server")
        || cmd_l.contains("next\\dist")
        || cmd_l.contains("next/dist")
    {
        return Some("Next.js".to_string());
    }
    if cmd_l.contains("vite") {
        return Some("Vite".to_string());
    }
    if cmd_l.contains("astro") {
        return Some("Astro".to_string());
    }
    if cmd_l.contains("nuxt") || cmd_l.contains("nitro") {
        return Some("Nuxt".to_string());
    }
    if cmd_l.contains("svelte") {
        return Some("SvelteKit".to_string());
    }
    if cmd_l.contains("remix") || cmd_l.contains("react-router") {
        return Some("React Router".to_string());
    }
    if cmd_l.contains("storybook") {
        return Some("Storybook".to_string());
    }
    if cmd_l.contains("uvicorn") || cmd_l.contains("fastapi") {
        return Some("FastAPI".to_string());
    }
    if cmd_l.contains("manage.py") && cmd_l.contains("runserver") {
        return Some("Django".to_string());
    }
    if cmd_l.contains("flask") || cmd_l.contains("gunicorn") {
        return Some("Flask".to_string());
    }
    if cmd_l.contains("streamlit") {
        return Some("Streamlit".to_string());
    }
    if cmd_l.contains("supabase") {
        return Some("Supabase".to_string());
    }
    if proc_l.contains("ollama") || port == 11434 {
        return Some("Ollama".to_string());
    }
    if proc_l.contains("postgres") || port == 5432 {
        return Some("PostgreSQL".to_string());
    }
    if proc_l.contains("redis") || port == 6379 {
        return Some("Redis".to_string());
    }
    if proc_l.contains("mongod") || port == 27017 {
        return Some("MongoDB".to_string());
    }
    if proc_l.contains("mysqld") || proc_l.contains("mariadb") || port == 3306 {
        return Some("MySQL".to_string());
    }
    if proc_l.contains("docker") || proc_l.contains("com.docker") || proc_l.contains("vpnkit") {
        return Some("Docker".to_string());
    }
    if proc_l.starts_with("bun") {
        return Some("Bun".to_string());
    }
    if proc_l.starts_with("deno") {
        return Some("Deno".to_string());
    }
    if proc_l.starts_with("node") {
        return Some("Node.js".to_string());
    }
    if proc_l.starts_with("python") {
        return Some("Python".to_string());
    }
    if proc_l.starts_with("cargo")
        || cmd_l.contains("target\\debug")
        || cmd_l.contains("target/debug")
    {
        return Some("Rust".to_string());
    }
    if proc_l == "adb.exe" || proc_l == "adb" || port == 5037 {
        return Some("Android ADB".to_string());
    }
    if (proc_l.contains("chrome") || proc_l.contains("msedge"))
        && (port == 9222 || cmd_l.contains("remote-debugging-port"))
    {
        return Some("Chrome DevTools".to_string());
    }
    if cmd_l.contains("gradle") {
        return Some("Gradle Daemon".to_string());
    }
    if proc_l.starts_with("java") {
        return Some("Java".to_string());
    }
    if proc_l.starts_with("ruby") || cmd_l.contains("rails") {
        return Some("Ruby".to_string());
    }
    if proc_l.starts_with("php") {
        return Some("PHP".to_string());
    }
    None
}

fn build_display_name(
    process_name: &str,
    framework: Option<&str>,
    project_name: Option<&str>,
) -> String {
    let base = framework
        .map(|s| s.to_string())
        .unwrap_or_else(|| process_name.trim_end_matches(".exe").to_string());

    match project_name {
        Some(proj) if !proj.eq_ignore_ascii_case(&base) => format!("{base} · {proj}"),
        _ => base,
    }
}

fn classify_is_dev_port(process_name: &str, cmd: &str, port: u16, has_framework: bool) -> bool {
    let proc_l = process_name.to_lowercase();
    if NON_DEV_EXCLUSIONS.iter().any(|ex| proc_l == *ex)
        || NON_DEV_SUBSTRINGS.iter().any(|sub| proc_l.contains(sub))
    {
        return false;
    }
    // Exclude ephemeral dynamic ports (> 49151) from "Dev Only" view
    if port >= 49152 {
        return false;
    }
    if matches!(port, 135 | 139 | 445 | 5040 | 7680) {
        return false;
    }
    if has_framework {
        return true;
    }
    // Common developer web & API port ranges
    matches!(
        port,
        80 | 443
            | 1420
            | 3000..=3999
            | 4000..=4999
            | 5000..=5999
            | 6379
            | 8000..=8999
            | 9000..=9999
            | 11434
            | 27017
    ) || cmd.to_lowercase().contains("localhost")
}

fn build_url(port: u16, framework: Option<&str>) -> Option<String> {
    // Non-HTTP database / binary protocols shouldn't get an http:// open button
    if matches!(port, 5037 | 5432 | 3306 | 6379 | 27017 | 5672 | 9092 | 22) {
        return None;
    }
    if matches!(
        framework,
        Some("PostgreSQL" | "Redis" | "MongoDB" | "MySQL" | "Android ADB" | "Gradle Daemon")
    ) {
        return None;
    }
    Some(format!("http://localhost:{port}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_frameworks_cleanly() {
        assert_eq!(
            infer_framework("node.exe", "node node_modules/vite/bin/vite.js", 5173).as_deref(),
            Some("Vite")
        );
        assert_eq!(
            infer_framework("node.exe", "node next dev -p 3000", 3000).as_deref(),
            Some("Next.js")
        );
        assert_eq!(
            infer_framework("python.exe", "python -m uvicorn main:app --reload", 8000).as_deref(),
            Some("FastAPI")
        );
    }

    #[test]
    fn omits_http_url_for_databases() {
        assert_eq!(build_url(5432, Some("PostgreSQL")), None);
        assert_eq!(
            build_url(5173, Some("Vite")).as_deref(),
            Some("http://localhost:5173")
        );
    }
}
