import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  ArrowDownLeft,
  ArrowRight,
  ArrowRightLeft,
  ArrowUpRight,
  BarChart3,
  Briefcase,
  Calendar,
  CalendarClock,
  CheckCircle2,
  CreditCard,
  Flame,
  Landmark,
  LineChart,
  PieChart,
  Plus,
  RefreshCw,
  ScrollText,
  Split,
  Trash2,
  TrendingUp,
  Wallet,
} from "lucide-react";
import {
  AccountWithBalance,
  BillCalendarReport,
  CompanyMetadata,
  InvestmentHolding,
  JournalEntry,
  MemorizedTransaction,
  NetWorthSnapshot,
  ProfitAndLossReport,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { PersonalEnvelopeFirePanel } from "./PersonalEnvelopeFirePanel";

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
  const [personalTab, setPersonalTab] = useState<
    "OVERVIEW" | "CALENDAR" | "INVESTMENTS" | "ENVELOPES_FIRE"
  >("OVERVIEW");
  const [splitMode, setSplitMode] = useState(false);
  const [splitLines, setSplitLines] = useState<
    { categoryId: string; description: string; amountStr: string }[]
  >([
    { categoryId: "", description: "", amountStr: "" },
    { categoryId: "", description: "", amountStr: "" },
  ]);

  // Calendar state
  const [calYear, setCalYear] = useState(() => new Date().getFullYear());
  const [calMonth, setCalMonth] = useState(() => new Date().getMonth() + 1);
  const [billCalendar, setBillCalendar] = useState<BillCalendarReport | null>(
    null
  );

  // Investments & Net Worth state
  const [holdings, setHoldings] = useState<InvestmentHolding[]>([]);
  const [nwHistory, setNwHistory] = useState<NetWorthSnapshot[]>([]);
  const [holdSymbol, setHoldSymbol] = useState("");
  const [holdName, setHoldName] = useState("");
  const [holdClass, setHoldClass] = useState("EQUITY");
  const [holdSharesStr, setHoldSharesStr] = useState("10");
  const [holdPriceStr, setHoldPriceStr] = useState("100.00");
  const [holdBasisStr, setHoldBasisStr] = useState("900.00");
  const [holdManualStr, setHoldManualStr] = useState("");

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
      const [report, memList, hList, nwList] = await Promise.all([
        ledgerApi.getProfitAndLoss(
          monthRange.start,
          monthRange.end,
          "Accrual",
          "Sqlite"
        ),
        ledgerApi.listMemorizedTransactions(),
        ledgerApi.listInvestmentHoldings(),
        ledgerApi.getNetWorthHistory(6),
      ]);
      setPnl(report);
      setMemorized(memList.filter((m) => m.is_active));
      setHoldings(hList);
      setNwHistory(nwList);
    } catch {
      // keep existing widget state if backend call fails
    }
  }, [monthRange.end, monthRange.start]);

  const loadCalendar = useCallback(async () => {
    try {
      const cal = await ledgerApi.getBillCalendar(calYear, calMonth);
      setBillCalendar(cal);
    } catch {
      // ignore
    }
  }, [calYear, calMonth]);

  useEffect(() => {
    void loadCalendar();
  }, [loadCalendar, entries.length]);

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
      if (splitMode && txMode !== "TRANSFER") {
        const cleanSplits = splitLines
          .map((s) => ({
            category_account_id: s.categoryId || categoryAcctId,
            description: s.description.trim() || txPayee.trim() || "Split Item",
            amount_cents: parseDollarsToCents(s.amountStr),
          }))
          .filter((s) => s.amount_cents > 0 && s.category_account_id);
        if (cleanSplits.length === 0) {
          setError("Enter at least one split line with an amount > $0.00.");
          setSaving(false);
          return;
        }
        await ledgerApi.createSplitTransaction({
          entry_date: txDate,
          payee: txPayee.trim() || "Split Entry",
          memo: txPayee.trim() || "Split Entry",
          direction: txMode === "INCOME" ? "INFLOW" : "OUTFLOW",
          payment_account_id: paymentAcctId,
          splits: cleanSplits,
        });
        const splitTotal = cleanSplits.reduce((a, s) => a + s.amount_cents, 0);
        setTxPayee("");
        setSplitLines([
          { categoryId: "", description: "", amountStr: "" },
          { categoryId: "", description: "", amountStr: "" },
        ]);
        setBanner(
          `Saved ${cleanSplits.length}-line split ${txMode.toLowerCase()} (${formatCents(splitTotal)}).`
        );
      } else {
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
      }
      await onRefresh();
      await loadPersonalWidgets();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleSaveHolding = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (!holdName.trim()) {
      setError("Enter an investment or property holding name.");
      return;
    }
    try {
      const sharesMicros = Math.round((Number(holdSharesStr) || 0) * 1_000_000);
      await ledgerApi.upsertInvestmentHolding({
        id: null,
        account_id: null,
        symbol: holdSymbol.trim() || "ASSET",
        name: holdName.trim(),
        asset_class: holdClass,
        shares_micros: sharesMicros,
        cost_basis_cents: parseDollarsToCents(holdBasisStr || "0"),
        current_price_cents: parseDollarsToCents(holdPriceStr || "0"),
        manual_value_cents: holdManualStr.trim()
          ? parseDollarsToCents(holdManualStr)
          : 0,
        notes: "",
      });
      setHoldSymbol("");
      setHoldName("");
      setHoldManualStr("");
      await loadPersonalWidgets();
      setBanner("Saved investment holding.");
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSnapshotNetWorth = async () => {
    try {
      await ledgerApi.recordNetWorthSnapshot(todayIsoDate());
      await loadPersonalWidgets();
      setBanner("Recorded today's Net Worth snapshot.");
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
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

        <div className="flex flex-wrap items-center gap-2">
          <div className="inline-flex p-1 rounded-xl bg-slate-950 border border-slate-800 text-xs font-semibold mr-1">
            {(
              [
                { id: "OVERVIEW", label: "Overview", icon: Wallet },
                { id: "ENVELOPES_FIRE", label: "Envelopes, Subscriptions & FIRE", icon: Flame },
                { id: "CALENDAR", label: "Bills Calendar", icon: Calendar },
                { id: "INVESTMENTS", label: "Investments & Net Worth", icon: LineChart },
              ] as const
            ).map((t) => {
              const Icon = t.icon;
              return (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => setPersonalTab(t.id)}
                  className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg cursor-pointer transition ${
                    personalTab === t.id
                      ? "bg-violet-500 text-white"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  {t.label}
                </button>
              );
            })}
          </div>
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

      {personalTab === "CALENDAR" && billCalendar && (
        <div className="rounded-2xl border border-slate-800 bg-slate-900/75 p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 className="text-sm font-bold text-white flex items-center gap-2">
                <Calendar className="w-4 h-4 text-sky-400" />
                Bills &amp; Subscriptions Calendar — {billCalendar.month_label}
              </h2>
              <p className="text-xs text-slate-400">
                Recurring paychecks, subscriptions &amp; open bills with projected daily cash balance
              </p>
            </div>
            <div className="flex items-center gap-2 text-xs">
              <button
                type="button"
                onClick={() => {
                  if (calMonth === 1) {
                    setCalYear((y) => y - 1);
                    setCalMonth(12);
                  } else {
                    setCalMonth((m) => m - 1);
                  }
                }}
                className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 cursor-pointer"
              >
                ← Prev
              </button>
              <button
                type="button"
                onClick={() => {
                  if (calMonth === 12) {
                    setCalYear((y) => y + 1);
                    setCalMonth(1);
                  } else {
                    setCalMonth((m) => m + 1);
                  }
                }}
                className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 cursor-pointer"
              >
                Next →
              </button>
            </div>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 text-xs">
            <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
              <div className="text-slate-400">Starting Bank Cash</div>
              <div className="text-base font-mono font-bold text-white">
                {formatCents(billCalendar.starting_cash_cents)}
              </div>
            </div>
            <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
              <div className="text-slate-400">Scheduled Inflows</div>
              <div className="text-base font-mono font-bold text-emerald-400">
                +{formatCents(billCalendar.total_scheduled_inflow_cents)}
              </div>
            </div>
            <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
              <div className="text-slate-400">Scheduled Outflows</div>
              <div className="text-base font-mono font-bold text-rose-400">
                -{formatCents(billCalendar.total_scheduled_outflow_cents)}
              </div>
            </div>
            <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
              <div className="text-slate-400">Projected Month-End Cash</div>
              <div className="text-base font-mono font-bold text-sky-300">
                {formatCents(billCalendar.projected_ending_cash_cents)}
              </div>
            </div>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-7 gap-2">
            {billCalendar.days.map((d) => (
              <div
                key={d.day}
                className={`p-2.5 rounded-xl border min-h-28 flex flex-col justify-between text-[11px] ${
                  d.items.length > 0
                    ? "border-violet-500/35 bg-slate-950/90"
                    : "border-slate-800/70 bg-slate-950/40"
                }`}
              >
                <div>
                  <div className="flex items-center justify-between font-mono mb-1.5">
                    <span className="font-bold text-slate-200">Day {d.day}</span>
                    <span className="text-[10px] text-slate-400">
                      {formatCents(d.projected_cash_cents)}
                    </span>
                  </div>
                  <div className="space-y-1">
                    {d.items.map((it, idx) => (
                      <div
                        key={idx}
                        className={`px-1.5 py-0.5 rounded text-[10px] truncate ${
                          it.direction === "INFLOW"
                            ? "bg-emerald-500/15 text-emerald-300"
                            : "bg-rose-500/15 text-rose-300"
                        }`}
                        title={`${it.title}: ${formatCents(it.amount_cents)}`}
                      >
                        {it.direction === "INFLOW" ? "+" : "-"}
                        {formatCents(it.amount_cents)} {it.title}
                      </div>
                    ))}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {personalTab === "INVESTMENTS" && (
        <div className="space-y-6">
          <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
            {/* Net Worth History SVG Chart */}
            <div className="lg:col-span-7 p-5 rounded-2xl border border-slate-800 bg-slate-900/75 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h2 className="text-sm font-bold text-white flex items-center gap-2">
                    <LineChart className="w-4 h-4 text-emerald-400" />
                    6-Month Net Worth History
                  </h2>
                  <p className="text-xs text-slate-400">
                    Ledger Assets + Portfolio Holdings minus Credit Cards &amp; Loans
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => void handleSnapshotNetWorth()}
                  className="px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold cursor-pointer"
                >
                  Save Today&apos;s Snapshot
                </button>
              </div>

              {nwHistory.length > 0 && (() => {
                const vals = nwHistory.map((p) => p.net_worth_cents);
                const minV = Math.min(...vals, 0);
                const maxV = Math.max(...vals, 100);
                const span = Math.max(maxV - minV, 1);
                const pts = nwHistory
                  .map((p, idx) => {
                    const x =
                      nwHistory.length === 1
                        ? 240
                        : 24 + (idx * 432) / (nwHistory.length - 1);
                    const y = 135 - ((p.net_worth_cents - minV) / span) * 110;
                    return `${x.toFixed(1)},${y.toFixed(1)}`;
                  })
                  .join(" ");
                return (
                  <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
                    <svg viewBox="0 0 480 160" className="w-full h-44">
                      <polyline
                        fill="none"
                        stroke="#10b981"
                        strokeWidth="3"
                        strokeLinejoin="round"
                        points={pts}
                      />
                      {nwHistory.map((p, idx) => {
                        const x =
                          nwHistory.length === 1
                            ? 240
                            : 24 + (idx * 432) / (nwHistory.length - 1);
                        const y = 135 - ((p.net_worth_cents - minV) / span) * 110;
                        return (
                          <g key={p.snapshot_date}>
                            <circle cx={x} cy={y} r="4.5" fill="#34d399" />
                            <text
                              x={x}
                              y={154}
                              textAnchor="middle"
                              fontSize="9"
                              fill="#94a3b8"
                            >
                              {p.snapshot_date.slice(0, 7)}
                            </text>
                          </g>
                        );
                      })}
                    </svg>
                  </div>
                );
              })()}
            </div>

            {/* Add Investment / Property Holding Form */}
            <form
              onSubmit={handleSaveHolding}
              className="lg:col-span-5 p-5 rounded-2xl border border-slate-800 bg-slate-900/75 space-y-3 text-xs"
            >
              <h3 className="text-sm font-bold text-white">
                Add Investment / Property Holding
              </h3>
              <div className="grid grid-cols-2 gap-2.5">
                <input
                  value={holdSymbol}
                  onChange={(e) => setHoldSymbol(e.target.value)}
                  placeholder="Ticker / Code (VTI, 401K)"
                  className="px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-white font-mono"
                />
                <select
                  value={holdClass}
                  onChange={(e) => setHoldClass(e.target.value)}
                  className="px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-white"
                >
                  <option value="EQUITY">Stock / ETF</option>
                  <option value="RETIREMENT">401(k) / IRA</option>
                  <option value="BOND">Bond / Treasury</option>
                  <option value="REAL_ESTATE">Real Estate</option>
                  <option value="CRYPTO">Crypto / Alt</option>
                </select>
              </div>
              <input
                value={holdName}
                onChange={(e) => setHoldName(e.target.value)}
                placeholder="Holding Name (e.g., Vanguard Total Market ETF)"
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-white"
              />
              <div className="grid grid-cols-3 gap-2">
                <div>
                  <label className="block text-[10px] text-slate-400 mb-1">
                    Shares
                  </label>
                  <input
                    type="number"
                    step="0.001"
                    value={holdSharesStr}
                    onChange={(e) => setHoldSharesStr(e.target.value)}
                    className="w-full px-2 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-white font-mono"
                  />
                </div>
                <div>
                  <label className="block text-[10px] text-slate-400 mb-1">
                    Price ($)
                  </label>
                  <input
                    type="number"
                    step="0.01"
                    value={holdPriceStr}
                    onChange={(e) => setHoldPriceStr(e.target.value)}
                    className="w-full px-2 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-white font-mono"
                  />
                </div>
                <div>
                  <label className="block text-[10px] text-slate-400 mb-1">
                    Cost Basis ($)
                  </label>
                  <input
                    type="number"
                    step="0.01"
                    value={holdBasisStr}
                    onChange={(e) => setHoldBasisStr(e.target.value)}
                    className="w-full px-2 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-white font-mono"
                  />
                </div>
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 mb-1">
                  Or Direct Valuation ($) (optional override for property/401k)
                </label>
                <input
                  type="number"
                  step="0.01"
                  value={holdManualStr}
                  onChange={(e) => setHoldManualStr(e.target.value)}
                  placeholder="Leave blank to use Shares × Price"
                  className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-white font-mono"
                />
              </div>
              <button
                type="submit"
                className="w-full py-2 rounded-xl bg-violet-600 hover:bg-violet-500 text-white font-bold cursor-pointer"
              >
                Save Holding
              </button>
            </form>
          </div>

          <div className="rounded-2xl border border-slate-800 bg-slate-900/75 overflow-hidden">
            <div className="px-4 py-3 bg-slate-950 border-b border-slate-800 flex items-center justify-between text-xs">
              <span className="font-bold text-white">
                Tracked Holdings ({holdings.length})
              </span>
              <span className="font-mono font-bold text-emerald-400">
                Total Portfolio:{" "}
                {formatCents(
                  holdings.reduce((s, h) => s + h.market_value_cents, 0)
                )}
              </span>
            </div>
            <table className="w-full text-xs">
              <thead className="bg-slate-950/60 text-slate-400 text-[10px] uppercase">
                <tr>
                  <th className="px-3 py-2 text-left">Symbol</th>
                  <th className="px-3 py-2 text-left">Name</th>
                  <th className="px-3 py-2 text-left">Class</th>
                  <th className="px-3 py-2 text-right">Shares</th>
                  <th className="px-3 py-2 text-right">Cost Basis</th>
                  <th className="px-3 py-2 text-right">Market Value</th>
                  <th className="px-3 py-2 text-right">Gain / Loss</th>
                  <th className="px-3 py-2 text-right">Action</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {holdings.length === 0 ? (
                  <tr>
                    <td colSpan={8} className="py-6 text-center text-slate-500">
                      No holdings added yet. Add ETFs, 401(k)s, or real estate above to include them in Net Worth tracking.
                    </td>
                  </tr>
                ) : (
                  holdings.map((h) => (
                    <tr key={h.id}>
                      <td className="px-3 py-2 font-mono font-bold text-violet-300">
                        {h.symbol}
                      </td>
                      <td className="px-3 py-2 text-slate-100">{h.name}</td>
                      <td className="px-3 py-2 text-slate-400">{h.asset_class}</td>
                      <td className="px-3 py-2 text-right font-mono">
                        {(h.shares_micros / 1_000_000).toFixed(2)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-slate-400">
                        {formatCents(h.cost_basis_cents)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono font-bold text-white">
                        {formatCents(h.market_value_cents)}
                      </td>
                      <td
                        className={`px-3 py-2 text-right font-mono font-semibold ${
                          h.unrealized_gain_cents >= 0
                            ? "text-emerald-400"
                            : "text-rose-400"
                        }`}
                      >
                        {h.unrealized_gain_cents >= 0 ? "+" : ""}
                        {formatCents(h.unrealized_gain_cents)}
                      </td>
                      <td className="px-3 py-2 text-right">
                        <button
                          type="button"
                          onClick={() =>
                            void ledgerApi
                              .deleteInvestmentHolding(h.id)
                              .then(loadPersonalWidgets)
                          }
                          className="p-1 rounded bg-slate-800 hover:bg-rose-500/20 text-rose-400 cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {personalTab === "ENVELOPES_FIRE" && (
        <PersonalEnvelopeFirePanel accounts={accounts} />
      )}

      {personalTab === "OVERVIEW" && (
      <>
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
              <div className="flex items-center gap-2">
                {txMode !== "TRANSFER" && (
                  <button
                    type="button"
                    onClick={() => setSplitMode((v) => !v)}
                    className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold border cursor-pointer transition ${
                      splitMode
                        ? "bg-amber-500 text-slate-950 border-amber-400"
                        : "bg-slate-950 text-slate-300 border-slate-800 hover:bg-slate-800"
                    }`}
                  >
                    <Split className="w-3.5 h-3.5" />
                    {splitMode ? "Single Category" : "Split Transaction"}
                  </button>
                )}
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
                disabled={splitMode && txMode !== "TRANSFER"}
                className="flex-1 min-w-0 px-2.5 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100 disabled:opacity-40"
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
                {saving ? "Saving..." : splitMode ? "Save Split" : "Save"}
              </button>
            </div>
          </div>
        </div>

        {splitMode && txMode !== "TRANSFER" && (
          <div className="p-3 rounded-xl bg-slate-950/90 border border-slate-800 space-y-2 text-xs">
            <div className="flex items-center justify-between">
              <span className="font-bold text-amber-300">
                Category Splits ({splitLines.length} lines · Total:{" "}
                {formatCents(
                  splitLines.reduce(
                    (s, l) => s + parseDollarsToCents(l.amountStr),
                    0
                  )
                )}
                )
              </span>
              <button
                type="button"
                onClick={() =>
                  setSplitLines((prev) => [
                    ...prev,
                    { categoryId: "", description: "", amountStr: "" },
                  ])
                }
                className="px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 text-emerald-300 font-semibold cursor-pointer"
              >
                + Add Split Line
              </button>
            </div>
            {splitLines.map((sl, idx) => (
              <div key={idx} className="grid grid-cols-1 sm:grid-cols-12 gap-2 items-center">
                <select
                  value={sl.categoryId || categoryAcctId}
                  onChange={(e) => {
                    const next = [...splitLines];
                    next[idx].categoryId = e.target.value;
                    setSplitLines(next);
                  }}
                  className="sm:col-span-5 px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-800 text-slate-100"
                >
                  {categoryOptions.map((a) => (
                    <option key={a.account.id} value={a.account.id}>
                      {a.account.name}
                    </option>
                  ))}
                </select>
                <input
                  value={sl.description}
                  onChange={(e) => {
                    const next = [...splitLines];
                    next[idx].description = e.target.value;
                    setSplitLines(next);
                  }}
                  placeholder="Line note (e.g., Groceries / Home)"
                  className="sm:col-span-4 px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-800 text-slate-100"
                />
                <input
                  type="number"
                  step="0.01"
                  value={sl.amountStr}
                  onChange={(e) => {
                    const next = [...splitLines];
                    next[idx].amountStr = e.target.value;
                    setSplitLines(next);
                  }}
                  placeholder="0.00"
                  className="sm:col-span-2 px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-800 font-mono text-emerald-300"
                />
                <button
                  type="button"
                  onClick={() =>
                    splitLines.length > 2 &&
                    setSplitLines((prev) => prev.filter((_, i) => i !== idx))
                  }
                  className="sm:col-span-1 px-2 py-1.5 rounded bg-slate-800 hover:bg-rose-500/20 text-rose-400 cursor-pointer"
                >
                  ×
                </button>
              </div>
            ))}
          </div>
        )}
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
      </>
      )}
    </div>
  );
};
