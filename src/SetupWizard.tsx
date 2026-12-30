import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  FolderOpen,
  Minus,
  Moon,
  Sparkles,
  Sun,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import {
  formatBytes,
  getInstallerInfo,
  isTauriRuntime,
  launchInstalledApp,
  pickInstallFolder,
  quitApp,
  runInstall,
  runUninstall,
} from "./api";
import appIconUrl from "./assets/icon.png";
import type {
  InstallOutcome,
  InstallProgress,
  InstallerInfo,
  PlacementMode,
} from "./types";

type Stage = "configure" | "progress" | "done" | "uninstall_confirm";

const PLACEMENT_CHOICES: { id: PlacementMode; label: string }[] = [
  { id: "tray", label: "System Tray" },
  { id: "bottom_pill", label: "Mini-Pill" },
  { id: "right_edge", label: "Slide-Over" },
  { id: "top_notch_right", label: "Top Notch" },
];

const INSTALL_MILESTONES = [
  { threshold: 10, label: "Prepare destination folder" },
  { threshold: 46, label: "Install native Rust binary" },
  { threshold: 64, label: "Configure background startup & placement" },
  { threshold: 80, label: "Create native Windows shortcuts" },
  { threshold: 92, label: "Register PATH & Apps uninstaller" },
];

function getInitialTheme(): "dark" | "light" {
  const param = new URLSearchParams(window.location.search).get("theme");
  if (param === "light" || param === "dark") return param;
  return window.matchMedia?.("(prefers-color-scheme: light)").matches
    ? "light"
    : "dark";
}

function getPreviewStage(): Stage | null {
  const s = new URLSearchParams(window.location.search).get("stage");
  if (s === "configure" || s === "progress" || s === "done") return s;
  return null;
}

