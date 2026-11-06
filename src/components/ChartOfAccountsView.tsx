import React, { useMemo, useState } from "react";
import {
  Plus,
  Search,
  BookOpen,
  Edit3,
  FolderTree,
  CheckCircle2,
  XCircle,
  CornerDownRight,
} from "lucide-react";
import {
  ACCOUNT_SUBTYPE_OPTIONS,
  AccountSubtype,
  AccountType,
  AccountWithBalance,
  NewAccountInput,
  UpdateAccountInput,
  formatCents,
  formatSubtypeLabel,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { AccountSelect, ThemedSelect } from "./ThemedSelect";
import { QuickBooksContextMenu } from "./QuickBooksContextMenu";

interface Props {
  accounts: AccountWithBalance[];
  onCreateAccount: (input: NewAccountInput) => Promise<void>;
  onUpdateAccount: (input: UpdateAccountInput) => Promise<void>;
  onOpenRegister: (accountId: string) => void;
}

const TYPE_BADGE_CLASSES: Record<AccountType, string> = {
  Asset: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
  Liability: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  Equity: "bg-indigo-500/15 text-indigo-300 border-indigo-500/30",
  Revenue: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  Expense: "bg-rose-500/15 text-rose-300 border-rose-500/30",
};

export const ChartOfAccountsView: React.FC<Props> = ({
  accounts,
  onCreateAccount,
  onUpdateAccount,
  onOpenRegister,
}) => {
  const [selectedType, setSelectedType] = useState<AccountType | "ALL">("ALL");
  const [searchQuery, setSearchQuery] = useState("");
  const [showInactive, setShowInactive] = useState(false);

  // Modal state
  const [modalOpen, setModalOpen] = useState(false);
  const [editingAccount, setEditingAccount] = useState<AccountWithBalance | null>(
    null
  );
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [subtype, setSubtype] = useState<AccountSubtype>("Bank");
  const [parentId, setParentId] = useState<string>("");
  const [description, setDescription] = useState("");
  const [openingBalanceStr, setOpeningBalanceStr] = useState("");
  const [openingBalanceDate, setOpeningBalanceDate] = useState(todayIsoDate);
  const [isActive, setIsActive] = useState(true);
  const [formError, setFormError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    item: AccountWithBalance;
  } | null>(null);

  // Compute summary metrics across active accounts
  const summary = useMemo(() => {
    let assets = 0;
    let liabilities = 0;
    let equity = 0;
    let revenue = 0;
    let expenses = 0;

    for (const item of accounts) {
      switch (item.account.account_type) {
        case "Asset":
          assets += item.balance_cents;
          break;
        case "Liability":
          liabilities += item.balance_cents;
          break;
        case "Equity":
          equity += item.balance_cents;
          break;
        case "Revenue":
          revenue += item.balance_cents;
          break;
        case "Expense":
          expenses += item.balance_cents;
          break;
      }
    }
    const netIncome = revenue - expenses;
    return {
      assets,
      liabilities,
      equity,
      revenue,
      expenses,
      netIncome,
      totalEquityWithNetIncome: equity + netIncome,
    };
  }, [accounts]);

  const filteredAccounts = useMemo(() => {
    return accounts.filter((item) => {
      if (!showInactive && !item.account.is_active) return false;
      if (selectedType !== "ALL" && item.account.account_type !== selectedType)
        return false;
      if (searchQuery.trim()) {
        const q = searchQuery.trim().toLowerCase();
        return (
          item.account.code.toLowerCase().includes(q) ||
          item.account.name.toLowerCase().includes(q) ||
          item.account.description.toLowerCase().includes(q) ||
          item.account.account_type.toLowerCase().includes(q) ||
          item.account.account_subtype.toLowerCase().includes(q) ||
          formatSubtypeLabel(item.account.account_subtype)
            .toLowerCase()
            .includes(q) ||
          formatCents(item.balance_cents).toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [accounts, showInactive, selectedType, searchQuery]);

  const idToAccount = useMemo(() => {
    const map = new Map<string, AccountWithBalance>();
    accounts.forEach((a) => map.set(a.account.id, a));
    return map;
  }, [accounts]);

  const openCreateModal = () => {
    setEditingAccount(null);
    setCode("");
    setName("");
    setSubtype("Bank");
    setParentId("");
    setDescription("");
    setOpeningBalanceStr("");
    setOpeningBalanceDate(todayIsoDate());
    setIsActive(true);
    setFormError(null);
    setModalOpen(true);
  };

  const openEditModal = (item: AccountWithBalance) => {
    setEditingAccount(item);
    setCode(item.account.code);
    setName(item.account.name);
    setSubtype(item.account.account_subtype);
    setParentId(item.account.parent_id ?? "");
    setDescription(item.account.description);
    setIsActive(item.account.is_active);
    setFormError(null);
    setModalOpen(true);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);
    setSubmitting(true);
    try {
      if (editingAccount) {
        await onUpdateAccount({
          id: editingAccount.account.id,
          code,
          name,
          account_subtype: subtype,
          parent_id: parentId || null,
          description,
          is_active: isActive,
        });
      } else {
        await onCreateAccount({
          code,
          name,
          account_subtype: subtype,
          parent_id: parentId || null,
          description,
          opening_balance_cents: parseDollarsToCents(openingBalanceStr),
          opening_balance_date: openingBalanceDate || null,
        });
      }
      setModalOpen(false);
    } catch (err: any) {
      setFormError(typeof err === "string" ? err : err?.message || "Failed to save account");
    } finally {
      setSubmitting(false);
    }
  };

  const selectedSubtypeMeta = ACCOUNT_SUBTYPE_OPTIONS.find(
    (s) => s.subtype === subtype
  );

  return (
    <div className="space-y-6">
      {/* Summary KPI Strip */}
      <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
        <div className="bg-slate-900/90 border border-slate-800 rounded-xl p-4">
          <div className="text-xs font-medium uppercase tracking-wider text-slate-400">
            Total Assets
          </div>
          <div className="mt-1 text-2xl font-bold text-emerald-400 tabular-nums">
            {formatCents(summary.assets)}
          </div>
          <div className="mt-1 text-xs text-slate-500">
            Normal Balance: Debit (DR)
          </div>
        </div>

        <div className="bg-slate-900/90 border border-slate-800 rounded-xl p-4">
          <div className="text-xs font-medium uppercase tracking-wider text-slate-400">
            Total Liabilities
          </div>
          <div className="mt-1 text-2xl font-bold text-amber-400 tabular-nums">
            {formatCents(summary.liabilities)}
          </div>
          <div className="mt-1 text-xs text-slate-500">
            Normal Balance: Credit (CR)
          </div>
        </div>

        <div className="bg-slate-900/90 border border-slate-800 rounded-xl p-4">
          <div className="text-xs font-medium uppercase tracking-wider text-slate-400">
            Equity + Net Income
          </div>
          <div className="mt-1 text-2xl font-bold text-indigo-400 tabular-nums">
            {formatCents(summary.totalEquityWithNetIncome)}
          </div>
          <div className="mt-1 text-xs text-slate-500">
            A ({formatCents(summary.assets)}) = L + E (
            {formatCents(
              summary.liabilities + summary.totalEquityWithNetIncome
            )}
            )
          </div>
        </div>

        <div className="bg-slate-900/90 border border-slate-800 rounded-xl p-4">
          <div className="text-xs font-medium uppercase tracking-wider text-slate-400">
            Net Income (Rev − Exp)
          </div>
          <div
            className={`mt-1 text-2xl font-bold tabular-nums ${
              summary.netIncome >= 0 ? "text-sky-400" : "text-rose-400"
            }`}
          >
            {formatCents(summary.netIncome)}
          </div>
          <div className="mt-1 text-xs text-slate-500">
            Rev {formatCents(summary.revenue)} · Exp{" "}
            {formatCents(summary.expenses)}
          </div>
        </div>
      </div>

      {/* Filter & Action Toolbar */}
      <div className="bg-slate-900/90 border border-slate-800 rounded-xl p-4 flex flex-col lg:flex-row lg:items-center lg:justify-between gap-4">
        <div className="flex flex-wrap items-center gap-1.5">
          {(
            ["ALL", "Asset", "Liability", "Equity", "Revenue", "Expense"] as const
          ).map((tab) => (
            <button
              key={tab}
              onClick={() => setSelectedType(tab)}
              className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors cursor-pointer ${
                selectedType === tab
                  ? "bg-emerald-500 text-slate-950 font-semibold"
                  : "bg-slate-800/80 text-slate-300 hover:bg-slate-800"
              }`}
            >
              {tab === "ALL" ? `All (${accounts.length})` : tab}
            </button>
          ))}
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <div className="relative">
            <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search code, name, or description..."
              className="pl-9 pr-3 py-1.5 bg-slate-950 border border-slate-800 rounded-lg text-sm text-slate-100 placeholder-slate-500 focus:outline-none focus:border-emerald-500 w-64"
            />
          </div>

          <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer select-none">
            <input
              type="checkbox"
              checked={showInactive}
              onChange={(e) => setShowInactive(e.target.checked)}
              className="rounded border-slate-700 bg-slate-950 text-emerald-500 focus:ring-emerald-500"
            />
            Include Inactive
          </label>

          <button
            onClick={openCreateModal}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-semibold text-xs transition-colors cursor-pointer"
          >
            <Plus className="w-4 h-4" />
            New Account
          </button>
        </div>
      </div>

      {/* Chart of Accounts Table */}
      <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse">
            <thead>
              <tr className="bg-slate-950/70 border-b border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                <th className="py-3 px-4 w-24">Code</th>
                <th className="py-3 px-4">Account Name</th>
                <th className="py-3 px-4">Type</th>
                <th className="py-3 px-4">Detail Subtype</th>
                <th className="py-3 px-3 text-center">Normal</th>
                <th className="py-3 px-4 text-right">Total Debits</th>
                <th className="py-3 px-4 text-right">Total Credits</th>
                <th className="py-3 px-4 text-right">Current Balance</th>
                <th className="py-3 px-4 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/60 text-sm">
              {filteredAccounts.length === 0 ? (
                <tr>
                  <td
                    colSpan={9}
                    className="py-10 text-center text-slate-500 text-sm"
                  >
                    No accounts match the current filter.
                  </td>
                </tr>
              ) : (
                filteredAccounts.map((item) => {
                  const { account } = item;
                  const parent = account.parent_id
                    ? idToAccount.get(account.parent_id)
                    : null;

                  return (
                    <tr
                      key={account.id}
                      onDoubleClick={() => onOpenRegister(account.id)}
                      onContextMenu={(e) => {
                        e.preventDefault();
                        e.stopPropagation();
                        setContextMenu({ x: e.clientX, y: e.clientY, item });
                      }}
                      className={`hover:bg-slate-800/50 transition-colors cursor-pointer ${
                        !account.is_active ? "opacity-50" : ""
                      }`}
                    >
                      <td className="py-3 px-4 font-mono text-xs font-semibold text-emerald-400">
                        {account.code}
                      </td>
                      <td className="py-3 px-4">
                        <div
                          className={`flex items-center gap-1.5 ${
                            parent ? "pl-5" : ""
                          }`}
                        >
                          {parent && (
                            <CornerDownRight className="w-3.5 h-3.5 text-slate-500 shrink-0" />
                          )}
                          <div>
                            <div className="font-medium text-slate-100 flex items-center gap-2">
                              <span>{account.name}</span>
                              {account.is_system && (
                                <span className="text-[10px] px-1.5 py-0.5 rounded bg-slate-800 text-slate-400 border border-slate-700">
                                  System
                                </span>
                              )}
                              {!account.is_active && (
                                <span className="text-[10px] px-1.5 py-0.5 rounded bg-rose-950 text-rose-300 border border-rose-800">
                                  Inactive
                                </span>
                              )}
                            </div>
                            {account.description && (
                              <div className="text-xs text-slate-400 line-clamp-1">
                                {account.description}
                              </div>
                            )}
                          </div>
                        </div>
                      </td>
                      <td className="py-3 px-4">
                        <span
                          className={`inline-flex items-center px-2 py-0.5 rounded-md text-xs font-medium border ${
                            TYPE_BADGE_CLASSES[account.account_type]
                          }`}
                        >
                          {account.account_type}
                        </span>
                      </td>
                      <td className="py-3 px-4 text-xs text-slate-300">
                        {formatSubtypeLabel(account.account_subtype)}
                      </td>
                      <td className="py-3 px-3 text-center">
                        <span
                          className={`inline-block font-mono text-[11px] font-semibold px-2 py-0.5 rounded ${
                            account.normal_balance === "Debit"
                              ? "bg-emerald-500/10 text-emerald-300"
                              : "bg-sky-500/10 text-sky-300"
                          }`}
                        >
                          {account.normal_balance === "Debit" ? "DR" : "CR"}
                        </span>
                      </td>
                      <td className="py-3 px-4 text-right font-mono text-xs text-slate-300 tabular-nums">
                        {formatCents(item.total_debit_cents, true)}
                      </td>
                      <td className="py-3 px-4 text-right font-mono text-xs text-slate-300 tabular-nums">
                        {formatCents(item.total_credit_cents, true)}
                      </td>
                      <td
                        className={`py-3 px-4 text-right font-mono text-sm font-semibold tabular-nums ${
                          item.balance_cents < 0
                            ? "text-rose-400"
                            : item.balance_cents > 0
                            ? "text-slate-100"
                            : "text-slate-500"
                        }`}
                      >
                        {formatCents(item.balance_cents)}
                      </td>
                      <td className="py-3 px-4 text-right">
                        <div className="inline-flex items-center gap-1.5">
                          <button
                            onClick={() => onOpenRegister(account.id)}
                            title="Open Account Register"
                            className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md bg-slate-800 hover:bg-slate-700 text-xs text-emerald-300 font-medium transition-colors cursor-pointer"
                          >
                            <BookOpen className="w-3.5 h-3.5" />
                            Register
                          </button>
                          <button
                            onClick={() => openEditModal(item)}
                            title="Edit Account"
                            className="p-1.5 rounded-md bg-slate-800 hover:bg-slate-700 text-slate-300 transition-colors cursor-pointer"
                          >
                            <Edit3 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>

      {/* Create / Edit Account Modal */}
      {contextMenu && (
        <QuickBooksContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          title={`${contextMenu.item.account.code} · ${contextMenu.item.account.name}`}
          onClose={() => setContextMenu(null)}
          items={[
            {
              label: "Use Register",
              shortcut: "Ctrl+R",
              icon: <BookOpen className="w-3.5 h-3.5 text-emerald-500" />,
              onClick: () => onOpenRegister(contextMenu.item.account.id),
            },
            {
              label: "Edit Account...",
              icon: <Edit3 className="w-3.5 h-3.5 text-indigo-500" />,
              onClick: () => openEditModal(contextMenu.item),
            },
            {
              label: "New Sub-Account Under This Account...",
              dividerBefore: true,
              icon: <FolderTree className="w-3.5 h-3.5 text-sky-500" />,
              onClick: () => {
                openCreateModal();
                setSubtype(contextMenu.item.account.account_subtype);
                setParentId(contextMenu.item.account.id);
              },
            },
          ]}
        />
      )}

      {modalOpen && (
        <div className="fixed inset-0 z-50 bg-slate-950/80 backdrop-blur-xs flex items-center justify-center p-4">
          <div className="bg-slate-900 border border-slate-800 rounded-2xl max-w-lg w-full p-6 shadow-2xl">
            <div className="flex items-center justify-between border-b border-slate-800 pb-4">
              <div className="flex items-center gap-2">
                <FolderTree className="w-5 h-5 text-emerald-400" />
                <h3 className="text-lg font-semibold text-slate-100">
                  {editingAccount
                    ? `Edit Account (${editingAccount.account.code})`
                    : "New Chart of Accounts Entry"}
                </h3>
              </div>
              <button
                onClick={() => setModalOpen(false)}
                className="text-slate-400 hover:text-slate-200 text-sm cursor-pointer"
              >
                ✕
              </button>
            </div>

            <form onSubmit={handleSubmit} className="mt-4 space-y-4">
              {formError && (
                <div className="p-3 rounded-lg bg-rose-950/80 border border-rose-800 text-rose-200 text-xs flex items-center gap-2">
                  <XCircle className="w-4 h-4 text-rose-400 shrink-0" />
                  <span>{formError}</span>
                </div>
              )}

              <div className="grid grid-cols-3 gap-3">
                <div>
                  <label className="block text-xs font-medium text-slate-300 mb-1">
                    Account Code *
                  </label>
                  <input
                    type="text"
                    required
                    value={code}
                    onChange={(e) => setCode(e.target.value)}
                    placeholder="e.g. 1020"
                    className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm font-mono text-slate-100 focus:outline-none focus:border-emerald-500"
                  />
                </div>
                <div className="col-span-2">
                  <label className="block text-xs font-medium text-slate-300 mb-1">
                    Account Name *
                  </label>
                  <input
                    type="text"
                    required
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder="e.g. Payroll Checking"
                    className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm text-slate-100 focus:outline-none focus:border-emerald-500"
                  />
                </div>
              </div>

              <div>
                <label className="block text-xs font-medium text-slate-300 mb-1">
                  Account Detail Type (Subtype) *
                </label>
                <ThemedSelect
                  value={subtype}
                  onChange={(val) => setSubtype(val as AccountSubtype)}
                  searchable={true}
                  size="md"
                  options={ACCOUNT_SUBTYPE_OPTIONS.map((opt) => ({
                    value: opt.subtype,
                    label: opt.label,
                    badge: opt.type,
                    sublabel: opt.normalBalance.toUpperCase(),
                  }))}
                />
                {selectedSubtypeMeta && (
                  <p className="mt-1 text-xs text-slate-400">
                    Classification:{" "}
                    <span className="text-emerald-400 font-medium">
                      {selectedSubtypeMeta.type}
                    </span>{" "}
                    · Normal Balance:{" "}
                    <span className="font-mono text-slate-200">
                      {selectedSubtypeMeta.normalBalance.toUpperCase()}
                    </span>
                  </p>
                )}
              </div>

              <div>
                <label className="block text-xs font-medium text-slate-300 mb-1">
                  Sub-Account Of (Optional Parent Account)
                </label>
                <AccountSelect
                  accounts={accounts.filter(
                    (a) =>
                      (!editingAccount ||
                        a.account.id !== editingAccount.account.id) &&
                      (!selectedSubtypeMeta ||
                        a.account.account_type === selectedSubtypeMeta.type)
                  )}
                  value={parentId}
                  onChange={setParentId}
                  allowEmpty={true}
                  emptyLabel="— Top-Level Account —"
                  size="md"
                />
              </div>

              <div>
                <label className="block text-xs font-medium text-slate-300 mb-1">
                  Description
                </label>
                <input
                  type="text"
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Optional notes on how this account is used"
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm text-slate-100 focus:outline-none focus:border-emerald-500"
                />
              </div>

              {!editingAccount ? (
                <div className="grid grid-cols-2 gap-3 p-3 rounded-xl bg-slate-950/70 border border-slate-800">
                  <div>
                    <label className="block text-xs font-medium text-slate-300 mb-1">
                      Opening Balance ($)
                    </label>
                    <input
                      type="text"
                      value={openingBalanceStr}
                      onChange={(e) => setOpeningBalanceStr(e.target.value)}
                      placeholder="0.00"
                      className="w-full px-3 py-1.5 bg-slate-900 border border-slate-800 rounded-lg text-sm font-mono text-slate-100 focus:outline-none focus:border-emerald-500"
                    />
                  </div>
                  <div>
                    <label className="block text-xs font-medium text-slate-300 mb-1">
                      As of Date
                    </label>
                    <input
                      type="date"
                      value={openingBalanceDate}
                      onChange={(e) => setOpeningBalanceDate(e.target.value)}
                      className="w-full px-3 py-1.5 bg-slate-900 border border-slate-800 rounded-lg text-sm text-slate-100 focus:outline-none focus:border-emerald-500"
                    />
                  </div>
                  <div className="col-span-2 text-[11px] text-slate-400">
                    If non-zero, automatically posts a balanced Opening Balance
                    Journal Entry against{" "}
                    <span className="font-mono text-slate-300">
                      3000 · Opening Balance Equity
                    </span>
                    .
                  </div>
                </div>
              ) : (
                <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={isActive}
                    onChange={(e) => setIsActive(e.target.checked)}
                    className="rounded border-slate-700 bg-slate-950 text-emerald-500"
                  />
                  Account is Active
                </label>
              )}

              <div className="flex items-center justify-end gap-2 pt-3 border-t border-slate-800">
                <button
                  type="button"
                  onClick={() => setModalOpen(false)}
                  className="px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-300 cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={submitting}
                  className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-semibold cursor-pointer disabled:opacity-50"
                >
                  <CheckCircle2 className="w-4 h-4" />
                  {submitting
                    ? "Saving..."
                    : editingAccount
                    ? "Save Changes"
                    : "Create Account"}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};

