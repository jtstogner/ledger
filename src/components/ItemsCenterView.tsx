import React, { useEffect, useState } from "react";
import {
  Package,
  Plus,
  Search,
  RefreshCw,
  Tag,
  CheckCircle2,
  X,
} from "lucide-react";
import {
  AccountWithBalance,
  CatalogItem,
  formatCents,
  parseDollarsToCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { AccountSelect, ThemedSelect } from "./ThemedSelect";

interface ItemsCenterViewProps {
  accounts: AccountWithBalance[];
  onDataChanged: () => void;
}

const ITEM_TYPE_OPTIONS = [
  { value: "SERVICE", label: "Service (Hourly / Retainer / Consulting)" },
  { value: "INVENTORY", label: "Inventory Part (Tracked Stock & Avg Cost)" },
  { value: "NON_INVENTORY", label: "Non-Inventory Part (Materials / Supplies)" },
  { value: "OTHER_CHARGE", label: "Other Charge (Shipping / Rush Fee)" },
];

export const ItemsCenterView: React.FC<ItemsCenterViewProps> = ({
  accounts,
  onDataChanged,
}) => {
  const [items, setItems] = useState<CatalogItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [typeFilter, setTypeFilter] = useState("ALL");
  const [showModal, setShowModal] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [banner, setBanner] = useState<string | null>(null);

  // New / Edit Item form state
  const [itemName, setItemName] = useState("");
  const [itemType, setItemType] = useState("SERVICE");
  const [description, setDescription] = useState("");
  const [salesPriceDollars, setSalesPriceDollars] = useState("150.00");
  const [purchaseCostDollars, setPurchaseCostDollars] = useState("0.00");
  const [incomeAccountId, setIncomeAccountId] = useState("");
  const [expenseAccountId, setExpenseAccountId] = useState("");
  const [isTaxable, setIsTaxable] = useState(false);
  const [saving, setSaving] = useState(false);

  const loadItems = async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await ledgerApi.listItems();
      setItems(list);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadItems();
  }, []);

  useEffect(() => {
    const defaultInc = accounts.find(
      (a) => a.account.code === "4000" || a.account.account_type === "Revenue"
    );
    const defaultExp = accounts.find(
      (a) => a.account.code === "5000" || a.account.account_type === "Expense"
    );
    if (!incomeAccountId && defaultInc) {
      setIncomeAccountId(defaultInc.account.id);
    }
    if (!expenseAccountId && defaultExp) {
      setExpenseAccountId(defaultExp.account.id);
    }
  }, [accounts]);

  const handleOpenNew = () => {
    setItemName("");
    setItemType("SERVICE");
    setDescription("");
    setSalesPriceDollars("150.00");
    setPurchaseCostDollars("0.00");
    setIsTaxable(false);
    setShowModal(true);
  };

  const handleEditItem = (item: CatalogItem) => {
    setItemName(item.name);
    setItemType(item.item_type || "SERVICE");
    setDescription(item.description || "");
    setSalesPriceDollars((item.sales_price_cents / 100).toFixed(2));
    setPurchaseCostDollars((item.purchase_cost_cents / 100).toFixed(2));
    if (item.income_account_id) setIncomeAccountId(item.income_account_id);
    if (item.expense_account_id) setExpenseAccountId(item.expense_account_id);
    setIsTaxable(item.is_taxable);
    setShowModal(true);
  };

  const handleSaveItem = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      const created = await ledgerApi.createCatalogItem({
        name: itemName.trim(),
        item_type: itemType,
        description: description.trim(),
        sales_price_cents: parseDollarsToCents(salesPriceDollars),
        purchase_cost_cents: parseDollarsToCents(purchaseCostDollars),
        income_account_id: incomeAccountId || null,
        expense_account_id: expenseAccountId || null,
        is_taxable: isTaxable,
      });
      setBanner(`Saved item "${created.name}" (${created.item_type}).`);
      setShowModal(false);
      await loadItems();
      onDataChanged();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  const accountLabel = (id: string | null) => {
    if (!id) return "Default";
    const found = accounts.find((a) => a.account.id === id);
    return found ? `${found.account.code} · ${found.account.name}` : "Mapped";
  };

  const filteredItems = items.filter((i) => {
    if (typeFilter !== "ALL" && i.item_type !== typeFilter) return false;
    if (!searchQuery.trim()) return true;
    const q = searchQuery.toLowerCase();
    const hay = `${i.name} ${i.item_type} ${i.description} ${(
      i.sales_price_cents / 100
    ).toFixed(2)} ${(i.purchase_cost_cents / 100).toFixed(2)} ${accountLabel(
      i.income_account_id
    )}`.toLowerCase();
    return hay.includes(q);
  });

  return (
    <div className="space-y-4">
      {/* Header Banner */}
      <div className="rounded-xl border border-slate-200/80 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 shadow-xs flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <div className="w-10 h-10 rounded-xl bg-indigo-600 text-white flex items-center justify-center shadow-xs">
            <Package className="w-5 h-5" />
          </div>
          <div>
            <h2 className="text-base font-bold text-slate-900 dark:text-slate-100">
              Items &amp; Services List
            </h2>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              QuickBooks Item List — Service rates, Inventory parts, Non-Inventory
              items, and GL Income/COGS account mappings
            </p>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={loadItems}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-800 text-xs font-medium hover:bg-slate-50 dark:hover:bg-slate-700 cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          <button
            type="button"
            onClick={handleOpenNew}
            className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold shadow-xs cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            New Item / Service
          </button>
        </div>
      </div>

      {banner && (
        <div className="flex items-center justify-between px-4 py-2.5 rounded-xl border border-emerald-200 dark:border-emerald-900/60 bg-emerald-50/80 dark:bg-emerald-950/30 text-emerald-800 dark:text-emerald-200 text-xs">
          <span className="flex items-center gap-2 font-medium">
            <CheckCircle2 className="w-4 h-4 text-emerald-600" />
            {banner}
          </span>
          <button
            type="button"
            onClick={() => setBanner(null)}
            className="text-emerald-600 hover:underline text-[11px] cursor-pointer"
          >
            Dismiss
          </button>
        </div>
      )}

      {error && (
        <div className="px-4 py-2.5 rounded-xl border border-rose-200 dark:border-rose-900/60 bg-rose-50 dark:bg-rose-950/40 text-rose-700 dark:text-rose-300 text-xs">
          {error}
        </div>
      )}

      {/* Search & Filter Bar */}
      <div className="rounded-xl border border-slate-200/80 dark:border-slate-800 bg-white dark:bg-slate-900 p-3.5 shadow-xs flex flex-wrap items-center justify-between gap-3">
        <div className="relative flex-1 min-w-[240px]">
          <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search items by name, type, description, price, or mapped GL account..."
            className="w-full pl-8 pr-3 py-1.5 text-xs rounded-lg border border-slate-300 dark:border-slate-700 bg-slate-50 dark:bg-slate-950"
          />
        </div>
        <div className="w-64">
          <ThemedSelect
            value={typeFilter}
            onChange={setTypeFilter}
            options={[
              { value: "ALL", label: "All Item Types" },
              ...ITEM_TYPE_OPTIONS,
            ]}
          />
        </div>
      </div>

      {/* Items Table */}
      <div className="rounded-xl border border-slate-200/80 dark:border-slate-800 bg-white dark:bg-slate-900 shadow-xs overflow-hidden">
        <table className="w-full text-xs border-collapse">
          <thead className="bg-slate-50 dark:bg-slate-800/70 text-slate-500 dark:text-slate-400 uppercase text-[10px] border-b border-slate-200 dark:border-slate-800">
            <tr>
              <th className="py-2.5 px-4 text-left">Item / Service Name</th>
              <th className="py-2.5 px-3 text-left">Type</th>
              <th className="py-2.5 px-3 text-left">Description</th>
              <th className="py-2.5 px-3 text-left">Income Account</th>
              <th className="py-2.5 px-3 text-left">COGS / Expense Account</th>
              <th className="py-2.5 px-3 text-center">Tax</th>
              <th className="py-2.5 px-3 text-right">Purchase Cost</th>
              <th className="py-2.5 px-4 text-right">Sales Price / Rate</th>
              <th className="py-2.5 px-4 text-right">Action</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-200/70 dark:divide-slate-800">
            {filteredItems.length === 0 ? (
              <tr>
                <td
                  colSpan={9}
                  className="py-10 text-center text-slate-500 text-xs"
                >
                  No matching items or services found.
                </td>
              </tr>
            ) : (
              filteredItems.map((item) => (
                <tr
                  key={item.id}
                  onDoubleClick={() => handleEditItem(item)}
                  className="hover:bg-indigo-50/40 dark:hover:bg-indigo-950/20 transition-colors cursor-pointer"
                >
                  <td className="py-2.5 px-4 font-semibold text-slate-900 dark:text-slate-100">
                    <div className="flex items-center gap-2">
                      <Tag className="w-3.5 h-3.5 text-indigo-500 shrink-0" />
                      {item.name}
                    </div>
                  </td>
                  <td className="py-2.5 px-3">
                    <span className="inline-block px-2 py-0.5 rounded-xs bg-slate-100 dark:bg-slate-800 font-semibold text-[10px]">
                      {item.item_type}
                    </span>
                  </td>
                  <td className="py-2.5 px-3 text-slate-600 dark:text-slate-300 max-w-[260px] truncate">
                    {item.description || "—"}
                  </td>
                  <td className="py-2.5 px-3 font-mono text-[11px] text-slate-600 dark:text-slate-400">
                    {accountLabel(item.income_account_id)}
                  </td>
                  <td className="py-2.5 px-3 font-mono text-[11px] text-slate-600 dark:text-slate-400">
                    {accountLabel(item.expense_account_id)}
                  </td>
                  <td className="py-2.5 px-3 text-center">
                    <span
                      className={`inline-block px-1.5 py-0.5 rounded-xs text-[10px] font-bold ${
                        item.is_taxable
                          ? "bg-amber-100 dark:bg-amber-950/50 text-amber-800 dark:text-amber-300"
                          : "bg-slate-100 dark:bg-slate-800 text-slate-500"
                      }`}
                    >
                      {item.is_taxable ? "Tax" : "Non"}
                    </span>
                  </td>
                  <td className="py-2.5 px-3 text-right font-mono text-slate-600 dark:text-slate-400">
                    {formatCents(item.purchase_cost_cents)}
                  </td>
                  <td className="py-2.5 px-4 text-right font-mono font-bold text-slate-900 dark:text-slate-100">
                    {formatCents(item.sales_price_cents)}
                  </td>
                  <td className="py-2.5 px-4 text-right">
                    <button
                      type="button"
                      onClick={() => handleEditItem(item)}
                      className="px-2.5 py-1 rounded-md border border-slate-300 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800 text-[11px] font-medium cursor-pointer"
                    >
                      Edit
                    </button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>

      {/* New / Edit Item Modal */}
      {showModal && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 backdrop-blur-xs p-4"
          onClick={() => setShowModal(false)}
        >
          <div
            className="w-full max-w-lg rounded-xl border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 shadow-2xl overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between px-5 py-3 bg-[#1e3a5f] text-white">
              <span className="text-xs font-bold uppercase tracking-wider">
                New / Edit Item or Service
              </span>
              <button
                type="button"
                onClick={() => setShowModal(false)}
                className="text-white/80 hover:text-white cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <form onSubmit={handleSaveItem} className="p-5 space-y-3.5 text-xs">
              <div>
                <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                  Item Type
                </label>
                <ThemedSelect
                  value={itemType}
                  onChange={setItemType}
                  options={ITEM_TYPE_OPTIONS}
                />
              </div>

              <div>
                <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                  Item Name / Code
                </label>
                <input
                  type="text"
                  required
                  value={itemName}
                  onChange={(e) => setItemName(e.target.value)}
                  placeholder="e.g. Senior Rust Engineering (Hourly)"
                  className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-950"
                />
              </div>

              <div>
                <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                  Description on Sales &amp; Purchase Forms
                </label>
                <input
                  type="text"
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Default line item description..."
                  className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-950"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Sales Price / Rate ($)
                  </label>
                  <input
                    type="text"
                    value={salesPriceDollars}
                    onChange={(e) => setSalesPriceDollars(e.target.value)}
                    className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-950 font-mono"
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Purchase Cost ($)
                  </label>
                  <input
                    type="text"
                    value={purchaseCostDollars}
                    onChange={(e) => setPurchaseCostDollars(e.target.value)}
                    className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-950 font-mono"
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Income Account
                  </label>
                  <AccountSelect
                    accounts={accounts.filter(
                      (a) => a.account.account_type === "Revenue"
                    )}
                    value={incomeAccountId}
                    onChange={setIncomeAccountId}
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Expense / COGS Account
                  </label>
                  <AccountSelect
                    accounts={accounts.filter(
                      (a) => a.account.account_type === "Expense"
                    )}
                    value={expenseAccountId}
                    onChange={setExpenseAccountId}
                  />
                </div>
              </div>

              <label className="flex items-center gap-2 pt-1 cursor-pointer">
                <input
                  type="checkbox"
                  checked={isTaxable}
                  onChange={(e) => setIsTaxable(e.target.checked)}
                  className="rounded border-slate-300"
                />
                <span className="font-medium text-slate-700 dark:text-slate-300">
                  Subject to Sales Tax by default
                </span>
              </label>

              <div className="flex items-center justify-end gap-2 pt-3 border-t border-slate-200 dark:border-slate-800">
                <button
                  type="button"
                  onClick={() => setShowModal(false)}
                  className="px-3.5 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 text-xs font-medium cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={saving}
                  className="px-4 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold shadow-xs cursor-pointer"
                >
                  {saving ? "Saving..." : "Save Item"}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
