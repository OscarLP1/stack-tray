use std::collections::{HashMap, HashSet};
use sysinfo::{Pid, Process, System};

use crate::models::{AiCategory, AiProcess};

struct RawProcessInfo {
    pid: u32,
    parent_pid: Option<u32>,
    name: String,
    cmd: String,
    cwd: Option<String>,
    memory_bytes: u64,
    cpu_percent: f32,
    uptime_secs: u64,
}

/// Scans all running processes and extracts AI agents, local LLM servers,
/// MCP servers (translating generic node/python/uvx commands into human names),
/// and aggregated AI IDE sessions.
pub fn detect_ai_processes(system: &System, self_pid: u32) -> Vec<AiProcess> {
    let mut live_pids: HashSet<u32> = HashSet::new();
    let mut pid_names: HashMap<u32, String> = HashMap::new();
    let mut all_procs: Vec<RawProcessInfo> = Vec::new();

    for (pid, proc_) in system.processes() {
        let pid_u32 = pid.as_u32();
        live_pids.insert(pid_u32);
        let name = proc_.name().to_string_lossy().to_string();
        pid_names.insert(pid_u32, name.clone());

        if pid_u32 == self_pid {
            continue;
        }

        let cmd = join_cmd(proc_);
        let cwd = proc_.cwd().map(|p| p.to_string_lossy().to_string());
        all_procs.push(RawProcessInfo {
            pid: pid_u32,
            parent_pid: proc_.parent().map(|p| p.as_u32()),
            name,
            cmd,
            cwd,
            memory_bytes: proc_.memory(),
            cpu_percent: proc_.cpu_usage(),
            uptime_secs: proc_.run_time(),
        });
    }

    let mut results: Vec<AiProcess> = Vec::new();
    let mut ide_groups: HashMap<String, AiProcess> = HashMap::new();

    for p in &all_procs {
        let name_lower = p.name.to_lowercase();
        let cmd_lower = p.cmd.to_lowercase();

        // 1. Check MCP Servers first (they often run inside node/python/npx/uvx)
        if let Some(mcp_name) = extract_mcp_name(&name_lower, &cmd_lower, &p.cmd) {
            let parent_alive = p
                .parent_pid
                .map(|pp| live_pids.contains(&pp))
                .unwrap_or(false);
            let parent_label = p
                .parent_pid
                .and_then(|pp| pid_names.get(&pp))
                .map(|n| friendly_parent_name(n));

            let (is_zombie, zombie_reason) = if p.parent_pid.is_some() && !parent_alive {
                (true, Some("Parent exited (orphaned MCP)".to_string()))
            } else {
                (false, None)
            };

            results.push(AiProcess {
                pid: p.pid,
                parent_pid: p.parent_pid,
                display_name: mcp_name,
                raw_name: p.name.clone(),
                category: AiCategory::McpServer,
                parent_label: if parent_alive {
                    parent_label
                } else {
                    Some("Orphaned".to_string())
                },
                memory_bytes: p.memory_bytes,
                cpu_percent: p.cpu_percent,
                uptime_secs: p.uptime_secs,
                command: truncate_cmd(&p.cmd, 220),
                cwd: p.cwd.clone(),
                child_count: 0,
                is_zombie,
                zombie_reason,
            });
            continue;
        }

        // 2. Check Local LLM inference servers
        if let Some(llm_name) = classify_local_llm(&name_lower, &cmd_lower) {
            results.push(AiProcess {
                pid: p.pid,
                parent_pid: p.parent_pid,
                display_name: llm_name,
                raw_name: p.name.clone(),
                category: AiCategory::LocalLlm,
                parent_label: p
                    .parent_pid
                    .and_then(|pp| pid_names.get(&pp))
                    .map(|n| friendly_parent_name(n)),
                memory_bytes: p.memory_bytes,
                cpu_percent: p.cpu_percent,
                uptime_secs: p.uptime_secs,
                command: truncate_cmd(&p.cmd, 220),
                cwd: p.cwd.clone(),
                child_count: 0,
                is_zombie: false,
                zombie_reason: None,
            });
            continue;
        }

        // 3. Check AI Coding Agents & CLI Assistants
        if let Some(agent_name) = classify_ai_agent(&name_lower, &cmd_lower) {
            // Skip Chromium renderer/GPU helpers for desktop agents (handled in AI IDE group)
            if is_electron_helper(&cmd_lower) {
                continue;
            }
            results.push(AiProcess {
                pid: p.pid,
                parent_pid: p.parent_pid,
                display_name: agent_name,
                raw_name: p.name.clone(),
                category: AiCategory::Agent,
                parent_label: p
                    .parent_pid
                    .and_then(|pp| pid_names.get(&pp))
                    .map(|n| friendly_parent_name(n)),
                memory_bytes: p.memory_bytes,
                cpu_percent: p.cpu_percent,
                uptime_secs: p.uptime_secs,
                command: truncate_cmd(&p.cmd, 220),
                cwd: p.cwd.clone(),
                child_count: 0,
                is_zombie: false,
                zombie_reason: None,
            });
            continue;
        }

        // 4. Aggregate AI IDEs (so 12 Electron renderer processes show as 1 clean row with summed RAM!)
        if let Some(ide_name) = classify_ai_ide(&name_lower, &cmd_lower) {
            let is_helper = is_electron_helper(&cmd_lower);
            let entry = ide_groups
                .entry(ide_name.clone())
                .or_insert_with(|| AiProcess {
                    pid: p.pid,
                    parent_pid: p.parent_pid,
                    display_name: ide_name,
                    raw_name: p.name.clone(),
                    category: AiCategory::AiIde,
                    parent_label: None,
                    memory_bytes: 0,
                    cpu_percent: 0.0,
                    uptime_secs: p.uptime_secs,
                    command: truncate_cmd(&p.cmd, 220),
                    cwd: p.cwd.clone(),
                    child_count: 0,
                    is_zombie: false,
                    zombie_reason: None,
                });

            entry.memory_bytes = entry.memory_bytes.saturating_add(p.memory_bytes);
            entry.cpu_percent += p.cpu_percent;
            entry.child_count += 1;
            if p.uptime_secs > entry.uptime_secs {
                entry.uptime_secs = p.uptime_secs;
            }
            // Prefer the non-helper root process as the primary PID
            if !is_helper {
                entry.pid = p.pid;
                entry.parent_pid = p.parent_pid;
                entry.command = truncate_cmd(&p.cmd, 220);
            }
        }
    }

    // Flag duplicate idle MCP servers (same display_name, >1 instance, 0% CPU, >30 min old)
    let mut mcp_counts: HashMap<String, usize> = HashMap::new();
    for item in &results {
        if item.category == AiCategory::McpServer {
            *mcp_counts.entry(item.display_name.clone()).or_insert(0) += 1;
        }
    }
    let mut seen_primary_mcp: HashSet<String> = HashSet::new();
    // Sort newest first temporarily so oldest idle duplicates get flagged as zombies
    results.sort_by_key(|a| a.uptime_secs);
    for item in &mut results {
        if item.category == AiCategory::McpServer && !item.is_zombie {
            let count = mcp_counts.get(&item.display_name).copied().unwrap_or(0);
            if count > 1
                && !seen_primary_mcp.insert(item.display_name.clone())
                && item.cpu_percent < 0.2
                && item.uptime_secs > 1800
            {
                item.is_zombie = true;
                item.zombie_reason = Some(format!("Duplicate idle instance ({count} running)"));
            }
        }
    }

    results.extend(ide_groups.into_values());

    // Final sort: Zombies first, then MCP servers / Agents / Local LLMs / IDEs, then by RAM descending
    results.sort_by(|a, b| {
        b.is_zombie
            .cmp(&a.is_zombie)
            .then_with(|| category_rank(a.category).cmp(&category_rank(b.category)))
            .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
    });

    results
}

