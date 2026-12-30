import {
  Activity,
  Bot,
  Box,
  Layers,
  Pause,
  Play,
  Power,
  Radio,
  RefreshCw,
  Search,
  Skull,
  X,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  cleanZombies,
  dockerAction,
  formatBytes,
  getSnapshot,
  hideWindow,
  isTauriRuntime,
  killProcess,
  quitApp,
} from "./api";
import { AiAgentList } from "./components/AiAgentList";
import { DockerList } from "./components/DockerList";
import { PortList } from "./components/PortList";
import type {
  ActiveTab,
  AiProcess,
  DockerAction,
  DockerContainer,
  PortEntry,
  SystemSnapshot,
} from "./types";

const POLL_INTERVAL_MS = 3500;

function getInitialTab(): ActiveTab {
  if (typeof window === "undefined") return "ai";
  const tab = new URLSearchParams(window.location.search).get("tab");
  if (tab === "ports" || tab === "docker" || tab === "ai") return tab;
  return "ai";
}

function isShowcaseMode(): boolean {
  if (typeof window === "undefined") return false;
  return new URLSearchParams(window.location.search).get("showcase") === "1";
}

export default function App() {
  const [snapshot, setSnapshot] = useState<SystemSnapshot | null>(null);
  const [activeTab, setActiveTab] = useState<ActiveTab>(getInitialTab);
  const [query, setQuery] = useState("");
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [autoPoll, setAutoPoll] = useState(true);
  const [killingPids, setKillingPids] = useState<Set<number>>(new Set());
  const [busyContainers, setBusyContainers] = useState<Set<string>>(new Set());
  const [cleaningZombies, setCleaningZombies] = useState(false);
  const [toast, setToast] = useState<{ text: string; tone: "ok" | "err" } | null>(
    null
  );

  const searchRef = useRef<HTMLInputElement>(null);
  const toastTimer = useRef<number | null>(null);

  const showToast = useCallback((text: string, tone: "ok" | "err" = "ok") => {
    setToast({ text, tone });
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 3500);
  }, []);

  const refresh = useCallback(
    async (withDockerStats = true) => {
      setIsRefreshing(true);
      try {
        const data = await getSnapshot(withDockerStats);
        setSnapshot(data);
      } catch (err) {
        showToast(
          err instanceof Error ? err.message : "Failed to scan system",
          "err"
        );
      } finally {
        setIsRefreshing(false);
      }
    },
    [showToast]
  );

  // Initial fetch + auto polling
  useEffect(() => {
    void refresh(true);
  }, [refresh]);

  useEffect(() => {
    if (!autoPoll) return;
    const id = window.setInterval(() => {
      void refresh(activeTab === "docker");
    }, POLL_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [autoPoll, activeTab, refresh]);

  // Keyboard shortcuts (Raycast feel)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const inInput = document.activeElement === searchRef.current;
      if (e.key === "Escape") {
        if (query) {
          setQuery("");
        } else {
          void hideWindow();
        }
        return;
      }
      if (!inInput && e.key === "/") {
        e.preventDefault();
        searchRef.current?.focus();
      } else if (!inInput && e.key === "1") {
        setActiveTab("ai");
      } else if (!inInput && e.key === "2") {
        setActiveTab("ports");
      } else if (!inInput && e.key === "3") {
        setActiveTab("docker");
      } else if (!inInput && (e.key === "r" || e.key === "R")) {
        void refresh(true);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [query, refresh]);

  const handleKillAi = async (proc: AiProcess) => {
    setKillingPids((prev) => new Set(prev).add(proc.pid));
    try {
      const res = await killProcess(proc.pid, true);
      if (res.success) {
        showToast(
          `Killed ${proc.displayName} · freed ${formatBytes(res.freedBytes)}`
        );
        await refresh(false);
      } else {
        showToast(res.message, "err");
      }
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      setKillingPids((prev) => {
        const next = new Set(prev);
        next.delete(proc.pid);
        return next;
      });
    }
  };

  const handleKillPort = async (entry: PortEntry) => {
    setKillingPids((prev) => new Set(prev).add(entry.pid));
    try {
      const res = await killProcess(entry.pid, true);
      if (res.success) {
        showToast(
          `Freed :${entry.port} (${entry.displayName}) · ${formatBytes(res.freedBytes)}`
        );
        await refresh(false);
      } else {
        showToast(res.message, "err");
      }
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      setKillingPids((prev) => {
        const next = new Set(prev);
        next.delete(entry.pid);
        return next;
      });
    }
  };

  const handleCleanZombies = async () => {
    setCleaningZombies(true);
    try {
      const report = await cleanZombies();
      if (report.killedCount > 0) {
        showToast(
          `Cleaned ${report.killedCount} zombie(s) · reclaimed ${formatBytes(report.freedBytes)}`
        );
      } else {
        showToast("No zombie MCP servers to clean");
      }
      await refresh(false);
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      setCleaningZombies(false);
    }
  };

  const handleDockerAction = async (
    container: DockerContainer,
    action: DockerAction
  ) => {
    setBusyContainers((prev) => new Set(prev).add(container.id));
    try {
      const msg = await dockerAction(container.id, action);
      showToast(msg);
      await refresh(true);
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      setBusyContainers((prev) => {
        const next = new Set(prev);
        next.delete(container.id);
        return next;
      });
    }
  };

  const summary = snapshot?.summary;
  const hostMemPct = snapshot
    ? Math.round(
        (snapshot.hostMemoryUsedBytes /
          Math.max(1, snapshot.hostMemoryTotalBytes)) *
          100
      )
    : 0;

  const showcase = isShowcaseMode();

  return (
    <div
      className={
        showcase
          ? "flex h-full w-full items-center justify-center bg-[#06080c] p-5"
          : "h-full w-full"
      }
    >
      <div
        className={`flex h-full w-full flex-col overflow-hidden rounded-2xl border border-white/[0.11] bg-[#0b0d12]/[0.97] text-zinc-100 shadow-2xl ${
          showcase ? "max-h-[600px] max-w-[440px] shadow-[0_24px_70px_rgba(0,0,0,0.75)]" : ""
        }`}
      >
        {/* Top Header */}
        <header
          data-tauri-drag-region
          className="flex items-center justify-between border-b border-white/[0.07] px-3.5 py-2.5"
        >
          <div className="flex items-center gap-2">
            <div className="flex h-7 w-7 items-center justify-center rounded-lg bg-gradient-to-br from-emerald-500/25 to-cyan-500/20 ring-1 ring-emerald-400/35">
              <Layers className="h-3.5 w-3.5 text-emerald-400" />
            </div>
            <div>
              <div className="flex items-center gap-1.5">
                <h1 className="text-[13px] font-semibold tracking-tight text-zinc-100">
                  StackTray
                </h1>
                {!isTauriRuntime() && !showcase && (
                  <span className="rounded bg-amber-500/15 px-1 py-0.2 text-[9px] font-semibold uppercase text-amber-300">
                    Demo
                  </span>
                )}
                <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 shadow-[0_0_6px_#34d399]" />
              </div>
            <p className="font-mono text-[10px] text-zinc-500 tabular-nums">
              {summary
                ? `${formatBytes(summary.trackedMemoryBytes)} dev stack`
                : "Scanning local stack..."}
            </p>
          </div>
        </div>

        {/* Host Telemetry + Controls */}
        <div className="flex items-center gap-1.5">
          {snapshot && (
            <div className="mr-1 flex items-center gap-2 rounded-lg border border-white/[0.06] bg-white/[0.03] px-2 py-1 font-mono text-[10px] text-zinc-400 tabular-nums">
              <span className="flex items-center gap-1">
                <Activity className="h-3 w-3 text-emerald-400" />
                {snapshot.hostCpuPercent.toFixed(0)}%
              </span>
              <span className="text-zinc-700">|</span>
              <span>RAM {hostMemPct}%</span>
            </div>
          )}

          <button
            onClick={() => void refresh(true)}
            title="Refresh now (R)"
            className="flex h-7 w-7 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-white/[0.07] hover:text-zinc-100"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${isRefreshing ? "animate-spin text-emerald-400" : ""}`}
            />
          </button>

          <button
            onClick={() => void quitApp()}
            title="Quit StackTray"
            className="flex h-7 w-7 items-center justify-center rounded-lg text-zinc-500 transition-colors hover:bg-red-500/15 hover:text-red-300"
          >
            <Power className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      {/* Search + Zombie Alert */}
      <div className="flex flex-col gap-2 px-3 pt-2.5">
        <div className="relative flex items-center">
          <Search className="pointer-events-none absolute left-2.5 h-3.5 w-3.5 text-zinc-500" />
          <input
            ref={searchRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter MCPs, agents, :ports, containers...  (/)"
            className="w-full rounded-xl border border-white/[0.08] bg-white/[0.03] py-1.5 pl-8 pr-7 text-[12px] text-zinc-100 placeholder:text-zinc-500 focus:border-emerald-500/40 focus:bg-white/[0.05] focus:outline-none"
          />
          {query && (
            <button
              onClick={() => setQuery("")}
              className="absolute right-2 text-zinc-500 hover:text-zinc-300"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>

        {/* Conditional Zombie Alert Banner */}
        {summary && summary.zombieCount > 0 && (
          <div className="flex items-center justify-between rounded-xl border border-amber-500/30 bg-amber-500/[0.09] px-3 py-1.5">
            <div className="flex items-center gap-2 text-[11.5px] text-amber-200">
              <Skull className="h-3.5 w-3.5 shrink-0 text-amber-400" />
              <span>
                <strong>{summary.zombieCount}</strong> zombie MCP
                {summary.zombieCount > 1 ? "s" : ""}{" "}
                <span className="font-mono text-amber-300/80">
                  ({formatBytes(summary.reclaimableZombieBytes)})
                </span>
              </span>
            </div>
            <button
              disabled={cleaningZombies}
              onClick={() => void handleCleanZombies()}
              className="rounded-lg bg-amber-500/20 px-2.5 py-1 text-[11px] font-semibold text-amber-200 ring-1 ring-amber-400/35 transition-colors hover:bg-amber-500/35 disabled:opacity-50"
            >
              {cleaningZombies ? "Cleaning..." : "Clean Zombies"}
            </button>
          </div>
        )}

        {/* Segmented Tabs */}
        <nav className="grid grid-cols-3 gap-1 rounded-xl border border-white/[0.06] bg-white/[0.025] p-1">
          <TabButton
            active={activeTab === "ai"}
            onClick={() => setActiveTab("ai")}
            icon={<Bot className="h-3.5 w-3.5" />}
            label="AI & MCP"
            count={summary?.aiCount ?? 0}
            alert={(summary?.zombieCount ?? 0) > 0}
          />
          <TabButton
            active={activeTab === "ports"}
            onClick={() => setActiveTab("ports")}
            icon={<Radio className="h-3.5 w-3.5" />}
            label="Ports"
            count={summary?.devPortCount ?? 0}
          />
          <TabButton
            active={activeTab === "docker"}
            onClick={() => {
              setActiveTab("docker");
              void refresh(true);
            }}
            icon={<Box className="h-3.5 w-3.5" />}
            label="Docker"
            count={summary?.dockerRunningCount ?? 0}
          />
        </nav>
      </div>

      {/* Main Content Area */}
      <main className="min-h-0 flex-1 overflow-y-auto px-3 py-2.5">
        {!snapshot ? (
          <div className="flex h-full items-center justify-center">
            <div className="flex items-center gap-2 text-xs text-zinc-500">
              <RefreshCw className="h-4 w-4 animate-spin text-emerald-400" />
              <span>Inspecting processes, ports, and containers...</span>
            </div>
          </div>
        ) : activeTab === "ai" ? (
          <AiAgentList
            items={snapshot.aiProcesses}
            query={query}
            killingPids={killingPids}
            onKill={(p) => void handleKillAi(p)}
          />
        ) : activeTab === "ports" ? (
          <PortList
            ports={snapshot.ports}
            query={query}
            killingPids={killingPids}
            onKill={(e) => void handleKillPort(e)}
          />
        ) : (
          <DockerList
            docker={snapshot.docker}
            query={query}
            busyContainers={busyContainers}
            onAction={(c, act) => void handleDockerAction(c, act)}
            onRetry={() => void refresh(true)}
          />
        )}
      </main>

      {/* Footer / Toast Bar */}
      <footer className="flex items-center justify-between border-t border-white/[0.07] bg-black/30 px-3 py-1.5 text-[10.5px] text-zinc-500">
        <div className="min-w-0 flex-1 truncate">
          {toast ? (
            <span
              className={
                toast.tone === "err" ? "text-red-400" : "text-emerald-400"
              }
            >
              {toast.text}
            </span>
          ) : (
            <span className="flex items-center gap-2">
              <span>
                <kbd className="rounded bg-white/[0.07] px-1 py-0.2 font-mono text-[9.5px] text-zinc-300">
                  Alt+Shift+S
                </kbd>{" "}
                toggle
              </span>
              <span>·</span>
              <span>
                <kbd className="rounded bg-white/[0.07] px-1 py-0.2 font-mono text-[9.5px] text-zinc-300">
                  Esc
                </kbd>{" "}
                hide
              </span>
            </span>
          )}
        </div>

        <button
          onClick={() => setAutoPoll((p) => !p)}
          title={autoPoll ? "Pause live polling" : "Resume live polling"}
          className="ml-2 flex shrink-0 items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] text-zinc-400 hover:bg-white/[0.07] hover:text-zinc-200"
        >
          {autoPoll ? (
            <>
              <Pause className="h-2.5 w-2.5 text-emerald-400" />
              <span>Live</span>
            </>
          ) : (
            <>
              <Play className="h-2.5 w-2.5 text-amber-400" />
              <span>Paused</span>
            </>
          )}
        </button>
      </footer>
      </div>
    </div>
  );
}

function TabButton({
  active,
  onClick,
  icon,
  label,
  count,
  alert,
}: {
  active: boolean;
  onClick: () => void;
  icon: React.ReactNode;
  label: string;
  count: number;
  alert?: boolean;
}) {
  return (
    <button
      onClick={onClick}
      className={`relative flex items-center justify-center gap-1.5 rounded-lg py-1.5 text-[11.5px] font-medium transition-all ${
        active
          ? "bg-white/[0.1] text-zinc-100 shadow-sm ring-1 ring-white/[0.08]"
          : "text-zinc-400 hover:bg-white/[0.04] hover:text-zinc-200"
      }`}
    >
      {icon}
      <span>{label}</span>
      <span
        className={`rounded-md px-1.5 py-0.2 font-mono text-[10px] tabular-nums ${
          active
            ? "bg-emerald-500/20 text-emerald-300"
            : "bg-white/[0.06] text-zinc-500"
        }`}
      >
        {count}
      </span>
      {alert && (
        <span className="absolute right-1.5 top-1.5 h-1.5 w-1.5 rounded-full bg-amber-400" />
      )}
    </button>
  );
}
