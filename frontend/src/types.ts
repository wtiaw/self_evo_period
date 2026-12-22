export type MarketSource = "us_stocks" | "binance_spot" | "binance";

export type MarketInterval = "1m" | "5m" | "15m" | "30m" | "1h" | "4h";

export type CycleName =
  | "极速上涨"
  | "极速下跌"
  | "上涨通道"
  | "下跌通道"
  | "震荡区间";

export type WorkbenchTab = "risk" | "ai" | "pnl" | "cards" | "settings";

export type PnlAccount = "us_stocks" | "binance";

export interface HealthResponse {
  ok: boolean;
  version: string;
  backend: string;
}

export interface PositionInfo {
  side: "buy" | "sell" | string;
  entry: number;
  sl: number;
  tp1: number;
  tp2: number;
  units: number;
  half_closed: boolean;
  unrealized_R: number;
}

export interface PendingOrderInfo {
  kind: "stop" | "limit" | string;
  side: "buy" | "sell" | string;
  entry: number;
  sl: number;
  tp1: number;
  tp2: number;
}

export interface MarketSummary {
  id: string;
  active: boolean;
  source: MarketSource;
  symbol: string;
  interval: MarketInterval;
  high_interval: string;
  price: number | null;
  change_pct: number | null;
  booting: boolean;
  error: string;
  paused: boolean;
  busy: boolean;
  task: string;
  phase: string;
  position: PositionInfo | null;
  pending: PendingOrderInfo | null;
  last_action: string;
  updated_at: number;
}

export interface MarketsResponse {
  ok: boolean;
  active: string;
  max_markets: number;
  added?: number;
  error?: string;
  markets: MarketSummary[];
}

export interface EpisodeInfo {
  id: string;
  cycle: string;
  step: number;
  max_bars: number;
  start_time: number;
}

export interface PlanInfo {
  cycle: string;
  upper: number;
  lower: number;
  upper_band: [number, number];
  lower_band: [number, number];
  reason: string;
  skip: number;
}

export interface StepEvent {
  time: number;
  kind: string;
  action: string;
  side?: string;
  entry?: number | null;
  sl?: number | null;
  tp1?: number | null;
  tp2?: number | null;
  reason: string;
  applied: boolean;
  risk_note?: string;
}

export interface StreamEntry {
  id: number;
  t?: number;
  phase: string;
  reasoning: string;
  content: string;
  done: boolean;
}

export interface MarketDetailResponse {
  ok: boolean;
  id: string;
  source: MarketSource;
  symbol: string;
  interval: MarketInterval;
  high_interval: string;
  tf_sec: number;
  price: number | null;
  change_pct: number | null;
  atr: number | null;
  countdown: number | null;
  booting: boolean;
  error: string;
  paused: boolean;
  busy: boolean;
  task: string;
  phase: string;
  episode: EpisodeInfo | null;
  plan: PlanInfo | null;
  position: PositionInfo | null;
  pending: PendingOrderInfo | null;
  steps: StepEvent[];
  stream_log: StreamEntry[];
  stream_cur: StreamEntry | null;
}

export interface BarPoint {
  time: number;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
  ema20: number | null;
}

export interface FormingBar {
  time: number;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
}

export interface BarsResponse {
  ok: boolean;
  id: string;
  symbol: string;
  interval: MarketInterval;
  high_interval: string;
  bars: BarPoint[];
  forming: FormingBar | null;
  high_bars: BarPoint[];
}

export interface OrderRequest {
  kind: "stop" | "limit";
  side: "buy" | "sell";
  entry: number;
  sl: number;
  tp1: number;
  tp2: number;
}

export interface OrderRiskInfo {
  allowed: boolean;
  bucket: string;
  reason: string;
  sized_notional_usd: number;
  sized_qty: number;
  order_risk_usd: number;
  order_risk_pct: number;
  bucket_used_pct: number;
  projected_leverage: number;
  projected_risk_pct: number;
}

export interface OrderResponse {
  ok: boolean;
  error: string;
  risk?: OrderRiskInfo;
}

export interface SimpleActionResponse {
  ok: boolean;
  error: string;
}

export interface ToggleResponse {
  ok: boolean;
  id: string;
  paused: boolean;
  error?: string;
}

