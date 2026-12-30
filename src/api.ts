import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  CleanupReport,
  DockerAction,
  InstallOptions,
  InstallOutcome,
  InstallerInfo,
  KillResult,
  PlacementMode,
  StackSummary,
  SystemSnapshot,
} from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);

export async function getSnapshot(
  includeDockerStats = true
): Promise<SystemSnapshot> {
  if (!isTauriRuntime()) {
    return buildDemoSnapshot();
  }
  return invoke<SystemSnapshot>("get_snapshot", { includeDockerStats });
}

export async function killProcess(
  pid: number,
  includeChildren = true
): Promise<KillResult> {
  if (!isTauriRuntime()) {
    return {
      pid,
      success: true,
      freedBytes: 148 * 1024 * 1024,
      message: `Demo: terminated PID ${pid}`,
    };
  }
  return invoke<KillResult>("kill_process", { pid, includeChildren });
}

export async function cleanZombies(): Promise<CleanupReport> {
  if (!isTauriRuntime()) {
    return {
      killedCount: 1,
      failedCount: 0,
      freedBytes: 214 * 1024 * 1024,
      details: [],
    };
  }
  return invoke<CleanupReport>("clean_zombies");
}

export async function dockerAction(
  containerId: string,
  action: DockerAction
): Promise<string> {
  if (!isTauriRuntime()) {
    return `Demo: ${action} container ${containerId}`;
  }
  return invoke<string>("docker_action", { containerId, action });
}

export async function openExternalUrl(url: string): Promise<void> {
  if (!isTauriRuntime()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  await openUrl(url);
}

export async function hideWindow(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("hide_window");
  }
}

export async function quitApp(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("quit_app");
  }
}

export async function getPlacementMode(): Promise<PlacementMode> {
  if (!isTauriRuntime()) return "tray";
  return invoke<PlacementMode>("get_placement_mode");
}

export async function setPlacementMode(mode: PlacementMode): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("set_placement_mode", { mode });
  }
}

export async function toggleMainPopover(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("toggle_main_popover");
  }
}

export async function getCachedSummary(): Promise<StackSummary | null> {
  if (!isTauriRuntime()) {
    return buildDemoSnapshot().summary;
  }
  return invoke<StackSummary | null>("get_cached_summary");
}

export async function syncTheme(theme: "dark" | "light"): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("sync_theme", { theme });
  }
}

export async function getSyncedTheme(): Promise<"dark" | "light"> {
  if (!isTauriRuntime()) return "dark";
  const t = await invoke<string>("get_theme");
  return t === "light" ? "light" : "dark";
}

export async function getAutostart(): Promise<boolean> {
  if (!isTauriRuntime()) return true;
  return invoke<boolean>("get_autostart");
}

export async function setAutostart(enabled: boolean): Promise<boolean> {
  if (!isTauriRuntime()) return enabled;
  return invoke<boolean>("set_autostart", { enabled });
}

export async function getInstallerInfo(): Promise<InstallerInfo> {
  if (!isTauriRuntime()) {
    return {
      version: "0.1.0",
      defaultInstallDir: "C:\\Users\\dev\\AppData\\Local\\Programs\\StackTray",
      existingInstallDir: null,
      existingVersion: null,
      autostartEnabled: true,
      binarySizeBytes: 4_060_000,
      initialAction: "install",
      placementMode: "tray",
    };
  }
  return invoke<InstallerInfo>("get_installer_info");
}

export async function pickInstallFolder(
  initialDir?: string
): Promise<string | null> {
  if (!isTauriRuntime()) return initialDir ?? null;
  return invoke<string | null>("pick_install_folder", {
    initialDir: initialDir ?? null,
  });
}

export async function runInstall(
  options: InstallOptions
): Promise<InstallOutcome> {
  if (!isTauriRuntime()) {
    return {
      success: true,
      installedExe: `${options.installDir}\\stack-tray.exe`,
      installDir: options.installDir,
      message: `Installed to ${options.installDir}`,
    };
  }
  return invoke<InstallOutcome>("run_install", { options });
}

export async function runUninstall(installDir?: string): Promise<string> {
  if (!isTauriRuntime()) {
    return "Removed StackTray cleanly";
  }
  return invoke<string>("run_uninstall", { installDir: installDir ?? null });
}

