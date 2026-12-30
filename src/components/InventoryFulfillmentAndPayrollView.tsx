import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Barcode,
  Boxes,
  CalendarClock,
  CheckCircle2,
  ClipboardCheck,
  DollarSign,
  Download,
  FileText,
  Layers,
  Plus,
  Printer,
  RefreshCw,
  ScanBarcode,
  Search,
  ShieldCheck,
  Trash2,
  Truck,
  Users,
} from "lucide-react";
import {
  AccountWithBalance,
  BackorderReport,
  BenefitsAndStateTaxResult,
  CatalogItem,
  Customer,
  DropShipOrderRecord,
  Employee,
  EmployeeBenefitDeduction,
  EmployeePayStub,
  InventoryCycleCountDetail,
  InventoryCycleCountSummary,
  InventorySerialRecord,
  Invoice,
  ItemBarcodeRecord,
  RecallTraceReport,
  SalesOrder,
  StatePayrollTaxRate,
  Vendor,
  WarehouseRecord,
  WeeklyTimesheetReport,
  WeeklyTimesheetRowInput,
  WorkersCompClass,
  WorkersCompReport,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { generateCode128DataUrl, generateCode128Svg } from "../lib/barcodeSvg";
import {
  PrintableDocPayload,
  PrintableDocumentModal,
} from "./PrintableDocumentModal";

type TabId =
  | "cycle-counts"
  | "barcodes"
  | "dropship"
  | "serials"
  | "pay-stubs"
  | "timesheets"
  | "benefits"
  | "workers-comp";

interface Props {
  accounts: AccountWithBalance[];
  onDataChanged: () => Promise<void>;
}

const INPUT_CLS =
  "w-full rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1.5 text-xs text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none";
const SELECT_CLS =
  "w-full rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1.5 text-xs text-slate-100 focus:border-sky-500 focus:outline-none";
const BTN_PRIMARY =
  "inline-flex items-center gap-1.5 rounded-md bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 px-3 py-1.5 text-xs font-semibold text-white cursor-pointer";
const BTN_SKY =
  "inline-flex items-center gap-1.5 rounded-md bg-sky-600 hover:bg-sky-500 disabled:opacity-50 px-3 py-1.5 text-xs font-semibold text-white cursor-pointer";
const BTN_SECONDARY =
  "inline-flex items-center gap-1.5 rounded-md border border-slate-700 bg-slate-800 hover:bg-slate-700 disabled:opacity-50 px-3 py-1.5 text-xs font-medium text-slate-200 cursor-pointer";
const BTN_DANGER =
  "inline-flex items-center gap-1 rounded-md border border-rose-500/40 bg-rose-500/15 hover:bg-rose-500/25 px-2 py-1 text-[11px] font-medium text-rose-300 cursor-pointer";

function getMondayOfDate(isoDate: string): string {
  const parts = isoDate.split("-").map(Number);
  if (parts.length !== 3 || parts.some(isNaN)) return isoDate;
  const d = new Date(Date.UTC(parts[0], parts[1] - 1, parts[2]));
  const day = d.getUTCDay(); // 0=Sun..6=Sat
  const diff = day === 0 ? -6 : 1 - day;
  d.setUTCDate(d.getUTCDate() + diff);
  return d.toISOString().slice(0, 10);
}

function addDaysIso(isoDate: string, days: number): string {
  const parts = isoDate.split("-").map(Number);
  if (parts.length !== 3 || parts.some(isNaN)) return isoDate;
  const d = new Date(Date.UTC(parts[0], parts[1] - 1, parts[2]));
  d.setUTCDate(d.getUTCDate() + days);
  return d.toISOString().slice(0, 10);
}

function safeBarcodeDataUrl(
  value: string,
  options?: { heightPx?: number; moduleWidth?: number; showText?: boolean }
): { url: string | null; error: string | null } {
  try {
    return { url: generateCode128DataUrl(value, options), error: null };
  } catch (err) {
    return { url: null, error: String(err) };
  }
}

function statusBadgeClass(status: string): string {
  const s = status.toUpperCase();
  if (s === "POSTED" || s === "APPROVED" || s === "IN_STOCK" || s === "FULFILLED") {
    return "bg-emerald-500/15 text-emerald-300 border-emerald-500/30";
  }
  if (s === "COUNTED" || s === "OPEN" || s === "SOLD" || s === "RESERVED") {
    return "bg-sky-500/15 text-sky-300 border-sky-500/30";
  }
  if (s === "QUARANTINED" || s === "VOIDED") {
    return "bg-rose-500/15 text-rose-300 border-rose-500/30";
  }
  return "bg-amber-500/15 text-amber-300 border-amber-500/30";
}

function downloadTextFile(filename: string, content: string, mimeType: string) {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

const TABS: { id: TabId; label: string; group: "AREA3" | "AREA4"; icon: React.ReactNode }[] = [
  { id: "cycle-counts", label: "Cycle Counts", group: "AREA3", icon: <ClipboardCheck className="w-3.5 h-3.5" /> },
  { id: "barcodes", label: "Barcodes & Labels", group: "AREA3", icon: <ScanBarcode className="w-3.5 h-3.5" /> },
  { id: "dropship", label: "Drop-Ship & Backorders", group: "AREA3", icon: <Truck className="w-3.5 h-3.5" /> },
  { id: "serials", label: "Serials & Recall Trace", group: "AREA3", icon: <Layers className="w-3.5 h-3.5" /> },
  { id: "pay-stubs", label: "Pay Stubs", group: "AREA4", icon: <FileText className="w-3.5 h-3.5" /> },
  { id: "timesheets", label: "Weekly Timesheet", group: "AREA4", icon: <CalendarClock className="w-3.5 h-3.5" /> },
  { id: "benefits", label: "Benefits & State Tax", group: "AREA4", icon: <DollarSign className="w-3.5 h-3.5" /> },
  { id: "workers-comp", label: "Workers' Comp", group: "AREA4", icon: <ShieldCheck className="w-3.5 h-3.5" /> },
];

export const InventoryFulfillmentAndPayrollView: React.FC<Props> = ({
  accounts,
  onDataChanged,
}) => {
  const [activeTab, setActiveTab] = useState<TabId>("cycle-counts");
  const [notice, setNotice] = useState<{ kind: "ok" | "err"; text: string } | null>(null);
  const [printableDoc, setPrintableDoc] = useState<PrintableDocPayload | null>(null);

  // Shared master data
  const [items, setItems] = useState<CatalogItem[]>([]);
  const [warehouses, setWarehouses] = useState<WarehouseRecord[]>([]);
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [vendors, setVendors] = useState<Vendor[]>([]);
  const [salesOrders, setSalesOrders] = useState<SalesOrder[]>([]);
  const [invoices, setInvoices] = useState<Invoice[]>([]);
  const [employees, setEmployees] = useState<Employee[]>([]);

  const showOk = useCallback((text: string) => {
    setNotice({ kind: "ok", text });
  }, []);
  const showErr = useCallback((err: unknown) => {
    setNotice({ kind: "err", text: String(err) });
  }, []);

  const refreshShared = useCallback(async () => {
    try {
      const [its, whs, custs, vends, sos, invs, emps] = await Promise.all([
        ledgerApi.listItems().catch(() => [] as CatalogItem[]),
        ledgerApi.listWarehouses().catch(() => [] as WarehouseRecord[]),
        ledgerApi.listCustomers().catch(() => [] as Customer[]),
        ledgerApi.listVendors().catch(() => [] as Vendor[]),
        ledgerApi.listSalesOrders().catch(() => [] as SalesOrder[]),
        ledgerApi.listInvoices().catch(() => [] as Invoice[]),
        ledgerApi.listEmployees().catch(() => [] as Employee[]),
      ]);
      setItems(its);
      setWarehouses(whs);
      setCustomers(custs);
      setVendors(vends);
      setSalesOrders(sos);
      setInvoices(invs);
      setEmployees(emps);
    } catch (err) {
      showErr(err);
    }
  }, [showErr]);

  useEffect(() => {
    void refreshShared();
  }, [refreshShared]);

  return (
    <div className="space-y-4 text-slate-100">
      {/* Header */}
      <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 print:hidden">
        <div className="flex flex-wrap items-center justify-between gap-3 mb-3">
          <div className="flex items-center gap-2.5">
            <div className="rounded-lg bg-sky-500/15 border border-sky-500/30 p-2 text-sky-400">
              <Boxes className="w-5 h-5" />
            </div>
            <div>
              <h2 className="text-base font-bold text-slate-100">
                Inventory Fulfillment &amp; Payroll Suite
              </h2>
              <p className="text-xs text-slate-400">
                Cycle counts, Code 128B barcodes, drop-ship &amp; backorders, serial recall tracing, pay stubs, weekly timesheets, benefits, state tax &amp; workers&apos; comp.
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={() => void refreshShared()}
            className={BTN_SECONDARY}
          >
            <RefreshCw className="w-3.5 h-3.5" />
            Refresh Data
          </button>
        </div>

        {/* Grouped Tab Strip */}
        <div className="flex flex-wrap gap-1.5 border-t border-slate-800 pt-3">
          {TABS.map((t) => {
            const active = activeTab === t.id;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => {
                  setActiveTab(t.id);
                  setNotice(null);
                }}
                className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold border transition cursor-pointer ${
                  active
                    ? t.group === "AREA3"
                      ? "bg-sky-600/20 border-sky-500/60 text-sky-200"
                      : "bg-emerald-600/20 border-emerald-500/60 text-emerald-200"
                    : "bg-slate-950 border-slate-800 text-slate-400 hover:text-slate-200 hover:border-slate-700"
                }`}
              >
                {t.icon}
                <span>{t.label}</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Status Notice */}
      {notice && (
        <div
          className={`flex items-center justify-between gap-2 rounded-lg border px-3.5 py-2 text-xs print:hidden ${
            notice.kind === "ok"
              ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-200"
              : "border-rose-500/40 bg-rose-500/10 text-rose-200"
          }`}
        >
          <div className="flex items-center gap-2">
            {notice.kind === "ok" ? (
              <CheckCircle2 className="w-4 h-4 shrink-0" />
            ) : (
              <AlertTriangle className="w-4 h-4 shrink-0" />
            )}
            <span>{notice.text}</span>
          </div>
          <button
            type="button"
            onClick={() => setNotice(null)}
            className="text-slate-400 hover:text-white cursor-pointer"
          >
            Dismiss
          </button>
        </div>
      )}

      {/* Active Tab Content */}
      {activeTab === "cycle-counts" && (
        <CycleCountsTab
          warehouses={warehouses}
          accounts={accounts}
          onDataChanged={onDataChanged}
          onOk={showOk}
          onErr={showErr}
        />
      )}
      {activeTab === "barcodes" && (
        <BarcodesTab items={items} onOk={showOk} onErr={showErr} />
      )}
      {activeTab === "dropship" && (
        <DropShipTab
          salesOrders={salesOrders}
          customers={customers}
          vendors={vendors}
          onDataChanged={onDataChanged}
          onOk={showOk}
          onErr={showErr}
        />
      )}
      {activeTab === "serials" && (
        <SerialsTab
          items={items}
          warehouses={warehouses}
          customers={customers}
          invoices={invoices}
          onOk={showOk}
          onErr={showErr}
        />
      )}
      {activeTab === "pay-stubs" && (
        <PayStubsTab
          employees={employees}
          onOpenPrint={(stub) => setPrintableDoc({ kind: "PAY_STUB", stub })}
          onOk={showOk}
          onErr={showErr}
        />
      )}
      {activeTab === "timesheets" && (
        <WeeklyTimesheetTab
          employees={employees}
          customers={customers}
          items={items}
          onDataChanged={onDataChanged}
          onOk={showOk}
          onErr={showErr}
        />
      )}
      {activeTab === "benefits" && (
        <BenefitsAndStateTaxTab
          employees={employees}
          onOk={showOk}
          onErr={showErr}
        />
      )}
      {activeTab === "workers-comp" && (
        <WorkersCompTab employees={employees} onOk={showOk} onErr={showErr} />
      )}

      <PrintableDocumentModal
        doc={printableDoc}
        onClose={() => setPrintableDoc(null)}
      />
    </div>
  );
};

// ═══════════════════════════════════════════════════════════════════════════
// Tab 1: Cycle Counts
// ═══════════════════════════════════════════════════════════════════════════

const CycleCountsTab: React.FC<{
  warehouses: WarehouseRecord[];
  accounts: AccountWithBalance[];
  onDataChanged: () => Promise<void>;
  onOk: (msg: string) => void;
  onErr: (err: unknown) => void;
}> = ({ warehouses, accounts, onDataChanged, onOk, onErr }) => {
  const [counts, setCounts] = useState<InventoryCycleCountSummary[]>([]);
  const [selectedId, setSelectedId] = useState<string>("");
  const [detail, setDetail] = useState<InventoryCycleCountDetail | null>(null);
  const [draftLines, setDraftLines] = useState<
    Record<string, { countedQty: string; notes: string }>
  >({});
  const [newWarehouseId, setNewWarehouseId] = useState<string>("");
  const [newCountDate, setNewCountDate] = useState<string>(todayIsoDate);
  const [newNotes, setNewNotes] = useState<string>("");
  const [shrinkageAccountId, setShrinkageAccountId] = useState<string>("");
  const [busy, setBusy] = useState(false);

  const sortedAccounts = useMemo(() => {
    const exp = accounts.filter((a) => a.account.account_type === "Expense");
    const other = accounts.filter((a) => a.account.account_type !== "Expense");
    return [...exp, ...other];
  }, [accounts]);

  useEffect(() => {
    if (!shrinkageAccountId && sortedAccounts.length > 0) {
      setShrinkageAccountId(sortedAccounts[0].account.id);
    }
  }, [sortedAccounts, shrinkageAccountId]);

  const loadList = useCallback(async () => {
    try {
      const list = await ledgerApi.listInventoryCycleCounts();
      setCounts(list);
      if (!selectedId && list.length > 0) {
        setSelectedId(list[0].id);
      }
    } catch (err) {
      onErr(err);
    }
  }, [onErr, selectedId]);

  const loadDetail = useCallback(
    async (countId: string) => {
      if (!countId) {
        setDetail(null);
        return;
      }
      try {
        const d = await ledgerApi.getInventoryCycleCount(countId);
        setDetail(d);
        const map: Record<string, { countedQty: string; notes: string }> = {};
        for (const ln of d.lines) {
          map[ln.id] = {
            countedQty: ln.counted_qty !== null ? String(ln.counted_qty) : "",
            notes: ln.notes ?? "",
          };
        }
        setDraftLines(map);
      } catch (err) {
        onErr(err);
      }
    },
    [onErr]
  );

  useEffect(() => {
    void loadList();
  }, [loadList]);

  useEffect(() => {
    if (selectedId) {
      void loadDetail(selectedId);
    }
  }, [selectedId, loadDetail]);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      const created = await ledgerApi.createInventoryCycleCount(
        newWarehouseId || null,
        newCountDate,
        newNotes
      );
      setNewNotes("");
      await loadList();
      setSelectedId(created.summary.id);
      setDetail(created);
      onOk(`Created cycle count worksheet ${created.summary.count_number}.`);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const handleSaveLines = async () => {
    if (!detail) return;
    setBusy(true);
    try {
      const updates = detail.lines
        .map((ln) => {
          const draft = draftLines[ln.id];
          if (!draft || draft.countedQty.trim() === "") return null;
          const qty = Number(draft.countedQty);
          if (!Number.isFinite(qty) || qty < 0) return null;
          return {
            line_id: ln.id,
            item_id: ln.item_id,
            warehouse_id: ln.warehouse_id,
            counted_qty: qty,
            notes: draft.notes,
          };
        })
        .filter((x): x is NonNullable<typeof x> => x !== null);
      if (updates.length === 0) {
        onErr("Enter at least one counted quantity before saving.");
        return;
      }
      const updated = await ledgerApi.updateCycleCountLines(
        detail.summary.id,
        updates
      );
      setDetail(updated);
      await loadList();
      onOk(`Saved ${updates.length} counted line(s).`);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const handlePost = async () => {
    if (!detail) return;
    if (!shrinkageAccountId) {
      onErr("Select a shrinkage / adjustment expense account.");
      return;
    }
    setBusy(true);
    try {
      const posted = await ledgerApi.postInventoryCycleCountAdjustment(
        detail.summary.id,
        shrinkageAccountId
      );
      setDetail(posted);
      await loadList();
      await onDataChanged();
      onOk(
        `Posted balanced adjustment JE for ${posted.summary.count_number} (${formatCents(
          posted.summary.total_variance_value_cents
        )}).`
      );
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const liveTotalVarianceCents = useMemo(() => {
    if (!detail) return 0;
    return detail.lines.reduce((acc, ln) => {
      const draft = draftLines[ln.id];
      const raw = draft?.countedQty.trim() ?? "";
      if (raw === "") return acc;
      const counted = Number(raw);
      if (!Number.isFinite(counted)) return acc;
      const diff = counted - ln.system_qty;
      return acc + Math.round(diff * ln.unit_cost_cents);
    }, 0);
  }, [detail, draftLines]);

  const isLocked =
    detail?.summary.status === "POSTED" || detail?.summary.status === "VOIDED";

  return (
    <div className="space-y-4">
      {/* Create Worksheet */}
      <form
        onSubmit={handleCreate}
        className="rounded-xl border border-slate-800 bg-slate-900 p-4 print:hidden"
      >
        <div className="text-xs font-bold uppercase tracking-wider text-sky-400 mb-3">
          Create Inventory Cycle Count Worksheet
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-4 gap-3 items-end">
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Warehouse Scope
            </label>
            <select
              value={newWarehouseId}
              onChange={(e) => setNewWarehouseId(e.target.value)}
              className={SELECT_CLS}
            >
              <option value="">All Warehouses / Global</option>
              {warehouses.map((w) => (
                <option key={w.id} value={w.id}>
                  {w.code} — {w.name}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Count Date
            </label>
            <input
              type="date"
              value={newCountDate}
              onChange={(e) => setNewCountDate(e.target.value)}
              className={INPUT_CLS}
              required
            />
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Worksheet Notes
            </label>
            <input
              type="text"
              value={newNotes}
              onChange={(e) => setNewNotes(e.target.value)}
              placeholder="Q4 physical count..."
              className={INPUT_CLS}
            />
          </div>
          <button type="submit" disabled={busy} className={BTN_PRIMARY}>
            <Plus className="w-3.5 h-3.5" />
            New Worksheet
          </button>
        </div>
      </form>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        {/* Worksheets List */}
        <div className="lg:col-span-4 rounded-xl border border-slate-800 bg-slate-900 p-3 space-y-2 print:hidden">
          <div className="text-xs font-bold uppercase tracking-wider text-slate-300 px-1">
            Worksheets ({counts.length})
          </div>
          {counts.length === 0 ? (
            <div className="text-xs text-slate-500 p-3">
              No cycle counts yet. Create a worksheet above.
            </div>
          ) : (
            <div className="space-y-1.5 max-h-[460px] overflow-y-auto pr-1">
              {counts.map((c) => {
                const active = c.id === selectedId;
                return (
                  <button
                    key={c.id}
                    type="button"
                    onClick={() => setSelectedId(c.id)}
                    className={`w-full text-left rounded-lg border p-2.5 transition cursor-pointer ${
                      active
                        ? "border-sky-500/60 bg-sky-500/10"
                        : "border-slate-800 bg-slate-950 hover:border-slate-700"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono text-xs font-bold text-slate-100">
                        {c.count_number}
                      </span>
                      <span
                        className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold uppercase ${statusBadgeClass(
                          c.status
                        )}`}
                      >
                        {c.status}
                      </span>
                    </div>
                    <div className="text-[11px] text-slate-400 mt-1">
                      {c.warehouse_name || "All Warehouses"} &bull; {c.count_date}
                    </div>
                    <div className="flex items-center justify-between text-[11px] mt-1 font-mono">
                      <span className="text-slate-400">
                        {c.counted_line_count}/{c.line_count} counted
                      </span>
                      <span
                        className={
                          c.total_variance_value_cents === 0
                            ? "text-slate-400"
                            : c.total_variance_value_cents > 0
                            ? "text-emerald-400"
                            : "text-rose-400"
                        }
                      >
                        {formatCents(c.total_variance_value_cents)}
                      </span>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Active Worksheet Detail */}
        <div className="lg:col-span-8 rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-3">
          {!detail ? (
            <div className="text-xs text-slate-500 py-8 text-center">
              Select a cycle count worksheet to enter counts and post adjustments.
            </div>
          ) : (
            <>
              <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-3">
                <div>
                  <div className="flex items-center gap-2">
                    <h3 className="text-sm font-bold font-mono text-slate-100">
                      {detail.summary.count_number}
                    </h3>
                    <span
                      className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold uppercase ${statusBadgeClass(
                        detail.summary.status
                      )}`}
                    >
                      {detail.summary.status}
                    </span>
                  </div>
                  <div className="text-xs text-slate-400 mt-0.5">
                    {detail.summary.warehouse_name || "All Warehouses"} &bull; Date:{" "}
                    {detail.summary.count_date}
                    {detail.summary.notes ? ` • ${detail.summary.notes}` : ""}
                  </div>
                </div>
                <div className="flex flex-wrap items-center gap-2 print:hidden">
                  <button
                    type="button"
                    onClick={() => window.print()}
                    className={BTN_SECONDARY}
                  >
                    <Printer className="w-3.5 h-3.5" />
                    Print Worksheet
                  </button>
                  {!isLocked && (
                    <button
                      type="button"
                      onClick={() => void handleSaveLines()}
                      disabled={busy}
                      className={BTN_SKY}
                    >
                      Save Counts
                    </button>
                  )}
                </div>
              </div>

              {/* Lines Table */}
              <div className="overflow-x-auto">
                <table className="w-full text-xs">
                  <thead>
                    <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
                      <th className="text-left py-2 pr-2">Item</th>
                      <th className="text-left py-2 pr-2">Warehouse</th>
                      <th className="text-right py-2 px-2">Sys Qty</th>
                      <th className="text-right py-2 px-2 w-24">Counted</th>
                      <th className="text-right py-2 px-2">Var Qty</th>
                      <th className="text-right py-2 px-2">Unit Cost</th>
                      <th className="text-right py-2 px-2">Var $ Impact</th>
                      <th className="text-left py-2 pl-2">Notes</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {detail.lines.map((ln) => {
                      const draft = draftLines[ln.id] ?? {
                        countedQty: ln.counted_qty !== null ? String(ln.counted_qty) : "",
                        notes: ln.notes ?? "",
                      };
                      const hasVal = draft.countedQty.trim() !== "";
                      const parsed = hasVal ? Number(draft.countedQty) : null;
                      const varQty =
                        parsed !== null && Number.isFinite(parsed)
                          ? parsed - ln.system_qty
                          : 0;
                      const varCents =
                        parsed !== null && Number.isFinite(parsed)
                          ? Math.round(varQty * ln.unit_cost_cents)
                          : 0;
                      return (
                        <tr key={ln.id} className="hover:bg-slate-800/30">
                          <td className="py-1.5 pr-2">
                            <div className="font-semibold text-slate-100">
                              {ln.item_name}
                            </div>
                            {ln.sku && (
                              <div className="text-[10px] font-mono text-slate-500">
                                {ln.sku}
                              </div>
                            )}
                          </td>
                          <td className="py-1.5 pr-2 text-slate-400">
                            {ln.warehouse_name || "Default"}
                          </td>
                          <td className="py-1.5 px-2 text-right font-mono text-slate-300">
                            {ln.system_qty}
                          </td>
                          <td className="py-1.5 px-2">
                            <input
                              type="number"
                              step="any"
                              min="0"
                              disabled={isLocked}
                              value={draft.countedQty}
                              onChange={(e) =>
                                setDraftLines((prev) => ({
                                  ...prev,
                                  [ln.id]: { ...draft, countedQty: e.target.value },
                                }))
                              }
                              placeholder="—"
                              className="w-20 ml-auto block rounded border border-slate-700 bg-slate-950 px-2 py-1 text-right font-mono text-xs text-slate-100 disabled:opacity-60"
                            />
                          </td>
                          <td
                            className={`py-1.5 px-2 text-right font-mono font-semibold ${
                              !hasVal || varQty === 0
                                ? "text-slate-500"
                                : varQty > 0
                                ? "text-emerald-400"
                                : "text-rose-400"
                            }`}
                          >
                            {hasVal ? (varQty > 0 ? `+${varQty}` : `${varQty}`) : "—"}
                          </td>
                          <td className="py-1.5 px-2 text-right font-mono text-slate-400">
                            {formatCents(ln.unit_cost_cents)}
                          </td>
                          <td
                            className={`py-1.5 px-2 text-right font-mono font-bold ${
                              !hasVal || varCents === 0
                                ? "text-slate-500"
                                : varCents > 0
                                ? "text-emerald-400"
                                : "text-rose-400"
                            }`}
                          >
                            {hasVal ? formatCents(varCents) : "—"}
                          </td>
                          <td className="py-1.5 pl-2">
                            <input
                              type="text"
                              disabled={isLocked}
                              value={draft.notes}
                              onChange={(e) =>
                                setDraftLines((prev) => ({
                                  ...prev,
                                  [ln.id]: { ...draft, notes: e.target.value },
                                }))
                              }
                              className="w-full min-w-[90px] rounded border border-slate-800 bg-slate-950 px-2 py-1 text-[11px] text-slate-200 disabled:opacity-60"
                            />
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>

              {/* Footer Variance & Post Bar */}
              <div className="flex flex-wrap items-center justify-between gap-3 border-t border-slate-800 pt-3">
                <div className="text-xs">
                  <span className="text-slate-400">Live Total Variance Impact: </span>
                  <span
                    className={`font-mono text-sm font-bold ${
                      liveTotalVarianceCents === 0
                        ? "text-slate-200"
                        : liveTotalVarianceCents > 0
                        ? "text-emerald-400"
                        : "text-rose-400"
                    }`}
                  >
                    {formatCents(liveTotalVarianceCents)}
                  </span>
                  {detail.summary.adjustment_journal_entry_id && (
                    <span className="ml-3 text-[11px] font-mono text-emerald-400">
                      JE Posted: {detail.summary.adjustment_journal_entry_id.slice(0, 12)}
                    </span>
                  )}
                </div>

                {!isLocked && (
                  <div className="flex flex-wrap items-center gap-2 print:hidden">
                    <select
                      value={shrinkageAccountId}
                      onChange={(e) => setShrinkageAccountId(e.target.value)}
                      className="rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1.5 text-xs text-slate-100"
                    >
                      {sortedAccounts.map((a) => (
                        <option key={a.account.id} value={a.account.id}>
                          {a.account.code} — {a.account.name} ({a.account.account_type})
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      onClick={() => void handlePost()}
                      disabled={busy}
                      className={BTN_PRIMARY}
                    >
                      <CheckCircle2 className="w-3.5 h-3.5" />
                      Post Balanced Adjustment JE
                    </button>
                  </div>
                )}
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
};

// ═══════════════════════════════════════════════════════════════════════════
// Tab 2: Barcodes & Labels (Code 128B SVG via <img> data URL — zero innerHTML)
// ═══════════════════════════════════════════════════════════════════════════

const BarcodesTab: React.FC<{
  items: CatalogItem[];
  onOk: (msg: string) => void;
  onErr: (err: unknown) => void;
}> = ({ items, onOk, onErr }) => {
  const [barcodes, setBarcodes] = useState<ItemBarcodeRecord[]>([]);
  const [itemId, setItemId] = useState<string>("");
  const [barcodeValue, setBarcodeValue] = useState<string>("");
  const [barcodeFormat, setBarcodeFormat] = useState<string>("CODE128");
  const [scanQuery, setScanQuery] = useState<string>("");
  const [scanResult, setScanResult] = useState<ItemBarcodeRecord | null | "NOT_FOUND">(null);
  const [busy, setBusy] = useState(false);

  const loadBarcodes = useCallback(async () => {
    try {
      const list = await ledgerApi.listItemBarcodes();
      setBarcodes(list);
    } catch (err) {
      onErr(err);
    }
  }, [onErr]);

  useEffect(() => {
    void loadBarcodes();
  }, [loadBarcodes]);

  useEffect(() => {
    if (!itemId && items.length > 0) {
      setItemId(items[0].id);
    }
  }, [items, itemId]);

  const handleAssign = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!itemId || !barcodeValue.trim()) {
      onErr("Choose an item and enter a barcode value.");
      return;
    }
    setBusy(true);
    try {
      const saved = await ledgerApi.setItemBarcode(
        itemId,
        barcodeValue.trim(),
        barcodeFormat
      );
      setBarcodeValue("");
      await loadBarcodes();
      onOk(`Assigned ${saved.barcode_format} barcode "${saved.barcode_value}" to ${saved.item_name}.`);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const handleLookup = async (e?: React.FormEvent) => {
    if (e) e.preventDefault();
    if (!scanQuery.trim()) return;
    setBusy(true);
    try {
      const found = await ledgerApi.lookupItemByBarcode(scanQuery.trim());
      setScanResult(found ?? "NOT_FOUND");
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const handleDownloadSvg = (rec: ItemBarcodeRecord) => {
    try {
      const svg = generateCode128Svg(rec.barcode_value, {
        heightPx: 64,
        moduleWidth: 2,
        showText: true,
      });
      downloadTextFile(
        `barcode_${rec.barcode_value.replace(/[^a-zA-Z0-9_-]/g, "_")}.svg`,
        svg,
        "image/svg+xml"
      );
    } catch (err) {
      onErr(err);
    }
  };

  const livePreview = useMemo(() => {
    const trimmed = barcodeValue.trim();
    if (!trimmed) return { url: null, error: null };
    return safeBarcodeDataUrl(trimmed, { heightPx: 50, moduleWidth: 2, showText: true });
  }, [barcodeValue]);

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4 print:hidden">
        {/* Scanner Lookup Box */}
        <form
          onSubmit={handleLookup}
          className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-3"
        >
          <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-emerald-400">
            <ScanBarcode className="w-4 h-4" />
            Live Barcode Scanner Lookup
          </div>
          <p className="text-[11px] text-slate-400">
            Scan with a USB barcode reader or type a SKU / barcode and press Enter.
          </p>
          <div className="flex gap-2">
            <input
              type="text"
              value={scanQuery}
              onChange={(e) => setScanQuery(e.target.value)}
              placeholder="Scan or type barcode, then press Enter..."
              className={INPUT_CLS}
            />
            <button type="submit" disabled={busy} className={BTN_PRIMARY}>
              <Search className="w-3.5 h-3.5" />
              Lookup
            </button>
          </div>
          {scanResult === "NOT_FOUND" && (
            <div className="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-200">
              No item matched barcode <span className="font-mono font-bold">{scanQuery}</span>.
            </div>
          )}
          {scanResult && scanResult !== "NOT_FOUND" && (
            <div className="rounded-lg border border-emerald-500/40 bg-emerald-500/10 p-3 flex flex-wrap items-center justify-between gap-3">
              <div>
                <div className="font-bold text-sm text-slate-100">
                  {scanResult.item_name}
                </div>
                <div className="text-[11px] font-mono text-slate-300 mt-0.5">
                  Barcode: {scanResult.barcode_value} ({scanResult.barcode_format})
                  {scanResult.sku ? ` • SKU: ${scanResult.sku}` : ""}
                </div>
              </div>
              <div className="text-right font-mono">
                <div className="text-sm font-bold text-emerald-300">
                  {formatCents(scanResult.sales_price_cents)}
                </div>
                <div className="text-[11px] text-slate-300">
                  On Hand: {scanResult.quantity_on_hand}
                </div>
              </div>
            </div>
          )}
        </form>

        {/* Assign Barcode */}
        <form
          onSubmit={handleAssign}
          className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-3"
        >
          <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-sky-400">
            <Barcode className="w-4 h-4" />
            Assign Barcode to Item
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
            <div className="sm:col-span-2">
              <label className="block text-[11px] text-slate-400 mb-1">Item</label>
              <select
                value={itemId}
                onChange={(e) => setItemId(e.target.value)}
                className={SELECT_CLS}
              >
                {items.map((it) => (
                  <option key={it.id} value={it.id}>
                    {it.name} (Qty: {it.quantity_on_hand})
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">Format</label>
              <select
                value={barcodeFormat}
                onChange={(e) => setBarcodeFormat(e.target.value)}
                className={SELECT_CLS}
              >
                <option value="CODE128">CODE128</option>
                <option value="UPCA">UPCA</option>
                <option value="EAN13">EAN13</option>
                <option value="CODE39">CODE39</option>
              </select>
            </div>
          </div>
          <div className="flex gap-2">
            <input
              type="text"
              value={barcodeValue}
              onChange={(e) => setBarcodeValue(e.target.value)}
              placeholder="e.g. SKU-10042-BLK"
              className={INPUT_CLS}
            />
            <button type="submit" disabled={busy} className={BTN_SKY}>
              Save Barcode
            </button>
          </div>
          {livePreview.url && (
            <div className="rounded-lg bg-white p-2 inline-block border border-slate-300">
              <img
                src={livePreview.url}
                alt={`Preview barcode ${barcodeValue}`}
                className="h-14 w-auto"
              />
            </div>
          )}
          {livePreview.error && (
            <div className="text-[11px] text-rose-400">{livePreview.error}</div>
          )}
        </form>
      </div>

      {/* Label Sheet Preview */}
      <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-3">
        <div className="flex items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-bold text-slate-100">
              Code 128B SVG Label Sheet ({barcodes.length})
            </h3>
            <p className="text-[11px] text-slate-400">
              Rendered safely via SVG data URLs &mdash; ready to print on adhesive label stock.
            </p>
          </div>
          <button
            type="button"
            onClick={() => window.print()}
            className={`${BTN_SECONDARY} print:hidden`}
          >
            <Printer className="w-3.5 h-3.5" />
            Print Label Sheet
          </button>
        </div>

        {barcodes.length === 0 ? (
          <div className="text-xs text-slate-500 py-8 text-center">
            No item barcodes assigned yet. Assign one above to generate scannable labels.
          </div>
        ) : (
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
            {barcodes.map((rec) => {
              const img = safeBarcodeDataUrl(rec.barcode_value, {
                heightPx: 54,
                moduleWidth: 2,
                showText: true,
              });
              return (
                <div
                  key={rec.item_id}
                  className="rounded-lg border border-slate-300 bg-white text-slate-900 p-3 flex flex-col justify-between gap-2"
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="font-bold text-xs truncate">
                        {rec.item_name}
                      </div>
                      <div className="text-[10px] font-mono text-slate-500">
                        {rec.barcode_format}
                        {rec.sku ? ` • ${rec.sku}` : ""}
                      </div>
                    </div>
                    <div className="text-right font-mono shrink-0">
                      <div className="text-xs font-bold">
                        {formatCents(rec.sales_price_cents)}
                      </div>
                      <div className="text-[10px] text-slate-500">
                        Qty: {rec.quantity_on_hand}
                      </div>
                    </div>
                  </div>
                  <div className="flex items-center justify-center py-1 bg-white">
                    {img.url ? (
                      <img
                        src={img.url}
                        alt={`Code 128B barcode for ${rec.item_name}`}
                        className="max-w-full h-16 object-contain"
                      />
                    ) : (
                      <div className="text-[10px] text-rose-600">
                        {img.error}
                      </div>
                    )}
                  </div>
                  <div className="flex justify-end print:hidden">
                    <button
                      type="button"
                      onClick={() => handleDownloadSvg(rec)}
                      className="inline-flex items-center gap-1 rounded border border-slate-300 bg-slate-100 hover:bg-slate-200 px-2 py-0.5 text-[10px] font-semibold text-slate-700 cursor-pointer"
                    >
                      <Download className="w-3 h-3" />
                      SVG
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
};

// ═══════════════════════════════════════════════════════════════════════════
// Tab 3: Drop-Ship & Backorders
// ═══════════════════════════════════════════════════════════════════════════

const DropShipTab: React.FC<{
  salesOrders: SalesOrder[];
  customers: Customer[];
  vendors: Vendor[];
  onDataChanged: () => Promise<void>;
  onOk: (msg: string) => void;
  onErr: (err: unknown) => void;
}> = ({ salesOrders, customers, vendors, onDataChanged, onOk, onErr }) => {
  const [dropShips, setDropShips] = useState<DropShipOrderRecord[]>([]);
  const [backorders, setBackorders] = useState<BackorderReport | null>(null);
  const [soId, setSoId] = useState<string>("");
  const [vendorId, setVendorId] = useState<string>("");
  const [poDate, setPoDate] = useState<string>(todayIsoDate);
  const [expectedDate, setExpectedDate] = useState<string>(() =>
    addDaysIso(todayIsoDate(), 7)
  );
  const [shipToName, setShipToName] = useState<string>("");
  const [shipToAddress, setShipToAddress] = useState<string>("");
  const [defaultCostDollars, setDefaultCostDollars] = useState<string>("");
  const [memo, setMemo] = useState<string>("");
  const [busy, setBusy] = useState(false);

  const openSos = useMemo(
    () =>
      salesOrders.filter(
        (s) => s.status !== "CLOSED" && s.status !== "FULFILLED"
      ),
    [salesOrders]
  );

  const loadData = useCallback(async () => {
    try {
      const [ds, bo] = await Promise.all([
        ledgerApi.listDropShipOrders(),
        ledgerApi.getBackorderReport(),
      ]);
      setDropShips(ds);
      setBackorders(bo);
    } catch (err) {
      onErr(err);
    }
  }, [onErr]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  useEffect(() => {
    if (!soId && openSos.length > 0) setSoId(openSos[0].id);
  }, [openSos, soId]);

  useEffect(() => {
    if (!vendorId && vendors.length > 0) setVendorId(vendors[0].id);
  }, [vendors, vendorId]);

  useEffect(() => {
    const so = salesOrders.find((s) => s.id === soId);
    if (!so) return;
    const cust = customers.find((c) => c.id === so.customer_id);
    setShipToName(cust?.company_name || cust?.name || so.customer_name);
    setShipToAddress(cust?.billing_address || "");
  }, [soId, salesOrders, customers]);

  const handleCreateDropShip = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!soId || !vendorId) {
      onErr("Select both an open Sales Order and a Vendor.");
      return;
    }
    setBusy(true);
    try {
      const parsedCost = defaultCostDollars.trim()
        ? parseDollarsToCents(defaultCostDollars)
        : null;
      const created = await ledgerApi.createDropShipPoFromSalesOrder({
        sales_order_id: soId,
        vendor_id: vendorId,
        po_date: poDate,
        expected_date: expectedDate,
        ship_to_name: shipToName.trim() || null,
        ship_to_address: shipToAddress.trim() || null,
        memo: memo.trim() || null,
        default_unit_cost_cents: parsedCost,
      });
      setMemo("");
      setDefaultCostDollars("");
      await loadData();
      await onDataChanged();
      onOk(`Created Drop-Ship PO ${created.po_number} linked to SO ${created.so_number}.`);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-4">
      {/* Generate Drop-Ship PO */}
      <form
        onSubmit={handleCreateDropShip}
        className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-3"
      >
        <div className="text-xs font-bold uppercase tracking-wider text-sky-400">
          Generate Drop-Ship PO from Sales Order
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-4 gap-3">
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Open Sales Order
            </label>
            <select
              value={soId}
              onChange={(e) => setSoId(e.target.value)}
              className={SELECT_CLS}
            >
              {openSos.length === 0 && <option value="">No open sales orders</option>}
              {openSos.map((so) => (
                <option key={so.id} value={so.id}>
                  {so.so_number} — {so.customer_name} ({formatCents(so.total_cents)})
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Fulfillment Vendor
            </label>
            <select
              value={vendorId}
              onChange={(e) => setVendorId(e.target.value)}
              className={SELECT_CLS}
            >
              {vendors.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.name}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">PO Date</label>
            <input
              type="date"
              value={poDate}
              onChange={(e) => setPoDate(e.target.value)}
              className={INPUT_CLS}
            />
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Expected Ship Date
            </label>
            <input
              type="date"
              value={expectedDate}
              onChange={(e) => setExpectedDate(e.target.value)}
              className={INPUT_CLS}
            />
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Ship-To Customer Name
            </label>
            <input
              type="text"
              value={shipToName}
              onChange={(e) => setShipToName(e.target.value)}
              className={INPUT_CLS}
            />
          </div>
          <div className="sm:col-span-2">
            <label className="block text-[11px] text-slate-400 mb-1">
              Ship-To Address
            </label>
            <input
              type="text"
              value={shipToAddress}
              onChange={(e) => setShipToAddress(e.target.value)}
              placeholder="Customer shipping address..."
              className={INPUT_CLS}
            />
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Default Unit Cost ($)
            </label>
            <input
              type="text"
              value={defaultCostDollars}
              onChange={(e) => setDefaultCostDollars(e.target.value)}
              placeholder="Optional override"
              className={INPUT_CLS}
            />
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <input
            type="text"
            value={memo}
            onChange={(e) => setMemo(e.target.value)}
            placeholder="Drop-ship instructions / vendor memo..."
            className={`${INPUT_CLS} flex-1 min-w-[200px]`}
          />
          <button
            type="submit"
            disabled={busy || openSos.length === 0}
            className={BTN_PRIMARY}
          >
            <Truck className="w-3.5 h-3.5" />
            Create Drop-Ship PO
          </button>
        </div>
      </form>

      {/* Linked SO <-> PO Table */}
      <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-bold text-slate-100">
            Linked Drop-Ship Orders (SO &harr; PO) ({dropShips.length})
          </h3>
          <button
            type="button"
            onClick={() => void loadData()}
            className={BTN_SECONDARY}
          >
            <RefreshCw className="w-3.5 h-3.5" />
            Refresh
          </button>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
                <th className="text-left py-2">Date</th>
                <th className="text-left py-2">SO #</th>
                <th className="text-left py-2">PO #</th>
                <th className="text-left py-2">Customer / Ship-To</th>
                <th className="text-left py-2">Vendor</th>
                <th className="text-left py-2">Status</th>
                <th className="text-right py-2">Cost</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {dropShips.length === 0 ? (
                <tr>
                  <td colSpan={7} className="py-5 text-center text-slate-500">
                    No drop-ship orders created yet.
                  </td>
                </tr>
              ) : (
                dropShips.map((ds) => (
                  <tr key={ds.id} className="hover:bg-slate-800/30">
                    <td className="py-2 font-mono text-slate-400">{ds.order_date}</td>
                    <td className="py-2 font-mono font-bold text-sky-300">{ds.so_number}</td>
                    <td className="py-2 font-mono font-bold text-emerald-300">{ds.po_number}</td>
                    <td className="py-2">
                      <div className="font-semibold text-slate-100">
                        {ds.ship_to_name || ds.customer_name}
                      </div>
                      {ds.ship_to_address && (
                        <div className="text-[10px] text-slate-400 truncate max-w-[260px]">
                          {ds.ship_to_address}
                        </div>
                      )}
                    </td>
                    <td className="py-2 text-slate-300">{ds.vendor_name}</td>
                    <td className="py-2">
                      <span
                        className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold uppercase ${statusBadgeClass(
                          ds.status
                        )}`}
                      >
                        {ds.status}
                      </span>
                    </td>
                    <td className="py-2 text-right font-mono font-bold">
                      {formatCents(ds.total_cost_cents)}
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>

      {/* Backorder Report */}
      {backorders && (
        <div className="space-y-4">
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
            <div className="rounded-lg border border-slate-800 bg-slate-900 p-3">
              <div className="text-[10px] uppercase text-slate-400">Open SO Lines</div>
              <div className="text-lg font-mono font-bold text-amber-300">
                {backorders.sales_backorder_line_count}
              </div>
              <div className="text-[11px] text-slate-400 font-mono">
                Qty: {backorders.sales_backorder_total_qty}
              </div>
            </div>
            <div className="rounded-lg border border-slate-800 bg-slate-900 p-3">
              <div className="text-[10px] uppercase text-slate-400">Open SO Value</div>
              <div className="text-lg font-mono font-bold text-amber-300">
                {formatCents(backorders.sales_backorder_total_cents)}
              </div>
            </div>
            <div className="rounded-lg border border-slate-800 bg-slate-900 p-3">
              <div className="text-[10px] uppercase text-slate-400">Open PO Lines</div>
              <div className="text-lg font-mono font-bold text-sky-300">
                {backorders.po_backorder_line_count}
              </div>
              <div className="text-[11px] text-slate-400 font-mono">
                Qty: {backorders.po_backorder_total_qty}
              </div>
            </div>
            <div className="rounded-lg border border-slate-800 bg-slate-900 p-3">
              <div className="text-[10px] uppercase text-slate-400">Open PO Value</div>
              <div className="text-lg font-mono font-bold text-sky-300">
                {formatCents(backorders.po_backorder_total_cents)}
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2">
              <h4 className="text-xs font-bold uppercase tracking-wider text-amber-400">
                Sales Order Backorders
              </h4>
              <div className="overflow-x-auto">
                <table className="w-full text-xs">
                  <thead>
                    <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
                      <th className="text-left py-1.5">SO #</th>
                      <th className="text-left py-1.5">Customer / Item</th>
                      <th className="text-right py-1.5">Open</th>
                      <th className="text-right py-1.5">Amount</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {backorders.sales_order_lines.length === 0 ? (
                      <tr>
                        <td colSpan={4} className="py-4 text-center text-slate-500">
                          No sales order backorders.
                        </td>
                      </tr>
                    ) : (
                      backorders.sales_order_lines.map((ln, idx) => (
                        <tr key={`${ln.sales_order_id}-${idx}`}>
                          <td className="py-1.5 font-mono text-sky-300">
                            {ln.so_number}
                          </td>
                          <td className="py-1.5">
                            <div className="text-slate-100">{ln.item_name}</div>
                            <div className="text-[10px] text-slate-400">
                              {ln.customer_name} &bull; Ship {ln.ship_date}
                            </div>
                          </td>
                          <td className="py-1.5 text-right font-mono text-amber-300">
                            {ln.open_qty}/{ln.ordered_qty}
                          </td>
                          <td className="py-1.5 text-right font-mono font-bold">
                            {formatCents(ln.open_amount_cents)}
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>

            <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2">
              <h4 className="text-xs font-bold uppercase tracking-wider text-sky-400">
                Purchase Order Backorders
              </h4>
              <div className="overflow-x-auto">
                <table className="w-full text-xs">
                  <thead>
                    <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
                      <th className="text-left py-1.5">PO #</th>
                      <th className="text-left py-1.5">Vendor / Item</th>
                      <th className="text-right py-1.5">Open</th>
                      <th className="text-right py-1.5">Amount</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {backorders.purchase_order_lines.length === 0 ? (
                      <tr>
                        <td colSpan={4} className="py-4 text-center text-slate-500">
                          No purchase order backorders.
                        </td>
                      </tr>
                    ) : (
                      backorders.purchase_order_lines.map((ln, idx) => (
                        <tr key={`${ln.po_id}-${idx}`}>
                          <td className="py-1.5 font-mono text-emerald-300">
                            {ln.po_number}
                          </td>
                          <td className="py-1.5">
                            <div className="text-slate-100">{ln.item_name}</div>
                            <div className="text-[10px] text-slate-400">
                              {ln.vendor_name} &bull; Due {ln.expected_date}
                            </div>
                          </td>
                          <td className="py-1.5 text-right font-mono text-sky-300">
                            {ln.open_qty}/{ln.ordered_qty}
                          </td>
                          <td className="py-1.5 text-right font-mono font-bold">
                            {formatCents(ln.open_amount_cents)}
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

// ═══════════════════════════════════════════════════════════════════════════
// Tab 4: Serials & Recall Trace
// ═══════════════════════════════════════════════════════════════════════════

const SerialsTab: React.FC<{
  items: CatalogItem[];
  warehouses: WarehouseRecord[];
  customers: Customer[];
  invoices: Invoice[];
  onOk: (msg: string) => void;
  onErr: (err: unknown) => void;
}> = ({ items, warehouses, customers, invoices, onOk, onErr }) => {
  const [serials, setSerials] = useState<InventorySerialRecord[]>([]);
  const [filterItemId, setFilterItemId] = useState<string>("");
  const [filterStatus, setFilterStatus] = useState<string>("");

  // Batch register state
  const [regItemId, setRegItemId] = useState<string>("");
  const [regWarehouseId, setRegWarehouseId] = useState<string>("");
  const [regLot, setRegLot] = useState<string>("");
  const [regDate, setRegDate] = useState<string>(todayIsoDate);
  const [regNotes, setRegNotes] = useState<string>("");
  const [regSerialText, setRegSerialText] = useState<string>("");

  // Assign to sale state
  const [sellSerialId, setSellSerialId] = useState<string>("");
  const [sellCustomerId, setSellCustomerId] = useState<string>("");
  const [sellInvoiceId, setSellInvoiceId] = useState<string>("");
  const [sellDate, setSellDate] = useState<string>(todayIsoDate);

  // Recall trace state
  const [recallQuery, setRecallQuery] = useState<string>("");
  const [recallReport, setRecallReport] = useState<RecallTraceReport | null>(null);
  const [busy, setBusy] = useState(false);

  const loadSerials = useCallback(async () => {
    try {
      const list = await ledgerApi.listSerialNumbers(
        filterItemId || null,
        filterStatus || null
      );
      setSerials(list);
    } catch (err) {
      onErr(err);
    }
  }, [filterItemId, filterStatus, onErr]);

  useEffect(() => {
    void loadSerials();
  }, [loadSerials]);

  useEffect(() => {
    if (!regItemId && items.length > 0) setRegItemId(items[0].id);
  }, [items, regItemId]);

  useEffect(() => {
    if (!sellCustomerId && customers.length > 0) setSellCustomerId(customers[0].id);
  }, [customers, sellCustomerId]);

  const inStockSerials = useMemo(
    () => serials.filter((s) => s.status === "IN_STOCK"),
    [serials]
  );

  useEffect(() => {
    if (!sellSerialId && inStockSerials.length > 0) {
      setSellSerialId(inStockSerials[0].id);
    }
  }, [inStockSerials, sellSerialId]);

  const handleRegister = async (e: React.FormEvent) => {
    e.preventDefault();
    const list = regSerialText
      .split(/[\r\n,;]+/)
      .map((s) => s.trim())
      .filter(Boolean);
    if (!regItemId || list.length === 0) {
      onErr("Select an item and enter at least one serial number.");
      return;
    }
    setBusy(true);
    try {
      const created = await ledgerApi.registerSerialNumbers({
        item_id: regItemId,
        serial_numbers: list,
        lot_number: regLot.trim() || null,
        warehouse_id: regWarehouseId || null,
        received_date: regDate,
        notes: regNotes.trim() || null,
      });
      setRegSerialText("");
      setRegNotes("");
      await loadSerials();
      onOk(`Registered ${created.length} serial number(s).`);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const handleAssignSale = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!sellSerialId || !sellCustomerId) {
      onErr("Select a serial number and customer.");
      return;
    }
    setBusy(true);
    try {
      const updated = await ledgerApi.assignSerialToSale(
        sellSerialId,
        sellCustomerId,
        sellInvoiceId || null,
        sellDate
      );
      setSellSerialId("");
      await loadSerials();
      onOk(`Assigned serial ${updated.serial_number} to ${updated.customer_name || "customer"}.`);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const handleRecallTrace = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!recallQuery.trim()) {
      onErr("Enter a lot number or serial number to trace.");
      return;
    }
    setBusy(true);
    try {
      const rep = await ledgerApi.runLotSerialRecallTrace(recallQuery.trim());
      setRecallReport(rep);
      onOk(`Recall trace matched ${rep.matched_serial_count} serial record(s).`);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Batch Register */}
        <form
          onSubmit={handleRegister}
          className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2.5"
        >
          <div className="text-xs font-bold uppercase tracking-wider text-sky-400">
            Batch Register Serial Numbers &amp; Lot #
          </div>
          <div className="grid grid-cols-2 gap-2.5">
            <select
              value={regItemId}
              onChange={(e) => setRegItemId(e.target.value)}
              className={SELECT_CLS}
            >
              {items.map((it) => (
                <option key={it.id} value={it.id}>
                  {it.name}
                </option>
              ))}
            </select>
            <select
              value={regWarehouseId}
              onChange={(e) => setRegWarehouseId(e.target.value)}
              className={SELECT_CLS}
            >
              <option value="">Default Warehouse</option>
              {warehouses.map((w) => (
                <option key={w.id} value={w.id}>
                  {w.code} — {w.name}
                </option>
              ))}
            </select>
            <input
              type="text"
              value={regLot}
              onChange={(e) => setRegLot(e.target.value)}
              placeholder="Lot # (e.g. LOT-2026-A)"
              className={INPUT_CLS}
            />
            <input
              type="date"
              value={regDate}
              onChange={(e) => setRegDate(e.target.value)}
              className={INPUT_CLS}
            />
          </div>
          <textarea
            rows={2}
            value={regSerialText}
            onChange={(e) => setRegSerialText(e.target.value)}
            placeholder="Serial numbers (comma or newline separated, e.g. SN-1001, SN-1002)"
            className={INPUT_CLS}
          />
          <div className="flex gap-2">
            <input
              type="text"
              value={regNotes}
              onChange={(e) => setRegNotes(e.target.value)}
              placeholder="Notes (optional)"
              className={INPUT_CLS}
            />
            <button type="submit" disabled={busy} className={BTN_PRIMARY}>
              Register
            </button>
          </div>
        </form>

        {/* Assign Serial to Sale + Recall Search */}
        <div className="space-y-4">
          <form
            onSubmit={handleAssignSale}
            className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2.5"
          >
            <div className="text-xs font-bold uppercase tracking-wider text-emerald-400">
              Assign Serial to Customer / Invoice
            </div>
            <div className="grid grid-cols-2 gap-2.5">
              <select
                value={sellSerialId}
                onChange={(e) => setSellSerialId(e.target.value)}
                className={SELECT_CLS}
              >
                {inStockSerials.length === 0 && (
                  <option value="">No IN_STOCK serials</option>
                )}
                {inStockSerials.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.serial_number} ({s.item_name})
                  </option>
                ))}
              </select>
              <select
                value={sellCustomerId}
                onChange={(e) => setSellCustomerId(e.target.value)}
                className={SELECT_CLS}
              >
                {customers.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
              <select
                value={sellInvoiceId}
                onChange={(e) => setSellInvoiceId(e.target.value)}
                className={SELECT_CLS}
              >
                <option value="">No linked invoice</option>
                {invoices.map((inv) => (
                  <option key={inv.id} value={inv.id}>
                    {inv.invoice_number} — {inv.customer_name}
                  </option>
                ))}
              </select>
              <input
                type="date"
                value={sellDate}
                onChange={(e) => setSellDate(e.target.value)}
                className={INPUT_CLS}
              />
            </div>
            <button
              type="submit"
              disabled={busy || !sellSerialId}
              className={BTN_SKY}
            >
              Assign to Sale
            </button>
          </form>

          <form
            onSubmit={handleRecallTrace}
            className="rounded-xl border border-rose-500/30 bg-rose-950/20 p-4 space-y-2.5"
          >
            <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-rose-300">
              <AlertTriangle className="w-4 h-4" />
              One-Click Lot / Serial Recall Trace
            </div>
            <div className="flex gap-2">
              <input
                type="text"
                value={recallQuery}
                onChange={(e) => setRecallQuery(e.target.value)}
                placeholder="Enter lot # or serial # (e.g. LOT-2026-A)"
                className={INPUT_CLS}
              />
              <button
                type="submit"
                disabled={busy}
                className="inline-flex items-center gap-1.5 rounded-md bg-rose-600 hover:bg-rose-500 px-3 py-1.5 text-xs font-semibold text-white cursor-pointer"
              >
                <Search className="w-3.5 h-3.5" />
                Run Trace
              </button>
            </div>
          </form>
        </div>
      </div>

      {/* Recall Trace Report */}
      {recallReport && (
        <div className="rounded-xl border border-rose-500/40 bg-slate-900 p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 pb-2">
            <div>
              <h3 className="text-sm font-bold text-rose-300">
                Recall Trace Report: &ldquo;{recallReport.query}&rdquo;
              </h3>
              <div className="text-[11px] text-slate-400">
                Generated {recallReport.generated_at}
              </div>
            </div>
            <div className="flex gap-2 text-xs font-mono">
              <span className="rounded bg-slate-800 px-2 py-1">
                Matched: <strong>{recallReport.matched_serial_count}</strong>
              </span>
              <span className="rounded bg-emerald-500/15 text-emerald-300 px-2 py-1">
                In Stock: <strong>{recallReport.in_stock_count}</strong>
              </span>
              <span className="rounded bg-sky-500/15 text-sky-300 px-2 py-1">
                Sold: <strong>{recallReport.sold_count}</strong>
              </span>
              <span className="rounded bg-rose-500/15 text-rose-300 px-2 py-1">
                Quarantined: <strong>{recallReport.quarantined_count}</strong>
              </span>
            </div>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-3 gap-3 text-xs">
            <div className="rounded-lg border border-slate-800 bg-slate-950 p-3 space-y-1.5">
              <div className="font-bold text-rose-300 uppercase text-[10px]">
                Affected Customers ({recallReport.affected_customers.length})
              </div>
              {recallReport.affected_customers.length === 0 ? (
                <div className="text-slate-500">None sold to customers.</div>
              ) : (
                recallReport.affected_customers.map((c) => (
                  <div
                    key={c.customer_id}
                    className="border-t border-slate-800 pt-1.5 space-y-0.5"
                  >
                    <div className="font-bold text-slate-100">
                      {c.customer_name} ({c.serial_count})
                    </div>
                    <div className="text-[11px] text-sky-300">
                      {c.customer_email || "No email"}
                    </div>
                    <div className="text-[10px] font-mono text-slate-400">
                      {c.serial_numbers.join(", ")}
                    </div>
                  </div>
                ))
              )}
            </div>

            <div className="rounded-lg border border-slate-800 bg-slate-950 p-3 space-y-1.5">
              <div className="font-bold text-amber-300 uppercase text-[10px]">
                Affected Invoices ({recallReport.affected_invoices.length})
              </div>
              {recallReport.affected_invoices.length === 0 ? (
                <div className="text-slate-500">No linked invoices.</div>
              ) : (
                recallReport.affected_invoices.map((inv) => (
                  <div
                    key={inv.invoice_id}
                    className="border-t border-slate-800 pt-1.5 space-y-0.5"
                  >
                    <div className="font-mono font-bold text-slate-100">
                      {inv.invoice_number} ({inv.invoice_date})
                    </div>
                    <div className="text-[11px] text-slate-300">
                      {inv.customer_name}
                    </div>
                    <div className="text-[10px] font-mono text-slate-400">
                      {inv.serial_numbers.join(", ")}
                    </div>
                  </div>
                ))
              )}
            </div>

            <div className="rounded-lg border border-slate-800 bg-slate-950 p-3 space-y-1.5">
              <div className="font-bold text-emerald-300 uppercase text-[10px]">
                Warehouse Stock ({recallReport.warehouse_stock.length})
              </div>
              {recallReport.warehouse_stock.length === 0 ? (
                <div className="text-slate-500">No matching warehouse stock.</div>
              ) : (
                recallReport.warehouse_stock.map((ws, idx) => (
                  <div
                    key={`${ws.item_id}-${ws.warehouse_id ?? idx}`}
                    className="border-t border-slate-800 pt-1.5"
                  >
                    <div className="font-bold text-slate-100">
                      {ws.warehouse_name} — {ws.item_name}
                    </div>
                    <div className="text-[11px] font-mono text-slate-400">
                      Matched Serials: {ws.serial_count} | On Hand:{" "}
                      {ws.warehouse_qty_on_hand}
                    </div>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      )}

      {/* Serial Registry */}
      <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-bold text-slate-100">
            Serial Number Registry ({serials.length})
          </h3>
          <div className="flex gap-2">
            <select
              value={filterItemId}
              onChange={(e) => setFilterItemId(e.target.value)}
              className="rounded-md border border-slate-700 bg-slate-950 px-2 py-1 text-xs text-slate-100"
            >
              <option value="">All Items</option>
              {items.map((it) => (
                <option key={it.id} value={it.id}>
                  {it.name}
                </option>
              ))}
            </select>
            <select
              value={filterStatus}
              onChange={(e) => setFilterStatus(e.target.value)}
              className="rounded-md border border-slate-700 bg-slate-950 px-2 py-1 text-xs text-slate-100"
            >
              <option value="">All Statuses</option>
              <option value="IN_STOCK">IN_STOCK</option>
              <option value="RESERVED">RESERVED</option>
              <option value="SOLD">SOLD</option>
              <option value="RETURNED">RETURNED</option>
              <option value="QUARANTINED">QUARANTINED</option>
            </select>
          </div>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
                <th className="text-left py-2">Serial #</th>
                <th className="text-left py-2">Lot #</th>
                <th className="text-left py-2">Item</th>
                <th className="text-left py-2">Warehouse</th>
                <th className="text-left py-2">Status</th>
                <th className="text-left py-2">Customer / Invoice</th>
                <th className="text-left py-2">Dates</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {serials.length === 0 ? (
                <tr>
                  <td colSpan={7} className="py-5 text-center text-slate-500">
                    No serial numbers match the current filter.
                  </td>
                </tr>
              ) : (
                serials.map((s) => (
                  <tr key={s.id} className="hover:bg-slate-800/30">
                    <td className="py-1.5 font-mono font-bold text-slate-100">
                      {s.serial_number}
                    </td>
                    <td className="py-1.5 font-mono text-amber-300">
                      {s.lot_number || "—"}
                    </td>
                    <td className="py-1.5 text-slate-200">{s.item_name}</td>
                    <td className="py-1.5 text-slate-400">
                      {s.warehouse_name || "Default"}
                    </td>
                    <td className="py-1.5">
                      <span
                        className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold uppercase ${statusBadgeClass(
                          s.status
                        )}`}
                      >
                        {s.status}
                      </span>
                    </td>
                    <td className="py-1.5 text-slate-300">
                      {s.customer_name || "—"}
                      {s.invoice_number ? (
                        <span className="ml-1.5 font-mono text-[10px] text-sky-300">
                          ({s.invoice_number})
                        </span>
                      ) : null}
                    </td>
                    <td className="py-1.5 font-mono text-[11px] text-slate-400">
                      Rcv: {s.received_date}
                      {s.sold_date ? ` • Sold: ${s.sold_date}` : ""}
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};

// ═══════════════════════════════════════════════════════════════════════════
// Tab 5: Pay Stubs
// ═══════════════════════════════════════════════════════════════════════════

const PayStubsTab: React.FC<{
  employees: Employee[];
  onOpenPrint: (stub: EmployeePayStub) => void;
  onOk: (msg: string) => void;
  onErr: (err: unknown) => void;
}> = ({ employees, onOpenPrint, onOk, onErr }) => {
  const [employeeId, setEmployeeId] = useState<string>("");
  const [year, setYear] = useState<number>(() => Number(todayIsoDate().slice(0, 4)));
  const [stubs, setStubs] = useState<EmployeePayStub[]>([]);
  const [busy, setBusy] = useState(false);

  const loadStubs = useCallback(async () => {
    setBusy(true);
    try {
      const list = await ledgerApi.listEmployeePayStubs(
        employeeId || null,
        year
      );
      setStubs(list);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  }, [employeeId, year, onErr]);

  useEffect(() => {
    void loadStubs();
  }, [loadStubs]);

  const handlePrint = async (row: EmployeePayStub) => {
    try {
      const fresh = await ledgerApi.getEmployeePayStub(row.id);
      onOpenPrint(fresh);
      onOk(`Opened printable pay stub for ${fresh.employee_name} (${fresh.pay_date}).`);
    } catch {
      onOpenPrint(row);
    }
  };

  return (
    <div className="space-y-4">
      <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 flex flex-wrap items-end gap-3">
        <div className="min-w-[220px]">
          <label className="block text-[11px] text-slate-400 mb-1">Employee</label>
          <select
            value={employeeId}
            onChange={(e) => setEmployeeId(e.target.value)}
            className={SELECT_CLS}
          >
            <option value="">All Employees</option>
            {employees.map((e) => (
              <option key={e.id} value={e.id}>
                {e.name} — {e.role_title || e.compensation_type}
              </option>
            ))}
          </select>
        </div>
        <div className="w-28">
          <label className="block text-[11px] text-slate-400 mb-1">Tax Year</label>
          <input
            type="number"
            min={2000}
            max={2100}
            value={year}
            onChange={(e) => setYear(Number(e.target.value) || year)}
            className={INPUT_CLS}
          />
        </div>
        <button
          type="button"
          onClick={() => void loadStubs()}
          disabled={busy}
          className={BTN_SECONDARY}
        >
          <RefreshCw className="w-3.5 h-3.5" />
          Load Stubs
        </button>
      </div>

      <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2">
        <h3 className="text-sm font-bold text-slate-100">
          Employee Pay Stubs ({stubs.length})
        </h3>
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
                <th className="text-left py-2">Pay Date</th>
                <th className="text-left py-2">Check #</th>
                <th className="text-left py-2">Employee</th>
                <th className="text-left py-2">Pay Period</th>
                <th className="text-right py-2">Gross</th>
                <th className="text-right py-2">Emp Taxes</th>
                <th className="text-right py-2">Benefits</th>
                <th className="text-right py-2">401(k) Match</th>
                <th className="text-right py-2">Net Pay</th>
                <th className="text-right py-2">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {stubs.length === 0 ? (
                <tr>
                  <td colSpan={10} className="py-6 text-center text-slate-500">
                    No pay stubs found for this filter. Run payroll to generate stubs.
                  </td>
                </tr>
              ) : (
                stubs.map((s) => {
                  const taxes =
                    s.federal_withholding_cents +
                    s.state_withholding_cents +
                    s.social_security_cents +
                    s.medicare_cents +
                    s.additional_medicare_cents;
                  const benefits =
                    s.pre_tax_deductions_cents + s.post_tax_deductions_cents;
                  return (
                    <tr key={s.id} className="hover:bg-slate-800/30">
                      <td className="py-2 font-mono text-slate-300">{s.pay_date}</td>
                      <td className="py-2 font-mono text-sky-300">
                        {s.check_number || s.id.slice(0, 8)}
                      </td>
                      <td className="py-2">
                        <div className="font-semibold text-slate-100">
                          {s.employee_name}
                        </div>
                        <div className="text-[10px] text-slate-400">
                          {s.role_title || s.filing_status}
                        </div>
                      </td>
                      <td className="py-2 font-mono text-[11px] text-slate-400">
                        {s.period_start} &rarr; {s.period_end}
                      </td>
                      <td className="py-2 text-right font-mono font-bold">
                        {formatCents(s.gross_pay_cents)}
                      </td>
                      <td className="py-2 text-right font-mono text-rose-300">
                        {formatCents(taxes)}
                      </td>
                      <td className="py-2 text-right font-mono text-amber-300">
                        {formatCents(benefits)}
                      </td>
                      <td className="py-2 text-right font-mono text-emerald-300">
                        {formatCents(s.employer_match_cents)}
                      </td>
                      <td className="py-2 text-right font-mono font-bold text-emerald-400">
                        {formatCents(s.net_pay_cents)}
                      </td>
                      <td className="py-2 text-right">
                        <button
                          type="button"
                          onClick={() => void handlePrint(s)}
                          className={BTN_SKY}
                        >
                          <Printer className="w-3.5 h-3.5" />
                          Print / PDF
                        </button>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};

// ═══════════════════════════════════════════════════════════════════════════
// Tab 6: Weekly Timesheet (Mon–Sun Matrix Grid)
// ═══════════════════════════════════════════════════════════════════════════

const DAY_KEYS = [
  "mon_hours",
  "tue_hours",
  "wed_hours",
  "thu_hours",
  "fri_hours",
  "sat_hours",
  "sun_hours",
] as const;
const DAY_LABELS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

function makeBlankRow(rateCents = 0): WeeklyTimesheetRowInput {
  return {
    id: null,
    customer_id: null,
    service_item_id: null,
    description: "",
    hourly_rate_cents: rateCents,
    is_billable: true,
    mon_hours: 0,
    tue_hours: 0,
    wed_hours: 0,
    thu_hours: 0,
    fri_hours: 0,
    sat_hours: 0,
    sun_hours: 0,
  };
}

const WeeklyTimesheetTab: React.FC<{
  employees: Employee[];
  customers: Customer[];
  items: CatalogItem[];
  onDataChanged: () => Promise<void>;
  onOk: (msg: string) => void;
  onErr: (err: unknown) => void;
}> = ({ employees, customers, items, onDataChanged, onOk, onErr }) => {
  const [employeeId, setEmployeeId] = useState<string>("");
  const [weekStart, setWeekStart] = useState<string>(() =>
    getMondayOfDate(todayIsoDate())
  );
  const [report, setReport] = useState<WeeklyTimesheetReport | null>(null);
  const [rows, setRows] = useState<WeeklyTimesheetRowInput[]>([]);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!employeeId && employees.length > 0) setEmployeeId(employees[0].id);
  }, [employees, employeeId]);

  const loadTimesheet = useCallback(async () => {
    if (!employeeId || !weekStart) return;
    setBusy(true);
    try {
      const rep = await ledgerApi.getWeeklyTimesheet(employeeId, weekStart);
      setReport(rep);
      setRows(
        rep.rows.length > 0
          ? rep.rows.map((r) => ({
              id: r.id,
              customer_id: r.customer_id,
              service_item_id: r.service_item_id,
              description: r.description,
              hourly_rate_cents: r.hourly_rate_cents,
              is_billable: r.is_billable,
              mon_hours: r.mon_hours,
              tue_hours: r.tue_hours,
              wed_hours: r.wed_hours,
              thu_hours: r.thu_hours,
              fri_hours: r.fri_hours,
              sat_hours: r.sat_hours,
              sun_hours: r.sun_hours,
            }))
          : [makeBlankRow(employees.find((e) => e.id === employeeId)?.hourly_rate_cents ?? 0)]
      );
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  }, [employeeId, weekStart, employees, onErr]);

  useEffect(() => {
    void loadTimesheet();
  }, [loadTimesheet]);

  const liveTotals = useMemo(() => {
    const daily = [0, 0, 0, 0, 0, 0, 0];
    let total = 0;
    let billable = 0;
    let billableCents = 0;
    for (const r of rows) {
      let rowSum = 0;
      DAY_KEYS.forEach((k, i) => {
        const h = Number(r[k]) || 0;
        daily[i] += h;
        rowSum += h;
      });
      total += rowSum;
      if (r.is_billable) {
        billable += rowSum;
        billableCents += Math.round(rowSum * (r.hourly_rate_cents || 0));
      }
    }
    const regular = Math.min(40, total);
    const overtime = Math.max(0, total - 40);
    return {
      daily,
      total,
      billable,
      nonBillable: total - billable,
      regular,
      overtime,
      billableCents,
    };
  }, [rows]);

  const isApproved = report?.status === "APPROVED";

  const handleSave = async () => {
    if (!employeeId) return;
    setBusy(true);
    try {
      const saved = await ledgerApi.saveWeeklyTimesheetRows(
        employeeId,
        weekStart,
        rows
      );
      setReport(saved);
      onOk(`Saved weekly timesheet (${saved.total_hours.toFixed(2)} hrs).`);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const handleApproveAndSync = async () => {
    if (!employeeId) return;
    setBusy(true);
    try {
      // Save latest edits first so nothing typed inline is lost.
      await ledgerApi.saveWeeklyTimesheetRows(employeeId, weekStart, rows);
      const res = await ledgerApi.approveAndSyncWeeklyTimesheet(
        employeeId,
        weekStart
      );
      await loadTimesheet();
      await onDataChanged();
      onOk(
        `Approved & synced ${res.synced_entry_count} time entry(ies) (${res.regular_hours.toFixed(
          2
        )}h reg / ${res.overtime_hours.toFixed(2)}h OT).`
      );
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const updateRow = (idx: number, patch: Partial<WeeklyTimesheetRowInput>) => {
    setRows((prev) => prev.map((r, i) => (i === idx ? { ...r, ...patch } : r)));
  };

  return (
    <div className="space-y-4">
      {/* Toolbar */}
      <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 flex flex-wrap items-end justify-between gap-3">
        <div className="flex flex-wrap items-end gap-3">
          <div className="min-w-[200px]">
            <label className="block text-[11px] text-slate-400 mb-1">Employee</label>
            <select
              value={employeeId}
              onChange={(e) => setEmployeeId(e.target.value)}
              className={SELECT_CLS}
            >
              {employees.map((e) => (
                <option key={e.id} value={e.id}>
                  {e.name}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Week Start (Mon)
            </label>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => setWeekStart((w) => addDaysIso(w, -7))}
                className={BTN_SECONDARY}
              >
                &larr;
              </button>
              <input
                type="date"
                value={weekStart}
                onChange={(e) => setWeekStart(getMondayOfDate(e.target.value))}
                className={INPUT_CLS}
              />
              <button
                type="button"
                onClick={() => setWeekStart((w) => addDaysIso(w, 7))}
                className={BTN_SECONDARY}
              >
                &rarr;
              </button>
            </div>
          </div>
          {report && (
            <span
              className={`rounded border px-2 py-1 text-[11px] font-bold uppercase ${statusBadgeClass(
                report.status
              )}`}
            >
              {report.status}
            </span>
          )}
        </div>
        <div className="flex flex-wrap gap-2">
          {!isApproved && (
            <>
              <button
                type="button"
                onClick={() =>
                  setRows((prev) => [
                    ...prev,
                    makeBlankRow(
                      employees.find((e) => e.id === employeeId)?.hourly_rate_cents ?? 0
                    ),
                  ])
                }
                className={BTN_SECONDARY}
              >
                <Plus className="w-3.5 h-3.5" />
                Add Row
              </button>
              <button
                type="button"
                onClick={() => void handleSave()}
                disabled={busy}
                className={BTN_SKY}
              >
                Save Grid
              </button>
              <button
                type="button"
                onClick={() => void handleApproveAndSync()}
                disabled={busy}
                className={BTN_PRIMARY}
              >
                <CheckCircle2 className="w-3.5 h-3.5" />
                Approve &amp; Sync to Time Entries
              </button>
            </>
          )}
        </div>
      </div>

      {/* Summary KPIs */}
      <div className="grid grid-cols-2 sm:grid-cols-5 gap-3">
        <div className="rounded-lg border border-slate-800 bg-slate-900 p-3">
          <div className="text-[10px] uppercase text-slate-400">Total Hours</div>
          <div className="text-lg font-mono font-bold text-slate-100">
            {liveTotals.total.toFixed(2)}h
          </div>
        </div>
        <div className="rounded-lg border border-slate-800 bg-slate-900 p-3">
          <div className="text-[10px] uppercase text-slate-400">Regular (&le;40h)</div>
          <div className="text-lg font-mono font-bold text-emerald-300">
            {liveTotals.regular.toFixed(2)}h
          </div>
        </div>
        <div className="rounded-lg border border-slate-800 bg-slate-900 p-3">
          <div className="text-[10px] uppercase text-slate-400">Overtime (&gt;40h)</div>
          <div
            className={`text-lg font-mono font-bold ${
              liveTotals.overtime > 0 ? "text-amber-300" : "text-slate-400"
            }`}
          >
            {liveTotals.overtime.toFixed(2)}h
          </div>
        </div>
        <div className="rounded-lg border border-slate-800 bg-slate-900 p-3">
          <div className="text-[10px] uppercase text-slate-400">Billable / Non-Bill</div>
          <div className="text-sm font-mono font-bold text-sky-300 mt-1">
            {liveTotals.billable.toFixed(1)}h / {liveTotals.nonBillable.toFixed(1)}h
          </div>
        </div>
        <div className="rounded-lg border border-slate-800 bg-slate-900 p-3">
          <div className="text-[10px] uppercase text-slate-400">Est. Billable</div>
          <div className="text-lg font-mono font-bold text-emerald-400">
            {formatCents(liveTotals.billableCents)}
          </div>
        </div>
      </div>

      {/* Mon-Sun Matrix Grid */}
      <div className="rounded-xl border border-slate-800 bg-slate-900 p-3 overflow-x-auto">
        <table className="w-full text-xs min-w-[920px]">
          <thead>
            <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
              <th className="text-left py-2 pr-2 w-40">Customer:Job</th>
              <th className="text-left py-2 pr-2 w-36">Service Item</th>
              <th className="text-left py-2 pr-2 w-36">Notes</th>
              <th className="text-right py-2 px-1 w-20">Rate ($)</th>
              {DAY_LABELS.map((dl, idx) => (
                <th key={dl} className="text-center py-2 px-1 w-14">
                  <div>{dl}</div>
                  <div className="text-[9px] font-mono text-slate-500">
                    {addDaysIso(weekStart, idx).slice(5)}
                  </div>
                </th>
              ))}
              <th className="text-center py-2 px-1 w-12">Bill?</th>
              <th className="text-right py-2 px-2 w-16">Total</th>
              <th className="w-8" />
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-800/70">
            {rows.map((r, idx) => {
              const rowTotal = DAY_KEYS.reduce(
                (acc, k) => acc + (Number(r[k]) || 0),
                0
              );
              return (
                <tr key={idx}>
                  <td className="py-1.5 pr-2">
                    <select
                      disabled={isApproved}
                      value={r.customer_id ?? ""}
                      onChange={(e) =>
                        updateRow(idx, { customer_id: e.target.value || null })
                      }
                      className="w-full rounded border border-slate-700 bg-slate-950 px-1.5 py-1 text-[11px] text-slate-100 disabled:opacity-60"
                    >
                      <option value="">(Internal / None)</option>
                      {customers.map((c) => (
                        <option key={c.id} value={c.id}>
                          {c.name}
                        </option>
                      ))}
                    </select>
                  </td>
                  <td className="py-1.5 pr-2">
                    <select
                      disabled={isApproved}
                      value={r.service_item_id ?? ""}
                      onChange={(e) => {
                        const it = items.find((i) => i.id === e.target.value);
                        updateRow(idx, {
                          service_item_id: e.target.value || null,
                          ...(it && it.sales_price_cents > 0 && !r.hourly_rate_cents
                            ? { hourly_rate_cents: it.sales_price_cents }
                            : {}),
                        });
                      }}
                      className="w-full rounded border border-slate-700 bg-slate-950 px-1.5 py-1 text-[11px] text-slate-100 disabled:opacity-60"
                    >
                      <option value="">(Service)</option>
                      {items.map((it) => (
                        <option key={it.id} value={it.id}>
                          {it.name}
                        </option>
                      ))}
                    </select>
                  </td>
                  <td className="py-1.5 pr-2">
                    <input
                      type="text"
                      disabled={isApproved}
                      value={r.description}
                      onChange={(e) =>
                        updateRow(idx, { description: e.target.value })
                      }
                      placeholder="Work performed..."
                      className="w-full rounded border border-slate-700 bg-slate-950 px-1.5 py-1 text-[11px] text-slate-100 disabled:opacity-60"
                    />
                  </td>
                  <td className="py-1.5 px-1">
                    <input
                      type="number"
                      step="0.01"
                      min="0"
                      disabled={isApproved}
                      value={((r.hourly_rate_cents || 0) / 100).toString()}
                      onChange={(e) =>
                        updateRow(idx, {
                          hourly_rate_cents: Math.round(
                            (Number(e.target.value) || 0) * 100
                          ),
                        })
                      }
                      className="w-full rounded border border-slate-700 bg-slate-950 px-1.5 py-1 text-right font-mono text-[11px] text-slate-100 disabled:opacity-60"
                    />
                  </td>
                  {DAY_KEYS.map((dk) => (
                    <td key={dk} className="py-1.5 px-0.5">
                      <input
                        type="number"
                        step="0.25"
                        min="0"
                        max="24"
                        disabled={isApproved}
                        value={r[dk] === 0 ? "" : String(r[dk])}
                        placeholder="0"
                        onChange={(e) =>
                          updateRow(idx, {
                            [dk]: Math.max(0, Number(e.target.value) || 0),
                          })
                        }
                        className="w-full rounded border border-slate-700 bg-slate-950 px-1 py-1 text-center font-mono text-[11px] text-slate-100 disabled:opacity-60"
                      />
                    </td>
                  ))}
                  <td className="py-1.5 text-center">
                    <input
                      type="checkbox"
                      disabled={isApproved}
                      checked={r.is_billable}
                      onChange={(e) =>
                        updateRow(idx, { is_billable: e.target.checked })
                      }
                      className="rounded border-slate-600"
                    />
                  </td>
                  <td className="py-1.5 px-2 text-right font-mono font-bold text-slate-100">
                    {rowTotal.toFixed(2)}
                  </td>
                  <td className="py-1.5 text-right">
                    {!isApproved && rows.length > 1 && (
                      <button
                        type="button"
                        onClick={() =>
                          setRows((prev) => prev.filter((_, i) => i !== idx))
                        }
                        className="text-slate-500 hover:text-rose-400 cursor-pointer"
                        title="Remove row"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
          <tfoot>
            <tr className="border-t-2 border-slate-700 bg-slate-950/60 font-mono text-xs font-bold">
              <td colSpan={4} className="py-2 pl-2 text-slate-400 font-sans uppercase text-[10px]">
                Daily Totals
              </td>
              {liveTotals.daily.map((dt, i) => (
                <td key={i} className="py-2 text-center text-sky-300">
                  {dt.toFixed(2)}
                </td>
              ))}
              <td />
              <td className="py-2 px-2 text-right text-emerald-400">
                {liveTotals.total.toFixed(2)}
              </td>
              <td />
            </tr>
          </tfoot>
        </table>
      </div>
    </div>
  );
};

// ═══════════════════════════════════════════════════════════════════════════
// Tab 7: Benefits & State Tax
// ═══════════════════════════════════════════════════════════════════════════

const BENEFIT_TYPES = [
  "401K",
  "ROTH_401K",
  "HEALTH_INSURANCE",
  "DENTAL",
  "VISION",
  "HSA",
  "FSA",
  "GARNISHMENT",
  "OTHER",
];

const BenefitsAndStateTaxTab: React.FC<{
  employees: Employee[];
  onOk: (msg: string) => void;
  onErr: (err: unknown) => void;
}> = ({ employees, onOk, onErr }) => {
  const [benefits, setBenefits] = useState<EmployeeBenefitDeduction[]>([]);
  const [states, setStates] = useState<StatePayrollTaxRate[]>([]);
  const [filterEmpId, setFilterEmpId] = useState<string>("");

  // Benefit form state
  const [editId, setEditId] = useState<string | null>(null);
  const [empId, setEmpId] = useState<string>("");
  const [name, setName] = useState<string>("");
  const [benefitType, setBenefitType] = useState<string>("401K");
  const [calcMode, setCalcMode] = useState<string>("PERCENT_GROSS");
  const [amountDollars, setAmountDollars] = useState<string>("0");
  const [ratePct, setRatePct] = useState<string>("5");
  const [isPreTax, setIsPreTax] = useState<boolean>(true);
  const [matchPct, setMatchPct] = useState<string>("50");
  const [matchCapPct, setMatchCapPct] = useState<string>("6");
  const [annualCapDollars, setAnnualCapDollars] = useState<string>("23500");
  const [ytdDedDollars, setYtdDedDollars] = useState<string>("0");
  const [isActive, setIsActive] = useState<boolean>(true);
  const [notes, setNotes] = useState<string>("");

  // Preview Calculator
  const [calcEmpId, setCalcEmpId] = useState<string>("");
  const [calcGrossDollars, setCalcGrossDollars] = useState<string>("3000");
  const [calcStateCode, setCalcStateCode] = useState<string>("CA");
  const [calcResult, setCalcResult] = useState<BenefitsAndStateTaxResult | null>(null);

  // Editable state row
  const [editState, setEditState] = useState<StatePayrollTaxRate | null>(null);
  const [busy, setBusy] = useState(false);

  const loadAll = useCallback(async () => {
    try {
      const [b, s] = await Promise.all([
        ledgerApi.listEmployeeBenefits(filterEmpId || null),
        ledgerApi.listStatePayrollTaxRates(),
      ]);
      setBenefits(b);
      setStates(s);
    } catch (err) {
      onErr(err);
    }
  }, [filterEmpId, onErr]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  useEffect(() => {
    if (!empId && employees.length > 0) setEmpId(employees[0].id);
    if (!calcEmpId && employees.length > 0) setCalcEmpId(employees[0].id);
  }, [employees, empId, calcEmpId]);

  const resetForm = () => {
    setEditId(null);
    setName("");
    setBenefitType("401K");
    setCalcMode("PERCENT_GROSS");
    setAmountDollars("0");
    setRatePct("5");
    setIsPreTax(true);
    setMatchPct("50");
    setMatchCapPct("6");
    setAnnualCapDollars("23500");
    setYtdDedDollars("0");
    setIsActive(true);
    setNotes("");
  };

  const handleSaveBenefit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!empId || !name.trim()) {
      onErr("Select an employee and enter a benefit name.");
      return;
    }
    setBusy(true);
    try {
      await ledgerApi.upsertEmployeeBenefit({
        id: editId,
        employee_id: empId,
        name: name.trim(),
        benefit_type: benefitType,
        calc_mode: calcMode,
        amount_cents: parseDollarsToCents(amountDollars || "0"),
        rate_bps: Math.round((Number(ratePct) || 0) * 100),
        is_pre_tax: isPreTax,
        employer_match_bps: Math.round((Number(matchPct) || 0) * 100),
        employer_match_cap_bps: Math.round((Number(matchCapPct) || 0) * 100),
        annual_cap_cents: parseDollarsToCents(annualCapDollars || "0"),
        ytd_deducted_cents: parseDollarsToCents(ytdDedDollars || "0"),
        is_active: isActive,
        notes: notes.trim(),
      });
      resetForm();
      await loadAll();
      onOk("Saved employee benefit / deduction rule.");
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteBenefit = async (id: string) => {
    try {
      await ledgerApi.deleteEmployeeBenefit(id);
      await loadAll();
      onOk("Deleted benefit rule.");
    } catch (err) {
      onErr(err);
    }
  };

  const handleEditBenefit = (b: EmployeeBenefitDeduction) => {
    setEditId(b.id);
    setEmpId(b.employee_id);
    setName(b.name);
    setBenefitType(b.benefit_type);
    setCalcMode(b.calc_mode);
    setAmountDollars((b.amount_cents / 100).toFixed(2));
    setRatePct((b.rate_bps / 100).toFixed(2));
    setIsPreTax(b.is_pre_tax);
    setMatchPct((b.employer_match_bps / 100).toFixed(2));
    setMatchCapPct((b.employer_match_cap_bps / 100).toFixed(2));
    setAnnualCapDollars((b.annual_cap_cents / 100).toFixed(2));
    setYtdDedDollars((b.ytd_deducted_cents / 100).toFixed(2));
    setIsActive(b.is_active);
    setNotes(b.notes);
  };

  const handleCalcPreview = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!calcEmpId) return;
    setBusy(true);
    try {
      const res = await ledgerApi.calculatePayrollBenefitsAndStateTax(
        calcEmpId,
        parseDollarsToCents(calcGrossDollars || "0"),
        calcStateCode
      );
      setCalcResult(res);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const handleSaveStateRate = async () => {
    if (!editState) return;
    setBusy(true);
    try {
      await ledgerApi.upsertStatePayrollTaxRate({
        state_code: editState.state_code,
        state_name: editState.state_name,
        income_tax_bps: editState.income_tax_bps,
        sdi_rate_bps: editState.sdi_rate_bps,
        sdi_wage_cap_cents: editState.sdi_wage_cap_cents,
        pfml_employee_bps: editState.pfml_employee_bps,
        pfml_employer_bps: editState.pfml_employer_bps,
        suta_rate_bps: editState.suta_rate_bps,
        suta_wage_cap_cents: editState.suta_wage_cap_cents,
        has_state_income_tax: editState.has_state_income_tax,
      });
      setEditState(null);
      await loadAll();
      onOk(`Updated state payroll tax rates for ${editState.state_code}.`);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        {/* Benefit Rule Form */}
        <form
          onSubmit={handleSaveBenefit}
          className="lg:col-span-7 rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2.5"
        >
          <div className="flex items-center justify-between">
            <div className="text-xs font-bold uppercase tracking-wider text-emerald-400">
              {editId ? "Edit Benefit / Deduction Rule" : "Add Benefit / Deduction Rule"}
            </div>
            {editId && (
              <button
                type="button"
                onClick={resetForm}
                className="text-[11px] text-slate-400 hover:text-white cursor-pointer"
              >
                Cancel Edit
              </button>
            )}
          </div>
          <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">Employee</label>
              <select
                value={empId}
                onChange={(e) => setEmpId(e.target.value)}
                className={SELECT_CLS}
              >
                {employees.map((e) => (
                  <option key={e.id} value={e.id}>
                    {e.name}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">Rule Name</label>
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="Traditional 401(k)"
                className={INPUT_CLS}
                required
              />
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">Type</label>
              <select
                value={benefitType}
                onChange={(e) => setBenefitType(e.target.value)}
                className={SELECT_CLS}
              >
                {BENEFIT_TYPES.map((t) => (
                  <option key={t} value={t}>
                    {t}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">Calc Mode</label>
              <select
                value={calcMode}
                onChange={(e) => setCalcMode(e.target.value)}
                className={SELECT_CLS}
              >
                <option value="PERCENT_GROSS">% of Gross</option>
                <option value="FIXED_CENTS">Fixed Dollar ($)</option>
              </select>
            </div>
            {calcMode === "PERCENT_GROSS" ? (
              <div>
                <label className="block text-[10px] text-slate-400 mb-0.5">Rate (%)</label>
                <input
                  type="number"
                  step="0.01"
                  value={ratePct}
                  onChange={(e) => setRatePct(e.target.value)}
                  className={INPUT_CLS}
                />
              </div>
            ) : (
              <div>
                <label className="block text-[10px] text-slate-400 mb-0.5">Amount ($)</label>
                <input
                  type="text"
                  value={amountDollars}
                  onChange={(e) => setAmountDollars(e.target.value)}
                  className={INPUT_CLS}
                />
              </div>
            )}
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">
                Annual Cap ($)
              </label>
              <input
                type="text"
                value={annualCapDollars}
                onChange={(e) => setAnnualCapDollars(e.target.value)}
                className={INPUT_CLS}
              />
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">
                Employer Match (%)
              </label>
              <input
                type="number"
                step="0.1"
                value={matchPct}
                onChange={(e) => setMatchPct(e.target.value)}
                className={INPUT_CLS}
              />
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">
                Match Cap (% Gross)
              </label>
              <input
                type="number"
                step="0.1"
                value={matchCapPct}
                onChange={(e) => setMatchCapPct(e.target.value)}
                className={INPUT_CLS}
              />
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">
                YTD Deducted ($)
              </label>
              <input
                type="text"
                value={ytdDedDollars}
                onChange={(e) => setYtdDedDollars(e.target.value)}
                className={INPUT_CLS}
              />
            </div>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
            <div className="flex items-center gap-4 text-xs">
              <label className="inline-flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={isPreTax}
                  onChange={(e) => setIsPreTax(e.target.checked)}
                />
                Pre-Tax
              </label>
              <label className="inline-flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={isActive}
                  onChange={(e) => setIsActive(e.target.checked)}
                />
                Active
              </label>
            </div>
            <button type="submit" disabled={busy} className={BTN_PRIMARY}>
              {editId ? "Update Rule" : "Add Rule"}
            </button>
          </div>
        </form>

        {/* Live Preview Calculator */}
        <form
          onSubmit={handleCalcPreview}
          className="lg:col-span-5 rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2.5"
        >
          <div className="text-xs font-bold uppercase tracking-wider text-sky-400">
            Live Benefits &amp; State Tax Calculator
          </div>
          <div className="grid grid-cols-3 gap-2">
            <select
              value={calcEmpId}
              onChange={(e) => setCalcEmpId(e.target.value)}
              className={SELECT_CLS}
            >
              {employees.map((e) => (
                <option key={e.id} value={e.id}>
                  {e.name}
                </option>
              ))}
            </select>
            <input
              type="text"
              value={calcGrossDollars}
              onChange={(e) => setCalcGrossDollars(e.target.value)}
              placeholder="Gross $"
              className={INPUT_CLS}
            />
            <select
              value={calcStateCode}
              onChange={(e) => setCalcStateCode(e.target.value)}
              className={SELECT_CLS}
            >
              {states.map((st) => (
                <option key={st.state_code} value={st.state_code}>
                  {st.state_code} ({(st.income_tax_bps / 100).toFixed(2)}%)
                </option>
              ))}
            </select>
          </div>
          <button type="submit" disabled={busy} className={BTN_SKY}>
            Calculate Preview
          </button>

          {calcResult && (
            <div className="rounded-lg border border-slate-800 bg-slate-950 p-3 text-xs space-y-1 font-mono">
              <div className="flex justify-between">
                <span className="text-slate-400 font-sans">Gross Pay</span>
                <span className="font-bold">{formatCents(calcResult.gross_cents)}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-400 font-sans">Pre-Tax Deductions</span>
                <span className="text-amber-300">
                  -{formatCents(calcResult.pre_tax_deductions_cents)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-400 font-sans">Post-Tax / Garnishments</span>
                <span className="text-amber-300">
                  -{formatCents(calcResult.post_tax_deductions_cents + calcResult.garnishments_cents)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-400 font-sans">
                  State Taxes ({calcResult.state_code}: SIT + SDI + PFML)
                </span>
                <span className="text-rose-300">
                  -{formatCents(calcResult.total_state_employee_tax_cents)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-400 font-sans">Employer 401(k) Match</span>
                <span className="text-emerald-300">
                  +{formatCents(calcResult.employer_match_cents)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-400 font-sans">Employer SUTA + PFML</span>
                <span className="text-slate-300">
                  {formatCents(calcResult.total_state_employer_tax_cents)}
                </span>
              </div>
              <div className="flex justify-between border-t border-slate-800 pt-1.5 text-sm font-bold text-emerald-400">
                <span className="font-sans">Est. Net (Pre-Fed/FICA)</span>
                <span>
                  {formatCents(calcResult.estimated_net_after_benefits_and_state_cents)}
                </span>
              </div>
            </div>
          )}
        </form>
      </div>

      {/* Benefits Table */}
      <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-bold text-slate-100">
            Active &amp; Configured Benefit Rules ({benefits.length})
          </h3>
          <select
            value={filterEmpId}
            onChange={(e) => setFilterEmpId(e.target.value)}
            className="rounded-md border border-slate-700 bg-slate-950 px-2 py-1 text-xs text-slate-100"
          >
            <option value="">All Employees</option>
            {employees.map((e) => (
              <option key={e.id} value={e.id}>
                {e.name}
              </option>
            ))}
          </select>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
                <th className="text-left py-2">Employee</th>
                <th className="text-left py-2">Rule / Type</th>
                <th className="text-left py-2">Formula</th>
                <th className="text-center py-2">Tax</th>
                <th className="text-right py-2">Match</th>
                <th className="text-right py-2">YTD / Cap</th>
                <th className="text-right py-2">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {benefits.length === 0 ? (
                <tr>
                  <td colSpan={7} className="py-5 text-center text-slate-500">
                    No benefit or deduction rules configured yet.
                  </td>
                </tr>
              ) : (
                benefits.map((b) => (
                  <tr key={b.id} className="hover:bg-slate-800/30">
                    <td className="py-2 text-slate-200">{b.employee_name}</td>
                    <td className="py-2">
                      <div className="font-semibold text-slate-100">{b.name}</div>
                      <div className="text-[10px] font-mono text-slate-400">
                        {b.benefit_type}
                        {!b.is_active ? " • INACTIVE" : ""}
                      </div>
                    </td>
                    <td className="py-2 font-mono text-sky-300">
                      {b.calc_mode === "PERCENT_GROSS"
                        ? `${(b.rate_bps / 100).toFixed(2)}% of Gross`
                        : formatCents(b.amount_cents)}
                    </td>
                    <td className="py-2 text-center">
                      <span
                        className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold ${
                          b.is_pre_tax
                            ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-300"
                            : "border-slate-600 bg-slate-800 text-slate-300"
                        }`}
                      >
                        {b.is_pre_tax ? "PRE-TAX" : "POST-TAX"}
                      </span>
                    </td>
                    <td className="py-2 text-right font-mono text-emerald-300">
                      {b.employer_match_bps > 0
                        ? `${(b.employer_match_bps / 100).toFixed(0)}% (cap ${(
                            b.employer_match_cap_bps / 100
                          ).toFixed(1)}%)`
                        : "—"}
                    </td>
                    <td className="py-2 text-right font-mono text-slate-300">
                      {formatCents(b.ytd_deducted_cents)} /{" "}
                      {b.annual_cap_cents > 0 ? formatCents(b.annual_cap_cents) : "∞"}
                    </td>
                    <td className="py-2 text-right space-x-1.5">
                      <button
                        type="button"
                        onClick={() => handleEditBenefit(b)}
                        className="rounded border border-slate-700 bg-slate-800 hover:bg-slate-700 px-2 py-0.5 text-[11px] cursor-pointer"
                      >
                        Edit
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleDeleteBenefit(b.id)}
                        className={BTN_DANGER}
                      >
                        Delete
                      </button>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>

      {/* Editable 12-State Payroll Tax Table */}
      <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-bold text-slate-100">
            State Payroll Tax Rates ({states.length} States)
          </h3>
          {editState && (
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => void handleSaveStateRate()}
                disabled={busy}
                className={BTN_PRIMARY}
              >
                Save {editState.state_code}
              </button>
              <button
                type="button"
                onClick={() => setEditState(null)}
                className={BTN_SECONDARY}
              >
                Cancel
              </button>
            </div>
          )}
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
                <th className="text-left py-2">State</th>
                <th className="text-right py-2">Income Tax %</th>
                <th className="text-right py-2">SDI %</th>
                <th className="text-right py-2">PFML Emp %</th>
                <th className="text-right py-2">PFML Er %</th>
                <th className="text-right py-2">SUTA %</th>
                <th className="text-right py-2">SUTA Cap</th>
                <th className="text-right py-2">Edit</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {states.map((st) => {
                const isEditing = editState?.state_code === st.state_code;
                const row = isEditing && editState ? editState : st;
                return (
                  <tr key={st.state_code} className="hover:bg-slate-800/30">
                    <td className="py-1.5 font-semibold text-slate-100">
                      <span className="font-mono text-sky-300 mr-1.5">
                        {st.state_code}
                      </span>
                      {st.state_name}
                    </td>
                    <td className="py-1.5 text-right font-mono">
                      {isEditing ? (
                        <input
                          type="number"
                          step="0.01"
                          value={(row.income_tax_bps / 100).toString()}
                          onChange={(e) =>
                            setEditState({
                              ...row,
                              income_tax_bps: Math.round(
                                (Number(e.target.value) || 0) * 100
                              ),
                              has_state_income_tax: (Number(e.target.value) || 0) > 0,
                            })
                          }
                          className="w-16 rounded border border-slate-600 bg-slate-950 px-1 py-0.5 text-right"
                        />
                      ) : (
                        `${(st.income_tax_bps / 100).toFixed(2)}%`
                      )}
                    </td>
                    <td className="py-1.5 text-right font-mono">
                      {isEditing ? (
                        <input
                          type="number"
                          step="0.01"
                          value={(row.sdi_rate_bps / 100).toString()}
                          onChange={(e) =>
                            setEditState({
                              ...row,
                              sdi_rate_bps: Math.round(
                                (Number(e.target.value) || 0) * 100
                              ),
                            })
                          }
                          className="w-16 rounded border border-slate-600 bg-slate-950 px-1 py-0.5 text-right"
                        />
                      ) : (
                        `${(st.sdi_rate_bps / 100).toFixed(2)}%`
                      )}
                    </td>
                    <td className="py-1.5 text-right font-mono">
                      {isEditing ? (
                        <input
                          type="number"
                          step="0.01"
                          value={(row.pfml_employee_bps / 100).toString()}
                          onChange={(e) =>
                            setEditState({
                              ...row,
                              pfml_employee_bps: Math.round(
                                (Number(e.target.value) || 0) * 100
                              ),
                            })
                          }
                          className="w-16 rounded border border-slate-600 bg-slate-950 px-1 py-0.5 text-right"
                        />
                      ) : (
                        `${(st.pfml_employee_bps / 100).toFixed(2)}%`
                      )}
                    </td>
                    <td className="py-1.5 text-right font-mono">
                      {isEditing ? (
                        <input
                          type="number"
                          step="0.01"
                          value={(row.pfml_employer_bps / 100).toString()}
                          onChange={(e) =>
                            setEditState({
                              ...row,
                              pfml_employer_bps: Math.round(
                                (Number(e.target.value) || 0) * 100
                              ),
                            })
                          }
                          className="w-16 rounded border border-slate-600 bg-slate-950 px-1 py-0.5 text-right"
                        />
                      ) : (
                        `${(st.pfml_employer_bps / 100).toFixed(2)}%`
                      )}
                    </td>
                    <td className="py-1.5 text-right font-mono">
                      {isEditing ? (
                        <input
                          type="number"
                          step="0.01"
                          value={(row.suta_rate_bps / 100).toString()}
                          onChange={(e) =>
                            setEditState({
                              ...row,
                              suta_rate_bps: Math.round(
                                (Number(e.target.value) || 0) * 100
                              ),
                            })
                          }
                          className="w-16 rounded border border-slate-600 bg-slate-950 px-1 py-0.5 text-right"
                        />
                      ) : (
                        `${(st.suta_rate_bps / 100).toFixed(2)}%`
                      )}
                    </td>
                    <td className="py-1.5 text-right font-mono text-slate-400">
                      {formatCents(st.suta_wage_cap_cents)}
                    </td>
                    <td className="py-1.5 text-right">
                      {!isEditing && (
                        <button
                          type="button"
                          onClick={() => setEditState({ ...st })}
                          className="rounded border border-slate-700 bg-slate-800 hover:bg-slate-700 px-2 py-0.5 text-[11px] cursor-pointer"
                        >
                          Edit
                        </button>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};

// ═══════════════════════════════════════════════════════════════════════════
// Tab 8: Workers' Comp
// ═══════════════════════════════════════════════════════════════════════════

const WorkersCompTab: React.FC<{
  employees: Employee[];
  onOk: (msg: string) => void;
  onErr: (err: unknown) => void;
}> = ({ employees, onOk, onErr }) => {
  const [classes, setClasses] = useState<WorkersCompClass[]>([]);
  const [report, setReport] = useState<WorkersCompReport | null>(null);

  const [classCode, setClassCode] = useState<string>("");
  const [description, setDescription] = useState<string>("");
  const [ratePer100Dollars, setRatePer100Dollars] = useState<string>("1.25");
  const [expModPct, setExpModPct] = useState<string>("100");
  const [isActive, setIsActive] = useState<boolean>(true);

  const [assignEmpId, setAssignEmpId] = useState<string>("");
  const [assignClassCode, setAssignClassCode] = useState<string>("");

  const [startDate, setStartDate] = useState<string>(
    () => `${todayIsoDate().slice(0, 4)}-01-01`
  );
  const [endDate, setEndDate] = useState<string>(todayIsoDate);
  const [busy, setBusy] = useState(false);

  const loadClassesAndReport = useCallback(async () => {
    try {
      const [cls, rep] = await Promise.all([
        ledgerApi.listWorkersCompClasses(),
        ledgerApi.getWorkersCompReport(startDate, endDate),
      ]);
      setClasses(cls);
      setReport(rep);
    } catch (err) {
      onErr(err);
    }
  }, [startDate, endDate, onErr]);

  useEffect(() => {
    void loadClassesAndReport();
  }, [loadClassesAndReport]);

  useEffect(() => {
    if (!assignEmpId && employees.length > 0) setAssignEmpId(employees[0].id);
  }, [employees, assignEmpId]);

  useEffect(() => {
    if (!assignClassCode && classes.length > 0) {
      setAssignClassCode(classes[0].class_code);
    }
  }, [classes, assignClassCode]);

  const handleSaveClass = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!classCode.trim()) {
      onErr("Enter a workers' comp class code.");
      return;
    }
    setBusy(true);
    try {
      await ledgerApi.upsertWorkersCompClass({
        class_code: classCode.trim().toUpperCase(),
        description: description.trim(),
        rate_per_100_cents: parseDollarsToCents(ratePer100Dollars || "0"),
        experience_mod_bps: Math.round((Number(expModPct) || 100) * 100),
        is_active: isActive,
      });
      setClassCode("");
      setDescription("");
      await loadClassesAndReport();
      onOk("Saved workers' comp class code.");
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  const handleAssign = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!assignEmpId || !assignClassCode) {
      onErr("Select both an employee and a class code.");
      return;
    }
    setBusy(true);
    try {
      await ledgerApi.assignEmployeeWorkersComp(assignEmpId, assignClassCode);
      await loadClassesAndReport();
      onOk(`Assigned class code ${assignClassCode} to employee.`);
    } catch (err) {
      onErr(err);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Upsert Class Code */}
        <form
          onSubmit={handleSaveClass}
          className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2.5"
        >
          <div className="text-xs font-bold uppercase tracking-wider text-sky-400">
            Add / Update Workers&apos; Comp Class Code
          </div>
          <div className="grid grid-cols-2 gap-2.5">
            <input
              type="text"
              value={classCode}
              onChange={(e) => setClassCode(e.target.value)}
              placeholder="Class Code (e.g. 8810)"
              className={INPUT_CLS}
              required
            />
            <input
              type="text"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Clerical Office Employees"
              className={INPUT_CLS}
            />
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">
                Rate per $100 ($)
              </label>
              <input
                type="text"
                value={ratePer100Dollars}
                onChange={(e) => setRatePer100Dollars(e.target.value)}
                className={INPUT_CLS}
              />
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">
                Experience Mod (%)
              </label>
              <input
                type="number"
                step="0.1"
                value={expModPct}
                onChange={(e) => setExpModPct(e.target.value)}
                className={INPUT_CLS}
              />
            </div>
          </div>
          <div className="flex items-center justify-between pt-1">
            <label className="inline-flex items-center gap-1.5 text-xs cursor-pointer">
              <input
                type="checkbox"
                checked={isActive}
                onChange={(e) => setIsActive(e.target.checked)}
              />
              Active
            </label>
            <button type="submit" disabled={busy} className={BTN_PRIMARY}>
              Save Class Code
            </button>
          </div>
        </form>

        {/* Assign Employee */}
        <form
          onSubmit={handleAssign}
          className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-2.5"
        >
          <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-emerald-400">
            <Users className="w-4 h-4" />
            Assign Employee to Class Code
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            <select
              value={assignEmpId}
              onChange={(e) => setAssignEmpId(e.target.value)}
              className={SELECT_CLS}
            >
              {employees.map((e) => (
                <option key={e.id} value={e.id}>
                  {e.name}
                </option>
              ))}
            </select>
            <select
              value={assignClassCode}
              onChange={(e) => setAssignClassCode(e.target.value)}
              className={SELECT_CLS}
            >
              {classes.map((c) => (
                <option key={c.class_code} value={c.class_code}>
                  {c.class_code} — {c.description} ({formatCents(c.rate_per_100_cents)}/$100)
                </option>
              ))}
            </select>
          </div>
          <button type="submit" disabled={busy} className={BTN_SKY}>
            Assign Class Code
          </button>

          <div className="border-t border-slate-800 pt-2.5 text-[11px] text-slate-400">
            Configured Classes: {classes.length}
          </div>
        </form>
      </div>

      {/* Period Report */}
      <div className="rounded-xl border border-slate-800 bg-slate-900 p-4 space-y-3">
        <div className="flex flex-wrap items-end justify-between gap-3">
          <div>
            <h3 className="text-sm font-bold text-slate-100">
              Workers&apos; Comp Period Premium Report
            </h3>
            {report && (
              <div className="text-xs text-slate-400 font-mono mt-0.5">
                Total Payroll: <strong className="text-slate-100">{formatCents(report.total_payroll_cents)}</strong>{" "}
                &bull; Estimated Premium:{" "}
                <strong className="text-emerald-400">{formatCents(report.total_premium_cents)}</strong>
              </div>
            )}
          </div>
          <div className="flex items-end gap-2">
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">Start</label>
              <input
                type="date"
                value={startDate}
                onChange={(e) => setStartDate(e.target.value)}
                className={INPUT_CLS}
              />
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">End</label>
              <input
                type="date"
                value={endDate}
                onChange={(e) => setEndDate(e.target.value)}
                className={INPUT_CLS}
              />
            </div>
            <button
              type="button"
              onClick={() => void loadClassesAndReport()}
              disabled={busy}
              className={BTN_SECONDARY}
            >
              Run Report
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          {/* Class Summary */}
          <div className="overflow-x-auto">
            <div className="text-[10px] font-bold uppercase text-sky-400 mb-1.5">
              Summary by Class Code
            </div>
            <table className="w-full text-xs">
              <thead>
                <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
                  <th className="text-left py-1.5">Class</th>
                  <th className="text-right py-1.5">Rate/$100</th>
                  <th className="text-right py-1.5">Mod</th>
                  <th className="text-right py-1.5">Payroll</th>
                  <th className="text-right py-1.5">Premium</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {!report || report.class_rows.length === 0 ? (
                  <tr>
                    <td colSpan={5} className="py-4 text-center text-slate-500">
                      No class code payroll in this period.
                    </td>
                  </tr>
                ) : (
                  report.class_rows.map((cr) => (
                    <tr key={cr.class_code}>
                      <td className="py-1.5">
                        <span className="font-mono font-bold text-sky-300">
                          {cr.class_code}
                        </span>
                        <div className="text-[10px] text-slate-400">
                          {cr.description} ({cr.employee_count} emp)
                        </div>
                      </td>
                      <td className="py-1.5 text-right font-mono">
                        {formatCents(cr.rate_per_100_cents)}
                      </td>
                      <td className="py-1.5 text-right font-mono text-slate-400">
                        {(cr.experience_mod_bps / 10000).toFixed(2)}x
                      </td>
                      <td className="py-1.5 text-right font-mono">
                        {formatCents(cr.total_payroll_cents)}
                      </td>
                      <td className="py-1.5 text-right font-mono font-bold text-emerald-400">
                        {formatCents(cr.estimated_premium_cents)}
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>

          {/* Employee Breakdown */}
          <div className="overflow-x-auto">
            <div className="text-[10px] font-bold uppercase text-emerald-400 mb-1.5">
              Employee Breakdown
            </div>
            <table className="w-full text-xs">
              <thead>
                <tr className="border-b border-slate-800 text-[10px] uppercase text-slate-400">
                  <th className="text-left py-1.5">Employee</th>
                  <th className="text-left py-1.5">Class</th>
                  <th className="text-right py-1.5">Gross Payroll</th>
                  <th className="text-right py-1.5">Premium</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {!report || report.employee_rows.length === 0 ? (
                  <tr>
                    <td colSpan={4} className="py-4 text-center text-slate-500">
                      No employee workers&apos; comp records in this period.
                    </td>
                  </tr>
                ) : (
                  report.employee_rows.map((er) => (
                    <tr key={`${er.employee_id}-${er.class_code}`}>
                      <td className="py-1.5 text-slate-100">{er.employee_name}</td>
                      <td className="py-1.5 font-mono text-sky-300">{er.class_code}</td>
                      <td className="py-1.5 text-right font-mono">
                        {formatCents(er.gross_payroll_cents)}
                      </td>
                      <td className="py-1.5 text-right font-mono font-bold text-emerald-400">
                        {formatCents(er.premium_cents)}
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>
  );
};
