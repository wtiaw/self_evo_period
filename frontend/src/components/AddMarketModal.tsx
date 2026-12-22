import { useState } from "react";
import { Loader2, Plus, X } from "lucide-react";
import type { ConfigResponse, MarketInterval, MarketSource } from "../types";

const DEFAULT_PRESETS: Record<MarketSource, string[]> = {
  us_stocks: [
    "AAPL",
    "NVDA",
    "MSFT",
    "TSLA",
    "AMZN",
    "GOOGL",
    "META",
    "SPY",
    "QQQ",
    "AMD",
  ],
  binance_spot: [
    "BTCUSDT",
    "ETHUSDT",
    "SOLUSDT",
    "XAUTUSDT",
    "BNBUSDT",
    "XRPUSDT",
  ],
  binance: ["BTCUSDT", "ETHUSDT", "SOLUSDT", "XAUUSDT", "XRPUSDT"],
};

const DEFAULT_INTERVALS: MarketInterval[] = [
  "1m",
  "5m",
  "15m",
  "30m",
  "1h",
  "4h",
];

interface AddMarketModalProps {
  open: boolean;
  config: ConfigResponse | null;
  currentCount: number;
  maxMarkets: number;
  onClose: () => void;
  onSubmit: (payload: {
    source: MarketSource;
    symbols: string[];
    intervals: MarketInterval[];
  }) => Promise<void>;
}

