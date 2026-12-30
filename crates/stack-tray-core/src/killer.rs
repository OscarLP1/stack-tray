use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System};

use crate::models::KillResult;

const PROTECTED_BINARIES: &[&str] = &[
    "system",
    "csrss.exe",
    "lsass.exe",
    "smss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "svchost.exe",
    "explorer.exe",
    "dwm.exe",
    "systemd",
    "launchd",
    "init",
];

/// Safely terminates a target process (and optionally its direct/nested children).
/// Guards against killing critical OS processes or StackTray itself.
pub fn kill_process(
    system: &mut System,
    pid: u32,
    include_children: bool,
    self_pid: u32,
) -> KillResult {
    if pid <= 4 || pid == self_pid {
        return KillResult {
            pid,
            success: false,
            freed_bytes: 0,
            message: format!("Refused to terminate protected PID {pid}"),
        };
    }

    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );

    let target_pid = Pid::from_u32(pid);
    let Some(target) = system.process(target_pid) else {
        return KillResult {
            pid,
            success: false,
            freed_bytes: 0,
            message: format!("Process {pid} is no longer running"),
        };
    };

    let proc_name = target.name().to_string_lossy().to_string();
    let lower_name = proc_name.to_lowercase();
    if PROTECTED_BINARIES.iter().any(|p| *p == lower_name) {
        return KillResult {
            pid,
            success: false,
            freed_bytes: 0,
            message: format!("Refused to terminate protected system process '{proc_name}'"),
        };
    }

    let mut freed_bytes = target.memory();
    let mut pids_to_kill: Vec<Pid> = Vec::new();

    if include_children {
        collect_descendants(system, target_pid, &mut pids_to_kill);
    }
    pids_to_kill.push(target_pid);

    let mut killed_any = false;
    for kill_pid in pids_to_kill {
        if kill_pid.as_u32() == self_pid {
            continue;
        }
        if let Some(p) = system.process(kill_pid) {
            if kill_pid != target_pid {
                freed_bytes = freed_bytes.saturating_add(p.memory());
            }
            let ok = p.kill_with(Signal::Term).unwrap_or(false) || p.kill();
            if ok {
                killed_any = true;
            }
        }
    }

    if killed_any {
        KillResult {
            pid,
            success: true,
            freed_bytes,
            message: format!("Terminated {proc_name} (PID {pid})"),
        }
    } else {
        KillResult {
            pid,
            success: false,
            freed_bytes: 0,
            message: format!("Permission denied or unable to kill {proc_name} (PID {pid})"),
        }
    }
}

fn collect_descendants(system: &System, parent: Pid, out: &mut Vec<Pid>) {
    let children: Vec<Pid> = system
        .processes()
        .iter()
        .filter_map(|(pid, proc_)| {
            if proc_.parent() == Some(parent) && !out.contains(pid) {
                Some(*pid)
            } else {
                None
            }
        })
        .collect();

    for child in children {
        collect_descendants(system, child, out);
        out.push(child);
    }
}
