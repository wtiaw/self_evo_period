import type { MarketSource } from "../types";

export function isCryptoSource(source: string): boolean {
  return source === "binance" || source === "binance_spot";
}

export function sourceShortLabel(source: MarketSource | string): string {
  switch (source) {
    case "us_stocks":
      return "美股";
    case "binance_spot":
      return "现货";
    case "binance":
      return "合约";
    default:
      return source;
  }
}

export function sourceFullLabel(source: MarketSource | string): string {
  switch (source) {
    case "us_stocks":
      return "美股模拟";
    case "binance_spot":
      return "币安现货";
    case "binance":
      return "币安合约";
    default:
      return source;
  }
}

export function sourceBadgeClasses(source: MarketSource | string): string {
  switch (source) {
    case "us_stocks":
      return "bg-[#38bdf8]/12 text-[#38bdf8] border-[#38bdf8]/30";
    case "binance_spot":
      return "bg-[#f59e0b]/12 text-[#f59e0b] border-[#f59e0b]/30";
    case "binance":
      return "bg-[#fb923c]/12 text-[#fb923c] border-[#fb923c]/30";
    default:
      return "bg-[#1e293b] text-[#94a3b8] border-[#334155]";
  }
}

export function formatPrice(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "--";
  }
  const abs = Math.abs(value);
  let decimals = 2;
  if (abs === 0) decimals = 2;
  else if (abs < 0.01) decimals = 6;
  else if (abs < 1) decimals = 5;
  else if (abs < 20) decimals = 4;
  else if (abs < 200) decimals = 2;
  else decimals = 2;

  return value.toLocaleString("en-US", {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
}

export function formatMoney(
  value: number | null | undefined,
  symbol = "$",
  signed = false
): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "--";
  }
  const absStr = Math.abs(value).toLocaleString("en-US", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  });
  if (value < 0) return `-${symbol}${absStr}`;
  if (signed && value > 0) return `+${symbol}${absStr}`;
  return `${symbol}${absStr}`;
}

export function formatPct(
  value: number | null | undefined,
  signed = false,
  decimals = 2
): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "--";
  }
  const prefix = signed && value > 0 ? "+" : "";
  return `${prefix}${value.toFixed(decimals)}%`;
}

export function formatR(value: number | null | undefined, signed = true): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "--";
  }
  const prefix = signed && value > 0 ? "+" : "";
  return `${prefix}${value.toFixed(2)}R`;
}

export function formatCountdown(seconds: number | null | undefined): string {
  if (seconds === null || seconds === undefined || !Number.isFinite(seconds)) {
    return "--:--";
  }
  const clamped = Math.max(0, Math.floor(seconds));
  const h = Math.floor(clamped / 3600);
  const m = Math.floor((clamped % 3600) / 60);
  const s = clamped % 60;
  if (h > 0) {
    return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function formatTimestamp(ts: number | null | undefined, withDate = false): string {
  if (!ts || !Number.isFinite(ts)) return "--";
  const ms = ts > 1e12 ? ts : ts * 1000;
  const d = new Date(ms);
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  const ss = String(d.getSeconds()).padStart(2, "0");
  if (!withDate) return `${hh}:${mm}:${ss}`;
  const mo = String(d.getMonth() + 1).padStart(2, "0");
  const da = String(d.getDate()).padStart(2, "0");
  return `${mo}-${da} ${hh}:${mm}`;
}

export function phaseMeta(market: {
  booting?: boolean;
  error?: string;
  paused?: boolean;
  busy?: boolean;
  phase?: string;
}): { label: string; dotClass: string; textClass: string; pulsing: boolean } {
  if (market.error) {
    return {
      label: "异常",
      dotClass: "bg-[#ef4444]",
      textClass: "text-[#ef4444]",
      pulsing: false,
    };
  }
  if (market.booting) {
    return {
      label: "启动中",
      dotClass: "bg-[#38bdf8]",
      textClass: "text-[#38bdf8]",
      pulsing: true,
    };
  }
  if (market.paused) {
    return {
      label: "已暂停",
      dotClass: "bg-[#64748b]",
      textClass: "text-[#64748b]",
      pulsing: false,
    };
  }
  if (market.busy) {
    return {
      label: "AI思考中",
      dotClass: "bg-[#38bdf8]",
      textClass: "text-[#38bdf8]",
      pulsing: true,
    };
  }
  const phase = (market.phase || "").toLowerCase();
  if (phase === "decide" || phase === "deciding" || phase === "trading") {
    return {
      label: "逐根决策",
      dotClass: "bg-[#10b981]",
      textClass: "text-[#10b981]",
      pulsing: false,
    };
  }
  if (phase === "plan" || phase === "planning" || phase === "waiting") {
    return {
      label: "等待区间",
      dotClass: "bg-[#a78bfa]",
      textClass: "text-[#94a3b8]",
      pulsing: false,
    };
  }
  return {
    label: market.phase || "运行中",
    dotClass: "bg-[#10b981]",
    textClass: "text-[#94a3b8]",
    pulsing: false,
  };
}
