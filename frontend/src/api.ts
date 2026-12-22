import type {
  AnalyzeResponse,
  BarsResponse,
  CardsResponse,
  ConfigResponse,
  ConfigUpdateRequest,
  HealthResponse,
  MarketDetailResponse,
  MarketInterval,
  MarketSource,
  MarketsResponse,
  OrderRequest,
  OrderResponse,
  PnlAccount,
  PnlResponse,
  PortfolioRiskConfig,
  PortfolioRiskResponse,
  SimpleActionResponse,
  StreamEntry,
  ToggleResponse,
} from "./types";

async function requestJson<T>(
  url: string,
  init?: RequestInit
): Promise<T> {
  const res = await fetch(url, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers ?? {}),
    },
  });

  const text = await res.text();
  let parsed: unknown = null;
  if (text) {
    try {
      parsed = JSON.parse(text);
    } catch {
      if (!res.ok) {
        throw new Error(`HTTP ${res.status}: ${text.slice(0, 160)}`);
      }
      throw new Error("服务器返回了无效的 JSON 数据");
    }
  }

  if (!res.ok) {
    const errMsg =
      parsed && typeof parsed === "object" && "error" in parsed && typeof (parsed as { error?: unknown }).error === "string"
        ? (parsed as { error: string }).error
        : `请求失败 (HTTP ${res.status})`;
    throw new Error(errMsg || `HTTP ${res.status}`);
  }

  if (parsed === null) {
    throw new Error("服务器返回空响应");
  }

  return parsed as T;
}

export const api = {
  health(signal?: AbortSignal): Promise<HealthResponse> {
    return requestJson<HealthResponse>("/api/health", { signal });
  },

  getMarkets(signal?: AbortSignal): Promise<MarketsResponse> {
    return requestJson<MarketsResponse>("/api/markets", { signal });
  },

  addMarkets(
    payload:
      | { source: MarketSource; symbol: string; interval: MarketInterval }
      | { source: MarketSource; symbols: string[]; intervals: MarketInterval[] }
  ): Promise<MarketsResponse> {
    return requestJson<MarketsResponse>("/api/markets", {
      method: "POST",
      body: JSON.stringify(payload),
    });
  },

  selectMarket(id: string): Promise<MarketsResponse> {
    return requestJson<MarketsResponse>(
      `/api/markets/${encodeURIComponent(id)}/select`,
      { method: "POST" }
    );
  },

  deleteMarket(id: string): Promise<MarketsResponse> {
    return requestJson<MarketsResponse>(
      `/api/markets/${encodeURIComponent(id)}`,
      { method: "DELETE" }
    );
  },

  toggleMarket(id: string): Promise<ToggleResponse> {
    return requestJson<ToggleResponse>(
      `/api/markets/${encodeURIComponent(id)}/toggle`,
      { method: "POST" }
    );
  },

  analyzeMarket(id: string): Promise<AnalyzeResponse> {
    return requestJson<AnalyzeResponse>(
      `/api/markets/${encodeURIComponent(id)}/analyze`,
      { method: "POST" }
    );
  },

  placeOrder(id: string, payload: OrderRequest): Promise<OrderResponse> {
    return requestJson<OrderResponse>(
      `/api/markets/${encodeURIComponent(id)}/order`,
      {
        method: "POST",
        body: JSON.stringify(payload),
      }
    );
  },

  cancelOrder(id: string): Promise<SimpleActionResponse> {
    return requestJson<SimpleActionResponse>(
      `/api/markets/${encodeURIComponent(id)}/cancel`,
      { method: "POST" }
    );
  },

  closePosition(id: string): Promise<SimpleActionResponse> {
    return requestJson<SimpleActionResponse>(
      `/api/markets/${encodeURIComponent(id)}/close`,
      { method: "POST" }
    );
  },

  getMarketDetail(
    id: string,
    signal?: AbortSignal
  ): Promise<MarketDetailResponse> {
    return requestJson<MarketDetailResponse>(
      `/api/markets/${encodeURIComponent(id)}/detail`,
      { signal }
    );
  },

  getMarketBars(id: string, signal?: AbortSignal): Promise<BarsResponse> {
    return requestJson<BarsResponse>(
      `/api/markets/${encodeURIComponent(id)}/bars`,
      { signal }
    );
  },

  getPortfolioRisk(signal?: AbortSignal): Promise<PortfolioRiskResponse> {
    return requestJson<PortfolioRiskResponse>("/api/portfolio-risk", {
      signal,
    });
  },

  updatePortfolioRisk(
    payload: Partial<PortfolioRiskConfig>
  ): Promise<PortfolioRiskResponse> {
    return requestJson<PortfolioRiskResponse>("/api/portfolio-risk", {
      method: "POST",
      body: JSON.stringify(payload),
    });
  },

  getPnl(
    account: PnlAccount,
    force = false,
    signal?: AbortSignal
  ): Promise<PnlResponse> {
    const q = new URLSearchParams({
      account,
      force: force ? "1" : "0",
    });
    return requestJson<PnlResponse>(`/api/pnl?${q.toString()}`, { signal });
  },

  getCards(
    cycle: string,
    page: number,
    signal?: AbortSignal
  ): Promise<CardsResponse> {
    const q = new URLSearchParams({
      cycle,
      page: String(page),
    });
    return requestJson<CardsResponse>(`/api/cards?${q.toString()}`, { signal });
  },

  getConfig(signal?: AbortSignal): Promise<ConfigResponse> {
    return requestJson<ConfigResponse>("/api/config", { signal });
  },

  updateConfig(payload: ConfigUpdateRequest): Promise<ConfigResponse> {
    return requestJson<ConfigResponse>("/api/config", {
      method: "POST",
      body: JSON.stringify(payload),
    });
  },
};

export function openMarketStream(
  marketId: string,
  onChunk: (chunk: StreamEntry) => void,
  onStatusChange?: (status: "open" | "error") => void
): () => void {
  const es = new EventSource(
    `/api/markets/${encodeURIComponent(marketId)}/stream`
  );

  es.onopen = () => {
    onStatusChange?.("open");
  };

  es.onmessage = (ev) => {
    if (!ev.data) return;
    try {
      const parsed = JSON.parse(ev.data) as StreamEntry;
      onChunk(parsed);
    } catch {
      // Ignore malformed heartbeat/comment lines
    }
  };

  es.onerror = () => {
    onStatusChange?.("error");
  };

  return () => {
    es.close();
  };
}
