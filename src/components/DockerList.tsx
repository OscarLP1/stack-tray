import { Box, Play, RotateCw } from "lucide-react";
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
      <div className="st-card flex flex-col items-center justify-center rounded-[18px] px-5 py-11 text-center">
        <div className="ios-squircle sq-sky mb-3">
          <Box className="h-4 w-4" />
        </div>
        <p
          className="text-[13.5px] font-semibold"
          style={{ color: "var(--st-text-1)" }}
        >
          {docker.error ?? "Docker is not running"}
        </p>
        <p
          className="mt-1 max-w-[250px] text-[11.5px] leading-relaxed"
          style={{ color: "var(--st-text-3)" }}
        >
          Launch Docker Desktop, OrbStack, or Colima to monitor and control
          containers here.
        </p>
        <button
          onClick={onRetry}
          className="mt-3.5 rounded-full px-4 py-1.5 text-[12px] font-semibold text-white transition-transform active:scale-95"
          style={{ background: "var(--st-blue)" }}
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
      <div className="st-card flex flex-col items-center justify-center rounded-[18px] px-4 py-11 text-center">
        <div className="ios-squircle sq-sky mb-3">
          <Box className="h-4 w-4" />
        </div>
        <p
          className="text-[13px] font-semibold"
          style={{ color: "var(--st-text-1)" }}
        >
          No Docker containers found
        </p>
      </div>
    );
  }

  const running = filtered.filter((c) => c.state === "running");
  const stopped = filtered.filter((c) => c.state !== "running");

  const renderGroup = (title: string, list: DockerContainer[]) => (
    <div className="flex flex-col gap-1.5">
      <div
        className="px-2.5 text-[10.5px] font-semibold uppercase tracking-wider"
        style={{ color: "var(--st-text-3)" }}
      >
        {title}
      </div>
      <div className="st-card overflow-hidden rounded-[18px]">
        {list.map((container) => {
          const isRunning = container.state === "running";
          const isBusy = busyContainers.has(container.id);
          return (
            <div
              key={container.id}
              className="ios-row group flex items-center gap-3 px-3.5 py-2.5"
            >
              <div className="relative shrink-0">
                <div
                  className={`ios-squircle ${isRunning ? "sq-sky" : "sq-gray"}`}
                >
                  <Box className="h-[15px] w-[15px]" strokeWidth={2.2} />
                </div>
                {isRunning && (
                  <span
                    className="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full ring-2"
                    style={{
                      background: "var(--st-green)",
                      boxShadow: "0 0 6px var(--st-green)",
                    }}
                  />
                )}
              </div>

              <div className="min-w-0 flex-1">
                <div
                  className="truncate text-[13.5px] font-medium tracking-tight"
                  style={{ color: "var(--st-text-1)" }}
                >
                  {container.name}
                </div>
                <div
                  className="mt-0.5 truncate text-[11.5px]"
                  style={{ color: "var(--st-text-3)" }}
                >
                  {container.image}
                  {container.ports.length > 0 && ` · ${container.ports[0]}`}
                </div>
              </div>

              <div className="flex shrink-0 items-center gap-1.5">
                {isRunning && container.memoryBytes !== null && (
                  <div className="mr-1 text-right tabular-nums group-hover:hidden">
                    <div
                      className="text-[12px] font-medium"
                      style={{ color: "var(--st-text-1)" }}
                    >
                      {formatBytes(container.memoryBytes)}
                    </div>
                    {container.cpuPercent !== null && (
                      <div
                        className="text-[10.5px]"
                        style={{ color: "var(--st-text-3)" }}
                      >
                        {container.cpuPercent.toFixed(1)}%
                      </div>
                    )}
                  </div>
                )}

                {isRunning ? (
                  <>
                    <button
                      disabled={isBusy}
                      onClick={() => onAction(container, "restart")}
                      title={`Restart ${container.name}`}
                      className="st-circle-btn hidden h-7 w-7 items-center justify-center rounded-full disabled:opacity-45 group-hover:flex"
                    >
                      <RotateCw
                        className={`h-3.5 w-3.5 ${isBusy ? "animate-spin" : ""}`}
                      />
                    </button>
                    <button
                      disabled={isBusy}
                      onClick={() => onAction(container, "stop")}
                      title={`Stop ${container.name}`}
                      className="hidden rounded-full px-3 py-1 text-[11.5px] font-semibold transition-transform active:scale-95 disabled:opacity-45 group-hover:inline-flex"
                      style={{
                        background: "var(--st-red-soft)",
                        color: "var(--st-red)",
                      }}
                    >
                      Stop
                    </button>
                  </>
                ) : (
                  <button
                    disabled={isBusy}
                    onClick={() => onAction(container, "start")}
                    title={`Start ${container.name}`}
                    className="inline-flex items-center gap-1 rounded-full px-3 py-1 text-[11.5px] font-semibold transition-transform active:scale-95 disabled:opacity-45"
                    style={{
                      background: "var(--st-blue-soft)",
                      color: "var(--st-blue)",
                    }}
                  >
                    <Play className="h-3 w-3 fill-current" />
                    Start
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );

  return (
    <div className="flex flex-col gap-3">
      {running.length > 0 && renderGroup(`Running (${running.length})`, running)}
      {stopped.length > 0 && renderGroup(`Stopped (${stopped.length})`, stopped)}
    </div>
  );
}
