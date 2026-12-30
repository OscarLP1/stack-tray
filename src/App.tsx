import { listen } from "@tauri-apps/api/event";
import {
  Check,
  LayoutPanelTop,
  Moon,
  Pause,
  Play,
  Power,
  RefreshCw,
  Search,
  Sun,
  X,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import appIconUrl from "./assets/icon.png";
import {
  cleanZombies,
  dockerAction,
  formatBytes,
  getAutostart,
  getPlacementMode,
  getSnapshot,
  hideWindow,
  isTauriRuntime,
  killProcess,
  quitApp,
  setAutostart,
  setPlacementMode,
  syncTheme,
} from "./api";
import { AiAgentList } from "./components/AiAgentList";
import { BentoHeader } from "./components/BentoHeader";
import { DockerList } from "./components/DockerList";
import { PortList } from "./components/PortList";
import type {
  ActiveTab,
  AiProcess,
  DockerAction,
  DockerContainer,
  PlacementMode,
  PortEntry,
  SystemSnapshot,
} from "./types";

const PLACEMENT_OPTIONS: { id: PlacementMode; label: string; hint: string }[] =
  [
    { id: "tray", label: "System Tray Only", hint: "Default · hidden until clicked" },
    { id: "bottom_pill", label: "Bottom Mini-Pill", hint: "Floating Live Activity" },
    { id: "right_edge", label: "Right Edge Slide-Over", hint: "Minimal edge handle" },
    { id: "top_notch_right", label: "Top Notch (Right)", hint: "Beside center notch" },
    { id: "top_notch_center", label: "Top Notch (Center)", hint: "Classic top center" },
  ];

const POLL_INTERVAL_MS = 3500;
const THEME_STORAGE_KEY = "stacktray-theme";

type ThemeMode = "dark" | "light";

function getInitialTab(): ActiveTab {
  if (typeof window === "undefined") return "ai";
  const tab = new URLSearchParams(window.location.search).get("tab");
  if (tab === "ports" || tab === "docker" || tab === "ai") return tab;
  return "ai";
}

function getInitialTheme(): ThemeMode {
  if (typeof window === "undefined") return "dark";
  const param = new URLSearchParams(window.location.search).get("theme");
  if (param === "light" || param === "dark") return param;
  const saved = window.localStorage.getItem(THEME_STORAGE_KEY);
  if (saved === "light" || saved === "dark") return saved;
  return window.matchMedia?.("(prefers-color-scheme: light)").matches
    ? "light"
    : "dark";
}

function isShowcaseMode(): boolean {
  if (typeof window === "undefined") return false;
  return new URLSearchParams(window.location.search).get("showcase") === "1";
}

export default function App() {
  const [theme, setTheme] = useState<ThemeMode>(getInitialTheme);
  const [placement, setPlacement] = useState<PlacementMode>("tray");
  const [autostart, setAutostartState] = useState(false);
  const [placementMenuOpen, setPlacementMenuOpen] = useState(false);
  const [snapshot, setSnapshot] = useState<SystemSnapshot | null>(null);
  const [activeTab, setActiveTab] = useState<ActiveTab>(getInitialTab);
  const [query, setQuery] = useState("");
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [autoPoll, setAutoPoll] = useState(true);
  const [killingPids, setKillingPids] = useState<Set<number>>(new Set());
  const [busyContainers, setBusyContainers] = useState<Set<string>>(new Set());
  const [cleaningZombies, setCleaningZombies] = useState(false);
  const [toast, setToast] = useState<{
    text: string;
    tone: "ok" | "err";
  } | null>(null);

  const searchRef = useRef<HTMLInputElement>(null);
  const toastTimer = useRef<number | null>(null);

  useEffect(() => {
    const root = document.documentElement;
    root.classList.toggle("dark", theme === "dark");
    void syncTheme(theme);
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, theme);
    } catch {
      // ignore storage errors
    }
  }, [theme]);

  useEffect(() => {
    void getPlacementMode()
      .then(setPlacement)
      .catch(() => {
        // Fallback to default tray mode if IPC is unavailable
      });
    void getAutostart()
      .then(setAutostartState)
      .catch(() => {});
    if (!isTauriRuntime()) return;
    const unlistenPlacement = listen<PlacementMode>(
      "placement-mode-changed",
      (ev) => setPlacement(ev.payload)
    );
    const unlistenAutostart = listen<boolean>("autostart-changed", (ev) =>
      setAutostartState(ev.payload)
    );
    return () => {
      void unlistenPlacement.then((fn) => fn());
      void unlistenAutostart.then((fn) => fn());
    };
  }, []);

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
      } else if (!inInput && (e.key === "t" || e.key === "T")) {
        setTheme((prev) => (prev === "dark" ? "light" : "dark"));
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
          `Stopped ${proc.displayName} · freed ${formatBytes(res.freedBytes)}`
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
          `Freed :${entry.port} · reclaimed ${formatBytes(res.freedBytes)}`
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
          `Swept ${report.killedCount} zombie(s) · freed ${formatBytes(report.freedBytes)}`
        );
      } else {
        showToast("No zombie MCP servers to sweep");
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

  const handleSelectPlacement = async (next: PlacementMode) => {
    setPlacement(next);
    setPlacementMenuOpen(false);
    try {
      await setPlacementMode(next);
      const opt = PLACEMENT_OPTIONS.find((o) => o.id === next);
      if (opt) showToast(`Placement: ${opt.label}`);
    } catch (err) {
      showToast(
        err instanceof Error ? err.message : "Failed to switch placement mode",
        "err"
      );
    }
  };

  const handleToggleAutostart = async () => {
    const next = !autostart;
    try {
      const actual = await setAutostart(next);
      setAutostartState(actual);
      showToast(
        actual
          ? "Background startup at Windows login enabled"
          : "Background startup disabled"
      );
    } catch (err) {
      showToast(String(err), "err");
    }
  };

  const summary = snapshot?.summary;
  const showcase = isShowcaseMode();

  return (
    <div
      className={
        showcase
          ? "flex h-full w-full items-center justify-center p-6"
          : "h-full w-full"
      }
      style={
        showcase
          ? {
              background:
                theme === "dark"
                  ? "radial-gradient(circle at 18% 18%, #2a4b7c 0%, transparent 52%), radial-gradient(circle at 82% 24%, #1d4e4f 0%, transparent 48%), radial-gradient(circle at 50% 92%, #3b2657 0%, transparent 55%), linear-gradient(145deg, #0c1220 0%, #101726 50%, #0b0e17 100%)"
                  : "radial-gradient(circle at 20% 20%, #dbeafe 0%, transparent 50%), radial-gradient(circle at 85% 25%, #fce7f3 0%, transparent 45%), radial-gradient(circle at 50% 90%, #e0e7ff 0%, transparent 55%), linear-gradient(145deg, #e8ecf4 0%, #dde3ee 100%)",
            }
          : undefined
      }
    >
      <div
        className={`st-shell flex h-full w-full flex-col overflow-hidden rounded-[26px] ${
          showcase
            ? "max-h-[632px] max-w-[424px] shadow-[0_32px_70px_rgba(0,0,0,0.45)]"
            : ""
        }`}
      >
        {/* Top Bar */}
        <header
          data-tauri-drag-region
          className="flex items-center justify-between px-4 pb-3 pt-4"
        >
          <div className="flex items-center gap-2.5">
            <img
              src={appIconUrl}
              alt="StackTray"
              className="h-7 w-7 rounded-[7.5px] shadow-sm"
            />
            <h1
              className="text-[15.5px] font-semibold tracking-tight"
              style={{ color: "var(--st-text-1)" }}
            >
              StackTray
            </h1>
          </div>

          <div className="relative flex items-center gap-1.5">
            <button
              onClick={() => setPlacementMenuOpen((open) => !open)}
              title="Placement Mode (Tray / Mini-Pill / Slide-Over / Notch)"
              className="st-circle-btn flex h-7 w-7 items-center justify-center rounded-full"
              style={
                placementMenuOpen
                  ? {
                      background: "var(--st-blue-soft)",
                      color: "var(--st-blue)",
                    }
                  : undefined
              }
            >
              <LayoutPanelTop className="h-3.5 w-3.5" />
            </button>

            <button
              onClick={() =>
                setTheme((prev) => (prev === "dark" ? "light" : "dark"))
              }
              title={`Switch to ${theme === "dark" ? "Light" : "Dark"} mode (T)`}
              className="st-circle-btn flex h-7 w-7 items-center justify-center rounded-full"
            >
              {theme === "dark" ? (
                <Sun className="h-3.5 w-3.5" />
              ) : (
                <Moon className="h-3.5 w-3.5" />
              )}
            </button>

            <button
              onClick={() => void refresh(true)}
              title="Refresh now (R)"
              className="st-circle-btn flex h-7 w-7 items-center justify-center rounded-full"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${isRefreshing ? "animate-spin" : ""}`}
              />
            </button>

            <button
              onClick={() => void quitApp()}
              title="Quit StackTray"
              className="st-circle-btn flex h-7 w-7 items-center justify-center rounded-full hover:text-red-500"
            >
              <Power className="h-3.5 w-3.5" />
            </button>

            {placementMenuOpen && (
              <div
                className="st-shell absolute right-0 top-9 z-50 w-60 overflow-hidden rounded-[16px] p-1.5 shadow-2xl"
                onMouseLeave={() => setPlacementMenuOpen(false)}
              >
                <div
                  className="px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wider"
                  style={{ color: "var(--st-text-3)" }}
                >
                  Placement Mode
                </div>
                {PLACEMENT_OPTIONS.map((opt) => {
                  const active = placement === opt.id;
                  return (
                    <button
                      key={opt.id}
                      onClick={() => void handleSelectPlacement(opt.id)}
                      className="flex w-full items-center justify-between rounded-[11px] px-2.5 py-1.5 text-left transition-colors"
                      style={{
                        background: active
                          ? "var(--st-blue-soft)"
                          : "transparent",
                      }}
                    >
                      <div className="min-w-0">
                        <div
                          className="text-[12px] font-medium"
                          style={{
                            color: active
                              ? "var(--st-blue)"
                              : "var(--st-text-1)",
                          }}
                        >
                          {opt.label}
                        </div>
                        <div
                          className="text-[10px]"
                          style={{ color: "var(--st-text-3)" }}
                        >
                          {opt.hint}
                        </div>
                      </div>
                      {active && (
                        <Check
                          className="h-3.5 w-3.5 shrink-0"
                          style={{ color: "var(--st-blue)" }}
                        />
                      )}
                    </button>
                  );
                })}
                <div
                  className="my-1 h-[0.5px]"
                  style={{ background: "var(--st-divider)" }}
                />
                <button
                  onClick={() => void handleToggleAutostart()}
                  className="flex w-full items-center justify-between rounded-[11px] px-2.5 py-1.5 text-left transition-colors"
                >
                  <div className="min-w-0">
                    <div
                      className="text-[12px] font-medium"
                      style={{ color: "var(--st-text-1)" }}
                    >
                      Run in Background
                    </div>
                    <div
                      className="text-[10px]"
                      style={{ color: "var(--st-text-3)" }}
                    >
                      Start automatically with Windows
                    </div>
                  </div>
                  <span
                    className="relative h-[18px] w-[32px] shrink-0 rounded-full transition-colors"
                    style={{
                      background: autostart
                        ? "var(--st-green)"
                        : "var(--st-trough-bg)",
                    }}
                  >
                    <span
                      className="absolute top-[2px] h-[14px] w-[14px] rounded-full bg-white shadow-sm transition-transform"
                      style={{
                        left: 2,
                        transform: autostart
                          ? "translateX(14px)"
                          : "translateX(0px)",
                      }}
                    />
                  </span>
                </button>
              </div>
            )}
          </div>
        </header>

        {/* Control Center Bento Modules + Native iOS Segmented Control */}
        <div className="flex flex-col gap-3 px-4">
          <BentoHeader
            snapshot={snapshot}
            cleaningZombies={cleaningZombies}
            onCleanZombies={() => void handleCleanZombies()}
          />

          {/* Apple Segmented Control */}
          <nav
            className="grid grid-cols-3 rounded-[13px] p-[3px]"
            style={{ background: "var(--st-trough-bg)" }}
          >
            <SegmentButton
              active={activeTab === "ai"}
              onClick={() => setActiveTab("ai")}
              label="AI & MCP"
              count={summary?.aiCount ?? 0}
              alert={(summary?.zombieCount ?? 0) > 0}
            />
            <SegmentButton
              active={activeTab === "ports"}
              onClick={() => setActiveTab("ports")}
              label="Ports"
              count={summary?.devPortCount ?? 0}
            />
            <SegmentButton
              active={activeTab === "docker"}
              onClick={() => {
                setActiveTab("docker");
                void refresh(true);
              }}
              label="Docker"
              count={summary?.dockerRunningCount ?? 0}
            />
          </nav>
        </div>

        {/* Scrollable Inset Grouped List */}
        <main className="min-h-0 flex-1 overflow-y-auto px-4 pb-2 pt-3">
          {!snapshot ? (
            <div className="st-card flex h-44 items-center justify-center rounded-[18px]">
              <div
                className="flex items-center gap-2 text-xs font-medium"
                style={{ color: "var(--st-text-3)" }}
              >
                <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                <span>Inspecting local stack…</span>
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

        {/* Bottom Floating Spotlight Search & Live Status */}
        <footer className="px-4 pb-3.5 pt-2">
          {toast ? (
            <div
              className="flex items-center justify-between rounded-[14px] px-3.5 py-2 text-[12px] font-medium"
              style={{
                background:
                  toast.tone === "err"
                    ? "var(--st-red-soft)"
                    : "var(--st-blue-soft)",
                color:
                  toast.tone === "err" ? "var(--st-red)" : "var(--st-blue)",
              }}
            >
              <span className="truncate">{toast.text}</span>
              <button
                onClick={() => setToast(null)}
                className="ml-2 opacity-70 hover:opacity-100"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          ) : (
            <div
              className="flex items-center gap-2 rounded-[14px] px-3 py-2 transition-colors"
              style={{
                background: "var(--st-search-bg)",
                border: "0.5px solid var(--st-card-border)",
              }}
            >
              <Search
                className="h-3.5 w-3.5 shrink-0"
                style={{ color: "var(--st-text-3)" }}
              />
              <input
                ref={searchRef}
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search agents, :ports, containers"
                className="min-w-0 flex-1 bg-transparent text-[12.5px] outline-none placeholder:opacity-60"
                style={{ color: "var(--st-text-1)" }}
              />
              {query ? (
                <button
                  onClick={() => setQuery("")}
                  style={{ color: "var(--st-text-3)" }}
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              ) : (
                <div className="flex shrink-0 items-center gap-1.5">
                  <button
                    onClick={() => setAutoPoll((p) => !p)}
                    title={autoPoll ? "Pause live polling" : "Resume polling"}
                    className="flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] font-medium"
                    style={{
                      background: "var(--st-kbd-bg)",
                      color: autoPoll ? "var(--st-green)" : "var(--st-orange)",
                    }}
                  >
                    {autoPoll ? (
                      <Pause className="h-2.5 w-2.5" />
                    ) : (
                      <Play className="h-2.5 w-2.5" />
                    )}
                    <span>{autoPoll ? "Live" : "Paused"}</span>
                  </button>
                  <kbd
                    className="rounded-md px-1.5 py-0.5 text-[10px] font-medium"
                    style={{
                      background: "var(--st-kbd-bg)",
                      color: "var(--st-text-2)",
                    }}
                  >
                    Alt+Shift+S
                  </kbd>
                </div>
              )}
            </div>
          )}
        </footer>
      </div>
    </div>
  );
}

function SegmentButton({
  active,
  onClick,
  label,
  count,
  alert,
}: {
  active: boolean;
  onClick: () => void;
  label: string;
  count: number;
  alert?: boolean;
}) {
  return (
    <button
      onClick={onClick}
      className="relative flex items-center justify-center gap-1.5 rounded-[10px] py-1.5 text-[12px] transition-all"
      style={{
        background: active ? "var(--st-thumb-bg)" : "transparent",
        boxShadow: active ? "var(--st-thumb-shadow)" : "none",
        color: active ? "var(--st-text-1)" : "var(--st-text-2)",
        fontWeight: active ? 600 : 500,
      }}
    >
      <span>{label}</span>
      <span
        className="text-[11px] tabular-nums"
        style={{ opacity: active ? 0.72 : 0.55 }}
      >
        {count}
      </span>
      {alert && (
        <span
          className="absolute right-2 top-1.5 h-1.5 w-1.5 rounded-full"
          style={{ background: "var(--st-orange)" }}
        />
      )}
    </button>
  );
}
