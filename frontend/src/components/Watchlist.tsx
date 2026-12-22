import { useState } from "react";
import {
  PanelLeftClose,
  Pause,
  Play,
  Plus,
  X,
} from "lucide-react";
import type { MarketSummary } from "../types";
import {
  formatPct,
  formatPrice,
  isCryptoSource,
  phaseMeta,
  sourceBadgeClasses,
  sourceShortLabel,
} from "../utils/format";

type WatchFilter = "all" | "us_stocks" | "crypto";

interface WatchlistProps {
  markets: MarketSummary[];
  activeMarketId: string;
  maxMarkets: number;
  onSelectMarket: (id: string) => void;
  onToggleMarket: (id: string) => void;
  onDeleteMarket: (id: string) => void;
  onOpenAddModal: () => void;
  onCollapse: () => void;
}

export function Watchlist({
  markets,
  activeMarketId,
  maxMarkets,
  onSelectMarket,
  onToggleMarket,
  onDeleteMarket,
  onOpenAddModal,
  onCollapse,
}: WatchlistProps) {
  const [filter, setFilter] = useState<WatchFilter>("all");
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);

  const filtered = markets.filter((m) => {
    if (filter === "us_stocks") return m.source === "us_stocks";
    if (filter === "crypto") return isCryptoSource(m.source);
    return true;
  });

  const handleRequestDelete = (m: MarketSummary, e: React.MouseEvent) => {
    e.stopPropagation();
    if (m.position || m.pending) {
      setConfirmDeleteId(m.id);
    } else {
      onDeleteMarket(m.id);
    }
  };

  return (
    <aside className="w-64 shrink-0 h-full bg-[#0f1520] border-r border-[#1e293b] flex flex-col select-none">
      {/* Header */}
      <div className="h-11 px-3 border-b border-[#1e293b] flex items-center justify-between gap-2">
        <div className="flex items-center gap-1.5 min-w-0">
          <span className="text-xs font-semibold text-[#f1f5f9] truncate">
            后台运行市场
          </span>
          <span className="font-mono tabular-nums text-[11px] text-[#64748b]">
            ({markets.length}/{maxMarkets})
          </span>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onOpenAddModal}
            disabled={markets.length >= maxMarkets}
            className="inline-flex items-center gap-1 px-2 py-1 rounded text-[11px] font-medium bg-[#38bdf8]/15 hover:bg-[#38bdf8]/25 text-[#38bdf8] border border-[#38bdf8]/30 disabled:opacity-40 disabled:cursor-not-allowed transition-colors cursor-pointer"
          >
            <Plus className="w-3 h-3" />
            <span>添加</span>
          </button>
          <button
            type="button"
            onClick={onCollapse}
            title="收起侧边栏"
            className="p-1 rounded text-[#64748b] hover:text-[#f1f5f9] hover:bg-[#161f2e] transition-colors cursor-pointer lg:hidden"
          >
            <PanelLeftClose className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Filter Pills */}
      <div className="px-2.5 py-2 border-b border-[#172031] grid grid-cols-3 gap-1">
        {(
          [
            ["all", "全部"],
            ["us_stocks", "美股"],
            ["crypto", "加密"],
          ] as [WatchFilter, string][]
        ).map(([key, label]) => {
          const active = filter === key;
          return (
            <button
              key={key}
              type="button"
              onClick={() => setFilter(key)}
              className={`py-1 rounded text-[11px] font-medium transition-colors cursor-pointer ${
                active
                  ? "bg-[#161f2e] text-[#f1f5f9] border border-[#334155]"
                  : "text-[#64748b] hover:text-[#94a3b8] border border-transparent"
              }`}
            >
              {label}
            </button>
          );
        })}
      </div>

      {/* Market List */}
      <div className="flex-1 overflow-y-auto p-2 space-y-1.5">
        {filtered.length === 0 ? (
          <div className="py-10 px-3 text-center text-xs text-[#64748b]">
            {markets.length === 0
              ? "暂无监控市场，点击右上角「+ 添加」"
              : "当前筛选分类下暂无市场"}
          </div>
        ) : (
          filtered.map((m) => {
            const isSelected = m.id === activeMarketId;
            const phase = phaseMeta(m);
            const chg = m.change_pct;
            const chgPositive = chg !== null && chg >= 0;

            const isLong = m.position?.side === "buy";
            const isConfirming = confirmDeleteId === m.id;

            return (
              <div
                key={m.id}
                onClick={() => onSelectMarket(m.id)}
                className={`group relative rounded border px-2.5 py-2 transition-colors cursor-pointer ${
                  isSelected
                    ? "bg-[#161f2e] border-[#38bdf8]/60"
                    : "bg-[#090d14]/50 hover:bg-[#161f2e]/70 border-[#172031] hover:border-[#1e293b]"
                }`}
              >
                {/* Row 1: Symbol + Source Badge + Interval */}
                <div className="flex items-center justify-between gap-1.5">
                  <div className="flex items-center gap-1.5 min-w-0">
                    <span className="font-mono font-semibold text-xs text-[#f1f5f9] truncate">
                      {m.symbol}
                    </span>
                    <span
                      className={`px-1 py-0.2 rounded text-[10px] font-medium border leading-tight ${sourceBadgeClasses(
                        m.source
                      )}`}
                    >
                      {sourceShortLabel(m.source)}
                    </span>
                  </div>
                  <span className="px-1.5 py-0.5 rounded text-[10px] font-mono bg-[#0f1520] text-[#94a3b8] border border-[#1e293b]">
                    {m.interval}
                  </span>
                </div>

                {/* Row 2: Live Price + Change % + Position/Pending Badge */}
                <div className="mt-1.5 flex items-center justify-between gap-1.5">
                  <div className="flex items-baseline gap-1.5 min-w-0">
                    <span className="font-mono tabular-nums text-xs font-medium text-[#f1f5f9]">
                      {formatPrice(m.price)}
                    </span>
                    <span
                      className={`font-mono tabular-nums text-[11px] ${
                        chg === null
                          ? "text-[#64748b]"
                          : chgPositive
                          ? "text-[#10b981]"
                          : "text-[#ef4444]"
                      }`}
                    >
                      {formatPct(chg, true, 2)}
                    </span>
                  </div>

                  {m.position ? (
                    <span
                      className={`px-1.5 py-0.5 rounded text-[10px] font-medium ${
                        isLong
                          ? "bg-[#10b981]/12 text-[#10b981]"
                          : "bg-[#ef4444]/12 text-[#ef4444]"
                      }`}
                    >
                      {isLong ? "多 持仓" : "空 持仓"}
                    </span>
                  ) : m.pending ? (
                    <span className="px-1.5 py-0.5 rounded text-[10px] font-medium bg-[#f59e0b]/12 text-[#f59e0b]">
                      挂单
                    </span>
                  ) : (
                    <span className="text-[10px] text-[#64748b]">空仓</span>
                  )}
                </div>

                {/* Row 3: Phase + Hover Controls */}
                <div className="mt-1.5 flex items-center justify-between gap-1">
                  <div className="flex items-center gap-1.5 min-w-0">
                    <span
                      className={`w-1.5 h-1.5 rounded-full shrink-0 ${phase.dotClass} ${
                        phase.pulsing ? "animate-pulse" : ""
                      }`}
                    />
                    <span className={`text-[11px] truncate ${phase.textClass}`}>
                      {m.error ? m.error : phase.label}
                    </span>
                  </div>

                  <div className="flex items-center gap-1 opacity-75 group-hover:opacity-100 transition-opacity">
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        onToggleMarket(m.id);
                      }}
                      title={m.paused ? "恢复 AI" : "暂停 AI"}
                      className="p-1 rounded bg-[#0f1520] hover:bg-[#1e293b] text-[#94a3b8] hover:text-[#f1f5f9] border border-[#1e293b] cursor-pointer"
                    >
                      {m.paused ? (
                        <Play className="w-2.5 h-2.5 text-[#10b981]" />
                      ) : (
                        <Pause className="w-2.5 h-2.5" />
                      )}
                    </button>
                    {markets.length > 1 && (
                      <button
                        type="button"
                        onClick={(e) => handleRequestDelete(m, e)}
                        title="移除市场"
                        className="p-1 rounded bg-[#0f1520] hover:bg-[#ef4444]/20 text-[#94a3b8] hover:text-[#ef4444] border border-[#1e293b] cursor-pointer"
                      >
                        <X className="w-2.5 h-2.5" />
                      </button>
                    )}
                  </div>
                </div>

                {/* Confirm Delete Inline Guard when Position/Pending Open */}
                {isConfirming && (
                  <div
                    onClick={(e) => e.stopPropagation()}
                    className="mt-2 pt-2 border-t border-[#1e293b] flex items-center justify-between gap-2 text-[11px]"
                  >
                    <span className="text-[#f59e0b]">存在持仓/挂单，确认移除？</span>
                    <div className="flex items-center gap-1">
                      <button
                        type="button"
                        onClick={() => {
                          setConfirmDeleteId(null);
                          onDeleteMarket(m.id);
                        }}
                        className="px-1.5 py-0.5 rounded bg-[#ef4444]/20 text-[#ef4444] hover:bg-[#ef4444]/30 cursor-pointer"
                      >
                        移除
                      </button>
                      <button
                        type="button"
                        onClick={() => setConfirmDeleteId(null)}
                        className="px-1.5 py-0.5 rounded bg-[#1e293b] text-[#94a3b8] hover:text-[#f1f5f9] cursor-pointer"
                      >
                        取消
                      </button>
                    </div>
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </aside>
  );
}
