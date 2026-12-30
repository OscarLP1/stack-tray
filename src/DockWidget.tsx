import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import {
  formatBytes,
  getCachedSummary,
  getPlacementMode,
  getSyncedTheme,
  isTauriRuntime,
  toggleMainPopover,
} from "./api";
import type { PlacementMode, StackSummary } from "./types";

export default function DockWidget() {
  const [mode, setMode] = useState<PlacementMode>("bottom_pill");
  const [theme, setTheme] = useState<"dark" | "light">("dark");
  const [summary, setSummary] = useState<StackSummary | null>(null);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark");
  }, [theme]);

  useEffect(() => {
    let active = true;
    void (async () => {
      const [m, t, s] = await Promise.all([
        getPlacementMode(),
        getSyncedTheme(),
        getCachedSummary(),
      ]);
      if (!active) return;
      if (m !== "tray") setMode(m);
      setTheme(t);
      if (s) setSummary(s);
    })();

    if (!isTauriRuntime()) return;

    const unlisteners: Promise<() => void>[] = [
      listen<StackSummary>("stack-summary-updated", (ev) => {
        setSummary(ev.payload);
      }),
      listen<PlacementMode>("placement-mode-changed", (ev) => {
        if (ev.payload !== "tray") setMode(ev.payload);
      }),
      listen<string>("theme-changed", (ev) => {
        setTheme(ev.payload === "light" ? "light" : "dark");
      }),
    ];

    return () => {
      active = false;
      for (const p of unlisteners) {
        void p.then((fn) => fn());
      }
    };
  }, []);

  const zombies = summary?.zombieCount ?? 0;
  const ports = summary?.devPortCount ?? 0;
  const ramLabel = summary ? formatBytes(summary.trackedMemoryBytes) : "…";

  if (mode === "right_edge") {
    return (
      <button
        onClick={() => void toggleMainPopover()}
        title="Open StackTray (Alt+Shift+S)"
        className="st-shell flex h-full w-full flex-col items-center justify-center gap-2.5 rounded-l-[15px] border-r-0 transition-transform active:scale-95"
      >
        <span
          className="h-2.5 w-2.5 rounded-full"
          style={{
            background: zombies > 0 ? "var(--st-orange)" : "var(--st-green)",
            boxShadow: `0 0 9px ${zombies > 0 ? "var(--st-orange)" : "var(--st-green)"}`,
          }}
        />
        <span
          className="h-9 w-[3.5px] rounded-full"
          style={{ background: "var(--st-text-3)" }}
        />
      </button>
    );
  }

  if (mode === "top_notch_right" || mode === "top_notch_center") {
    return (
      <button
        onClick={() => void toggleMainPopover()}
        title="Open StackTray (Alt+Shift+S)"
        className="flex h-full w-full items-center justify-center gap-2 rounded-b-[15px] border border-t-0 border-white/15 bg-[#060709]/95 px-3 text-[11.5px] font-semibold text-zinc-100 tabular-nums transition-opacity hover:bg-[#0d0f14]"
      >
        <span
          className="h-2 w-2 shrink-0 rounded-full"
          style={{
            background: zombies > 0 ? "#ff9f0a" : "#32d74b",
            boxShadow: `0 0 8px ${zombies > 0 ? "#ff9f0a" : "#32d74b"}`,
          }}
        />
        <span>{ramLabel}</span>
        <span className="text-white/30">·</span>
        <span className="text-white/70">{ports}p</span>
        {zombies > 0 && (
          <>
            <span className="text-white/30">·</span>
            <span className="rounded-full bg-amber-500/25 px-1.5 py-0.2 text-[10px] font-bold text-amber-300">
              {zombies}Z
            </span>
          </>
        )}
      </button>
    );
  }

  // Default companion widget: Bottom-Right Floating Mini-Pill (iOS Live Activity)
  return (
    <div className="flex h-full w-full items-center justify-center p-[2px]">
      <button
        onClick={() => void toggleMainPopover()}
        title="Open StackTray (Alt+Shift+S)"
        className="st-shell flex h-full w-full items-center justify-center gap-2 rounded-full px-3.5 text-[12px] font-semibold tabular-nums transition-transform active:scale-[0.97]"
      >
        <span
          className="h-2 w-2 shrink-0 rounded-full"
          style={{
            background: zombies > 0 ? "var(--st-orange)" : "var(--st-green)",
            boxShadow: `0 0 8px ${zombies > 0 ? "var(--st-orange)" : "var(--st-green)"}`,
          }}
        />
        <span style={{ color: "var(--st-text-1)" }}>{ramLabel}</span>
        <span style={{ color: "var(--st-text-3)" }}>·</span>
        <span style={{ color: "var(--st-text-2)" }}>{ports} Ports</span>
        {zombies > 0 && (
          <span
            className="rounded-full px-1.5 py-0.5 text-[10px] font-bold leading-none"
            style={{
              background: "var(--st-orange-soft)",
              color: "var(--st-orange)",
            }}
          >
            {zombies} Zombie
          </span>
        )}
      </button>
    </div>
  );
}
