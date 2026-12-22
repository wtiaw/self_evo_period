# Graph Report - self_evo_period  (2026-12-23)

## Corpus Check
- 34 files · ~32,141 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 11 file(s) not represented in the graph (top: .jsonl 5, (none) 4, .service 1)

## Summary
- 485 nodes · 1153 edges · 18 communities (16 shown, 2 thin omitted)
- Extraction: 99% EXTRACTED · 1% INFERRED · 0% AMBIGUOUS · INFERRED: 16 edges (avg confidence: 0.72)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `df965c5d`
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
- risk.rs
- self_evo_period
- format.ts
- ChartPanel.tsx
- App.tsx
- RiskPanel.tsx
- cards.rs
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
- `run_cli()` --calls--> `load_seed_prompt()`  [EXTRACTED]
  src/card_gen.rs → src/cards.rs
- `main()` --calls--> `run_cli()`  [EXTRACTED]
  src/main.rs → src/card_gen.rs
- `extract_candidates()` --references--> `MarketSpec`  [EXTRACTED]
  src/card_gen.rs → src/config.rs
- `ChartPanelProps` --references--> `MarketDetailResponse`  [EXTRACTED]
  frontend/src/components/ChartPanel.tsx → frontend/src/types.ts

## Import Cycles
- None detected.

## Communities (18 total, 2 thin omitted)

### Community 0 - "types.ts"
Cohesion: 0.09
Nodes (28): api, AiPanelProps, BottomDockProps, DockTab, AnalyzeResponse, BinanceBrokerStatus, BucketStats, CycleSummary (+20 more)

### Community 1 - "feeds.rs"
Cohesion: 0.08
Nodes (31): append_card(), append_card_writes_clean_jsonl_line(), classify_window(), EpisodeCandidate, evaluate_episode(), extract_candidates(), simulate_hold(), simulate_order() (+23 more)

### Community 2 - "api.rs"
Cohesion: 0.10
Nodes (33): add_markets(), AddMarket, analyze(), bars(), cancel(), cards_get(), CardsQuery, close() (+25 more)

### Community 3 - "engine.rs"
Cohesion: 0.10
Nodes (24): MarketSpec, checkpoint_persists_plan_and_stream_across_restarts(), Episode, MarketCheckpoint, MarketSignal, AutoCancel, AutoClose, AutoOrder (+16 more)

### Community 4 - "package.json"
Cohesion: 0.08
Nodes (30): dependencies, lightweight-charts@4.2.3, lucide-react@^0.475.0, react@^19.0.0, react-dom@^19.0.0, devDependencies, tailwindcss@^4.0.0, @tailwindcss/vite@^4.0.0 (+22 more)

### Community 5 - "Manager"
Cohesion: 0.07
Nodes (17): binance_pnl(), binance_qty_respects_broker_cap_and_precision(), compute_binance_order_qty(), hmac_matches_binance_example(), HmacSha256, load_paper(), number(), PaperAccount (+9 more)

### Community 6 - "App"
Cohesion: 0.12
Nodes (5): openMarketStream(), App(), handleSelectMarket(), handleSwitchInterval(), BottomDock()

### Community 7 - "compilerOptions"
Cohesion: 0.11
Nodes (18): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+10 more)

### Community 8 - "risk.rs"
Cohesion: 0.09
Nodes (19): atr(), ema(), ema_and_atr_are_stable(), filter_yahoo_stub(), forming_is_separate_from_closed(), split_closed_forming(), with_ema(), yahoo_filter_removes_closing_stub() (+11 more)

### Community 11 - "format.ts"
Cohesion: 0.23
Nodes (15): modeLabel(), PnlPanel(), PnlPanelProps, RiskPanel(), WatchFilter, Watchlist(), PnlAccount, PnlResponse (+7 more)

### Community 12 - "ChartPanel.tsx"
Cohesion: 0.15
Nodes (14): apply24hRange(), ChartPanel(), handleResetView(), ChartPanelProps, mergeAndSortBars(), NormalizedBar, QUICK_INTERVALS, SubChartMode (+6 more)

### Community 13 - "App.tsx"
Cohesion: 0.14
Nodes (13): WORKBENCH_TABS, AddMarketModal(), AddMarketModalProps, DEFAULT_INTERVALS, DEFAULT_PRESETS, SettingsPanel(), SettingsPanelProps, ConfigResponse (+5 more)

### Community 14 - "RiskPanel.tsx"
Cohesion: 0.36
Nodes (7): RiskPanelProps, thresholdTextClass(), TopBar(), TopBarProps, HealthResponse, PortfolioRiskConfig, PortfolioRiskResponse

### Community 15 - "cards.rs"
Cohesion: 0.23
Nodes (11): run_cli(), accepts_credit_r_variants_and_counts_wins_losses(), Card, CycleSummary, IfEmpty, load_cards(), load_seed_prompt(), normalize() (+3 more)

### Community 17 - "AiPanel.tsx"
Cohesion: 0.21
Nodes (16): actionBadgeMeta(), AiPanel(), calcRrRatio(), cycleBadgeClass(), FormattedAiOutput(), KNOWN_KEYS, parseAiOutput(), ParsedAiDecision (+8 more)

### Community 37 - "config.rs"
Cohesion: 0.11
Nodes (14): data_dir(), default_markets(), dirs_from_config(), intervals(), load_json(), ModelConfig, normalize_symbol(), normalizes_symbols_and_reads_bom() (+6 more)

## Knowledge Gaps
- **7 isolated node(s):** `self_evo_period`, `AutoCancel`, `AutoClose`, `AutoOrder`, `Closed` (+2 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 139 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Manager` connect `Manager` to `feeds.rs`, `api.rs`, `engine.rs`, `risk.rs`, `cards.rs`, `config.rs`?**
  _High betweenness centrality (0.060) - this node is a cross-community bridge._
- **What connects `self_evo_period`, `AutoCancel`, `AutoClose` to the rest of the system?**
  _7 weakly-connected nodes found - possible missing edges._
- **Should `types.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.09274193548387097 - nodes in this community are weakly interconnected._
- **Why does `AppState` connect `api.rs` to `feeds.rs`, `Manager`, `config.rs`?**
  _High betweenness centrality (0.040) - this node is a cross-community bridge._
- **Should `feeds.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07609427609427609 - nodes in this community are weakly interconnected._
- **Why does `MarketState` connect `engine.rs` to `feeds.rs`, `Manager`, `risk.rs`?**
  _High betweenness centrality (0.040) - this node is a cross-community bridge._
- **Should `api.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.09518773135906927 - nodes in this community are weakly interconnected._