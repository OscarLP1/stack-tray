import { ExternalLink, Globe, Radio, Trash2 } from "lucide-react";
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

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between px-1">
        <span className="text-[11px] text-zinc-500">
          {showSystem
            ? `Showing all ${ports.length} TCP listeners`
            : `Showing ${devCount} dev ports`}
        </span>
        <button
          onClick={() => setShowSystem((s) => !s)}
          className={`rounded-md px-2 py-0.5 text-[11px] font-medium transition-colors ${
            showSystem
              ? "bg-white/12 text-zinc-200"
              : "text-zinc-500 hover:bg-white/[0.05] hover:text-zinc-300"
          }`}
        >
          {showSystem ? "Dev Only" : `Show System (${ports.length - devCount})`}
        </button>
      </div>

      {visible.length === 0 ? (
        <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-white/[0.08] py-12 text-center">
          <Radio className="mb-2 h-6 w-6 text-zinc-600" />
          <p className="text-xs font-medium text-zinc-400">
            No active listening dev ports
          </p>
          <p className="mt-1 max-w-[260px] text-[11px] text-zinc-600">
            Start Vite, Next.js, FastAPI, Postgres, or any local server to see
            and manage it here.
          </p>
        </div>
      ) : (
        <div className="flex flex-col gap-1.5">
          {visible.map((entry) => {
            const isKilling = killingPids.has(entry.pid);
            return (
              <div
                key={`${entry.port}-${entry.pid}`}
                className="group flex items-center gap-2.5 rounded-xl border border-white/[0.06] bg-white/[0.025] px-2.5 py-2 transition-all hover:border-white/[0.12] hover:bg-white/[0.04]"
              >
                {/* Port badge */}
                <div className="flex min-w-[62px] flex-col items-center justify-center rounded-lg border border-emerald-500/25 bg-emerald-500/10 px-1.5 py-1 font-mono">
                  <span className="text-[12.5px] font-semibold leading-none text-emerald-400 tabular-nums">
                    :{entry.port}
                  </span>
                  <span className="mt-0.5 text-[9px] uppercase text-emerald-500/70">
                    {entry.protocol}
                  </span>
                </div>

                {/* Service / Project */}
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="truncate text-[13px] font-medium text-zinc-100">
                      {entry.displayName}
                    </span>
                  </div>
                  <div className="mt-0.5 flex items-center gap-1.5 font-mono text-[10.5px] text-zinc-500">
                    <span className="truncate">{entry.processName}</span>
                    <span>·</span>
                    <span>PID {entry.pid}</span>
                    <span>·</span>
                    <span className="tabular-nums">
                      {formatBytes(entry.memoryBytes)}
                    </span>
                  </div>
                </div>

                {/* Actions */}
                <div className="flex shrink-0 items-center gap-1">
                  {entry.url && (
                    <button
                      onClick={() => void openExternalUrl(entry.url!)}
                      title={`Open ${entry.url}`}
                      className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/[0.08] bg-white/[0.03] text-zinc-400 transition-colors hover:border-cyan-500/40 hover:bg-cyan-500/15 hover:text-cyan-300"
                    >
                      <ExternalLink className="h-3.5 w-3.5" />
                    </button>
                  )}
                  <button
                    disabled={isKilling}
                    onClick={() => onKill(entry)}
                    title={`Kill process on port ${entry.port} (PID ${entry.pid})`}
                    className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/[0.08] bg-white/[0.03] text-zinc-400 transition-colors hover:border-red-500/40 hover:bg-red-500/15 hover:text-red-300 disabled:opacity-40"
                  >
                    {isKilling ? (
                      <span className="h-3 w-3 animate-spin rounded-full border border-red-300 border-t-transparent" />
                    ) : (
                      <Trash2 className="h-3.5 w-3.5" />
                    )}
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {visible.length > 0 && (
        <div className="flex items-center gap-1.5 px-1 pt-0.5 text-[10.5px] text-zinc-600">
          <Globe className="h-3 w-3" />
          <span>Click external icon to open HTTP endpoints in your browser</span>
        </div>
      )}
    </div>
  );
}
