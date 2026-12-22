# Self-Evolving Trader (Rust + React Pro Terminal)

高性能 **Rust (Axum + Tokio)** 量化交易后端与 **React + TypeScript + Tailwind + TradingView Lightweight Charts** 专业深色交易终端。支持多市场后台独立并发运行（美股 + 加密币安现货/合约）、**美股 80% / 加密 20% 资产配比与总杠杆/总止损风险硬风控**、OpenAI 兼容模型实时价格行为推演（复用 `knowledge/seed` 与 `knowledge/cards` 经验卡库），以及美股 USD 模拟盘与币安合约模拟盘统一收益看板。

## 核心架构

- **Rust 后端**（[Cargo.toml](Cargo.toml)、[src/](src/)）：
  - [src/main.rs](src/main.rs) / [src/api.rs](src/api.rs)：Axum 异步服务（默认仅监听 `127.0.0.1:8777`，非本机监听需显式设置 `TRADER_ALLOW_REMOTE=1`），托管 `frontend/dist` 静态产物并提供全部 REST + SSE 接口。
  - [src/manager.rs](src/manager.rs) / [src/engine.rs](src/engine.rs)：多市场独立 Tokio 后台任务，每个市场拥有独立 K 线轮询、交易局状态机（半仓 TP1 止盈、剩半仓保持原止损扛至 TP2）与 SSE 流式广播；前端切换视图绝不暂停或重置其他后台市场。
  - [src/feeds.rs](src/feeds.rs) / [src/indicators.rs](src/indicators.rs) / [src/net.rs](src/net.rs)：并行拉取主周期与大周期行情（Yahoo Finance 美股 + 币安现货/合约），自动过滤美股 16:00 ET 临时收盘占位点，严格区分已收盘 K 线与 `forming` K 线，并自动识别环境变量及 Windows 系统代理（免疫 `NO_PROXY` 中 `[::1]` 解析异常）。
  - [src/risk.rs](src/risk.rs)：**美股 80% / 加密 20% 组合风控与四重定仓引擎**（单笔止损风险%、80/20 预算桶剩余额度、总有效杠杆上限、组合总风险上限取最小值；反向平仓/减仓单始终放行）。
  - [src/broker.rs](src/broker.rs)：美股 USD 模拟盘账本（`.trader_data/us_paper_account.json`）与币安合约模拟盘/实盘 HMAC-SHA256 签名接口（读取 `~/.config/self-evolving-trader/binance.json`，兼容 UTF-8 BOM），输出完全统一的收益数据结构。
  - [src/llm.rs](src/llm.rs) / [src/cards.rs](src/cards.rs)：OpenAI 兼容模型调用与 `knowledge/seed/`、`knowledge/cards/`、`knowledge/cards_live/` 经验卡读取。
- **全新 React 专业终端前端**（[frontend/](frontend/)）：
  - 极简机构深色终端风格（零冗余动画特效），三栏高信息密度布局：左后台运行自选池（美股/加密瞬切与添加）、中 TradingView Lightweight Charts 主图与成交量/大周期副图 + 手动/AI 执行底栏、右 5 大工作台（`80/20 风控`、`AI 推演`、`统一收益`、`经验卡`、`设置`）。

## 构建与运行

```powershell
# 1. 构建前端产物到 frontend/dist/
cd frontend
npm install
npx tsc --noEmit
npm run build
cd ..

# 2. 运行 Rust 单元测试并编译发布版
cargo test
cargo build --release

# 3. 启动服务（默认 http://127.0.0.1:8777/）
.\target\release\self_evo_period.exe
```

## 配置说明（均不提交 Git）

- **模型与运行参数**：保存在项目内 `.trader_data/`（`model_cfg.json`、`rules.json`、`portfolio_risk.json`、`markets.json`、`us_paper_account.json`），可直接在界面「设置」与「80/20 风控」面板修改保存。
- **币安合约模拟盘凭据**：保存在项目外 `~/.config/self-evolving-trader/binance.json`（Windows 为 `C:\Users\<用户名>\.config\self-evolving-trader\binance.json`），支持 `enabled: false` 只读查账或 `enabled: true` 同步下单。
- **代理环境变量**：支持 `TRADER_EXCHANGE_PROXY`（设为 `direct` 强制直连）、`HTTPS_PROXY`、`HTTP_PROXY` 及 Windows 系统代理。
