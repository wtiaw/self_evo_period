import { RefreshCw, TrendingUp } from "lucide-react";
import type { PnlAccount, PnlResponse } from "../types";
import {
  formatMoney,
  formatPct,
  formatPrice,
  formatR,
  formatTimestamp,
} from "../utils/format";

interface PnlPanelProps {
  account: PnlAccount;
  onChangeAccount: (account: PnlAccount) => void;
  pnl: PnlResponse | null;
  loading: boolean;
  onRefresh: () => void;
}

function modeLabel(mode: string): { text: string; cls: string } {
  const m = (mode || "").toLowerCase();
  if (m === "live") {
    return {
      text: "实盘 LIVE",
      cls: "bg-[#ef4444]/15 text-[#ef4444] border-[#ef4444]/30",
    };
  }
  if (m === "testnet" || m === "demo") {
    return {
      text: "TESTNET",
      cls: "bg-[#f59e0b]/15 text-[#f59e0b] border-[#f59e0b]/30",
    };
  }
  return {
    text: "模拟盘 PAPER",
    cls: "bg-[#38bdf8]/15 text-[#38bdf8] border-[#38bdf8]/30",
  };
}

export function PnlPanel({
  account,
  onChangeAccount,
  pnl,
  loading,
  onRefresh,
}: PnlPanelProps) {
  const currencySymbol = pnl?.currency_symbol || "$";
  const currencyCode = pnl?.currency || (account === "us_stocks" ? "USD" : "USDT");
  const mode = modeLabel(pnl?.mode ?? "paper");

  return (
    <div className="p-3 space-y-3 text-xs">
      {/* Unified Account Segmented Switcher */}
      <div className="grid grid-cols-2 gap-1 p-1 rounded bg-[#090d14] border border-[#1e293b]">
        <button
          type="button"
          onClick={() => onChangeAccount("us_stocks")}
          className={`py-1.5 px-2 rounded text-[11px] font-medium transition-colors cursor-pointer ${
            account === "us_stocks"
              ? "bg-[#38bdf8]/15 text-[#38bdf8] border border-[#38bdf8]/40"
              : "text-[#94a3b8] hover:text-[#f1f5f9] border border-transparent"
          }`}
        >
          美股模拟盘 (USD)
        </button>
        <button
          type="button"
          onClick={() => onChangeAccount("binance")}
          className={`py-1.5 px-2 rounded text-[11px] font-medium transition-colors cursor-pointer ${
            account === "binance"
              ? "bg-[#f59e0b]/15 text-[#f59e0b] border border-[#f59e0b]/40"
              : "text-[#94a3b8] hover:text-[#f1f5f9] border border-transparent"
          }`}
        >
          币安合约模拟盘 (USDT)
        </button>
      </div>

      {/* Headline PnL Card (100% Unified Layout) */}
      <div className="p-3 rounded bg-[#090d14] border border-[#1e293b] space-y-2">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-1.5 min-w-0">
            <TrendingUp className="w-3.5 h-3.5 text-[#38bdf8] shrink-0" />
            <span className="font-semibold text-[#f1f5f9] truncate">
              {pnl?.title ||
                (account === "us_stocks"
                  ? "US STOCKS · 模拟盘累计收益"
                  : "BINANCE · 合约模拟盘累计收益")}
            </span>
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            <span
              className={`px-1.5 py-0.5 rounded text-[10px] font-mono border ${mode.cls}`}
            >
              {mode.text}
            </span>
            <button
              type="button"
              onClick={onRefresh}
              disabled={loading}
              title="强制刷新收益"
              className="p-1 rounded bg-[#161f2e] hover:bg-[#1e293b] text-[#94a3b8] hover:text-[#f1f5f9] border border-[#1e293b] cursor-pointer disabled:opacity-50"
            >
              <RefreshCw
                className={`w-3 h-3 ${loading ? "animate-spin" : ""}`}
              />
            </button>
          </div>
        </div>

        <div className="flex items-baseline justify-between gap-2">
          <div className="flex items-baseline gap-1.5">
            <span
              className={`font-mono tabular-nums text-xl font-bold ${
                !pnl
                  ? "text-[#94a3b8]"
                  : pnl.total_pnl >= 0
                  ? "text-[#10b981]"
                  : "text-[#ef4444]"
              }`}
            >
              {pnl
                ? formatMoney(pnl.total_pnl, currencySymbol, true)
                : "--"}
            </span>
            <span className="font-mono text-[11px] text-[#64748b]">
              {currencyCode}
            </span>
          </div>

          <span
            className={`px-2 py-0.5 rounded font-mono tabular-nums text-xs font-semibold ${
              pnl?.return_pct == null
                ? "bg-[#161f2e] text-[#64748b]"
                : pnl.return_pct >= 0
                ? "bg-[#10b981]/12 text-[#10b981]"
                : "bg-[#ef4444]/12 text-[#ef4444]"
            }`}
          >
            {formatPct(pnl?.return_pct, true, 2)}
          </span>
        </div>

        <div className="flex items-center justify-between text-[10px] font-mono tabular-nums text-[#64748b] pt-1 border-t border-[#172031]">
          <span>
            成交 {pnl?.trade_count ?? 0} 笔 · 胜{" "}
            <span className="text-[#10b981]">{pnl?.wins ?? 0}</span> / 负{" "}
            <span className="text-[#ef4444]">{pnl?.losses ?? 0}</span> / 平{" "}
            {pnl?.flats ?? 0}
          </span>
          <span>
            {pnl?.updated_at ? `更新 ${formatTimestamp(pnl.updated_at)}` : "--"}
          </span>
        </div>
      </div>

      {pnl?.error && (
        <div className="px-2.5 py-2 rounded bg-[#ef4444]/10 border border-[#ef4444]/30 text-[11px] text-[#ef4444]">
          {pnl.error}
        </div>
      )}

      {/* 4 Unified KPI Tiles */}
      <div className="grid grid-cols-2 gap-2">
        <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b]">
          <div className="text-[11px] text-[#64748b]">账户权益</div>
          <div className="mt-1 font-mono tabular-nums text-sm font-semibold text-[#f1f5f9]">
            {pnl ? formatMoney(pnl.equity, currencySymbol) : "--"}
          </div>
        </div>
        <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b]">
          <div className="text-[11px] text-[#64748b]">初始资金 / 可用余额</div>
          <div className="mt-1 font-mono tabular-nums text-xs font-semibold text-[#f1f5f9]">
            {pnl ? formatMoney(pnl.initial_capital, currencySymbol) : "--"}
          </div>
          <div className="mt-0.5 font-mono tabular-nums text-[10px] text-[#64748b]">
            可用 {pnl ? formatMoney(pnl.available, currencySymbol) : "--"}
          </div>
        </div>
        <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b]">
          <div className="text-[11px] text-[#64748b]">已实现盈亏</div>
          <div
            className={`mt-1 font-mono tabular-nums text-sm font-semibold ${
              !pnl
                ? "text-[#94a3b8]"
                : pnl.realized_pnl >= 0
                ? "text-[#10b981]"
                : "text-[#ef4444]"
            }`}
          >
            {pnl
              ? formatMoney(pnl.realized_pnl, currencySymbol, true)
              : "--"}
          </div>
        </div>
        <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b]">
          <div className="text-[11px] text-[#64748b]">当前浮动盈亏</div>
          <div
            className={`mt-1 font-mono tabular-nums text-sm font-semibold ${
              !pnl
                ? "text-[#94a3b8]"
                : pnl.unrealized_pnl >= 0
                ? "text-[#10b981]"
                : "text-[#ef4444]"
            }`}
          >
            {pnl
              ? formatMoney(pnl.unrealized_pnl, currencySymbol, true)
              : "--"}
          </div>
        </div>
      </div>

      {/* Active Position Card */}
      {pnl?.position && (
        <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b] space-y-1.5">
          <div className="flex items-center justify-between">
            <span className="font-semibold text-[11px] text-[#f1f5f9]">
              账户当前持仓
            </span>
            <span
              className={`px-1.5 py-0.5 rounded text-[10px] font-medium ${
                pnl.position.side === "buy"
                  ? "bg-[#10b981]/12 text-[#10b981]"
                  : "bg-[#ef4444]/12 text-[#ef4444]"
              }`}
            >
              {pnl.position.symbol} · {pnl.position.interval} ·{" "}
              {pnl.position.side === "buy" ? "多" : "空"}
            </span>
          </div>

          <div className="grid grid-cols-3 gap-1.5 font-mono tabular-nums text-[11px]">
            <div>
              <div className="text-[10px] text-[#64748b]">入场均价</div>
              <div className="text-[#f1f5f9]">
                {formatPrice(pnl.position.entry)}
              </div>
            </div>
            <div>
              <div className="text-[10px] text-[#64748b]">最新标记</div>
              <div className="text-[#f1f5f9]">
                {formatPrice(pnl.position.price)}
              </div>
            </div>
            <div>
              <div className="text-[10px] text-[#64748b]">未实现盈亏</div>
              <div
                className={
                  pnl.position.unrealized_pnl >= 0
                    ? "text-[#10b981]"
                    : "text-[#ef4444]"
                }
              >
                {formatMoney(pnl.position.unrealized_pnl, currencySymbol, true)}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Unified Recent Trades / Income Table */}
      <div className="rounded bg-[#090d14] border border-[#1e293b] overflow-hidden">
        <div className="px-2.5 py-2 border-b border-[#172031] flex items-center justify-between">
          <span className="text-[11px] font-semibold text-[#f1f5f9]">
            近期结算与流水 ({pnl?.recent_trades.length ?? 0})
          </span>
          <span className="text-[10px] font-mono text-[#64748b]">
            {currencyCode}
          </span>
        </div>

        {!pnl || pnl.recent_trades.length === 0 ? (
          <div className="py-5 text-center text-[11px] text-[#64748b]">
            暂无近期成交或资金流水记录
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse text-[11px]">
              <thead className="border-b border-[#172031] text-[#64748b]">
                <tr>
                  <th className="py-1.5 px-2 font-medium">时间</th>
                  <th className="py-1.5 px-1.5 font-medium">标的</th>
                  <th className="py-1.5 px-1.5 font-medium">类型</th>
                  <th className="py-1.5 px-1.5 font-medium text-right">R</th>
                  <th className="py-1.5 px-2 font-medium text-right">盈亏</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[#172031]">
                {pnl.recent_trades.map((row, idx) => (
                  <tr key={`${row.time}-${idx}`} className="hover:bg-[#161f2e]/50">
                    <td className="py-1.5 px-2 font-mono tabular-nums text-[#64748b] whitespace-nowrap">
                      {formatTimestamp(row.time, true)}
                    </td>
                    <td className="py-1.5 px-1.5 font-mono text-[#f1f5f9] whitespace-nowrap">
                      {row.symbol || "--"}
                      {row.interval ? (
                        <span className="text-[10px] text-[#64748b] ml-1">
                          {row.interval}
                        </span>
                      ) : null}
                    </td>
                    <td className="py-1.5 px-1.5 text-[#94a3b8] whitespace-nowrap">
                      {row.label}
                    </td>
                    <td className="py-1.5 px-1.5 text-right font-mono tabular-nums text-[#94a3b8] whitespace-nowrap">
                      {row.result_R !== null ? formatR(row.result_R) : "--"}
                    </td>
                    <td
                      className={`py-1.5 px-2 text-right font-mono tabular-nums font-medium whitespace-nowrap ${
                        row.pnl >= 0 ? "text-[#10b981]" : "text-[#ef4444]"
                      }`}
                    >
                      {formatMoney(row.pnl, currencySymbol, true)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* Explanatory Note */}
      {pnl?.note && (
        <div className="px-2.5 py-2 rounded bg-[#0f1520] border border-[#172031] text-[11px] text-[#64748b] leading-relaxed">
          {pnl.note}
        </div>
      )}
    </div>
  );
}
