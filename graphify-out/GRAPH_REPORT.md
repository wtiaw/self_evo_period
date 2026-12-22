# Graph Report - self_evo_period  (2026-12-22)

## Corpus Check
- 33 files · ~28,600 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 12 file(s) not represented in the graph (top: .jsonl 5, (none) 4, .sqlite3 1)

## Summary
- 447 nodes · 1028 edges · 19 communities (16 shown, 3 thin omitted)
- Extraction: 99% EXTRACTED · 1% INFERRED · 0% AMBIGUOUS · INFERRED: 15 edges (avg confidence: 0.71)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `24876f96`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- types.ts
- feeds.rs
- api.rs
- engine.rs
- package.json
- broker.rs
- App
- compilerOptions
- Manager
- self_evo_period
- format.ts
- ChartPanel.tsx
- App.tsx
- RiskPanel.tsx
- BottomDock
- net.rs
- AiPanel.tsx
- config.rs

## God Nodes (most connected - your core abstractions)
1. `Manager` - 28 edges
2. `AppState` - 27 edges
3. `MarketState` - 26 edges
4. `App()` - 25 edges
5. `json()` - 21 edges
6. `Bar` - 17 edges
7. `compilerOptions` - 17 edges
8. `error()` - 15 edges
9. `formatPrice()` - 14 edges
10. `ChartPanel()` - 13 edges

## Surprising Connections (you probably didn't know these)
- `Manager` --references--> `Card`  [INFERRED]
  src/manager.rs → src/cards.rs
- `config_post()` --calls--> `save_json()`  [EXTRACTED]
  src/api.rs → src/config.rs
- `App()` --calls--> `AiPanel()`  [EXTRACTED]
  frontend/src/App.tsx → frontend/src/components/AiPanel.tsx
- `AiPanel()` --calls--> `phaseMeta()`  [EXTRACTED]
  frontend/src/components/AiPanel.tsx → frontend/src/utils/format.ts
- `binance_pnl()` --references--> `BinanceConfig`  [INFERRED]
  src/broker.rs → src/config.rs

## Import Cycles
- None detected.

## Communities (19 total, 3 thin omitted)

### Community 0 - "types.ts"
Cohesion: 0.09
Nodes (28): api, openMarketStream(), AiPanelProps, BottomDockProps, DockTab, AnalyzeResponse, BinanceBrokerStatus, BucketStats (+20 more)

### Community 1 - "feeds.rs"
Cohesion: 0.12
Nodes (22): MarketSpec, FeedSnapshot, fetch(), fetch_binance(), fetch_one(), fetch_yahoo(), high_interval(), high_timeframe_mapping_is_deterministic() (+14 more)

### Community 2 - "api.rs"
Cohesion: 0.11
Nodes (31): add_markets(), AddMarket, analyze(), bars(), cancel(), cards_get(), CardsQuery, close() (+23 more)

### Community 3 - "engine.rs"
Cohesion: 0.11
Nodes (11): Episode, MarketState, now(), now_millis(), Pending, Plan, Position, run_market() (+3 more)

### Community 4 - "package.json"
Cohesion: 0.08
Nodes (30): dependencies, lightweight-charts@4.2.3, lucide-react@^0.475.0, react@^19.0.0, react-dom@^19.0.0, devDependencies, tailwindcss@^4.0.0, @tailwindcss/vite@^4.0.0 (+22 more)

### Community 5 - "broker.rs"
Cohesion: 0.16
Nodes (13): binance_pnl(), binance_qty_respects_broker_cap_and_precision(), compute_binance_order_qty(), hmac_matches_binance_example(), HmacSha256, load_paper(), number(), PaperAccount (+5 more)

### Community 6 - "App"
Cohesion: 0.11
Nodes (4): App(), handleSelectMarket(), handleSwitchInterval(), AddMarketModal()

### Community 7 - "compilerOptions"
Cohesion: 0.11
Nodes (18): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+10 more)

### Community 8 - "Manager"
Cohesion: 0.09
Nodes (13): Manager, next_id(), bucket_for(), enforces_80_20_bucket_and_allows_reverse_exit(), evaluate_order(), geometry_is_enforced(), OrderEval, OrderRequest (+5 more)

### Community 11 - "format.ts"
Cohesion: 0.24
Nodes (11): CardsPanel(), CardsPanelProps, DEFAULT_CYCLES, WatchFilter, Watchlist(), CardsResponse, CycleName, isCryptoSource() (+3 more)

### Community 12 - "ChartPanel.tsx"
Cohesion: 0.15
Nodes (12): ChartPanel(), ChartPanelProps, mergeAndSortBars(), NormalizedBar, QUICK_INTERVALS, SubChartMode, WatchlistProps, BarPoint (+4 more)

### Community 13 - "App.tsx"
Cohesion: 0.21
Nodes (13): WORKBENCH_TABS, AddMarketModalProps, DEFAULT_INTERVALS, DEFAULT_PRESETS, SettingsPanel(), SettingsPanelProps, ConfigResponse, ConfigUpdateRequest (+5 more)

### Community 14 - "RiskPanel.tsx"
Cohesion: 0.27
Nodes (10): RiskPanel(), RiskPanelProps, thresholdTextClass(), TopBar(), TopBarProps, HealthResponse, PortfolioRiskConfig, PortfolioRiskResponse (+2 more)

### Community 16 - "net.rs"
Cohesion: 0.16
Nodes (10): build_prompt(), decide(), extract_json(), format_reqwest_error(), detect_windows_proxy(), ipv6_no_proxy_is_safe_and_client_builds(), llm_client(), no_proxy_host() (+2 more)

### Community 17 - "AiPanel.tsx"
Cohesion: 0.22
Nodes (17): actionBadgeMeta(), AiPanel(), calcRrRatio(), cycleBadgeClass(), FormattedAiOutput(), KNOWN_KEYS, parseAiOutput(), ParsedAiDecision (+9 more)

### Community 37 - "config.rs"
Cohesion: 0.06
Nodes (27): accepts_credit_r_variants_and_counts_wins_losses(), Card, CycleSummary, IfEmpty, load_cards(), normalize(), prompt_examples(), String (+19 more)

## Knowledge Gaps
- **1 isolated node(s):** `self_evo_period`
  These have ≤1 connection - possible missing edges. (Counts symbols only; 130 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Manager` connect `Manager` to `api.rs`, `engine.rs`, `broker.rs`, `net.rs`, `config.rs`?**
  _High betweenness centrality (0.058) - this node is a cross-community bridge._
- **What connects `self_evo_period` to the rest of the system?**
  _1 weakly-connected nodes found - possible missing edges._
- **Should `types.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.09274193548387097 - nodes in this community are weakly interconnected._
- **Why does `AppState` connect `api.rs` to `Manager`, `config.rs`?**
  _High betweenness centrality (0.046) - this node is a cross-community bridge._
- **Should `feeds.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12299465240641712 - nodes in this community are weakly interconnected._
- **Why does `MarketState` connect `engine.rs` to `feeds.rs`, `Manager`?**
  _High betweenness centrality (0.045) - this node is a cross-community bridge._
- **Should `api.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.11038961038961038 - nodes in this community are weakly interconnected._