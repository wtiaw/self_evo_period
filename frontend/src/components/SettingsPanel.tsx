import { useEffect, useState } from "react";
import { Cpu, KeyRound, Save, Sliders } from "lucide-react";
import type { ConfigResponse, ConfigUpdateRequest } from "../types";

interface SettingsPanelProps {
  config: ConfigResponse | null;
  onSaveConfig: (payload: ConfigUpdateRequest) => Promise<ConfigResponse>;
}

export function SettingsPanel({ config, onSaveConfig }: SettingsPanelProps) {
  // Model Config
  const [baseUrl, setBaseUrl] = useState("");
  const [modelName, setModelName] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [savingModel, setSavingModel] = useState(false);
  const [modelStatus, setModelStatus] = useState<{
    type: "ok" | "err";
    text: string;
  } | null>(null);

  // Strategy Rules
  const [atrMult, setAtrMult] = useState("0.75");
  const [minTp1Atr, setMinTp1Atr] = useState("3.0");
  const [cardsPerSide, setCardsPerSide] = useState("30");
  const [pyramidAdd, setPyramidAdd] = useState(true);
  const [savingRules, setSavingRules] = useState(false);
  const [rulesStatus, setRulesStatus] = useState<{
    type: "ok" | "err";
    text: string;
  } | null>(null);

  useEffect(() => {
    if (!config) return;
    setBaseUrl(config.model?.base ?? "");
    setModelName(config.model?.model ?? "");
    setAtrMult(String(config.rules?.atr_mult ?? 0.75));
    setMinTp1Atr(String(config.rules?.min_tp1_atr ?? 3.0));
    setCardsPerSide(String(config.rules?.cards_per_side ?? 30));
    setPyramidAdd(Boolean(config.rules?.pyramid_add ?? true));
  }, [config]);

  const handleSaveModel = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingModel(true);
    setModelStatus(null);
    try {
      const res = await onSaveConfig({
        model: {
          base: baseUrl.trim(),
          model: modelName.trim(),
          key: apiKey.trim(),
        },
      });
      if (res.ok) {
        setApiKey("");
        setModelStatus({ type: "ok", text: "模型配置已更新" });
      } else {
        setModelStatus({
          type: "err",
          text: res.error || "模型配置保存失败",
        });
      }
    } catch (err) {
      setModelStatus({
        type: "err",
        text: err instanceof Error ? err.message : "模型保存请求失败",
      });
    } finally {
      setSavingModel(false);
    }
  };

  const handleSaveRules = async (e: React.FormEvent) => {
    e.preventDefault();
    const nAtr = Number(atrMult);
    const nTp1 = Number(minTp1Atr);
    const nCards = Number(cardsPerSide);
    if (
      !Number.isFinite(nAtr) ||
      !Number.isFinite(nTp1) ||
      !Number.isFinite(nCards)
    ) {
      setRulesStatus({ type: "err", text: "请填写有效数值" });
      return;
    }

    setSavingRules(true);
    setRulesStatus(null);
    try {
      const res = await onSaveConfig({
        rules: {
          atr_mult: nAtr,
          min_tp1_atr: nTp1,
          cards_per_side: Math.round(nCards),
          pyramid_add: pyramidAdd,
        },
      });
      if (res.ok) {
        setRulesStatus({ type: "ok", text: "策略规则参数已保存" });
      } else {
        setRulesStatus({
          type: "err",
          text: res.error || "策略参数保存失败",
        });
      }
    } catch (err) {
      setRulesStatus({
        type: "err",
        text: err instanceof Error ? err.message : "策略参数请求失败",
      });
    } finally {
      setSavingRules(false);
    }
  };

  const broker = config?.binance_broker;

  return (
    <div className="p-3 space-y-3 text-xs">
      {/* Model Configuration */}
      <form
        onSubmit={handleSaveModel}
        className="p-2.5 rounded bg-[#090d14] border border-[#1e293b] space-y-2.5"
      >
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5 font-semibold text-[#f1f5f9]">
            <KeyRound className="w-3.5 h-3.5 text-[#38bdf8]" />
            <span>AI 模型连接配置</span>
          </span>
          {config?.model?.has_key && (
            <span className="px-1.5 py-0.5 rounded text-[10px] font-mono bg-[#10b981]/12 text-[#10b981]">
              Key 已配置
            </span>
          )}
        </div>

        <label className="block">
          <span className="block text-[10px] text-[#64748b] mb-1">
            API Base URL
          </span>
          <input
            type="text"
            value={baseUrl}
            onChange={(e) => setBaseUrl(e.target.value)}
            placeholder="https://api.openai.com/v1"
            className="w-full px-2.5 py-1.5 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono text-[11px] text-[#f1f5f9]"
          />
        </label>

        <label className="block">
          <span className="block text-[10px] text-[#64748b] mb-1">模型名</span>
          <input
            type="text"
            value={modelName}
            onChange={(e) => setModelName(e.target.value)}
            placeholder="gpt-6.2-sol"
            className="w-full px-2.5 py-1.5 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono text-[11px] text-[#f1f5f9]"
          />
        </label>

        <label className="block">
          <span className="block text-[10px] text-[#64748b] mb-1">
            API Key（留空表示不修改）
          </span>
          <input
            type="password"
            value={apiKey}
            onChange={(e) => setApiKey(e.target.value)}
            placeholder={config?.model?.key_mask || "sk-..."}
            className="w-full px-2.5 py-1.5 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono text-[11px] text-[#f1f5f9]"
          />
        </label>

        {modelStatus && (
          <div
            className={`px-2 py-1 rounded text-[11px] ${
              modelStatus.type === "ok"
                ? "bg-[#10b981]/12 text-[#10b981]"
                : "bg-[#ef4444]/12 text-[#ef4444]"
            }`}
          >
            {modelStatus.text}
          </div>
        )}

        <button
          type="submit"
          disabled={savingModel}
          className="w-full py-1.5 rounded bg-[#161f2e] hover:bg-[#1e293b] text-[#f1f5f9] border border-[#334155] font-medium text-xs inline-flex items-center justify-center gap-1.5 cursor-pointer disabled:opacity-50"
        >
          <Save className="w-3.5 h-3.5 text-[#38bdf8]" />
          <span>{savingModel ? "保存中..." : "保存模型配置"}</span>
        </button>
      </form>

      {/* Strategy Rule Parameters */}
      <form
        onSubmit={handleSaveRules}
        className="p-2.5 rounded bg-[#090d14] border border-[#1e293b] space-y-2.5"
      >
        <div className="flex items-center gap-1.5 font-semibold text-[#f1f5f9]">
          <Sliders className="w-3.5 h-3.5 text-[#a78bfa]" />
          <span>策略规则参数</span>
        </div>

        <div className="grid grid-cols-3 gap-2">
          <label className="block">
            <span className="block text-[10px] text-[#64748b] mb-1">
              ATR_MULT 宽度
            </span>
            <input
              type="number"
              step="0.05"
              value={atrMult}
              onChange={(e) => setAtrMult(e.target.value)}
              className="w-full px-2 py-1.5 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono tabular-nums text-[11px] text-[#f1f5f9]"
            />
          </label>

          <label className="block">
            <span className="block text-[10px] text-[#64748b] mb-1">
              MIN_TP1_ATR
            </span>
            <input
              type="number"
              step="0.1"
              value={minTp1Atr}
              onChange={(e) => setMinTp1Atr(e.target.value)}
              className="w-full px-2 py-1.5 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono tabular-nums text-[11px] text-[#f1f5f9]"
            />
          </label>

          <label className="block">
            <span className="block text-[10px] text-[#64748b] mb-1">
              经验卡数
            </span>
            <input
              type="number"
              step="1"
              value={cardsPerSide}
              onChange={(e) => setCardsPerSide(e.target.value)}
              className="w-full px-2 py-1.5 rounded bg-[#0f1520] border border-[#1e293b] focus:border-[#38bdf8] focus:outline-none font-mono tabular-nums text-[11px] text-[#f1f5f9]"
            />
          </label>
        </div>

        <label className="flex items-center justify-between pt-1">
          <span className="text-[11px] text-[#94a3b8]">允许同向加仓 (pyramid_add)</span>
          <input
            type="checkbox"
            checked={pyramidAdd}
            onChange={(e) => setPyramidAdd(e.target.checked)}
            className="accent-[#38bdf8] w-3.5 h-3.5 cursor-pointer"
          />
        </label>

        {rulesStatus && (
          <div
            className={`px-2 py-1 rounded text-[11px] ${
              rulesStatus.type === "ok"
                ? "bg-[#10b981]/12 text-[#10b981]"
                : "bg-[#ef4444]/12 text-[#ef4444]"
            }`}
          >
            {rulesStatus.text}
          </div>
        )}

        <button
          type="submit"
          disabled={savingRules}
          className="w-full py-1.5 rounded bg-[#38bdf8] hover:bg-[#38bdf8]/90 text-[#090d14] font-medium text-xs inline-flex items-center justify-center gap-1.5 cursor-pointer disabled:opacity-50"
        >
          <Save className="w-3.5 h-3.5" />
          <span>{savingRules ? "保存中..." : "保存策略参数"}</span>
        </button>
      </form>

      {/* Read-only Binance Futures Bridge Status */}
      <div className="p-2.5 rounded bg-[#090d14] border border-[#1e293b] space-y-2">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5 font-semibold text-[#f1f5f9]">
            <Cpu className="w-3.5 h-3.5 text-[#f59e0b]" />
            <span>币安合约桥状态（只读）</span>
          </span>
          <span
            className={`px-1.5 py-0.5 rounded text-[10px] font-mono ${
              broker?.configured
                ? "bg-[#10b981]/12 text-[#10b981]"
                : "bg-[#64748b]/15 text-[#94a3b8]"
            }`}
          >
            {broker?.configured ? "已配置" : "未配置"}
          </span>
        </div>

        {broker ? (
          <div className="grid grid-cols-2 gap-y-1.5 gap-x-2 text-[11px] font-mono tabular-nums">
            <div className="text-[#64748b]">运行模式</div>
            <div className="text-right text-[#f59e0b]">
              {broker.mode?.toUpperCase() || "--"}
            </div>

            <div className="text-[#64748b]">执行开关</div>
            <div
              className={`text-right ${
                broker.enabled ? "text-[#10b981]" : "text-[#94a3b8]"
              }`}
            >
              {broker.enabled ? "已开启自动执行" : "仅模拟 / 观察"}
            </div>

            <div className="text-[#64748b]">默认合约</div>
            <div className="text-right text-[#f1f5f9]">{broker.symbol || "--"}</div>

            <div className="text-[#64748b]">单笔保证金 / 杠杆</div>
            <div className="text-right text-[#f1f5f9]">
              {broker.margin_usdt} USDT · {broker.leverage}x
            </div>

            <div className="text-[#64748b]">API 节点</div>
            <div
              title={broker.base}
              className="text-right text-[#94a3b8] truncate"
            >
              {broker.base || "--"}
            </div>
          </div>
        ) : (
          <div className="text-[11px] text-[#64748b]">等待读取配置...</div>
        )}
      </div>
    </div>
  );
}
