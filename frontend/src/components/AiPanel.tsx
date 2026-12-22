import { useState } from "react";
import {
  AlertTriangle,
  Brain,
  ChevronDown,
  ChevronRight,
  Code2,
  Crosshair,
  Radio,
} from "lucide-react";
import type { MarketDetailResponse, StreamEntry } from "../types";
import {
  formatPrice,
  formatR,
  formatTimestamp,
  phaseMeta,
} from "../utils/format";

interface AiPanelProps {
  detail: MarketDetailResponse | null;
  liveStream: StreamEntry | null;
  streamStatus: "connecting" | "open" | "error";
}

interface ParsedAiDecision {
  cycle?: string;
  action?: string;
  side?: string;
  upper?: number;
  lower?: number;
  entry?: number;
  sl?: number;
  tp1?: number;
  tp2?: number;
  reason?: string;
  extras: Array<[string, string]>;
  rawPretty: string;
}

const KNOWN_KEYS = new Set([
  "cycle",
  "action",
  "side",
  "upper",
  "lower",
  "entry",
  "sl",
  "tp1",
  "tp2",
  "reason",
]);

function toFiniteNumber(value: unknown): number | undefined {
  if (typeof value === "number" && Number.isFinite(value)) return value;
  if (typeof value === "string" && value.trim() !== "") {
    const num = Number(value);
    if (Number.isFinite(num)) return num;
  }
  return undefined;
}

function parseAiOutput(content: string): ParsedAiDecision | null {
  if (!content) return null;
  const cleaned = content
    .replace(/```json/gi, "")
    .replace(/```/g, "")
    .trim();
  const start = cleaned.indexOf("{");
  const end = cleaned.lastIndexOf("}");
  if (start < 0 || end <= start) return null;
  try {
    const parsed = JSON.parse(cleaned.slice(start, end + 1)) as Record<
      string,
      unknown
    >;
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      return null;
    }
    const extras: Array<[string, string]> = [];
    for (const [k, v] of Object.entries(parsed)) {
      if (KNOWN_KEYS.has(k) || v === null || v === undefined || v === "") {
        continue;
      }
      extras.push([
        k,
        typeof v === "object" ? JSON.stringify(v) : String(v),
      ]);
    }
    return {
      cycle: typeof parsed.cycle === "string" ? parsed.cycle : undefined,
      action: typeof parsed.action === "string" ? parsed.action : undefined,
      side: typeof parsed.side === "string" ? parsed.side : undefined,
      upper: toFiniteNumber(parsed.upper),
      lower: toFiniteNumber(parsed.lower),
      entry: toFiniteNumber(parsed.entry),
      sl: toFiniteNumber(parsed.sl),
      tp1: toFiniteNumber(parsed.tp1),
      tp2: toFiniteNumber(parsed.tp2),
      reason: typeof parsed.reason === "string" ? parsed.reason : undefined,
      extras,
      rawPretty: JSON.stringify(parsed, null, 2),
    };
  } catch {
    return null;
  }
}

function actionBadgeMeta(action?: string, side?: string): {
  label: string;
  className: string;
} {
  const norm = (action ?? "").toLowerCase();
  const sideLabel =
    side?.toLowerCase() === "buy"
      ? "做多"
      : side?.toLowerCase() === "sell"
      ? "做空"
      : "";
  if (norm === "hold" || norm === "wait" || norm === "none") {
    return {
      label: "观望 · HOLD",
      className: "bg-[#334155]/50 text-[#cbd5e1] border-[#475569]/50",
    };
  }
  if (norm.includes("stop")) {
    return {
      label: `${sideLabel ? `${sideLabel} ` : ""}突破挂单 · STOP`,
      className: "bg-[#f59e0b]/15 text-[#fbbf24] border-[#f59e0b]/35",
    };
  }
  if (norm.includes("limit") || norm.includes("place")) {
    return {
      label: `${sideLabel ? `${sideLabel} ` : ""}限价挂单 · LIMIT`,
      className: "bg-[#38bdf8]/15 text-[#38bdf8] border-[#38bdf8]/35",
    };
  }
  if (norm === "close") {
    return {
      label: "平仓 · CLOSE",
      className: "bg-[#ef4444]/15 text-[#f87171] border-[#ef4444]/35",
    };
  }
  if (norm === "cancel") {
    return {
      label: "撤单 · CANCEL",
      className: "bg-[#64748b]/20 text-[#94a3b8] border-[#64748b]/35",
    };
  }
  return {
    label: action ? action.toUpperCase() : "推演结果",
    className: "bg-[#1e293b] text-[#e2e8f0] border-[#334155]",
  };
}