export interface AnalyzeResponse {
  ok: boolean;
  id: string;
  error?: string;
}

export interface PortfolioRiskConfig {
  enabled: boolean;
  total_capital_usd: number;
  us_stock_ratio: number;
  crypto_ratio: number;
  max_total_leverage: number;
  max_crypto_leverage: number;
  max_single_risk_pct: number;
  max_total_risk_pct: number;
  max_single_position_pct?: number;
  min_order_notional_usd: number;
}

export interface BucketStats {
  label: string;
  target_ratio_pct: number;
  limit_usd: number;
  used_usd: number;
  remaining_usd: number;
  used_of_total_pct: number;
  utilization_pct: number;
  risk_usd: number;
  risk_pct: number;
}

export interface PortfolioPositionRow {
  market_id: string;
  source: MarketSource;
  bucket: "us_stocks" | "crypto" | string;
  symbol: string;
  interval: string;
  status: string;
  side: string;
  entry: number;
  sl: number;
  units: number;
  half_closed: boolean;
  notional_usd: number;
  weight_pct: number;
  risk_usd: number;
  risk_pct: number;
}

export interface PortfolioRiskResponse {
  ok: boolean;
  error?: string;
  config: PortfolioRiskConfig;
  total_capital_usd: number;
  max_total_notional_usd: number;
  total_notional_usd: number;
  total_exposure_pct: number;
  effective_leverage: number;
  max_total_leverage: number;
  total_risk_usd: number;
  total_risk_pct: number;
  max_total_risk_pct: number;
  remaining_risk_usd: number;
  cash_reserve_usd: number;
  cash_reserve_pct: number;
  buckets: {
    us_stocks: BucketStats;
    crypto: BucketStats;
  };
  positions: PortfolioPositionRow[];
}

export interface PnlPosition {
  symbol: string;
  interval: string;
  side: string;
  units: number;
  entry: number;
  price: number;
  unrealized_pnl: number;
  locked_pnl: number;
}

export interface PnlTradeRow {
  time: number;
  symbol: string;
  interval: string;
  label: string;
  result_R: number | null;
  pnl: number;
}

export interface PnlResponse {
  ok: boolean;
  account: PnlAccount | string;
  title: string;
  mode: string;
  currency: string;
  currency_symbol: string;
  equity: number;
  initial_capital: number;
  available: number;
  realized_pnl: number;
  unrealized_pnl: number;
  total_pnl: number;
  return_pct: number | null;
  trade_count: number;
  wins: number;
  losses: number;
  flats: number;
  position: PnlPosition | null;
  recent_trades: PnlTradeRow[];
  updated_at: number;
  note: string;
  error: string;
}

export interface CycleSummary {
  cycle: CycleName | string;
  total: number;
  wins: number;
  losses: number;
  other: number;
}

export interface ExperienceCard {
  id: string;
  cycle: string;
  source: string;
  symbol: string;
  interval: string;
  action: string;
  side: string;
  outcome: string;
  r: number | null;
  credit_R: number | null;
  reason: string;
  zone_text: string;
  after: string;
  decision_time: number | null;
}

export interface CardsResponse {
  ok: boolean;
  error?: string;
  cycles: CycleSummary[];
  page: number;
  pages: number;
  cards: ExperienceCard[];
}

export interface StrategyRules {
  atr_mult: number;
  min_tp1_atr: number;
  cards_per_side: number;
  pyramid_add: boolean;
}

export interface ModelConfig {
  base: string;
  model: string;
  key_mask: string;
  has_key: boolean;
}

export interface BinanceBrokerStatus {
  configured: boolean;
  mode: string;
  enabled: boolean;
  base: string;
  symbol: string;
  margin_usdt: number;
  leverage: number;
}

export interface ConfigResponse {
  ok: boolean;
  error?: string;
  sources: [MarketSource, string][];
  presets: Record<string, string[]>;
  intervals: MarketInterval[];
  rules: StrategyRules;
  model: ModelConfig;
  binance_broker: BinanceBrokerStatus;
}

export interface ConfigUpdateRequest {
  rules?: Partial<StrategyRules>;
  model?: {
    base?: string;
    model?: string;
    key?: string;
  };
}
