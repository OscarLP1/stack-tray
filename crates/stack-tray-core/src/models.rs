use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiCategory {
    Agent,
    McpServer,
    LocalLlm,
    AiIde,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProcess {
    pub pid: u32,
    pub parent_pid: Option<u32>,
    pub display_name: String,
    pub raw_name: String,
    pub category: AiCategory,
    pub parent_label: Option<String>,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
    pub uptime_secs: u64,
    pub command: String,
    pub cwd: Option<String>,
    pub child_count: usize,
    pub is_zombie: bool,
    pub zombie_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortEntry {
    pub port: u16,
    pub protocol: String,
    pub bind_addr: String,
    pub pid: u32,
    pub process_name: String,
    pub display_name: String,
    pub framework: Option<String>,
    pub project_dir: Option<String>,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
    pub url: Option<String>,
    pub is_dev_port: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: Vec<String>,
    pub cpu_percent: Option<f32>,
    pub memory_bytes: Option<u64>,
    pub memory_limit_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerStatus {
    pub available: bool,
    pub error: Option<String>,
    pub containers: Vec<DockerContainer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackSummary {
    pub ai_count: usize,
    pub mcp_count: usize,
    pub zombie_count: usize,
    pub dev_port_count: usize,
    pub total_port_count: usize,
    pub docker_running_count: usize,
    pub docker_total_count: usize,
    pub tracked_memory_bytes: u64,
    pub reclaimable_zombie_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub timestamp_ms: u64,
    pub host_memory_total_bytes: u64,
    pub host_memory_used_bytes: u64,
    pub host_cpu_percent: f32,
    pub ai_processes: Vec<AiProcess>,
    pub ports: Vec<PortEntry>,
    pub docker: DockerStatus,
    pub summary: StackSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KillResult {
    pub pid: u32,
    pub success: bool,
    pub freed_bytes: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupReport {
    pub killed_count: usize,
    pub failed_count: usize,
    pub freed_bytes: u64,
    pub details: Vec<KillResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockerAction {
    Start,
    Stop,
    Restart,
}
