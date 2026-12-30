import { ArrowUpRight, Radio } from "lucide-react";
import { useState } from "react";
import { formatBytes, openExternalUrl } from "../api";
import type { PortEntry } from "../types";

interface PortListProps {
  ports: PortEntry[];
  query: string;
  killingPids: Set<number>;
  onKill: (entry: PortEntry) => void;
}

export function PortList({ ports, query, killingPids, onKill }: PortListProps) {
  const [showSystem, setShowSystem] = useState(false);

  const q = query.trim().toLowerCase();
  const visible = ports.filter((entry) => {
    if (!showSystem && !entry.isDevPort) return false;
    if (!q) return true;
    return (
      String(entry.port).includes(q) ||
      entry.displayName.toLowerCase().includes(q) ||
      entry.processName.toLowerCase().includes(q) ||
      (entry.framework?.toLowerCase().includes(q) ?? false) ||
      (entry.projectDir?.toLowerCase().includes(q) ?? false) ||
      String(entry.pid).includes(q)
    );
  });

  const devCount = ports.filter((p) => p.isDevPort).length;
  const hiddenCount = Math.max(0, ports.length - devCount);

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between px-2.5">
        <span
          className="text-[10.5px] font-semibold uppercase tracking-wider"
          style={{ color: "var(--st-text-3)" }}
        >
          {showSystem
            ? `All TCP Listeners (${ports.length})`
            : `Active Dev Ports (${devCount})`}
        </span>
        {hiddenCount > 0 && (
          <button
            onClick={() => setShowSystem((s) => !s)}
            className="text-[11.5px] font-medium transition-opacity hover:opacity-80"
            style={{ color: "var(--st-blue)" }}
          >
            {showSystem ? "Dev Only" : `Show System (${hiddenCount})`}
          </button>
        )}
      </div>

      {visible.length === 0 ? (
        <div className="st-card flex flex-col items-center justify-center rounded-[18px] px-4 py-11 text-center">
          <div className="ios-squircle sq-blue mb-3">
            <Radio className="h-4 w-4" />
          </div>
          <p
            className="text-[13px] font-semibold"
            style={{ color: "var(--st-text-1)" }}
          >
            No active dev ports
          </p>
          <p
            className="mt-1 max-w-[240px] text-[11.5px] leading-relaxed"
            style={{ color: "var(--st-text-3)" }}
          >
            Start Vite, Next.js, FastAPI, or PostgreSQL to inspect and free
            ports in one tap.
          </p>
        </div>
      ) : (
        <div className="st-card overflow-hidden rounded-[18px]">
          {visible.map((entry) => {
            const isKilling = killingPids.has(entry.pid);
            return (
              <div
                key={`${entry.port}-${entry.pid}`}
                className="ios-row group flex items-center gap-3 px-3.5 py-2.5"
              >
                {/* Apple-style Port Pill */}
                <div
                  className="min-w-[58px] shrink-0 rounded-[10px] px-2 py-1.5 text-center text-[12px] font-semibold tabular-nums"
                  style={{
                    background: "var(--st-blue-soft)",
                    color: "var(--st-blue)",
                  }}
                >
                  :{entry.port}
                </div>

                {/* Name + Process */}
                <div className="min-w-0 flex-1">
                  <div
                    className="truncate text-[13.5px] font-medium tracking-tight"
                    style={{ color: "var(--st-text-1)" }}
                  >
                    {entry.displayName}
                  </div>
                  <div
                    className="mt-0.5 truncate text-[11.5px] tabular-nums"
                    style={{ color: "var(--st-text-3)" }}
                  >
                    {entry.processName} · PID {entry.pid}
                  </div>
                </div>

                {/* Memory / Open / Stop */}
                <div className="flex shrink-0 items-center gap-1.5">
                  <span
                    className="text-[12px] font-medium tabular-nums group-hover:hidden"
                    style={{ color: "var(--st-text-2)" }}
                  >
                    {formatBytes(entry.memoryBytes)}
                  </span>

                  {entry.url && (
                    <button
                      onClick={() => {
                        void openExternalUrl(entry.url!).catch(() => {
                          // Prevent unhandled rejection if OS opener fails
                        });
                      }}
                      title={`Open ${entry.url}`}
                      className="st-circle-btn flex h-7 w-7 items-center justify-center rounded-full"
                    >
                      <ArrowUpRight className="h-3.5 w-3.5" />
                    </button>
                  )}

                  <button
                    disabled={isKilling}
                    onClick={() => onKill(entry)}
                    title={`Stop process on port ${entry.port}`}
                    className="hidden rounded-full px-3 py-1 text-[11.5px] font-semibold transition-transform active:scale-95 disabled:opacity-45 group-hover:inline-flex"
                    style={{
                      background: "var(--st-red-soft)",
                      color: "var(--st-red)",
                    }}
                  >
                    {isKilling ? "…" : "Stop"}
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