export async function launchInstalledApp(
  exePath: string,
  background = false
): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("launch_installed_app", { exePath, background });
  }
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx++;
  }
  return idx >= 3 ? `${value.toFixed(1)} ${units[idx]}` : `${Math.round(value)} ${units[idx]}`;
}

export function formatUptime(secs: number): string {
  if (secs < 60) return `${secs}s`;
  const mins = Math.floor(secs / 60);
  if (mins < 60) return `${mins}m`;
  const hours = Math.floor(mins / 60);
  if (hours < 24) return `${hours}h ${mins % 60}m`;
  const days = Math.floor(hours / 24);
  return `${days}d ${hours % 24}h`;
}

function buildDemoSnapshot(): SystemSnapshot {
  const aiProcesses = [
    {
      pid: 28410,
      parentPid: 1102,
      displayName: "playwright-mcp",
      rawName: "node.exe",
      category: "mcp_server" as const,
      parentLabel: "Orphaned",
      memoryBytes: 214 * 1024 * 1024,
      cpuPercent: 0.0,
      uptimeSecs: 5420,
      command: "npx -y @playwright/mcp@latest --headless",
      cwd: "C:\\Users\\dev\\projects\\saas-web",
      childCount: 0,
      isZombie: true,
      zombieReason: "Parent exited (orphaned MCP)",
    },
    {
      pid: 19244,
      parentPid: 9840,
      displayName: "postgres-mcp",
      rawName: "node.exe",
      category: "mcp_server" as const,
      parentLabel: "Cursor",
      memoryBytes: 96 * 1024 * 1024,
      cpuPercent: 0.2,
      uptimeSecs: 1840,
      command: "node @modelcontextprotocol/server-postgres postgresql://localhost/app",
      cwd: "C:\\Users\\dev\\projects\\api",
      childCount: 0,
      isZombie: false,
      zombieReason: null,
    },
    {
      pid: 14102,
      parentPid: 4012,
      displayName: "Claude Code",
      rawName: "node.exe",
      category: "agent" as const,
      parentLabel: "Windows Terminal",
      memoryBytes: 268 * 1024 * 1024,
      cpuPercent: 3.4,
      uptimeSecs: 910,
      command: "node @anthropic-ai/claude-code",
      cwd: "C:\\Users\\dev\\projects\\stack-tray",
      childCount: 0,
      isZombie: false,
      zombieReason: null,
    },
    {
      pid: 16490,
      parentPid: 4012,
      displayName: "Codex CLI",
      rawName: "codex.exe",
      category: "agent" as const,
      parentLabel: "Windows Terminal",
      memoryBytes: 184 * 1024 * 1024,
      cpuPercent: 1.2,
      uptimeSecs: 1420,
      command: "codex.exe --full-auto",
      cwd: "C:\\Users\\dev\\projects\\stack-tray",
      childCount: 0,
      isZombie: false,
      zombieReason: null,
    },
    {
      pid: 6220,
      parentPid: 1200,
      displayName: "Ollama",
      rawName: "ollama.exe",
      category: "local_llm" as const,
      parentLabel: "explorer",
      memoryBytes: 3_480 * 1024 * 1024,
      cpuPercent: 1.8,
      uptimeSecs: 14400,
      command: "ollama.exe serve",
      cwd: null,
      childCount: 0,
      isZombie: false,
      zombieReason: null,
    },
    {
      pid: 9840,
      parentPid: 1200,
      displayName: "Cursor",
      rawName: "Cursor.exe",
      category: "ai_ide" as const,
      parentLabel: null,
      memoryBytes: 1_120 * 1024 * 1024,
      cpuPercent: 4.1,
      uptimeSecs: 7200,
      command: "Cursor.exe",
      cwd: "C:\\Users\\dev\\projects\\stack-tray",
      childCount: 9,
      isZombie: false,
      zombieReason: null,
    },
  ];

  const ports = [
    {
      port: 3000,
      protocol: "TCP",
      bindAddr: "127.0.0.1",
      pid: 31020,
      processName: "node.exe",
      displayName: "Next.js · landing-v2",
      framework: "Next.js",
      projectDir: "C:\\Users\\dev\\projects\\landing-v2",
      memoryBytes: 412 * 1024 * 1024,
      cpuPercent: 1.1,
      url: "http://localhost:3000",
      isDevPort: true,
    },
    {
      port: 5173,
      protocol: "TCP",
      bindAddr: "127.0.0.1",
      pid: 32844,
      processName: "node.exe",
      displayName: "Vite · stack-tray",
      framework: "Vite",
      projectDir: "C:\\Users\\dev\\projects\\stack-tray",
      memoryBytes: 124 * 1024 * 1024,
      cpuPercent: 0.4,
      url: "http://localhost:5173",
      isDevPort: true,
    },
    {
      port: 5432,
      protocol: "TCP",
      bindAddr: "0.0.0.0",
      pid: 7420,
      processName: "postgres.exe",
      displayName: "PostgreSQL",
      framework: "PostgreSQL",
      projectDir: null,
      memoryBytes: 185 * 1024 * 1024,
      cpuPercent: 0.3,
      url: null,
      isDevPort: true,
    },
    {
      port: 8000,
      protocol: "TCP",
      bindAddr: "127.0.0.1",
      pid: 27912,
      processName: "python.exe",
      displayName: "FastAPI · billing-api",
      framework: "FastAPI",
      projectDir: "C:\\Users\\dev\\projects\\billing-api",
      memoryBytes: 156 * 1024 * 1024,
      cpuPercent: 0.7,
      url: "http://localhost:8000",
      isDevPort: true,
    },
    {
      port: 11434,
      protocol: "TCP",
      bindAddr: "127.0.0.1",
      pid: 6220,
      processName: "ollama.exe",
      displayName: "Ollama",
      framework: "Ollama",
      projectDir: null,
      memoryBytes: 3_480 * 1024 * 1024,
      cpuPercent: 1.8,
      url: "http://localhost:11434",
      isDevPort: true,
    },
  ];

  const containers = [
    {
      id: "a84f92c1e01b",
      name: "app-postgres-1",
      image: "postgres:16-alpine",
      state: "running",
      status: "Up 3 hours",
      ports: [":5432->5432"],
      cpuPercent: 0.6,
      memoryBytes: 142 * 1024 * 1024,
      memoryLimitBytes: 8 * 1024 * 1024 * 1024,
    },
    {
      id: "c12098fe41d2",
      name: "app-redis-1",
      image: "redis:7-alpine",
      state: "running",
      status: "Up 3 hours",
      ports: [":6379->6379"],
      cpuPercent: 0.1,
      memoryBytes: 24 * 1024 * 1024,
      memoryLimitBytes: 8 * 1024 * 1024 * 1024,
    },
    {
      id: "f93b018a77de",
      name: "local-qdrant",
      image: "qdrant/qdrant:latest",
      state: "running",
      status: "Up 48 minutes",
      ports: [":6333->6333", ":6334->6334"],
      cpuPercent: 1.4,
      memoryBytes: 318 * 1024 * 1024,
      memoryLimitBytes: 8 * 1024 * 1024 * 1024,
    },
    {
      id: "e512c009ba11",
      name: "dev-mailpit",
      image: "axllent/mailpit:latest",
      state: "exited",
      status: "Exited (0) 2 hours ago",
      ports: [],
      cpuPercent: null,
      memoryBytes: null,
      memoryLimitBytes: null,
    },
  ];

  return {
    timestampMs: Date.now(),
    hostMemoryTotalBytes: 32 * 1024 * 1024 * 1024,
    hostMemoryUsedBytes: 14.6 * 1024 * 1024 * 1024,
    hostCpuPercent: 14.2,
    aiProcesses,
    ports,
    docker: {
      available: true,
      error: null,
      containers,
    },
    summary: {
      aiCount: aiProcesses.length,
      mcpCount: 2,
      zombieCount: 1,
      devPortCount: ports.length,
      totalPortCount: ports.length + 12,
      dockerRunningCount: 3,
      dockerTotalCount: containers.length,
      trackedMemoryBytes: 6_239 * 1024 * 1024,
      reclaimableZombieBytes: 214 * 1024 * 1024,
    },
  };
}
