import { useEffect, useMemo, useRef, useState } from "react";
import {
  ColorType,
  CrosshairMode,
  LineStyle,
  createChart,
  type CandlestickData,
  type HistogramData,
  type IChartApi,
  type IPriceLine,
  type ISeriesApi,
  type LineData,
  type UTCTimestamp,
} from "lightweight-charts";
import {
  BarChart2,
  CandlestickChart,
  Clock,
  LocateFixed,
  Pause,
  Play,
  Sparkles,
} from "lucide-react";
import type {
  BarPoint,
  BarsResponse,
  FormingBar,
  MarketDetailResponse,
  MarketInterval,
  MarketSummary,
} from "../types";
import {
  formatCountdown,
  formatPct,
  formatPrice,
  sourceBadgeClasses,
  sourceShortLabel,
} from "../utils/format";

const QUICK_INTERVALS: MarketInterval[] = [
  "1m",
  "5m",
  "15m",
  "30m",
  "1h",
  "4h",
];

type SubChartMode = "volume" | "high_tf";

interface ChartPanelProps {
  activeMarket: MarketSummary | null;
  detail: MarketDetailResponse | null;
  barsData: BarsResponse | null;
  barsLoading: boolean;
  onSwitchInterval: (interval: MarketInterval) => Promise<void>;
  onAnalyzeNow: () => Promise<void>;
  onTogglePause: () => Promise<void>;
}

interface NormalizedBar {
  time: number;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
  ema20: number | null;
}

function mergeAndSortBars(
  bars: BarPoint[],
  forming: FormingBar | null
): NormalizedBar[] {
  const byTime = new Map<number, NormalizedBar>();
  for (const b of bars) {
    if (!Number.isFinite(b.time)) continue;
    byTime.set(b.time, {
      time: b.time,
      open: b.open,
      high: b.high,
      low: b.low,
      close: b.close,
      volume: b.volume ?? 0,
      ema20: b.ema20 ?? null,
    });
  }
  if (forming && Number.isFinite(forming.time)) {
    const existing = byTime.get(forming.time);
    byTime.set(forming.time, {
      time: forming.time,
      open: forming.open,
      high: forming.high,
      low: forming.low,
      close: forming.close,
      volume: forming.volume ?? 0,
      ema20: existing?.ema20 ?? null,
    });
  }
  return Array.from(byTime.values()).sort((a, b) => a.time - b.time);
}

const DEFAULT_WINDOW_SEC = 24 * 3600;

function apply24hRange(
  chart: IChartApi,
  bars: ReadonlyArray<{ time: number }>,
  minBars = 24
): void {
  if (bars.length === 0) return;
  const lastTime = bars[bars.length - 1].time;
  const fromTime = lastTime - DEFAULT_WINDOW_SEC;
  let fromIdx = bars.findIndex((b) => b.time >= fromTime);
  if (fromIdx < 0) fromIdx = 0;
  // Keep at least minBars visible if market just reopened after weekend/holiday gap
  const maxFrom = Math.max(0, bars.length - minBars);
  if (fromIdx > maxFrom) fromIdx = maxFrom;
  try {
    chart.timeScale().setVisibleLogicalRange({
      from: fromIdx,
      to: bars.length - 1 + 6,
    });
  } catch {
    chart.timeScale().fitContent();
  }
}

