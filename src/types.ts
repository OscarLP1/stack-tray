export type AiCategory = "agent" | "mcp_server" | "local_llm" | "ai_ide";

export interface AiProcess {
  pid: number;
  parentPid: number | null;
  displayName: string;
  rawName: string;
  category: AiCategory;
  parentLabel: string | null;
  memoryBytes: number;
  cpuPercent: number;
  uptimeSecs: number;
  command: string;
  cwd: string | null;
  childCount: number;
  isZombie: boolean;
  zombieReason: string | null;
}

export interface PortEntry {
  port: number;
  protocol: string;
  bindAddr: string;
  pid: number;
  processName: string;
  displayName: string;
  framework: string | null;
  projectDir: string | null;
  memoryBytes: number;
  cpuPercent: number;
  url: string | null;
  isDevPort: boolean;
}

export interface DockerContainer {
  id: string;
  name: string;
  image: string;
  state: string;
  status: string;
  ports: string[];
  cpuPercent: number | null;
  memoryBytes: number | null;
  memoryLimitBytes: number | null;
}

export interface DockerStatus {
  available: boolean;
  error: string | null;
  containers: DockerContainer[];
}

export interface StackSummary {
  aiCount: number;
  mcpCount: number;
  zombieCount: number;
  devPortCount: number;
  totalPortCount: number;
  dockerRunningCount: number;
  dockerTotalCount: number;
  trackedMemoryBytes: number;
  reclaimableZombieBytes: number;
}

export interface SystemSnapshot {
  timestampMs: number;
  hostMemoryTotalBytes: number;
  hostMemoryUsedBytes: number;
  hostCpuPercent: number;
  aiProcesses: AiProcess[];
  ports: PortEntry[];
  docker: DockerStatus;
  summary: StackSummary;
}

export interface KillResult {
  pid: number;
  success: boolean;
  freedBytes: number;
  message: string;
}

export interface CleanupReport {
  killedCount: number;
  failedCount: number;
  freedBytes: number;
  details: KillResult[];
}

export type DockerAction = "start" | "stop" | "restart";
export type ActiveTab = "ai" | "ports" | "docker";
export type PlacementMode =
  | "tray"
  | "bottom_pill"
  | "right_edge"
  | "top_notch_right"
  | "top_notch_center";

export interface InstallerInfo {
  version: string;
  defaultInstallDir: string;
  existingInstallDir: string | null;
  existingVersion: string | null;
  autostartEnabled: boolean;
  binarySizeBytes: number;
  initialAction: string;
  placementMode: PlacementMode;
}

export interface InstallOptions {
  installDir: string;
  startWithWindows: boolean;
  startInBackground: boolean;
  startMenuShortcut: boolean;
  desktopShortcut: boolean;
  addToPath: boolean;
  placementMode: PlacementMode;
}

export interface InstallProgress {
  percent: number;
  step: string;
  detail: string;
}

export interface InstallOutcome {
  success: boolean;
  installedExe: string;
  installDir: string;
  message: string;
}
