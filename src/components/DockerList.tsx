import { Box, Play, RotateCw, Square } from "lucide-react";
import { formatBytes } from "../api";
import type { DockerAction, DockerContainer, DockerStatus } from "../types";

interface DockerListProps {
  docker: DockerStatus;
  query: string;
  busyContainers: Set<string>;
  onAction: (container: DockerContainer, action: DockerAction) => void;
  onRetry: () => void;
}

export function DockerList({
  docker,
  query,
  busyContainers,
  onAction,
  onRetry,
}: DockerListProps) {
  if (!docker.available) {
    return (
      <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-white/[0.08] py-12 text-center">
        <Box className="mb-2 h-6 w-6 text-zinc-600" />
        <p className="text-xs font-medium text-zinc-300">
          {docker.error ?? "Docker is not available"}
        </p>
        <p className="mt-1 max-w-[260px] text-[11px] text-zinc-500">
          Start Docker Desktop or OrbStack/Colima to monitor and control
          containers directly from the tray.
        </p>
        <button
          onClick={onRetry}
          className="mt-3 rounded-lg border border-white/10 bg-white/[0.05] px-3 py-1 text-[11px] font-medium text-zinc-300 hover:bg-white/10"
        >
          Retry Connection
        </button>
      </div>
    );
  }

  const q = query.trim().toLowerCase();
  const filtered = docker.containers.filter((c) => {
    if (!q) return true;
    return (
      c.name.toLowerCase().includes(q) ||
      c.image.toLowerCase().includes(q) ||
      c.ports.some((p) => p.toLowerCase().includes(q)) ||
      c.id.toLowerCase().includes(q)
    );
  });

  if (filtered.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-white/[0.08] py-12 text-center">
        <Box className="mb-2 h-6 w-6 text-zinc-600" />
        <p className="text-xs font-medium text-zinc-400">
          No Docker containers found
        </p>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-1.5">
      {filtered.map((container) => {
        const isRunning = container.state === "running";
        const isBusy = busyContainers.has(container.id);

        return (
          <div
            key={container.id}
            className={`flex items-center gap-2.5 rounded-xl border px-2.5 py-2 transition-all ${
              isRunning
                ? "border-white/[0.07] bg-white/[0.03] hover:border-white/[0.14]"
                : "border-white/[0.04] bg-white/[0.015] opacity-70 hover:opacity-100"
            }`}
          >
            {/* Status dot + container icon */}
            <div className="relative flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border border-sky-500/25 bg-sky-500/10 text-sky-400">
              <Box className="h-3.5 w-3.5" />
              <span
                className={`absolute -right-0.5 -top-0.5 h-2 w-2 rounded-full ring-2 ring-[#0b0d12] ${
                  isRunning ? "bg-emerald-400" : "bg-zinc-600"
                }`}
              />
            </div>

            {/* Container info */}
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-1.5">
                <span className="truncate text-[13px] font-medium text-zinc-100">
                  {container.name}
                </span>
              </div>
              <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[10.5px] text-zinc-500">
                <span className="truncate font-mono">{container.image}</span>
                <span>·</span>
                <span className="truncate">{container.status}</span>
              </div>
              {container.ports.length > 0 && (
                <div className="mt-1 flex flex-wrap gap-1">
                  {container.ports.slice(0, 3).map((port) => (
                    <span
                      key={port}
                      className="rounded bg-white/[0.06] px-1.5 py-0.5 font-mono text-[9.5px] text-zinc-300"
                    >
                      {port}
                    </span>
                  ))}
                </div>
              )}
            </div>

            {/* Stats + Actions */}
            <div className="flex shrink-0 items-center gap-2">
              {isRunning && container.memoryBytes !== null && (
                <div className="text-right font-mono tabular-nums">
                  <div className="text-[11.5px] font-medium text-zinc-200">
                    {formatBytes(container.memoryBytes)}
                  </div>
                  {container.cpuPercent !== null && (
                    <div className="text-[10px] text-zinc-500">
                      {container.cpuPercent.toFixed(1)}%
                    </div>
                  )}
                </div>
              )}

              <div className="flex items-center gap-1">
                {isRunning ? (
                  <>
                    <button
                      disabled={isBusy}
                      onClick={() => onAction(container, "restart")}
                      title={`Restart ${container.name}`}
                      className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/[0.08] bg-white/[0.03] text-zinc-400 transition-colors hover:border-amber-500/40 hover:bg-amber-500/15 hover:text-amber-300 disabled:opacity-40"
                    >
                      <RotateCw
                        className={`h-3.5 w-3.5 ${isBusy ? "animate-spin" : ""}`}
                      />
                    </button>
                    <button
                      disabled={isBusy}
                      onClick={() => onAction(container, "stop")}
                      title={`Stop ${container.name}`}
                      className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/[0.08] bg-white/[0.03] text-zinc-400 transition-colors hover:border-red-500/40 hover:bg-red-500/15 hover:text-red-300 disabled:opacity-40"
                    >
                      <Square className="h-3 w-3 fill-current" />
                    </button>
                  </>
                ) : (
                  <button
                    disabled={isBusy}
                    onClick={() => onAction(container, "start")}
                    title={`Start ${container.name}`}
                    className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/[0.08] bg-white/[0.03] text-zinc-400 transition-colors hover:border-emerald-500/40 hover:bg-emerald-500/15 hover:text-emerald-300 disabled:opacity-40"
                  >
                    <Play className="h-3 w-3 fill-current" />
                  </button>
                )}
              </div>
            </div>
          </div>
        );
      })}
    </div>
  );
}
