import {
  Bot,
  ChevronDown,
  ChevronRight,
  Cpu,
  Layers,
  Plug,
  Skull,
  Sparkles,
  Trash2,
} from "lucide-react";
import { useState } from "react";
import { formatBytes, formatUptime } from "../api";
import type { AiCategory, AiProcess } from "../types";

interface AiAgentListProps {
  items: AiProcess[];
  query: string;
  killingPids: Set<number>;
  onKill: (proc: AiProcess) => void;
}

type CategoryFilter = "all" | AiCategory;

const CATEGORY_META: Record<
  AiCategory,
  { label: string; color: string; bg: string; icon: typeof Bot }
> = {
  mcp_server: {
    label: "MCP",
    color: "text-emerald-400",
    bg: "bg-emerald-500/12 border-emerald-500/25",
    icon: Plug,
  },
  agent: {
    label: "Agent",
    color: "text-violet-400",
    bg: "bg-violet-500/12 border-violet-500/25",
    icon: Bot,
  },
  local_llm: {
    label: "LLM",
    color: "text-cyan-400",
    bg: "bg-cyan-500/12 border-cyan-500/25",
    icon: Sparkles,
  },
  ai_ide: {
    label: "IDE",
    color: "text-zinc-300",
    bg: "bg-zinc-500/15 border-zinc-500/25",
    icon: Layers,
  },
};

