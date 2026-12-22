import { useCallback, useEffect, useRef, useState } from "react";
import {
  Brain,
  Layers,
  Settings,
  ShieldAlert,
  TrendingUp,
} from "lucide-react";
import { api, openMarketStream } from "./api";
import { AddMarketModal } from "./components/AddMarketModal";
import { AiPanel } from "./components/AiPanel";
import { BottomDock } from "./components/BottomDock";
import { CardsPanel } from "./components/CardsPanel";
import { ChartPanel } from "./components/ChartPanel";
import { PnlPanel } from "./components/PnlPanel";
import { RiskPanel } from "./components/RiskPanel";
import { SettingsPanel } from "./components/SettingsPanel";
import { TopBar } from "./components/TopBar";
import { Watchlist } from "./components/Watchlist";
import type {
  BarsResponse,
  CardsResponse,
  ConfigResponse,
  ConfigUpdateRequest,
  CycleName,
  HealthResponse,
  MarketDetailResponse,
  MarketInterval,
  MarketSource,
  MarketSummary,
  OrderRequest,
  PnlAccount,
  PnlResponse,
  PortfolioRiskConfig,
  PortfolioRiskResponse,
  StreamEntry,
  WorkbenchTab,
} from "./types";
import { isCryptoSource } from "./utils/format";

const WORKBENCH_TABS: {
  id: WorkbenchTab;
  label: string;
  icon: typeof ShieldAlert;
}[] = [
  { id: "risk", label: "80/20 风控", icon: ShieldAlert },
  { id: "ai", label: "AI 推演", icon: Brain },
  { id: "pnl", label: "统一收益", icon: TrendingUp },
  { id: "cards", label: "经验卡", icon: Layers },
  { id: "settings", label: "设置", icon: Settings },
];

