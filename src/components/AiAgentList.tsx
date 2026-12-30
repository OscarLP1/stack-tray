import { AlertTriangle, Bot, Layers, Plug, Sparkles } from "lucide-react";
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

const SQUIRCLE_META: Record<
  AiCategory,
  { label: string; cls: string; icon: typeof Bot }
> = {
  mcp_server: { label: "MCP", cls: "sq-green", icon: Plug },
  agent: { label: "Agent", cls: "sq-indigo", icon: Bot },
  local_llm: { label: "Local LLM", cls: "sq-blue", icon: Sparkles },
  ai_ide: { label: "AI IDE", cls: "sq-gray", icon: Layers },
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

  const handleStopClick = (e: React.MouseEvent, proc: AiProcess) => {
    e.stopPropagation();
    if (proc.category === "ai_ide" && confirmPid !== proc.pid) {
      setConfirmPid(proc.pid);
      window.setTimeout(() => {
        setConfirmPid((prev) => (prev === proc.pid ? null : prev));
      }, 3000);
      return;
    }
    setConfirmPid(null);
    onKill(proc);
  };

  return (
    <div className="flex flex-col gap-2">
      {/* Subtle Apple filter bar */}
      <div className="flex items-center justify-between px-2">
        <div className="flex items-center gap-1">
          {(
            [
              ["all", "All"],
              ["mcp_server", "MCP"],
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
                className="rounded-full px-2 py-0.5 text-[11px] font-medium transition-colors"
                style={{
                  background: active ? "var(--st-blue-soft)" : "transparent",
                  color: active ? "var(--st-blue)" : "var(--st-text-3)",
                }}
              >
                {label}
                {count > 0 && (
                  <span className="ml-1 tabular-nums opacity-75">{count}</span>
                )}
              </button>
            );
          })}
        </div>
        <span
          className="text-[10px] font-semibold uppercase tracking-wider"
          style={{ color: "var(--st-text-3)" }}
        >
          Memory
        </span>
      </div>

      {filtered.length === 0 ? (
        <div className="st-card flex flex-col items-center justify-center rounded-[18px] px-4 py-11 text-center">
          <div className="ios-squircle sq-indigo mb-3">
            <Bot className="h-4 w-4" />
          </div>
          <p
            className="text-[13px] font-semibold"
            style={{ color: "var(--st-text-1)" }}
          >
            No active AI agents or MCP servers
          </p>
          <p
            className="mt-1 max-w-[250px] text-[11.5px] leading-relaxed"
            style={{ color: "var(--st-text-3)" }}
          >
            Start Claude Code, Codex, OpenCode, Ollama, or any MCP server and
            it appears here automatically.
          </p>
        </div>
      ) : (
        <div className="st-card overflow-hidden rounded-[18px]">
          {filtered.map((proc) => {
            const meta = SQUIRCLE_META[proc.category];
            const Icon = proc.isZombie ? AlertTriangle : meta.icon;
            const isExpanded = expandedPid === proc.pid;
            const isKilling = killingPids.has(proc.pid);
            const isConfirming = confirmPid === proc.pid;

            const subtitleParts = [proc.rawName];
            if (proc.isZombie) {
              subtitleParts.push("Parent exited");
            } else if (proc.parentLabel) {
              subtitleParts.push(`via ${proc.parentLabel}`);
            } else if (proc.childCount > 1) {
              subtitleParts.push(`${proc.childCount} processes`);
            } else {
              subtitleParts.push(meta.label);
            }

            return (
              <div
                key={proc.pid}
                className="ios-row group cursor-pointer"
                style={{
                  background: proc.isZombie ? "var(--st-row-zombie)" : undefined,
                }}
                onClick={() => setExpandedPid(isExpanded ? null : proc.pid)}
              >
                <div className="flex items-center gap-3 px-3.5 py-2.5">
                  <div
                    className={`ios-squircle ${proc.isZombie ? "sq-orange" : meta.cls}`}
                  >
                    <Icon className="h-[15px] w-[15px]" strokeWidth={2.2} />
                  </div>

                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <span
                        className="truncate text-[13.5px] font-medium tracking-tight"
                        style={{ color: "var(--st-text-1)" }}
                      >
                        {proc.displayName}
                      </span>
                      {proc.isZombie && (
                        <span
                          className="shrink-0 rounded-full px-1.5 py-0.5 text-[9.5px] font-semibold leading-none"
                          style={{
                            background: "var(--st-orange-soft)",
                            color: "var(--st-orange)",
                          }}
                        >
                          Orphan
                        </span>
                      )}
                    </div>
                    <div
                      className="mt-0.5 truncate text-[11.5px]"
                      style={{ color: "var(--st-text-3)" }}
                    >
                      {subtitleParts.join(" · ")}
                    </div>
                  </div>

                  {/* Trailing metrics + Stop capsule */}
                  <div className="flex shrink-0 items-center gap-2">
                    <div
                      className={`text-right tabular-nums transition-opacity ${
                        proc.isZombie || isConfirming
                          ? ""
                          : "group-hover:hidden"
                      }`}
                    >
                      <div
                        className="text-[12.5px] font-medium"
                        style={{ color: "var(--st-text-1)" }}
                      >
                        {formatBytes(proc.memoryBytes)}
                      </div>
                      <div
                        className="text-[10.5px]"
                        style={{ color: "var(--st-text-3)" }}
                      >
                        {proc.cpuPercent.toFixed(1)}%
                      </div>
                    </div>

                    <button
                      disabled={isKilling}
                      onClick={(e) => handleStopClick(e, proc)}
                      title={`Stop ${proc.displayName} (PID ${proc.pid})`}
                      className={`rounded-full px-3 py-1 text-[11.5px] font-semibold transition-all active:scale-95 disabled:opacity-45 ${
                        proc.isZombie || isConfirming
                          ? "inline-flex items-center"
                          : "hidden items-center group-hover:inline-flex"
                      }`}
                      style={{
                        background: isConfirming
                          ? "var(--st-red)"
                          : "var(--st-red-soft)",
                        color: isConfirming ? "#ffffff" : "var(--st-red)",
                      }}
                    >
                      {isKilling
                        ? "…"
                        : isConfirming
                          ? "Confirm"
                          : "Stop"}
                    </button>
                  </div>
                </div>

                {/* Expanded Inspector */}
                {isExpanded && (
                  <div
                    className="px-3.5 pb-3 pt-2 text-[11px]"
                    style={{
                      background: "var(--st-drawer-bg)",
                      borderTop: "0.5px solid var(--st-divider)",
                      color: "var(--st-text-2)",
                    }}
                    onClick={(e) => e.stopPropagation()}
                  >
                    <div
                      className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[10.5px] tabular-nums"
                      style={{ color: "var(--st-text-3)" }}
                    >
                      <span>PID {proc.pid}</span>
                      {proc.parentPid && <span>PPID {proc.parentPid}</span>}
                      <span>Uptime {formatUptime(proc.uptimeSecs)}</span>
                    </div>
                    {proc.zombieReason && (
                      <p
                        className="mt-1 font-medium"
                        style={{ color: "var(--st-orange)" }}
                      >
                        {proc.zombieReason}
                      </p>
                    )}
                    {proc.command && (
                      <p
                        className="mt-1.5 break-all rounded-lg px-2 py-1.5 font-mono text-[10px] leading-relaxed select-text"
                        style={{
                          background: "var(--st-code-bg)",
                          color: "var(--st-text-1)",
                        }}
                      >
                        {proc.command}
                      </p>
                    )}
                    {proc.cwd && (
                      <p
                        className="mt-1 truncate font-mono text-[10px]"
                        style={{ color: "var(--st-text-3)" }}
                      >
                        {proc.cwd}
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