fn category_rank(cat: AiCategory) -> u8 {
    match cat {
        AiCategory::McpServer => 0,
        AiCategory::Agent => 1,
        AiCategory::LocalLlm => 2,
        AiCategory::AiIde => 3,
    }
}

fn join_cmd(proc_: &Process) -> String {
    proc_
        .cmd()
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

fn truncate_cmd(cmd: &str, max_len: usize) -> String {
    if cmd.chars().count() <= max_len {
        cmd.to_string()
    } else {
        let truncated: String = cmd.chars().take(max_len).collect();
        format!("{truncated}…")
    }
}

fn is_electron_helper(cmd_lower: &str) -> bool {
    cmd_lower.contains("--type=renderer")
        || cmd_lower.contains("--type=gpu-process")
        || cmd_lower.contains("--type=utility")
        || cmd_lower.contains("--type=zygote")
        || cmd_lower.contains("--type=crashpad")
        || cmd_lower.contains("--type=broker")
}

fn friendly_parent_name(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("cursor") {
        "Cursor".to_string()
    } else if lower.contains("antigravity") {
        "Antigravity".to_string()
    } else if lower.contains("windsurf") {
        "Windsurf".to_string()
    } else if lower.contains("claude") {
        "Claude".to_string()
    } else if lower.contains("code") {
        "VS Code".to_string()
    } else if lower.contains("opencode") {
        "OpenCode".to_string()
    } else if lower.contains("zed") {
        "Zed".to_string()
    } else if lower.contains("windowsterminal") || lower.contains("wt.exe") {
        "Windows Terminal".to_string()
    } else if lower.contains("powershell") || lower.contains("pwsh") {
        "PowerShell".to_string()
    } else if lower.contains("cmd.exe") {
        "CMD".to_string()
    } else {
        raw.trim_end_matches(".exe").to_string()
    }
}

/// Extracts a clean MCP server name from command line arguments if the process
/// is running a Model Context Protocol server.
pub fn extract_mcp_name(name_lower: &str, cmd_lower: &str, cmd_raw: &str) -> Option<String> {
    let cmd_norm = cmd_raw.replace('\\', "/");
    let cmd_norm_lower = cmd_norm.to_lowercase();

    let looks_like_mcp = name_lower.contains("mcp")
        || cmd_norm_lower.contains("@modelcontextprotocol/")
        || cmd_norm_lower.contains("mcp-server")
        || cmd_norm_lower.contains("mcp_server")
        || cmd_norm_lower.contains("-mcp")
        || cmd_norm_lower.contains("_mcp")
        || cmd_norm_lower.contains("fastmcp")
        || cmd_norm_lower.contains("mcp-remote")
        || cmd_norm_lower.contains("/mcp/")
        || cmd_norm_lower.contains("/mcp@")
        || cmd_norm_lower.contains("/mcp ")
        || cmd_norm_lower.ends_with("/mcp")
        || cmd_norm_lower.contains(" mcp ");

    if !looks_like_mcp {
        return None;
    }

    // Avoid false positive on browser tabs or editors simply opening a file named mcp.md
    if is_electron_helper(cmd_lower)
        || name_lower.contains("chrome")
        || name_lower.contains("msedge")
        || name_lower.contains("firefox")
    {
        return None;
    }

    // Try extracting scoped npm package: @modelcontextprotocol/server-postgres -> postgres-mcp
    for token in cmd_norm.split_whitespace() {
        let clean = token.trim_matches(|c| c == '"' || c == '\'');
        let lower = clean.to_lowercase();

        const OFFICIAL_MCP_PREFIX: &str = "@modelcontextprotocol/server-";
        if let Some(idx) = lower.find(OFFICIAL_MCP_PREFIX) {
            let suffix = &lower[idx + OFFICIAL_MCP_PREFIX.len()..];
            let pkg = suffix.split(['@', '/']).next().unwrap_or(suffix).trim();
            if !pkg.is_empty() {
                return Some(format!("{pkg}-mcp"));
            }
        }

        // Scoped package anywhere in token: @playwright/mcp@latest or .../node_modules/@playwright/mcp/cli.js
        if let Some(at_idx) = clean.find('@') {
            let scoped = &clean[at_idx..];
            let scoped_lower = scoped.to_lowercase();
            if scoped_lower.contains("mcp") {
                let without_ver = strip_npm_version(scoped);
                let parts: Vec<&str> = without_ver.split('/').collect();
                if parts.len() >= 2 {
                    let scope = parts[0].trim_start_matches('@');
                    let pkg = strip_npm_version(parts[1]);
                    if !scope.is_empty() && !pkg.is_empty() {
                        if pkg.eq_ignore_ascii_case("mcp")
                            || pkg.eq_ignore_ascii_case("mcp-server")
                            || pkg.eq_ignore_ascii_case("mcp_server")
                        {
                            return Some(format!("{scope}-mcp"));
                        }
                        if pkg.to_lowercase().contains("mcp") {
                            return Some(pkg.to_string());
                        }
                    }
                }
            }
        }

        // Direct token containing mcp-server-* or *-mcp
        let last_seg = clean.rsplit('/').next().unwrap_or(clean);
        let seg_no_ver = strip_npm_version(last_seg)
            .trim_end_matches(".exe")
            .trim_end_matches(".js")
            .trim_end_matches(".mjs")
            .trim_end_matches(".cjs")
            .trim_end_matches(".py");
        let seg_lower = seg_no_ver.to_lowercase();

        if let Some(rest) = seg_lower.strip_prefix("mcp-server-") {
            if !rest.is_empty() {
                return Some(format!("{rest}-mcp"));
            }
        }
        if let Some(rest) = seg_lower.strip_prefix("mcp_server_") {
            if !rest.is_empty() {
                return Some(format!("{rest}-mcp"));
            }
        }
        if (seg_lower.ends_with("-mcp")
            || seg_lower.ends_with("_mcp")
            || seg_lower.contains("mcp-"))
            && seg_lower != "mcp"
            && !seg_lower.starts_with("--")
        {
            return Some(seg_no_ver.replace('_', "-"));
        }
    }

    // Fallback to executable name if it contains mcp or is a known CLI running in mcp-server mode
    let base = name_lower.trim_end_matches(".exe");
    if base.contains("mcp") {
        return Some(base.to_string());
    }
    if matches!(
        base,
        "codex" | "claude" | "opencode" | "gemini" | "goose" | "cursor" | "windsurf"
    ) {
        return Some(format!("{base}-mcp"));
    }

    Some(format!("MCP Server ({base})"))
}

fn strip_npm_version(token: &str) -> &str {
    // Handles "@scope/pkg@1.2.3" and "pkg@latest"
    if let Some(rest) = token.strip_prefix('@') {
        if let Some(at_pos) = rest.find('@') {
            return &token[..at_pos + 1];
        }
        return token;
    }
    token.split('@').next().unwrap_or(token)
}

pub fn classify_local_llm(name_lower: &str, cmd_lower: &str) -> Option<String> {
    if name_lower.contains("ollama")
        || cmd_lower.contains("ollama serve")
        || cmd_lower.contains("ollama_llama")
    {
        if cmd_lower.contains("runner") || name_lower.contains("llama_server") {
            return Some("Ollama Model Runner".to_string());
        }
        return Some("Ollama".to_string());
    }
    if name_lower.contains("llama-server")
        || name_lower.contains("llama_server")
        || cmd_lower.contains("llama-server")
    {
        return Some("llama.cpp Server".to_string());
    }
    if name_lower == "lm studio.exe"
        || name_lower == "lm-studio"
        || name_lower == "lms.exe"
        || name_lower == "lms"
    {
        return Some("LM Studio".to_string());
    }
    if cmd_lower.contains("vllm.entrypoints") || name_lower.contains("vllm") {
        return Some("vLLM Server".to_string());
    }
    if cmd_lower.contains("sglang.launch_server") {
        return Some("SGLang Server".to_string());
    }
    if cmd_lower.contains("comfyui") || cmd_lower.contains("main.py") && cmd_lower.contains("comfy")
    {
        return Some("ComfyUI".to_string());
    }
    if cmd_lower.contains("mlx_lm.server") {
        return Some("MLX LM Server".to_string());
    }
    if name_lower.contains("jan.exe") || cmd_lower.contains("cortex-cpp") {
        return Some("Jan Local AI".to_string());
    }
    None
}

pub fn classify_ai_agent(name_lower: &str, cmd_lower: &str) -> Option<String> {
    if name_lower == "claude.exe"
        || name_lower == "claude"
        || cmd_lower.contains("@anthropic-ai/claude-code")
        || cmd_lower.contains("claude-code")
    {
        return Some("Claude Code".to_string());
    }
    if name_lower.starts_with("opencode") || cmd_lower.contains("opencode") {
        return Some("OpenCode".to_string());
    }
    if name_lower == "codex.exe" || name_lower == "codex" || cmd_lower.contains("@openai/codex") {
        return Some("Codex CLI".to_string());
    }
    if name_lower.starts_with("aider")
        || cmd_lower.contains("aider-chat")
        || cmd_lower.contains(" aider ")
    {
        return Some("Aider".to_string());
    }
    if cmd_lower.contains("@google/gemini-cli") || name_lower == "gemini-cli.exe" {
        return Some("Gemini CLI".to_string());
    }
    if name_lower == "goose.exe" || name_lower == "goose" {
        return Some("Goose Agent".to_string());
    }
    if name_lower.contains("copilot-language-server")
        || cmd_lower.contains("copilot-language-server")
    {
        return Some("GitHub Copilot LS".to_string());
    }
    if name_lower.contains("language_server") && cmd_lower.contains("antigravity") {
        return Some("Antigravity Agent".to_string());
    }
    if name_lower.contains("language_server")
        && (cmd_lower.contains("codeium") || cmd_lower.contains("windsurf"))
    {
        return Some("Windsurf Cascade".to_string());
    }
    None
}

pub fn classify_ai_ide(name_lower: &str, cmd_lower: &str) -> Option<String> {
    if name_lower == "cursor.exe" || name_lower == "cursor" {
        return Some("Cursor".to_string());
    }
    if name_lower == "windsurf.exe" || name_lower == "windsurf" {
        return Some("Windsurf".to_string());
    }
    if name_lower == "antigravity.exe" || name_lower == "antigravity" {
        return Some("Antigravity".to_string());
    }
    if name_lower == "zed.exe" || name_lower == "zed" {
        return Some("Zed".to_string());
    }
    if name_lower == "claude desktop.exe"
        || (name_lower == "claude.exe" && cmd_lower.contains("electron"))
    {
        return Some("Claude Desktop".to_string());
    }
    None
}

/// Helper used by `ports.rs` to check if a PID exists in the system.
pub fn process_exists(system: &System, pid: u32) -> bool {
    system.process(Pid::from_u32(pid)).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_official_mcp_package_name() {
        let cmd = "node.exe C:\\Users\\dev\\AppData\\npm-cache\\_npx\\node_modules\\@modelcontextprotocol\\server-postgres\\dist\\index.js";
        let name = extract_mcp_name("node.exe", &cmd.to_lowercase(), cmd);
        assert_eq!(name.as_deref(), Some("postgres-mcp"));
    }

    #[test]
    fn extracts_scoped_mcp_package_name() {
        let cmd = "npx -y @playwright/mcp@latest --headless";
        let name = extract_mcp_name("node.exe", &cmd.to_lowercase(), cmd);
        assert_eq!(name.as_deref(), Some("playwright-mcp"));
    }

    #[test]
    fn extracts_uvx_mcp_server_name() {
        let cmd = "uvx mcp-server-fetch";
        let name = extract_mcp_name("uvx.exe", &cmd.to_lowercase(), cmd);
        assert_eq!(name.as_deref(), Some("fetch-mcp"));
    }

    #[test]
    fn classifies_local_llms_and_agents() {
        assert_eq!(
            classify_local_llm("ollama.exe", "ollama.exe serve").as_deref(),
            Some("Ollama")
        );
        assert_eq!(
            classify_ai_agent("node.exe", "node /usr/bin/@anthropic-ai/claude-code").as_deref(),
            Some("Claude Code")
        );
        assert_eq!(
            classify_ai_agent("opencode.exe", "opencode").as_deref(),
            Some("OpenCode")
        );
    }

    #[test]
    fn handles_non_ascii_unicode_paths_without_panicking() {
        // Turkish capital dotted I ('İ') expands in UTF-8 byte length when lowercased
        let cmd = "node.exe C:\\Users\\İbrahim\\@modelcontextprotocol\\server-postgres\\index.js";
        let name = extract_mcp_name("node.exe", &cmd.to_lowercase(), cmd);
        assert_eq!(name.as_deref(), Some("postgres-mcp"));
    }

    #[test]
    fn ignores_browser_windows_for_mcp_detection() {
        let cmd = "chrome.exe https://github.com/modelcontextprotocol/servers";
        assert_eq!(
            extract_mcp_name("chrome.exe", &cmd.to_lowercase(), cmd),
            None
        );
    }
}
