pub mod ai_detector;
pub mod docker;
pub mod killer;
pub mod models;
pub mod ports;

use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::{
    CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System,
};

use models::{AiCategory, CleanupReport, DockerAction, KillResult, StackSummary, SystemSnapshot};

/// Stateful monitoring engine that retains `sysinfo::System` between polls
/// so CPU deltas and memory metrics are fast and accurate.
pub struct StackMonitor {
    system: System,
    self_pid: u32,
}

impl Default for StackMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl StackMonitor {
    pub fn new() -> Self {
        // Keep constructor lightweight so UI startup is instant; `snapshot()` runs the full
        // process scan asynchronously on a background worker thread.
        let mut system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything()),
        );
        system.refresh_cpu_usage();
        Self {
            system,
            self_pid: std::process::id(),
        }
    }

    /// Captures a full snapshot of AI/MCP processes, listening dev ports, and Docker containers.
    pub fn snapshot(&mut self, include_docker_stats: bool) -> SystemSnapshot {
        // Run Docker inspection on a scoped background thread while refreshing OS processes
        let docker = std::thread::scope(|s| {
            let docker_handle = s.spawn(|| docker::fetch_docker_status(include_docker_stats));

            self.system.refresh_memory();
            self.system.refresh_cpu_usage();
            self.system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::everything(),
            );

            docker_handle
                .join()
                .unwrap_or_else(|_| models::DockerStatus {
                    available: false,
                    error: Some("Docker probe panicked".to_string()),
                    containers: Vec::new(),
                })
        });

        let ai_processes = ai_detector::detect_ai_processes(&self.system, self.self_pid);
        let port_entries = ports::scan_listening_ports(&self.system, self.self_pid);

        // Sum unique tracked memory across AI processes and dev ports without double counting
        let mut counted_pids: HashSet<u32> = HashSet::new();
        let mut tracked_memory_bytes: u64 = 0;
        let mut reclaimable_zombie_bytes: u64 = 0;
        let mut mcp_count = 0;
        let mut zombie_count = 0;

        for p in &ai_processes {
            if counted_pids.insert(p.pid) {
                tracked_memory_bytes = tracked_memory_bytes.saturating_add(p.memory_bytes);
            }
            if p.category == AiCategory::McpServer {
                mcp_count += 1;
            }
            if p.is_zombie {
                zombie_count += 1;
                reclaimable_zombie_bytes = reclaimable_zombie_bytes.saturating_add(p.memory_bytes);
            }
        }

        let mut dev_port_count = 0;
        for port in &port_entries {
            if port.is_dev_port {
                dev_port_count += 1;
                if counted_pids.insert(port.pid) {
                    tracked_memory_bytes = tracked_memory_bytes.saturating_add(port.memory_bytes);
                }
            }
        }

        let docker_running_count = docker
            .containers
            .iter()
            .filter(|c| c.state == "running")
            .count();

        let summary = StackSummary {
            ai_count: ai_processes.len(),
            mcp_count,
            zombie_count,
            dev_port_count,
            total_port_count: port_entries.len(),
            docker_running_count,
            docker_total_count: docker.containers.len(),
            tracked_memory_bytes,
            reclaimable_zombie_bytes,
        };

        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        SystemSnapshot {
            timestamp_ms,
            host_memory_total_bytes: self.system.total_memory(),
            host_memory_used_bytes: self.system.used_memory(),
            host_cpu_percent: self.system.global_cpu_usage(),
            ai_processes,
            ports: port_entries,
            docker,
            summary,
        }
    }

    pub fn kill_process(&mut self, pid: u32, include_children: bool) -> KillResult {
        killer::kill_process(&mut self.system, pid, include_children, self.self_pid)
    }

    pub fn clean_zombies(&mut self) -> CleanupReport {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::everything(),
        );
        let ai_procs = ai_detector::detect_ai_processes(&self.system, self.self_pid);
        let zombie_pids: Vec<u32> = ai_procs
            .into_iter()
            .filter(|p| p.is_zombie)
            .map(|p| p.pid)
            .collect();

        let mut killed_count = 0;
        let mut failed_count = 0;
        let mut freed_bytes = 0u64;
        let mut details = Vec::new();

        for pid in zombie_pids {
            let res = killer::kill_process(&mut self.system, pid, true, self.self_pid);
            if res.success {
                killed_count += 1;
                freed_bytes = freed_bytes.saturating_add(res.freed_bytes);
            } else {
                failed_count += 1;
            }
            details.push(res);
        }

        CleanupReport {
            killed_count,
            failed_count,
            freed_bytes,
            details,
        }
    }

    pub fn docker_action(
        &self,
        container_id: &str,
        action: DockerAction,
    ) -> Result<String, String> {
        docker::run_docker_action(container_id, action)
    }
}
