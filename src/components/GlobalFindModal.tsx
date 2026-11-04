import React, { useEffect, useState } from "react";
import {
  Search,
  X,
  BookOpen,
  FileSearch,
  RotateCcw,
  SlidersHorizontal,
} from "lucide-react";
import {
  GlobalFindResultRow,
  formatCents,
  parseDollarsToCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { ThemedSelect } from "./ThemedSelect";

interface GlobalFindModalProps {
  isOpen: boolean;
  onClose: () => void;
  onOpenAccountRegister: (accountId: string) => void;
  onInspectJournalEntry: (journalEntryId: string) => void;
}

const SOURCE_TYPE_OPTIONS = [
  { value: "ALL", label: "All Transaction Types" },
  { value: "INVOICE", label: "Invoices (A/R)" },
  { value: "PAYMENT", label: "Customer Payments" },
  { value: "SALES_RECEIPT", label: "Sales Receipts" },
  { value: "CREDIT_MEMO", label: "Credit Memos" },
  { value: "BILL", label: "Vendor Bills (A/P)" },
  { value: "BILL_PAYMENT", label: "Bill Payments" },
  { value: "CHECK", label: "Checks" },
  { value: "CREDIT_CARD", label: "Credit Card Charges" },
  { value: "VENDOR_CREDIT", label: "Vendor Credits" },
  { value: "DEPOSIT", label: "Bank Deposits" },
  { value: "TRANSFER", label: "Funds Transfers" },
  { value: "GENERAL_JOURNAL", label: "General Journal Entries" },
];

export const GlobalFindModal: React.FC<GlobalFindModalProps> = ({
  isOpen,
  onClose,
  onOpenAccountRegister,
  onInspectJournalEntry,
}) => {
  const [query, setQuery] = useState("");
  const [sourceType, setSourceType] = useState("ALL");
  const [startDate, setStartDate] = useState("");
  const [endDate, setEndDate] = useState("");
  const [minDollars, setMinDollars] = useState("");
  const [maxDollars, setMaxDollars] = useState("");
  const [results, setResults] = useState<GlobalFindResultRow[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const runSearch = async () => {
    setLoading(true);
    setError(null);
    try {
      const minCents = minDollars.trim()
        ? parseDollarsToCents(minDollars)
        : null;
      const maxCents = maxDollars.trim()
        ? parseDollarsToCents(maxDollars)
        : null;
      const rows = await ledgerApi.globalFindTransactions({
        query,
        sourceType,
        startDate,
        endDate,
        minCents,
        maxCents,
      });
      setResults(rows);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (isOpen) {
      void runSearch();
    }
  }, [isOpen, sourceType, startDate, endDate]);

  useEffect(() => {
    if (!isOpen) return;
    const t = setTimeout(() => {
      void runSearch();
    }, 150);
    return () => clearTimeout(t);
  }, [query, minDollars, maxDollars]);

  if (!isOpen) return null;

  const handleReset = () => {
    setQuery("");
    setSourceType("ALL");
    setStartDate("");
    setEndDate("");
    setMinDollars("");
    setMaxDollars("");
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-5xl rounded-xl border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 shadow-2xl overflow-hidden flex flex-col max-h-[86vh]"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between px-5 py-3 bg-[#1e3a5f] text-white border-b border-slate-700">
          <div className="flex items-center gap-2.5">
            <SlidersHorizontal className="w-4 h-4 text-emerald-300" />
            <div>
              <h2 className="text-sm font-bold tracking-tight">
                Find Transactions (Ctrl+F)
              </h2>
              <p className="text-[11px] text-slate-300">
                Search across all accounts, numbers, payees, descriptions, memos,
                and exact dollar amounts
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md bg-white/10 hover:bg-white/20 text-xs font-medium cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
            Close
          </button>
        </div>

        {/* Multi-Criteria Filter Bar */}
        <div className="p-4 bg-slate-50 dark:bg-slate-950/60 border-b border-slate-200 dark:border-slate-800 space-y-3">
          <div className="grid grid-cols-1 md:grid-cols-12 gap-3">
            <div className="md:col-span-5">
              <label className="block text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400 mb-1">
                Search Text (Doc #, Payee, Account, Memo, Amount)
              </label>
              <div className="relative">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  autoFocus
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="e.g. INV-1001, Acme, 18500.00, CHK-5001, Retainer..."
                  className="w-full pl-8 pr-3 py-1.5 text-xs rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900"
                />
              </div>
            </div>

            <div className="md:col-span-4">
              <label className="block text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400 mb-1">
                Transaction Type
              </label>
              <ThemedSelect
                value={sourceType}
                onChange={setSourceType}
                options={SOURCE_TYPE_OPTIONS}
              />
            </div>

            <div className="md:col-span-3 flex items-end gap-2">
              <button
                type="button"
                onClick={runSearch}
                className="flex-1 inline-flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold shadow-xs cursor-pointer"
              >
                <Search className="w-3.5 h-3.5" />
                Find
              </button>
              <button
                type="button"
                onClick={handleReset}
                className="inline-flex items-center justify-center gap-1 px-2.5 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-800 hover:bg-slate-100 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer"
              >
                <RotateCcw className="w-3.5 h-3.5" />
                Clear
              </button>
            </div>
          </div>

          <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
            <div>
              <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400 mb-1">
                From Date
              </label>
              <input
                type="date"
                value={startDate}
                onChange={(e) => setStartDate(e.target.value)}
                className="w-full px-2.5 py-1 text-xs rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 font-mono"
              />
            </div>
            <div>
              <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400 mb-1">
                To Date
              </label>
              <input
                type="date"
                value={endDate}
                onChange={(e) => setEndDate(e.target.value)}
                className="w-full px-2.5 py-1 text-xs rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 font-mono"
              />
            </div>
            <div>
              <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400 mb-1">
                Min Amount ($)
              </label>
              <input
                type="text"
                value={minDollars}
                onChange={(e) => setMinDollars(e.target.value)}
                placeholder="0.00"
                className="w-full px-2.5 py-1 text-xs rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 font-mono"
              />
            </div>
            <div>
              <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400 mb-1">
                Max Amount ($)
              </label>
              <input
                type="text"
                value={maxDollars}
                onChange={(e) => setMaxDollars(e.target.value)}
                placeholder="Any"
                className="w-full px-2.5 py-1 text-xs rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 font-mono"
              />
            </div>
          </div>
        </div>

        {error && (
          <div className="px-4 py-2 bg-rose-50 dark:bg-rose-950/40 text-rose-700 dark:text-rose-300 text-xs border-b border-rose-200 dark:border-rose-900">
            {error}
          </div>
        )}

        {/* Results Table */}
        <div className="flex-1 overflow-y-auto">
          <table className="w-full text-xs border-collapse">
            <thead className="sticky top-0 bg-slate-100 dark:bg-slate-800/95 text-slate-600 dark:text-slate-300 border-b border-slate-200 dark:border-slate-700 uppercase text-[10px]">
              <tr>
                <th className="py-2 px-3 text-left">Date</th>
                <th className="py-2 px-3 text-left">Type</th>
                <th className="py-2 px-3 text-left">Num / Ref</th>
                <th className="py-2 px-3 text-left">Account</th>
                <th className="py-2 px-3 text-left">Description / Payee</th>
                <th className="py-2 px-3 text-left">Memo</th>
                <th className="py-2 px-3 text-right">Amount</th>
                <th className="py-2 px-3 text-right">Go To</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200/70 dark:divide-slate-800">
              {loading ? (
                <tr>
                  <td
                    colSpan={8}
                    className="py-10 text-center text-slate-400 text-xs"
                  >
                    Searching company ledger...
                  </td>
                </tr>
              ) : results.length === 0 ? (
                <tr>
                  <td
                    colSpan={8}
                    className="py-10 text-center text-slate-500 text-xs"
                  >
                    No matching transaction lines found. Adjust your search
                    filters above.
                  </td>
                </tr>
              ) : (
                results.map((r, idx) => (
                  <tr
                    key={`${r.journal_entry_id}-${idx}`}
                    className="hover:bg-indigo-50/50 dark:hover:bg-indigo-950/25 transition-colors"
                  >
                    <td className="py-2 px-3 font-mono whitespace-nowrap">
                      {r.entry_date}
                    </td>
                    <td className="py-2 px-3">
                      <span className="inline-block px-1.5 py-0.5 rounded-xs bg-slate-100 dark:bg-slate-800 text-[10px] font-semibold">
                        {r.source_type}
                      </span>
                    </td>
                    <td className="py-2 px-3 font-mono font-semibold text-indigo-600 dark:text-indigo-400 whitespace-nowrap">
                      {r.entry_number}
                    </td>
                    <td className="py-2 px-3 whitespace-nowrap">
                      <span className="font-mono text-slate-500 mr-1">
                        {r.account_code}
                      </span>
                      <span className="font-medium">{r.account_name}</span>
                    </td>
                    <td className="py-2 px-3 text-slate-700 dark:text-slate-300 max-w-[200px] truncate">
                      {r.payee_or_entity}
                    </td>
                    <td className="py-2 px-3 text-slate-500 max-w-[200px] truncate">
                      {r.memo}
                    </td>
                    <td className="py-2 px-3 text-right font-mono font-semibold whitespace-nowrap">
                      {formatCents(r.amount_cents)}
                    </td>
                    <td className="py-2 px-3 text-right whitespace-nowrap">
                      <div className="inline-flex items-center gap-1">
                        <button
                          type="button"
                          onClick={() => {
                            onInspectJournalEntry(r.journal_entry_id);
                            onClose();
                          }}
                          title="Inspect Journal Entry"
                          className="inline-flex items-center gap-1 px-2 py-0.5 rounded-xs bg-indigo-50 dark:bg-indigo-950/60 hover:bg-indigo-100 text-indigo-700 dark:text-indigo-300 text-[11px] font-medium cursor-pointer"
                        >
                          <FileSearch className="w-3 h-3" />
                          Entry
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            onOpenAccountRegister(r.account_id);
                            onClose();
                          }}
                          title="Open Account Register"
                          className="inline-flex items-center gap-1 px-2 py-0.5 rounded-xs bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 text-slate-700 dark:text-slate-300 text-[11px] font-medium cursor-pointer"
                        >
                          <BookOpen className="w-3 h-3" />
                          Register
                        </button>
                      </div>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>

        {/* Footer */}
        <div className="px-5 py-2.5 bg-slate-50 dark:bg-slate-950 border-t border-slate-200 dark:border-slate-800 flex items-center justify-between text-[11px] text-slate-500">
          <span>
            Showing <strong>{results.length}</strong> matching transaction lines
          </span>
          <span>
            Tip: Click <strong>Entry</strong> to inspect the full double-entry
            voucher or <strong>Register</strong> to jump to that account&apos;s
            checkbook register.
          </span>
        </div>
      </div>
    </div>
  );
};