export default function SetupWizard() {
  const [theme, setTheme] = useState<"dark" | "light">(getInitialTheme);
  const [info, setInfo] = useState<InstallerInfo | null>(null);
  const [stage, setStage] = useState<Stage>(getPreviewStage() ?? "configure");
  const [modeKind, setModeKind] = useState<"install" | "uninstall">("install");

  // Configurable installation options
  const [installDir, setInstallDir] = useState("");
  const [startWithWindows, setStartWithWindows] = useState(true);
  const [startInBackground, setStartInBackground] = useState(true);
  const [startMenuShortcut, setStartMenuShortcut] = useState(true);
  const [desktopShortcut, setDesktopShortcut] = useState(false);
  const [addToPath, setAddToPath] = useState(true);
  const [placementMode, setPlacementMode] = useState<PlacementMode>("tray");

  // Progress & result state
  const [progress, setProgress] = useState<InstallProgress>({
    percent: getPreviewStage() === "progress" ? 68 : 0,
    step:
      getPreviewStage() === "progress"
        ? "Configuring preferences"
        : "Preparing…",
    detail:
      getPreviewStage() === "progress"
        ? "Placement: System Tray Only · Background startup enabled"
        : "",
  });
  const [outcome, setOutcome] = useState<InstallOutcome | null>(null);
  const [doneMessage, setDoneMessage] = useState("");
  const [launchAfter, setLaunchAfter] = useState(true);
  const [launchSilent, setLaunchSilent] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const showcase =
    new URLSearchParams(window.location.search).get("showcase") === "1";

  useEffect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark");
  }, [theme]);

  useEffect(() => {
    let active = true;
    void getInstallerInfo().then((data) => {
      if (!active) return;
      setInfo(data);
      setInstallDir(data.defaultInstallDir);
      setPlacementMode(data.placementMode);
      if (data.existingInstallDir) {
        setStartWithWindows(data.autostartEnabled);
      }
      const actionParam = new URLSearchParams(window.location.search).get(
        "action"
      );
      if (
        !getPreviewStage() &&
        (data.initialAction === "uninstall" || actionParam === "uninstall")
      ) {
        setModeKind("uninstall");
        setStage("uninstall_confirm");
      }
    });

    if (!isTauriRuntime()) return;
    const unlistenPromise = listen<InstallProgress>("install-progress", (ev) => {
      setProgress(ev.payload);
    });
    return () => {
      active = false;
      void unlistenPromise.then((fn) => fn());
    };
  }, []);

  const handleBrowse = async () => {
    setErrorMsg(null);
    try {
      const picked = await pickInstallFolder(installDir);
      if (picked) {
        // Append \StackTray neatly if user picked a generic parent folder like D:\Apps
        const normalized = picked.replace(/[\\/]+$/, "");
        const endsWithName = normalized.toLowerCase().endsWith("stacktray");
        setInstallDir(endsWithName ? normalized : `${normalized}\\StackTray`);
      }
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleStartInstall = async () => {
    setErrorMsg(null);
    setModeKind("install");
    setProgress({
      percent: 6,
      step: "Starting installation",
      detail: "Validating options…",
    });
    setStage("progress");

    try {
      const res = await runInstall({
        installDir,
        startWithWindows,
        startInBackground,
        startMenuShortcut,
        desktopShortcut,
        addToPath,
        placementMode,
      });
      setOutcome(res);
      setDoneMessage(res.message);
      setStage("done");
    } catch (err) {
      setErrorMsg(typeof err === "string" ? err : String(err));
      setStage("configure");
    }
  };

  const handleStartUninstall = async () => {
    setErrorMsg(null);
    setModeKind("uninstall");
    setProgress({
      percent: 10,
      step: "Starting uninstall",
      detail: "Preparing removal…",
    });
    setStage("progress");

    try {
      const msg = await runUninstall(info?.existingInstallDir ?? installDir);
      setDoneMessage(msg);
      setStage("done");
    } catch (err) {
      setErrorMsg(typeof err === "string" ? err : String(err));
      setStage("configure");
    }
  };

  const handleFinish = async () => {
    if (modeKind === "install" && launchAfter && outcome?.installedExe) {
      try {
        await launchInstalledApp(outcome.installedExe, launchSilent);
        return;
      } catch (err) {
        setErrorMsg(String(err));
        return;
      }
    }
    await quitApp();
  };

  const handleMinimize = async () => {
    if (isTauriRuntime()) {
      await getCurrentWindow().minimize();
    }
  };

  const isUpdate = Boolean(info?.existingInstallDir);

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
                  ? "radial-gradient(circle at 18% 18%, #2a4b7c 0%, transparent 52%), radial-gradient(circle at 82% 24%, #1d4e4f 0%, transparent 48%), linear-gradient(145deg, #0c1220 0%, #0b0e17 100%)"
                  : "radial-gradient(circle at 20% 20%, #dbeafe 0%, transparent 50%), radial-gradient(circle at 85% 25%, #fce7f3 0%, transparent 45%), linear-gradient(145deg, #e8ecf4 0%, #dde3ee 100%)",
            }
          : undefined
      }
    >
      <div
        className={`st-shell flex h-full w-full flex-col overflow-hidden rounded-[26px] ${
          showcase
            ? "max-h-[650px] max-w-[510px] shadow-[0_32px_70px_rgba(0,0,0,0.45)]"
            : ""
        }`}
      >
        {/* Draggable Top Titlebar */}
        <header
          data-tauri-drag-region
          className="flex items-center justify-between px-5 pb-3 pt-4"
        >
          <div className="flex items-center gap-2.5" data-tauri-drag-region>
            <img
              src={appIconUrl}
              alt="StackTray"
              className="h-7 w-7 rounded-[7.5px] shadow-sm"
            />
            <div className="flex items-center gap-2" data-tauri-drag-region>
              <span
                className="text-[15px] font-semibold tracking-tight"
                style={{ color: "var(--st-text-1)" }}
              >
                StackTray Setup
              </span>
              <span
                className="rounded-full px-2 py-0.5 text-[10.5px] font-semibold tabular-nums"
                style={{
                  background: "var(--st-blue-soft)",
                  color: "var(--st-blue)",
                }}
              >
                v{info?.version ?? "0.1.0"}
              </span>
            </div>
          </div>

          <div className="flex items-center gap-1.5">
            <button
              onClick={() =>
                setTheme((prev) => (prev === "dark" ? "light" : "dark"))
              }
              title="Toggle theme"
              className="st-circle-btn flex h-7 w-7 items-center justify-center rounded-full"
            >
              {theme === "dark" ? (
                <Sun className="h-3.5 w-3.5" />
              ) : (
                <Moon className="h-3.5 w-3.5" />
              )}
            </button>
            <button
              onClick={() => void handleMinimize()}
              title="Minimize"
              className="st-circle-btn flex h-7 w-7 items-center justify-center rounded-full"
            >
              <Minus className="h-3.5 w-3.5" />
            </button>
            <button
              onClick={() => void quitApp()}
              title="Close Setup"
              className="st-circle-btn flex h-7 w-7 items-center justify-center rounded-full hover:text-red-500"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </header>

        {/* Main Wizard Body */}
        <main className="min-h-0 flex-1 overflow-y-auto px-5 pb-3 pt-1">
          {errorMsg && (
            <div
              className="mb-3 flex items-start gap-2.5 rounded-[14px] px-3.5 py-2.5 text-[12px]"
              style={{
                background: "var(--st-red-soft)",
                color: "var(--st-red)",
              }}
            >
              <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
              <div className="min-w-0 flex-1 break-words">{errorMsg}</div>
            </div>
          )}

          {stage === "configure" && (
            <div className="flex flex-col gap-2.5">
              {/* Hero summary strip */}
              <div className="st-card flex items-center gap-3 rounded-[16px] px-3.5 py-2.5">
                <img
                  src={appIconUrl}
                  alt="StackTray"
                  className="h-10 w-10 shrink-0 rounded-[10px] shadow-md"
                />
                <div className="min-w-0 flex-1">
                  <div
                    className="text-[14px] font-semibold tracking-tight"
                    style={{ color: "var(--st-text-1)" }}
                  >
                    {isUpdate
                      ? "Update or Reconfigure StackTray"
                      : "Install StackTray on Windows"}
                  </div>
                  <p
                    className="mt-0.5 text-[11px] leading-snug"
                    style={{ color: "var(--st-text-2)" }}
                  >
                    AI Agents, MCPs, Dev Ports &amp; Docker in your tray ·{" "}
                    <span className="tabular-nums">
                      {formatBytes(info?.binarySizeBytes ?? 4_060_000)}
                    </span>
                  </p>
                </div>
              </div>

              {/* Install Destination Picker */}
              <div className="flex flex-col gap-1">
                <div className="flex items-center justify-between px-2">
                  <span
                    className="text-[10px] font-semibold uppercase tracking-wider"
                    style={{ color: "var(--st-text-3)" }}
                  >
                    Install Location
                  </span>
                  <span
                    className="text-[10px] tabular-nums"
                    style={{ color: "var(--st-text-3)" }}
                  >
                    Space required: ~4 MB
                  </span>
                </div>
                <div className="st-card flex items-center gap-2 rounded-[14px] p-1.5">
                  <input
                    type="text"
                    value={installDir}
                    onChange={(e) => setInstallDir(e.target.value)}
                    className="min-w-0 flex-1 bg-transparent px-2 py-0.5 font-mono text-[11px] outline-none"
                    style={{ color: "var(--st-text-1)" }}
                    placeholder="C:\Users\...\Programs\StackTray"
                  />
                  <button
                    onClick={() => void handleBrowse()}
                    className="inline-flex shrink-0 items-center gap-1.5 rounded-[10px] px-2.5 py-1 text-[11.5px] font-semibold transition-transform active:scale-95"
                    style={{
                      background: "var(--st-blue-soft)",
                      color: "var(--st-blue)",
                    }}
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                    Browse…
                  </button>
                </div>
              </div>

              {/* Background & System Integration Toggles (iOS Inset Grouped Card) */}
              <div className="flex flex-col gap-1">
                <span
                  className="px-2 text-[10px] font-semibold uppercase tracking-wider"
                  style={{ color: "var(--st-text-3)" }}
                >
                  Background &amp; Integration
                </span>
                <div className="st-card overflow-hidden rounded-[16px]">
                  <ToggleRow
                    title="Start automatically with Windows"
                    subtitle="Keep StackTray ready when you sign in"
                    checked={startWithWindows}
                    onChange={setStartWithWindows}
                  />
                  {startWithWindows && (
                    <ToggleRow
                      title="Start silently in background"
                      subtitle="Launch directly into tray / dock without opening popup"
                      checked={startInBackground}
                      onChange={setStartInBackground}
                    />
                  )}
                  <ToggleRow
                    title="Add Start Menu shortcut"
                    subtitle="Find StackTray from Windows Search"
                    checked={startMenuShortcut}
                    onChange={setStartMenuShortcut}
                  />
                  <ToggleRow
                    title="Create Desktop shortcut"
                    subtitle="Place a StackTray icon on your Desktop"
                    checked={desktopShortcut}
                    onChange={setDesktopShortcut}
                  />
                  <ToggleRow
                    title="Add stack-tray to User PATH"
                    subtitle="Launch StackTray from any terminal"
                    checked={addToPath}
                    onChange={setAddToPath}
                  />
                </div>
              </div>

              {/* Initial Placement Mode */}
              <div className="flex flex-col gap-1">
                <span
                  className="px-2 text-[10px] font-semibold uppercase tracking-wider"
                  style={{ color: "var(--st-text-3)" }}
                >
                  Default Placement Mode
                </span>
                <div
                  className="grid grid-cols-4 gap-1 rounded-[13px] p-1"
                  style={{ background: "var(--st-trough-bg)" }}
                >
                  {PLACEMENT_CHOICES.map((c) => {
                    const active = placementMode === c.id;
                    return (
                      <button
                        key={c.id}
                        onClick={() => setPlacementMode(c.id)}
                        className="rounded-[9px] py-1.5 text-[11.5px] transition-all"
                        style={{
                          background: active
                            ? "var(--st-thumb-bg)"
                            : "transparent",
                          boxShadow: active ? "var(--st-thumb-shadow)" : "none",
                          color: active
                            ? "var(--st-text-1)"
                            : "var(--st-text-2)",
                          fontWeight: active ? 600 : 500,
                        }}
                      >
                        {c.label}
                      </button>
                    );
                  })}
                </div>
              </div>
            </div>
          )}

          {stage === "uninstall_confirm" && (
            <div className="flex h-full flex-col items-center justify-center gap-4 px-4 text-center">
              <div className="ios-squircle sq-orange h-14 w-14 rounded-[16px]">
                <Trash2 className="h-7 w-7" />
              </div>
              <div>
                <h2
                  className="text-[18px] font-semibold tracking-tight"
                  style={{ color: "var(--st-text-1)" }}
                >
                  Uninstall StackTray?
                </h2>
                <p
                  className="mt-1.5 max-w-[340px] text-[12.5px] leading-relaxed"
                  style={{ color: "var(--st-text-2)" }}
                >
                  This will stop StackTray, remove startup &amp; PATH entries,
                  delete shortcuts, and clean up{" "}
                  <span className="font-mono text-[11.5px]">
                    {info?.existingInstallDir ?? installDir}
                  </span>
                  .
                </p>
              </div>
              <div className="mt-2 flex items-center gap-2.5">
                <button
                  onClick={() => setStage("configure")}
                  className="st-card rounded-full px-5 py-2 text-[12.5px] font-semibold"
                  style={{ color: "var(--st-text-1)" }}
                >
                  Back to Setup
                </button>
                <button
                  onClick={() => void handleStartUninstall()}
                  className="rounded-full px-5 py-2 text-[12.5px] font-semibold text-white transition-transform active:scale-95"
                  style={{ background: "var(--st-red)" }}
                >
                  Uninstall Now
                </button>
              </div>
            </div>
          )}

          {stage === "progress" && (
            <div className="flex h-full flex-col justify-center gap-5 px-2">
              <div className="flex flex-col items-center text-center">
                <img
                  src={appIconUrl}
                  alt="StackTray"
                  className="mb-4 h-16 w-16 rounded-[16px] shadow-xl"
                />
                <h2
                  className="text-[17px] font-semibold tracking-tight"
                  style={{ color: "var(--st-text-1)" }}
                >
                  {progress.step}
                </h2>
                <p
                  className="mt-1 max-w-[380px] truncate text-[12px]"
                  style={{ color: "var(--st-text-2)" }}
                >
                  {progress.detail}
                </p>
              </div>

              {/* Apple-style Smooth Progress Bar */}
              <div className="st-card rounded-[18px] p-4">
                <div className="mb-2 flex items-center justify-between text-[12px] font-semibold tabular-nums">
                  <span style={{ color: "var(--st-text-2)" }}>
                    {modeKind === "uninstall"
                      ? "Removing files…"
                      : "Installing…"}
                  </span>
                  <span style={{ color: "var(--st-blue)" }}>
                    {progress.percent}%
                  </span>
                </div>
                <div
                  className="h-2.5 w-full overflow-hidden rounded-full"
                  style={{ background: "var(--st-trough-bg)" }}
                >
                  <div
                    className="h-full rounded-full transition-all duration-300 ease-out"
                    style={{
                      width: `${Math.max(4, progress.percent)}%`,
                      background:
                        modeKind === "uninstall"
                          ? "linear-gradient(90deg, #ff9f0a, #ff453a)"
                          : "linear-gradient(90deg, #0a84ff, #32d74b)",
                    }}
                  />
                </div>

                {modeKind === "install" && (
                  <div className="mt-4 flex flex-col gap-2">
                    {INSTALL_MILESTONES.map((m) => {
                      const done = progress.percent >= m.threshold;
                      return (
                        <div
                          key={m.label}
                          className="flex items-center gap-2.5 text-[12px]"
                          style={{
                            color: done
                              ? "var(--st-text-1)"
                              : "var(--st-text-3)",
                          }}
                        >
                          <span
                            className="flex h-4 w-4 items-center justify-center rounded-full"
                            style={{
                              background: done
                                ? "var(--st-green)"
                                : "var(--st-trough-bg)",
                              color: "#ffffff",
                            }}
                          >
                            {done && <Check className="h-2.5 w-2.5" strokeWidth={3} />}
                          </span>
                          <span>{m.label}</span>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>
          )}

          {stage === "done" && (
            <div className="flex h-full flex-col justify-center gap-4 px-2">
              <div className="flex flex-col items-center text-center">
                <div
                  className="mb-3 flex h-14 w-14 items-center justify-center rounded-full"
                  style={{
                    background: "rgba(50, 215, 75, 0.16)",
                    color: "var(--st-green)",
                  }}
                >
                  <CheckCircle2 className="h-8 w-8" />
                </div>
                <h2
                  className="text-[19px] font-semibold tracking-tight"
                  style={{ color: "var(--st-text-1)" }}
                >
                  {modeKind === "uninstall"
                    ? "StackTray Uninstalled"
                    : "StackTray is Installed"}
                </h2>
                <p
                  className="mt-1 max-w-[360px] text-[12px]"
                  style={{ color: "var(--st-text-2)" }}
                >
                  {doneMessage || "All set and ready to go."}
                </p>
              </div>

              {modeKind === "install" && (
                <>
                  <div className="st-card flex items-center gap-3 rounded-[16px] px-4 py-3">
                    <Sparkles
                      className="h-4 w-4 shrink-0"
                      style={{ color: "var(--st-blue)" }}
                    />
                    <div
                      className="text-[12px] leading-snug"
                      style={{ color: "var(--st-text-2)" }}
                    >
                      Press{" "}
                      <kbd
                        className="rounded px-1.5 py-0.5 font-mono text-[11px] font-semibold"
                        style={{
                          background: "var(--st-kbd-bg)",
                          color: "var(--st-text-1)",
                        }}
                      >
                        Alt+Shift+S
                      </kbd>{" "}
                      from anywhere to open or hide StackTray, and{" "}
                      <kbd
                        className="rounded px-1.5 py-0.5 font-mono text-[11px] font-semibold"
                        style={{
                          background: "var(--st-kbd-bg)",
                          color: "var(--st-text-1)",
                        }}
                      >
                        T
                      </kbd>{" "}
                      for Light/Dark mode.
                    </div>
                  </div>

                  <div className="st-card overflow-hidden rounded-[18px]">
                    <ToggleRow
                      title="Launch StackTray now"
                      subtitle="Start monitoring AI agents, MCPs, ports & Docker"
                      checked={launchAfter}
                      onChange={setLaunchAfter}
                    />
                    {launchAfter && (
                      <ToggleRow
                        title="Open silently in background tray"
                        subtitle="Start minimized in system tray / chosen dock mode"
                        checked={launchSilent}
                        onChange={setLaunchSilent}
                      />
                    )}
                  </div>
                </>
              )}
            </div>
          )}
        </main>

        {/* Bottom Action Footer */}
        <footer
          className="flex items-center justify-between px-5 py-3.5"
          style={{ borderTop: "0.5px solid var(--st-divider)" }}
        >
          {stage === "configure" ? (
            <>
              <div className="flex items-center gap-2">
                {isUpdate ? (
                  <button
                    onClick={() => setStage("uninstall_confirm")}
                    className="rounded-full px-3.5 py-1.5 text-[12px] font-semibold transition-colors"
                    style={{
                      background: "var(--st-red-soft)",
                      color: "var(--st-red)",
                    }}
                  >
                    Uninstall
                  </button>
                ) : (
                  <button
                    onClick={() => void quitApp()}
                    className="rounded-full px-3.5 py-1.5 text-[12px] font-medium"
                    style={{ color: "var(--st-text-2)" }}
                  >
                    Cancel
                  </button>
                )}
              </div>

              <button
                onClick={() => void handleStartInstall()}
                disabled={!installDir.trim()}
                className="rounded-full px-5 py-2 text-[12.5px] font-semibold text-white shadow-sm transition-transform active:scale-95 disabled:opacity-45"
                style={{ background: "var(--st-blue)" }}
              >
                {isUpdate ? "Update StackTray" : "Install StackTray"}
              </button>
            </>
          ) : stage === "done" ? (
            <>
              <span
                className="text-[11px]"
                style={{ color: "var(--st-text-3)" }}
              >
                MIT License · Open Source
              </span>
              <button
                onClick={() => void handleFinish()}
                className="rounded-full px-6 py-2 text-[12.5px] font-semibold text-white shadow-sm transition-transform active:scale-95"
                style={{ background: "var(--st-blue)" }}
              >
                {modeKind === "install" && launchAfter
                  ? "Launch & Finish"
                  : "Finish"}
              </button>
            </>
          ) : (
            <span
              className="w-full text-center text-[11px]"
              style={{ color: "var(--st-text-3)" }}
            >
              {stage === "progress"
                ? "Please wait while StackTray completes setup…"
                : "Confirm removal or go back to update settings"}
            </span>
          )}
        </footer>
      </div>
    </div>
  );
}

function ToggleRow({
  title,
  subtitle,
  checked,
  onChange,
}: {
  title: string;
  subtitle: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <div
      onClick={() => onChange(!checked)}
      className="ios-row flex cursor-pointer items-center justify-between gap-3 px-3.5 py-2"
    >
      <div className="min-w-0">
        <div
          className="text-[12px] font-medium leading-tight"
          style={{ color: "var(--st-text-1)" }}
        >
          {title}
        </div>
        <div className="mt-0.5 text-[10.5px] leading-tight" style={{ color: "var(--st-text-3)" }}>
          {subtitle}
        </div>
      </div>

      {/* Authentic iOS Switch */}
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={(e) => {
          e.stopPropagation();
          onChange(!checked);
        }}
        className="relative h-[22px] w-[38px] shrink-0 rounded-full transition-colors duration-200"
        style={{
          background: checked ? "var(--st-green)" : "var(--st-trough-bg)",
        }}
      >
        <span
          className="absolute top-[2px] h-[18px] w-[18px] rounded-full bg-white shadow-sm transition-transform duration-200"
          style={{
            left: 2,
            transform: checked ? "translateX(16px)" : "translateX(0px)",
          }}
        />
      </button>
    </div>
  );
}
