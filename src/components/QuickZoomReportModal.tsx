import React, { useEffect, useMemo, useState } from "react";
import {
  ArrowUpRight,
  BookOpen,
  Calendar,
  FileSearch,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import {
  QuickZoomDrilldownReport,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

export interface QuickZoomReportModalProps {
  isOpen: boolean;
  accountId: string | null;
  accountLabel?: string;
  dateFrom?: string;
  dateTo?: string;
  onClose: () => void;
  onOpenRegister?: (accountId: string) => void;
  onInspectJournalEntry?: (entryId: string) => void;
}

export const QuickZoomReportModal: React.FC<QuickZoomReportModalProps> = ({
  isOpen,
  accountId,
  accountLabel,
  dateFrom,
  dateTo,
  onClose,
  onOpenRegister,
  onInspectJournalEntry,
}) => {
  const [fromFilter, setFromFilter] = useState(dateFrom ?? "");
  const [toFilter, setToFilter] = useState(dateTo ?? "");
  const [search, setSearch] = useState("");
  const [report, setReport] = useState<QuickZoomDrilldownReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (isOpen) {
      setFromFilter(dateFrom ?? "");
      setToFilter(dateTo ?? "");
      setSearch("");
    }
  }, [isOpen, accountId, dateFrom, dateTo]);

  useEffect(() => {
    if (!isOpen || !accountId) return;
    let cancelled = false;
    const load = async () => {
      setLoading(true);
      setError(null);
      try {
        const res = await ledgerApi.getAccountDrilldownTransactions(
          accountId,
          fromFilter.trim() || undefined,
          toFilter.trim() || undefined
        );
        if (!cancelled) {
          setReport(res);
        }
      } catch (err) {
        if (!cancelled) {
          setError(String(err));
          setReport(null);
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    };
    void load();
    return () => {
      cancelled = true;
    };
  }, [isOpen, accountId, fromFilter, toFilter]);

  useEffect(() => {
    if (!isOpen) return;
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [isOpen, onClose]);

  const filteredRows = useMemo(() => {
    if (!report) return [];
    const q = search.trim().toLowerCase();
    if (!q) return report.rows;
    return report.rows.filter(
      (r) =>
        r.entry_number.toLowerCase().includes(q) ||
        r.source_type.toLowerCase().includes(q) ||
        r.memo.toLowerCase().includes(q) ||
        r.entry_date.toLowerCase().includes(q) ||
        r.status.toLowerCase().includes(q)
    );
  }, [report, search]);

  if (!isOpen || !accountId) return null;

  const reload = async () => {
    if (!accountId) return;
    setLoading(true);
    setError(null);
    try {
      const res = await ledgerApi.getAccountDrilldownTransactions(
        accountId,
        fromFilter.trim() || undefined,
        toFilter.trim() || undefined
      );
      setReport(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-5xl max-h-[88vh] flex flex-col rounded-2xl border border-slate-800 bg-slate-950 text-slate-100 shadow-2xl overflow-hidden">
        {/* Header */}
        <div className="flex items-start justify-between gap-4 border-b border-slate-800 bg-slate-900/90 px-6 py-4">
          <div className="flex items-center gap-3 min-w-0">
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-sky-500/15 border border-sky-500/30 text-sky-400">
              <FileSearch className="h-5 w-5" />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-sky-400">
                  QuickZoom Report
                </span>
                {report && (
                  <span className="rounded bg-slate-800 px-2 py-0.5 font-mono text-[11px] text-slate-300 border border-slate-700">
                    {report.account_code}
                  </span>
                )}
              </div>
              <h2 className="truncate text-lg font-semibold text-slate-100">
                {report
                  ? report.account_name
                  : accountLabel || "Loading account..."}
              </h2>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-800 hover:text-slate-100 transition-colors"
            title="Close (Esc)"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        {/* KPI Bar */}
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 border-b border-slate-800 bg-slate-900/40 px-6 py-3">
          <div className="rounded-xl border border-slate-800 bg-slate-900/70 px-3.5 py-2.5">
            <div className="text-[11px] text-slate-400">Total Debits</div>
            <div className="mt-0.5 font-mono text-base font-semibold text-emerald-400">
              {report ? formatCents(report.total_debit_cents) : "—"}
            </div>
          </div>
          <div className="rounded-xl border border-slate-800 bg-slate-900/70 px-3.5 py-2.5">
            <div className="text-[11px] text-slate-400">Total Credits</div>
            <div className="mt-0.5 font-mono text-base font-semibold text-amber-400">
              {report ? formatCents(report.total_credit_cents) : "—"}
            </div>
          </div>
          <div className="rounded-xl border border-slate-800 bg-slate-900/70 px-3.5 py-2.5">
            <div className="text-[11px] text-slate-400">Ending Balance</div>
            <div className="mt-0.5 font-mono text-base font-semibold text-sky-400">
              {report ? formatCents(report.ending_balance_cents) : "—"}
            </div>
          </div>
          <div className="rounded-xl border border-slate-800 bg-slate-900/70 px-3.5 py-2.5">
            <div className="text-[11px] text-slate-400">Transactions</div>
            <div className="mt-0.5 font-mono text-base font-semibold text-slate-100">
              {report ? filteredRows.length : "—"}
              {report && filteredRows.length !== report.rows.length && (
                <span className="ml-1 text-xs font-normal text-slate-400">
                  / {report.rows.length}
                </span>
              )}
            </div>
          </div>
        </div>

        {/* Filter Bar */}
        <div className="flex flex-wrap items-center gap-3 border-b border-slate-800 bg-slate-950 px-6 py-3">
          <div className="relative flex-1 min-w-[200px]">
            <Search className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter by entry #, type, memo, status..."
              className="w-full rounded-lg border border-slate-800 bg-slate-900 pl-8 pr-3 py-1.5 text-xs text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none"
            />
          </div>
          <div className="flex items-center gap-2 text-xs text-slate-400">
            <Calendar className="h-3.5 w-3.5" />
            <input
              type="date"
              value={fromFilter}
              onChange={(e) => setFromFilter(e.target.value)}
              className="rounded-lg border border-slate-800 bg-slate-900 px-2 py-1.5 text-xs text-slate-200 focus:border-sky-500 focus:outline-none"
            />
            <span>to</span>
            <input
              type="date"
              value={toFilter}
              onChange={(e) => setToFilter(e.target.value)}
              className="rounded-lg border border-slate-800 bg-slate-900 px-2 py-1.5 text-xs text-slate-200 focus:border-sky-500 focus:outline-none"
            />
          </div>
          <button
            type="button"
            onClick={() => void reload()}
            disabled={loading}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-800 disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
        </div>

        {/* Table Body */}
        <div className="flex-1 overflow-auto bg-slate-950">
          {error ? (
            <div className="m-6 rounded-xl border border-rose-500/30 bg-rose-500/10 p-4 text-sm text-rose-300">
              {error}
            </div>
          ) : loading && !report ? (
            <div className="flex items-center justify-center py-16 text-sm text-slate-400">
              <RefreshCw className="mr-2 h-4 w-4 animate-spin text-sky-400" />
              Loading drilldown transactions...
            </div>
          ) : filteredRows.length === 0 ? (
            <div className="flex flex-col items-center justify-center py-16 text-center text-sm text-slate-400">
              <FileSearch className="mb-2 h-8 w-8 text-slate-600" />
              <p>No transactions match the selected filters.</p>
            </div>
          ) : (
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 z-10 border-b border-slate-800 bg-slate-900/95 text-[11px] uppercase tracking-wider text-slate-400">
                <tr>
                  <th className="px-4 py-2.5 font-medium">Date</th>
                  <th className="px-4 py-2.5 font-medium">Entry #</th>
                  <th className="px-4 py-2.5 font-medium">Source</th>
                  <th className="px-4 py-2.5 font-medium">Status</th>
                  <th className="px-4 py-2.5 font-medium">Memo</th>
                  <th className="px-4 py-2.5 font-medium text-right">Debit</th>
                  <th className="px-4 py-2.5 font-medium text-right">Credit</th>
                  <th className="px-4 py-2.5 font-medium text-right">
                    Running Balance
                  </th>
                  <th className="px-3 py-2.5 w-8" />
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {filteredRows.map((row, idx) => (
                  <tr
                    key={`${row.entry_id}-${idx}`}
                    onClick={() => onInspectJournalEntry?.(row.entry_id)}
                    className={`transition-colors ${
                      onInspectJournalEntry
                        ? "cursor-pointer hover:bg-slate-900/80"
                        : "hover:bg-slate-900/40"
                    }`}
                  >
                    <td className="whitespace-nowrap px-4 py-2.5 font-mono text-slate-300">
                      {row.entry_date}
                    </td>
                    <td className="whitespace-nowrap px-4 py-2.5 font-mono font-medium text-sky-400">
                      {row.entry_number}
                    </td>
                    <td className="whitespace-nowrap px-4 py-2.5">
                      <span className="rounded border border-slate-700 bg-slate-900 px-1.5 py-0.5 text-[10px] font-medium text-slate-300">
                        {row.source_type}
                      </span>
                    </td>
                    <td className="whitespace-nowrap px-4 py-2.5">
                      <span
                        className={`rounded px-1.5 py-0.5 text-[10px] font-medium ${
                          row.status === "Posted"
                            ? "bg-emerald-500/15 text-emerald-400 border border-emerald-500/30"
                            : row.status === "Voided"
                              ? "bg-rose-500/15 text-rose-400 border border-rose-500/30"
                              : "bg-amber-500/15 text-amber-400 border border-amber-500/30"
                        }`}
                      >
                        {row.status}
                      </span>
                    </td>
                    <td className="max-w-xs truncate px-4 py-2.5 text-slate-300">
                      {row.memo || "—"}
                    </td>
                    <td className="whitespace-nowrap px-4 py-2.5 text-right font-mono text-emerald-400">
                      {row.debit_cents > 0 ? formatCents(row.debit_cents) : "—"}
                    </td>
                    <td className="whitespace-nowrap px-4 py-2.5 text-right font-mono text-amber-400">
                      {row.credit_cents > 0 ? formatCents(row.credit_cents) : "—"}
                    </td>
                    <td className="whitespace-nowrap px-4 py-2.5 text-right font-mono font-semibold text-slate-100">
                      {formatCents(row.running_balance_cents)}
                    </td>
                    <td className="px-3 py-2.5 text-slate-500">
                      {onInspectJournalEntry && (
                        <ArrowUpRight className="h-3.5 w-3.5" />
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>

        {/* Footer */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-slate-800 bg-slate-900/90 px-6 py-3">
          <div className="text-xs text-slate-400">
            {onInspectJournalEntry
              ? "Click any row to inspect the underlying journal entry."
              : "Chronological account activity drilldown."}
          </div>
          <div className="flex items-center gap-2">
            {onOpenRegister && (
              <button
                type="button"
                onClick={() => onOpenRegister(accountId)}
                className="inline-flex items-center gap-1.5 rounded-lg bg-sky-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400 transition-colors"
              >
                <BookOpen className="h-3.5 w-3.5" />
                Open Account Register
              </button>
            )}
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-slate-700 bg-slate-800 px-3.5 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-700 transition-colors"
            >
              Close
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
