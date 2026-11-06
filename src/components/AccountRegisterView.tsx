import React, { useEffect, useMemo, useState } from "react";
import {
  BookOpen,
  ArrowUpRight,
  Calendar,
  RefreshCw,
  Search,
  X,
  PlusCircle,
  CheckCircle2,
  FileSearch,
  RotateCcw,
  Ban,
} from "lucide-react";
import {
  AccountRegisterReport,
  AccountWithBalance,
  RegisterEntryRow,
  formatCents,
  formatSubtypeLabel,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { AccountSelect } from "./ThemedSelect";
import { QuickBooksContextMenu } from "./QuickBooksContextMenu";

interface Props {
  accounts: AccountWithBalance[];
  selectedAccountId: string;
  onSelectAccount: (accountId: string) => void;
  onInspectJournalEntry: (entryId: string) => void;
  onDataChanged?: () => void;
}

export const AccountRegisterView: React.FC<Props> = ({
  accounts,
  selectedAccountId,
  onSelectAccount,
  onInspectJournalEntry,
  onDataChanged,
}) => {
  const [startDate, setStartDate] = useState("2026-01-01");
  const [endDate, setEndDate] = useState("2026-12-31");
  const [searchQuery, setSearchQuery] = useState("");
  const [report, setReport] = useState<AccountRegisterReport | null>(null);
  const [loading, setLoading] = useState(false);

  // QuickBooks 2-Line Inline Checkbook Register Entry state
  const [entryDate, setEntryDate] = useState(todayIsoDate);
  const [refNumber, setRefNumber] = useState("");
  const [payeeOrDesc, setPayeeOrDesc] = useState("");
  const [memoText, setMemoText] = useState("");
  const [offsetAccountId, setOffsetAccountId] = useState("");
  const [debitDollars, setDebitDollars] = useState("");
  const [creditDollars, setCreditDollars] = useState("");
  const [recording, setRecording] = useState(false);
  const [entryError, setEntryError] = useState<string | null>(null);
  const [entryBanner, setEntryBanner] = useState<string | null>(null);

  // Right-Click Context Menu state
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    row: RegisterEntryRow;
  } | null>(null);

  useEffect(() => {
    if (!offsetAccountId && accounts.length > 0) {
      const defaultExp = accounts.find(
        (a) =>
          a.account.id !== selectedAccountId &&
          (a.account.code === "6100" || a.account.account_type === "Expense")
      );
      const fallback = accounts.find((a) => a.account.id !== selectedAccountId);
      if (defaultExp) setOffsetAccountId(defaultExp.account.id);
      else if (fallback) setOffsetAccountId(fallback.account.id);
    }
  }, [accounts, selectedAccountId, offsetAccountId]);

  const filteredRows = useMemo(() => {
    if (!report) return [];
    const q = searchQuery.trim().toLowerCase();
    if (!q) return report.rows;
    return report.rows.filter(
      (r) =>
        r.entry_number.toLowerCase().includes(q) ||
        r.entry_date.toLowerCase().includes(q) ||
        r.memo.toLowerCase().includes(q) ||
        (r.line_description && r.line_description.toLowerCase().includes(q)) ||
        r.split_account_summary.toLowerCase().includes(q) ||
        (r.cleared_status && r.cleared_status.toLowerCase().includes(q)) ||
        formatCents(r.debit_cents).toLowerCase().includes(q) ||
        formatCents(r.credit_cents).toLowerCase().includes(q) ||
        formatCents(r.running_balance_cents).toLowerCase().includes(q)
    );
  }, [report, searchQuery]);

  const loadRegister = async () => {
    if (!selectedAccountId) return;
    setLoading(true);
    try {
      const res = await ledgerApi.getAccountRegister(
        selectedAccountId,
        startDate,
        endDate
      );
      setReport(res);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadRegister();
  }, [selectedAccountId, startDate, endDate, accounts]);

  const activeAccount = report?.account.account;

  const handleToggleCleared = async (
    e: React.MouseEvent | null,
    lineId: string,
    currentStatus?: string
  ) => {
    if (e) e.stopPropagation();
    if (currentStatus === "RECONCILED") return;
    const nextStatus = currentStatus === "CLEARED" ? "UNCLEARED" : "CLEARED";
    await ledgerApi.setLineClearedStatus(lineId, nextStatus);
    await loadRegister();
    onDataChanged?.();
  };

  const handleRecordInlineTransaction = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedAccountId) return;
    setEntryError(null);
    setEntryBanner(null);

    const debitCents = debitDollars.trim()
      ? parseDollarsToCents(debitDollars)
      : 0;
    const creditCents = creditDollars.trim()
      ? parseDollarsToCents(creditDollars)
      : 0;

    if (debitCents <= 0 && creditCents <= 0) {
      setEntryError("Enter either a Debit or Credit amount greater than $0.00.");
      return;
    }
    if (debitCents > 0 && creditCents > 0) {
      setEntryError(
        "Enter either a Debit OR a Credit on the register line, not both."
      );
      return;
    }
    if (!offsetAccountId || offsetAccountId === selectedAccountId) {
      setEntryError("Select a different offset/split account.");
      return;
    }

    const fullMemo =
      payeeOrDesc.trim() && memoText.trim()
        ? `${payeeOrDesc.trim()} — ${memoText.trim()}`
        : payeeOrDesc.trim() ||
          memoText.trim() ||
          "Direct Checkbook Register Entry";

    setRecording(true);
    try {
      const je = await ledgerApi.createJournalEntry({
        entry_number: refNumber.trim() || null,
        entry_date: entryDate,
        memo: fullMemo,
        post_immediately: true,
        source_type: creditCents > 0 ? "CHECK" : "DEPOSIT",
        lines: [
          {
            account_id: selectedAccountId,
            description: payeeOrDesc.trim() || fullMemo,
            debit_cents: debitCents,
            credit_cents: creditCents,
          },
          {
            account_id: offsetAccountId,
            description: memoText.trim() || payeeOrDesc.trim() || fullMemo,
            debit_cents: creditCents,
            credit_cents: debitCents,
          },
        ],
      });
      setRefNumber("");
      setPayeeOrDesc("");
      setMemoText("");
      setDebitDollars("");
      setCreditDollars("");
      setEntryBanner(
        `Recorded ${je.entry_number} (${formatCents(
          Math.max(debitCents, creditCents)
        )}) in register.`
      );
      await loadRegister();
      onDataChanged?.();
    } catch (err) {
      setEntryError(String(err));
    } finally {
      setRecording(false);
    }
  };

  return (
    <div className="space-y-5">
      {/* Top Account Selector & Summary Header */}
      <div className="bg-slate-900/90 border border-slate-800 rounded-xl p-5 flex flex-col lg:flex-row lg:items-center lg:justify-between gap-4">
        <div className="flex flex-wrap items-center gap-4">
          <div className="p-2.5 rounded-xl bg-emerald-500/10 border border-emerald-500/30 text-emerald-400">
            <BookOpen className="w-6 h-6" />
          </div>
          <div className="min-w-80">
            <label className="block text-[11px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
              Account Register (Right-Click Any Line for QuickBooks Actions)
            </label>
            <AccountSelect
              accounts={accounts}
              value={selectedAccountId}
              onChange={onSelectAccount}
              showBalance={true}
              size="md"
            />
          </div>

          {activeAccount && (
            <div className="flex items-center gap-2 pl-2 border-l border-slate-800">
              <span className="px-2.5 py-1 rounded-md bg-slate-800 text-xs font-medium text-slate-300">
                {activeAccount.account_type} ·{" "}
                {formatSubtypeLabel(activeAccount.account_subtype)}
              </span>
              <span className="px-2.5 py-1 rounded-md bg-emerald-500/10 text-emerald-300 font-mono text-xs font-semibold">
                Normal: {activeAccount.normal_balance.toUpperCase()}
              </span>
            </div>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-3">
          {/* Register Search Input */}
          <div className="relative min-w-64">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search memo, description, ref #, split, amount..."
              className="w-full pl-8 pr-7 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
            />
            {searchQuery && (
              <button
                type="button"
                onClick={() => setSearchQuery("")}
                className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>

          <div className="flex items-center gap-2 bg-slate-950 border border-slate-800 rounded-lg px-3 py-1.5">
            <Calendar className="w-4 h-4 text-slate-400" />
            <input
              type="date"
              value={startDate}
              onChange={(e) => setStartDate(e.target.value)}
              className="bg-transparent text-xs text-slate-200 focus:outline-none"
            />
            <span className="text-slate-500 text-xs">to</span>
            <input
              type="date"
              value={endDate}
              onChange={(e) => setEndDate(e.target.value)}
              className="bg-transparent text-xs text-slate-200 focus:outline-none"
            />
          </div>

          <button
            onClick={loadRegister}
            className="p-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-300 cursor-pointer"
            title="Refresh Register"
          >
            <RefreshCw className={`w-4 h-4 ${loading ? "animate-spin" : ""}`} />
          </button>

          {report && (
            <div className="pl-3 border-l border-slate-800 text-right">
              <div className="text-[11px] uppercase tracking-wider text-slate-400">
                Ending Balance
              </div>
              <div className="text-xl font-bold font-mono text-emerald-400 tabular-nums">
                {formatCents(report.ending_balance_cents)}
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Register Table */}
      <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse">
            <thead>
              <tr className="bg-slate-950/80 border-b border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                <th className="py-3 px-4 w-28">Date</th>
                <th className="py-3 px-4 w-28">Ref / JE #</th>
                <th className="py-3 px-4">Payee, Memo &amp; Line Description</th>
                <th className="py-3 px-4 w-56">Account / Split</th>
                <th className="py-3 px-4 w-32 text-right">
                  {activeAccount?.account_subtype === "Bank"
                    ? "Deposit / Debit (+)"
                    : `Debit (${
                        activeAccount?.normal_balance === "Debit" ? "+" : "−"
                      })`}
                </th>
                <th className="py-3 px-4 w-32 text-right">
                  {activeAccount?.account_subtype === "Bank"
                    ? "Payment / Credit (−)"
                    : `Credit (${
                        activeAccount?.normal_balance === "Credit" ? "+" : "−"
                      })`}
                </th>
                <th
                  className="py-3 px-2 w-14 text-center"
                  title="Cleared / Reconciled Status (✓ = Reconciled, * = Cleared)"
                >
                  Clr
                </th>
                <th className="py-3 px-4 w-36 text-right">Running Balance</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/60 text-sm">
              {report && (
                <tr className="bg-slate-950/40 text-xs text-slate-400 font-medium">
                  <td className="py-2.5 px-4 font-mono">{startDate}</td>
                  <td className="py-2.5 px-4 font-mono">—</td>
                  <td className="py-2.5 px-4 italic" colSpan={5}>
                    Opening Balance prior to {startDate}
                  </td>
                  <td className="py-2.5 px-4 text-right font-mono font-semibold text-slate-200 tabular-nums">
                    {formatCents(report.opening_balance_cents)}
                  </td>
                </tr>
              )}

              {!report || filteredRows.length === 0 ? (
                <tr>
                  <td
                    colSpan={8}
                    className="py-10 text-center text-sm text-slate-500"
                  >
                    {searchQuery
                      ? `No register lines matching "${searchQuery}".`
                      : "No posted transactions in this date range for the selected account."}
                  </td>
                </tr>
              ) : (
                filteredRows.map((row) => (
                  <tr
                    key={row.line_id}
                    onClick={() => onInspectJournalEntry(row.journal_entry_id)}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      setContextMenu({ x: e.clientX, y: e.clientY, row });
                    }}
                    className="hover:bg-slate-800/50 transition-colors cursor-pointer"
                  >
                    <td className="py-3 px-4 font-mono text-xs text-slate-300">
                      {row.entry_date}
                    </td>
                    <td className="py-3 px-4">
                      <span className="inline-flex items-center gap-1 font-mono text-xs font-semibold text-emerald-400">
                        {row.entry_number}
                        <ArrowUpRight className="w-3 h-3" />
                      </span>
                    </td>
                    <td className="py-3 px-4">
                      <div className="font-medium text-slate-100">
                        {row.memo}
                      </div>
                      {row.line_description &&
                        row.line_description !== row.memo && (
                          <div className="text-xs text-slate-400">
                            {row.line_description}
                          </div>
                        )}
                    </td>
                    <td className="py-3 px-4">
                      {row.split_account_summary === "-SPLIT-" ? (
                        <span className="inline-block px-2 py-0.5 rounded bg-indigo-500/15 border border-indigo-500/30 font-mono text-[11px] font-semibold text-indigo-300">
                          -SPLIT-
                        </span>
                      ) : (
                        <span className="font-mono text-xs text-slate-300">
                          {row.split_account_summary}
                        </span>
                      )}
                    </td>
                    <td className="py-3 px-4 text-right font-mono text-xs text-emerald-300 tabular-nums">
                      {formatCents(row.debit_cents, true)}
                    </td>
                    <td className="py-3 px-4 text-right font-mono text-xs text-sky-300 tabular-nums">
                      {formatCents(row.credit_cents, true)}
                    </td>
                    <td
                      className="py-3 px-2 text-center"
                      onClick={(e) =>
                        handleToggleCleared(e, row.line_id, row.cleared_status)
                      }
                      title={
                        row.cleared_status === "RECONCILED"
                          ? "Reconciled (✓)"
                          : row.cleared_status === "CLEARED"
                          ? "Cleared (*) — Click to Unclear"
                          : "Uncleared — Click to mark Cleared (*)"
                      }
                    >
                      {row.cleared_status === "RECONCILED" ? (
                        <span className="inline-flex items-center justify-center w-5 h-5 rounded bg-emerald-500/20 border border-emerald-500/40 text-emerald-400 font-mono text-xs font-bold">
                          ✓
                        </span>
                      ) : row.cleared_status === "CLEARED" ? (
                        <span className="inline-flex items-center justify-center w-5 h-5 rounded bg-amber-500/20 border border-amber-500/40 text-amber-300 font-mono text-xs font-bold">
                          *
                        </span>
                      ) : (
                        <span className="inline-flex items-center justify-center w-5 h-5 rounded border border-slate-700/70 text-slate-600 hover:border-slate-500 font-mono text-xs">
                          ·
                        </span>
                      )}
                    </td>
                    <td className="py-3 px-4 text-right font-mono text-sm font-semibold text-slate-100 tabular-nums">
                      {formatCents(row.running_balance_cents)}
                    </td>
                  </tr>
                ))
              )}
            </tbody>
            {report && (
              <tfoot>
                <tr className="bg-slate-950/90 border-t border-slate-800 text-xs font-bold">
                  <td
                    colSpan={4}
                    className="py-3 px-4 text-slate-300 uppercase tracking-wider"
                  >
                    Ending Register Balance ({report.rows.length} posted lines)
                  </td>
                  <td className="py-3 px-4 text-right font-mono text-emerald-400 tabular-nums">
                    {formatCents(
                      report.rows.reduce((s, r) => s + r.debit_cents, 0)
                    )}
                  </td>
                  <td className="py-3 px-4 text-right font-mono text-sky-400 tabular-nums">
                    {formatCents(
                      report.rows.reduce((s, r) => s + r.credit_cents, 0)
                    )}
                  </td>
                  <td className="py-3 px-2" />
                  <td className="py-3 px-4 text-right font-mono text-sm text-emerald-400 tabular-nums">
                    {formatCents(report.ending_balance_cents)}
                  </td>
                </tr>
              </tfoot>
            )}
          </table>
        </div>
      </div>

      {/* QuickBooks 2-Line Inline Checkbook Register Entry Bar */}
      <form
        onSubmit={handleRecordInlineTransaction}
        className="rounded-xl border-2 border-emerald-500/40 bg-slate-900/95 p-4 shadow-lg space-y-3"
      >
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-emerald-400">
            <PlusCircle className="w-4 h-4" />
            QuickBooks 2-Line Checkbook Register Entry —{" "}
            {activeAccount
              ? `${activeAccount.code} · ${activeAccount.name}`
              : "Selected Account"}
          </div>
          {entryBanner && (
            <span className="inline-flex items-center gap-1.5 text-xs text-emerald-400 font-medium">
              <CheckCircle2 className="w-3.5 h-3.5" />
              {entryBanner}
            </span>
          )}
          {entryError && (
            <span className="text-xs text-rose-400 font-medium">
              {entryError}
            </span>
          )}
        </div>

        {/* Line 1: Date | Ref/Num | Payee / Description | Debit | Credit | Record */}
        <div className="grid grid-cols-1 md:grid-cols-12 gap-2.5 items-end">
          <div className="md:col-span-2">
            <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
              Date
            </label>
            <input
              type="date"
              required
              value={entryDate}
              onChange={(e) => setEntryDate(e.target.value)}
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-slate-100"
            />
          </div>

          <div className="md:col-span-2">
            <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
              Num / Ref #
            </label>
            <input
              type="text"
              value={refNumber}
              onChange={(e) => setRefNumber(e.target.value)}
              placeholder="Auto (or CHK-#)"
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-slate-100"
            />
          </div>

          <div className="md:col-span-4">
            <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
              Payee / Line Description
            </label>
            <input
              type="text"
              value={payeeOrDesc}
              onChange={(e) => setPayeeOrDesc(e.target.value)}
              placeholder="Payee name or transaction description..."
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100"
            />
          </div>

          <div className="md:col-span-2">
            <label className="block text-[10px] font-semibold uppercase tracking-wider text-emerald-400 mb-1">
              {activeAccount?.account_subtype === "Bank"
                ? "Deposit / Debit ($)"
                : "Debit ($)"}
            </label>
            <input
              type="text"
              value={debitDollars}
              onChange={(e) => {
                setDebitDollars(e.target.value);
                if (e.target.value.trim()) setCreditDollars("");
              }}
              placeholder="0.00"
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-right text-emerald-300"
            />
          </div>

          <div className="md:col-span-2">
            <label className="block text-[10px] font-semibold uppercase tracking-wider text-sky-400 mb-1">
              {activeAccount?.account_subtype === "Bank"
                ? "Payment / Credit ($)"
                : "Credit ($)"}
            </label>
            <input
              type="text"
              value={creditDollars}
              onChange={(e) => {
                setCreditDollars(e.target.value);
                if (e.target.value.trim()) setDebitDollars("");
              }}
              placeholder="0.00"
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-right text-sky-300"
            />
          </div>
        </div>

        {/* Line 2: Offset Split Account | Memo | Record / Clear Buttons */}
        <div className="grid grid-cols-1 md:grid-cols-12 gap-2.5 items-end">
          <div className="md:col-span-5">
            <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
              Offset / Split Account
            </label>
            <AccountSelect
              accounts={accounts.filter(
                (a) => a.account.id !== selectedAccountId
              )}
              value={offsetAccountId}
              onChange={setOffsetAccountId}
            />
          </div>

          <div className="md:col-span-5">
            <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
              Memo
            </label>
            <input
              type="text"
              value={memoText}
              onChange={(e) => setMemoText(e.target.value)}
              placeholder="Optional memo for check stub / audit trail..."
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100"
            />
          </div>

          <div className="md:col-span-2 flex items-center gap-2">
            <button
              type="submit"
              disabled={recording}
              className="flex-1 py-1.5 px-3 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-bold shadow-xs cursor-pointer"
            >
              {recording ? "Posting..." : "Record"}
            </button>
            <button
              type="button"
              onClick={() => {
                setRefNumber("");
                setPayeeOrDesc("");
                setMemoText("");
                setDebitDollars("");
                setCreditDollars("");
                setEntryError(null);
              }}
              className="py-1.5 px-2.5 rounded-lg border border-slate-700 bg-slate-800 hover:bg-slate-700 text-xs text-slate-300 cursor-pointer"
            >
              Clear
            </button>
          </div>
        </div>
      </form>

      {/* Custom QuickBooks Right-Click Context Menu */}
      {contextMenu && (
        <QuickBooksContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          title={`${contextMenu.row.entry_number} · ${contextMenu.row.entry_date}`}
          onClose={() => setContextMenu(null)}
          items={[
            {
              label: "Inspect / Edit Journal Entry",
              shortcut: "Enter",
              icon: <FileSearch className="w-3.5 h-3.5 text-indigo-500" />,
              onClick: () =>
                onInspectJournalEntry(contextMenu.row.journal_entry_id),
            },
            {
              label:
                contextMenu.row.cleared_status === "CLEARED"
                  ? "Mark Uncleared (·)"
                  : "Mark Cleared (*)",
              disabled: contextMenu.row.cleared_status === "RECONCILED",
              icon: <CheckCircle2 className="w-3.5 h-3.5 text-amber-500" />,
              onClick: () => {
                void handleToggleCleared(
                  null,
                  contextMenu.row.line_id,
                  contextMenu.row.cleared_status
                );
              },
            },
            {
              label: "Create Reversing Entry",
              dividerBefore: true,
              icon: <RotateCcw className="w-3.5 h-3.5 text-sky-500" />,
              onClick: async () => {
                await ledgerApi.reverseJournalEntry(
                  contextMenu.row.journal_entry_id,
                  contextMenu.row.entry_date
                );
                await loadRegister();
                onDataChanged?.();
              },
            },
            {
              label: "Void Transaction",
              danger: true,
              icon: <Ban className="w-3.5 h-3.5" />,
              onClick: async () => {
                await ledgerApi.voidJournalEntry(
                  contextMenu.row.journal_entry_id,
                  "Voided via Account Register right-click menu"
                );
                await loadRegister();
                onDataChanged?.();
              },
            },
          ]}
        />
      )}
    </div>
  );
};
