import React, { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  Archive,
  CheckCircle2,
  Database,
  Download,
  Eye,
  FileText,
  Hash,
  KeyRound,
  Lock,
  Plus,
  RefreshCw,
  RotateCcw,
  Tag,
  Target,
  Trash2,
  TrendingUp,
  Upload,
} from "lucide-react";
import {
  AccountWithBalance,
  CashFlowForecastReport,
  DebtPayoffSimulation,
  DocumentAttachment,
  FinancialGoal,
  JournalEntry,
  LocalBackupEntry,
  SmartAlert,
  TagUsageSummary,
  TaggedEntrySummary,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { exportToCsv, exportToExcel } from "../lib/exportUtils";

export type PlanningSubTab =
  | "FORECAST"
  | "GOALS_DEBT"
  | "ALERTS"
  | "TAGS"
  | "VAULT"
  | "BACKUPS_LOCK";

interface Props {
  accounts: AccountWithBalance[];
  entries: JournalEntry[];
  initialSubTab?: PlanningSubTab;
  onNavigateTab: (tab: any, options?: any) => void;
  onLockApp: () => void;
  onRefreshLedger: () => Promise<void>;
}

export const PlanningAndToolsView: React.FC<Props> = ({
  accounts,
  entries,
  initialSubTab = "FORECAST",
  onNavigateTab,
  onLockApp,
  onRefreshLedger,
}) => {
  const [subTab, setSubTab] = useState<PlanningSubTab>(initialSubTab);
  const [banner, setBanner] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setSubTab(initialSubTab);
  }, [initialSubTab]);

  // 1. Forecast state
  const [horizonDays, setHorizonDays] = useState<30 | 60 | 90>(60);
  const [forecast, setForecast] = useState<CashFlowForecastReport | null>(null);

  // 2. Goals & Debt Payoff state
  const [goals, setGoals] = useState<FinancialGoal[]>([]);
  const [goalName, setGoalName] = useState("");
  const [goalType, setGoalType] = useState<"SAVINGS" | "DEBT">("SAVINGS");
  const [goalTargetStr, setGoalTargetStr] = useState("10000");
  const [goalCurrentStr, setGoalCurrentStr] = useState("2500");
  const [goalMonthlyStr, setGoalMonthlyStr] = useState("500");
  const [goalAprPct, setGoalAprPct] = useState("0");
  const [goalLinkedAcct, setGoalLinkedAcct] = useState("");
  const [debtStrategy, setDebtStrategy] = useState<"AVALANCHE" | "SNOWBALL">(
    "AVALANCHE"
  );
  const [debtExtraStr, setDebtExtraStr] = useState("250");
  const [debtSim, setDebtSim] = useState<DebtPayoffSimulation | null>(null);

  // 3. Smart Alerts
  const [alerts, setAlerts] = useState<SmartAlert[]>([]);

  // 4. Multi-Tagging
  const [tags, setTags] = useState<TagUsageSummary[]>([]);
  const [activeTag, setActiveTag] = useState("");
  const [taggedRows, setTaggedRows] = useState<TaggedEntrySummary[]>([]);
  const [tagJeId, setTagJeId] = useState(entries[0]?.id ?? "");
  const [newTagInput, setNewTagInput] = useState("");

  // 5. Drag-and-drop Receipt Vault
  const [attachments, setAttachments] = useState<DocumentAttachment[]>([]);
  const [vaultJeId, setVaultJeId] = useState("");
  const [dragActive, setDragActive] = useState(false);
  const [previewDoc, setPreviewDoc] = useState<DocumentAttachment | null>(null);

  // 6. Backups & App Lock PIN
  const [backups, setBackups] = useState<LocalBackupEntry[]>([]);
  const [backupLabel, setBackupLabel] = useState("");
  const [hasLockPin, setHasLockPin] = useState(false);
  const [newLockPin, setNewLockPin] = useState("");

  const loadTabData = useCallback(async () => {
    try {
      const [fc, gl, sim, al, tg, tr, att, bks, locked] = await Promise.all([
        ledgerApi.getCashFlowForecast(horizonDays),
        ledgerApi.listFinancialGoals(),
        ledgerApi.calculateDebtPayoffPlan(
          parseDollarsToCents(debtExtraStr || "0"),
          debtStrategy
        ),
        ledgerApi.getSmartAlerts(),
        ledgerApi.listAllTags(),
        ledgerApi.searchTransactionsByTag(activeTag),
        ledgerApi.listAllAttachments(),
        ledgerApi.listLocalBackups(),
        ledgerApi.hasAppLockPin(),
      ]);
      setForecast(fc);
      setGoals(gl);
      setDebtSim(sim);
      setAlerts(al);
      setTags(tg);
      setTaggedRows(tr);
      setAttachments(att);
      setBackups(bks);
      setHasLockPin(locked);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }, [horizonDays, debtExtraStr, debtStrategy, activeTag]);

  useEffect(() => {
    void loadTabData();
  }, [loadTabData]);

  const handleSaveGoal = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await ledgerApi.upsertFinancialGoal({
        id: null,
        name: goalName,
        goal_type: goalType,
        target_cents: parseDollarsToCents(goalTargetStr || "0"),
        current_cents: parseDollarsToCents(goalCurrentStr || "0"),
        linked_account_id: goalLinkedAcct || null,
        monthly_contribution_cents: parseDollarsToCents(goalMonthlyStr || "0"),
        interest_rate_bps: Math.round((Number(goalAprPct) || 0) * 100),
        target_date: todayIsoDate(),
        notes: "",
      });
      setGoalName("");
      setBanner(`Saved ${goalType.toLowerCase()} goal "${goalName}".`);
      await loadTabData();
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const handleAddTag = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!tagJeId || !newTagInput.trim()) return;
    setError(null);
    try {
      await ledgerApi.addTransactionTag("JOURNAL_ENTRY", tagJeId, newTagInput);
      setNewTagInput("");
      setBanner("Added tag.");
      await loadTabData();
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const uploadVaultFiles = async (files: FileList | null) => {
    if (!files || files.length === 0) return;
    setError(null);
    for (const f of Array.from(files)) {
      const b64 = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => {
          const s = String(reader.result || "");
          resolve(s.includes(",") ? s.split(",")[1] : s);
        };
        reader.onerror = () => reject(reader.error);
        reader.readAsDataURL(f);
      });
      await ledgerApi.addDocumentAttachment({
        entity_type: vaultJeId ? "JOURNAL_ENTRY" : "RECEIPT_VAULT",
        entity_id: vaultJeId || "vault",
        file_name: f.name,
        mime_type: f.type || "application/octet-stream",
        content_base64: b64,
        notes: vaultJeId ? "Attached to Journal Entry" : "Receipt Vault upload",
      });
    }
    setBanner(`Uploaded ${files.length} file(s) to Receipt Vault.`);
    await loadTabData();
  };

  const handleCreateBackup = async () => {
    setError(null);
    try {
      const bk = await ledgerApi.createLocalBackup(backupLabel || null);
      setBackupLabel("");
      setBanner(`Created snapshot backup: ${bk.file_name}`);
      await loadTabData();
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const handleRestoreBackup = async (bk: LocalBackupEntry) => {
    setError(null);
    try {
      await ledgerApi.restoreLocalBackup(bk.path);
      setBanner(
        `Restored backup ${bk.file_name} (a pre-restore safety snapshot was saved first).`
      );
      await onRefreshLedger();
      await loadTabData();
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const handleSavePin = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await ledgerApi.setAppLockPin(newLockPin);
      setHasLockPin(newLockPin.trim().length > 0);
      setNewLockPin("");
      setBanner(
        newLockPin.trim()
          ? "App Lock PIN enabled."
          : "App Lock PIN cleared."
      );
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  return (
    <div className="space-y-5">
      {/* Header & Tabs */}
      <div className="rounded-2xl border border-slate-800 bg-slate-900/75 p-5 flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-lg font-bold text-slate-100 flex items-center gap-2">
            <TrendingUp className="w-5 h-5 text-emerald-400" />
            Forecasting, Goals, Vault, Tags &amp; Safety
          </h1>
          <p className="text-xs text-slate-400 mt-0.5">
            Cash flow projections, Snowball vs. Avalanche debt planning, smart alerts, #tags, receipt vault &amp; local backups
          </p>
        </div>

        <div className="flex flex-wrap gap-1.5 bg-slate-950 p-1 rounded-xl border border-slate-800">
          {(
            [
              { id: "FORECAST", label: "Cash Forecast", icon: TrendingUp },
              { id: "GOALS_DEBT", label: "Goals & Debt", icon: Target },
              {
                id: "ALERTS",
                label: `Smart Alerts (${alerts.length})`,
                icon: AlertTriangle,
              },
              { id: "TAGS", label: "Tags (#)", icon: Hash },
              {
                id: "VAULT",
                label: `Receipt Vault (${attachments.length})`,
                icon: Archive,
              },
              { id: "BACKUPS_LOCK", label: "Backups & Lock", icon: Database },
            ] as const
          ).map((t) => {
            const Icon = t.icon;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => setSubTab(t.id)}
                className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
                  subTab === t.id
                    ? "bg-emerald-500 text-slate-950"
                    : "text-slate-300 hover:bg-slate-800"
                }`}
              >
                <Icon className="w-3.5 h-3.5" />
                {t.label}
              </button>
            );
          })}
        </div>
      </div>

      {(banner || error) && (
        <div
          className={`px-4 py-2.5 rounded-xl text-xs font-medium flex justify-between ${
            error
              ? "bg-rose-950/60 border border-rose-500/40 text-rose-200"
              : "bg-emerald-950/50 border border-emerald-500/40 text-emerald-200"
          }`}
        >
          <span>{error || banner}</span>
          <button
            type="button"
            onClick={() => {
              setBanner(null);
              setError(null);
            }}
            className="opacity-70 hover:opacity-100 cursor-pointer"
          >
            Dismiss
          </button>
        </div>
      )}

      {/* TAB 1: CASH FLOW FORECAST */}
      {subTab === "FORECAST" && forecast && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="inline-flex bg-slate-900 border border-slate-800 p-1 rounded-xl gap-1">
              {([30, 60, 90] as const).map((d) => (
                <button
                  key={d}
                  type="button"
                  onClick={() => setHorizonDays(d)}
                  className={`px-3 py-1 rounded-lg text-xs font-bold cursor-pointer ${
                    horizonDays === d
                      ? "bg-sky-500 text-slate-950"
                      : "text-slate-300 hover:bg-slate-800"
                  }`}
                >
                  {d}-Day Horizon
                </button>
              ))}
            </div>
            <div className="flex gap-2">
              <button
                type="button"
                onClick={() =>
                  exportToCsv(
                    `cash-forecast-${horizonDays}d.csv`,
                    ["Date", "Event", "Type", "Signed Amount"],
                    forecast.events.map((e) => [
                      e.date,
                      e.label,
                      e.source_type,
                      (e.amount_cents / 100).toFixed(2),
                    ])
                  )
                }
                className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs text-sky-300 cursor-pointer"
              >
                <Download className="w-3.5 h-3.5" /> Export CSV
              </button>
              <button
                type="button"
                onClick={() =>
                  exportToExcel(
                    `cash-forecast-${horizonDays}d.xls`,
                    "CashForecast",
                    ["Date", "Event", "Type", "Amount"],
                    forecast.events.map((e) => [
                      e.date,
                      e.label,
                      e.source_type,
                      Number((e.amount_cents / 100).toFixed(2)),
                    ])
                  )
                }
                className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs text-emerald-300 cursor-pointer"
              >
                <Download className="w-3.5 h-3.5" /> Export Excel
              </button>
            </div>
          </div>

          <div className="grid grid-cols-2 md:grid-cols-4 gap-3 text-xs">
            <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
              <div className="text-slate-400">Starting Bank Cash</div>
              <div className="text-lg font-mono font-bold text-slate-100 mt-1">
                {formatCents(forecast.starting_cash_cents)}
              </div>
            </div>
            <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
              <div className="text-slate-400">Projected Inflows</div>
              <div className="text-lg font-mono font-bold text-emerald-400 mt-1">
                +{formatCents(forecast.total_inflows_cents)}
              </div>
            </div>
            <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
              <div className="text-slate-400">Projected Outflows</div>
              <div className="text-lg font-mono font-bold text-rose-400 mt-1">
                -{formatCents(forecast.total_outflows_cents)}
              </div>
            </div>
            <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
              <div className="text-slate-400">Ending Cash ({horizonDays}d)</div>
              <div
                className={`text-lg font-mono font-bold mt-1 ${
                  forecast.cash_dip_warning
                    ? "text-rose-400"
                    : "text-sky-300"
                }`}
              >
                {formatCents(forecast.ending_cash_cents)}
              </div>
            </div>
          </div>

          {/* Forecast Line Chart */}
          <div className="p-4 rounded-2xl border border-slate-800 bg-slate-900/60">
            {(() => {
              const pts = forecast.points;
              const minB = Math.min(...pts.map((p) => p.balance_cents), 0);
              const maxB = Math.max(...pts.map((p) => p.balance_cents), 100);
              const span = Math.max(1, maxB - minB);
              const poly = pts
                .map((p, i) => {
                  const x = pts.length > 1 ? (i / (pts.length - 1)) * 600 : 300;
                  const y = 135 - ((p.balance_cents - minB) / span) * 115;
                  return `${x.toFixed(1)},${y.toFixed(1)}`;
                })
                .join(" ");
              return (
                <svg viewBox="0 0 600 150" className="w-full h-40">
                  <polyline
                    fill="none"
                    stroke={forecast.cash_dip_warning ? "#f43f5e" : "#10b981"}
                    strokeWidth="3"
                    points={poly}
                  />
                </svg>
              );
            })()}
          </div>

          {/* Upcoming Events Table */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/60 overflow-hidden">
            <table className="w-full text-xs text-left">
              <thead className="bg-slate-950 text-slate-400 text-[10px] uppercase">
                <tr>
                  <th className="py-2 px-3">Date</th>
                  <th className="py-2 px-3">Scheduled Event</th>
                  <th className="py-2 px-3">Source</th>
                  <th className="py-2 px-3 text-right">Cash Impact</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {forecast.events.map((ev, i) => (
                  <tr key={i}>
                    <td className="py-2 px-3 font-mono">{ev.date}</td>
                    <td className="py-2 px-3 text-slate-200">{ev.label}</td>
                    <td className="py-2 px-3 font-mono text-[10px] text-slate-400">
                      {ev.source_type}
                    </td>
                    <td
                      className={`py-2 px-3 text-right font-mono font-bold ${
                        ev.amount_cents >= 0
                          ? "text-emerald-400"
                          : "text-rose-400"
                      }`}
                    >
                      {ev.amount_cents >= 0 ? "+" : ""}
                      {formatCents(ev.amount_cents)}
                    </td>
                  </tr>
                ))}
                {forecast.events.length === 0 && (
                  <tr>
                    <td colSpan={4} className="py-6 text-center text-slate-500">
                      No open invoices, unpaid bills, or recurring items in this window.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* TAB 2: GOALS & DEBT PAYOFF PLANNER */}
      {subTab === "GOALS_DEBT" && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
          <div className="lg:col-span-6 space-y-4">
            <form
              onSubmit={handleSaveGoal}
              className="p-4 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-3"
            >
              <h3 className="text-sm font-bold text-slate-100 flex items-center gap-2">
                <Plus className="w-4 h-4 text-emerald-400" />
                Add Savings Goal or Debt Payoff Target
              </h3>
              <div className="grid grid-cols-2 gap-2 text-xs">
                <input
                  required
                  value={goalName}
                  onChange={(e) => setGoalName(e.target.value)}
                  placeholder="Goal Name (e.g., Emergency Fund)"
                  className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-100"
                />
                <select
                  value={goalType}
                  onChange={(e) =>
                    setGoalType(e.target.value as "SAVINGS" | "DEBT")
                  }
                  className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-100"
                >
                  <option value="SAVINGS">Savings Goal</option>
                  <option value="DEBT">Debt Payoff Target</option>
                </select>
                <input
                  value={goalTargetStr}
                  onChange={(e) => setGoalTargetStr(e.target.value)}
                  placeholder="Target Amount ($)"
                  className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-slate-100"
                />
                <input
                  value={goalCurrentStr}
                  onChange={(e) => setGoalCurrentStr(e.target.value)}
                  placeholder="Current Balance ($)"
                  className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-slate-100"
                />
                <input
                  value={goalMonthlyStr}
                  onChange={(e) => setGoalMonthlyStr(e.target.value)}
                  placeholder="Monthly Contribution ($)"
                  className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-slate-100"
                />
                <input
                  value={goalAprPct}
                  onChange={(e) => setGoalAprPct(e.target.value)}
                  placeholder="APR % (for Debt)"
                  className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-slate-100"
                />
              </div>
              <div className="flex gap-2">
                <select
                  value={goalLinkedAcct}
                  onChange={(e) => setGoalLinkedAcct(e.target.value)}
                  className="flex-1 px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                >
                  <option value="">
                    (Optional) Sync live balance from Ledger account...
                  </option>
                  {accounts.map((a) => (
                    <option key={a.account.id} value={a.account.id}>
                      {a.account.code} · {a.account.name}
                    </option>
                  ))}
                </select>
                <button
                  type="submit"
                  className="px-4 py-1.5 rounded-lg bg-emerald-500 text-slate-950 text-xs font-bold cursor-pointer"
                >
                  Save Goal
                </button>
              </div>
            </form>

            <div className="space-y-2.5">
              {goals.map((g) => {
                const pct =
                  g.target_cents > 0
                    ? Math.min(
                        100,
                        Math.round((g.current_cents / g.target_cents) * 100)
                      )
                    : 0;
                return (
                  <div
                    key={g.id}
                    className="p-4 rounded-xl border border-slate-800 bg-slate-900/60 space-y-2"
                  >
                    <div className="flex justify-between items-center text-xs">
                      <span className="font-bold text-slate-100">
                        {g.name}{" "}
                        <span className="ml-1 px-1.5 py-0.2 rounded bg-slate-800 text-[10px] text-slate-300">
                          {g.goal_type}
                        </span>
                      </span>
                      <button
                        type="button"
                        onClick={() =>
                          void ledgerApi.deleteFinancialGoal(g.id).then(loadTabData)
                        }
                        className="text-rose-400 hover:text-rose-300 cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                    <div className="flex justify-between text-xs font-mono">
                      <span className="text-emerald-400">
                        {formatCents(g.current_cents)}
                      </span>
                      <span className="text-slate-400">
                        Goal: {formatCents(g.target_cents)} ({pct}%)
                      </span>
                    </div>
                    <div className="h-2 rounded-full bg-slate-950 overflow-hidden">
                      <div
                        className="h-full bg-emerald-500"
                        style={{ width: `${pct}%` }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          <div className="lg:col-span-6 p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-sm font-bold text-slate-100">
                Debt Payoff Planner (Snowball vs. Avalanche)
              </h3>
              <div className="flex gap-1 bg-slate-950 p-1 rounded-lg border border-slate-800 text-xs">
                {(["AVALANCHE", "SNOWBALL"] as const).map((st) => (
                  <button
                    key={st}
                    type="button"
                    onClick={() => setDebtStrategy(st)}
                    className={`px-2.5 py-1 rounded font-semibold cursor-pointer ${
                      debtStrategy === st
                        ? "bg-amber-500 text-slate-950"
                        : "text-slate-300"
                    }`}
                  >
                    {st === "AVALANCHE"
                      ? "Avalanche (Highest APR)"
                      : "Snowball (Smallest Bal)"}
                  </button>
                ))}
              </div>
            </div>

            <div className="flex items-center gap-3 text-xs">
              <label className="text-slate-400">Extra Monthly Payment ($):</label>
              <input
                value={debtExtraStr}
                onChange={(e) => setDebtExtraStr(e.target.value)}
                className="w-28 px-2.5 py-1 rounded-lg bg-slate-950 border border-slate-800 font-mono text-emerald-300"
              />
            </div>

            {debtSim && (
              <div className="space-y-3">
                <div className="grid grid-cols-3 gap-2 text-xs">
                  <div className="p-2.5 rounded-lg bg-slate-950 border border-slate-800">
                    <div className="text-slate-400 text-[10px]">Total Debt</div>
                    <div className="font-mono font-bold text-amber-300">
                      {formatCents(debtSim.total_debt_cents)}
                    </div>
                  </div>
                  <div className="p-2.5 rounded-lg bg-slate-950 border border-slate-800">
                    <div className="text-slate-400 text-[10px]">
                      Debt-Free In
                    </div>
                    <div className="font-mono font-bold text-emerald-400">
                      {debtSim.months_to_debt_free} mo
                    </div>
                  </div>
                  <div className="p-2.5 rounded-lg bg-slate-950 border border-slate-800">
                    <div className="text-slate-400 text-[10px]">
                      Interest Paid
                    </div>
                    <div className="font-mono font-bold text-sky-300">
                      {formatCents(debtSim.total_interest_cents)}
                    </div>
                  </div>
                </div>
                <table className="w-full text-xs border border-slate-800 rounded-lg">
                  <thead className="bg-slate-950 text-slate-400 text-[10px] uppercase">
                    <tr>
                      <th className="py-1.5 px-2 text-left">Account</th>
                      <th className="py-1.5 px-2 text-right">Balance</th>
                      <th className="py-1.5 px-2 text-right">APR</th>
                      <th className="py-1.5 px-2 text-right">Payoff</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {debtSim.items.map((it) => (
                      <tr key={it.name}>
                        <td className="py-1.5 px-2 text-slate-200">{it.name}</td>
                        <td className="py-1.5 px-2 text-right font-mono">
                          {formatCents(it.balance_cents)}
                        </td>
                        <td className="py-1.5 px-2 text-right font-mono">
                          {(it.apr_bps / 100).toFixed(2)}%
                        </td>
                        <td className="py-1.5 px-2 text-right font-mono text-emerald-400">
                          Mo {it.payoff_month}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </div>
      )}

      {/* TAB 3: SMART ALERTS */}
      {subTab === "ALERTS" && (
        <div className="space-y-3">
          {alerts.length === 0 ? (
            <div className="p-8 rounded-2xl border border-slate-800 bg-slate-900/60 text-center text-xs text-emerald-400 flex flex-col items-center gap-2">
              <CheckCircle2 className="w-6 h-6" />
              All clear — no duplicates, spending spikes, or past-due items detected.
            </div>
          ) : (
            alerts.map((al) => (
              <div
                key={al.id}
                className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-wrap items-center justify-between gap-3"
              >
                <div className="space-y-0.5">
                  <div className="flex items-center gap-2 text-xs">
                    <span
                      className={`px-2 py-0.5 rounded font-bold text-[10px] ${
                        al.severity === "ALERT"
                          ? "bg-rose-500/20 text-rose-300"
                          : al.severity === "WARNING"
                          ? "bg-amber-500/20 text-amber-300"
                          : "bg-sky-500/20 text-sky-300"
                      }`}
                    >
                      {al.category}
                    </span>
                    <span className="font-bold text-slate-100">{al.title}</span>
                  </div>
                  <div className="text-xs text-slate-400">{al.detail}</div>
                </div>
                <button
                  type="button"
                  onClick={() => onNavigateTab(al.action_tab)}
                  className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-emerald-300 cursor-pointer"
                >
                  Review →
                </button>
              </div>
            ))
          )}
        </div>
      )}

      {/* TAB 4: MULTI-TAGGING */}
      {subTab === "TAGS" && (
        <div className="space-y-4">
          <form
            onSubmit={handleAddTag}
            className="p-4 rounded-2xl border border-slate-800 bg-slate-900/70 flex flex-wrap gap-2 items-center"
          >
            <select
              value={tagJeId}
              onChange={(e) => setTagJeId(e.target.value)}
              className="flex-1 min-w-[240px] px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
            >
              {entries.slice(0, 50).map((je) => (
                <option key={je.id} value={je.id}>
                  {je.entry_number} · {je.entry_date} · {je.memo || "Entry"}
                </option>
              ))}
            </select>
            <input
              value={newTagInput}
              onChange={(e) => setNewTagInput(e.target.value)}
              placeholder="#tax-deductible, #trip-2026..."
              className="px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-white"
            />
            <button
              type="submit"
              className="px-4 py-2 rounded-xl bg-emerald-500 text-slate-950 text-xs font-bold cursor-pointer inline-flex items-center gap-1"
            >
              <Tag className="w-3.5 h-3.5" /> Add Tag
            </button>
          </form>

          <div className="flex flex-wrap gap-1.5">
            <button
              type="button"
              onClick={() => setActiveTag("")}
              className={`px-2.5 py-1 rounded-full text-xs font-semibold cursor-pointer ${
                activeTag === ""
                  ? "bg-sky-500 text-slate-950"
                  : "bg-slate-800 text-slate-300"
              }`}
            >
              All Tagged
            </button>
            {tags.map((t) => (
              <button
                key={t.tag}
                type="button"
                onClick={() => setActiveTag(t.tag)}
                className={`px-2.5 py-1 rounded-full text-xs font-semibold cursor-pointer ${
                  activeTag === t.tag
                    ? "bg-sky-500 text-slate-950"
                    : "bg-slate-800 text-slate-300"
                }`}
              >
                #{t.tag} ({t.count})
              </button>
            ))}
          </div>

          <div className="rounded-xl border border-slate-800 bg-slate-900/60 overflow-hidden">
            <table className="w-full text-xs text-left">
              <thead className="bg-slate-950 text-slate-400 text-[10px] uppercase">
                <tr>
                  <th className="py-2 px-3">Date</th>
                  <th className="py-2 px-3">Ref</th>
                  <th className="py-2 px-3">Memo</th>
                  <th className="py-2 px-3">Tags</th>
                  <th className="py-2 px-3 text-right">Amount</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {taggedRows.map((r) => (
                  <tr key={`${r.entity_type}_${r.entity_id}`}>
                    <td className="py-2 px-3 font-mono">{r.entry_date}</td>
                    <td className="py-2 px-3 font-mono text-sky-300">
                      {r.entry_number}
                    </td>
                    <td className="py-2 px-3">{r.memo}</td>
                    <td className="py-2 px-3">
                      <div className="flex flex-wrap gap-1">
                        {r.tags.map((tg) => (
                          <span
                            key={tg}
                            className="px-1.5 py-0.5 rounded bg-violet-500/20 text-violet-300 text-[10px]"
                          >
                            #{tg}
                          </span>
                        ))}
                      </div>
                    </td>
                    <td className="py-2 px-3 text-right font-mono">
                      {formatCents(r.amount_cents)}
                    </td>
                  </tr>
                ))}
                {taggedRows.length === 0 && (
                  <tr>
                    <td colSpan={5} className="py-6 text-center text-slate-500">
                      No tagged transactions yet.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* TAB 5: DRAG-AND-DROP RECEIPT VAULT */}
      {subTab === "VAULT" && (
        <div className="space-y-4">
          <div className="flex items-center gap-3">
            <select
              value={vaultJeId}
              onChange={(e) => setVaultJeId(e.target.value)}
              className="px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-white"
            >
              <option value="">General Receipt Vault (Unassigned)</option>
              {entries.slice(0, 40).map((je) => (
                <option key={je.id} value={je.id}>
                  Attach to {je.entry_number} · {je.memo || je.entry_date}
                </option>
              ))}
            </select>
          </div>

          <label
            onDragOver={(e) => {
              e.preventDefault();
              setDragActive(true);
            }}
            onDragLeave={() => setDragActive(false)}
            onDrop={(e) => {
              e.preventDefault();
              setDragActive(false);
              void uploadVaultFiles(e.dataTransfer.files);
            }}
            className={`block p-8 rounded-2xl border-2 border-dashed text-center cursor-pointer transition ${
              dragActive
                ? "border-emerald-400 bg-emerald-500/10"
                : "border-slate-700 bg-slate-900/50 hover:border-slate-500"
            }`}
          >
            <input
              type="file"
              multiple
              accept="image/*,.pdf"
              onChange={(e) => void uploadVaultFiles(e.target.files)}
              className="hidden"
            />
            <Upload className="w-7 h-7 text-sky-400 mx-auto mb-2" />
            <div className="text-sm font-bold text-white">
              Drag &amp; Drop PDF / PNG / JPG Receipts Here
            </div>
            <div className="text-xs text-slate-400 mt-1">
              Or click to browse files — stored locally inside your company SQLite vault
            </div>
          </label>

          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
            {attachments.map((att) => (
              <div
                key={att.id}
                className="p-3.5 rounded-xl border border-slate-800 bg-slate-900/70 flex items-center justify-between gap-2 text-xs"
              >
                <div className="flex items-center gap-2.5 min-w-0">
                  <FileText className="w-4 h-4 text-sky-400 shrink-0" />
                  <div className="min-w-0">
                    <div className="font-semibold text-white truncate">
                      {att.file_name}
                    </div>
                    <div className="text-[10px] text-slate-400">
                      {(att.size_bytes / 1024).toFixed(1)} KB ·{" "}
                      {att.entity_type}
                    </div>
                  </div>
                </div>
                <div className="flex gap-1 shrink-0">
                  <button
                    type="button"
                    onClick={() =>
                      void ledgerApi
                        .getAttachmentBase64(att.id)
                        .then(setPreviewDoc)
                    }
                    className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-sky-300 cursor-pointer"
                    title="Preview File"
                  >
                    <Eye className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      void ledgerApi
                        .deleteDocumentAttachment(att.id)
                        .then(loadTabData)
                    }
                    className="p-1.5 rounded-lg bg-slate-800 hover:bg-rose-500/20 text-rose-400 cursor-pointer"
                    title="Delete Receipt"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            ))}
          </div>

          {previewDoc && (
            <div
              className="fixed inset-0 z-50 bg-black/80 flex items-center justify-center p-4"
              onClick={() => setPreviewDoc(null)}
            >
              <div
                className="max-w-3xl w-full max-h-[85vh] rounded-2xl bg-slate-900 border border-slate-700 p-4 space-y-3 overflow-auto"
                onClick={(e) => e.stopPropagation()}
              >
                <div className="flex justify-between items-center text-xs font-bold text-white">
                  <span>{previewDoc.file_name}</span>
                  <button
                    type="button"
                    onClick={() => setPreviewDoc(null)}
                    className="px-2 py-1 rounded bg-slate-800 cursor-pointer"
                  >
                    Close
                  </button>
                </div>
                {previewDoc.mime_type.startsWith("image/") ? (
                  <img
                    src={`data:${previewDoc.mime_type};base64,${previewDoc.content_base64}`}
                    alt={previewDoc.file_name}
                    className="max-h-[70vh] mx-auto rounded-lg"
                  />
                ) : (
                  <iframe
                    src={`data:${previewDoc.mime_type};base64,${previewDoc.content_base64}`}
                    title={previewDoc.file_name}
                    className="w-full h-[70vh] rounded-lg bg-white"
                  />
                )}
              </div>
            </div>
          )}
        </div>
      )}

      {/* TAB 6: LOCAL BACKUPS & APP LOCK PIN */}
      {subTab === "BACKUPS_LOCK" && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
          <div className="lg:col-span-7 p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-sm font-bold text-white flex items-center gap-2">
                <Database className="w-4 h-4 text-emerald-400" />
                Point-in-Time Local Backups
              </h3>
              <button
                type="button"
                onClick={() => void loadTabData()}
                className="p-1.5 rounded-lg bg-slate-800 text-slate-300 cursor-pointer"
              >
                <RefreshCw className="w-3.5 h-3.5" />
              </button>
            </div>

            <div className="flex gap-2">
              <input
                value={backupLabel}
                onChange={(e) => setBackupLabel(e.target.value)}
                placeholder="Backup label (e.g., before_tax_close)"
                className="flex-1 px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-white"
              />
              <button
                type="button"
                onClick={() => void handleCreateBackup()}
                className="px-4 py-2 rounded-xl bg-emerald-500 text-slate-950 text-xs font-bold cursor-pointer"
              >
                Create Snapshot Backup
              </button>
            </div>

            <div className="divide-y divide-slate-800 border border-slate-800 rounded-xl overflow-hidden">
              {backups.map((b) => (
                <div
                  key={b.path}
                  className="px-3.5 py-2.5 bg-slate-950/50 flex items-center justify-between gap-2 text-xs"
                >
                  <div className="min-w-0">
                    <div className="font-mono font-semibold text-white truncate">
                      {b.file_name}
                    </div>
                    <div className="text-[10px] text-slate-400">
                      {(b.size_bytes / 1024).toFixed(1)} KB ·{" "}
                      {b.created_at.slice(0, 19).replace("T", " ")}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => void handleRestoreBackup(b)}
                    className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-amber-500/20 hover:bg-amber-500/30 text-amber-300 text-[11px] font-semibold cursor-pointer"
                  >
                    <RotateCcw className="w-3 h-3" /> Restore
                  </button>
                </div>
              ))}
              {backups.length === 0 && (
                <div className="p-6 text-center text-xs text-slate-500">
                  No backups created yet. Snapshots are saved safely with SQLite VACUUM INTO.
                </div>
              )}
            </div>
          </div>

          <form
            onSubmit={handleSavePin}
            className="lg:col-span-5 p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-4 h-fit"
          >
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold text-white flex items-center gap-2">
                <KeyRound className="w-4 h-4 text-amber-400" />
                App Lock Screen (PIN / Password)
              </h3>
              <span className="text-[11px] text-slate-400">
                {hasLockPin ? "Protected" : "Off"}
              </span>
            </div>
            <p className="text-xs text-slate-400">
              Lock access to this company file when stepping away from your computer. Leave blank and save to remove the lock.
            </p>
            <input
              type="password"
              value={newLockPin}
              onChange={(e) => setNewLockPin(e.target.value)}
              placeholder="New PIN / password (blank clears)..."
              className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-white"
            />
            <div className="flex gap-2">
              <button
                type="submit"
                className="flex-1 py-2 rounded-xl bg-amber-600 hover:bg-amber-500 text-xs font-bold text-white cursor-pointer"
              >
                Save App Lock PIN
              </button>
              {hasLockPin && (
                <button
                  type="button"
                  onClick={onLockApp}
                  className="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-emerald-300 inline-flex items-center gap-1 cursor-pointer"
                >
                  <Lock className="w-3.5 h-3.5" /> Lock Now
                </button>
              )}
            </div>
          </form>
        </div>
      )}
    </div>
  );
};
