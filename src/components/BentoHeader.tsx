import { CheckCircle2 } from "lucide-react";
import { formatBytes } from "../api";
import type { SystemSnapshot } from "../types";

interface BentoHeaderProps {
  snapshot: SystemSnapshot | null;
  cleaningZombies: boolean;
  onCleanZombies: () => void;
}

export function BentoHeader({
  snapshot,
  cleaningZombies,
  onCleanZombies,
}: BentoHeaderProps) {
  const summary = snapshot?.summary;
  const hostMemPct = snapshot
    ? Math.min(
        100,
        Math.round(
          (snapshot.hostMemoryUsedBytes /
            Math.max(1, snapshot.hostMemoryTotalBytes)) *
            100
        )
      )
    : 0;

  const radius = 20;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference * (1 - hostMemPct / 100);
  const ringColor =
    hostMemPct >= 85
      ? "var(--st-red)"
      : hostMemPct >= 68
        ? "var(--st-orange)"
        : "var(--st-green)";

  const hasZombies = (summary?.zombieCount ?? 0) > 0;

  return (
    <div className="grid grid-cols-[1.15fr_1fr] gap-2.5">
      {/* Left Control Center Bento: Memory Ring Gauge */}
      <div className="st-card flex items-center gap-3 rounded-[20px] px-3.5 py-3">
        <div className="relative h-12 w-12 shrink-0">
          <svg
            width="48"
            height="48"
            viewBox="0 0 48 48"
            className="block -rotate-90"
          >
            <circle
              cx="24"
              cy="24"
              r={radius}
              fill="none"
              stroke="var(--st-ring-track)"
              strokeWidth="4.5"
            />
            <circle
              cx="24"
              cy="24"
              r={radius}
              fill="none"
              stroke={ringColor}
              strokeWidth="4.5"
              strokeLinecap="round"
              strokeDasharray={circumference}
              strokeDashoffset={dashOffset}
              style={{ transition: "stroke-dashoffset 450ms ease" }}
            />
          </svg>
          <span
            className="absolute inset-0 flex items-center justify-center text-[11px] font-semibold tabular-nums"
            style={{ color: "var(--st-text-1)" }}
          >
            {snapshot ? `${hostMemPct}%` : "–"}
          </span>
        </div>

        <div className="min-w-0">
          <div
            className="text-[11px] font-medium"
            style={{ color: "var(--st-text-2)" }}
          >
            Dev Stack
          </div>
          <div
            className="mt-0.5 truncate text-[18px] font-semibold leading-tight tracking-tight tabular-nums"
            style={{ color: "var(--st-text-1)" }}
          >
            {summary ? formatBytes(summary.trackedMemoryBytes) : "—"}
          </div>
          <div
            className="mt-0.5 text-[11px] tabular-nums"
            style={{ color: "var(--st-text-3)" }}
          >
            {snapshot
              ? `CPU ${snapshot.hostCpuPercent.toFixed(0)}% · Live`
              : "Scanning…"}
          </div>
        </div>
      </div>

      {/* Right Control Center Bento: Zombie Guard or Clean Health Status */}
      {hasZombies && summary ? (
        <div
          className="flex flex-col justify-between rounded-[20px] px-3.5 py-3"
          style={{
            background: "var(--st-tile-zombie-bg)",
            border: "0.5px solid var(--st-tile-zombie-border)",
          }}
        >
          <div className="flex items-center justify-between">
            <span
              className="text-[11px] font-semibold"
              style={{ color: "var(--st-orange)" }}
            >
              Zombie MCP
            </span>
            <span
              className="h-2 w-2 rounded-full"
              style={{
                background: "var(--st-orange)",
                boxShadow: "0 0 9px var(--st-orange)",
              }}
            />
          </div>

          <div
            className="mt-0.5 truncate text-[14.5px] font-semibold tracking-tight tabular-nums"
            style={{ color: "var(--st-text-1)" }}
          >
            {summary.zombieCount} Orphan ·{" "}
            {formatBytes(summary.reclaimableZombieBytes)}
          </div>

          <button
            disabled={cleaningZombies}
            onClick={onCleanZombies}
            className="mt-2 w-full rounded-full px-2.5 py-1 text-center text-[11.5px] font-semibold tracking-tight shadow-sm transition-transform active:scale-[0.97] disabled:opacity-50"
            style={{
              background: "var(--st-sweep-bg)",
              color: "var(--st-sweep-text)",
            }}
          >
            {cleaningZombies ? "Sweeping…" : "Sweep Now"}
          </button>
        </div>
      ) : (
        <div
          className="flex flex-col justify-between rounded-[20px] px-3.5 py-3"
          style={{
            background: "var(--st-tile-ok-bg)",
            border: "0.5px solid var(--st-tile-ok-border)",
          }}
        >
          <div className="flex items-center justify-between">
            <span
              className="text-[11px] font-semibold"
              style={{ color: "var(--st-green)" }}
            >
              Stack Health
            </span>
            <CheckCircle2
              className="h-3.5 w-3.5"
              style={{ color: "var(--st-green)" }}
            />
          </div>

          <div
            className="mt-0.5 text-[15px] font-semibold tracking-tight"
            style={{ color: "var(--st-text-1)" }}
          >
            No Zombies
          </div>

          <div
            className="mt-1 truncate text-[11px] tabular-nums"
            style={{ color: "var(--st-text-2)" }}
          >
            {summary
              ? `${summary.mcpCount} MCP · ${summary.devPortCount} Ports · ${summary.dockerRunningCount} Docker`
              : "Checking stack…"}
          </div>
        </div>
      )}
    </div>
  );
}
