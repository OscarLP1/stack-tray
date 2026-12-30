use stack_tray_core::StackMonitor;
use std::time::Instant;

fn main() {
    let mut monitor = StackMonitor::new();
    let t0 = Instant::now();
    let snap = monitor.snapshot(true);
    let elapsed = t0.elapsed();

    println!(
        "=== StackTray Live Scan ({:.1} ms) ===",
        elapsed.as_secs_f64() * 1000.0
    );
    println!(
        "Host: CPU {:.1}% | RAM {:.1}/{:.1} GB",
        snap.host_cpu_percent,
        snap.host_memory_used_bytes as f64 / 1073741824.0,
        snap.host_memory_total_bytes as f64 / 1073741824.0,
    );
    println!(
        "Summary: {} AI/MCP ({} MCPs, {} zombies) | {} dev ports ({} total) | {} running Docker containers",
        snap.summary.ai_count,
        snap.summary.mcp_count,
        snap.summary.zombie_count,
        snap.summary.dev_port_count,
        snap.summary.total_port_count,
        snap.summary.docker_running_count
    );

    println!("\n--- AI & MCP Processes ---");
    for p in &snap.ai_processes {
        println!(
            "  [{:?}] {} (PID {}, raw={}, {:.1} MB, zombie={})",
            p.category,
            p.display_name,
            p.pid,
            p.raw_name,
            p.memory_bytes as f64 / 1048576.0,
            p.is_zombie
        );
    }

    println!("\n--- Dev Ports ---");
    for p in snap.ports.iter().filter(|p| p.is_dev_port) {
        println!(
            "  :{} -> {} (PID {}, {}, {:.1} MB)",
            p.port,
            p.display_name,
            p.pid,
            p.process_name,
            p.memory_bytes as f64 / 1048576.0
        );
    }

    println!("\n--- Docker ---");
    if snap.docker.available {
        for c in &snap.docker.containers {
            println!("  {} [{}] {} ({})", c.name, c.state, c.image, c.status);
        }
    } else {
        println!("  Docker unavailable: {:?}", snap.docker.error);
    }
}
