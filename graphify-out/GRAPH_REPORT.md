# Graph Report - self_evo_period  (2026-12-23)

## Corpus Check
- 34 files · ~32,537 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 11 file(s) not represented in the graph (top: .jsonl 5, (none) 4, .service 1)

## Summary
- 487 nodes · 1151 edges · 19 communities (17 shown, 2 thin omitted)
- Extraction: 99% EXTRACTED · 1% INFERRED · 0% AMBIGUOUS · INFERRED: 16 edges (avg confidence: 0.71)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `7983d11e`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- types.ts
- feeds.rs
- api.rs
- engine.rs
- package.json
- Manager
- App
- compilerOptions
- broker.rs
- self_evo_period
- format.ts
- ChartPanel.tsx
- App.tsx
- BottomDock.tsx
- PnlPanel.tsx
- CardsPanel.tsx
- AiPanel.tsx
- config.rs

## God Nodes (most connected - your core abstractions)
1. `Manager` - 34 edges
2. `MarketState` - 28 edges
3. `AppState` - 27 edges
4. `App()` - 25 edges
5. `Bar` - 23 edges
6. `json()` - 21 edges
7. `compilerOptions` - 17 edges
8. `error()` - 15 edges
9. `formatPrice()` - 14 edges
10. `ChartPanel()` - 14 edges

## Surprising Connections (you probably didn't know these)
- `Manager` --references--> `Card`  [INFERRED]
  src/manager.rs → src/cards.rs
- `App()` --calls--> `RiskPanel()`  [EXTRACTED]
  frontend/src/App.tsx → frontend/src/components/RiskPanel.tsx
- `AddMarketModalProps` --references--> `MarketInterval`  [EXTRACTED]
  frontend/src/components/AddMarketModal.tsx → frontend/src/types.ts
- `WatchlistProps` --references--> `MarketSummary`  [EXTRACTED]
  frontend/src/components/Watchlist.tsx → frontend/src/types.ts
- `AiPanelProps` --references--> `MarketDetailResponse`  [EXTRACTED]
  frontend/src/components/AiPanel.tsx → frontend/src/types.ts

## Import Cycles
- None detected.

## Communities (19 total, 2 thin omitted)

### Community 0 - "types.ts"
Cohesion: 0.09
Nodes (29): api, openMarketStream(), RiskPanelProps, thresholdTextClass(), TopBar(), TopBarProps, AnalyzeResponse, BinanceBrokerStatus (+21 more)

### Community 1 - "feeds.rs"
Cohesion: 0.06
Nodes (45): append_card(), append_card_writes_clean_jsonl_line(), classify_window(), EpisodeCandidate, evaluate_episode(), extract_candidates(), run_cli(), simulate_hold() (+37 more)

### Community 2 - "api.rs"
Cohesion: 0.10
Nodes (33): add_markets(), AddMarket, analyze(), bars(), cancel(), cards_get(), CardsQuery, close() (+25 more)

### Community 3 - "engine.rs"
Cohesion: 0.09
Nodes (24): checkpoint_persists_plan_and_stream_across_restarts(), Episode, MarketCheckpoint, MarketSignal, AutoCancel, AutoClose, AutoOrder, BarClosed (+16 more)

### Community 4 - "package.json"
Cohesion: 0.08
Nodes (30): dependencies, lightweight-charts@4.2.3, lucide-react@^0.475.0, react@^19.0.0, react-dom@^19.0.0, devDependencies, tailwindcss@^4.0.0, @tailwindcss/vite@^4.0.0 (+22 more)

### Community 5 - "Manager"
Cohesion: 0.08
Nodes (14): Manager, next_id(), spawn_signal_coordinator(), bucket_for(), enforces_80_20_bucket_dynamic_slot_and_reverse_exit(), evaluate_order(), geometry_is_enforced(), OrderRequest (+6 more)

### Community 6 - "App"
Cohesion: 0.11
Nodes (5): App(), handleSelectMarket(), handleSwitchInterval(), AddMarketModal(), SettingsPanel()

### Community 7 - "compilerOptions"
Cohesion: 0.11
Nodes (18): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+10 more)

### Community 8 - "broker.rs"
Cohesion: 0.15
Nodes (14): binance_pnl(), binance_qty_respects_broker_cap_and_precision(), compute_binance_order_qty(), hmac_matches_binance_example(), HmacSha256, load_paper(), number(), PaperAccount (+6 more)

### Community 11 - "format.ts"
Cohesion: 0.31
Nodes (10): RiskPanel(), WatchFilter, Watchlist(), formatMoney(), formatPct(), formatPrice(), isCryptoSource(), phaseMeta() (+2 more)

### Community 12 - "ChartPanel.tsx"
Cohesion: 0.15
Nodes (15): apply24hRange(), ChartPanel(), handleResetView(), ChartPanelProps, mergeAndSortBars(), NormalizedBar, QUICK_INTERVALS, SubChartMode (+7 more)

### Community 13 - "App.tsx"
Cohesion: 0.31
Nodes (10): WORKBENCH_TABS, AddMarketModalProps, DEFAULT_INTERVALS, DEFAULT_PRESETS, SettingsPanelProps, ConfigResponse, ConfigUpdateRequest, MarketSource (+2 more)

### Community 14 - "BottomDock.tsx"
Cohesion: 0.24
Nodes (6): BottomDock(), BottomDockProps, DockTab, MarketDetailResponse, OrderRequest, OrderResponse

### Community 15 - "PnlPanel.tsx"
Cohesion: 0.53
Nodes (5): modeLabel(), PnlPanel(), PnlPanelProps, PnlAccount, PnlResponse

### Community 16 - "CardsPanel.tsx"
Cohesion: 0.60
Nodes (4): CardsPanelProps, DEFAULT_CYCLES, CardsResponse, CycleName

### Community 17 - "AiPanel.tsx"
Cohesion: 0.25
Nodes (14): actionBadgeMeta(), AiPanel(), AiPanelProps, calcRrRatio(), cycleBadgeClass(), FormattedAiOutput(), KNOWN_KEYS, parseAiOutput() (+6 more)

### Community 37 - "config.rs"
Cohesion: 0.08
Nodes (20): data_dir(), default_markets(), dirs_from_config(), intervals(), load_json(), ModelConfig, normalize_symbol(), normalizes_symbols_and_reads_bom() (+12 more)

## Knowledge Gaps
- **7 isolated node(s):** `Filled`, `Tp1Partial`, `Closed`, `AutoOrder`, `AutoCancel` (+2 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 140 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Manager` connect `Manager` to `feeds.rs`, `api.rs`, `engine.rs`, `config.rs`?**
  _High betweenness centrality (0.060) - this node is a cross-community bridge._
- **What connects `Filled`, `Tp1Partial`, `Closed` to the rest of the system?**
  _7 weakly-connected nodes found - possible missing edges._
- **Should `types.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.08522727272727272 - nodes in this community are weakly interconnected._
- **Why does `MarketState` connect `engine.rs` to `feeds.rs`, `Manager`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._
- **Should `feeds.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0578386605783866 - nodes in this community are weakly interconnected._
- **Why does `AppState` connect `api.rs` to `Manager`, `config.rs`?**
  _High betweenness centrality (0.040) - this node is a cross-community bridge._
- **Should `api.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.09726775956284153 - nodes in this community are weakly interconnected._