export function ChartPanel({
  activeMarket,
  detail,
  barsData,
  barsLoading,
  onSwitchInterval,
  onAnalyzeNow,
  onTogglePause,
}: ChartPanelProps) {
  const [subMode, setSubMode] = useState<SubChartMode>("volume");
  const [switchingInterval, setSwitchingInterval] = useState<string | null>(
    null
  );
  const [analyzing, setAnalyzing] = useState(false);
  const [toggling, setToggling] = useState(false);
  const [priceFlash, setPriceFlash] = useState<"up" | "down" | null>(null);
  const [liveCountdown, setLiveCountdown] = useState<number | null>(null);
  const [hoverBar, setHoverBar] = useState<NormalizedBar | null>(null);

  const prevPriceRef = useRef<number | null>(null);
  const lastMarketIdRef = useRef<string | null>(null);

  const mainContainerRef = useRef<HTMLDivElement | null>(null);
  const subContainerRef = useRef<HTMLDivElement | null>(null);
  const mainChartRef = useRef<IChartApi | null>(null);
  const subChartRef = useRef<IChartApi | null>(null);
  const mainCandleRef = useRef<ISeriesApi<"Candlestick"> | null>(null);
  const mainEmaRef = useRef<ISeriesApi<"Line"> | null>(null);
  const subVolRef = useRef<ISeriesApi<"Histogram"> | null>(null);
  const subCandleRef = useRef<ISeriesApi<"Candlestick"> | null>(null);
  const subEmaRef = useRef<ISeriesApi<"Line"> | null>(null);
  const priceLinesRef = useRef<IPriceLine[]>([]);
  const barLookupRef = useRef<Map<number, NormalizedBar>>(new Map());
  const subModeRef = useRef<SubChartMode>(subMode);
  subModeRef.current = subMode;

  const livePrice = detail?.price ?? activeMarket?.price ?? null;
  const changePct = detail?.change_pct ?? activeMarket?.change_pct ?? null;
  const atr = detail?.atr ?? null;
  const paused = detail?.paused ?? activeMarket?.paused ?? false;
  const busy = detail?.busy ?? activeMarket?.busy ?? false;

  // Price tick flash
  useEffect(() => {
    if (livePrice === null) {
      prevPriceRef.current = null;
      return;
    }
    const prev = prevPriceRef.current;
    if (prev !== null && prev !== livePrice) {
      setPriceFlash(livePrice > prev ? "up" : "down");
      const t = window.setTimeout(() => setPriceFlash(null), 650);
      prevPriceRef.current = livePrice;
      return () => window.clearTimeout(t);
    }
    prevPriceRef.current = livePrice;
  }, [livePrice, activeMarket?.id]);

  // Smooth local countdown tick
  useEffect(() => {
    setLiveCountdown(detail?.countdown ?? null);
  }, [detail?.countdown, detail?.id]);

  useEffect(() => {
    if (liveCountdown === null) return;
    const timer = window.setInterval(() => {
      setLiveCountdown((c) => (c !== null && c > 0 ? c - 1 : c));
    }, 1000);
    return () => window.clearInterval(timer);
  }, [liveCountdown !== null]);

  const mergedMainBars = useMemo(
    () => mergeAndSortBars(barsData?.bars ?? [], barsData?.forming ?? null),
    [barsData]
  );

  const mergedHighBars = useMemo(
    () => mergeAndSortBars(barsData?.high_bars ?? [], null),
    [barsData]
  );

  // Initialize charts once
  useEffect(() => {
    const mainEl = mainContainerRef.current;
    const subEl = subContainerRef.current;
    if (!mainEl || !subEl) return;

    const commonLayout = {
      background: { type: ColorType.Solid, color: "#090d14" },
      textColor: "#94a3b8",
      fontFamily: '"JetBrains Mono", ui-monospace, monospace',
      fontSize: 11,
    };

    const mainChart = createChart(mainEl, {
      layout: commonLayout,
      grid: {
        vertLines: { color: "#131c2b" },
        horzLines: { color: "#131c2b" },
      },
      crosshair: {
        mode: CrosshairMode.Normal,
        vertLine: { color: "#334155", labelBackgroundColor: "#161f2e" },
        horzLine: { color: "#334155", labelBackgroundColor: "#161f2e" },
      },
      rightPriceScale: {
        borderColor: "#1e293b",
        scaleMargins: { top: 0.08, bottom: 0.08 },
      },
      timeScale: {
        borderColor: "#1e293b",
        timeVisible: true,
        secondsVisible: false,
        rightOffset: 6,
      },
      handleScroll: true,
      handleScale: true,
    });

    const mainCandle = mainChart.addCandlestickSeries({
      upColor: "#10b981",
      downColor: "#ef4444",
      wickUpColor: "#10b981",
      wickDownColor: "#ef4444",
      borderVisible: false,
    });

    const mainEma = mainChart.addLineSeries({
      color: "#a78bfa",
      lineWidth: 2,
      priceLineVisible: false,
      lastValueVisible: false,
      crosshairMarkerVisible: false,
    });

    const subChart = createChart(subEl, {
      layout: commonLayout,
      grid: {
        vertLines: { color: "#131c2b" },
        horzLines: { color: "#131c2b" },
      },
      crosshair: {
        mode: CrosshairMode.Normal,
        vertLine: { color: "#334155", labelBackgroundColor: "#161f2e" },
        horzLine: { color: "#334155", labelBackgroundColor: "#161f2e" },
      },
      rightPriceScale: {
        borderColor: "#1e293b",
        scaleMargins: { top: 0.12, bottom: 0.08 },
      },
      timeScale: {
        borderColor: "#1e293b",
        timeVisible: true,
        secondsVisible: false,
        rightOffset: 6,
      },
    });

    const subVol = subChart.addHistogramSeries({
      priceFormat: { type: "volume" },
      priceLineVisible: false,
      lastValueVisible: false,
    });

    const subCandle = subChart.addCandlestickSeries({
      upColor: "#10b981",
      downColor: "#ef4444",
      wickUpColor: "#10b981",
      wickDownColor: "#ef4444",
      borderVisible: false,
      visible: false,
    });

    const subEma = subChart.addLineSeries({
      color: "#a78bfa",
      lineWidth: 1,
      priceLineVisible: false,
      lastValueVisible: false,
      crosshairMarkerVisible: false,
      visible: false,
    });

    mainChartRef.current = mainChart;
    subChartRef.current = subChart;
    mainCandleRef.current = mainCandle;
    mainEmaRef.current = mainEma;
    subVolRef.current = subVol;
    subCandleRef.current = subCandle;
    subEmaRef.current = subEma;

    let syncing = false;
    mainChart.timeScale().subscribeVisibleLogicalRangeChange((range) => {
      if (syncing || !range || subModeRef.current !== "volume") return;
      syncing = true;
      try {
        subChart.timeScale().setVisibleLogicalRange(range);
      } catch {
        // Ignore before subChart has data
      } finally {
        syncing = false;
      }
    });

    subChart.timeScale().subscribeVisibleLogicalRangeChange((range) => {
      if (syncing || !range || subModeRef.current !== "volume") return;
      syncing = true;
      try {
        mainChart.timeScale().setVisibleLogicalRange(range);
      } catch {
        // Ignore
      } finally {
        syncing = false;
      }
    });

    mainChart.subscribeCrosshairMove((param) => {
      if (!param.time) {
        setHoverBar(null);
        return;
      }
      const ts = Number(param.time);
      const found = barLookupRef.current.get(ts) ?? null;
      setHoverBar(found);
    });

    const resizeObserver = new ResizeObserver(() => {
      if (mainEl.clientWidth > 0 && mainEl.clientHeight > 0) {
        mainChart.applyOptions({
          width: mainEl.clientWidth,
          height: mainEl.clientHeight,
        });
      }
      if (subEl.clientWidth > 0 && subEl.clientHeight > 0) {
        subChart.applyOptions({
          width: subEl.clientWidth,
          height: subEl.clientHeight,
        });
      }
    });

    resizeObserver.observe(mainEl);
    resizeObserver.observe(subEl);

    return () => {
      resizeObserver.disconnect();
      mainChart.remove();
      subChart.remove();
      mainChartRef.current = null;
      subChartRef.current = null;
    };
  }, []);

  // Update main bars & EMA20
  useEffect(() => {
    const candleSeries = mainCandleRef.current;
    const emaSeries = mainEmaRef.current;
    const mainChart = mainChartRef.current;
    if (!candleSeries || !emaSeries || !mainChart) return;

    const lookup = new Map<number, NormalizedBar>();
    const candles: CandlestickData<UTCTimestamp>[] = [];
    const emas: LineData<UTCTimestamp>[] = [];

    for (const b of mergedMainBars) {
      lookup.set(b.time, b);
      const t = b.time as UTCTimestamp;
      candles.push({
        time: t,
        open: b.open,
        high: b.high,
        low: b.low,
        close: b.close,
      });
      if (b.ema20 !== null && Number.isFinite(b.ema20)) {
        emas.push({ time: t, value: b.ema20 });
      }
    }

    barLookupRef.current = lookup;
    candleSeries.setData(candles);
    emaSeries.setData(emas);

    const curKey = activeMarket ? `${activeMarket.id}:${activeMarket.interval}` : null;
    if (curKey && lastMarketIdRef.current !== curKey && candles.length > 0) {
      lastMarketIdRef.current = curKey;
      apply24hRange(mainChart, mergedMainBars);
      if (subModeRef.current === "volume" && subChartRef.current) {
        const range = mainChart.timeScale().getVisibleLogicalRange();
        if (range) {
          try {
            subChartRef.current.timeScale().setVisibleLogicalRange(range);
          } catch {
            // Ignore before subChart has data
          }
        }
      }
    }
  }, [mergedMainBars, activeMarket?.id, activeMarket?.interval]);

  // Update sub-chart series visibility & data
  useEffect(() => {
    const volSeries = subVolRef.current;
    const highCandle = subCandleRef.current;
    const highEma = subEmaRef.current;
    const subChart = subChartRef.current;
    const mainChart = mainChartRef.current;
    if (!volSeries || !highCandle || !highEma || !subChart || !mainChart) return;

    const isVolume = subMode === "volume";
    volSeries.applyOptions({ visible: isVolume });
    highCandle.applyOptions({ visible: !isVolume });
    highEma.applyOptions({ visible: !isVolume });

    if (isVolume) {
      const volData: HistogramData<UTCTimestamp>[] = mergedMainBars.map((b) => ({
        time: b.time as UTCTimestamp,
        value: b.volume,
        color:
          b.close >= b.open
            ? "rgba(16, 185, 129, 0.52)"
            : "rgba(239, 68, 68, 0.52)",
      }));
      volSeries.setData(volData);
      try {
        const range = mainChart.timeScale().getVisibleLogicalRange();
        if (range) subChart.timeScale().setVisibleLogicalRange(range);
      } catch {
        // Ignore
      }
    } else {
      const candles: CandlestickData<UTCTimestamp>[] = [];
      const emas: LineData<UTCTimestamp>[] = [];
      for (const b of mergedHighBars) {
        const t = b.time as UTCTimestamp;
        candles.push({
          time: t,
          open: b.open,
          high: b.high,
          low: b.low,
          close: b.close,
        });
        if (b.ema20 !== null && Number.isFinite(b.ema20)) {
          emas.push({ time: t, value: b.ema20 });
        }
      }
      highCandle.setData(candles);
      highEma.setData(emas);
      if (candles.length > 0) {
        apply24hRange(subChart, mergedHighBars, 20);
      }
    }
  }, [subMode, mergedMainBars, mergedHighBars]);

  // Update AI Plan / Pending / Position PriceLines
  useEffect(() => {
    const candleSeries = mainCandleRef.current;
    if (!candleSeries) return;

    for (const line of priceLinesRef.current) {
      try {
        candleSeries.removePriceLine(line);
      } catch {
        // Ignore
      }
    }
    priceLinesRef.current = [];

    const addLine = (
      price: number | null | undefined,
      title: string,
      color: string,
      lineStyle: LineStyle
    ) => {
      if (price === null || price === undefined || !Number.isFinite(price)) {
        return;
      }
      const line = candleSeries.createPriceLine({
        price,
        color,
        lineWidth: 1,
        lineStyle,
        axisLabelVisible: true,
        title,
      });
      priceLinesRef.current.push(line);
    };

    const plan = detail?.plan;
    if (plan) {
      addLine(plan.upper, "阻力 Upper", "#a78bfa", LineStyle.Dashed);
      addLine(plan.lower, "支撑 Lower", "#a78bfa", LineStyle.Dashed);
    }

    const pending = detail?.pending;
    if (pending) {
      addLine(
        pending.entry,
        `挂单 ${pending.side === "buy" ? "买" : "卖"}`,
        "#f59e0b",
        LineStyle.Dotted
      );
    }

    const pos = detail?.position;
    if (pos) {
      addLine(
        pos.entry,
        `入场 ${pos.side === "buy" ? "多" : "空"}`,
        "#38bdf8",
        LineStyle.Solid
      );
      addLine(pos.sl, "止损 SL", "#ef4444", LineStyle.Dashed);
      addLine(pos.tp1, "TP1", "#10b981", LineStyle.Dashed);
      addLine(pos.tp2, "TP2", "#10b981", LineStyle.Dotted);
    }
  }, [detail?.plan, detail?.pending, detail?.position]);

  const handleIntervalClick = async (iv: MarketInterval) => {
    if (!activeMarket || activeMarket.interval === iv) return;
    setSwitchingInterval(iv);
    try {
      await onSwitchInterval(iv);
    } finally {
      setSwitchingInterval(null);
    }
  };

  const handleAnalyze = async () => {
    setAnalyzing(true);
    try {
      await onAnalyzeNow();
    } finally {
      setAnalyzing(false);
    }
  };

  const handleToggle = async () => {
    setToggling(true);
    try {
      await onTogglePause();
    } finally {
      setToggling(false);
    }
  };

  const handleResetView = () => {
    if (mainChartRef.current && mergedMainBars.length > 0) {
      apply24hRange(mainChartRef.current, mergedMainBars);
      if (subMode === "volume" && subChartRef.current) {
        const range = mainChartRef.current.timeScale().getVisibleLogicalRange();
        if (range) {
          try {
            subChartRef.current.timeScale().setVisibleLogicalRange(range);
          } catch {
            // Ignore
          }
        }
      }
    }
    if (subMode === "high_tf" && subChartRef.current && mergedHighBars.length > 0) {
      apply24hRange(subChartRef.current, mergedHighBars, 20);
    }
  };

  const latestBar =
    mergedMainBars.length > 0
      ? mergedMainBars[mergedMainBars.length - 1]
      : null;
  const legendBar = hoverBar ?? latestBar;
  const highTfLabel =
    barsData?.high_interval ??
    detail?.high_interval ??
    activeMarket?.high_interval ??
    "大周期";

  return (
    <div className="flex-1 min-h-0 flex flex-col bg-[#090d14]">
      {/* Chart Toolbar (44px) */}
      <div className="h-11 shrink-0 bg-[#0f1520] border-b border-[#1e293b] px-3 flex items-center justify-between gap-2 overflow-x-auto select-none">
        {/* Left: Symbol + Price + Change + ATR */}
        <div className="flex items-center gap-2.5 shrink-0">
          {activeMarket ? (
            <>
              <div className="flex items-center gap-1.5">
                <span className="font-mono font-bold text-sm text-[#f1f5f9]">
                  {activeMarket.symbol}
                </span>
                <span
                  className={`px-1.5 py-0.5 rounded text-[10px] font-medium border ${sourceBadgeClasses(
                    activeMarket.source
                  )}`}
                >
                  {sourceShortLabel(activeMarket.source)}
                </span>
              </div>

              <span
                className={`px-1.5 py-0.5 rounded font-mono tabular-nums text-sm font-semibold text-[#f1f5f9] ${
                  priceFlash === "up"
                    ? "tick-flash-up text-[#10b981]"
                    : priceFlash === "down"
                    ? "tick-flash-down text-[#ef4444]"
                    : ""
                }`}
              >
                {formatPrice(livePrice)}
              </span>

              <span
                className={`font-mono tabular-nums text-xs font-medium ${
                  changePct === null
                    ? "text-[#64748b]"
                    : changePct >= 0
                    ? "text-[#10b981]"
                    : "text-[#ef4444]"
                }`}
              >
                {formatPct(changePct, true, 2)}
              </span>

              <div className="hidden xl:flex items-center gap-1 pl-2 border-l border-[#1e293b] text-[11px]">
                <span className="text-[#64748b]">ATR</span>
                <span className="font-mono tabular-nums text-[#94a3b8]">
                  {formatPrice(atr)}
                </span>
              </div>
            </>
          ) : (
            <span className="text-xs text-[#64748b]">未选择市场</span>
          )}
        </div>

        {/* Middle: Timeframe quick buttons + Countdown */}
        <div className="flex items-center gap-2 shrink-0">
          <div className="flex items-center bg-[#090d14] border border-[#1e293b] rounded p-0.5">
            {QUICK_INTERVALS.map((iv) => {
              const isCurrent = activeMarket?.interval === iv;
              const isBusy = switchingInterval === iv;
              return (
                <button
                  key={iv}
                  type="button"
                  disabled={!activeMarket || isBusy}
                  onClick={() => handleIntervalClick(iv)}
                  className={`px-2 py-0.5 rounded font-mono text-[11px] transition-colors cursor-pointer ${
                    isCurrent
                      ? "bg-[#38bdf8]/20 text-[#38bdf8] font-semibold"
                      : "text-[#94a3b8] hover:text-[#f1f5f9]"
                  }`}
                >
                  {iv}
                </button>
              );
            })}
          </div>

          <div
            title="距离当前 K 线收盘倒计时"
            className="flex items-center gap-1 px-2 py-1 rounded bg-[#090d14] border border-[#1e293b] text-[11px] font-mono tabular-nums text-[#94a3b8]"
          >
            <Clock className="w-3 h-3 text-[#64748b]" />
            <span>{formatCountdown(liveCountdown)}</span>
          </div>
        </div>

        {/* Right: Sub-chart toggle, Reset, Analyze, Pause/Resume */}
        <div className="flex items-center gap-1.5 shrink-0">
          <div className="flex items-center bg-[#090d14] border border-[#1e293b] rounded p-0.5">
            <button
              type="button"
              onClick={() => setSubMode("volume")}
              className={`inline-flex items-center gap-1 px-2 py-0.5 rounded text-[11px] cursor-pointer transition-colors ${
                subMode === "volume"
                  ? "bg-[#161f2e] text-[#f1f5f9]"
                  : "text-[#64748b] hover:text-[#94a3b8]"
              }`}
            >
              <BarChart2 className="w-3 h-3" />
              <span>成交量</span>
            </button>
            <button
              type="button"
              onClick={() => setSubMode("high_tf")}
              className={`inline-flex items-center gap-1 px-2 py-0.5 rounded text-[11px] cursor-pointer transition-colors ${
                subMode === "high_tf"
                  ? "bg-[#161f2e] text-[#f1f5f9]"
                  : "text-[#64748b] hover:text-[#94a3b8]"
              }`}
            >
              <CandlestickChart className="w-3 h-3" />
              <span>大周期 ({highTfLabel})</span>
            </button>
          </div>

          <button
            type="button"
            onClick={handleResetView}
            title="回到最新 / 自适应窗口"
            className="inline-flex items-center gap-1 px-2 py-1 rounded text-[11px] bg-[#161f2e] hover:bg-[#1e293b] text-[#94a3b8] hover:text-[#f1f5f9] border border-[#1e293b] cursor-pointer"
          >
            <LocateFixed className="w-3 h-3" />
            <span className="hidden sm:inline">回到最新</span>
          </button>

          <button
            type="button"
            disabled={!activeMarket || analyzing || busy}
            onClick={handleAnalyze}
            className="inline-flex items-center gap-1 px-2.5 py-1 rounded text-[11px] font-medium bg-[#38bdf8]/15 hover:bg-[#38bdf8]/25 text-[#38bdf8] border border-[#38bdf8]/35 disabled:opacity-45 disabled:cursor-not-allowed cursor-pointer"
          >
            <Sparkles className={`w-3 h-3 ${busy || analyzing ? "animate-pulse" : ""}`} />
            <span>{busy || analyzing ? "分析中" : "立即分析"}</span>
          </button>

          <button
            type="button"
            disabled={!activeMarket || toggling}
            onClick={handleToggle}
            className={`inline-flex items-center gap-1 px-2.5 py-1 rounded text-[11px] font-medium border cursor-pointer disabled:opacity-45 ${
              paused
                ? "bg-[#10b981]/15 hover:bg-[#10b981]/25 text-[#10b981] border-[#10b981]/35"
                : "bg-[#161f2e] hover:bg-[#1e293b] text-[#f1f5f9] border-[#1e293b]"
            }`}
          >
            {paused ? (
              <>
                <Play className="w-3 h-3" />
                <span>继续 AI</span>
              </>
            ) : (
              <>
                <Pause className="w-3 h-3" />
                <span>暂停 AI</span>
              </>
            )}
          </button>
        </div>
      </div>

      {/* Main Chart + Sub-chart Container */}
      <div className="relative flex-1 min-h-0 flex flex-col">
        {/* OHLCV + EMA20 Overlay Legend */}
        {legendBar && (
          <div className="pointer-events-none absolute top-2 left-3 z-10 flex flex-wrap items-center gap-x-3 gap-y-1 px-2 py-1 rounded bg-[#090d14]/80 border border-[#1e293b]/80 text-[11px] font-mono tabular-nums">
            <span className="text-[#64748b]">
              O <span className="text-[#f1f5f9]">{formatPrice(legendBar.open)}</span>
            </span>
            <span className="text-[#64748b]">
              H <span className="text-[#10b981]">{formatPrice(legendBar.high)}</span>
            </span>
            <span className="text-[#64748b]">
              L <span className="text-[#ef4444]">{formatPrice(legendBar.low)}</span>
            </span>
            <span className="text-[#64748b]">
              C{" "}
              <span
                className={
                  legendBar.close >= legendBar.open
                    ? "text-[#10b981]"
                    : "text-[#ef4444]"
                }
              >
                {formatPrice(legendBar.close)}
              </span>
            </span>
            <span className="text-[#64748b]">
              EMA20{" "}
              <span className="text-[#a78bfa]">
                {formatPrice(legendBar.ema20)}
              </span>
            </span>
            <span className="text-[#64748b]">
              V{" "}
              <span className="text-[#94a3b8]">
                {legendBar.volume.toLocaleString("en-US", {
                  maximumFractionDigits: 2,
                })}
              </span>
            </span>
          </div>
        )}

        {/* Main Candlestick Canvas */}
        <div ref={mainContainerRef} className="flex-1 min-h-[160px] w-full" />

        {/* Sub-Chart Header Strip + Canvas */}
        <div className="h-[124px] shrink-0 border-t border-[#1e293b] relative flex flex-col">
          <div className="pointer-events-none absolute top-1 left-3 z-10 text-[10px] font-mono text-[#64748b]">
            {subMode === "volume"
              ? `VOLUME (${activeMarket?.interval ?? "--"})`
              : `HIGHER TF (${highTfLabel}) + EMA20`}
          </div>
          <div ref={subContainerRef} className="flex-1 min-h-0 w-full" />
        </div>

        {/* Booting / Empty / Error Overlay */}
        {(detail?.booting || activeMarket?.booting || (mergedMainBars.length === 0 && !barsLoading)) && (
          <div className="pointer-events-none absolute inset-0 z-20 flex items-center justify-center bg-[#090d14]/70">
            <div className="px-4 py-2.5 rounded bg-[#0f1520] border border-[#1e293b] text-xs text-[#94a3b8]">
              {detail?.error || activeMarket?.error
                ? `行情异常：${detail?.error || activeMarket?.error}`
                : detail?.booting || activeMarket?.booting
                ? "正在同步历史 K 线与指标..."
                : "暂无 K 线数据，等待后端推送"}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