export function AiAgentList({
  items,
  query,
  killingPids,
  onKill,
}: AiAgentListProps) {
  const [filter, setFilter] = useState<CategoryFilter>("all");
  const [expandedPid, setExpandedPid] = useState<number | null>(null);
  const [confirmPid, setConfirmPid] = useState<number | null>(null);

  const q = query.trim().toLowerCase();
  const filtered = items.filter((item) => {
    if (filter !== "all" && item.category !== filter) return false;
    if (!q) return true;
    return (
      item.displayName.toLowerCase().includes(q) ||
      item.rawName.toLowerCase().includes(q) ||
      item.command.toLowerCase().includes(q) ||
      (item.parentLabel?.toLowerCase().includes(q) ?? false) ||
      String(item.pid).includes(q)
    );
  });

  const handleKillClick = (proc: AiProcess) => {
    if (proc.category === "ai_ide" && confirmPid !== proc.pid) {
      setConfirmPid(proc.pid);
      setTimeout(() => {
        setConfirmPid((prev) => (prev === proc.pid ? null : prev));
      }, 3000);
      return;
    }
    setConfirmPid(null);
    onKill(proc);
  };

  return (
    <div className="flex flex-col gap-2">
      {/* Sub-filter pills */}
      <div className="flex items-center gap-1.5 px-1">
        {(
          [
            ["all", "All"],
            ["mcp_server", "MCPs"],
            ["agent", "Agents"],
            ["local_llm", "LLMs"],
            ["ai_ide", "IDEs"],
          ] as const
        ).map(([key, label]) => {
          const count =
            key === "all"
              ? items.length
              : items.filter((i) => i.category === key).length;
          const active = filter === key;
          return (
            <button
              key={key}
              onClick={() => setFilter(key)}
              className={`rounded-md px-2 py-0.5 text-[11px] font-medium transition-colors ${
                active
                  ? "bg-white/12 text-zinc-100"
                  : "text-zinc-500 hover:bg-white/[0.05] hover:text-zinc-300"
              }`}
            >
              {label}
              {count > 0 && (
                <span className="ml-1 font-mono text-[10px] opacity-65">
                  {count}
                </span>
              )}
            </button>
          );
        })}
      </div>

      {filtered.length === 0 ? (
        <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-white/[0.08] py-12 text-center">
          <Bot className="mb-2 h-6 w-6 text-zinc-600" />
          <p className="text-xs font-medium text-zinc-400">
            No matching AI agents or MCP servers
          </p>
          <p className="mt-1 max-w-[260px] text-[11px] text-zinc-600">
            Launch Claude Code, OpenCode, Ollama, Cursor, or any MCP server and
            it will appear here automatically.
          </p>
        </div>
      ) : (
        <div className="flex flex-col gap-1.5">
          {filtered.map((proc) => {
            const meta = CATEGORY_META[proc.category];
            const Icon = proc.isZombie ? Skull : meta.icon;
            const isExpanded = expandedPid === proc.pid;
            const isKilling = killingPids.has(proc.pid);
            const isConfirming = confirmPid === proc.pid;

            return (
              <div
                key={proc.pid}
                className={`group rounded-xl border transition-all ${
                  proc.isZombie
                    ? "border-amber-500/30 bg-amber-500/[0.05] hover:border-amber-500/50"
                    : "border-white/[0.06] bg-white/[0.025] hover:border-white/[0.12] hover:bg-white/[0.04]"
                }`}
              >
                <div className="flex items-center gap-2.5 px-2.5 py-2">
                  {/* Expand chevron + Icon */}
                  <button
                    onClick={() =>
                      setExpandedPid(isExpanded ? null : proc.pid)
                    }
                    className="flex items-center gap-1.5 text-left"
                    title="Inspect command & working directory"
                  >
                    {isExpanded ? (
                      <ChevronDown className="h-3.5 w-3.5 text-zinc-500" />
                    ) : (
                      <ChevronRight className="h-3.5 w-3.5 text-zinc-600 group-hover:text-zinc-400" />
                    )}
                    <span
                      className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border ${
                        proc.isZombie
                          ? "border-amber-500/30 bg-amber-500/15 text-amber-400"
                          : `${meta.bg} ${meta.color}`
                      }`}
                    >
                      <Icon className="h-3.5 w-3.5" />
                    </span>
                  </button>

                  {/* Name & metadata */}
                  <button
                    onClick={() =>
                      setExpandedPid(isExpanded ? null : proc.pid)
                    }
                    className="min-w-0 flex-1 text-left"
                  >
                    <div className="flex items-center gap-1.5">
                      <span className="truncate text-[13px] font-medium text-zinc-100">
                        {proc.displayName}
                      </span>
                      <span
                        className={`shrink-0 rounded px-1.5 py-0.2 text-[9.5px] font-semibold uppercase tracking-wide ${
                          proc.isZombie
                            ? "bg-amber-500/20 text-amber-300"
                            : "bg-white/[0.06] text-zinc-400"
                        }`}
                      >
                        {proc.isZombie ? "Zombie" : meta.label}
                      </span>
                    </div>
                    <div className="mt-0.5 flex items-center gap-1.5 text-[11px] text-zinc-500">
                      <span className="truncate font-mono text-[10.5px]">
                        {proc.rawName}
                      </span>
                      {proc.parentLabel && (
                        <>
                          <span>·</span>
                          <span
                            className={
                              proc.isZombie ? "text-amber-400/90" : "truncate"
                            }
                          >
                            {proc.parentLabel}
                          </span>
                        </>
                      )}
                      {proc.childCount > 1 && (
                        <>
                          <span>·</span>
                          <span>{proc.childCount} procs</span>
                        </>
                      )}
                    </div>
                  </button>

                  {/* RAM / CPU / Kill */}
                  <div className="flex shrink-0 items-center gap-2">
                    <div className="text-right font-mono tabular-nums">
                      <div className="text-[12px] font-medium text-zinc-200">
                        {formatBytes(proc.memoryBytes)}
                      </div>
                      <div className="flex items-center justify-end gap-0.5 text-[10px] text-zinc-500">
                        <Cpu className="h-2.5 w-2.5 opacity-70" />
                        {proc.cpuPercent.toFixed(1)}%
                      </div>
                    </div>

                    <button
                      disabled={isKilling}
                      onClick={() => handleKillClick(proc)}
                      title={
                        isConfirming
                          ? "Click again to kill this IDE"
                          : `Terminate ${proc.displayName} (PID ${proc.pid})`
                      }
                      className={`flex h-7 items-center justify-center rounded-lg border px-2 text-[11px] font-medium transition-all ${
                        isConfirming
                          ? "border-red-500/60 bg-red-500/25 text-red-200"
                          : "border-white/[0.08] bg-white/[0.03] text-zinc-400 hover:border-red-500/40 hover:bg-red-500/15 hover:text-red-300"
                      } disabled:opacity-40`}
                    >
                      {isKilling ? (
                        <span className="h-3 w-3 animate-spin rounded-full border border-red-300 border-t-transparent" />
                      ) : isConfirming ? (
                        "Sure?"
                      ) : (
                        <Trash2 className="h-3.5 w-3.5" />
                      )}
                    </button>
                  </div>
                </div>

                {/* Expanded Inspector Drawer */}
                {isExpanded && (
                  <div className="border-t border-white/[0.06] bg-black/25 px-3 py-2 text-[11px] text-zinc-400">
                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 font-mono text-[10.5px] text-zinc-500">
                      <span>PID {proc.pid}</span>
                      {proc.parentPid && <span>PPID {proc.parentPid}</span>}
                      <span>Up {formatUptime(proc.uptimeSecs)}</span>
                    </div>
                    {proc.zombieReason && (
                      <p className="mt-1 text-[11px] font-medium text-amber-400">
                        Flagged: {proc.zombieReason}
                      </p>
                    )}
                    {proc.command && (
                      <p className="mt-1.5 break-all rounded-md bg-black/40 p-1.5 font-mono text-[10px] leading-relaxed text-zinc-300 select-text">
                        {proc.command}
                      </p>
                    )}
                    {proc.cwd && (
                      <p className="mt-1 truncate font-mono text-[10px] text-zinc-500">
                        cwd: {proc.cwd}
                      </p>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
