import { useEffect, useState } from "react";
import {
  ChevronDown,
  ChevronUp,
  History,
  Send,
  ShieldCheck,
  XCircle,
} from "lucide-react";
import type {
  MarketDetailResponse,
  OrderRequest,
  OrderResponse,
} from "../types";
import {
  formatMoney,
  formatPrice,
  formatTimestamp,
} from "../utils/format";

type DockTab = "timeline" | "order";

interface BottomDockProps {
  detail: MarketDetailResponse | null;
  activeMarketId: string;
  onPlaceOrder: (payload: OrderRequest) => Promise<OrderResponse>;
  onCancelOrder: () => Promise<{ ok: boolean; error: string }>;
  onClosePosition: () => Promise<{ ok: boolean; error: string }>;
}

export function BottomDock({
  detail,
  activeMarketId,
  onPlaceOrder,
  onCancelOrder,
  onClosePosition,
}: BottomDockProps) {
  const [collapsed, setCollapsed] = useState(false);
  const [tab, setTab] = useState<DockTab>("timeline");

  // Manual order state
  const [side, setSide] = useState<"buy" | "sell">("buy");
  const [kind, setKind] = useState<"stop" | "limit">("limit");
  const [entry, setEntry] = useState("");
  const [sl, setSl] = useState("");
  const [tp1, setTp1] = useState("");
  const [tp2, setTp2] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [orderFeedback, setOrderFeedback] = useState<{
    type: "success" | "error";
    message: string;
    risk?: OrderResponse["risk"];
  } | null>(null);

  useEffect(() => {
    setOrderFeedback(null);
  }, [activeMarketId]);

  const steps = detail?.steps ? [...detail.steps].reverse() : [];
  const hasPending = Boolean(detail?.pending);
  const hasPosition = Boolean(detail?.position);

  const fillFromPlanOrPrice = () => {
    const px = detail?.price;
    const atr = detail?.atr ?? (px ? px * 0.01 : 1);
    const plan = detail?.plan;
    if (side === "buy") {
      const e = plan?.upper ?? px ?? 0;
      const stop = e - atr * 1.5;
      const t1 = e + atr * 3.0;
      const t2 = e + atr * 5.0;
      if (e > 0) {
        setEntry(e.toFixed(2));
        setSl(stop.toFixed(2));
        setTp1(t1.toFixed(2));
        setTp2(t2.toFixed(2));
      }
    } else {
      const e = plan?.lower ?? px ?? 0;
      const stop = e + atr * 1.5;
      const t1 = e - atr * 3.0;
      const t2 = e - atr * 5.0;
      if (e > 0) {
        setEntry(e.toFixed(2));
        setSl(stop.toFixed(2));
        setTp1(t1.toFixed(2));
        setTp2(t2.toFixed(2));
      }
    }
    setOrderFeedback(null);
  };

  const handleSubmitOrder = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeMarketId) return;
    const nEntry = Number(entry);
    const nSl = Number(sl);
    const nTp1 = Number(tp1);
    const nTp2 = tp2.trim() ? Number(tp2) : nTp1;
    if (
      !Number.isFinite(nEntry) ||
      !Number.isFinite(nSl) ||
      !Number.isFinite(nTp1) ||
      !Number.isFinite(nTp2)
    ) {
      setOrderFeedback({
        type: "error",
        message: "请填写有效的入场价、止损 SL 和 TP1 数值",
      });
      return;
    }

    setSubmitting(true);
    setOrderFeedback(null);
    try {
      const res = await onPlaceOrder({
        kind,
        side,
        entry: nEntry,
        sl: nSl,
        tp1: nTp1,
        tp2: nTp2,
      });
      if (res.ok && res.risk?.allowed !== false) {
        setOrderFeedback({
          type: "success",
          message: res.risk?.reason || "下单已通过 80/20 风控并提交",
          risk: res.risk,
        });
      } else {
        setOrderFeedback({
          type: "error",
          message: res.error || res.risk?.reason || "风控拦截或下单失败",
          risk: res.risk,
        });
      }
    } catch (err) {
      setOrderFeedback({
        type: "error",
        message: err instanceof Error ? err.message : "下单请求失败",
      });
    } finally {
      setSubmitting(false);
    }
  };

  const handleCancel = async () => {
    setSubmitting(true);
    setOrderFeedback(null);
    try {
      const res = await onCancelOrder();
      setOrderFeedback({
        type: res.ok ? "success" : "error",
        message: res.ok ? "当前挂单已撤销" : res.error || "撤单失败",
      });
    } catch (err) {
      setOrderFeedback({
        type: "error",
        message: err instanceof Error ? err.message : "撤单请求失败",
      });
    } finally {
      setSubmitting(false);
    }
  };

  const handleClose = async () => {
    setSubmitting(true);
    setOrderFeedback(null);
    try {
      const res = await onClosePosition();
      setOrderFeedback({
        type: res.ok ? "success" : "error",
        message: res.ok ? "当前持仓已市价平仓" : res.error || "平仓失败",
      });
    } catch (err) {
      setOrderFeedback({
        type: "error",
        message: err instanceof Error ? err.message : "平仓请求失败",
      });
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <section
      className={`shrink-0 bg-[#0f1520] border-t border-[#1e293b] flex flex-col transition-all ${
        collapsed ? "h-8" : "h-[164px]"
      }`}
    >
      {/* Dock Header */}
      <div className="h-8 shrink-0 px-3 border-b border-[#172031] flex items-center justify-between gap-2 select-none">
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => {
              setTab("timeline");
              setCollapsed(false);
            }}
            className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded text-[11px] font-medium cursor-pointer transition-colors ${
              tab === "timeline" && !collapsed
                ? "bg-[#161f2e] text-[#f1f5f9] border border-[#334155]"
                : "text-[#94a3b8] hover:text-[#f1f5f9]"
            }`}
          >
            <History className="w-3 h-3" />
            <span>执行时间线</span>
            <span className="font-mono tabular-nums text-[10px] text-[#64748b]">
              ({steps.length})
            </span>
          </button>

          <button
            type="button"
            onClick={() => {
              setTab("order");
              setCollapsed(false);
            }}
            className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded text-[11px] font-medium cursor-pointer transition-colors ${
              tab === "order" && !collapsed
                ? "bg-[#161f2e] text-[#f1f5f9] border border-[#334155]"
                : "text-[#94a3b8] hover:text-[#f1f5f9]"
            }`}
          >
            <ShieldCheck className="w-3 h-3 text-[#38bdf8]" />
            <span>手动下单（走80/20风控）</span>
          </button>
        </div>

        <button
          type="button"
          onClick={() => setCollapsed((c) => !c)}
          title={collapsed ? "展开底部面板" : "收起底部面板"}
          className="p-1 rounded text-[#64748b] hover:text-[#f1f5f9] hover:bg-[#161f2e] cursor-pointer"
        >
          {collapsed ? (
            <ChevronUp className="w-3.5 h-3.5" />
          ) : (
            <ChevronDown className="w-3.5 h-3.5" />
          )}
        </button>
      </div>

      {/* Dock Body */}
      {!collapsed && (
        <div className="flex-1 min-h-0 overflow-auto">
          {tab === "timeline" ? (
            steps.length === 0 ? (
              <div className="h-full flex items-center justify-center text-xs text-[#64748b]">
                暂无当前局的执行决策记录
              </div>
            ) : (
              <table className="w-full text-left border-collapse text-[11px]">
                <thead className="sticky top-0 bg-[#0f1520] border-b border-[#1e293b] text-[#64748b]">
                  <tr>
                    <th className="py-1.5 px-3 font-medium">时间</th>
                    <th className="py-1.5 px-2 font-medium">动作</th>
                    <th className="py-1.5 px-2 font-medium">入场 / SL / TP1</th>
                    <th className="py-1.5 px-2 font-medium">80/20 风控备注</th>
                    <th className="py-1.5 px-2 font-medium">状态</th>
                    <th className="py-1.5 px-3 font-medium">理由</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[#172031]">
                  {steps.map((s, idx) => {
                    const isBuy = s.side === "buy";
                    const isSell = s.side === "sell";
                    return (
                      <tr
                        key={`${s.time}-${idx}`}
                        className="hover:bg-[#161f2e]/60"
                      >
                        <td className="py-1.5 px-3 font-mono tabular-nums text-[#94a3b8] whitespace-nowrap">
                          {formatTimestamp(s.time, true)}
                        </td>
                        <td className="py-1.5 px-2 whitespace-nowrap">
                          <span
                            className={`inline-flex items-center px-1.5 py-0.5 rounded font-mono text-[10px] font-medium ${
                              isBuy
                                ? "bg-[#10b981]/12 text-[#10b981]"
                                : isSell
                                ? "bg-[#ef4444]/12 text-[#ef4444]"
                                : "bg-[#161f2e] text-[#94a3b8]"
                            }`}
                          >
                            {s.action}
                            {s.side ? ` · ${s.side.toUpperCase()}` : ""}
                          </span>
                        </td>
                        <td className="py-1.5 px-2 font-mono tabular-nums text-[#f1f5f9] whitespace-nowrap">
                          {s.entry != null ? formatPrice(s.entry) : "--"} /{" "}
                          <span className="text-[#ef4444]">
                            {s.sl != null ? formatPrice(s.sl) : "--"}
                          </span>{" "}
                          /{" "}
                          <span className="text-[#10b981]">
                            {s.tp1 != null ? formatPrice(s.tp1) : "--"}
                          </span>
                        </td>
                        <td className="py-1.5 px-2 text-[#94a3b8] max-w-[200px] truncate">
                          {s.risk_note || "--"}
                        </td>
                        <td className="py-1.5 px-2 whitespace-nowrap">
                          <span
                            className={`text-[10px] font-medium ${
                              s.applied ? "text-[#10b981]" : "text-[#64748b]"
                            }`}
                          >
                            {s.applied ? "已应用" : "未执行"}
                          </span>
                        </td>
                        <td
                          title={s.reason}
                          className="py-1.5 px-3 text-[#94a3b8] max-w-[280px] truncate"
                        >
                          {s.reason || "--"}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            )
          ) : (
            <form
              onSubmit={handleSubmitOrder}
              className="p-2.5 flex flex-col gap-2"
            >
              <div className="flex flex-wrap items-center gap-2">
                {/* Buy / Sell */}
                <div className="flex rounded bg-[#090d14] border border-[#1e293b] p-0.5">
                  <button
                    type="button"
                    onClick={() => setSide("buy")}
                    className={`px-2.5 py-1 rounded text-[11px] font-medium cursor-pointer ${
                      side === "buy"
                        ? "bg-[#10b981]/20 text-[#10b981]"
                        : "text-[#64748b] hover:text-[#94a3b8]"
                    }`}
                  >
                    做多 Buy
                  </button>
                  <button
                    type="button"
                    onClick={() => setSide("sell")}
                    className={`px-2.5 py-1 rounded text-[11px] font-medium cursor-pointer ${
                      side === "sell"
                        ? "bg-[#ef4444]/20 text-[#ef4444]"
                        : "text-[#64748b] hover:text-[#94a3b8]"
                    }`}
                  >
                    做空 Sell
                  </button>
                </div>

                {/* Kind: Stop / Limit */}
                <div className="flex rounded bg-[#090d14] border border-[#1e293b] p-0.5">
                  <button
                    type="button"
                    onClick={() => setKind("stop")}
                    className={`px-2 py-1 rounded text-[11px] font-mono cursor-pointer ${
                      kind === "stop"
                        ? "bg-[#161f2e] text-[#f1f5f9]"
                        : "text-[#64748b] hover:text-[#94a3b8]"
                    }`}
                  >
                    Stop
                  </button>
                  <button
                    type="button"
                    onClick={() => setKind("limit")}
                    className={`px-2 py-1 rounded text-[11px] font-mono cursor-pointer ${
                      kind === "limit"
                        ? "bg-[#161f2e] text-[#f1f5f9]"
                        : "text-[#64748b] hover:text-[#94a3b8]"
                    }`}
                  >
                    Limit
                  </button>
                </div>

                {/* Price Inputs */}
                {(
                  [
                    ["入场", entry, setEntry],
                    ["止损 SL", sl, setSl],
                    ["TP1", tp1, setTp1],
                    ["TP2", tp2, setTp2],
                  ] as [string, string, (v: string) => void][]
                ).map(([label, val, setter]) => (
                  <label
                    key={label}
                    className="flex items-center gap-1 bg-[#090d14] border border-[#1e293b] rounded px-2 py-1"
                  >
                    <span className="text-[10px] text-[#64748b]">{label}</span>
                    <input
                      type="number"
                      step="any"
                      value={val}
                      onChange={(e) => setter(e.target.value)}
                      placeholder="0.00"
                      className="w-20 bg-transparent text-xs font-mono tabular-nums text-[#f1f5f9] focus:outline-none"
                    />
                  </label>
                ))}

                <button
                  type="button"
                  onClick={fillFromPlanOrPrice}
                  className="px-2 py-1 rounded text-[11px] bg-[#161f2e] hover:bg-[#1e293b] text-[#94a3b8] hover:text-[#f1f5f9] border border-[#1e293b] cursor-pointer"
                >
                  参考填入
                </button>

                <button
                  type="submit"
                  disabled={!activeMarketId || submitting}
                  className={`inline-flex items-center gap-1 px-3 py-1 rounded text-[11px] font-medium cursor-pointer disabled:opacity-45 ${
                    side === "buy"
                      ? "bg-[#10b981] hover:bg-[#10b981]/90 text-[#090d14]"
                      : "bg-[#ef4444] hover:bg-[#ef4444]/90 text-[#f1f5f9]"
                  }`}
                >
                  <Send className="w-3 h-3" />
                  <span>提交风控下单</span>
                </button>

                <button
                  type="button"
                  disabled={!hasPending || submitting}
                  onClick={handleCancel}
                  className="inline-flex items-center gap-1 px-2.5 py-1 rounded text-[11px] bg-[#f59e0b]/15 hover:bg-[#f59e0b]/25 text-[#f59e0b] border border-[#f59e0b]/30 disabled:opacity-35 cursor-pointer"
                >
                  <XCircle className="w-3 h-3" />
                  <span>撤挂单</span>
                </button>

                <button
                  type="button"
                  disabled={!hasPosition || submitting}
                  onClick={handleClose}
                  className="inline-flex items-center gap-1 px-2.5 py-1 rounded text-[11px] bg-[#ef4444]/15 hover:bg-[#ef4444]/25 text-[#ef4444] border border-[#ef4444]/30 disabled:opacity-35 cursor-pointer"
                >
                  <span>市价平仓</span>
                </button>
              </div>

              {/* Risk Sizing / Error Feedback */}
              {orderFeedback && (
                <div
                  className={`px-2.5 py-1.5 rounded border text-[11px] flex flex-wrap items-center justify-between gap-2 ${
                    orderFeedback.type === "success"
                      ? "bg-[#10b981]/10 border-[#10b981]/30 text-[#10b981]"
                      : "bg-[#ef4444]/10 border-[#ef4444]/30 text-[#ef4444]"
                  }`}
                >
                  <span>{orderFeedback.message}</span>
                  {orderFeedback.risk && (
                    <span className="font-mono tabular-nums text-[10px] text-[#94a3b8]">
                      仓位 {formatMoney(orderFeedback.risk.sized_notional_usd)} · 数量{" "}
                      {orderFeedback.risk.sized_qty.toFixed(4)} · 本单风险{" "}
                      {formatMoney(orderFeedback.risk.order_risk_usd)} (
                      {orderFeedback.risk.order_risk_pct.toFixed(2)}%) · 预计杠杆{" "}
                      {orderFeedback.risk.projected_leverage.toFixed(2)}x · 预计总风险{" "}
                      {orderFeedback.risk.projected_risk_pct.toFixed(2)}%
                    </span>
                  )}
                </div>
              )}
            </form>
          )}
        </div>
      )}
    </section>
  );
}
