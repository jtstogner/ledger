import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  BarChart3,
  CheckCircle2,
  Database,
  Download,
  Edit3,
  LayoutDashboard,
  Maximize2,
  PieChart,
  Plus,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Target,
  Trash2,
  X,
} from "lucide-react";
import {
  AccountWithBalance,
  CashFlowForecastReport,
  CustomDashboard,
  DashboardWidget,
  FinancialGoal,
  JournalEntry,
  MonthlyTrendPoint,
  ProfitAndLossReport,
  SmartAlert,
  WidgetQueryResult,
  WorkspaceViewMode,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { exportToCsv, exportToExcel } from "../lib/exportUtils";

interface Props {
  accounts: AccountWithBalance[];
  entries: JournalEntry[];
  viewMode: WorkspaceViewMode;
  onNavigateTab: (tab: any, options?: any) => void;
}

const WIDGET_TYPES = [
  { id: "CASH_RUNWAY", label: "Cash & Runway KPI" },
  { id: "NET_WORTH_SNAPSHOT", label: "Net Worth & Debt KPI" },
  { id: "ACTION_QUEUE", label: "Action Needed Queue" },
  { id: "INCOME_EXPENSE_TREND", label: "6-Month Income vs Expense Chart" },
  { id: "CASH_FORECAST_CHART", label: "60-Day Cash Flow Forecast Chart" },
  { id: "CATEGORY_BREAKDOWN", label: "Top Spending Categories" },
  { id: "ACCOUNT_WATCHLIST", label: "Pinned Accounts Watchlist" },
  { id: "GOALS_TRACKER", label: "Savings & Debt Goals Progress" },
  { id: "BUDGET_HEALTH", label: "Monthly Cash Summary" },
  { id: "ANOMALY_ALERTS", label: "Smart Alerts & Anomalies" },
  { id: "CUSTOM_KPI", label: "Custom Metric / Account KPI Card" },
  { id: "CUSTOM_SQL", label: "Custom Read-Only SQL Table" },
];

const SAMPLE_SQL_PRESETS = [
  {
    label: "Top Checking & Card Balances",
    sql: "SELECT code, name, account_subtype, printf('$%.2f', opening_balance_cents / 100.0) AS opening FROM accounts WHERE is_active = 1 LIMIT 10",
  },
  {
    label: "Recent Posted Transactions",
    sql: "SELECT entry_number, entry_date, memo, source_type FROM journal_entries WHERE status = 'POSTED' ORDER BY entry_date DESC LIMIT 10",
  },
  {
    label: "Open Customer Invoices",
    sql: "SELECT invoice_number, customer_name, due_date, printf('$%.2f', balance_due_cents / 100.0) AS due FROM invoices WHERE balance_due_cents > 0 ORDER BY due_date ASC",
  },
];

export const DashboardBuilderView: React.FC<Props> = ({
  accounts,
  entries,
  viewMode,
  onNavigateTab,
}) => {
  const [dashboards, setDashboards] = useState<CustomDashboard[]>([]);
  const [activeDashId, setActiveDashId] = useState<string>("");
  const [editMode, setEditMode] = useState(false);

  // Shared live widget data
  const [trend, setTrend] = useState<MonthlyTrendPoint[]>([]);
  const [forecast, setForecast] = useState<CashFlowForecastReport | null>(null);
  const [pnl, setPnl] = useState<ProfitAndLossReport | null>(null);
  const [goals, setGoals] = useState<FinancialGoal[]>([]);
  const [alerts, setAlerts] = useState<SmartAlert[]>([]);
  const [sqlResults, setSqlResults] = useState<Record<string, WidgetQueryResult>>(
    {}
  );
  const [sqlErrors, setSqlErrors] = useState<Record<string, string>>({});

  // New Dashboard Form
  const [newDashOpen, setNewDashOpen] = useState(false);
  const [newDashName, setNewDashName] = useState("");
  const [newDashMode, setNewDashMode] = useState<WorkspaceViewMode>(viewMode);
  const [newDashDesc, setNewDashDesc] = useState("");

  // Widget Builder Modal
  const [widgetModalOpen, setWidgetModalOpen] = useState(false);
  const [editingWidget, setEditingWidget] = useState<DashboardWidget | null>(
    null
  );
  const [wTitle, setWTitle] = useState("Custom Widget");
  const [wType, setWType] = useState("CUSTOM_KPI");
  const [wSize, setWSize] = useState<"SMALL" | "WIDE" | "FULL">("SMALL");
  const [wKpiAccountId, setWKpiAccountId] = useState(
    accounts[0]?.account.id ?? ""
  );
  const [wKpiTarget, setWKpiTarget] = useState("5000");
  const [wSqlQuery, setWSqlQuery] = useState(SAMPLE_SQL_PRESETS[0].sql);

  const loadAll = useCallback(async () => {
    const now = new Date();
    const ym = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(
      2,
      "0"
    )}`;
    const lastDay = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate();
    const [dlist, tr, fc, rep, gl, al] = await Promise.all([
      ledgerApi.listDashboards(),
      ledgerApi.getDashboardMonthlyTrend(6),
      ledgerApi.getCashFlowForecast(60),
      ledgerApi.getProfitAndLoss(
        `${ym}-01`,
        `${ym}-${String(lastDay).padStart(2, "0")}`,
        "Accrual",
        "Sqlite"
      ),
      ledgerApi.listFinancialGoals(),
      ledgerApi.getSmartAlerts(),
    ]);
    setDashboards(dlist);
    setTrend(tr);
    setForecast(fc);
    setPnl(rep);
    setGoals(gl);
    setAlerts(al);
    setActiveDashId((prev) => {
      if (prev && dlist.some((d) => d.id === prev)) return prev;
      const preferred =
        dlist.find((d) => d.view_mode === viewMode) ?? dlist[0];
      return preferred?.id ?? "";
    });
  }, [viewMode]);

  useEffect(() => {
    void loadAll();
  }, [loadAll, entries.length]);

  const activeDash = useMemo(
    () => dashboards.find((d) => d.id === activeDashId) ?? dashboards[0] ?? null,
    [dashboards, activeDashId]
  );

  // Execute CUSTOM_SQL widgets cleanly when dashboard switches
  useEffect(() => {
    if (!activeDash) return;
    for (const w of activeDash.widgets) {
      if (w.widget_type !== "CUSTOM_SQL") continue;
      let sql = "";
      try {
        const parsed = JSON.parse(w.config_json || "{}");
        sql = parsed.sql || "";
      } catch {
        sql = "";
      }
      if (!sql.trim()) continue;
      ledgerApi
        .runReadonlyWidgetSql(sql)
        .then((res) => {
          setSqlResults((prev) => ({ ...prev, [w.id]: res }));
          setSqlErrors((prev) => {
            const copy = { ...prev };
            delete copy[w.id];
            return copy;
          });
        })
        .catch((err: unknown) => {
          setSqlErrors((prev) => ({
            ...prev,
            [w.id]: err instanceof Error ? err.message : String(err),
          }));
        });
    }
  }, [activeDash]);

  const summary = useMemo(() => {
    const bankCash = accounts
      .filter((a) => a.account.account_subtype === "Bank")
      .reduce((s, a) => s + a.balance_cents, 0);
    const totalAssets = accounts
      .filter((a) => a.account.account_type === "Asset")
      .reduce((s, a) => s + a.balance_cents, 0);
    const totalDebts = accounts
      .filter((a) => a.account.account_type === "Liability")
      .reduce((s, a) => s + a.balance_cents, 0);
    const avgMonthlySpend =
      trend.length > 0
        ? Math.round(
            trend.reduce((s, t) => s + t.expense_cents, 0) / trend.length
          )
        : 0;
    const runwayMonths =
      avgMonthlySpend > 0
        ? Math.min(99, Number((bankCash / avgMonthlySpend).toFixed(1)))
        : 99;
    return {
      bankCash,
      totalAssets,
      totalDebts,
      netWorth: totalAssets - totalDebts,
      avgMonthlySpend,
      runwayMonths,
    };
  }, [accounts, trend]);

  const handleCreateDashboard = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newDashName.trim()) return;
    const created = await ledgerApi.createDashboard({
      name: newDashName,
      view_mode: newDashMode,
      description: newDashDesc,
    });
    setNewDashName("");
    setNewDashDesc("");
    setNewDashOpen(false);
    await loadAll();
    setActiveDashId(created.id);
  };

  const openAddWidget = () => {
    setEditingWidget(null);
    setWTitle("Custom Widget");
    setWType("CUSTOM_KPI");
    setWSize("SMALL");
    setWKpiAccountId(accounts[0]?.account.id ?? "");
    setWKpiTarget("5000");
    setWSqlQuery(SAMPLE_SQL_PRESETS[0].sql);
    setWidgetModalOpen(true);
  };

  const openEditWidget = (w: DashboardWidget) => {
    setEditingWidget(w);
    setWTitle(w.title);
    setWType(w.widget_type);
    setWSize((w.size as "SMALL" | "WIDE" | "FULL") || "SMALL");
    try {
      const cfg = JSON.parse(w.config_json || "{}");
      if (cfg.accountId) setWKpiAccountId(cfg.accountId);
      if (cfg.targetDollars) setWKpiTarget(String(cfg.targetDollars));
      if (cfg.sql) setWSqlQuery(cfg.sql);
    } catch {
      // ignore
    }
    setWidgetModalOpen(true);
  };

  const handleSaveWidget = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeDash) return;
    const cfg =
      wType === "CUSTOM_SQL"
        ? JSON.stringify({ sql: wSqlQuery })
        : wType === "CUSTOM_KPI"
        ? JSON.stringify({
            accountId: wKpiAccountId,
            targetDollars: Number(wKpiTarget) || 0,
          })
        : "{}";

    await ledgerApi.upsertDashboardWidget({
      id: editingWidget?.id ?? null,
      dashboard_id: activeDash.id,
      title: wTitle,
      widget_type: wType,
      size: wSize,
      sort_order: editingWidget?.sort_order ?? activeDash.widgets.length,
      config_json: cfg,
    });
    setWidgetModalOpen(false);
    await loadAll();
  };

  const handleMoveWidget = async (idx: number, dir: -1 | 1) => {
    if (!activeDash) return;
    const targetIdx = idx + dir;
    if (targetIdx < 0 || targetIdx >= activeDash.widgets.length) return;
    const ids = activeDash.widgets.map((w) => w.id);
    const tmp = ids[idx];
    ids[idx] = ids[targetIdx];
    ids[targetIdx] = tmp;
    await ledgerApi.reorderDashboardWidgets(activeDash.id, ids);
    await loadAll();
  };

  const handleCycleSize = async (w: DashboardWidget) => {
    const nextSize =
      w.size === "SMALL" ? "WIDE" : w.size === "WIDE" ? "FULL" : "SMALL";
    await ledgerApi.upsertDashboardWidget({
      id: w.id,
      dashboard_id: w.dashboard_id,
      title: w.title,
      widget_type: w.widget_type,
      size: nextSize,
      sort_order: w.sort_order,
      config_json: w.config_json,
    });
    await loadAll();
  };

  const handleDeleteWidget = async (wid: string) => {
    await ledgerApi.deleteDashboardWidget(wid);
    await loadAll();
  };

  const renderWidgetBody = (w: DashboardWidget) => {
    switch (w.widget_type) {
      case "CASH_RUNWAY":
        return (
          <div className="space-y-2">
            <div className="text-2xl font-mono font-bold text-emerald-400">
              {formatCents(summary.bankCash)}
            </div>
            <div className="text-xs text-slate-400">
              Estimated Cash Runway:{" "}
              <strong className="text-sky-300 font-mono">
                {summary.runwayMonths >= 99
                  ? "99+ mo"
                  : `${summary.runwayMonths} mo`}
              </strong>{" "}
              (avg spend {formatCents(summary.avgMonthlySpend)}/mo)
            </div>
          </div>
        );

      case "NET_WORTH_SNAPSHOT":
        return (
          <div className="space-y-2">
            <div
              className={`text-2xl font-mono font-bold ${
                summary.netWorth >= 0 ? "text-emerald-400" : "text-rose-400"
              }`}
            >
              {formatCents(summary.netWorth)}
            </div>
            <div className="grid grid-cols-2 gap-2 text-[11px] pt-1">
              <div className="p-2 rounded-lg bg-slate-950/70 border border-slate-800">
                <div className="text-slate-400">Total Assets</div>
                <div className="font-mono font-semibold text-sky-300">
                  {formatCents(summary.totalAssets)}
                </div>
              </div>
              <div className="p-2 rounded-lg bg-slate-950/70 border border-slate-800">
                <div className="text-slate-400">Total Liabilities</div>
                <div className="font-mono font-semibold text-amber-300">
                  {formatCents(summary.totalDebts)}
                </div>
              </div>
            </div>
          </div>
        );

      case "ACTION_QUEUE":
        return (
          <div className="space-y-2">
            {alerts.length === 0 ? (
              <div className="text-xs text-emerald-400 flex items-center gap-1.5 py-2">
                <CheckCircle2 className="w-4 h-4" />
                Everything looks clean — no urgent items!
              </div>
            ) : (
              alerts.slice(0, 4).map((al) => (
                <button
                  key={al.id}
                  type="button"
                  onClick={() => onNavigateTab(al.action_tab)}
                  className="w-full p-2 rounded-lg bg-slate-950/70 hover:bg-slate-800/80 border border-slate-800 text-left text-xs cursor-pointer transition"
                >
                  <div className="font-semibold text-slate-200">{al.title}</div>
                  <div className="text-[10px] text-slate-400">{al.detail}</div>
                </button>
              ))
            )}
          </div>
        );

      case "INCOME_EXPENSE_TREND": {
        const maxVal = Math.max(
          100,
          ...trend.flatMap((t) => [t.income_cents, t.expense_cents])
        );
        return (
          <div className="space-y-3">
            <div className="flex items-end gap-3 h-36 pt-2 px-1">
              {trend.map((pt) => {
                const incH = Math.round((pt.income_cents / maxVal) * 100);
                const expH = Math.round((pt.expense_cents / maxVal) * 100);
                return (
                  <div
                    key={pt.month}
                    className="flex-1 flex flex-col items-center gap-1 h-full justify-end"
                  >
                    <div className="flex items-end gap-1 w-full justify-center h-24">
                      <div
                        className="w-3 sm:w-4 rounded-t bg-emerald-500/85"
                        style={{ height: `${Math.max(4, incH)}%` }}
                        title={`Income: ${formatCents(pt.income_cents)}`}
                      />
                      <div
                        className="w-3 sm:w-4 rounded-t bg-rose-500/80"
                        style={{ height: `${Math.max(4, expH)}%` }}
                        title={`Spending: ${formatCents(pt.expense_cents)}`}
                      />
                    </div>
                    <span className="text-[10px] font-mono text-slate-400">
                      {pt.month.slice(5)}
                    </span>
                  </div>
                );
              })}
            </div>
            <div className="flex items-center justify-between text-[11px] text-slate-400 border-t border-slate-800/70 pt-2">
              <div className="flex items-center gap-4">
                <span className="inline-flex items-center gap-1">
                  <span className="w-2.5 h-2.5 rounded-xs bg-emerald-500" />
                  Income
                </span>
                <span className="inline-flex items-center gap-1">
                  <span className="w-2.5 h-2.5 rounded-xs bg-rose-500" />
                  Spending
                </span>
              </div>
              <button
                type="button"
                onClick={() =>
                  exportToCsv(
                    "monthly-trend.csv",
                    ["Month", "Income", "Expense", "Net"],
                    trend.map((t) => [
                      t.month,
                      (t.income_cents / 100).toFixed(2),
                      (t.expense_cents / 100).toFixed(2),
                      (t.net_cents / 100).toFixed(2),
                    ])
                  )
                }
                className="text-sky-400 hover:underline inline-flex items-center gap-1 cursor-pointer"
              >
                <Download className="w-3 h-3" /> CSV
              </button>
            </div>
          </div>
        );
      }

      case "CASH_FORECAST_CHART": {
        const pts = forecast?.points ?? [];
        const minB = Math.min(...pts.map((p) => p.balance_cents), 0);
        const maxB = Math.max(...pts.map((p) => p.balance_cents), 100);
        const span = Math.max(1, maxB - minB);
        const poly = pts
          .map((p, i) => {
            const x = pts.length > 1 ? (i / (pts.length - 1)) * 300 : 150;
            const y = 85 - ((p.balance_cents - minB) / span) * 75;
            return `${x.toFixed(1)},${y.toFixed(1)}`;
          })
          .join(" ");
        return (
          <div className="space-y-2">
            {forecast && (
              <>
                <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                  <span>
                    Ending Cash ({forecast.horizon_days}d):{" "}
                    <strong className="font-mono text-emerald-400">
                      {formatCents(forecast.ending_cash_cents)}
                    </strong>
                  </span>
                  <span className="text-slate-400">
                    Lowest:{" "}
                    <strong className="font-mono text-amber-300">
                      {formatCents(forecast.lowest_balance_cents)}
                    </strong>
                  </span>
                </div>
                <svg
                  viewBox="0 0 300 95"
                  className="w-full h-24 rounded-lg bg-slate-950/70 border border-slate-800 p-1"
                >
                  <polyline
                    fill="none"
                    stroke="#38bdf8"
                    strokeWidth="2.5"
                    points={poly}
                  />
                </svg>
                <button
                  type="button"
                  onClick={() =>
                    onNavigateTab("PLANNING", { planningSubTab: "FORECAST" })
                  }
                  className="text-[11px] text-sky-400 hover:underline cursor-pointer"
                >
                  Open Full 30 / 60 / 90-Day Forecast →
                </button>
              </>
            )}
          </div>
        );
      }

      case "CATEGORY_BREAKDOWN": {
        const cats = [...(pnl?.expense_rows ?? [])]
          .filter((r) => r.amount_cents > 0)
          .sort((a, b) => b.amount_cents - a.amount_cents)
          .slice(0, 5);
        const maxCat = Math.max(1, ...cats.map((c) => c.amount_cents));
        return (
          <div className="space-y-2">
            {cats.length === 0 ? (
              <div className="text-xs text-slate-500">
                No expenses posted this month yet.
              </div>
            ) : (
              cats.map((c) => (
                <div key={c.account_id} className="space-y-1 text-xs">
                  <div className="flex justify-between">
                    <span className="truncate text-slate-200 pr-2">
                      {c.account_name}
                    </span>
                    <span className="font-mono text-slate-300">
                      {formatCents(c.amount_cents)}
                    </span>
                  </div>
                  <div className="h-1.5 rounded-full bg-slate-950 overflow-hidden">
                    <div
                      className="h-full bg-violet-500 rounded-full"
                      style={{
                        width: `${Math.max(5, (c.amount_cents / maxCat) * 100)}%`,
                      }}
                    />
                  </div>
                </div>
              ))
            )}
          </div>
        );
      }

      case "ACCOUNT_WATCHLIST":
        return (
          <div className="space-y-1.5">
            {accounts
              .filter(
                (a) =>
                  a.account.is_active &&
                  (a.account.account_subtype === "Bank" ||
                    a.account.account_subtype === "CreditCard" ||
                    a.account.account_subtype === "OtherAsset")
              )
              .slice(0, 6)
              .map((a) => (
                <button
                  key={a.account.id}
                  type="button"
                  onClick={() =>
                    onNavigateTab("REGISTER", { accountId: a.account.id })
                  }
                  className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950/70 hover:bg-slate-800/80 border border-slate-800 flex justify-between text-xs cursor-pointer"
                >
                  <span className="truncate text-slate-200">
                    {a.account.name}
                  </span>
                  <span className="font-mono font-semibold text-emerald-300">
                    {formatCents(a.balance_cents)}
                  </span>
                </button>
              ))}
          </div>
        );

      case "GOALS_TRACKER":
        return (
          <div className="space-y-2">
            {goals.length === 0 ? (
              <button
                type="button"
                onClick={() =>
                  onNavigateTab("PLANNING", { planningSubTab: "GOALS_DEBT" })
                }
                className="text-xs text-violet-300 hover:underline cursor-pointer"
              >
                + Create your first Savings or Debt Goal →
              </button>
            ) : (
              goals.slice(0, 4).map((g) => {
                const pct =
                  g.target_cents > 0
                    ? Math.min(
                        100,
                        Math.round((g.current_cents / g.target_cents) * 100)
                      )
                    : 0;
                return (
                  <div key={g.id} className="space-y-1 text-xs">
                    <div className="flex justify-between">
                      <span className="font-medium text-slate-200">
                        {g.name}
                      </span>
                      <span className="font-mono text-emerald-300">
                        {formatCents(g.current_cents)} /{" "}
                        {formatCents(g.target_cents)}
                      </span>
                    </div>
                    <div className="h-1.5 rounded-full bg-slate-950 overflow-hidden">
                      <div
                        className="h-full bg-emerald-500 rounded-full"
                        style={{ width: `${pct}%` }}
                      />
                    </div>
                  </div>
                );
              })
            )}
          </div>
        );

      case "BUDGET_HEALTH":
        return (
          <div className="space-y-2 text-xs">
            <div className="flex justify-between">
              <span className="text-slate-400">This Month Income</span>
              <span className="font-mono font-bold text-emerald-400">
                {formatCents(pnl?.total_income_cents ?? 0)}
              </span>
            </div>
            <div className="flex justify-between">
              <span className="text-slate-400">This Month Spending</span>
              <span className="font-mono font-bold text-rose-400">
                {formatCents(pnl?.total_expense_cents ?? 0)}
              </span>
            </div>
            <div className="flex justify-between border-t border-slate-800 pt-2">
              <span className="font-semibold text-slate-100">Net Cash Flow</span>
              <span className="font-mono font-bold text-sky-300">
                {formatCents(pnl?.net_income_cents ?? 0)}
              </span>
            </div>
          </div>
        );

      case "ANOMALY_ALERTS":
        return (
          <div className="space-y-1.5">
            {alerts.length === 0 ? (
              <div className="text-xs text-emerald-400">
                No anomalies or duplicates detected.
              </div>
            ) : (
              alerts.slice(0, 3).map((a) => (
                <div
                  key={a.id}
                  className="p-2 rounded-lg bg-slate-950/70 border border-slate-800 text-xs"
                >
                  <div className="font-semibold text-amber-300 flex items-center gap-1">
                    <AlertTriangle className="w-3 h-3" /> {a.category}
                  </div>
                  <div className="text-slate-200 mt-0.5">{a.title}</div>
                </div>
              ))
            )}
          </div>
        );

      case "CUSTOM_KPI": {
        let acctId = "";
        let targetDollars = 0;
        try {
          const cfg = JSON.parse(w.config_json || "{}");
          acctId = cfg.accountId || "";
          targetDollars = Number(cfg.targetDollars) || 0;
        } catch {
          // ignore
        }
        const acct = accounts.find((a) => a.account.id === acctId) ?? accounts[0];
        const bal = acct?.balance_cents ?? 0;
        const targetCents = targetDollars * 100;
        const healthy = targetCents > 0 ? bal >= targetCents : bal >= 0;
        return (
          <div className="space-y-2">
            <div className="text-xs text-slate-400">
              {acct ? `${acct.account.code} · ${acct.account.name}` : "Account"}
            </div>
            <div
              className={`text-2xl font-mono font-bold ${
                healthy ? "text-emerald-400" : "text-amber-400"
              }`}
            >
              {formatCents(bal)}
            </div>
            {targetCents > 0 && (
              <div className="text-[11px] text-slate-400">
                Target threshold: {formatCents(targetCents)} (
                {healthy ? "On Track" : "Below Target"})
              </div>
            )}
          </div>
        );
      }

      case "CUSTOM_SQL": {
        const res = sqlResults[w.id];
        const err = sqlErrors[w.id];
        if (err) {
          return <div className="text-xs text-rose-400">{err}</div>;
        }
        if (!res) {
          return (
            <div className="text-xs text-slate-500">Running SQL widget...</div>
          );
        }
        return (
          <div className="space-y-2">
            <div className="overflow-x-auto border border-slate-800 rounded-lg max-h-56">
              <table className="w-full text-[11px] text-left">
                <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                  <tr>
                    {res.columns.map((c) => (
                      <th key={c} className="py-1.5 px-2">
                        {c}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {res.rows.map((row, idx) => (
                    <tr key={idx}>
                      {row.map((cell, ci) => (
                        <td key={ci} className="py-1 px-2 text-slate-200">
                          {cell}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <div className="flex items-center justify-between text-[10px] text-slate-500">
              <span>
                {res.row_count} rows · {res.elapsed_us} µs (SQLite read-only)
              </span>
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() =>
                    exportToCsv(`${w.title}.csv`, res.columns, res.rows)
                  }
                  className="text-sky-400 hover:underline cursor-pointer"
                >
                  CSV
                </button>
                <button
                  type="button"
                  onClick={() =>
                    exportToExcel(
                      `${w.title}.xls`,
                      w.title,
                      res.columns,
                      res.rows
                    )
                  }
                  className="text-emerald-400 hover:underline cursor-pointer"
                >
                  Excel
                </button>
              </div>
            </div>
          </div>
        );
      }

      default:
        return <div className="text-xs text-slate-500">Unknown widget</div>;
    }
  };

  return (
    <div className="space-y-5">
      {/* Header & Dashboard Switcher */}
      <div className="rounded-2xl border border-slate-800 bg-slate-900/75 p-5 flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-lg font-bold text-slate-100 flex items-center gap-2">
            <LayoutDashboard className="w-5 h-5 text-violet-400" />
            Custom Dashboards &amp; Widget Builder
          </h1>
          <p className="text-xs text-slate-400 mt-0.5">
            Build personalized Business or Personal dashboards with KPI cards, charts, alerts &amp; read-only SQL widgets
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setEditMode((v) => !v)}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer ${
              editMode
                ? "bg-amber-500 text-slate-950"
                : "bg-slate-800 hover:bg-slate-700 text-slate-200"
            }`}
          >
            <Edit3 className="w-3.5 h-3.5" />
            {editMode ? "Done Customizing" : "Customize Layout"}
          </button>
          <button
            type="button"
            onClick={openAddWidget}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            Add Widget
          </button>
          <button
            type="button"
            onClick={() => setNewDashOpen(true)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-violet-600 hover:bg-violet-500 text-white text-xs font-semibold cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            New Dashboard
          </button>
          <button
            type="button"
            onClick={() => void loadAll()}
            className="p-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 cursor-pointer"
            title="Refresh Widgets"
          >
            <RefreshCw className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Dashboard Tabs */}
      <div className="flex flex-wrap items-center gap-2">
        {dashboards.map((d) => (
          <div
            key={d.id}
            onClick={() => setActiveDashId(d.id)}
            className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-xl text-xs font-semibold cursor-pointer border transition ${
              activeDash?.id === d.id
                ? "bg-violet-500/20 border-violet-500/50 text-slate-100"
                : "bg-slate-900 border-slate-800 text-slate-400 hover:text-slate-200"
            }`}
          >
            <span>{d.name}</span>
            <span className="text-[10px] font-mono px-1.5 py-0.2 rounded bg-slate-950/80 text-slate-400">
              {d.view_mode}
            </span>
            {editMode && dashboards.length > 1 && (
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  void ledgerApi.deleteDashboard(d.id).then(loadAll);
                }}
                className="text-rose-400 hover:text-rose-300"
                title="Delete Dashboard"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        ))}
      </div>

      {/* Responsive Widget Grid (12 columns) */}
      {activeDash && (
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
          {activeDash.widgets.map((w, idx) => {
            const spanClass =
              w.size === "FULL"
                ? "md:col-span-2 xl:col-span-3"
                : w.size === "WIDE"
                ? "md:col-span-2 xl:col-span-2"
                : "";
            return (
              <div
                key={w.id}
                className={`rounded-2xl border border-slate-800 bg-slate-900/65 p-4 flex flex-col justify-between gap-3 ${spanClass}`}
              >
                <div className="flex items-center justify-between gap-2 border-b border-slate-800/70 pb-2.5">
                  <div className="font-bold text-xs uppercase tracking-wider text-slate-300 flex items-center gap-1.5 truncate">
                    {w.widget_type === "CUSTOM_SQL" ? (
                      <Database className="w-3.5 h-3.5 text-sky-400" />
                    ) : w.widget_type.includes("CHART") ||
                      w.widget_type.includes("TREND") ? (
                      <BarChart3 className="w-3.5 h-3.5 text-emerald-400" />
                    ) : w.widget_type.includes("GOAL") ? (
                      <Target className="w-3.5 h-3.5 text-amber-400" />
                    ) : (
                      <PieChart className="w-3.5 h-3.5 text-violet-400" />
                    )}
                    <span className="truncate">{w.title}</span>
                  </div>

                  {editMode && (
                    <div className="flex items-center gap-1 shrink-0">
                      <button
                        type="button"
                        onClick={() => void handleMoveWidget(idx, -1)}
                        className="p-1 rounded bg-slate-800 hover:bg-slate-700 text-slate-300 cursor-pointer"
                        title="Move Left"
                      >
                        <ArrowLeft className="w-3 h-3" />
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleMoveWidget(idx, 1)}
                        className="p-1 rounded bg-slate-800 hover:bg-slate-700 text-slate-300 cursor-pointer"
                        title="Move Right"
                      >
                        <ArrowRight className="w-3 h-3" />
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleCycleSize(w)}
                        className="px-1.5 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-[10px] font-mono text-sky-300 cursor-pointer inline-flex items-center gap-0.5"
                        title="Resize Widget"
                      >
                        <Maximize2 className="w-2.5 h-2.5" />
                        {w.size}
                      </button>
                      <button
                        type="button"
                        onClick={() => openEditWidget(w)}
                        className="p-1 rounded bg-slate-800 hover:bg-slate-700 text-amber-300 cursor-pointer"
                        title="Edit Widget"
                      >
                        <Edit3 className="w-3 h-3" />
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleDeleteWidget(w.id)}
                        className="p-1 rounded bg-slate-800 hover:bg-rose-500/20 text-rose-400 cursor-pointer"
                        title="Delete Widget"
                      >
                        <Trash2 className="w-3 h-3" />
                      </button>
                    </div>
                  )}
                </div>

                <div>{renderWidgetBody(w)}</div>
              </div>
            );
          })}
        </div>
      )}

      {/* New Dashboard Modal */}
      {newDashOpen && (
        <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
          <form
            onSubmit={handleCreateDashboard}
            className="w-full max-w-md rounded-2xl border border-slate-700 bg-slate-900 p-6 space-y-4"
          >
            <h3 className="text-sm font-bold text-slate-100 flex items-center gap-2">
              <Sparkles className="w-4 h-4 text-violet-400" />
              Create Custom Dashboard
            </h3>
            <input
              required
              value={newDashName}
              onChange={(e) => setNewDashName(e.target.value)}
              placeholder="Dashboard Name (e.g., Cash Watch / Retirement)"
              className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
            />
            <select
              value={newDashMode}
              onChange={(e) =>
                setNewDashMode(e.target.value as WorkspaceViewMode)
              }
              className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
            >
              <option value="BUSINESS">Business View Preset</option>
              <option value="PERSONAL">Personal Finance Preset</option>
            </select>
            <input
              value={newDashDesc}
              onChange={(e) => setNewDashDesc(e.target.value)}
              placeholder="Optional description..."
              className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
            />
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setNewDashOpen(false)}
                className="px-3 py-1.5 rounded-lg bg-slate-800 text-xs text-slate-300 cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="px-4 py-1.5 rounded-lg bg-violet-600 text-xs font-bold text-white cursor-pointer"
              >
                Create Dashboard
              </button>
            </div>
          </form>
        </div>
      )}

      {/* Add / Edit Widget Modal */}
      {widgetModalOpen && (
        <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
          <form
            onSubmit={handleSaveWidget}
            className="w-full max-w-lg rounded-2xl border border-slate-700 bg-slate-900 p-6 space-y-4"
          >
            <h3 className="text-sm font-bold text-slate-100 flex items-center gap-2">
              <ShieldCheck className="w-4 h-4 text-emerald-400" />
              {editingWidget ? "Edit Widget" : "Add Dashboard Widget"}
            </h3>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  Widget Title
                </label>
                <input
                  required
                  value={wTitle}
                  onChange={(e) => setWTitle(e.target.value)}
                  className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  Size
                </label>
                <select
                  value={wSize}
                  onChange={(e) =>
                    setWSize(e.target.value as "SMALL" | "WIDE" | "FULL")
                  }
                  className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
                >
                  <option value="SMALL">Small (1/3 width)</option>
                  <option value="WIDE">Wide (2/3 width)</option>
                  <option value="FULL">Full Width</option>
                </select>
              </div>
            </div>

            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Widget Type
              </label>
              <select
                value={wType}
                onChange={(e) => setWType(e.target.value)}
                className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
              >
                {WIDGET_TYPES.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.label}
                  </option>
                ))}
              </select>
            </div>

            {wType === "CUSTOM_KPI" && (
              <div className="grid grid-cols-2 gap-3 p-3 rounded-xl bg-slate-950/70 border border-slate-800">
                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Monitor Account
                  </label>
                  <select
                    value={wKpiAccountId}
                    onChange={(e) => setWKpiAccountId(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-xs text-slate-100"
                  >
                    {accounts.map((a) => (
                      <option key={a.account.id} value={a.account.id}>
                        {a.account.code} · {a.account.name}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Target Threshold ($)
                  </label>
                  <input
                    type="number"
                    value={wKpiTarget}
                    onChange={(e) => setWKpiTarget(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-xs font-mono text-slate-100"
                  />
                </div>
              </div>
            )}

            {wType === "CUSTOM_SQL" && (
              <div className="space-y-2 p-3 rounded-xl bg-slate-950/70 border border-slate-800">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="text-[11px] font-semibold text-slate-300">
                    Read-Only SQLite Query (SELECT / WITH)
                  </span>
                  <div className="flex gap-1">
                    {SAMPLE_SQL_PRESETS.map((p) => (
                      <button
                        key={p.label}
                        type="button"
                        onClick={() => setWSqlQuery(p.sql)}
                        className="px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-[10px] text-sky-300 cursor-pointer"
                      >
                        {p.label.split(" ")[0]}
                      </button>
                    ))}
                  </div>
                </div>
                <textarea
                  rows={4}
                  value={wSqlQuery}
                  onChange={(e) => setWSqlQuery(e.target.value)}
                  className="w-full px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-xs font-mono text-emerald-300"
                />
              </div>
            )}

            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setWidgetModalOpen(false)}
                className="px-3 py-1.5 rounded-lg bg-slate-800 text-xs text-slate-300 cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="px-4 py-1.5 rounded-lg bg-emerald-500 text-xs font-bold text-slate-950 cursor-pointer"
              >
                Save Widget
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
};