export function App() {
  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [serverOnline, setServerOnline] = useState(false);

  const [markets, setMarkets] = useState<MarketSummary[]>([]);
  const [activeMarketId, setActiveMarketId] = useState("");
  const [maxMarkets, setMaxMarkets] = useState(12);

  const [detail, setDetail] = useState<MarketDetailResponse | null>(null);
  const [barsData, setBarsData] = useState<BarsResponse | null>(null);
  const [barsLoading, setBarsLoading] = useState(false);

  const [liveStream, setLiveStream] = useState<StreamEntry | null>(null);
  const [streamStatus, setStreamStatus] = useState<
    "connecting" | "open" | "error"
  >("connecting");

  const [risk, setRisk] = useState<PortfolioRiskResponse | null>(null);
  const [riskLoading, setRiskLoading] = useState(false);

  const [pnlAccount, setPnlAccount] = useState<PnlAccount>("us_stocks");
  const [pnl, setPnl] = useState<PnlResponse | null>(null);
  const [pnlLoading, setPnlLoading] = useState(false);

  const [cardsCycle, setCardsCycle] = useState<CycleName>("极速上涨");
  const [cardsPage, setCardsPage] = useState(1);
  const [cardsData, setCardsData] = useState<CardsResponse | null>(null);
  const [cardsLoading, setCardsLoading] = useState(false);

  const [config, setConfig] = useState<ConfigResponse | null>(null);

  const [workbenchTab, setWorkbenchTab] = useState<WorkbenchTab>("risk");
  const [leftCollapsed, setLeftCollapsed] = useState(false);
  const [rightCollapsed, setRightCollapsed] = useState(false);
  const [addModalOpen, setAddModalOpen] = useState(false);

  const activeIdRef = useRef(activeMarketId);
  activeIdRef.current = activeMarketId;
  const lastAssetClassRef = useRef<PnlAccount | null>(null);

  const activeMarket =
    markets.find((m) => m.id === activeMarketId) ?? markets[0] ?? null;

  // Auto-default PnL account switcher when active market flips between US stocks & crypto
  useEffect(() => {
    if (!activeMarket) return;
    const nextClass: PnlAccount = isCryptoSource(activeMarket.source)
      ? "binance"
      : "us_stocks";
    if (lastAssetClassRef.current !== nextClass) {
      lastAssetClassRef.current = nextClass;
      setPnlAccount(nextClass);
    }
  }, [activeMarket?.id, activeMarket?.source]);

  // Poll /api/health
  useEffect(() => {
    let mounted = true;
    const checkHealth = async () => {
      try {
        const res = await api.health();
        if (!mounted) return;
        setHealth(res);
        setServerOnline(Boolean(res.ok));
      } catch {
        if (!mounted) return;
        setServerOnline(false);
      }
    };
    void checkHealth();
    const timer = window.setInterval(checkHealth, 5000);
    return () => {
      mounted = false;
      window.clearInterval(timer);
    };
  }, []);

  // Load initial config
  useEffect(() => {
    const controller = new AbortController();
    api
      .getConfig(controller.signal)
      .then((res) => {
        if (!controller.signal.aborted) setConfig(res);
      })
      .catch(() => {});
    return () => controller.abort();
  }, []);

  // Poll /api/markets
  const refreshMarkets = useCallback(async (signal?: AbortSignal) => {
    try {
      const res = await api.getMarkets(signal);
      if (signal?.aborted) return;
      setMarkets(res.markets ?? []);
      setMaxMarkets(res.max_markets || 12);
      setActiveMarketId((prev) => {
        if (res.active && res.markets.some((m) => m.id === res.active)) {
          return res.active;
        }
        if (prev && res.markets.some((m) => m.id === prev)) {
          return prev;
        }
        return res.markets[0]?.id ?? "";
      });
    } catch {
      // Handled gracefully by health dot
    }
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    void refreshMarkets(controller.signal);
    const timer = window.setInterval(() => {
      void refreshMarkets();
    }, 2000);
    return () => {
      controller.abort();
      window.clearInterval(timer);
    };
  }, [refreshMarkets]);

  // Poll /api/portfolio-risk
  const refreshRisk = useCallback(async (signal?: AbortSignal) => {
    try {
      const res = await api.getPortfolioRisk(signal);
      if (!signal?.aborted) setRisk(res);
    } catch {
      // Ignore transient poll errors
    } finally {
      if (!signal?.aborted) setRiskLoading(false);
    }
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    setRiskLoading(true);
    void refreshRisk(controller.signal);
    const timer = window.setInterval(() => {
      void refreshRisk();
    }, 3000);
    return () => {
      controller.abort();
      window.clearInterval(timer);
    };
  }, [refreshRisk]);

  // Active market detail + bars + abort stale fetches on switch
  useEffect(() => {
    if (!activeMarketId) {
      setDetail(null);
      setBarsData(null);
      return;
    }

    const controller = new AbortController();
    const targetId = activeMarketId;
    setDetail(null);
    setBarsData(null);
    setBarsLoading(true);

    const loadDetail = async () => {
      try {
        const d = await api.getMarketDetail(targetId, controller.signal);
        if (!controller.signal.aborted && activeIdRef.current === targetId) {
          setDetail(d);
        }
      } catch {
        // Ignore aborted/transient
      }
    };

    const loadBars = async () => {
      try {
        const b = await api.getMarketBars(targetId, controller.signal);
        if (!controller.signal.aborted && activeIdRef.current === targetId) {
          setBarsData(b);
          setBarsLoading(false);
        }
      } catch {
        if (!controller.signal.aborted && activeIdRef.current === targetId) {
          setBarsLoading(false);
        }
      }
    };

    void loadDetail();
    void loadBars();

    const detailTimer = window.setInterval(() => void loadDetail(), 2000);
    const barsTimer = window.setInterval(() => void loadBars(), 4000);

    return () => {
      controller.abort();
      window.clearInterval(detailTimer);
      window.clearInterval(barsTimer);
    };
  }, [activeMarketId]);

  // SSE Stream per activeMarketId (closes old EventSource cleanly on switch)
  useEffect(() => {
    if (!activeMarketId) {
      setLiveStream(null);
      return;
    }
    const targetId = activeMarketId;
    setLiveStream(null);
    setStreamStatus("connecting");

    const close = openMarketStream(
      targetId,
      (chunk) => {
        if (activeIdRef.current !== targetId) return;
        setLiveStream(chunk);
      },
      (status) => {
        if (activeIdRef.current !== targetId) return;
        setStreamStatus(status);
      }
    );

    return () => {
      close();
    };
  }, [activeMarketId]);

  // Fetch PnL when tab is pnl or account changes
  const refreshPnl = useCallback(
    async (force = false, signal?: AbortSignal) => {
      setPnlLoading(true);
      try {
        const res = await api.getPnl(pnlAccount, force, signal);
        if (!signal?.aborted) setPnl(res);
      } catch {
        // Keep last state
      } finally {
        if (!signal?.aborted) setPnlLoading(false);
      }
    },
    [pnlAccount]
  );

  useEffect(() => {
    if (workbenchTab !== "pnl") return;
    const controller = new AbortController();
    void refreshPnl(false, controller.signal);
    const timer = window.setInterval(() => void refreshPnl(false), 6000);
    return () => {
      controller.abort();
      window.clearInterval(timer);
    };
  }, [workbenchTab, refreshPnl]);

  // Fetch Experience Cards when tab is cards or filter changes
  useEffect(() => {
    if (workbenchTab !== "cards") return;
    const controller = new AbortController();
    setCardsLoading(true);
    api
      .getCards(cardsCycle, cardsPage, controller.signal)
      .then((res) => {
        if (!controller.signal.aborted) setCardsData(res);
      })
      .catch(() => {})
      .finally(() => {
        if (!controller.signal.aborted) setCardsLoading(false);
      });
    return () => controller.abort();
  }, [workbenchTab, cardsCycle, cardsPage]);

  // Refresh config when entering settings tab
  useEffect(() => {
    if (workbenchTab !== "settings") return;
    const controller = new AbortController();
    api
      .getConfig(controller.signal)
      .then((res) => {
        if (!controller.signal.aborted) setConfig(res);
      })
      .catch(() => {});
    return () => controller.abort();
  }, [workbenchTab]);

  // Actions
  const handleSelectMarket = async (id: string) => {
    if (id === activeMarketId) return;
    setActiveMarketId(id);
    try {
      const res = await api.selectMarket(id);
      setMarkets(res.markets ?? []);
    } catch {
      void refreshMarkets();
    }
  };

  const handleToggleMarket = async (id: string) => {
    try {
      const res = await api.toggleMarket(id);
      setMarkets((prev) =>
        prev.map((m) => (m.id === id ? { ...m, paused: res.paused } : m))
      );
      if (id === activeMarketId) {
        setDetail((prev) => (prev ? { ...prev, paused: res.paused } : prev));
      }
    } catch {
      void refreshMarkets();
    }
  };

  const handleDeleteMarket = async (id: string) => {
    try {
      const res = await api.deleteMarket(id);
      setMarkets(res.markets ?? []);
      if (res.active) setActiveMarketId(res.active);
      void refreshRisk();
    } catch {
      void refreshMarkets();
    }
  };

  const handleAddMarkets = async (payload: {
    source: MarketSource;
    symbols: string[];
    intervals: MarketInterval[];
  }) => {
    const res = await api.addMarkets(payload);
    if (!res.ok) {
      throw new Error(res.error || "添加市场失败");
    }
    setMarkets(res.markets ?? []);
    if (res.active) setActiveMarketId(res.active);
  };

  const handleSwitchInterval = async (interval: MarketInterval) => {
    if (!activeMarket) return;
    const existing = markets.find(
      (m) =>
        m.source === activeMarket.source &&
        m.symbol === activeMarket.symbol &&
        m.interval === interval
    );
    if (existing) {
      await handleSelectMarket(existing.id);
      return;
    }
    const added = await api.addMarkets({
      source: activeMarket.source,
      symbol: activeMarket.symbol,
      interval,
    });
    setMarkets(added.markets ?? []);
    const created = (added.markets ?? []).find(
      (m) =>
        m.source === activeMarket.source &&
        m.symbol === activeMarket.symbol &&
        m.interval === interval
    );
    if (created) {
      await handleSelectMarket(created.id);
    }
  };

  const handleAnalyzeNow = async () => {
    if (!activeMarketId) return;
    await api.analyzeMarket(activeMarketId);
    void refreshMarkets();
  };

  const handlePlaceOrder = async (payload: OrderRequest) => {
    const res = await api.placeOrder(activeMarketId, payload);
    void refreshMarkets();
    void refreshRisk();
    return res;
  };

  const handleCancelOrder = async () => {
    const res = await api.cancelOrder(activeMarketId);
    void refreshMarkets();
    void refreshRisk();
    return res;
  };

  const handleClosePosition = async () => {
    const res = await api.closePosition(activeMarketId);
    void refreshMarkets();
    void refreshRisk();
    return res;
  };

  const handleSaveRiskConfig = async (
    payload: Partial<PortfolioRiskConfig>
  ) => {
    const res = await api.updatePortfolioRisk(payload);
    setRisk(res);
    return res;
  };

  const handleSaveAppConfig = async (payload: ConfigUpdateRequest) => {
    const res = await api.updateConfig(payload);
    setConfig(res);
    return res;
  };

  return (
    <div className="h-screen w-screen overflow-hidden bg-[#090d14] text-[#f1f5f9] flex flex-col">
      <TopBar
        health={health}
        serverOnline={serverOnline}
        marketsCount={markets.length}
        maxMarkets={maxMarkets}
        risk={risk}
        onJumpToRisk={() => {
          setWorkbenchTab("risk");
          setRightCollapsed(false);
        }}
        leftCollapsed={leftCollapsed}
        onToggleLeft={() => setLeftCollapsed((c) => !c)}
        rightCollapsed={rightCollapsed}
        onToggleRight={() => setRightCollapsed((c) => !c)}
      />

      <div className="flex-1 min-h-0 flex relative overflow-hidden">
        {/* Left Watchlist */}
        {!leftCollapsed && (
          <div className="fixed inset-y-12 left-0 z-30 lg:static lg:z-auto h-[calc(100vh-48px)] lg:h-full shadow-2xl lg:shadow-none">
            <Watchlist
              markets={markets}
              activeMarketId={activeMarketId}
              maxMarkets={maxMarkets}
              onSelectMarket={handleSelectMarket}
              onToggleMarket={handleToggleMarket}
              onDeleteMarket={handleDeleteMarket}
              onOpenAddModal={() => setAddModalOpen(true)}
              onCollapse={() => setLeftCollapsed(true)}
            />
          </div>
        )}

        {/* Center Stage: Chart + Bottom Dock */}
        <main className="flex-1 min-w-0 min-h-0 flex flex-col">
          <ChartPanel
            activeMarket={activeMarket}
            detail={detail}
            barsData={barsData}
            barsLoading={barsLoading}
            onSwitchInterval={handleSwitchInterval}
            onAnalyzeNow={handleAnalyzeNow}
            onTogglePause={() => handleToggleMarket(activeMarketId)}
          />
          <BottomDock
            detail={detail}
            activeMarketId={activeMarketId}
            onPlaceOrder={handlePlaceOrder}
            onCancelOrder={handleCancelOrder}
            onClosePosition={handleClosePosition}
          />
        </main>

        {/* Right Workbench (392px, 5 tabs) */}
        {!rightCollapsed && (
          <aside className="fixed inset-y-12 right-0 z-30 lg:static lg:z-auto w-[392px] max-w-[94vw] h-[calc(100vh-48px)] lg:h-full shrink-0 bg-[#0f1520] border-l border-[#1e293b] flex flex-col shadow-2xl lg:shadow-none">
            {/* 5 Clean Tabs */}
            <div className="h-11 shrink-0 px-1.5 border-b border-[#1e293b] grid grid-cols-5 gap-1 items-center select-none">
              {WORKBENCH_TABS.map(({ id, label, icon: Icon }) => {
                const active = workbenchTab === id;
                return (
                  <button
                    key={id}
                    type="button"
                    onClick={() => setWorkbenchTab(id)}
                    className={`h-8 px-1 rounded flex items-center justify-center gap-1 text-[11px] font-medium transition-colors cursor-pointer ${
                      active
                        ? "bg-[#161f2e] text-[#38bdf8] border border-[#38bdf8]/40"
                        : "text-[#94a3b8] hover:text-[#f1f5f9] border border-transparent"
                    }`}
                  >
                    <Icon className="w-3 h-3 shrink-0" />
                    <span className="truncate">{label}</span>
                  </button>
                );
              })}
            </div>

            {/* Workbench Scrollable Body */}
            <div className="flex-1 min-h-0 overflow-y-auto">
              {workbenchTab === "risk" && (
                <RiskPanel
                  risk={risk}
                  loading={riskLoading}
                  onSaveConfig={handleSaveRiskConfig}
                  onSelectMarket={handleSelectMarket}
                />
              )}
              {workbenchTab === "ai" && (
                <AiPanel
                  detail={detail}
                  liveStream={liveStream}
                  streamStatus={streamStatus}
                />
              )}
              {workbenchTab === "pnl" && (
                <PnlPanel
                  account={pnlAccount}
                  onChangeAccount={(acc) => {
                    if (acc !== pnlAccount) {
                      setPnl(null);
                      setPnlAccount(acc);
                    }
                  }}
                  pnl={pnl}
                  loading={pnlLoading}
                  onRefresh={() => void refreshPnl(true)}
                />
              )}
              {workbenchTab === "cards" && (
                <CardsPanel
                  cycle={cardsCycle}
                  page={cardsPage}
                  data={cardsData}
                  loading={cardsLoading}
                  onSelectCycle={(c) => {
                    setCardsCycle(c);
                    setCardsPage(1);
                  }}
                  onChangePage={(p) => setCardsPage(p)}
                />
              )}
              {workbenchTab === "settings" && (
                <SettingsPanel
                  config={config}
                  onSaveConfig={handleSaveAppConfig}
                />
              )}
            </div>
          </aside>
        )}
      </div>

      <AddMarketModal
        open={addModalOpen}
        config={config}
        currentCount={markets.length}
        maxMarkets={maxMarkets}
        onClose={() => setAddModalOpen(false)}
        onSubmit={handleAddMarkets}
      />
    </div>
  );
}

export default App;
