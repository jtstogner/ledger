import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  ArrowDownLeft,
  ArrowRight,
  ArrowRightLeft,
  ArrowUpRight,
  BarChart3,
  Briefcase,
  CalendarClock,
  CheckCircle2,
  CreditCard,
  Landmark,
  PieChart,
  Plus,
  RefreshCw,
  ScrollText,
  TrendingUp,
  Wallet,
} from "lucide-react";
import {
  AccountWithBalance,
  CompanyMetadata,
  JournalEntry,
  MemorizedTransaction,
  ProfitAndLossReport,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

interface Props {
  company: CompanyMetadata | null;
  accounts: AccountWithBalance[];
  entries: JournalEntry[];
  onNavigateTab: (
    tab: "HOME" | "COA" | "BANKING" | "COMPANY_OPS" | "REGISTER" | "REPORTS",
    options?: {
      accountId?: string;
      bankingSubTab?: "RECONCILE" | "BANK_FEEDS" | "RULES" | "TRANSFERS";
      opsSubTab?:
        | "MEMORIZED"
        | "BUDGETS"
        | "INVENTORY"
        | "SALES_TAX"
        | "TIME_TRACKING"
        | "YEAR_END_CLOSE";
      reportSubTab?: "PNL" | "BS" | "CF" | "TB" | "GL";
    }
  ) => void;
  onSwitchToBusiness: () => void;
  onRefresh: () => Promise<void>;
}

type QuickEntryMode = "EXPENSE" | "INCOME" | "TRANSFER";

export const PersonalFinanceView: React.FC<Props> = ({
  company,
  accounts,
  entries,
  onNavigateTab,
  onSwitchToBusiness,
  onRefresh,
}) => {
  const [pnl, setPnl] = useState<ProfitAndLossReport | null>(null);
  const [memorized, setMemorized] = useState<MemorizedTransaction[]>([]);
  const [txMode, setTxMode] = useState<QuickEntryMode>("EXPENSE");
  const [txDate, setTxDate] = useState(todayIsoDate);
  const [txPayee, setTxPayee] = useState("");
  const [txAmountStr, setTxAmountStr] = useState("");
  const [paymentAcctId, setPaymentAcctId] = useState("");
  const [categoryAcctId, setCategoryAcctId] = useState("");
  const [saving, setSaving] = useState(false);
  const [banner, setBanner] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const monthRange = useMemo(() => {
    const now = new Date();
    const y = now.getFullYear();
    const m = now.getMonth() + 1;
    const lastDay = new Date(y, m, 0).getDate();
    const ym = `${y}-${String(m).padStart(2, "0")}`;
    return {
      label: now.toLocaleDateString("en-US", { month: "long", year: "numeric" }),
      start: `${ym}-01`,
      end: `${ym}-${String(lastDay).padStart(2, "0")}`,
    };
  }, []);

  const loadPersonalWidgets = useCallback(async () => {
    try {
      const [report, memList] = await Promise.all([
        ledgerApi.getProfitAndLoss(
          monthRange.start,
          monthRange.end,
          "Accrual",
          "Sqlite"
        ),
        ledgerApi.listMemorizedTransactions(),
      ]);
      setPnl(report);
      setMemorized(memList.filter((m) => m.is_active));
    } catch {
      // keep existing widget state if backend call fails
    }
  }, [monthRange.end, monthRange.start]);

  useEffect(() => {
    void loadPersonalWidgets();
  }, [loadPersonalWidgets, entries.length]);

  const paymentAccounts = useMemo(
    () =>
      accounts.filter(
        (a) =>
          a.account.is_active &&
          (a.account.account_subtype === "Bank" ||
            a.account.account_subtype === "CreditCard")
      ),
    [accounts]
  );

  const accountTypeById = useMemo(() => {
    const m = new Map<string, string>();
    for (const a of accounts) {
      m.set(a.account.id, a.account.account_type);
    }
    return m;
  }, [accounts]);

  const expenseCategories = useMemo(
    () =>
      accounts.filter(
        (a) => a.account.is_active && a.account.account_type === "Expense"
      ),
    [accounts]
  );

  const incomeCategories = useMemo(
    () =>
      accounts.filter(
        (a) => a.account.is_active && a.account.account_type === "Revenue"
      ),
    [accounts]
  );

  const transferDestinations = useMemo(
    () =>
      accounts.filter(
        (a) =>
          a.account.is_active &&
          (a.account.account_type === "Asset" ||
            a.account.account_type === "Liability")
      ),
    [accounts]
  );

  useEffect(() => {
    if (!paymentAcctId && paymentAccounts.length > 0) {
      setPaymentAcctId(paymentAccounts[0].account.id);
    }
  }, [paymentAcctId, paymentAccounts]);

  useEffect(() => {
    const list =
      txMode === "EXPENSE"
        ? expenseCategories
        : txMode === "INCOME"
        ? incomeCategories
        : transferDestinations.filter((a) => a.account.id !== paymentAcctId);
    if (list.length > 0 && !list.some((a) => a.account.id === categoryAcctId)) {
      const preferred =
        txMode === "EXPENSE"
          ? list.find((a) => /grocer|dining|expense/i.test(a.account.name)) ?? list[0]
          : list[0];
      setCategoryAcctId(preferred.account.id);
    }
  }, [
    txMode,
    expenseCategories,
    incomeCategories,
    transferDestinations,
    paymentAcctId,
    categoryAcctId,
  ]);

  const metrics = useMemo(() => {
    const cashBank = accounts
      .filter((a) => a.account.account_subtype === "Bank")
      .reduce((s, a) => s + a.balance_cents, 0);
    const totalAssets = accounts
      .filter((a) => a.account.account_type === "Asset")
      .reduce((s, a) => s + a.balance_cents, 0);
    const totalDebts = accounts
      .filter((a) => a.account.account_type === "Liability")
      .reduce((s, a) => s + a.balance_cents, 0);
    const creditCards = accounts
      .filter((a) => a.account.account_subtype === "CreditCard")
      .reduce((s, a) => s + a.balance_cents, 0);
    const investmentsAndAssets = accounts
      .filter(
        (a) =>
          a.account.account_type === "Asset" &&
          a.account.account_subtype !== "Bank"
      )
      .reduce((s, a) => s + a.balance_cents, 0);

    const monthIncome =
      (pnl?.total_income_cents ?? 0) + (pnl?.total_other_income_cents ?? 0);
    const monthSpending =
      (pnl?.total_expense_cents ?? 0) +
      (pnl?.total_cogs_cents ?? 0) +
      (pnl?.total_other_expense_cents ?? 0);
    const monthNet = monthIncome - monthSpending;
    const savingsRatePct =
      monthIncome > 0
        ? Math.round(((monthIncome - monthSpending) / monthIncome) * 100)
        : 0;

    return {
      netWorth: totalAssets - totalDebts,
      cashBank,
      totalDebts,
      creditCards,
      investmentsAndAssets,
      monthIncome,
      monthSpending,
      monthNet,
      savingsRatePct,
    };
  }, [accounts, pnl]);

  const spendingCategories = useMemo(() => {
    const rows = (pnl?.expense_rows ?? []).filter((r) => r.amount_cents > 0);
    return [...rows].sort((a, b) => b.amount_cents - a.amount_cents).slice(0, 8);
  }, [pnl]);

  const recentActivity = useMemo(() => {
    return entries.filter((e) => e.status === "Posted").slice(0, 12);
  }, [entries]);

  const accountGroups = useMemo(() => {
    return {
      bank: accounts.filter(
        (a) => a.account.is_active && a.account.account_subtype === "Bank"
      ),
      cards: accounts.filter(
        (a) =>
          a.account.is_active && a.account.account_subtype === "CreditCard"
      ),
      assets: accounts.filter(
        (a) =>
          a.account.is_active &&
          a.account.account_type === "Asset" &&
          a.account.account_subtype !== "Bank"
      ),
      loans: accounts.filter(
        (a) =>
          a.account.is_active &&
          a.account.account_type === "Liability" &&
          a.account.account_subtype !== "CreditCard"
      ),
    };
  }, [accounts]);

  const primaryChecking =
    accountGroups.bank[0] ?? paymentAccounts[0] ?? accounts[0];

  const handleQuickAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBanner(null);

    const amountCents = parseDollarsToCents(txAmountStr);
    if (amountCents <= 0) {
      setError("Enter an amount greater than $0.00.");
      return;
    }
    if (!paymentAcctId || !categoryAcctId) {
      setError("Select both an account and a category.");
      return;
    }
    if (txMode === "TRANSFER" && paymentAcctId === categoryAcctId) {
      setError("Choose two different accounts for a transfer.");
      return;
    }

    const memo =
      txPayee.trim() ||
      (txMode === "EXPENSE"
        ? "Personal Expense"
        : txMode === "INCOME"
        ? "Personal Income"
        : "Account Transfer");

    const lines =
      txMode === "EXPENSE"
        ? [
            {
              account_id: categoryAcctId,
              description: memo,
              debit_cents: amountCents,
              credit_cents: 0,
            },
            {
              account_id: paymentAcctId,
              description: memo,
              debit_cents: 0,
              credit_cents: amountCents,
            },
          ]
        : txMode === "INCOME"
        ? [
            {
              account_id: paymentAcctId,
              description: memo,
              debit_cents: amountCents,
              credit_cents: 0,
            },
            {
              account_id: categoryAcctId,
              description: memo,
              debit_cents: 0,
              credit_cents: amountCents,
            },
          ]
        : [
            {
              account_id: categoryAcctId,
              description: memo,
              debit_cents: amountCents,
              credit_cents: 0,
            },
            {
              account_id: paymentAcctId,
              description: memo,
              debit_cents: 0,
              credit_cents: amountCents,
            },
          ];

    const sourceType =
      txMode === "EXPENSE"
        ? "PERSONAL_EXPENSE"
        : txMode === "INCOME"
        ? "PERSONAL_INCOME"
        : "TRANSFER";

    setSaving(true);
    try {
      await ledgerApi.createJournalEntry({
        entry_number: null,
        entry_date: txDate,
        memo,
        post_immediately: true,
        source_type: sourceType,
        lines,
      });
      setTxPayee("");
      setTxAmountStr("");
      setBanner(
        `Saved ${txMode.toLowerCase()}: "${memo}" (${formatCents(amountCents)}).`
      );
      await onRefresh();
      await loadPersonalWidgets();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleLogMemorized = async (m: MemorizedTransaction) => {
    setError(null);
    setBanner(null);
    try {
      await ledgerApi.postMemorizedTransaction(m.id, todayIsoDate());
      setBanner(
        `Logged recurring bill "${m.name}" (${formatCents(m.total_amount_cents)}).`
      );
      await onRefresh();
      await loadPersonalWidgets();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const categoryOptions =
    txMode === "EXPENSE"
      ? expenseCategories
      : txMode === "INCOME"
      ? incomeCategories
      : transferDestinations.filter((a) => a.account.id !== paymentAcctId);

  return (
    <div className="space-y-6">
      {/* Header Banner */}
      <div className="rounded-2xl border border-slate-800 bg-gradient-to-r from-slate-900 via-slate-900/95 to-violet-950/30 p-5 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="inline-flex items-center gap-2 px-2.5 py-0.5 rounded-full bg-violet-500/15 border border-violet-500/30 text-[11px] font-semibold text-violet-300 mb-2">
            <Wallet className="w-3.5 h-3.5" />
            Personal Finance View
          </div>
          <h1 className="text-xl font-bold text-slate-100 tracking-tight">
            {company?.name ?? "My Personal Finances"}
          </h1>
          <p className="text-xs text-slate-400 mt-0.5">
            {monthRange.label} snapshot · Net worth, everyday spending, cash flow &amp; recurring bills in one simple view
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() =>
              onNavigateTab("REGISTER", {
                accountId: primaryChecking?.account.id,
              })
            }
            className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-slate-200 cursor-pointer"
          >
            <ScrollText className="w-3.5 h-3.5 text-sky-400" />
            Checkbook Register
          </button>
          <button
            type="button"
            onClick={onSwitchToBusiness}
            className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl bg-slate-950 hover:bg-slate-800 border border-slate-700 text-xs font-semibold text-slate-300 cursor-pointer"
          >
            <Briefcase className="w-3.5 h-3.5 text-emerald-400" />
            Business View
          </button>
        </div>
      </div>

      {/* 4 KPI Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-4">
        <div className="p-4 rounded-2xl border border-slate-800 bg-slate-900/70">
          <div className="flex items-center justify-between text-[11px] font-semibold text-slate-400 uppercase tracking-wider">
            <span>Net Worth</span>
            <TrendingUp className="w-4 h-4 text-emerald-400" />
          </div>
          <div
            className={`text-2xl font-mono font-bold mt-2 ${
              metrics.netWorth >= 0 ? "text-emerald-400" : "text-rose-400"
            }`}
          >
            {formatCents(metrics.netWorth)}
          </div>
          <div className="text-[11px] text-slate-400 mt-1">
            Assets {formatCents(metrics.cashBank + metrics.investmentsAndAssets)} · Debt{" "}
            {formatCents(metrics.totalDebts)}
          </div>
        </div>

        <div className="p-4 rounded-2xl border border-slate-800 bg-slate-900/70">
          <div className="flex items-center justify-between text-[11px] font-semibold text-slate-400 uppercase tracking-wider">
            <span>Cash &amp; Bank</span>
            <Landmark className="w-4 h-4 text-sky-400" />
          </div>
          <div className="text-2xl font-mono font-bold text-sky-300 mt-2">
            {formatCents(metrics.cashBank)}
          </div>
          <div className="text-[11px] text-slate-400 mt-1">
            Across {accountGroups.bank.length} checking, savings &amp; cash account(s)
          </div>
        </div>

        <div className="p-4 rounded-2xl border border-slate-800 bg-slate-900/70">
          <div className="flex items-center justify-between text-[11px] font-semibold text-slate-400 uppercase tracking-wider">
            <span>Credit Cards &amp; Debt</span>
            <CreditCard className="w-4 h-4 text-amber-400" />
          </div>
          <div className="text-2xl font-mono font-bold text-amber-300 mt-2">
            {formatCents(metrics.totalDebts)}
          </div>
          <div className="text-[11px] text-slate-400 mt-1">
            Cards: {formatCents(metrics.creditCards)} · Loans:{" "}
            {formatCents(metrics.totalDebts - metrics.creditCards)}
          </div>
        </div>

        <div className="p-4 rounded-2xl border border-slate-800 bg-slate-900/70">
          <div className="flex items-center justify-between text-[11px] font-semibold text-slate-400 uppercase tracking-wider">
            <span>This Month Cash Flow</span>
            <PieChart className="w-4 h-4 text-violet-400" />
          </div>
          <div
            className={`text-2xl font-mono font-bold mt-2 ${
              metrics.monthNet >= 0 ? "text-emerald-400" : "text-rose-400"
            }`}
          >
            {metrics.monthNet >= 0 ? "+" : ""}
            {formatCents(metrics.monthNet)}
          </div>
          <div className="text-[11px] text-slate-400 mt-1">
            In {formatCents(metrics.monthIncome)} · Out {formatCents(metrics.monthSpending)} ·{" "}
            <span className="text-violet-300 font-semibold">
              {metrics.savingsRatePct}% saved
            </span>
          </div>
        </div>
      </div>

      {/* Quick-Add Transaction Bar */}
      <form
        onSubmit={handleQuickAdd}
        className="rounded-2xl border border-slate-800 bg-slate-900/80 p-5 space-y-4"
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-sm font-bold text-slate-100 flex items-center gap-2">
              <Plus className="w-4 h-4 text-violet-400" />
              Quick-Add Transaction
            </h2>
            <p className="text-[11px] text-slate-400">
              Record everyday spending, paychecks, or transfers without debits &amp; credits
            </p>
          </div>
          <div className="inline-flex p-1 rounded-xl bg-slate-950 border border-slate-800 text-xs font-semibold">
            {(
              [
                { id: "EXPENSE", label: "Expense", icon: ArrowUpRight },
                { id: "INCOME", label: "Income", icon: ArrowDownLeft },
                { id: "TRANSFER", label: "Transfer", icon: ArrowRightLeft },
              ] as const
            ).map((m) => {
              const Icon = m.icon;
              return (
                <button
                  key={m.id}
                  type="button"
                  onClick={() => setTxMode(m.id)}
                  className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg cursor-pointer transition ${
                    txMode === m.id
                      ? m.id === "EXPENSE"
                        ? "bg-rose-500 text-white"
                        : m.id === "INCOME"
                        ? "bg-emerald-500 text-slate-950"
                        : "bg-sky-500 text-slate-950"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  {m.label}
                </button>
              );
            })}
          </div>
        </div>

        {(banner || error) && (
          <div
            className={`px-3 py-2 rounded-xl text-xs font-medium flex items-center justify-between ${
              error
                ? "bg-rose-500/15 border border-rose-500/30 text-rose-300"
                : "bg-emerald-500/15 border border-emerald-500/30 text-emerald-300"
            }`}
          >
            <span>{error || banner}</span>
            <button
              type="button"
              onClick={() => {
                setError(null);
                setBanner(null);
              }}
              className="text-[11px] opacity-75 hover:opacity-100 cursor-pointer"
            >
              Dismiss
            </button>
          </div>
        )}

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-6 gap-3 items-end">
          <div>
            <label className="block text-[11px] font-medium text-slate-400 mb-1">
              Date
            </label>
            <input
              type="date"
              value={txDate}
              onChange={(e) => setTxDate(e.target.value)}
              className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs font-mono text-slate-100"
            />
          </div>

          <div className="lg:col-span-2">
            <label className="block text-[11px] font-medium text-slate-400 mb-1">
              Description / Merchant
            </label>
            <input
              type="text"
              value={txPayee}
              onChange={(e) => setTxPayee(e.target.value)}
              placeholder={
                txMode === "EXPENSE"
                  ? "e.g., Trader Joe's, Coffee, Electric Bill..."
                  : txMode === "INCOME"
                  ? "e.g., Paycheck, Freelance Deposit..."
                  : "e.g., Transfer to Savings, Pay Credit Card..."
              }
              className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
            />
          </div>

          <div>
            <label className="block text-[11px] font-medium text-slate-400 mb-1">
              Amount ($)
            </label>
            <input
              type="number"
              step="0.01"
              min="0.01"
              value={txAmountStr}
              onChange={(e) => setTxAmountStr(e.target.value)}
              placeholder="0.00"
              className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs font-mono text-emerald-300"
            />
          </div>

          <div>
            <label className="block text-[11px] font-medium text-slate-400 mb-1">
              {txMode === "INCOME"
                ? "Deposit To"
                : txMode === "TRANSFER"
                ? "From Account"
                : "Paid With"}
            </label>
            <select
              value={paymentAcctId}
              onChange={(e) => setPaymentAcctId(e.target.value)}
              className="w-full px-2.5 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
            >
              {paymentAccounts.map((a) => (
                <option key={a.account.id} value={a.account.id}>
                  {a.account.name}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="block text-[11px] font-medium text-slate-400 mb-1">
              {txMode === "TRANSFER" ? "To Account" : "Category"}
            </label>
            <div className="flex gap-2">
              <select
                value={categoryAcctId}
                onChange={(e) => setCategoryAcctId(e.target.value)}
                className="flex-1 min-w-0 px-2.5 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
              >
                {categoryOptions.map((a) => (
                  <option key={a.account.id} value={a.account.id}>
                    {a.account.name}
                  </option>
                ))}
              </select>
              <button
                type="submit"
                disabled={saving}
                className="px-4 py-2 rounded-xl bg-violet-600 hover:bg-violet-500 disabled:opacity-50 text-xs font-bold text-white cursor-pointer shrink-0"
              >
                {saving ? "Saving..." : "Save"}
              </button>
            </div>
          </div>
        </div>
      </form>

      {/* Main Two-Column Dashboard */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-6">
        {/* Left 7 Cols: Spending by Category + Recent Activity */}
        <div className="xl:col-span-7 space-y-6">
          {/* Monthly Spending by Category */}
          <div className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5 space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <h3 className="text-sm font-bold text-slate-100">
                  Monthly Spending by Category
                </h3>
                <p className="text-[11px] text-slate-400">
                  {monthRange.label} · Total spent:{" "}
                  <span className="font-mono text-slate-200 font-semibold">
                    {formatCents(metrics.monthSpending)}
                  </span>
                </p>
              </div>
              <button
                type="button"
                onClick={() =>
                  onNavigateTab("REPORTS", { reportSubTab: "PNL" })
                }
                className="text-xs font-semibold text-violet-300 hover:text-violet-200 inline-flex items-center gap-1 cursor-pointer"
              >
                Full Spending Report <ArrowRight className="w-3.5 h-3.5" />
              </button>
            </div>

            {spendingCategories.length === 0 ? (
              <div className="py-8 text-center text-xs text-slate-500">
                No expenses recorded for {monthRange.label} yet. Use Quick-Add above to log your first expense.
              </div>
            ) : (
              <div className="space-y-3">
                {spendingCategories.map((row) => {
                  const pct =
                    metrics.monthSpending > 0
                      ? Math.min(
                          100,
                          Math.round(
                            (row.amount_cents / metrics.monthSpending) * 100
                          )
                        )
                      : 0;
                  return (
                    <div key={row.account_id} className="space-y-1">
                      <div className="flex items-center justify-between text-xs">
                        <span className="font-medium text-slate-200">
                          {row.account_name}
                        </span>
                        <span className="font-mono text-slate-300">
                          {formatCents(row.amount_cents)}{" "}
                          <span className="text-[10px] text-slate-500">
                            ({pct}%)
                          </span>
                        </span>
                      </div>
                      <div className="h-2 rounded-full bg-slate-950 overflow-hidden border border-slate-800/80">
                        <div
                          className="h-full rounded-full bg-gradient-to-r from-violet-500 to-sky-400"
                          style={{ width: `${Math.max(3, pct)}%` }}
                        />
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          {/* Recent Activity */}
          <div className="rounded-2xl border border-slate-800 bg-slate-900/60 overflow-hidden">
            <div className="px-5 py-3.5 border-b border-slate-800 flex items-center justify-between">
              <h3 className="text-sm font-bold text-slate-100">Recent Activity</h3>
              <button
                type="button"
                onClick={() =>
                  onNavigateTab("REGISTER", {
                    accountId: primaryChecking?.account.id,
                  })
                }
                className="text-xs font-semibold text-sky-300 hover:text-sky-200 inline-flex items-center gap-1 cursor-pointer"
              >
                Open Checkbook Register <ArrowRight className="w-3.5 h-3.5" />
              </button>
            </div>
            <div className="divide-y divide-slate-800/70">
              {recentActivity.length === 0 ? (
                <div className="p-6 text-center text-xs text-slate-500">
                  No transactions posted yet.
                </div>
              ) : (
                recentActivity.map((je) => {
                  const totalCents = je.lines.reduce(
                    (s, l) => s + l.debit_cents,
                    0
                  );
                  const categoryLine =
                    je.lines.find((l) => {
                      const t = accountTypeById.get(l.account_id);
                      return t === "Expense" || t === "Revenue";
                    }) ?? je.lines[0];
                  const isIncome =
                    je.source_type === "PERSONAL_INCOME" ||
                    (categoryLine
                      ? accountTypeById.get(categoryLine.account_id) ===
                        "Revenue"
                      : false);
                  return (
                    <div
                      key={je.id}
                      className="px-5 py-3 flex items-center justify-between gap-3 hover:bg-slate-800/30 text-xs"
                    >
                      <div className="min-w-0">
                        <div className="font-semibold text-slate-100 truncate">
                          {je.memo || je.entry_number}
                        </div>
                        <div className="text-[11px] text-slate-400 flex items-center gap-2 mt-0.5">
                          <span className="font-mono">{je.entry_date}</span>
                          {categoryLine && (
                            <>
                              <span>·</span>
                              <span className="truncate">
                                {categoryLine.account_name}
                              </span>
                            </>
                          )}
                        </div>
                      </div>
                      <div
                        className={`font-mono font-bold shrink-0 ${
                          isIncome ? "text-emerald-400" : "text-slate-100"
                        }`}
                      >
                        {isIncome ? "+" : ""}
                        {formatCents(totalCents)}
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </div>
        </div>

        {/* Right 5 Cols: My Accounts + Upcoming Recurring Bills + Quick Actions */}
        <div className="xl:col-span-5 space-y-6">
          {/* My Accounts */}
          <div className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5 space-y-4">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold text-slate-100">My Accounts</h3>
              <button
                type="button"
                onClick={() => onNavigateTab("COA")}
                className="text-xs font-semibold text-emerald-400 hover:text-emerald-300 cursor-pointer"
              >
                Manage Accounts →
              </button>
            </div>

            {(
              [
                {
                  title: "Checking & Savings",
                  items: accountGroups.bank,
                  color: "text-sky-300",
                },
                {
                  title: "Credit Cards",
                  items: accountGroups.cards,
                  color: "text-amber-300",
                },
                {
                  title: "Investments & Property",
                  items: accountGroups.assets,
                  color: "text-emerald-300",
                },
                {
                  title: "Loans & Debt",
                  items: accountGroups.loans,
                  color: "text-rose-300",
                },
              ] as const
            )
              .filter((g) => g.items.length > 0)
              .map((grp) => (
                <div key={grp.title} className="space-y-1">
                  <div className="text-[10px] font-bold uppercase tracking-wider text-slate-500 px-1">
                    {grp.title}
                  </div>
                  <div className="space-y-1">
                    {grp.items.map((a) => (
                      <button
                        key={a.account.id}
                        type="button"
                        onClick={() =>
                          onNavigateTab("REGISTER", { accountId: a.account.id })
                        }
                        className="w-full px-3 py-2 rounded-xl bg-slate-950/60 hover:bg-slate-800/70 border border-slate-800/80 flex items-center justify-between text-xs cursor-pointer transition"
                      >
                        <span className="font-medium text-slate-200 truncate">
                          {a.account.name}
                        </span>
                        <span className={`font-mono font-bold ${grp.color}`}>
                          {formatCents(a.balance_cents)}
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              ))}
          </div>

          {/* Upcoming Recurring Bills */}
          <div className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5 space-y-3">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold text-slate-100 flex items-center gap-1.5">
                <CalendarClock className="w-4 h-4 text-purple-400" />
                Upcoming Recurring Bills
              </h3>
              <button
                type="button"
                onClick={() =>
                  onNavigateTab("COMPANY_OPS", { opsSubTab: "MEMORIZED" })
                }
                className="text-xs font-semibold text-purple-300 hover:text-purple-200 cursor-pointer"
              >
                Manage →
              </button>
            </div>
            {memorized.length === 0 ? (
              <div className="text-xs text-slate-500 py-3">
                No recurring personal bills set up yet. Schedule rent, utilities, or paychecks in Recurring Bills.
              </div>
            ) : (
              <div className="space-y-2">
                {memorized.slice(0, 5).map((m) => (
                  <div
                    key={m.id}
                    className="px-3 py-2 rounded-xl bg-slate-950/60 border border-slate-800 flex items-center justify-between gap-2 text-xs"
                  >
                    <div className="min-w-0">
                      <div className="font-semibold text-slate-200 truncate">
                        {m.name}
                      </div>
                      <div className="text-[10px] text-slate-400">
                        {m.frequency} · Next due {m.next_due_date}
                      </div>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <span className="font-mono font-semibold text-slate-200">
                        {formatCents(m.total_amount_cents)}
                      </span>
                      <button
                        type="button"
                        onClick={() => void handleLogMemorized(m)}
                        className="px-2 py-1 rounded-lg bg-emerald-500/15 hover:bg-emerald-500/25 text-emerald-300 text-[11px] font-semibold cursor-pointer"
                      >
                        Log Now
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Quick Actions Grid */}
          <div className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5 space-y-3">
            <h3 className="text-sm font-bold text-slate-100">Quick Actions</h3>
            <div className="grid grid-cols-2 gap-2.5">
              <button
                type="button"
                onClick={() =>
                  onNavigateTab("COMPANY_OPS", { opsSubTab: "BUDGETS" })
                }
                className="p-3 rounded-xl border border-slate-800 bg-slate-950/70 hover:bg-slate-800/80 text-left cursor-pointer transition"
              >
                <BarChart3 className="w-4 h-4 text-violet-400 mb-1.5" />
                <div className="text-xs font-semibold text-slate-100">
                  Monthly Budgets
                </div>
                <div className="text-[10px] text-slate-400">
                  Target vs. Actual
                </div>
              </button>

              <button
                type="button"
                onClick={() =>
                  onNavigateTab("BANKING", { bankingSubTab: "BANK_FEEDS" })
                }
                className="p-3 rounded-xl border border-slate-800 bg-slate-950/70 hover:bg-slate-800/80 text-left cursor-pointer transition"
              >
                <RefreshCw className="w-4 h-4 text-emerald-400 mb-1.5" />
                <div className="text-xs font-semibold text-slate-100">
                  Import Bank / CC
                </div>
                <div className="text-[10px] text-slate-400">
                  .QBO / .OFX / .CSV
                </div>
              </button>

              <button
                type="button"
                onClick={() =>
                  onNavigateTab("BANKING", { bankingSubTab: "RECONCILE" })
                }
                className="p-3 rounded-xl border border-slate-800 bg-slate-950/70 hover:bg-slate-800/80 text-left cursor-pointer transition"
              >
                <CheckCircle2 className="w-4 h-4 text-sky-400 mb-1.5" />
                <div className="text-xs font-semibold text-slate-100">
                  Reconcile Statement
                </div>
                <div className="text-[10px] text-slate-400">
                  Match Bank Balance
                </div>
              </button>

              <button
                type="button"
                onClick={() =>
                  onNavigateTab("REPORTS", { reportSubTab: "BS" })
                }
                className="p-3 rounded-xl border border-slate-800 bg-slate-950/70 hover:bg-slate-800/80 text-left cursor-pointer transition"
              >
                <TrendingUp className="w-4 h-4 text-amber-400 mb-1.5" />
                <div className="text-xs font-semibold text-slate-100">
                  Net Worth Report
                </div>
                <div className="text-[10px] text-slate-400">
                  Assets &amp; Liabilities
                </div>
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
