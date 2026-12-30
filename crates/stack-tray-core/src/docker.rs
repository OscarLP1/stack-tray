use serde::Deserialize;
use std::collections::HashMap;
use std::process::Command;

use crate::models::{DockerAction, DockerContainer, DockerStatus};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Deserialize)]
struct RawDockerPs {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "Names")]
    names: String,
    #[serde(rename = "Image")]
    image: String,
    #[serde(rename = "State")]
    state: String,
    #[serde(rename = "Status")]
    status: String,
    #[serde(rename = "Ports")]
    ports: String,
}

#[derive(Debug, Deserialize)]
struct RawDockerStats {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "CPUPerc")]
    cpu_perc: String,
    #[serde(rename = "MemUsage")]
    mem_usage: String,
}

fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Fetches Docker containers and optional live CPU/RAM metrics.
/// Gracefully handles Docker not being installed or daemon not running without ever flashing a console window.
pub fn fetch_docker_status(include_stats: bool) -> DockerStatus {
    let output = match hidden_command("docker")
        .args(["ps", "-a", "--format", "{{json .}}"])
        .output()
    {
        Ok(out) => out,
        Err(_) => {
            return DockerStatus {
                available: false,
                error: Some("Docker CLI not found in PATH".to_string()),
                containers: Vec::new(),
            };
        }
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let friendly = if stderr.to_lowercase().contains("pipe")
            || stderr.to_lowercase().contains("daemon")
            || stderr.to_lowercase().contains("connect")
        {
            "Docker daemon is not running".to_string()
        } else if stderr.is_empty() {
            "Unable to reach Docker daemon".to_string()
        } else {
            stderr.lines().next().unwrap_or("Docker error").to_string()
        };
        return DockerStatus {
            available: false,
            error: Some(friendly),
            containers: Vec::new(),
        };
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut containers: Vec<DockerContainer> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| serde_json::from_str::<RawDockerPs>(line).ok())
        .map(|raw| DockerContainer {
            id: raw.id.chars().take(12).collect(),
            name: raw.names.trim_start_matches('/').to_string(),
            image: raw.image,
            state: raw.state.to_lowercase(),
            status: raw.status,
            ports: parse_docker_ports(&raw.ports),
            cpu_percent: None,
            memory_bytes: None,
            memory_limit_bytes: None,
        })
        .collect();

    let has_running = containers.iter().any(|c| c.state == "running");
    if include_stats && has_running {
        if let Some(stats_map) = fetch_container_stats() {
            for container in &mut containers {
                if let Some(metrics) = stats_map.get(&container.id) {
                    container.cpu_percent = metrics.cpu;
                    container.memory_bytes = metrics.mem;
                    container.memory_limit_bytes = metrics.limit;
                }
            }
        }
    }

    // Sort: running containers first, then alphabetical by name
    containers.sort_by(|a, b| {
        let a_run = a.state == "running";
        let b_run = b.state == "running";
        b_run.cmp(&a_run).then_with(|| a.name.cmp(&b.name))
    });

    DockerStatus {
        available: true,
        error: None,
        containers,
    }
}

struct ContainerMetrics {
    cpu: Option<f32>,
    mem: Option<u64>,
    limit: Option<u64>,
}

fn fetch_container_stats() -> Option<HashMap<String, ContainerMetrics>> {
    let output = hidden_command("docker")
        .args(["stats", "--no-stream", "--format", "{{json .}}"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut map = HashMap::new();

    for line in stdout.lines().filter(|l| !l.trim().is_empty()) {
        if let Ok(raw) = serde_json::from_str::<RawDockerStats>(line) {
            let short_id: String = raw.id.chars().take(12).collect();
            let cpu = raw
                .cpu_perc
                .trim()
                .trim_end_matches('%')
                .parse::<f32>()
                .ok();
            let (mem, limit) = parse_mem_usage_pair(&raw.mem_usage);
            map.insert(short_id, ContainerMetrics { cpu, mem, limit });
        }
    }

    Some(map)
}

/// Runs start/stop/restart on a validated container ID.
pub fn run_docker_action(container_id: &str, action: DockerAction) -> Result<String, String> {
    if container_id.is_empty()
        || container_id.len() > 64
        || !container_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return Err("Invalid container identifier".to_string());
    }

    let verb = match action {
        DockerAction::Start => "start",
        DockerAction::Stop => "stop",
        DockerAction::Restart => "restart",
    };

    let output = hidden_command("docker")
        .args([verb, container_id])
        .output()
        .map_err(|e| format!("Failed to execute docker: {e}"))?;

    if output.status.success() {
        Ok(format!("Container {container_id} {verb}ed"))
    } else {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("docker {verb} failed")
        } else {
            err
        })
    }
}

fn parse_docker_ports(raw: &str) -> Vec<String> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    let mut ports: Vec<String> = Vec::new();
    for seg in raw.split(',') {
        let trimmed = seg.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Normalize "0.0.0.0:5432->5432/tcp" -> ":5432 -> 5432"
        let cleaned = trimmed
            .replace("0.0.0.0:", ":")
            .replace("[::]:", ":")
            .replace("127.0.0.1:", ":")
            .replace("/tcp", "");
        if !ports.contains(&cleaned) {
            ports.push(cleaned);
        }
    }
    ports
}

fn parse_mem_usage_pair(raw: &str) -> (Option<u64>, Option<u64>) {
    let mut parts = raw.split('/');
    let used = parts.next().and_then(parse_human_bytes);
    let limit = parts.next().and_then(parse_human_bytes);
    (used, limit)
}

pub fn parse_human_bytes(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let split_idx = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let num: f64 = s[..split_idx].trim().parse().ok()?;
    let unit = s[split_idx..].trim().to_lowercase();

    let multiplier: f64 = match unit.as_str() {
        "b" | "" => 1.0,
        "kb" | "k" => 1_000.0,
        "kib" => 1024.0,
        "mb" | "m" => 1_000_000.0,
        "mib" => 1024.0 * 1024.0,
        "gb" | "g" => 1_000_000_000.0,
        "gib" => 1024.0 * 1024.0 * 1024.0,
        "tb" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };

    Some((num * multiplier) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_docker_human_bytes() {
        assert_eq!(parse_human_bytes("128MiB"), Some(128 * 1024 * 1024));
        assert_eq!(
            parse_human_bytes("1.5GiB"),
            Some((1.5 * 1024.0 * 1024.0 * 1024.0) as u64)
        );
    }

    #[test]
    fn normalizes_docker_port_mappings() {
        let ports = parse_docker_ports("0.0.0.0:5432->5432/tcp, [::]:5432->5432/tcp");
        assert_eq!(ports, vec![":5432->5432"]);
    }
}