function cycleBadgeClass(cycle?: string): string {
  if (!cycle) return "bg-[#a78bfa]/15 text-[#a78bfa] border-[#a78bfa]/30";
  if (cycle.includes("涨")) {
    return "bg-[#10b981]/15 text-[#34d399] border-[#10b981]/30";
  }
  if (cycle.includes("跌")) {
    return "bg-[#ef4444]/15 text-[#f87171] border-[#ef4444]/30";
  }
  return "bg-[#a78bfa]/15 text-[#c4b5fd] border-[#a78bfa]/30";
}

function FormattedAiOutput({
  content,
  compact = false,
}: {
  content: string;
  compact?: boolean;
}) {
  const [showRaw, setShowRaw] = useState(false);

  if (!content) {
    return <span className="text-[#64748b]">等待模型输出正文...</span>;
  }

  if (content.startsWith("模型调用失败")) {
    return (
      <div className="p-2.5 rounded bg-[#ef4444]/10 border border-[#ef4444]/30 space-y-1">
        <div className="flex items-center gap-1.5 text-[11px] font-semibold text-[#f87171]">
          <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
          <span>AI 调用异常</span>
        </div>
        <p className="text-[11px] leading-relaxed text-[#fecaca] break-words">
          {content.replace(/^模型调用失败[：:]\s*/, "")}
        </p>
      </div>
    );
  }

  const parsed = parseAiOutput(content);
  if (!parsed) {
    return (
      <div className="p-2.5 rounded bg-[#0f1520] border border-[#172031] text-[11px] leading-relaxed text-[#e2e8f0] whitespace-pre-wrap break-words max-h-56 overflow-y-auto">
        {content}
      </div>
    );
  }

  const actionMeta = actionBadgeMeta(parsed.action, parsed.side);
  const rangePct =
    parsed.upper !== undefined &&
    parsed.lower !== undefined &&
    parsed.lower > 0 &&
    parsed.upper > parsed.lower
      ? (((parsed.upper - parsed.lower) / parsed.lower) * 100).toFixed(2)
      : null;
  const hasOrderLevels =
    parsed.entry !== undefined ||
    parsed.sl !== undefined ||
    parsed.tp1 !== undefined ||
    parsed.tp2 !== undefined;

  return (
    <div
      className={`rounded bg-[#0f1520] border border-[#1e293b] ${
        compact ? "p-2 space-y-2" : "p-2.5 space-y-2.5"
      }`}
    >
      {/* Structured header badges + raw JSON toggle */}
      <div className="flex items-center justify-between gap-2 flex-wrap">
        <div className="flex items-center gap-1.5 flex-wrap">
          {parsed.cycle && (
            <span
              className={`px-2 py-0.5 rounded border text-[11px] font-medium ${cycleBadgeClass(
                parsed.cycle
              )}`}
            >
              {parsed.cycle}
            </span>
          )}
          {parsed.action && (
            <span
              className={`px-2 py-0.5 rounded border text-[11px] font-mono font-medium ${actionMeta.className}`}
            >
              {actionMeta.label}
            </span>
          )}
        </div>
        <button
          type="button"
          onClick={() => setShowRaw((v) => !v)}
          className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] text-[#64748b] hover:text-[#cbd5e1] hover:bg-[#172031] transition-colors cursor-pointer"
          title="切换结构化视图与原始 JSON"
        >
          <Code2 className="w-3 h-3" />
          <span>{showRaw ? "卡片视图" : "原始 JSON"}</span>
        </button>
      </div>

      {showRaw ? (
        <pre className="p-2 rounded bg-[#090d14] border border-[#172031] text-[10px] font-mono text-[#94a3b8] whitespace-pre-wrap break-words max-h-48 overflow-y-auto">
          {parsed.rawPretty}
        </pre>
      ) : (
        <>
          {/* Upper / Lower Key Levels */}
          {(parsed.upper !== undefined || parsed.lower !== undefined) && (
            <div className="grid grid-cols-2 gap-2 font-mono tabular-nums">
              <div className="px-2 py-1.5 rounded bg-[#090d14] border border-[#172031]">
                <div className="text-[10px] text-[#64748b]">阻力上沿 Upper</div>
                <div className="text-xs font-semibold text-[#ef4444]">
                  {parsed.upper !== undefined ? formatPrice(parsed.upper) : "--"}
                </div>
              </div>
              <div className="px-2 py-1.5 rounded bg-[#090d14] border border-[#172031]">
                <div className="flex items-center justify-between text-[10px] text-[#64748b]">
                  <span>支撑下沿 Lower</span>
                  {rangePct && (
                    <span className="text-[#94a3b8]">幅宽 {rangePct}%</span>
                  )}
                </div>
                <div className="text-xs font-semibold text-[#10b981]">
                  {parsed.lower !== undefined ? formatPrice(parsed.lower) : "--"}
                </div>
              </div>
            </div>
          )}

          {/* Optional Order Price Levels */}
          {hasOrderLevels && (
            <div className="grid grid-cols-4 gap-1.5 font-mono tabular-nums text-[11px]">
              <div className="px-2 py-1 rounded bg-[#090d14] border border-[#172031]">
                <div className="text-[10px] text-[#64748b]">入场</div>
                <div className="text-[#f1f5f9]">
                  {parsed.entry !== undefined ? formatPrice(parsed.entry) : "--"}
                </div>
              </div>
              <div className="px-2 py-1 rounded bg-[#090d14] border border-[#172031]">
                <div className="text-[10px] text-[#64748b]">止损</div>
                <div className="text-[#ef4444]">
                  {parsed.sl !== undefined ? formatPrice(parsed.sl) : "--"}
                </div>
              </div>
              <div className="px-2 py-1 rounded bg-[#090d14] border border-[#172031]">
                <div className="text-[10px] text-[#64748b]">TP1</div>
                <div className="text-[#10b981]">
                  {parsed.tp1 !== undefined ? formatPrice(parsed.tp1) : "--"}
                </div>
              </div>
              <div className="px-2 py-1 rounded bg-[#090d14] border border-[#172031]">
                <div className="text-[10px] text-[#64748b]">TP2</div>
                <div className="text-[#10b981]">
                  {parsed.tp2 !== undefined ? formatPrice(parsed.tp2) : "--"}
                </div>
              </div>
            </div>
          )}

          {/* Reasoning Prose */}
          {parsed.reason && (
            <div className="pl-2.5 border-l-2 border-[#38bdf8]/60 space-y-0.5">
              <div className="text-[10px] font-medium text-[#64748b]">
                价格行为研判
              </div>
              <p className="text-[12px] leading-relaxed text-[#e2e8f0] break-words">
                {parsed.reason}
              </p>
            </div>
          )}

          {/* Extra fields if model returned additional metadata */}
          {parsed.extras.length > 0 && (
            <div className="pt-1.5 border-t border-[#172031] flex flex-wrap gap-1.5">
              {parsed.extras.map(([k, v]) => (
                <span
                  key={k}
                  className="px-1.5 py-0.5 rounded bg-[#090d14] text-[10px] font-mono text-[#94a3b8]"
                >
                  <span className="text-[#64748b]">{k}: </span>
                  {v}
                </span>
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
}

function calcRrRatio(
  entry: number,
  sl: number,
  tp1: number
): string {
  const risk = Math.abs(entry - sl);
  const reward = Math.abs(tp1 - entry);
  if (risk <= 0 || !Number.isFinite(risk) || !Number.isFinite(reward)) {
    return "--";
  }
  return `1 : ${(reward / risk).toFixed(2)}`;
}

export function AiPanel({ detail, liveStream, streamStatus }: AiPanelProps) {
  const [showReasoning, setShowReasoning] = useState(false);
  const [expandedHistoryId, setExpandedHistoryId] = useState<number | null>(
    null
  );

  if (!detail) {
    return (
      <div className="p-4 text-xs text-[#64748b]">
        选择市场后查看 AI 阶段规划、持仓详情与实时流式推演
      </div>
    );
  }

  const phase = phaseMeta(detail);
  const plan = detail.plan;
  const pos = detail.position;
  const pend = detail.pending;
  const currentStream = liveStream ?? detail.stream_cur;
  const history = detail.stream_log ? [...detail.stream_log].reverse() : [];

  const zoneWidthAtr =
    plan && detail.atr && detail.atr > 0
      ? ((plan.upper - plan.lower) / detail.atr).toFixed(2)
      : null;

  return (
    <div className="p-3 space-y-3 text-xs">
      {/* Stage & Plan Card */}
      <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b] space-y-2">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-1.5">
            <Brain className="w-3.5 h-3.5 text-[#a78bfa]" />
            <span className="font-semibold text-[#f1f5f9]">AI 阶段与区间计划</span>
          </div>
          <div className="flex items-center gap-1.5">
            <span
              className={`w-1.5 h-1.5 rounded-full ${phase.dotClass} ${
                phase.pulsing ? "animate-pulse" : ""
              }`}
            />
            <span className={`text-[11px] ${phase.textClass}`}>
              {phase.label}
            </span>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
          {detail.episode && (
            <>
              <span className="px-1.5 py-0.5 rounded bg-[#161f2e] text-[#94a3b8] font-mono tabular-nums">
                {detail.episode.id}
              </span>
              <span className="px-1.5 py-0.5 rounded bg-[#161f2e] text-[#f1f5f9] font-mono tabular-nums">
                Bar {detail.episode.step}/{detail.episode.max_bars}
              </span>
            </>
          )}
          {(plan?.cycle || detail.episode?.cycle) && (
            <span className="px-1.5 py-0.5 rounded bg-[#a78bfa]/15 text-[#a78bfa] border border-[#a78bfa]/30 font-medium">
              {plan?.cycle || detail.episode?.cycle}
            </span>
          )}
          {plan && plan.skip > 0 && (
            <span className="px-1.5 py-0.5 rounded bg-[#f59e0b]/15 text-[#f59e0b] font-mono tabular-nums">
              跳过倒计时 {plan.skip}
            </span>
          )}
        </div>

        {plan ? (
          <div className="space-y-2 pt-1 border-t border-[#172031]">
            <div className="grid grid-cols-2 gap-2 font-mono tabular-nums">
              <div className="p-2 rounded bg-[#0f1520] border border-[#1e293b]">
                <div className="text-[10px] text-[#64748b]">阻力上沿 Upper</div>
                <div className="text-xs font-semibold text-[#ef4444]">
                  {formatPrice(plan.upper)}
                </div>
                <div className="text-[10px] text-[#64748b]">
                  [{formatPrice(plan.upper_band[0])} ~{" "}
                  {formatPrice(plan.upper_band[1])}]
                </div>
              </div>
              <div className="p-2 rounded bg-[#0f1520] border border-[#1e293b]">
                <div className="text-[10px] text-[#64748b]">支撑下沿 Lower</div>
                <div className="text-xs font-semibold text-[#10b981]">
                  {formatPrice(plan.lower)}
                </div>
                <div className="text-[10px] text-[#64748b]">
                  [{formatPrice(plan.lower_band[0])} ~{" "}
                  {formatPrice(plan.lower_band[1])}]
                </div>
              </div>
            </div>

            {zoneWidthAtr && (
              <div className="text-[10px] font-mono tabular-nums text-[#64748b]">
                区间宽度: {formatPrice(plan.upper - plan.lower)} ({zoneWidthAtr}{" "}
                ATR)
              </div>
            )}

            {plan.reason && (
              <p className="text-[11px] leading-relaxed text-[#94a3b8]">
                {plan.reason}
              </p>
            )}
          </div>
        ) : (
          <div className="py-2 text-[11px] text-[#64748b]">
            当前局尚未生成区间计划
          </div>
        )}
      </div>

      {/* Active Position / Pending Order Detail */}
      {(pos || pend) && (
        <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b] space-y-2">
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-1.5 font-semibold text-[#f1f5f9]">
              <Crosshair className="w-3.5 h-3.5 text-[#38bdf8]" />
              <span>{pos ? "当前持仓" : "当前挂单"}</span>
            </span>
            {pos ? (
              <div className="flex items-center gap-1.5">
                {pos.half_closed && (
                  <span className="px-1.5 py-0.5 rounded text-[10px] bg-[#10b981]/12 text-[#10b981]">
                    TP1 已减半
                  </span>
                )}
                <span
                  className={`font-mono tabular-nums text-xs font-semibold ${
                    pos.unrealized_R >= 0 ? "text-[#10b981]" : "text-[#ef4444]"
                  }`}
                >
                  {formatR(pos.unrealized_R)}
                </span>
              </div>
            ) : pend ? (
              <span className="px-1.5 py-0.5 rounded text-[10px] font-mono bg-[#f59e0b]/15 text-[#f59e0b]">
                {pend.kind.toUpperCase()} · {pend.side.toUpperCase()}
              </span>
            ) : null}
          </div>

          {(() => {
            const target = pos ?? pend!;
            const isBuy = target.side === "buy";
            return (
              <div className="grid grid-cols-3 gap-1.5 text-[11px] font-mono tabular-nums">
                <div className="p-1.5 rounded bg-[#0f1520]">
                  <div className="text-[10px] text-[#64748b]">方向 / 盈亏比</div>
                  <div
                    className={
                      isBuy
                        ? "text-[#10b981] font-semibold"
                        : "text-[#ef4444] font-semibold"
                    }
                  >
                    {isBuy ? "做多" : "做空"} ·{" "}
                    {calcRrRatio(target.entry, target.sl, target.tp1)}
                  </div>
                </div>
                <div className="p-1.5 rounded bg-[#0f1520]">
                  <div className="text-[10px] text-[#64748b]">入场价</div>
                  <div className="text-[#f1f5f9]">{formatPrice(target.entry)}</div>
                </div>
                <div className="p-1.5 rounded bg-[#0f1520]">
                  <div className="text-[10px] text-[#64748b]">止损 SL</div>
                  <div className="text-[#ef4444]">{formatPrice(target.sl)}</div>
                </div>
                <div className="p-1.5 rounded bg-[#0f1520]">
                  <div className="text-[10px] text-[#64748b]">TP1</div>
                  <div className="text-[#10b981]">{formatPrice(target.tp1)}</div>
                </div>
                <div className="p-1.5 rounded bg-[#0f1520]">
                  <div className="text-[10px] text-[#64748b]">TP2</div>
                  <div className="text-[#10b981]">{formatPrice(target.tp2)}</div>
                </div>
                <div className="p-1.5 rounded bg-[#0f1520]">
                  <div className="text-[10px] text-[#64748b]">数量 Units</div>
                  <div className="text-[#f1f5f9]">
                    {pos ? pos.units.toFixed(4) : "--"}
                  </div>
                </div>
              </div>
            );
          })()}
        </div>
      )}

      {/* Real-time SSE AI Stream Panel */}
      <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b] space-y-2">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-1.5">
            <Radio
              className={`w-3.5 h-3.5 ${
                currentStream && !currentStream.done
                  ? "text-[#38bdf8] animate-pulse"
                  : streamStatus === "open"
                  ? "text-[#10b981]"
                  : "text-[#64748b]"
              }`}
            />
            <span className="font-semibold text-[#f1f5f9]">AI 实时流式推演</span>
          </div>
          <span className="text-[10px] font-mono text-[#64748b]">
            {currentStream && !currentStream.done
              ? `STREAMING · ${currentStream.phase}`
              : streamStatus === "open"
              ? "SSE 已连接"
              : streamStatus === "error"
              ? "SSE 重连中"
              : "连接中"}
          </span>
        </div>

        {currentStream ? (
          <div className="space-y-2">
            {currentStream.reasoning && (
              <div className="rounded bg-[#0f1520] border border-[#172031]">
                <button
                  type="button"
                  onClick={() => setShowReasoning((s) => !s)}
                  className="w-full px-2 py-1.5 flex items-center justify-between text-[11px] text-[#94a3b8] hover:text-[#f1f5f9] cursor-pointer"
                >
                  <span>思考过程 ({currentStream.phase})</span>
                  {showReasoning ? (
                    <ChevronDown className="w-3.5 h-3.5" />
                  ) : (
                    <ChevronRight className="w-3.5 h-3.5" />
                  )}
                </button>
                {showReasoning && (
                  <pre className="px-2 pb-2 text-[11px] font-mono whitespace-pre-wrap break-words text-[#64748b] max-h-44 overflow-y-auto">
                    {currentStream.reasoning}
                  </pre>
                )}
              </div>
            )}

            <FormattedAiOutput content={currentStream.content} />
          </div>
        ) : (
          <div className="py-3 text-center text-[11px] text-[#64748b]">
            等待下一次 AI 规划或逐根决策推演
          </div>
        )}

        {/* Recent Stream History Accordion */}
        {history.length > 0 && (
          <div className="pt-2 border-t border-[#172031] space-y-1">
            <div className="text-[10px] font-medium text-[#64748b]">
              近期推演历史 ({history.length})
            </div>
            {history.slice(0, 6).map((item) => {
              const expanded = expandedHistoryId === item.id;
              const summary = parseAiOutput(item.content);
              const isErr = item.content.startsWith("模型调用失败");
              return (
                <div
                  key={item.id}
                  className="rounded bg-[#0f1520] border border-[#172031]"
                >
                  <button
                    type="button"
                    onClick={() =>
                      setExpandedHistoryId(expanded ? null : item.id)
                    }
                    className="w-full px-2 py-1.5 flex items-center justify-between gap-2 text-[11px] text-[#94a3b8] hover:text-[#f1f5f9] cursor-pointer"
                  >
                    <span className="flex items-center gap-1.5 min-w-0">
                      <span className="font-mono text-[#38bdf8]">#{item.id}</span>
                      {summary?.cycle ? (
                        <span className="truncate text-[#e2e8f0]">
                          {summary.cycle}
                        </span>
                      ) : isErr ? (
                        <span className="text-[#f87171]">调用异常</span>
                      ) : (
                        <span className="font-mono">{item.phase}</span>
                      )}
                      {summary?.action && (
                        <span className="px-1.5 py-0.5 rounded bg-[#161f2e] text-[10px] font-mono text-[#94a3b8]">
                          {actionBadgeMeta(summary.action, summary.side).label.split(" · ")[0]}
                        </span>
                      )}
                    </span>
                    <span className="flex items-center gap-1 font-mono text-[10px] text-[#64748b] shrink-0">
                      <span>{formatTimestamp(item.t)}</span>
                      {expanded ? (
                        <ChevronDown className="w-3 h-3" />
                      ) : (
                        <ChevronRight className="w-3 h-3" />
                      )}
                    </span>
                  </button>
                  {expanded && (
                    <div className="px-2 pb-2 pt-1.5 border-t border-[#172031] space-y-1.5 text-[11px]">
                      {item.reasoning && (
                        <pre className="text-[10px] font-mono whitespace-pre-wrap break-words text-[#64748b] max-h-28 overflow-y-auto">
                          {item.reasoning}
                        </pre>
                      )}
                      <FormattedAiOutput content={item.content || "--"} compact />
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
