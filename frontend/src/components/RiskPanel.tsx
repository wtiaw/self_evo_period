import { useEffect, useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  Save,
  Shield,
  SlidersHorizontal,
} from "lucide-react";
import type { PortfolioRiskConfig, PortfolioRiskResponse } from "../types";
import {
  formatMoney,
  formatPct,
  formatPrice,
  sourceBadgeClasses,
  sourceShortLabel,
} from "../utils/format";

interface RiskPanelProps {
  risk: PortfolioRiskResponse | null;
  loading: boolean;
  onSaveConfig: (
    payload: Partial<PortfolioRiskConfig>
  ) => Promise<PortfolioRiskResponse>;
  onSelectMarket: (marketId: string) => void;
}

export function RiskPanel({
  risk,
  loading,
  onSaveConfig,
  onSelectMarket,
}: RiskPanelProps) {
  const [configOpen, setConfigOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveMsg, setSaveMsg] = useState<{
    type: "ok" | "err";
    text: string;
  } | null>(null);

  const [enabled, setEnabled] = useState(true);
  const [totalCapital, setTotalCapital] = useState("10000");
  const [usRatioPct, setUsRatioPct] = useState("80");
  const [cryptoRatioPct, setCryptoRatioPct] = useState("20");
  const [maxLeverage, setMaxLeverage] = useState("1.0");
  const [maxSingleRisk, setMaxSingleRisk] = useState("0.8");
  const [maxTotalRisk, setMaxTotalRisk] = useState("5.0");
  const [maxSinglePosPct, setMaxSinglePosPct] = useState("15");

  useEffect(() => {
    if (!risk?.config) return;
    setEnabled(risk.config.enabled);
    setTotalCapital(String(risk.config.total_capital_usd));
    setUsRatioPct(String(Math.round(risk.config.us_stock_ratio * 100)));
    setCryptoRatioPct(String(Math.round(risk.config.crypto_ratio * 100)));
    setMaxLeverage(String(risk.config.max_total_leverage));
    setMaxSingleRisk(String(risk.config.max_single_risk_pct));
    setMaxTotalRisk(String(risk.config.max_total_risk_pct));
    setMaxSinglePosPct(String(risk.config.max_single_position_pct ?? 15));
  }, [risk?.config]);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    const cap = Number(totalCapital);
    const us = Number(usRatioPct);
    const cr = Number(cryptoRatioPct);
    const lev = Number(maxLeverage);
    const sRisk = Number(maxSingleRisk);
    const tRisk = Number(maxTotalRisk);
    const sPos = Number(maxSinglePosPct);

    if (
      !Number.isFinite(cap) ||
      cap <= 0 ||
      !Number.isFinite(us) ||
      !Number.isFinite(cr) ||
      us < 0 ||
      cr < 0 ||
      Math.abs(us + cr - 100) > 0.5
    ) {
      setSaveMsg({
        type: "err",
        text: "请检查资金和比例参数（美股% + 加密% 须等于 100%）",
      });
      return;
    }

    setSaving(true);
    setSaveMsg(null);
    try {
      const updated = await onSaveConfig({
        enabled,
        total_capital_usd: cap,
        us_stock_ratio: us / 100,
        crypto_ratio: cr / 100,
        max_total_leverage: lev,
        max_single_risk_pct: sRisk,
        max_total_risk_pct: tRisk,
        max_single_position_pct: Number.isFinite(sPos) && sPos > 0 ? sPos : 15,
      });
      if (updated.ok) {
        setSaveMsg({ type: "ok", text: "风控参数已保存并实时生效" });
      } else {
        setSaveMsg({
          type: "err",
          text: updated.error || "保存风控参数失败",
        });
      }
    } catch (err) {
      setSaveMsg({
        type: "err",
        text: err instanceof Error ? err.message : "保存请求失败",
      });
    } finally {
      setSaving(false);
    }
  };

  if (!risk && loading) {
    return (
      <div className="p-4 text-xs text-[#64748b]">正在加载 80/20 组合风控数据...</div>
    );
  }

  if (!risk) {
    return (
      <div className="p-4 text-xs text-[#64748b]">暂无组合风控数据</div>
    );
  }

  const usBucket = risk.buckets.us_stocks;
  const cryptoBucket = risk.buckets.crypto;
  const totalDenominator = Math.max(
    risk.max_total_notional_usd || risk.total_capital_usd || 1,
    risk.total_notional_usd + risk.cash_reserve_usd,
    1
  );
  const usSegmentPct = Math.min(
    100,
    (usBucket.used_usd / totalDenominator) * 100
  );
  const cryptoSegmentPct = Math.min(
    100 - usSegmentPct,
    (cryptoBucket.used_usd / totalDenominator) * 100
  );
  const cashSegmentPct = Math.max(0, 100 - usSegmentPct - cryptoSegmentPct);

  const levRatio =
    risk.max_total_leverage > 0
      ? risk.effective_leverage / risk.max_total_leverage
      : 0;
  const riskRatio =
    risk.max_total_risk_pct > 0
      ? risk.total_risk_pct / risk.max_total_risk_pct
      : 0;

  return (
    <div className="p-3 space-y-3 text-xs">
      {/* Header Status */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-1.5">
          <Shield className="w-3.5 h-3.5 text-[#38bdf8]" />
          <span className="font-semibold text-[#f1f5f9]">
            80/20 组合风控与杠杆总览
          </span>
        </div>
        <span
          className={`px-2 py-0.5 rounded text-[10px] font-medium border ${
            risk.config.enabled
              ? "bg-[#10b981]/12 text-[#10b981] border-[#10b981]/30"
              : "bg-[#64748b]/15 text-[#94a3b8] border-[#334155]"
          }`}
        >
          {risk.config.enabled ? "风控已启用" : "风控旁路"}
        </span>
      </div>

      {/* 3-Segment Horizontal Allocation Bar */}
      <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b] space-y-2">
        <div className="flex items-center justify-between text-[11px]">
          <span className="text-[#94a3b8]">资产配置结构</span>
          <span className="font-mono tabular-nums text-[#64748b]">
            目标 {usBucket.target_ratio_pct.toFixed(0)}% 美股 /{" "}
            {cryptoBucket.target_ratio_pct.toFixed(0)}% 加密
          </span>
        </div>

        <div className="relative h-3 rounded bg-[#161f2e] overflow-hidden flex">
          <div
            className="h-full bg-[#38bdf8] transition-all duration-300"
            style={{ width: `${usSegmentPct}%` }}
            title={`美股已用: ${formatMoney(usBucket.used_usd)}`}
          />
          <div
            className="h-full bg-[#f59e0b] transition-all duration-300"
            style={{ width: `${cryptoSegmentPct}%` }}
            title={`加密已用: ${formatMoney(cryptoBucket.used_usd)}`}
          />
          <div
            className="h-full bg-[#334155]/60 transition-all duration-300"
            style={{ width: `${cashSegmentPct}%` }}
            title={`现金保留: ${formatMoney(risk.cash_reserve_usd)}`}
          />
          {/* Target 80/20 vertical marker */}
          <div
            className="absolute top-0 bottom-0 w-0.5 bg-[#f1f5f9]/70"
            style={{ left: `${usBucket.target_ratio_pct}%` }}
            title={`目标分割线 ${usBucket.target_ratio_pct}%`}
          />
        </div>

        <div className="flex items-center justify-between text-[10px] font-mono tabular-nums text-[#94a3b8]">
          <span className="flex items-center gap-1">
            <span className="w-2 h-2 rounded-xs bg-[#38bdf8]" />
            美股 {usSegmentPct.toFixed(1)}%
          </span>
          <span className="flex items-center gap-1">
            <span className="w-2 h-2 rounded-xs bg-[#f59e0b]" />
            加密 {cryptoSegmentPct.toFixed(1)}%
          </span>
          <span className="flex items-center gap-1">
            <span className="w-2 h-2 rounded-xs bg-[#334155]" />
            现金 {cashSegmentPct.toFixed(1)}%
          </span>
        </div>
      </div>

      {/* 4 KPI Cards */}
      <div className="grid grid-cols-2 gap-2">
        <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b]">
          <div className="text-[11px] text-[#64748b]">总组合资金</div>
          <div className="mt-1 font-mono tabular-nums text-sm font-semibold text-[#f1f5f9]">
            {formatMoney(risk.total_capital_usd)}
          </div>
          <div className="mt-0.5 text-[10px] font-mono tabular-nums text-[#64748b]">
            在途名义 {formatMoney(risk.total_notional_usd)}
          </div>
        </div>

        <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b]">
          <div className="text-[11px] text-[#64748b]">总有效杠杆</div>
          <div
            className={`mt-1 font-mono tabular-nums text-sm font-semibold ${
              levRatio >= 0.95
                ? "text-[#ef4444]"
                : levRatio >= 0.8
                ? "text-[#f59e0b]"
                : "text-[#f1f5f9]"
            }`}
          >
            {risk.effective_leverage.toFixed(2)}x{" "}
            <span className="text-[11px] font-normal text-[#64748b]">
              / {risk.max_total_leverage.toFixed(1)}x
            </span>
          </div>
          <div className="mt-0.5 text-[10px] font-mono tabular-nums text-[#64748b]">
            敞口 {formatPct(risk.total_exposure_pct, false, 1)}
          </div>
        </div>

        <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b]">
          <div className="text-[11px] text-[#64748b]">当前总止损风险</div>
          <div
            className={`mt-1 font-mono tabular-nums text-sm font-semibold ${
              riskRatio >= 0.95
                ? "text-[#ef4444]"
                : riskRatio >= 0.8
                ? "text-[#f59e0b]"
                : "text-[#10b981]"
            }`}
          >
            {risk.total_risk_pct.toFixed(2)}%{" "}
            <span className="text-[11px] font-normal text-[#64748b]">
              / {risk.max_total_risk_pct.toFixed(1)}%
            </span>
          </div>
          <div className="mt-0.5 text-[10px] font-mono tabular-nums text-[#64748b]">
            可用风险额度 {formatMoney(risk.remaining_risk_usd)}
          </div>
        </div>

        <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b]">
          <div className="text-[11px] text-[#64748b]">剩余可用现金</div>
          <div className="mt-1 font-mono tabular-nums text-sm font-semibold text-[#f1f5f9]">
            {formatMoney(risk.cash_reserve_usd)}
          </div>
          <div className="mt-0.5 text-[10px] font-mono tabular-nums text-[#64748b]">
            现金占比 {formatPct(risk.cash_reserve_pct, false, 1)}
          </div>
        </div>
      </div>

      {/* Two Buckets Side-by-Side */}
      <div className="grid grid-cols-2 gap-2">
        {(
          [
            {
              key: "us",
              data: usBucket,
              accent: "#38bdf8",
              border: "border-[#38bdf8]/30",
            },
            {
              key: "crypto",
              data: cryptoBucket,
              accent: "#f59e0b",
              border: "border-[#f59e0b]/30",
            },
          ] as const
        ).map(({ key, data, accent, border }) => (
          <div
            key={key}
            className={`p-2.5 rounded bg-[#090d14] border ${border} space-y-1.5`}
          >
            <div className="flex items-center justify-between">
              <span className="font-semibold text-[11px]" style={{ color: accent }}>
                {data.label}
              </span>
              <span className="font-mono tabular-nums text-[10px] text-[#94a3b8]">
                {data.utilization_pct.toFixed(1)}%
              </span>
            </div>

            <div className="h-1.5 rounded-full bg-[#161f2e] overflow-hidden">
              <div
                className="h-full transition-all duration-300"
                style={{
                  width: `${Math.min(100, data.utilization_pct)}%`,
                  backgroundColor: accent,
                }}
              />
            </div>

            <div className="space-y-0.5 text-[10px] font-mono tabular-nums">
              <div className="flex justify-between">
                <span className="text-[#64748b]">已用 / 上限</span>
                <span className="text-[#f1f5f9]">
                  {formatMoney(data.used_usd)} / {formatMoney(data.limit_usd)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-[#64748b]">剩余额度</span>
                <span className="text-[#94a3b8]">
                  {formatMoney(data.remaining_usd)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-[#64748b]">桶内风险</span>
                <span className="text-[#94a3b8]">
                  {formatMoney(data.risk_usd)} ({data.risk_pct.toFixed(2)}%)
                </span>
              </div>
            </div>
          </div>
        ))}
      </div>

      {/* Unified Cross-Market Open Positions & Pending Orders Table */}
      <div className="rounded bg-[#090d14] border border-[#1e293b] overflow-hidden">
        <div className="px-2.5 py-2 border-b border-[#172031] flex items-center justify-between">
          <span className="text-[11px] font-semibold text-[#f1f5f9]">
            全市场在途仓位 ({risk.positions.length})
          </span>
          <span className="text-[10px] text-[#64748b]">点击行可切换市场</span>
        </div>

        {risk.positions.length === 0 ? (
          <div className="py-5 text-center text-[11px] text-[#64748b]">
            当前所有后台市场均为空仓
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse text-[11px]">
              <thead className="border-b border-[#172031] text-[#64748b]">
                <tr>
                  <th className="py-1.5 px-2 font-medium">标的</th>
                  <th className="py-1.5 px-1.5 font-medium">状态</th>
                  <th className="py-1.5 px-1.5 font-medium text-right">入场 / SL</th>
                  <th className="py-1.5 px-1.5 font-medium text-right">名义 / 权重</th>
                  <th className="py-1.5 px-2 font-medium text-right">风险</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[#172031]">
                {risk.positions.map((pos) => (
                  <tr
                    key={`${pos.market_id}-${pos.status}`}
                    onClick={() => onSelectMarket(pos.market_id)}
                    className="hover:bg-[#161f2e] cursor-pointer transition-colors"
                  >
                    <td className="py-1.5 px-2">
                      <div className="flex items-center gap-1">
                        <span className="font-mono font-semibold text-[#f1f5f9]">
                          {pos.symbol}
                        </span>
                        <span
                          className={`px-1 rounded text-[9px] border ${sourceBadgeClasses(
                            pos.source
                          )}`}
                        >
                          {sourceShortLabel(pos.source)}
                        </span>
                      </div>
                      <div className="text-[10px] font-mono text-[#64748b]">
                        {pos.interval}
                      </div>
                    </td>
                    <td className="py-1.5 px-1.5 whitespace-nowrap">
                      <span
                        className={`px-1.5 py-0.5 rounded text-[10px] font-medium ${
                          pos.side === "buy"
                            ? "bg-[#10b981]/12 text-[#10b981]"
                            : "bg-[#ef4444]/12 text-[#ef4444]"
                        }`}
                      >
                        {pos.side === "buy" ? "多" : "空"} · {pos.status}
                      </span>
                    </td>
                    <td className="py-1.5 px-1.5 text-right font-mono tabular-nums">
                      <div className="text-[#f1f5f9]">{formatPrice(pos.entry)}</div>
                      <div className="text-[10px] text-[#ef4444]">
                        {formatPrice(pos.sl)}
                      </div>
                    </td>
                    <td className="py-1.5 px-1.5 text-right font-mono tabular-nums">
                      <div className="text-[#f1f5f9]">
                        {formatMoney(pos.notional_usd)}
                      </div>
                      <div className="text-[10px] text-[#64748b]">
                        {pos.weight_pct.toFixed(1)}%
                      </div>
                    </td>
                    <td className="py-1.5 px-2 text-right font-mono tabular-nums">
                      <div className="text-[#f59e0b]">
                        {formatMoney(pos.risk_usd)}
                      </div>
                      <div className="text-[10px] text-[#64748b]">
                        {pos.risk_pct.toFixed(2)}%
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* Collapsible Risk Config Form */}
      <div className="rounded bg-[#090d14] border border-[#1e293b] overflow-hidden">
        <button
          type="button"
          onClick={() => setConfigOpen((o) => !o)}
          className="w-full px-2.5 py-2 flex items-center justify-between text-[11px] font-medium text-[#94a3b8] hover:text-[#f1f5f9] hover:bg-[#161f2e]/50 cursor-pointer"
        >
          <span className="flex items-center gap-1.5">
            <SlidersHorizontal className="w-3.5 h-3.5 text-[#38bdf8]" />
            <span>80/20 风控参数配置</span>
          </span>
          {configOpen ? (
            <ChevronDown className="w-3.5 h-3.5" />
          ) : (
            <ChevronRight className="w-3.5 h-3.5" />
          )}
        </button>

        {configOpen && (
          <form
            onSubmit={handleSave}
            className="p-2.5 border-t border-[#172031] space-y-2.5"
          >
            <label className="flex items-center justify-between">
              <span className="text-[11px] text-[#94a3b8]">启用组合风控门卫</span>
              <input
                type="checkbox"
                checked={enabled}
                onChange={(e) => setEnabled(e.target.checked)}
                className="accent-[#38bdf8] w-3.5 h-3.5 cursor-pointer"
              />
            </label>

            <div className="grid grid-cols-2 gap-2">
              <label className="block">
                <span className="block text-[10px] text-[#64748b] mb-1">
                  总组合资金 (USD)
                </span>
                <input
                  type="number"
                  step="any"
                  value={totalCapital}
                  onChange={(e) => setTotalCapital(e.target.value)}
                  className="w-full px-2 py-1 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono tabular-nums text-xs text-[#f1f5f9]"
                />
              </label>

              <label className="block">
                <span className="block text-[10px] text-[#64748b] mb-1">
                  最大总杠杆 (x)
                </span>
                <input
                  type="number"
                  step="0.1"
                  value={maxLeverage}
                  onChange={(e) => setMaxLeverage(e.target.value)}
                  className="w-full px-2 py-1 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono tabular-nums text-xs text-[#f1f5f9]"
                />
              </label>

              <label className="block">
                <span className="block text-[10px] text-[#64748b] mb-1">
                  美股比例 (%)
                </span>
                <input
                  type="number"
                  step="1"
                  value={usRatioPct}
                  onChange={(e) => {
                    setUsRatioPct(e.target.value);
                    const n = Number(e.target.value);
                    if (Number.isFinite(n) && n >= 0 && n <= 100) {
                      setCryptoRatioPct(String(100 - n));
                    }
                  }}
                  className="w-full px-2 py-1 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono tabular-nums text-xs text-[#f1f5f9]"
                />
              </label>

              <label className="block">
                <span className="block text-[10px] text-[#64748b] mb-1">
                  加密比例 (%)
                </span>
                <input
                  type="number"
                  step="1"
                  value={cryptoRatioPct}
                  onChange={(e) => {
                    setCryptoRatioPct(e.target.value);
                    const n = Number(e.target.value);
                    if (Number.isFinite(n) && n >= 0 && n <= 100) {
                      setUsRatioPct(String(100 - n));
                    }
                  }}
                  className="w-full px-2 py-1 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono tabular-nums text-xs text-[#f1f5f9]"
                />
              </label>

              <label className="block">
                <span className="block text-[10px] text-[#64748b] mb-1">
                  单笔止损上限 (%)
                </span>
                <input
                  type="number"
                  step="0.1"
                  value={maxSingleRisk}
                  onChange={(e) => setMaxSingleRisk(e.target.value)}
                  className="w-full px-2 py-1 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono tabular-nums text-xs text-[#f1f5f9]"
                />
              </label>

              <label className="block">
                <span className="block text-[10px] text-[#64748b] mb-1">
                  组合总风险上限 (%)
                </span>
                <input
                  type="number"
                  step="0.1"
                  value={maxTotalRisk}
                  onChange={(e) => setMaxTotalRisk(e.target.value)}
                  className="w-full px-2 py-1 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono tabular-nums text-xs text-[#f1f5f9]"
                />
              </label>

              <label className="block col-span-2">
                <span className="block text-[10px] text-[#64748b] mb-1">
                  单标的仓位上限 (% · 结合在监控标的数与波动率动态定仓)
                </span>
                <input
                  type="number"
                  step="1"
                  value={maxSinglePosPct}
                  onChange={(e) => setMaxSinglePosPct(e.target.value)}
                  className="w-full px-2 py-1 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono tabular-nums text-xs text-[#f1f5f9]"
                />
              </label>
            </div>

            {saveMsg && (
              <div
                className={`px-2 py-1 rounded text-[11px] ${
                  saveMsg.type === "ok"
                    ? "bg-[#10b981]/12 text-[#10b981]"
                    : "bg-[#ef4444]/12 text-[#ef4444]"
                }`}
              >
                {saveMsg.text}
              </div>
            )}

            <button
              type="submit"
              disabled={saving}
              className="w-full py-1.5 rounded bg-[#38bdf8] hover:bg-[#38bdf8]/90 text-[#090d14] font-medium text-xs inline-flex items-center justify-center gap-1.5 cursor-pointer disabled:opacity-50"
            >
              <Save className="w-3.5 h-3.5" />
              <span>{saving ? "保存中..." : "保存风控配置"}</span>
            </button>
          </form>
        )}
      </div>
    </div>
  );
}
