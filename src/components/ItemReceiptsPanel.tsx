import React, { useEffect, useState } from "react";
import { ArrowRight, PackageCheck, Plus } from "lucide-react";
import {
  AccountWithBalance,
  CatalogItem,
  ItemReceipt,
  PurchaseOrder,
  Vendor,
  formatCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

interface Props {
  vendors: Vendor[];
  items: CatalogItem[];
  accounts: AccountWithBalance[];
  purchaseOrders: PurchaseOrder[];
  onRefreshLedger: () => Promise<void>;
  onInspectJournalEntry: (entryId: string) => void;
}

export const ItemReceiptsPanel: React.FC<Props> = ({
  vendors,
  items,
  accounts,
  purchaseOrders,
  onRefreshLedger,
  onInspectJournalEntry,
}) => {
  const [receipts, setReceipts] = useState<ItemReceipt[]>([]);
  const [vendorId, setVendorId] = useState(vendors[0]?.id ?? "");
  const [poId, setPoId] = useState("");
  const [receiptDate, setReceiptDate] = useState(todayIsoDate());
  const [refNo, setRefNo] = useState("");
  const [memo, setMemo] = useState("");
  const [itemId, setItemId] = useState("");
  const [expenseAccountId, setExpenseAccountId] = useState(
    accounts.find((a) => a.account.account_subtype === "CostOfGoodsSold")
      ?.account.id ??
      accounts[0]?.account.id ??
      ""
  );
  const [description, setDescription] = useState("");
  const [qty, setQty] = useState("1");
  const [unitCostDollars, setUnitCostDollars] = useState("0.00");
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const load = async () => {
    setReceipts(await ledgerApi.listItemReceipts());
  };

  useEffect(() => {
    load();
  }, []);

  useEffect(() => {
    if (!vendorId && vendors.length > 0) setVendorId(vendors[0].id);
  }, [vendors]);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!vendorId || !expenseAccountId) return;
    const quantity = Math.max(1, parseInt(qty, 10) || 1);
    const unitCostCents = Math.round((parseFloat(unitCostDollars) || 0) * 100);
    if (unitCostCents <= 0) {
      setStatusMsg("Enter a positive unit cost.");
      return;
    }
    try {
      await ledgerApi.createItemReceipt({
        receipt_number: null,
        vendor_id: vendorId,
        po_id: poId || null,
        receipt_date: receiptDate,
        ref_no: refNo,
        memo,
        lines: [
          {
            po_line_id: null,
            item_id: itemId || null,
            expense_account_id: expenseAccountId,
            description:
              description.trim() ||
              items.find((i) => i.id === itemId)?.name ||
              "Received inventory",
            quantity,
            unit_cost_cents: unitCostCents,
          },
        ],
      });
      setRefNo("");
      setMemo("");
      setDescription("");
      setStatusMsg("Item Receipt posted to Inventory & Accrued A/P (2150).");
      await load();
      await onRefreshLedger();
    } catch (err) {
      setStatusMsg(String(err));
    }
  };

  const handleConvertToBill = async (receiptId: string) => {
    try {
      const today = todayIsoDate();
      const bill = await ledgerApi.convertItemReceiptToBill(
        receiptId,
        today,
        today
      );
      setStatusMsg(`Converted to Vendor Bill ${bill.bill_number}.`);
      await load();
      await onRefreshLedger();
    } catch (err) {
      setStatusMsg(String(err));
    }
  };

  return (
    <div className="space-y-4">
      {statusMsg && (
        <div className="px-4 py-2 rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-xs text-emerald-300 flex justify-between">
          <span>{statusMsg}</span>
          <button
            type="button"
            onClick={() => setStatusMsg(null)}
            className="underline cursor-pointer"
          >
            Dismiss
          </button>
        </div>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <form
          onSubmit={handleCreate}
          className="rounded-xl bg-slate-900 border border-slate-800 p-4 space-y-3"
        >
          <div className="flex items-center gap-2 text-sm font-bold text-slate-100">
            <PackageCheck className="w-4 h-4 text-emerald-400" />
            Receive Inventory (Without Bill)
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Vendor
            </label>
            <select
              value={vendorId}
              onChange={(e) => setVendorId(e.target.value)}
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
            >
              {vendors.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.name}
                </option>
              ))}
            </select>
          </div>
          <div className="grid grid-cols-2 gap-2">
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Receipt Date
              </label>
              <input
                type="date"
                value={receiptDate}
                onChange={(e) => setReceiptDate(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
            </div>
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Link PO (Optional)
              </label>
              <select
                value={poId}
                onChange={(e) => setPoId(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              >
                <option value="">None</option>
                {purchaseOrders
                  .filter((p) => p.status !== "RECEIVED")
                  .map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.po_number} ({p.vendor_name})
                    </option>
                  ))}
              </select>
            </div>
          </div>
          <div className="grid grid-cols-2 gap-2">
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Item (Optional)
              </label>
              <select
                value={itemId}
                onChange={(e) => setItemId(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              >
                <option value="">Expense / Direct</option>
                {items.map((it) => (
                  <option key={it.id} value={it.id}>
                    {it.name}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Expense / COGS Account
              </label>
              <select
                value={expenseAccountId}
                onChange={(e) => setExpenseAccountId(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              >
                {accounts.map((a) => (
                  <option key={a.account.id} value={a.account.id}>
                    {a.account.code} · {a.account.name}
                  </option>
                ))}
              </select>
            </div>
          </div>
          <div className="grid grid-cols-2 gap-2">
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Quantity
              </label>
              <input
                type="number"
                min="1"
                value={qty}
                onChange={(e) => setQty(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
            </div>
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Unit Cost ($)
              </label>
              <input
                type="number"
                step="0.01"
                min="0"
                value={unitCostDollars}
                onChange={(e) => setUnitCostDollars(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
            </div>
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Packing Slip / Ref #
            </label>
            <input
              type="text"
              value={refNo}
              onChange={(e) => setRefNo(e.target.value)}
              placeholder="e.g., PACK-1042"
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
            />
          </div>
          <button
            type="submit"
            className="w-full inline-flex items-center justify-center gap-1.5 py-2 rounded-lg bg-emerald-500 text-slate-950 text-xs font-bold hover:bg-emerald-400 cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" /> Save Item Receipt
          </button>
        </form>

        <div className="lg:col-span-2 rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
          <div className="px-5 py-3.5 border-b border-slate-800">
            <h3 className="text-sm font-bold text-slate-100">
              Item Receipts ({receipts.length})
            </h3>
            <p className="text-xs text-slate-400">
              Inventory received prior to vendor billing; convert to a Bill when
              the invoice arrives.
            </p>
          </div>
          <table className="w-full text-xs">
            <thead className="bg-slate-950 text-slate-400">
              <tr>
                <th className="text-left px-4 py-2.5">Receipt #</th>
                <th className="text-left px-4 py-2.5">Date</th>
                <th className="text-left px-4 py-2.5">Vendor</th>
                <th className="text-left px-4 py-2.5">Status</th>
                <th className="text-right px-4 py-2.5">Total</th>
                <th className="text-right px-4 py-2.5">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {receipts.map((r) => (
                <tr key={r.id} className="hover:bg-slate-800/40">
                  <td
                    onClick={() => onInspectJournalEntry(r.journal_entry_id)}
                    className="px-4 py-2.5 font-mono text-emerald-300 cursor-pointer hover:underline"
                  >
                    {r.receipt_number}
                  </td>
                  <td className="px-4 py-2.5 font-mono text-slate-400">
                    {r.receipt_date}
                  </td>
                  <td className="px-4 py-2.5 text-slate-100">
                    {r.vendor_name}
                  </td>
                  <td className="px-4 py-2.5">
                    <span
                      className={`px-2 py-0.5 rounded text-[10px] font-semibold ${
                        r.status === "BILLED"
                          ? "bg-emerald-500/15 text-emerald-300"
                          : "bg-amber-500/20 text-amber-300"
                      }`}
                    >
                      {r.status}
                    </span>
                  </td>
                  <td className="px-4 py-2.5 text-right font-mono font-semibold text-slate-100">
                    {formatCents(r.total_cents)}
                  </td>
                  <td className="px-4 py-2.5 text-right">
                    {r.status === "OPEN" ? (
                      <button
                        type="button"
                        onClick={() => handleConvertToBill(r.id)}
                        className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30 font-semibold cursor-pointer"
                      >
                        Convert to Bill <ArrowRight className="w-3 h-3" />
                      </button>
                    ) : (
                      <span className="text-slate-500">Billed</span>
                    )}
                  </td>
                </tr>
              ))}
              {receipts.length === 0 && (
                <tr>
                  <td
                    colSpan={6}
                    className="px-4 py-8 text-center text-slate-500"
                  >
                    No item receipts recorded yet.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};

