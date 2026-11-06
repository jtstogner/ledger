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
  AssemblyBuildRecord,
  BomComponent,
  CatalogItem,
  PriceLevel,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { AccountSelect, ThemedSelect } from "./ThemedSelect";

interface ItemsCenterViewProps {
  accounts: AccountWithBalance[];
  onDataChanged: () => void;
}

const ITEM_TYPE_OPTIONS = [
  { value: "INVENTORY", label: "Inventory Part (Tracked Stock & Avg Cost)" },
  { value: "Inventory Assembly", label: "Inventory Assembly (Bundled Kit / BOM)" },
  { value: "NON_INVENTORY", label: "Non-Inventory Part (Materials / Supplies)" },
  { value: "SERVICE", label: "Service (Hourly / Retainer / Consulting)" },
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

  // New / Edit Product form state
  const [editingItemId, setEditingItemId] = useState<string | null>(null);
  const [itemName, setItemName] = useState("");
  const [itemType, setItemType] = useState("INVENTORY");
  const [description, setDescription] = useState("");
  const [salesPriceDollars, setSalesPriceDollars] = useState("150.00");
  const [purchaseCostDollars, setPurchaseCostDollars] = useState("95.00");
  const [incomeAccountId, setIncomeAccountId] = useState("");
  const [expenseAccountId, setExpenseAccountId] = useState("");
  const [assetAccountId, setAssetAccountId] = useState("");
  const [quantityOnHand, setQuantityOnHand] = useState("10");
  const [reorderPoint, setReorderPoint] = useState("5");
  const [isTaxable, setIsTaxable] = useState(true);
  const [saving, setSaving] = useState(false);

  // Price Levels Modal state
  const [showPriceLevelsModal, setShowPriceLevelsModal] = useState(false);
  const [priceLevels, setPriceLevels] = useState<PriceLevel[]>([]);
  const [newPlName, setNewPlName] = useState("");
  const [newPlPctStr, setNewPlPctStr] = useState("-10.0");

  // Bill of Materials (BOM) & Build Assemblies Modal state
  const [showBomModal, setShowBomModal] = useState(false);
  const [bomAssemblyId, setBomAssemblyId] = useState("");
  const [bomComponents, setBomComponents] = useState<BomComponent[]>([]);
  const [newBomCompId, setNewBomCompId] = useState("");
  const [newBomCompQty, setNewBomCompQty] = useState("1");
  const [buildQty, setBuildQty] = useState("2");
  const [buildDate, setBuildDate] = useState(todayIsoDate);
  const [buildMemo, setBuildMemo] = useState("Scheduled warehouse assembly build");
  const [assemblyBuilds, setAssemblyBuilds] = useState<AssemblyBuildRecord[]>([]);

  const loadPriceLevels = async () => {
    try {
      const list = await ledgerApi.listPriceLevels();
      setPriceLevels(list);
    } catch (err) {
      setError(String(err));
    }
  };

  const loadBomForAssembly = async (asmId: string) => {
    if (!asmId) return;
    try {
      const [comps, builds] = await Promise.all([
        ledgerApi.getItemBom(asmId),
        ledgerApi.listAssemblyBuilds(),
      ]);
      setBomComponents(comps);
      setAssemblyBuilds(builds);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleOpenPriceLevels = async () => {
    await loadPriceLevels();
    setShowPriceLevelsModal(true);
  };

  const handleCreatePriceLevel = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newPlName.trim()) return;
    try {
      const pct = parseFloat(newPlPctStr) || 0;
      await ledgerApi.upsertPriceLevel({
        id: null,
        name: newPlName.trim(),
        adjustment_bps: Math.round(pct * 100),
      });
      setNewPlName("");
      await loadPriceLevels();
      setBanner(`Saved Price Level "${newPlName.trim()}" (${pct.toFixed(1)}%).`);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleOpenBomModal = async () => {
    const firstAsm =
      items.find((i) => i.item_type.toUpperCase().includes("ASSEMBLY")) ??
      items[0];
    const targetId = bomAssemblyId || firstAsm?.id || "";
    setBomAssemblyId(targetId);
    const secondItem = items.find((i) => i.id !== targetId) ?? items[0];
    if (!newBomCompId && secondItem) {
      setNewBomCompId(secondItem.id);
    }
    if (targetId) {
      await loadBomForAssembly(targetId);
    }
    setShowBomModal(true);
  };

  const handleAddBomComponent = async () => {
    if (!bomAssemblyId || !newBomCompId) return;
    const qty = Math.max(1, parseInt(newBomCompQty, 10) || 1);
    const existing = bomComponents
      .filter((c) => c.component_item_id !== newBomCompId)
      .map((c) => ({
        component_item_id: c.component_item_id,
        quantity_per_assembly: c.quantity_per_assembly,
      }));
    existing.push({
      component_item_id: newBomCompId,
      quantity_per_assembly: qty,
    });
    try {
      const updated = await ledgerApi.saveItemBom({
        assembly_item_id: bomAssemblyId,
        components: existing,
      });
      setBomComponents(updated);
      await loadItems();
    } catch (err) {
      setError(String(err));
    }
  };

  const handleRemoveBomComponent = async (compItemId: string) => {
    if (!bomAssemblyId) return;
    const remaining = bomComponents
      .filter((c) => c.component_item_id !== compItemId)
      .map((c) => ({
        component_item_id: c.component_item_id,
        quantity_per_assembly: c.quantity_per_assembly,
      }));
    try {
      const updated = await ledgerApi.saveItemBom({
        assembly_item_id: bomAssemblyId,
        components: remaining,
      });
      setBomComponents(updated);
      await loadItems();
    } catch (err) {
      setError(String(err));
    }
  };

  const handleExecuteBuildAssembly = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!bomAssemblyId) return;
    try {
      const rec = await ledgerApi.buildInventoryAssembly({
        assembly_item_id: bomAssemblyId,
        quantity_to_build: Math.max(1, parseInt(buildQty, 10) || 1),
        build_date: buildDate,
        memo: buildMemo,
      });
      await loadBomForAssembly(bomAssemblyId);
      await loadItems();
      onDataChanged();
      setBanner(
        `Built ${rec.quantity_built} unit(s) of "${rec.assembly_item_name}" (${rec.build_number}, Total Cost ${formatCents(
          rec.total_build_cost_cents
        )}).`
      );
    } catch (err) {
      setError(String(err));
    }
  };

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

  const defaultIncAccount =
    accounts.find(
      (a) =>
        a.account.name.toLowerCase().includes("sales income") ||
        a.account.code === "4000"
    ) ?? accounts.find((a) => a.account.account_type === "Revenue");

  const defaultExpAccount =
    accounts.find(
      (a) =>
        a.account.name.toLowerCase().includes("cost of goods sold") ||
        a.account.account_subtype === "CostOfGoodsSold" ||
        a.account.code === "5000"
    ) ?? accounts.find((a) => a.account.account_type === "Expense");

  const defaultAssetAccount =
    accounts.find(
      (a) =>
        a.account.name.toLowerCase().includes("inventory asset") ||
        a.account.account_subtype === "Inventory" ||
        a.account.code === "1300" ||
        a.account.code === "1400"
    ) ?? accounts.find((a) => a.account.account_type === "Asset");

  useEffect(() => {
    if (!incomeAccountId && defaultIncAccount) {
      setIncomeAccountId(defaultIncAccount.account.id);
    }
    if (!expenseAccountId && defaultExpAccount) {
      setExpenseAccountId(defaultExpAccount.account.id);
    }
    if (!assetAccountId && defaultAssetAccount) {
      setAssetAccountId(defaultAssetAccount.account.id);
    }
  }, [accounts, defaultIncAccount, defaultExpAccount, defaultAssetAccount]);

  const isInventoryType = (t: string) =>
    t.toUpperCase().includes("INVENTORY") || t.toUpperCase().includes("PART");

  const handleOpenNew = () => {
    setEditingItemId(null);
    setItemName("");
    setItemType("INVENTORY");
    setDescription("");
    setSalesPriceDollars("150.00");
    setPurchaseCostDollars("95.00");
    if (defaultIncAccount) setIncomeAccountId(defaultIncAccount.account.id);
    if (defaultExpAccount) setExpenseAccountId(defaultExpAccount.account.id);
    if (defaultAssetAccount) setAssetAccountId(defaultAssetAccount.account.id);
    setQuantityOnHand("10");
    setReorderPoint("5");
    setIsTaxable(true);
    setShowModal(true);
  };

  const handleEditItem = (item: CatalogItem) => {
    setEditingItemId(item.id);
    setItemName(item.name);
    setItemType(item.item_type || "INVENTORY");
    setDescription(item.description || "");
    setSalesPriceDollars((item.sales_price_cents / 100).toFixed(2));
    setPurchaseCostDollars((item.purchase_cost_cents / 100).toFixed(2));
    setIncomeAccountId(
      item.income_account_id || defaultIncAccount?.account.id || ""
    );
    setExpenseAccountId(
      item.expense_account_id || defaultExpAccount?.account.id || ""
    );
    setAssetAccountId(
      item.asset_account_id || defaultAssetAccount?.account.id || ""
    );
    setQuantityOnHand(String(item.quantity_on_hand ?? 0));
    setReorderPoint(String(item.reorder_point ?? 5));
    setIsTaxable(item.is_taxable);
    setShowModal(true);
  };

  const handleSaveItem = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      const isInv = isInventoryType(itemType);
      const parsedQty = parseInt(quantityOnHand, 10);
      const parsedReorder = parseInt(reorderPoint, 10);
      const created = await ledgerApi.createCatalogItem({
        id: editingItemId,
        name: itemName.trim(),
        item_type: itemType,
        description: description.trim(),
        sales_price_cents: parseDollarsToCents(salesPriceDollars),
        purchase_cost_cents: parseDollarsToCents(purchaseCostDollars),
        income_account_id: incomeAccountId || null,
        expense_account_id: expenseAccountId || null,
        asset_account_id: isInv ? assetAccountId || null : null,
        quantity_on_hand: isInv
          ? Number.isNaN(parsedQty)
            ? 0
            : parsedQty
          : null,
        reorder_point: isInv
          ? Number.isNaN(parsedReorder)
            ? 5
            : parsedReorder
          : null,
        is_taxable: isTaxable,
      });
      setBanner(
        `${editingItemId ? "Updated" : "Created"} product "${created.name}" (${created.item_type}).`
      );
      setShowModal(false);
      await loadItems();
      onDataChanged();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  const accountLabel = (id: string | null, fallbackKind?: "INC" | "EXP" | "AST") => {
    if (id) {
      const found = accounts.find((a) => a.account.id === id);
      if (found) return `${found.account.code} · ${found.account.name}`;
    }
    if (fallbackKind === "INC" && defaultIncAccount) {
      return `${defaultIncAccount.account.code} · ${defaultIncAccount.account.name}`;
    }
    if (fallbackKind === "EXP" && defaultExpAccount) {
      return `${defaultExpAccount.account.code} · ${defaultExpAccount.account.name}`;
    }
    if (fallbackKind === "AST" && defaultAssetAccount) {
      return `${defaultAssetAccount.account.code} · ${defaultAssetAccount.account.name}`;
    }
    return "Default";
  };

  const filteredItems = items.filter((i) => {
    if (
      typeFilter !== "ALL" &&
      i.item_type.toUpperCase() !== typeFilter.toUpperCase()
    )
      return false;
    if (!searchQuery.trim()) return true;
    const q = searchQuery.toLowerCase();
    const hay = `${i.name} ${i.item_type} ${i.description} ${(
      i.sales_price_cents / 100
    ).toFixed(2)} ${(i.purchase_cost_cents / 100).toFixed(2)} ${accountLabel(
      i.income_account_id,
      "INC"
    )} ${accountLabel(i.expense_account_id, "EXP")} ${accountLabel(
      i.asset_account_id,
      "AST"
    )}`.toLowerCase();
    return hay.includes(q);
  });

  const currentEditIdx = editingItemId
    ? filteredItems.findIndex((i) => i.id === editingItemId)
    : -1;
  const previewSalesCents = parseDollarsToCents(salesPriceDollars || "0");
  const previewCostCents = parseDollarsToCents(purchaseCostDollars || "0");
  const previewMarginCents = previewSalesCents - previewCostCents;
  const previewMarginPct =
    previewSalesCents > 0
      ? ((previewMarginCents / previewSalesCents) * 100).toFixed(1)
      : "0.0";
  const previewQty = Math.max(0, parseInt(quantityOnHand || "0", 10) || 0);
  const previewAssetValCents = previewQty * previewCostCents;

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
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={handleOpenPriceLevels}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-amber-500/40 bg-amber-500/10 hover:bg-amber-500/20 text-amber-700 dark:text-amber-300 text-xs font-semibold cursor-pointer"
          >
            <Tag className="w-3.5 h-3.5" />
            Price Levels
          </button>
          <button
            type="button"
            onClick={handleOpenBomModal}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/10 hover:bg-emerald-500/20 text-emerald-700 dark:text-emerald-300 text-xs font-semibold cursor-pointer"
          >
            <Package className="w-3.5 h-3.5" />
            Build Assemblies (BOM)
          </button>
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
              <th className="py-2.5 px-4 text-left">Item / SKU</th>
              <th className="py-2.5 px-3 text-left">Type</th>
              <th className="py-2.5 px-3 text-left">Description</th>
              <th className="py-2.5 px-3 text-right">Qty on Hand</th>
              <th className="py-2.5 px-3 text-left">Asset / Income / COGS Accounts</th>
              <th className="py-2.5 px-3 text-center">Tax</th>
              <th className="py-2.5 px-3 text-right">Purchase Cost</th>
              <th className="py-2.5 px-3 text-right">Sales Price</th>
              <th className="py-2.5 px-3 text-right">Margin</th>
              <th className="py-2.5 px-4 text-right">Action</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-200/70 dark:divide-slate-800">
            {filteredItems.length === 0 ? (
              <tr>
                <td
                  colSpan={10}
                  className="py-10 text-center text-slate-500 text-xs"
                >
                  No matching items or services found.
                </td>
              </tr>
            ) : (
              filteredItems.map((item) => {
                const isInv = isInventoryType(item.item_type);
                const marginCents =
                  item.sales_price_cents - item.purchase_cost_cents;
                const marginPct =
                  item.sales_price_cents > 0
                    ? ((marginCents / item.sales_price_cents) * 100).toFixed(0)
                    : "0";
                return (
                  <tr
                    key={item.id}
                    onClick={() => handleEditItem(item)}
                    className="hover:bg-indigo-50/40 dark:hover:bg-indigo-950/20 transition-colors cursor-pointer"
                  >
                    <td className="py-2.5 px-4 font-semibold text-slate-900 dark:text-slate-100">
                      {item.name.includes(" — ") ? (
                        <div className="flex flex-col gap-0.5">
                          <div className="flex items-center gap-1.5">
                            <Tag className="w-3.5 h-3.5 text-indigo-500 shrink-0" />
                            <span>{item.name.split(" — ").slice(1).join(" — ")}</span>
                          </div>
                          <span className="ml-5 inline-flex items-center w-fit px-1.5 py-0.2 rounded bg-indigo-500/10 text-indigo-600 dark:text-indigo-300 font-mono text-[10px]">
                            SKU: {item.name.split(" — ")[0]}
                          </span>
                        </div>
                      ) : (
                        <div className="flex items-center gap-2">
                          <Tag className="w-3.5 h-3.5 text-indigo-500 shrink-0" />
                          {item.name}
                        </div>
                      )}
                    </td>
                    <td className="py-2.5 px-3">
                      <span className="inline-block px-2 py-0.5 rounded-xs bg-slate-100 dark:bg-slate-800 font-semibold text-[10px]">
                        {item.item_type}
                      </span>
                    </td>
                    <td className="py-2.5 px-3 text-slate-600 dark:text-slate-300 max-w-[260px] truncate">
                      {item.description || "—"}
                    </td>
                    <td className="py-2.5 px-3 text-right font-mono">
                      {isInv ? (
                        <div className="inline-flex items-center gap-1.5">
                          <span className="font-bold text-slate-900 dark:text-slate-100">
                            {item.quantity_on_hand}
                          </span>
                          {item.quantity_on_hand <= item.reorder_point && (
                            <span className="px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-600 dark:text-amber-300 text-[9px] font-bold">
                              LOW
                            </span>
                          )}
                        </div>
                      ) : (
                        <span className="text-slate-400">—</span>
                      )}
                    </td>
                    <td className="py-2.5 px-3 font-mono text-[10px] text-slate-600 dark:text-slate-400 space-y-0.5">
                      {isInv && (
                        <div className="text-emerald-600 dark:text-emerald-400">
                          Asset: {accountLabel(item.asset_account_id, "AST")}
                        </div>
                      )}
                      <div>Inc: {accountLabel(item.income_account_id, "INC")}</div>
                      <div>COGS: {accountLabel(item.expense_account_id, "EXP")}</div>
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
                    <td className="py-2.5 px-3 text-right font-mono font-bold text-slate-900 dark:text-slate-100">
                      {formatCents(item.sales_price_cents)}
                    </td>
                    <td className="py-2.5 px-3 text-right font-mono text-[11px] text-emerald-600 dark:text-emerald-400">
                      {formatCents(marginCents)} ({marginPct}%)
                    </td>
                    <td
                      className="py-2.5 px-4 text-right"
                      onClick={(e) => e.stopPropagation()}
                    >
                      <button
                        type="button"
                        onClick={() => handleEditItem(item)}
                        className="px-2.5 py-1 rounded-md border border-indigo-500/40 bg-indigo-500/10 hover:bg-indigo-500/20 text-indigo-600 dark:text-indigo-300 text-[11px] font-semibold cursor-pointer"
                      >
                        Edit Product
                      </button>
                    </td>
                  </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>

      {/* Comprehensive Product / Inventory Asset Edit Modal */}
      {showModal && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4"
          onClick={() => setShowModal(false)}
        >
          <div
            className="w-full max-w-2xl rounded-xl border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 shadow-2xl overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between px-5 py-3 bg-[#1e3a5f] text-white">
              <div className="flex items-center gap-2.5">
                <Package className="w-4 h-4 text-sky-300" />
                <span className="text-xs font-bold uppercase tracking-wider">
                  {editingItemId
                    ? `Edit Product / Inventory Asset — ${itemName}`
                    : "New Product / Inventory Part / Service"}
                </span>
              </div>
              <div className="flex items-center gap-2">
                {editingItemId && filteredItems.length > 1 && (
                  <div className="flex items-center gap-1 mr-2">
                    <button
                      type="button"
                      disabled={currentEditIdx <= 0}
                      onClick={() => {
                        if (currentEditIdx > 0) {
                          handleEditItem(filteredItems[currentEditIdx - 1]);
                        }
                      }}
                      className="px-2 py-0.5 rounded bg-white/10 hover:bg-white/20 disabled:opacity-40 text-[10px] font-semibold cursor-pointer"
                    >
                      ← Prev
                    </button>
                    <span className="text-[10px] text-white/75 font-mono px-1">
                      {currentEditIdx + 1}/{filteredItems.length}
                    </span>
                    <button
                      type="button"
                      disabled={
                        currentEditIdx < 0 ||
                        currentEditIdx >= filteredItems.length - 1
                      }
                      onClick={() => {
                        if (
                          currentEditIdx >= 0 &&
                          currentEditIdx < filteredItems.length - 1
                        ) {
                          handleEditItem(filteredItems[currentEditIdx + 1]);
                        }
                      }}
                      className="px-2 py-0.5 rounded bg-white/10 hover:bg-white/20 disabled:opacity-40 text-[10px] font-semibold cursor-pointer"
                    >
                      Next →
                    </button>
                  </div>
                )}
                <button
                  type="button"
                  onClick={() => setShowModal(false)}
                  className="text-white/80 hover:text-white cursor-pointer"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>
            <form onSubmit={handleSaveItem} className="p-5 space-y-4 text-xs">
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Item / Product Type
                  </label>
                  <ThemedSelect
                    value={itemType}
                    onChange={setItemType}
                    options={ITEM_TYPE_OPTIONS}
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Product Name / SKU Code
                  </label>
                  <input
                    type="text"
                    required
                    value={itemName}
                    onChange={(e) => setItemName(e.target.value)}
                    placeholder="e.g. 02152 or Dental Handpiece Kit"
                    className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-950 font-semibold"
                  />
                </div>
              </div>

              <div>
                <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                  Description on Sales, Purchase Order &amp; Bill Forms
                </label>
                <input
                  type="text"
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Full product description, specifications, and preferred vendor..."
                  className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-950"
                />
              </div>

              {/* Pricing, Cost & Gross Margin */}
              <div className="p-3.5 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50/60 dark:bg-slate-950/50 space-y-3">
                <div className="flex items-center justify-between">
                  <span className="text-[10px] font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                    Unit Cost, Sales Pricing &amp; Gross Margin
                  </span>
                  <span className="font-mono text-[11px] font-semibold text-emerald-600 dark:text-emerald-400">
                    Margin: {formatCents(previewMarginCents)} ({previewMarginPct}%)
                  </span>
                </div>
                <div className="grid grid-cols-2 gap-3">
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
                  <div>
                    <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                      Sales Price / Retail Rate ($)
                    </label>
                    <input
                      type="text"
                      value={salesPriceDollars}
                      onChange={(e) => setSalesPriceDollars(e.target.value)}
                      className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-950 font-mono"
                    />
                  </div>
                </div>
              </div>

              {/* Inventory Stock & Asset Account (shown for Inventory Parts / Assemblies) */}
              {isInventoryType(itemType) && (
                <div className="p-3.5 rounded-xl border border-emerald-500/30 bg-emerald-500/5 space-y-3">
                  <div className="flex items-center justify-between">
                    <span className="text-[10px] font-bold uppercase tracking-wider text-emerald-600 dark:text-emerald-400">
                      Perpetual Inventory Stock &amp; Valuation
                    </span>
                    <span className="font-mono text-[11px] font-bold text-emerald-600 dark:text-emerald-400">
                      Total Asset Value: {formatCents(previewAssetValCents)}
                    </span>
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                    <div>
                      <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                        Quantity on Hand
                      </label>
                      <input
                        type="number"
                        min={0}
                        value={quantityOnHand}
                        onChange={(e) => setQuantityOnHand(e.target.value)}
                        className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-950 font-mono font-bold"
                      />
                    </div>
                    <div>
                      <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                        Reorder Point (Min Qty)
                      </label>
                      <input
                        type="number"
                        min={0}
                        value={reorderPoint}
                        onChange={(e) => setReorderPoint(e.target.value)}
                        className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-950 font-mono"
                      />
                    </div>
                    <div>
                      <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                        Inventory Asset Account
                      </label>
                      <AccountSelect
                        accounts={accounts.filter(
                          (a) => a.account.account_type === "Asset"
                        )}
                        value={assetAccountId}
                        onChange={setAssetAccountId}
                      />
                    </div>
                  </div>
                </div>
              )}

              {/* GL Account Mappings */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Income Account (Sales / Revenue)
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
                    COGS / Expense Account (Purchases)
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
                  {saving
                    ? "Saving..."
                    : editingItemId
                      ? "Save Product Changes"
                      : "Create Product"}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Price Levels Modal */}
      {showPriceLevelsModal && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4"
          onClick={() => setShowPriceLevelsModal(false)}
        >
          <div
            className="w-full max-w-xl rounded-xl border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 shadow-2xl overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between px-5 py-3 bg-[#1e3a5f] text-white">
              <div className="flex items-center gap-2">
                <Tag className="w-4 h-4 text-amber-300" />
                <span className="text-xs font-bold uppercase tracking-wider">
                  QuickBooks Price Level List (Wholesale / VIP / Custom Tiers)
                </span>
              </div>
              <button
                type="button"
                onClick={() => setShowPriceLevelsModal(false)}
                className="text-slate-300 hover:text-white cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="p-5 space-y-4 text-xs">
              <form
                onSubmit={handleCreatePriceLevel}
                className="grid grid-cols-1 md:grid-cols-3 gap-2.5 items-end p-3 rounded-lg bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800"
              >
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Price Level Name
                  </label>
                  <input
                    type="text"
                    required
                    value={newPlName}
                    onChange={(e) => setNewPlName(e.target.value)}
                    placeholder="e.g., Dental Group -12%"
                    className="w-full px-2.5 py-1.5 rounded border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900"
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Price Adjustment (%)
                  </label>
                  <input
                    type="text"
                    value={newPlPctStr}
                    onChange={(e) => setNewPlPctStr(e.target.value)}
                    placeholder="-10.0"
                    className="w-full px-2.5 py-1.5 rounded border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 font-mono"
                  />
                </div>
                <button
                  type="submit"
                  className="px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white font-semibold cursor-pointer"
                >
                  Save Price Level
                </button>
              </form>

              <table className="w-full text-xs border-collapse">
                <thead className="bg-slate-100 dark:bg-slate-800 text-[10px] uppercase text-slate-500">
                  <tr>
                    <th className="py-2 px-3 text-left">Price Level Name</th>
                    <th className="py-2 px-3 text-left">Type</th>
                    <th className="py-2 px-3 text-right">Rate Adjustment</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                  {priceLevels.map((pl) => (
                    <tr key={pl.id}>
                      <td className="py-2 px-3 font-semibold text-slate-900 dark:text-slate-100">
                        {pl.name}
                      </td>
                      <td className="py-2 px-3 text-slate-500">{pl.level_type}</td>
                      <td className="py-2 px-3 text-right font-mono font-bold text-indigo-600 dark:text-indigo-400">
                        {pl.adjustment_bps >= 0 ? "+" : ""}
                        {(pl.adjustment_bps / 100).toFixed(2)}%
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}

      {/* Bill of Materials (BOM) & Build Assemblies Modal */}
      {showBomModal && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4"
          onClick={() => setShowBomModal(false)}
        >
          <div
            className="w-full max-w-3xl rounded-xl border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 shadow-2xl overflow-hidden max-h-[90vh] flex flex-col"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between px-5 py-3 bg-[#1e3a5f] text-white">
              <div className="flex items-center gap-2">
                <Package className="w-4 h-4 text-emerald-300" />
                <span className="text-xs font-bold uppercase tracking-wider">
                  Bill of Materials (BOM) &amp; Build Inventory Assemblies
                </span>
              </div>
              <button
                type="button"
                onClick={() => setShowBomModal(false)}
                className="text-slate-300 hover:text-white cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="p-5 space-y-4 text-xs overflow-y-auto">
              <div>
                <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                  Select Parent Assembly Product
                </label>
                <select
                  value={bomAssemblyId}
                  onChange={(e) => {
                    setBomAssemblyId(e.target.value);
                    void loadBomForAssembly(e.target.value);
                  }}
                  className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-950 font-semibold"
                >
                  {items.map((it) => (
                    <option key={it.id} value={it.id}>
                      {it.name} ({it.item_type} — On Hand: {it.quantity_on_hand})
                    </option>
                  ))}
                </select>
              </div>

              <div className="p-3.5 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-950 space-y-3">
                <div className="flex items-center justify-between">
                  <span className="font-bold uppercase text-[10px] tracking-wider text-slate-500">
                    Bill of Materials (Component Parts per 1 Assembly)
                  </span>
                  <span className="font-mono font-bold text-emerald-600 dark:text-emerald-400">
                    Rolled-Up BOM Unit Cost:{" "}
                    {formatCents(
                      bomComponents.reduce((s, c) => s + c.extended_cost_cents, 0)
                    )}
                  </span>
                </div>

                <div className="grid grid-cols-1 md:grid-cols-4 gap-2 items-end">
                  <div className="md:col-span-2">
                    <label className="block text-[11px] font-medium mb-1">
                      Component Item
                    </label>
                    <select
                      value={newBomCompId}
                      onChange={(e) => setNewBomCompId(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900"
                    >
                      {items
                        .filter((i) => i.id !== bomAssemblyId)
                        .map((i) => (
                          <option key={i.id} value={i.id}>
                            {i.name} (Cost: {formatCents(i.purchase_cost_cents)})
                          </option>
                        ))}
                    </select>
                  </div>
                  <div>
                    <label className="block text-[11px] font-medium mb-1">
                      Qty per Assembly
                    </label>
                    <input
                      type="number"
                      min={1}
                      value={newBomCompQty}
                      onChange={(e) => setNewBomCompQty(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 font-mono"
                    />
                  </div>
                  <button
                    type="button"
                    onClick={handleAddBomComponent}
                    className="px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white font-semibold cursor-pointer"
                  >
                    + Add to BOM
                  </button>
                </div>

                <table className="w-full text-xs border-collapse">
                  <thead className="bg-slate-100 dark:bg-slate-800 text-[10px] uppercase text-slate-500">
                    <tr>
                      <th className="py-1.5 px-2 text-left">Component Item</th>
                      <th className="py-1.5 px-2 text-right">Qty Needed</th>
                      <th className="py-1.5 px-2 text-right">Stock On Hand</th>
                      <th className="py-1.5 px-2 text-right">Unit Cost</th>
                      <th className="py-1.5 px-2 text-right">Extended Cost</th>
                      <th className="py-1.5 px-2 text-right">Action</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                    {bomComponents.length === 0 ? (
                      <tr>
                        <td colSpan={6} className="py-3 text-center text-slate-400">
                          No BOM components assigned yet. Add component parts above.
                        </td>
                      </tr>
                    ) : (
                      bomComponents.map((c) => (
                        <tr key={c.id}>
                          <td className="py-1.5 px-2 font-medium">
                            {c.component_item_name}
                          </td>
                          <td className="py-1.5 px-2 text-right font-mono font-bold">
                            {c.quantity_per_assembly}
                          </td>
                          <td className="py-1.5 px-2 text-right font-mono">
                            {c.available_on_hand}
                          </td>
                          <td className="py-1.5 px-2 text-right font-mono">
                            {formatCents(c.unit_cost_cents)}
                          </td>
                          <td className="py-1.5 px-2 text-right font-mono font-semibold">
                            {formatCents(c.extended_cost_cents)}
                          </td>
                          <td className="py-1.5 px-2 text-right">
                            <button
                              type="button"
                              onClick={() =>
                                handleRemoveBomComponent(c.component_item_id)
                              }
                              className="text-rose-500 hover:underline text-[11px] cursor-pointer"
                            >
                              Remove
                            </button>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>

              <form
                onSubmit={handleExecuteBuildAssembly}
                className="p-3.5 rounded-xl border border-emerald-500/30 bg-emerald-500/5 grid grid-cols-1 md:grid-cols-4 gap-3 items-end"
              >
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Quantity to Build
                  </label>
                  <input
                    type="number"
                    min={1}
                    value={buildQty}
                    onChange={(e) => setBuildQty(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 font-mono font-bold"
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Build Date
                  </label>
                  <input
                    type="date"
                    value={buildDate}
                    onChange={(e) => setBuildDate(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 font-mono"
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-300 mb-1">
                    Memo
                  </label>
                  <input
                    type="text"
                    value={buildMemo}
                    onChange={(e) => setBuildMemo(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900"
                  />
                </div>
                <button
                  type="submit"
                  className="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white font-bold cursor-pointer"
                >
                  Build Assemblies Now
                </button>
              </form>

              {assemblyBuilds.length > 0 && (
                <div>
                  <div className="text-[10px] font-bold uppercase tracking-wider text-slate-500 mb-1.5">
                    Recent Assembly Build Log
                  </div>
                  <div className="max-h-36 overflow-y-auto border border-slate-200 dark:border-slate-800 rounded-lg">
                    <table className="w-full text-xs">
                      <thead className="bg-slate-100 dark:bg-slate-800 text-[10px] uppercase text-slate-500">
                        <tr>
                          <th className="py-1.5 px-2 text-left">Build #</th>
                          <th className="py-1.5 px-2 text-left">Date</th>
                          <th className="py-1.5 px-2 text-left">Assembly</th>
                          <th className="py-1.5 px-2 text-right">Qty Built</th>
                          <th className="py-1.5 px-2 text-right">Total Cost</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                        {assemblyBuilds.map((b) => (
                          <tr key={b.id}>
                            <td className="py-1.5 px-2 font-mono font-semibold">
                              {b.build_number}
                            </td>
                            <td className="py-1.5 px-2 font-mono">{b.build_date}</td>
                            <td className="py-1.5 px-2">{b.assembly_item_name}</td>
                            <td className="py-1.5 px-2 text-right font-mono font-bold">
                              {b.quantity_built}
                            </td>
                            <td className="py-1.5 px-2 text-right font-mono">
                              {formatCents(b.total_build_cost_cents)}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
