import { ChevronLeft, ChevronRight, Layers } from "lucide-react";
import type { CardsResponse, CycleName } from "../types";
import {
  formatR,
  formatTimestamp,
  sourceBadgeClasses,
  sourceShortLabel,
} from "../utils/format";

const DEFAULT_CYCLES: CycleName[] = [
  "极速上涨",
  "极速下跌",
  "上涨通道",
  "下跌通道",
  "震荡区间",
];

interface CardsPanelProps {
  cycle: CycleName;
  page: number;
  data: CardsResponse | null;
  loading: boolean;
  onSelectCycle: (cycle: CycleName) => void;
  onChangePage: (page: number) => void;
}

export function CardsPanel({
  cycle,
  page,
  data,
  loading,
  onSelectCycle,
  onChangePage,
}: CardsPanelProps) {
  const cycleMap = new Map(
    (data?.cycles ?? []).map((c) => [c.cycle, c])
  );

  return (
    <div className="p-3 space-y-3 text-xs">
      {/* 5-Cycle Summary Strip */}
      <div className="space-y-1.5">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5 font-semibold text-[#f1f5f9]">
            <Layers className="w-3.5 h-3.5 text-[#a78bfa]" />
            <span>市场周期经验卡库</span>
          </span>
          {loading && (
            <span className="text-[10px] text-[#64748b]">加载中...</span>
          )}
        </div>

        <div className="grid grid-cols-5 gap-1">
          {DEFAULT_CYCLES.map((cName) => {
            const stat = cycleMap.get(cName);
            const active = cycle === cName;
            return (
              <button
                key={cName}
                type="button"
                onClick={() => onSelectCycle(cName)}
                className={`p-1.5 rounded border text-left transition-colors cursor-pointer ${
                  active
                    ? "bg-[#161f2e] border-[#38bdf8]/60"
                    : "bg-[#090d14] border-[#1e293b] hover:border-[#334155]"
                }`}
              >
                <div
                  className={`text-[10px] font-medium truncate ${
                    active ? "text-[#38bdf8]" : "text-[#94a3b8]"
                  }`}
                >
                  {cName}
                </div>
                <div className="mt-1 font-mono tabular-nums text-[11px] font-semibold text-[#f1f5f9]">
                  {stat?.total ?? 0}
                </div>
                <div className="font-mono tabular-nums text-[9px] text-[#64748b]">
                  <span className="text-[#10b981]">{stat?.wins ?? 0}W</span> /{" "}
                  <span className="text-[#ef4444]">{stat?.losses ?? 0}L</span>
                </div>
              </button>
            );
          })}
        </div>
      </div>

      {/* Cards List */}
      {!data || data.cards.length === 0 ? (
        <div className="py-10 text-center text-[11px] text-[#64748b] rounded bg-[#090d14] border border-[#1e293b]">
          「{cycle}」周期暂无经验卡
        </div>
      ) : (
        <div className="space-y-2">
          {data.cards.map((card, idx) => {
            const isWin = card.r !== null && card.r > 0;
            const isLoss = card.r !== null && card.r < 0;
            return (
              <div
                key={card.id || `${card.decision_time}-${idx}`}
                className="p-2.5 rounded bg-[#090d14] border border-[#1e293b] space-y-1.5"
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 min-w-0">
                    <span className="px-1.5 py-0.5 rounded text-[10px] bg-[#a78bfa]/15 text-[#a78bfa] border border-[#a78bfa]/30 shrink-0">
                      {card.cycle || cycle}
                    </span>
                    <span className="font-mono font-semibold text-[#f1f5f9] truncate">
                      {card.symbol || "--"}
                    </span>
                    {card.source && (
                      <span
                        className={`px-1 rounded text-[9px] border shrink-0 ${sourceBadgeClasses(
                          card.source
                        )}`}
                      >
                        {sourceShortLabel(card.source)}
                      </span>
                    )}
                    <span className="font-mono text-[10px] text-[#64748b]">
                      {card.interval}
                    </span>
                  </div>

                  <div className="flex items-center gap-1.5 font-mono tabular-nums shrink-0">
                    <span
                      className={`text-xs font-semibold ${
                        isWin
                          ? "text-[#10b981]"
                          : isLoss
                          ? "text-[#ef4444]"
                          : "text-[#94a3b8]"
                      }`}
                    >
                      {formatR(card.r)}
                    </span>
                    {card.credit_R !== null && (
                      <span className="text-[10px] text-[#64748b]">
                        (信 {formatR(card.credit_R)})
                      </span>
                    )}
                  </div>
                </div>

                <div className="flex items-center justify-between text-[11px]">
                  <div className="flex items-center gap-1.5">
                    <span
                      className={`px-1.5 py-0.5 rounded font-mono text-[10px] ${
                        card.side === "buy"
                          ? "bg-[#10b981]/12 text-[#10b981]"
                          : card.side === "sell"
                          ? "bg-[#ef4444]/12 text-[#ef4444]"
                          : "bg-[#161f2e] text-[#94a3b8]"
                      }`}
                    >
                      {card.action || "--"}
                      {card.side ? ` · ${card.side.toUpperCase()}` : ""}
                    </span>
                    {card.outcome && (
                      <span className="text-[#94a3b8]">{card.outcome}</span>
                    )}
                  </div>

                  <span className="font-mono tabular-nums text-[10px] text-[#64748b]">
                    {formatTimestamp(card.decision_time, true)}
                  </span>
                </div>

                {card.zone_text && (
                  <div className="text-[11px] text-[#94a3b8] bg-[#0f1520] px-2 py-1 rounded border border-[#172031]">
                    区间: {card.zone_text}
                  </div>
                )}

                {card.reason && (
                  <p className="text-[11px] text-[#f1f5f9]/90 leading-relaxed">
                    {card.reason}
                  </p>
                )}

                {card.after && (
                  <p className="text-[10px] text-[#64748b] leading-relaxed border-t border-[#172031] pt-1">
                    复盘: {card.after}
                  </p>
                )}
              </div>
            );
          })}
        </div>
      )}

      {/* Pagination */}
      {data && data.pages > 1 && (
        <div className="pt-1 flex items-center justify-between text-[11px]">
          <button
            type="button"
            disabled={page <= 1}
            onClick={() => onChangePage(page - 1)}
            className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-[#090d14] hover:bg-[#161f2e] text-[#94a3b8] hover:text-[#f1f5f9] border border-[#1e293b] disabled:opacity-40 cursor-pointer"
          >
            <ChevronLeft className="w-3.5 h-3.5" />
            <span>上一页</span>
          </button>

          <span className="font-mono tabular-nums text-[#94a3b8]">
            第 {data.page} / {data.pages} 页
          </span>

          <button
            type="button"
            disabled={page >= data.pages}
            onClick={() => onChangePage(page + 1)}
            className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-[#090d14] hover:bg-[#161f2e] text-[#94a3b8] hover:text-[#f1f5f9] border border-[#1e293b] disabled:opacity-40 cursor-pointer"
          >
            <span>下一页</span>
            <ChevronRight className="w-3.5 h-3.5" />
          </button>
        </div>
      )}
    </div>
  );
}
