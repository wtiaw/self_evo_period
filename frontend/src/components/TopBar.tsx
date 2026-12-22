import {
  Activity,
  BarChart3,
  PanelLeft,
  PanelRight,
  ShieldAlert,
} from "lucide-react";
import type { HealthResponse, PortfolioRiskResponse } from "../types";
import { formatPct } from "../utils/format";

interface TopBarProps {
  health: HealthResponse | null;
  serverOnline: boolean;
  marketsCount: number;
  maxMarkets: number;
  risk: PortfolioRiskResponse | null;
  onJumpToRisk: () => void;
  leftCollapsed: boolean;
  onToggleLeft: () => void;
  rightCollapsed: boolean;
  onToggleRight: () => void;
}

function thresholdTextClass(ratio: number): string {
  if (ratio >= 0.95) return "text-[#ef4444]";
  if (ratio >= 0.8) return "text-[#f59e0b]";
  return "text-[#f1f5f9]";
}

export function TopBar({
  health,
  serverOnline,
  marketsCount,
  maxMarkets,
  risk,
  onJumpToRisk,
  leftCollapsed,
  onToggleLeft,
  rightCollapsed,
  onToggleRight,
}: TopBarProps) {
  const usBucket = risk?.buckets.us_stocks;
  const cryptoBucket = risk?.buckets.crypto;

  const usUsedPct = usBucket?.used_of_total_pct ?? 0;
  const usTargetPct = usBucket?.target_ratio_pct ?? 80;
  const usBarPct = usTargetPct > 0 ? Math.min(100, (usUsedPct / usTargetPct) * 100) : 0;

  const cryptoUsedPct = cryptoBucket?.used_of_total_pct ?? 0;
  const cryptoTargetPct = cryptoBucket?.target_ratio_pct ?? 20;
  const cryptoBarPct =
    cryptoTargetPct > 0 ? Math.min(100, (cryptoUsedPct / cryptoTargetPct) * 100) : 0;

  const effLev = risk?.effective_leverage ?? 0;
  const maxLev = risk?.max_total_leverage ?? 1.0;
  const levRatio = maxLev > 0 ? effLev / maxLev : 0;

  const totalRiskPct = risk?.total_risk_pct ?? 0;
  const maxRiskPct = risk?.max_total_risk_pct ?? 6.0;
  const riskRatio = maxRiskPct > 0 ? totalRiskPct / maxRiskPct : 0;

  return (
    <header className="h-12 shrink-0 bg-[#0f1520] border-b border-[#1e293b] px-3 flex items-center justify-between gap-3 select-none">
      {/* Left: Brand & Drawer Toggles */}
      <div className="flex items-center gap-2.5 min-w-0">
        <button
          type="button"
          onClick={onToggleLeft}
          title={leftCollapsed ? "展开市场列表" : "收起市场列表"}
          className="p-1.5 rounded bg-[#161f2e] hover:bg-[#1e293b] text-[#94a3b8] hover:text-[#f1f5f9] border border-[#1e293b] transition-colors cursor-pointer"
        >
          <PanelLeft className="w-4 h-4" />
        </button>

        <div className="flex items-center gap-2">
          <div className="w-6 h-6 rounded bg-[#38bdf8]/15 border border-[#38bdf8]/35 flex items-center justify-center text-[#38bdf8]">
            <BarChart3 className="w-3.5 h-3.5" />
          </div>
          <span className="font-semibold tracking-tight text-sm text-[#f1f5f9] whitespace-nowrap">
            QUANT TERMINAL
          </span>
          <span className="hidden sm:inline-flex items-center px-1.5 py-0.5 rounded text-[10px] font-mono font-medium tracking-wider bg-[#161f2e] text-[#94a3b8] border border-[#1e293b]">
            {health?.backend ? `${health.backend.toUpperCase()} ENGINE` : "RUST ENGINE"}
          </span>
        </div>
      </div>

      {/* Center: Live 80/20 Portfolio Strip */}
      <button
        type="button"
        onClick={onJumpToRisk}
        title="点击查看 80/20 组合风控与杠杆指挥中心"
        className="hidden md:flex items-center gap-4 px-3 py-1 rounded bg-[#090d14]/80 hover:bg-[#161f2e] border border-[#1e293b] hover:border-[#334155] transition-colors cursor-pointer"
      >
        <div className="flex items-center gap-1.5 text-[#94a3b8]">
          <ShieldAlert className="w-3.5 h-3.5 text-[#38bdf8]" />
          <span className="text-[11px] font-medium">80/20</span>
        </div>

        {/* US Stocks Bucket */}
        <div className="flex items-center gap-2">
          <div className="flex flex-col items-start">
            <div className="flex items-center gap-1.5 text-[11px]">
              <span className="text-[#64748b]">美股仓位</span>
              <span className="font-mono tabular-nums text-[#38bdf8] font-medium">
                {formatPct(usUsedPct, false, 1)}
                <span className="text-[#64748b]"> / {usTargetPct.toFixed(0)}%</span>
              </span>
            </div>
            <div className="w-20 h-1 rounded-full bg-[#1e293b] overflow-hidden mt-0.5">
              <div
                className="h-full bg-[#38bdf8] transition-all duration-300"
                style={{ width: `${usBarPct}%` }}
              />
            </div>
          </div>
        </div>

        <div className="h-5 w-px bg-[#1e293b]" />

        {/* Crypto Bucket */}
        <div className="flex items-center gap-2">
          <div className="flex flex-col items-start">
            <div className="flex items-center gap-1.5 text-[11px]">
              <span className="text-[#64748b]">加密仓位</span>
              <span className="font-mono tabular-nums text-[#f59e0b] font-medium">
                {formatPct(cryptoUsedPct, false, 1)}
                <span className="text-[#64748b]"> / {cryptoTargetPct.toFixed(0)}%</span>
              </span>
            </div>
            <div className="w-20 h-1 rounded-full bg-[#1e293b] overflow-hidden mt-0.5">
              <div
                className="h-full bg-[#f59e0b] transition-all duration-300"
                style={{ width: `${cryptoBarPct}%` }}
              />
            </div>
          </div>
        </div>

        <div className="h-5 w-px bg-[#1e293b]" />

        {/* Total Leverage */}
        <div className="flex items-center gap-1.5 text-[11px]">
          <span className="text-[#64748b]">总杠杆</span>
          <span
            className={`font-mono tabular-nums font-semibold ${thresholdTextClass(levRatio)}`}
          >
            {effLev.toFixed(2)}x
            <span className="text-[#64748b] font-normal"> / {maxLev.toFixed(1)}x</span>
          </span>
        </div>

        <div className="h-5 w-px bg-[#1e293b]" />

        {/* Total Risk */}
        <div className="flex items-center gap-1.5 text-[11px]">
          <span className="text-[#64748b]">总风险</span>
          <span
            className={`font-mono tabular-nums font-semibold ${thresholdTextClass(riskRatio)}`}
          >
            {totalRiskPct.toFixed(2)}%
            <span className="text-[#64748b] font-normal"> / {maxRiskPct.toFixed(1)}%</span>
          </span>
        </div>
      </button>

      {/* Right: Market Count & Server Health */}
      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={onJumpToRisk}
          className="md:hidden px-2 py-1 rounded text-[11px] font-mono tabular-nums bg-[#161f2e] text-[#38bdf8] border border-[#1e293b]"
        >
          80/20 · {effLev.toFixed(2)}x
        </button>

        <div className="hidden sm:flex items-center gap-1.5 px-2.5 py-1 rounded bg-[#090d14] border border-[#1e293b] text-xs">
          <Activity className="w-3.5 h-3.5 text-[#38bdf8]" />
          <span className="text-[#94a3b8]">后台市场</span>
          <span className="font-mono tabular-nums font-semibold text-[#f1f5f9]">
            {marketsCount}/{maxMarkets}
          </span>
        </div>

        <div
          title={
            serverOnline
              ? `服务在线 · v${health?.version ?? "1.0.0"}`
              : "后端连接断开，正在重试"
          }
          className="flex items-center gap-1.5 px-2.5 py-1 rounded bg-[#090d14] border border-[#1e293b] text-xs"
        >
          <span
            className={`w-2 h-2 rounded-full ${
              serverOnline ? "bg-[#10b981]" : "bg-[#ef4444] animate-pulse"
            }`}
          />
          <span className={serverOnline ? "text-[#94a3b8]" : "text-[#ef4444]"}>
            {serverOnline ? "在线" : "离线"}
          </span>
        </div>

        <button
          type="button"
          onClick={onToggleRight}
          title={rightCollapsed ? "展开右侧工作台" : "收起右侧工作台"}
          className="p-1.5 rounded bg-[#161f2e] hover:bg-[#1e293b] text-[#94a3b8] hover:text-[#f1f5f9] border border-[#1e293b] transition-colors cursor-pointer"
        >
          <PanelRight className="w-4 h-4" />
        </button>
      </div>
    </header>
  );
}