export function AddMarketModal({
  open,
  config,
  currentCount,
  maxMarkets,
  onClose,
  onSubmit,
}: AddMarketModalProps) {
  const [source, setSource] = useState<MarketSource>("us_stocks");
  const [selectedSymbols, setSelectedSymbols] = useState<string[]>(["NVDA"]);
  const [customInput, setCustomInput] = useState("");
  const [selectedIntervals, setSelectedIntervals] = useState<MarketInterval[]>([
    "15m",
  ]);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const sources: [MarketSource, string][] = config?.sources?.length
    ? config.sources
    : [
        ["us_stocks", "美股"],
        ["binance_spot", "币安现货"],
        ["binance", "币安合约"],
      ];

  const presets = config?.presets?.[source] ?? DEFAULT_PRESETS[source] ?? [];
  const intervals = config?.intervals?.length
    ? config.intervals
    : DEFAULT_INTERVALS;

  const toggleSymbol = (sym: string) => {
    setSelectedSymbols((prev) =>
      prev.includes(sym) ? prev.filter((s) => s !== sym) : [...prev, sym]
    );
  };

  const toggleInterval = (iv: MarketInterval) => {
    setSelectedIntervals((prev) =>
      prev.includes(iv) ? prev.filter((x) => x !== iv) : [...prev, iv]
    );
  };

  const parsedCustom = customInput
    .split(/[,，\s]+/)
    .map((s) => s.trim().toUpperCase())
    .filter(Boolean);

  const combinedSymbols = Array.from(
    new Set([...selectedSymbols, ...parsedCustom])
  );
  const plannedAdditions = combinedSymbols.length * selectedIntervals.length;

  const handleSourceSwitch = (nextSource: MarketSource) => {
    setSource(nextSource);
    const nextPresets =
      config?.presets?.[nextSource] ?? DEFAULT_PRESETS[nextSource] ?? [];
    setSelectedSymbols(nextPresets.length > 0 ? [nextPresets[0]] : []);
    setError(null);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (combinedSymbols.length === 0) {
      setError("请至少选择一个或输入一个交易标的");
      return;
    }
    if (selectedIntervals.length === 0) {
      setError("请至少选择一个 K 线周期");
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      await onSubmit({
        source,
        symbols: combinedSymbols,
        intervals: selectedIntervals,
      });
      setCustomInput("");
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "添加市场失败");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-[#090d14]/80 backdrop-blur-xs flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-lg rounded-md bg-[#0f1520] border border-[#1e293b] shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-4 py-3 border-b border-[#1e293b] flex items-center justify-between">
          <div>
            <h2 className="text-sm font-semibold text-[#f1f5f9]">
              添加后台监控市场
            </h2>
            <p className="text-[11px] text-[#64748b] mt-0.5">
              当前已运行{" "}
              <span className="font-mono tabular-nums text-[#f1f5f9]">
                {currentCount}/{maxMarkets}
              </span>{" "}
              个独立市场实例，切换视图不会中断后台运行
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded text-[#64748b] hover:text-[#f1f5f9] hover:bg-[#161f2e] cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="p-4 space-y-4">
          {/* Source Selector */}
          <div>
            <label className="block text-[11px] font-medium text-[#94a3b8] mb-1.5">
              市场数据源
            </label>
            <div className="grid grid-cols-3 gap-2">
              {sources.map(([key, label]) => {
                const active = source === key;
                return (
                  <button
                    key={key}
                    type="button"
                    onClick={() => handleSourceSwitch(key)}
                    className={`py-2 px-3 rounded text-xs font-medium border transition-colors cursor-pointer ${
                      active
                        ? key === "us_stocks"
                          ? "bg-[#38bdf8]/15 text-[#38bdf8] border-[#38bdf8]/50"
                          : "bg-[#f59e0b]/15 text-[#f59e0b] border-[#f59e0b]/50"
                        : "bg-[#090d14] text-[#94a3b8] border-[#1e293b] hover:border-[#334155]"
                    }`}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Preset Symbols */}
          <div>
            <div className="flex items-center justify-between mb-1.5">
              <label className="text-[11px] font-medium text-[#94a3b8]">
                常用标的（可多选）
              </label>
              <button
                type="button"
                onClick={() => setSelectedSymbols([])}
                className="text-[11px] text-[#64748b] hover:text-[#94a3b8] cursor-pointer"
              >
                清空已选
              </button>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {presets.map((sym) => {
                const selected = selectedSymbols.includes(sym);
                return (
                  <button
                    key={sym}
                    type="button"
                    onClick={() => toggleSymbol(sym)}
                    className={`px-2.5 py-1 rounded font-mono text-xs border transition-colors cursor-pointer ${
                      selected
                        ? "bg-[#38bdf8]/15 text-[#38bdf8] border-[#38bdf8]/50"
                        : "bg-[#090d14] text-[#94a3b8] border-[#1e293b] hover:text-[#f1f5f9] hover:border-[#334155]"
                    }`}
                  >
                    {sym}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Custom Symbol Input */}
          <div>
            <label className="block text-[11px] font-medium text-[#94a3b8] mb-1.5">
              自定义代码（多个可用逗号或空格分隔）
            </label>
            <input
              type="text"
              value={customInput}
              onChange={(e) => setCustomInput(e.target.value)}
              placeholder={
                source === "us_stocks"
                  ? "例如: PLTR, COIN, BABA"
                  : "例如: DOGEUSDT, AVAXUSDT"
              }
              className="w-full px-3 py-2 rounded bg-[#090d14] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none text-xs font-mono text-[#f1f5f9] placeholder:text-[#64748b]"
            />
          </div>

          {/* Timeframe Picker */}
          <div>
            <label className="block text-[11px] font-medium text-[#94a3b8] mb-1.5">
              K 线周期
            </label>
            <div className="grid grid-cols-6 gap-1.5">
              {intervals.map((iv) => {
                const selected = selectedIntervals.includes(iv);
                return (
                  <button
                    key={iv}
                    type="button"
                    onClick={() => toggleInterval(iv)}
                    className={`py-1.5 rounded font-mono text-xs border transition-colors cursor-pointer ${
                      selected
                        ? "bg-[#38bdf8]/15 text-[#38bdf8] border-[#38bdf8]/50"
                        : "bg-[#090d14] text-[#94a3b8] border-[#1e293b] hover:text-[#f1f5f9]"
                    }`}
                  >
                    {iv}
                  </button>
                );
              })}
            </div>
          </div>

          {error && (
            <div className="px-3 py-2 rounded bg-[#ef4444]/12 border border-[#ef4444]/30 text-xs text-[#ef4444]">
              {error}
            </div>
          )}

          <div className="pt-2 border-t border-[#1e293b] flex items-center justify-between gap-3">
            <span className="text-[11px] text-[#64748b] font-mono tabular-nums">
              拟新增 {plannedAdditions} 个组合
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={onClose}
                className="px-3 py-1.5 rounded text-xs text-[#94a3b8] hover:text-[#f1f5f9] bg-[#161f2e] border border-[#1e293b] cursor-pointer"
              >
                取消
              </button>
              <button
                type="submit"
                disabled={submitting || plannedAdditions === 0}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded text-xs font-medium bg-[#38bdf8] hover:bg-[#38bdf8]/90 text-[#090d14] disabled:opacity-45 disabled:cursor-not-allowed cursor-pointer"
              >
                {submitting ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Plus className="w-3.5 h-3.5" />
                )}
                <span>确认添加</span>
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}
