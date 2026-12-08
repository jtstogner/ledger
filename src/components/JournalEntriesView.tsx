import React, { useEffect, useMemo, useState } from "react";
import {
  Plus,
  Trash2,
  Scale,
  CheckCircle2,
  AlertTriangle,
  RotateCcw,
  Ban,
  Search,
  ChevronDown,
  ChevronRight,
  Send,
  FileText,
} from "lucide-react";
import {
  AccountWithBalance,
  JournalEntry,
  NewJournalEntryInput,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { AccountSelect } from "./ThemedSelect";

interface DraftLineRow {
  key: string;
  accountId: string;
  description: string;
  debitStr: string;
  creditStr: string;
}

interface Props {
  accounts: AccountWithBalance[];
  entries: JournalEntry[];
  nextEntryNumber: string;
  selectedEntryId: string | null;
  onCreateEntry: (input: NewJournalEntryInput) => Promise<void>;
  onPostDraft: (entryId: string) => Promise<void>;
  onReverseEntry: (entryId: string, reversalDate: string) => Promise<void>;
  onVoidEntry: (entryId: string, reason: string) => Promise<void>;
  onOpenRegister: (accountId: string) => void;
  onCloseForm?: () => void;
}

export const JournalEntriesView: React.FC<Props> = ({
  accounts,
  entries,
  nextEntryNumber,
  selectedEntryId,
  onCreateEntry,
  onPostDraft,
  onReverseEntry,
  onVoidEntry,
  onOpenRegister,
  onCloseForm,
}) => {
  const activeAccounts = useMemo(
    () => accounts.filter((a) => a.account.is_active),
    [accounts]
  );

  const [entryNumber, setEntryNumber] = useState(nextEntryNumber);
  const [entryDate, setEntryDate] = useState(todayIsoDate);
  const [memo, setMemo] = useState("");
  const [lines, setLines] = useState<DraftLineRow[]>([
    {
      key: "line-1",
      accountId: "",
      description: "",
      debitStr: "",
      creditStr: "",
    },
    {
      key: "line-2",
      accountId: "",
      description: "",
      debitStr: "",
      creditStr: "",
    },
  ]);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [successMsg, setSuccessMsg] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  // History filters
  const [statusFilter, setStatusFilter] = useState<string>("ALL");
  const [searchQuery, setSearchQuery] = useState("");
  const [expandedIds, setExpandedIds] = useState<Set<string>>(new Set());

  useEffect(() => {
    setEntryNumber(nextEntryNumber);
  }, [nextEntryNumber]);

  useEffect(() => {
    if (selectedEntryId) {
      setExpandedIds((prev) => new Set(prev).add(selectedEntryId));
    }
  }, [selectedEntryId]);

  const totals = useMemo(() => {
    let debitCents = 0;
    let creditCents = 0;
    for (const l of lines) {
      debitCents += parseDollarsToCents(l.debitStr);
      creditCents += parseDollarsToCents(l.creditStr);
    }
    const diffCents = debitCents - creditCents;
    const isBalanced = debitCents > 0 && diffCents === 0;
    return { debitCents, creditCents, diffCents, isBalanced };
  }, [lines]);

  const updateLine = (
    index: number,
    patch: Partial<DraftLineRow>
  ) => {
    setLines((prev) =>
      prev.map((row, idx) => (idx === index ? { ...row, ...patch } : row))
    );
  };

  const addLine = () => {
    setLines((prev) => [
      ...prev,
      {
        key: `line-${Date.now()}-${prev.length + 1}`,
        accountId: "",
        description: memo,
        debitStr: "",
        creditStr: "",
      },
    ]);
  };

  const removeLine = (index: number) => {
    if (lines.length <= 2) return;
    setLines((prev) => prev.filter((_, idx) => idx !== index));
  };

  const autoBalanceLine = (index: number) => {
    let otherDebits = 0;
    let otherCredits = 0;
    lines.forEach((l, idx) => {
      if (idx === index) return;
      otherDebits += parseDollarsToCents(l.debitStr);
      otherCredits += parseDollarsToCents(l.creditStr);
    });
    const diff = otherDebits - otherCredits;
    if (diff > 0) {
      updateLine(index, {
        debitStr: "",
        creditStr: (diff / 100).toFixed(2),
      });
    } else if (diff < 0) {
      updateLine(index, {
        debitStr: (Math.abs(diff) / 100).toFixed(2),
        creditStr: "",
      });
    }
  };

  const handleSave = async (
    postImmediately: boolean,
    afterSave: "NEW" | "CLOSE" = "NEW"
  ) => {
    setErrorMsg(null);
    setSuccessMsg(null);

    const nonEmptyLines = lines.filter(
      (l) =>
        l.accountId ||
        parseDollarsToCents(l.debitStr) > 0 ||
        parseDollarsToCents(l.creditStr) > 0
    );

    if (nonEmptyLines.length < 2) {
      setErrorMsg("Please enter at least 2 journal split lines.");
      return;
    }

    setSubmitting(true);
    try {
      await onCreateEntry({
        entry_number: entryNumber.trim() || null,
        entry_date: entryDate,
        memo: memo.trim() || "General Journal Entry",
        post_immediately: postImmediately,
        source_type: "GENERAL_JOURNAL",
        lines: nonEmptyLines.map((l) => ({
          account_id: l.accountId,
          description: l.description.trim() || memo.trim(),
          debit_cents: parseDollarsToCents(l.debitStr),
          credit_cents: parseDollarsToCents(l.creditStr),
        })),
      });

      setMemo("");
      setLines([
        {
          key: `line-${Date.now()}-1`,
          accountId: "",
          description: "",
          debitStr: "",
          creditStr: "",
        },
        {
          key: `line-${Date.now()}-2`,
          accountId: "",
          description: "",
          debitStr: "",
          creditStr: "",
        },
      ]);
      setSuccessMsg(
        postImmediately
          ? `Posted Journal Entry ${entryNumber} successfully.`
          : `Saved Draft Journal Entry ${entryNumber}.`
      );
      if (afterSave === "CLOSE") {
        onCloseForm?.();
      }
    } catch (err: any) {
      setErrorMsg(
        typeof err === "string"
          ? err
          : err?.message || "Failed to save journal entry"
      );
    } finally {
      setSubmitting(false);
    }
  };

  const filteredEntries = useMemo(() => {
    return entries.filter((e) => {
      if (
        statusFilter !== "ALL" &&
        e.status.toUpperCase() !== statusFilter.toUpperCase()
      ) {
        return false;
      }
      if (searchQuery.trim()) {
        const q = searchQuery.trim().toLowerCase();
        const matchesHeader =
          e.entry_number.toLowerCase().includes(q) ||
          e.entry_date.toLowerCase().includes(q) ||
          e.memo.toLowerCase().includes(q) ||
          e.source_type.toLowerCase().includes(q) ||
          formatCents(e.total_debit_cents).toLowerCase().includes(q);
        const matchesLine = e.lines.some(
          (l) =>
            l.account_code.toLowerCase().includes(q) ||
            l.account_name.toLowerCase().includes(q) ||
            l.description.toLowerCase().includes(q) ||
            formatCents(l.debit_cents).toLowerCase().includes(q) ||
            formatCents(l.credit_cents).toLowerCase().includes(q)
        );
        return matchesHeader || matchesLine;
      }
      return true;
    });
  }, [entries, statusFilter, searchQuery]);

  const toggleExpand = (id: string) => {
    setExpandedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  return (
    <div className="space-y-6">
      {/* Make General Journal Entries Card */}
      <div
        onKeyDown={(e) => {
          if (
            (e.ctrlKey || e.metaKey) &&
            e.key === "Enter" &&
            totals.isBalanced &&
            !submitting
          ) {
            e.preventDefault();
            void handleSave(true, e.shiftKey ? "CLOSE" : "NEW");
          }
        }}
        className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden shadow-lg"
      >
        <div className="px-5 py-4 bg-slate-950/70 border-b border-slate-800 flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-2.5">
            <div className="p-2 rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-emerald-400">
              <Scale className="w-5 h-5" />
            </div>
            <div>
              <h2 className="text-base font-semibold text-slate-100">
                Make General Journal Entries
              </h2>
              <p className="text-xs text-slate-400">
                Double-entry split editor · Total Debits must equal Total
                Credits
              </p>
            </div>
          </div>

          {/* Live Balance Status Pill */}
          <div
            className={`inline-flex items-center gap-2 px-3.5 py-1.5 rounded-full text-xs font-semibold border ${
              totals.isBalanced
                ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                : totals.debitCents === 0 && totals.creditCents === 0
                ? "bg-slate-800 text-slate-400 border-slate-700"
                : "bg-amber-500/15 text-amber-300 border-amber-500/30"
            }`}
          >
            {totals.isBalanced ? (
              <>
                <CheckCircle2 className="w-4 h-4 text-emerald-400" />
                Balanced ({formatCents(totals.debitCents)})
              </>
            ) : totals.debitCents === 0 && totals.creditCents === 0 ? (
              <span>Enter debit & credit amounts</span>
            ) : (
              <>
                <AlertTriangle className="w-4 h-4 text-amber-400" />
                Out of Balance by {formatCents(Math.abs(totals.diffCents))} (
                {totals.diffCents > 0 ? "Need Credit" : "Need Debit"})
              </>
            )}
          </div>
        </div>

        <div className="p-5 space-y-4">
          {errorMsg && (
            <div className="p-3 rounded-lg bg-rose-950/80 border border-rose-800 text-rose-200 text-xs flex items-center gap-2">
              <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0" />
              <span>{errorMsg}</span>
            </div>
          )}
          {successMsg && (
            <div className="p-3 rounded-lg bg-emerald-950/80 border border-emerald-800 text-emerald-200 text-xs flex items-center gap-2">
              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
              <span>{successMsg}</span>
            </div>
          )}

          {/* Header Fields */}
          <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
            <div>
              <label className="block text-xs font-medium text-slate-300 mb-1">
                Entry No.
              </label>
              <input
                type="text"
                value={entryNumber}
                onChange={(e) => setEntryNumber(e.target.value)}
                className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm font-mono text-emerald-400 focus:outline-none focus:border-emerald-500"
              />
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-300 mb-1">
                Entry Date
              </label>
              <input
                type="date"
                value={entryDate}
                onChange={(e) => setEntryDate(e.target.value)}
                className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm text-slate-100 focus:outline-none focus:border-emerald-500"
              />
            </div>

            <div className="md:col-span-2">
              <label className="block text-xs font-medium text-slate-300 mb-1">
                Journal Entry Memo / Narration
              </label>
              <input
                type="text"
                value={memo}
                onChange={(e) => setMemo(e.target.value)}
                placeholder="e.g. Record monthly equipment depreciation or owner capital contribution"
                className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm text-slate-100 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
              />
            </div>
          </div>

          {/* Multi-Line Split Grid */}
          <div className="border border-slate-800 rounded-xl overflow-hidden">
            <table className="w-full text-left border-collapse">
              <thead>
                <tr className="bg-slate-950 text-[11px] font-semibold uppercase tracking-wider text-slate-400 border-b border-slate-800">
                  <th className="py-2.5 px-3 w-10 text-center">#</th>
                  <th className="py-2.5 px-3 w-80">Account</th>
                  <th className="py-2.5 px-3">Line Description / Memo</th>
                  <th className="py-2.5 px-3 w-36 text-right">Debit ($)</th>
                  <th className="py-2.5 px-3 w-36 text-right">Credit ($)</th>
                  <th className="py-2.5 px-3 w-28 text-center">Balance / Del</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70 text-sm bg-slate-950/30">
                {lines.map((line, idx) => (
                  <tr key={line.key} className="hover:bg-slate-800/30">
                    <td className="py-2 px-3 text-center font-mono text-xs text-slate-500">
                      {idx + 1}
                    </td>
                    <td className="py-2 px-3">
                      <AccountSelect
                        accounts={activeAccounts}
                        value={line.accountId}
                        onChange={(accountId) =>
                          updateLine(idx, { accountId })
                        }
                        placeholder="Select Account..."
                      />
                    </td>
                    <td className="py-2 px-3">
                      <input
                        type="text"
                        value={line.description}
                        onChange={(e) =>
                          updateLine(idx, { description: e.target.value })
                        }
                        placeholder="Line memo..."
                        className="w-full px-2.5 py-1.5 bg-slate-950 border border-slate-800 rounded-lg text-xs text-slate-100 placeholder-slate-600 focus:outline-none focus:border-emerald-500"
                      />
                    </td>
                    <td className="py-2 px-3">
                      <input
                        type="text"
                        inputMode="decimal"
                        value={line.debitStr}
                        onChange={(e) =>
                          updateLine(idx, {
                            debitStr: e.target.value,
                            creditStr: e.target.value ? "" : line.creditStr,
                          })
                        }
                        placeholder="0.00"
                        className="w-full px-2.5 py-1.5 bg-slate-950 border border-slate-800 rounded-lg text-right font-mono text-xs text-emerald-300 placeholder-slate-600 focus:outline-none focus:border-emerald-500 tabular-nums"
                      />
                    </td>
                    <td className="py-2 px-3">
                      <input
                        type="text"
                        inputMode="decimal"
                        value={line.creditStr}
                        onChange={(e) =>
                          updateLine(idx, {
                            creditStr: e.target.value,
                            debitStr: e.target.value ? "" : line.debitStr,
                          })
                        }
                        onKeyDown={(e) => {
                          if (
                            idx === lines.length - 1 &&
                            e.key === "Tab" &&
                            !e.shiftKey &&
                            (parseDollarsToCents(line.debitStr) > 0 ||
                              parseDollarsToCents(line.creditStr) > 0)
                          ) {
                            addLine();
                          }
                        }}
                        placeholder="0.00"
                        className="w-full px-2.5 py-1.5 bg-slate-950 border border-slate-800 rounded-lg text-right font-mono text-xs text-sky-300 placeholder-slate-600 focus:outline-none focus:border-emerald-500 tabular-nums"
                      />
                    </td>
                    <td className="py-2 px-3 text-center">
                      <div className="inline-flex items-center gap-1">
                        <button
                          type="button"
                          onClick={() => autoBalanceLine(idx)}
                          title="Auto-balance remaining difference on this line"
                          className="px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 text-[11px] font-medium text-emerald-300 transition-colors cursor-pointer"
                        >
                          Auto
                        </button>
                        <button
                          type="button"
                          disabled={lines.length <= 2}
                          onClick={() => removeLine(idx)}
                          title="Remove split line"
                          className="p-1 rounded text-slate-400 hover:text-rose-400 disabled:opacity-30 cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr className="bg-slate-950/90 border-t border-slate-800 text-xs font-semibold">
                  <td colSpan={3} className="py-2.5 px-3">
                    <button
                      type="button"
                      onClick={addLine}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 transition-colors cursor-pointer"
                    >
                      <Plus className="w-3.5 h-3.5 text-emerald-400" />
                      Add Split Line
                    </button>
                  </td>
                  <td className="py-2.5 px-3 text-right font-mono text-sm text-emerald-400 tabular-nums">
                    {formatCents(totals.debitCents)}
                  </td>
                  <td className="py-2.5 px-3 text-right font-mono text-sm text-sky-400 tabular-nums">
                    {formatCents(totals.creditCents)}
                  </td>
                  <td className="py-2.5 px-3 text-center font-mono text-xs">
                    {totals.diffCents === 0 ? (
                      <span className="text-emerald-400">$0.00</span>
                    ) : (
                      <span className="text-amber-400">
                        {formatCents(Math.abs(totals.diffCents))}
                      </span>
                    )}
                  </td>
                </tr>
              </tfoot>
            </table>
          </div>

          <div className="flex flex-wrap items-center justify-end gap-2.5 pt-1">
            <button
              type="button"
              disabled={submitting || !totals.isBalanced}
              onClick={() => void handleSave(false, "NEW")}
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 text-xs font-semibold transition-colors cursor-pointer disabled:opacity-40"
            >
              <FileText className="w-4 h-4" />
              Save as Draft
            </button>
            <button
              type="button"
              disabled={submitting || !totals.isBalanced}
              onClick={() => void handleSave(true, "CLOSE")}
              title="Ctrl+Shift+Enter"
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-100 text-xs font-semibold transition-colors cursor-pointer disabled:opacity-40"
            >
              Save &amp; Close
            </button>
            <button
              type="button"
              disabled={submitting || !totals.isBalanced}
              onClick={() => void handleSave(true, "NEW")}
              title="Ctrl+Enter"
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold transition-colors cursor-pointer disabled:opacity-40"
            >
              <Send className="w-4 h-4" />
              {submitting ? "Posting..." : "Save & New"}
            </button>
          </div>
        </div>
      </div>

      {/* Journal Entries History Explorer */}
      <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
        <div className="px-5 py-4 bg-slate-950/70 border-b border-slate-800 flex flex-wrap items-center justify-between gap-4">
          <div>
            <h3 className="text-sm font-semibold text-slate-100">
              General Journal Register ({filteredEntries.length} entries)
            </h3>
            <p className="text-xs text-slate-400">
              Click any entry to inspect split lines, reverse posted entries, or
              void
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-3">
            <div className="flex items-center gap-1">
              {["ALL", "POSTED", "DRAFT", "VOIDED"].map((st) => (
                <button
                  key={st}
                  onClick={() => setStatusFilter(st)}
                  className={`px-2.5 py-1 rounded-md text-xs font-medium cursor-pointer ${
                    statusFilter === st
                      ? "bg-emerald-500 text-slate-950 font-semibold"
                      : "bg-slate-800 text-slate-300 hover:bg-slate-700"
                  }`}
                >
                  {st}
                </button>
              ))}
            </div>

            <div className="relative">
              <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Filter JE-#, memo, account..."
                className="pl-8 pr-3 py-1.5 bg-slate-950 border border-slate-800 rounded-lg text-xs text-slate-100 placeholder-slate-500 focus:outline-none focus:border-emerald-500 w-56"
              />
            </div>
          </div>
        </div>

        <div className="divide-y divide-slate-800/70">
          {filteredEntries.length === 0 ? (
            <div className="py-10 text-center text-sm text-slate-500">
              No journal entries match the current filter.
            </div>
          ) : (
            filteredEntries.map((entry) => {
              const isExpanded = expandedIds.has(entry.id);
              return (
                <div key={entry.id} className="bg-slate-900/60">
                  <div
                    onClick={() => toggleExpand(entry.id)}
                    className="px-5 py-3.5 flex flex-wrap items-center justify-between gap-4 hover:bg-slate-800/40 cursor-pointer transition-colors"
                  >
                    <div className="flex items-center gap-3">
                      {isExpanded ? (
                        <ChevronDown className="w-4 h-4 text-emerald-400" />
                      ) : (
                        <ChevronRight className="w-4 h-4 text-slate-400" />
                      )}
                      <span className="font-mono text-xs font-bold text-emerald-400">
                        {entry.entry_number}
                      </span>
                      <span className="font-mono text-xs text-slate-400">
                        {entry.entry_date}
                      </span>
                      <span
                        className={`text-[10px] font-semibold px-2 py-0.5 rounded uppercase ${
                          entry.status === "Posted"
                            ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                            : entry.status === "Draft"
                            ? "bg-amber-500/15 text-amber-300 border border-amber-500/30"
                            : "bg-rose-500/15 text-rose-300 border border-rose-500/30 line-through"
                        }`}
                      >
                        {entry.status}
                      </span>
                      <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-slate-800 text-slate-400">
                        {entry.source_type}
                      </span>
                      {entry.reversed_by_id && (
                        <span className="text-[10px] px-2 py-0.5 rounded bg-indigo-500/20 text-indigo-300 border border-indigo-500/30">
                          Reversed
                        </span>
                      )}
                      <span className="text-sm font-medium text-slate-200">
                        {entry.memo}
                      </span>
                    </div>

                    <div className="flex items-center gap-4">
                      <div className="text-right font-mono text-sm font-semibold text-slate-100 tabular-nums">
                        {formatCents(entry.total_debit_cents)}
                      </div>

                      <div
                        className="flex items-center gap-1.5"
                        onClick={(e) => e.stopPropagation()}
                      >
                        {entry.status === "Draft" && (
                          <button
                            onClick={() => onPostDraft(entry.id)}
                            className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-semibold cursor-pointer"
                          >
                            <Send className="w-3 h-3" />
                            Post
                          </button>
                        )}
                        {entry.status === "Posted" && !entry.reversed_by_id && (
                          <button
                            onClick={() =>
                              onReverseEntry(entry.id, todayIsoDate())
                            }
                            title="Create reversing journal entry"
                            className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 text-indigo-300 text-xs font-medium cursor-pointer"
                          >
                            <RotateCcw className="w-3 h-3" />
                            Reverse
                          </button>
                        )}
                        {entry.status !== "Voided" && (
                          <button
                            onClick={() =>
                              onVoidEntry(entry.id, "User voided entry")
                            }
                            title="Void journal entry"
                            className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-slate-800 hover:bg-rose-950 text-rose-300 text-xs font-medium cursor-pointer"
                          >
                            <Ban className="w-3 h-3" />
                            Void
                          </button>
                        )}
                      </div>
                    </div>
                  </div>

                  {isExpanded && (
                    <div className="px-10 pb-4 pt-1 bg-slate-950/60 border-t border-slate-800/50">
                      <table className="w-full text-left text-xs border-collapse">
                        <thead>
                          <tr className="text-slate-400 border-b border-slate-800">
                            <th className="py-2 px-2 w-12">Line</th>
                            <th className="py-2 px-2 w-64">Account</th>
                            <th className="py-2 px-2">Description</th>
                            <th className="py-2 px-2 w-32 text-right">Debit</th>
                            <th className="py-2 px-2 w-32 text-right">
                              Credit
                            </th>
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-800/40">
                          {entry.lines.map((line) => (
                            <tr key={line.id} className="hover:bg-slate-900/50">
                              <td className="py-2 px-2 font-mono text-slate-500">
                                {line.line_number}
                              </td>
                              <td className="py-2 px-2">
                                <button
                                  onClick={() =>
                                    onOpenRegister(line.account_id)
                                  }
                                  className="font-mono text-emerald-400 hover:underline text-left cursor-pointer"
                                >
                                  {line.account_code} · {line.account_name}
                                </button>
                              </td>
                              <td className="py-2 px-2 text-slate-300">
                                {line.description}
                              </td>
                              <td className="py-2 px-2 text-right font-mono text-slate-200 tabular-nums">
                                {formatCents(line.debit_cents, true)}
                              </td>
                              <td className="py-2 px-2 text-right font-mono text-slate-200 tabular-nums">
                                {formatCents(line.credit_cents, true)}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
};

