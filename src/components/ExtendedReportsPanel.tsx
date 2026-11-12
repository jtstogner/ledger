import React, { useEffect, useState } from "react";
import {
  AlertTriangle,
  Bookmark,
  BookmarkPlus,
  Calendar,
  FileText,
  Package,
  ShieldAlert,
  Trash2,
} from "lucide-react";
import {
  AccountingBasis,
  AuditTrailReport,
  InventoryStockStatusReport,
  MemorizedReport,
  OpenInvoicesReport,
  PeriodGranularity,
  ProfitAndLossByPeriodReport,
  ReportEngine,
  SalesBreakdownReport,
  TransactionListReport,
  UnbilledJobCostsReport,
  UnpaidBillsReport,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

export type ExtendedReportTab =
  | "PNL_PERIOD"
  | "SALES_CUSTOMER"
  | "SALES_ITEM"
  | "OPEN_INVOICES"
  | "UNPAID_BILLS"
  | "STOCK_STATUS"
  | "UNBILLED_COSTS"
  | "TX_LIST"
  | "AUDIT_TRAIL"
  | "MEMORIZED";

interface ExtendedReportsPanelProps {
  activeTab: ExtendedReportTab;
  startDate: string;
  endDate: string;
  asOfDate: string;
  basis: AccountingBasis;
  engine: ReportEngine;
  search: string;
  onInspectJournalEntry: (entryId: string) => void;
  onApplyMemorizedReport: (mem: MemorizedReport) => void;
}

export const ExtendedReportsPanel: React.FC<ExtendedReportsPanelProps> = ({
  activeTab,
  startDate,
  endDate,
  asOfDate,
  basis,
  engine,
  search,
  onInspectJournalEntry,
  onApplyMemorizedReport,
}) => {
  const [granularity, setGranularity] = useState<PeriodGranularity>("Monthly");
  const [voidedOnly, setVoidedOnly] = useState(false);

  const [pnlPeriod, setPnlPeriod] =
    useState<ProfitAndLossByPeriodReport | null>(null);
  const [salesReport, setSalesReport] = useState<SalesBreakdownReport | null>(
    null
  );
  const [openInvoices, setOpenInvoices] = useState<OpenInvoicesReport | null>(
    null
  );
  const [unpaidBills, setUnpaidBills] = useState<UnpaidBillsReport | null>(
    null
  );
  const [stockStatus, setStockStatus] =
    useState<InventoryStockStatusReport | null>(null);
  const [unbilledCosts, setUnbilledCosts] =
    useState<UnbilledJobCostsReport | null>(null);
  const [txList, setTxList] = useState<TransactionListReport | null>(null);
  const [auditTrail, setAuditTrail] = useState<AuditTrailReport | null>(null);
  const [memorized, setMemorized] = useState<MemorizedReport[]>([]);

  // Save memorized report form
  const [memName, setMemName] = useState("");
  const [memGroup, setMemGroup] = useState("Month-End Close");
  const [memType, setMemType] = useState("PNL_PERIOD");
  const [memNotes, setMemNotes] = useState("");
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const loadTab = async () => {
    try {
      if (activeTab === "PNL_PERIOD") {
        setPnlPeriod(
          await ledgerApi.getProfitAndLossByPeriod(
            startDate,
            endDate,
            basis,
            granularity,
            engine
          )
        );
      } else if (activeTab === "SALES_CUSTOMER") {
        setSalesReport(
          await ledgerApi.getSalesBreakdownReport(
            "CUSTOMER",
            startDate,
            endDate,
            engine
          )
        );
      } else if (activeTab === "SALES_ITEM") {
        setSalesReport(
          await ledgerApi.getSalesBreakdownReport(
            "ITEM",
            startDate,
            endDate,
            engine
          )
        );
      } else if (activeTab === "OPEN_INVOICES") {
        setOpenInvoices(await ledgerApi.getOpenInvoicesReport(asOfDate));
      } else if (activeTab === "UNPAID_BILLS") {
        setUnpaidBills(await ledgerApi.getUnpaidBillsReport(asOfDate));
      } else if (activeTab === "STOCK_STATUS") {
        setStockStatus(
          await ledgerApi.getInventoryStockStatusReport(asOfDate)
        );
      } else if (activeTab === "UNBILLED_COSTS") {
        setUnbilledCosts(await ledgerApi.getUnbilledJobCostsReport(asOfDate));
      } else if (activeTab === "TX_LIST") {
        setTxList(
          await ledgerApi.getTransactionListReport(
            startDate,
            endDate,
            voidedOnly
          )
        );
      } else if (activeTab === "AUDIT_TRAIL") {
        setAuditTrail(
          await ledgerApi.getAuditTrailReport(startDate, endDate)
        );
      } else if (activeTab === "MEMORIZED") {
        setMemorized(await ledgerApi.listMemorizedReports());
      }
    } catch (e) {
      setStatusMsg(String(e));
    }
  };

  useEffect(() => {
    loadTab();
  }, [activeTab, startDate, endDate, asOfDate, basis, engine, granularity, voidedOnly]);

  const q = search.trim().toLowerCase();

  const handleSaveMemorized = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!memName.trim()) return;
    try {
      await ledgerApi.saveMemorizedReport({
        name: memName.trim(),
        group_name: memGroup.trim() || "General",
        report_type: memType,
        basis,
        engine,
        start_date: startDate,
        end_date: endDate,
        as_of_date: asOfDate,
        notes: memNotes.trim(),
      });
      setMemName("");
      setMemNotes("");
      setStatusMsg("Memorized report saved.");
      setMemorized(await ledgerApi.listMemorizedReports());
    } catch (err) {
      setStatusMsg(String(err));
    }
  };

  const handleDeleteMemorized = async (id: string) => {
    await ledgerApi.deleteMemorizedReport(id);
    setMemorized(await ledgerApi.listMemorizedReports());
  };

  return (
    <div className="space-y-4">
      {statusMsg && (
        <div className="px-4 py-2 rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-xs text-emerald-300 flex justify-between items-center">
          <span>{statusMsg}</span>
          <button
            type="button"
            onClick={() => setStatusMsg(null)}
            className="text-emerald-400 hover:underline cursor-pointer"
          >
            Dismiss
          </button>
        </div>
      )}

      {activeTab === "PNL_PERIOD" && pnlPeriod && (
        <div className="rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
          <div className="px-5 py-3.5 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="text-sm font-bold text-slate-100">
                Profit &amp; Loss by {pnlPeriod.granularity} ({pnlPeriod.basis})
              </h3>
              <p className="text-xs text-slate-400">
                {pnlPeriod.start_date} to {pnlPeriod.end_date} ·{" "}
                {pnlPeriod.execution_time_us} µs ({pnlPeriod.engine})
              </p>
            </div>
            <div className="inline-flex items-center p-1 rounded-lg bg-slate-950 border border-slate-800">
              {(["Monthly", "Quarterly"] as PeriodGranularity[]).map((g) => (
                <button
                  key={g}
                  type="button"
                  onClick={() => setGranularity(g)}
                  className={`px-3 py-1 rounded text-xs font-semibold cursor-pointer ${
                    granularity === g
                      ? "bg-emerald-500 text-slate-950"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  {g}
                </button>
              ))}
            </div>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-xs">
              <thead className="bg-slate-950 text-slate-400">
                <tr>
                  <th className="text-left px-4 py-2.5 font-semibold">
                    Account
                  </th>
                  {pnlPeriod.period_labels.map((lbl) => (
                    <th key={lbl} className="text-right px-3 py-2.5 font-semibold">
                      {lbl}
                    </th>
                  ))}
                  <th className="text-right px-4 py-2.5 font-bold text-slate-200">
                    Total
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {[
                  {
                    title: "Income",
                    rows: pnlPeriod.income_rows,
                    totals: pnlPeriod.period_income_totals_cents,
                    grand: pnlPeriod.total_income_cents,
                  },
                  {
                    title: "Cost of Goods Sold",
                    rows: pnlPeriod.cogs_rows,
                    totals: pnlPeriod.period_cogs_totals_cents,
                    grand: pnlPeriod.total_cogs_cents,
                  },
                  {
                    title: "Expenses",
                    rows: pnlPeriod.expense_rows,
                    totals: pnlPeriod.period_expense_totals_cents,
                    grand: pnlPeriod.total_expense_cents,
                  },
                ].map((sec) => (
                  <React.Fragment key={sec.title}>
                    <tr className="bg-slate-950/50">
                      <td
                        colSpan={pnlPeriod.period_labels.length + 2}
                        className="px-4 py-1.5 font-bold text-emerald-400 uppercase tracking-wider text-[11px]"
                      >
                        {sec.title}
                      </td>
                    </tr>
                    {sec.rows
                      .filter(
                        (r) =>
                          !q ||
                          r.account_name.toLowerCase().includes(q) ||
                          r.account_code.toLowerCase().includes(q)
                      )
                      .map((r) => (
                        <tr key={r.account_id} className="hover:bg-slate-800/40">
                          <td className="px-4 py-2 text-slate-200">
                            <span className="font-mono text-slate-400 mr-2">
                              {r.account_code}
                            </span>
                            {r.account_name}
                          </td>
                          {r.period_amounts_cents.map((amt, i) => (
                            <td
                              key={i}
                              className="px-3 py-2 text-right font-mono text-slate-300"
                            >
                              {formatCents(amt)}
                            </td>
                          ))}
                          <td className="px-4 py-2 text-right font-mono font-semibold text-slate-100">
                            {formatCents(r.total_cents)}
                          </td>
                        </tr>
                      ))}
                    <tr className="bg-slate-950/80 font-semibold">
                      <td className="px-4 py-2 text-slate-300">
                        Total {sec.title}
                      </td>
                      {sec.totals.map((amt, i) => (
                        <td
                          key={i}
                          className="px-3 py-2 text-right font-mono text-slate-200"
                        >
                          {formatCents(amt)}
                        </td>
                      ))}
                      <td className="px-4 py-2 text-right font-mono text-slate-100">
                        {formatCents(sec.grand)}
                      </td>
                    </tr>
                  </React.Fragment>
                ))}
                <tr className="bg-emerald-500/10 font-bold text-sm">
                  <td className="px-4 py-3 text-emerald-300">Net Income</td>
                  {pnlPeriod.period_net_income_cents.map((amt, i) => (
                    <td
                      key={i}
                      className={`px-3 py-3 text-right font-mono ${
                        amt >= 0 ? "text-emerald-300" : "text-rose-400"
                      }`}
                    >
                      {formatCents(amt)}
                    </td>
                  ))}
                  <td
                    className={`px-4 py-3 text-right font-mono ${
                      pnlPeriod.total_net_income_cents >= 0
                        ? "text-emerald-300"
                        : "text-rose-400"
                    }`}
                  >
                    {formatCents(pnlPeriod.total_net_income_cents)}
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      )}

      {(activeTab === "SALES_CUSTOMER" || activeTab === "SALES_ITEM") &&
        salesReport && (
          <div className="rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
            <div className="px-5 py-3.5 border-b border-slate-800 flex items-center justify-between">
              <div>
                <h3 className="text-sm font-bold text-slate-100">
                  Sales by {salesReport.dimension === "ITEM" ? "Item" : "Customer"}{" "}
                  Summary
                </h3>
                <p className="text-xs text-slate-400">
                  {salesReport.start_date} to {salesReport.end_date} ·{" "}
                  {salesReport.execution_time_us} µs
                </p>
              </div>
              <div className="text-right">
                <div className="text-xs text-slate-400">Total Sales</div>
                <div className="text-base font-bold font-mono text-emerald-400">
                  {formatCents(salesReport.total_amount_cents)}
                </div>
              </div>
            </div>
            <table className="w-full text-xs">
              <thead className="bg-slate-950 text-slate-400">
                <tr>
                  <th className="text-left px-4 py-2.5">Name</th>
                  <th className="text-left px-4 py-2.5">Type / Company</th>
                  <th className="text-right px-4 py-2.5">Tx Count</th>
                  <th className="text-right px-4 py-2.5">Qty</th>
                  <th className="text-right px-4 py-2.5">Avg</th>
                  <th className="text-right px-4 py-2.5">% of Sales</th>
                  <th className="text-right px-4 py-2.5">Total</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {salesReport.rows
                  .filter(
                    (r) =>
                      !q ||
                      r.name.toLowerCase().includes(q) ||
                      r.secondary_label.toLowerCase().includes(q)
                  )
                  .map((r) => (
                    <tr key={r.key_id} className="hover:bg-slate-800/40">
                      <td className="px-4 py-2.5 font-medium text-slate-100">
                        {r.name}
                      </td>
                      <td className="px-4 py-2.5 text-slate-400">
                        {r.secondary_label || "—"}
                      </td>
                      <td className="px-4 py-2.5 text-right font-mono text-slate-300">
                        {r.transaction_count}
                      </td>
                      <td className="px-4 py-2.5 text-right font-mono text-slate-300">
                        {r.quantity_sold}
                      </td>
                      <td className="px-4 py-2.5 text-right font-mono text-slate-300">
                        {formatCents(r.average_cents)}
                      </td>
                      <td className="px-4 py-2.5 text-right font-mono text-slate-400">
                        {(r.pct_of_total_bps / 100).toFixed(1)}%
                      </td>
                      <td className="px-4 py-2.5 text-right font-mono font-semibold text-emerald-300">
                        {formatCents(r.total_cents)}
                      </td>
                    </tr>
                  ))}
              </tbody>
            </table>
          </div>
        )}

      {activeTab === "OPEN_INVOICES" && openInvoices && (
        <div className="rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
          <div className="px-5 py-3.5 border-b border-slate-800 flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold text-slate-100">
                Open Invoices as of {openInvoices.as_of_date}
              </h3>
              <p className="text-xs text-slate-400">
                {openInvoices.rows.length} open invoices · Overdue:{" "}
                <span className="text-rose-400 font-semibold">
                  {formatCents(openInvoices.overdue_balance_cents)}
                </span>
              </p>
            </div>
            <div className="text-right">
              <div className="text-xs text-slate-400">Total Open A/R</div>
              <div className="text-base font-bold font-mono text-emerald-400">
                {formatCents(openInvoices.total_open_balance_cents)}
              </div>
            </div>
          </div>
          <table className="w-full text-xs">
            <thead className="bg-slate-950 text-slate-400">
              <tr>
                <th className="text-left px-4 py-2.5">Invoice #</th>
                <th className="text-left px-4 py-2.5">Customer</th>
                <th className="text-left px-4 py-2.5">Date</th>
                <th className="text-left px-4 py-2.5">Due Date</th>
                <th className="text-right px-4 py-2.5">Past Due</th>
                <th className="text-right px-4 py-2.5">Total</th>
                <th className="text-right px-4 py-2.5">Open Balance</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {openInvoices.rows
                .filter(
                  (r) =>
                    !q ||
                    r.customer_name.toLowerCase().includes(q) ||
                    r.invoice_number.toLowerCase().includes(q)
                )
                .map((r) => (
                  <tr key={r.invoice_id} className="hover:bg-slate-800/40">
                    <td className="px-4 py-2.5 font-mono text-emerald-300">
                      {r.invoice_number}
                    </td>
                    <td className="px-4 py-2.5 text-slate-100">
                      {r.customer_name}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-slate-400">
                      {r.invoice_date}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-slate-400">
                      {r.due_date}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono">
                      {r.days_past_due > 0 ? (
                        <span className="text-rose-400 font-semibold">
                          {r.days_past_due}d
                        </span>
                      ) : (
                        <span className="text-slate-500">Current</span>
                      )}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono text-slate-300">
                      {formatCents(r.total_cents)}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono font-semibold text-slate-100">
                      {formatCents(r.balance_due_cents)}
                    </td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      )}

      {activeTab === "UNPAID_BILLS" && unpaidBills && (
        <div className="rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
          <div className="px-5 py-3.5 border-b border-slate-800 flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold text-slate-100">
                Unpaid Bills Detail as of {unpaidBills.as_of_date}
              </h3>
              <p className="text-xs text-slate-400">
                {unpaidBills.rows.length} unpaid bills · Overdue:{" "}
                <span className="text-rose-400 font-semibold">
                  {formatCents(unpaidBills.overdue_balance_cents)}
                </span>
              </p>
            </div>
            <div className="text-right">
              <div className="text-xs text-slate-400">Total Unpaid A/P</div>
              <div className="text-base font-bold font-mono text-amber-400">
                {formatCents(unpaidBills.total_unpaid_cents)}
              </div>
            </div>
          </div>
          <table className="w-full text-xs">
            <thead className="bg-slate-950 text-slate-400">
              <tr>
                <th className="text-left px-4 py-2.5">Bill #</th>
                <th className="text-left px-4 py-2.5">Vendor</th>
                <th className="text-left px-4 py-2.5">Bill Date</th>
                <th className="text-left px-4 py-2.5">Due Date</th>
                <th className="text-right px-4 py-2.5">Past Due</th>
                <th className="text-right px-4 py-2.5">Total</th>
                <th className="text-right px-4 py-2.5">Open Balance</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {unpaidBills.rows
                .filter(
                  (r) =>
                    !q ||
                    r.vendor_name.toLowerCase().includes(q) ||
                    r.bill_number.toLowerCase().includes(q)
                )
                .map((r) => (
                  <tr key={r.bill_id} className="hover:bg-slate-800/40">
                    <td className="px-4 py-2.5 font-mono text-amber-300">
                      {r.bill_number}
                    </td>
                    <td className="px-4 py-2.5 text-slate-100">
                      {r.vendor_name}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-slate-400">
                      {r.bill_date}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-slate-400">
                      {r.due_date}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono">
                      {r.days_past_due > 0 ? (
                        <span className="text-rose-400 font-semibold">
                          {r.days_past_due}d
                        </span>
                      ) : (
                        <span className="text-slate-500">Current</span>
                      )}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono text-slate-300">
                      {formatCents(r.total_cents)}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono font-semibold text-slate-100">
                      {formatCents(r.balance_due_cents)}
                    </td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      )}

      {activeTab === "STOCK_STATUS" && stockStatus && (
        <div className="rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
          <div className="px-5 py-3.5 border-b border-slate-800 flex items-center justify-between">
            <div className="flex items-center gap-2.5">
              <Package className="w-4 h-4 text-emerald-400" />
              <div>
                <h3 className="text-sm font-bold text-slate-100">
                  Inventory Stock Status &amp; Physical Worksheet
                </h3>
                <p className="text-xs text-slate-400">
                  {stockStatus.rows.length} inventory items · Reorder Alerts:{" "}
                  <span className="text-amber-400 font-semibold">
                    {stockStatus.reorder_alert_count}
                  </span>
                </p>
              </div>
            </div>
            <div className="text-right">
              <div className="text-xs text-slate-400">Total Asset Value</div>
              <div className="text-base font-bold font-mono text-emerald-400">
                {formatCents(stockStatus.total_asset_value_cents)}
              </div>
            </div>
          </div>
          <table className="w-full text-xs">
            <thead className="bg-slate-950 text-slate-400">
              <tr>
                <th className="text-left px-4 py-2.5">Item</th>
                <th className="text-left px-4 py-2.5">Type</th>
                <th className="text-right px-4 py-2.5">On Hand</th>
                <th className="text-right px-4 py-2.5">Reorder Pt</th>
                <th className="text-right px-4 py-2.5">On PO</th>
                <th className="text-right px-4 py-2.5">On SO</th>
                <th className="text-right px-4 py-2.5">Avg Cost</th>
                <th className="text-right px-4 py-2.5">Asset Value</th>
                <th className="text-right px-4 py-2.5">Physical Count</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {stockStatus.rows
                .filter((r) => !q || r.name.toLowerCase().includes(q))
                .map((r) => (
                  <tr key={r.item_id} className="hover:bg-slate-800/40">
                    <td className="px-4 py-2.5 font-medium text-slate-100 flex items-center gap-2">
                      {r.name}
                      {r.needs_reorder && (
                        <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-300 text-[10px]">
                          <AlertTriangle className="w-3 h-3" /> Reorder
                        </span>
                      )}
                    </td>
                    <td className="px-4 py-2.5 text-slate-400">{r.item_type}</td>
                    <td className="px-4 py-2.5 text-right font-mono text-slate-100">
                      {r.qty_on_hand}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono text-slate-400">
                      {r.reorder_point}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono text-sky-400">
                      {r.qty_on_po}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono text-amber-300">
                      {r.qty_on_so}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono text-slate-300">
                      {formatCents(r.avg_cost_cents)}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono font-semibold text-emerald-300">
                      {formatCents(r.asset_value_cents)}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono text-slate-500">
                      ________
                    </td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      )}

      {activeTab === "UNBILLED_COSTS" && unbilledCosts && (
        <div className="rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
          <div className="px-5 py-3.5 border-b border-slate-800 flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold text-slate-100">
                Unbilled Costs by Job as of {unbilledCosts.as_of_date}
              </h3>
              <p className="text-xs text-slate-400">
                Billable vendor bills, checks/cards, and unbilled time entries
              </p>
            </div>
            <div className="text-right">
              <div className="text-xs text-slate-400">Total Unbilled</div>
              <div className="text-base font-bold font-mono text-emerald-400">
                {formatCents(unbilledCosts.total_unbilled_cents)}
              </div>
            </div>
          </div>
          <table className="w-full text-xs">
            <thead className="bg-slate-950 text-slate-400">
              <tr>
                <th className="text-left px-4 py-2.5">Date</th>
                <th className="text-left px-4 py-2.5">Source</th>
                <th className="text-left px-4 py-2.5">Customer : Job</th>
                <th className="text-left px-4 py-2.5">Vendor / Worker</th>
                <th className="text-left px-4 py-2.5">Description</th>
                <th className="text-right px-4 py-2.5">Amount</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {unbilledCosts.rows
                .filter(
                  (r) =>
                    !q ||
                    r.customer_name.toLowerCase().includes(q) ||
                    r.description.toLowerCase().includes(q)
                )
                .map((r, idx) => (
                  <tr key={`${r.source_id}-${idx}`} className="hover:bg-slate-800/40">
                    <td className="px-4 py-2.5 font-mono text-slate-400">
                      {r.tx_date}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-sky-300">
                      {r.source_type} ({r.doc_number})
                    </td>
                    <td className="px-4 py-2.5 text-slate-100 font-medium">
                      {r.customer_name}
                    </td>
                    <td className="px-4 py-2.5 text-slate-300">
                      {r.vendor_or_worker}
                    </td>
                    <td className="px-4 py-2.5 text-slate-400">
                      {r.description || "—"}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono font-semibold text-emerald-300">
                      {formatCents(r.amount_cents)}
                    </td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      )}

      {activeTab === "TX_LIST" && txList && (
        <div className="rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
          <div className="px-5 py-3.5 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <FileText className="w-4 h-4 text-emerald-400" />
              <div>
                <h3 className="text-sm font-bold text-slate-100">
                  {voidedOnly
                    ? "Voided / Deleted Transactions"
                    : "Transaction List by Date"}
                </h3>
                <p className="text-xs text-slate-400">
                  {txList.start_date} to {txList.end_date} · {txList.rows.length}{" "}
                  entries · Click any row to QuickZoom
                </p>
              </div>
            </div>
            <button
              type="button"
              onClick={() => setVoidedOnly((v) => !v)}
              className={`px-3 py-1.5 rounded-lg text-xs font-semibold border cursor-pointer ${
                voidedOnly
                  ? "bg-rose-500/20 border-rose-500/40 text-rose-300"
                  : "bg-slate-950 border-slate-800 text-slate-300 hover:bg-slate-800"
              }`}
            >
              {voidedOnly ? "Showing Voided Only" : "Show Voided Only"}
            </button>
          </div>
          <table className="w-full text-xs">
            <thead className="bg-slate-950 text-slate-400">
              <tr>
                <th className="text-left px-4 py-2.5">Date</th>
                <th className="text-left px-4 py-2.5">Number</th>
                <th className="text-left px-4 py-2.5">Type</th>
                <th className="text-left px-4 py-2.5">Status</th>
                <th className="text-left px-4 py-2.5">Accounts</th>
                <th className="text-left px-4 py-2.5">Memo</th>
                <th className="text-right px-4 py-2.5">Amount</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {txList.rows
                .filter(
                  (r) =>
                    !q ||
                    r.entry_number.toLowerCase().includes(q) ||
                    r.memo.toLowerCase().includes(q) ||
                    r.account_summary.toLowerCase().includes(q)
                )
                .map((r) => (
                  <tr
                    key={r.journal_entry_id}
                    onClick={() => onInspectJournalEntry(r.journal_entry_id)}
                    className="hover:bg-slate-800/50 cursor-pointer"
                  >
                    <td className="px-4 py-2.5 font-mono text-slate-400">
                      {r.entry_date}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-emerald-300">
                      {r.entry_number}
                    </td>
                    <td className="px-4 py-2.5 text-slate-300">
                      {r.source_type}
                    </td>
                    <td className="px-4 py-2.5">
                      <span
                        className={`px-1.5 py-0.5 rounded text-[10px] font-semibold ${
                          r.status === "Voided"
                            ? "bg-rose-500/20 text-rose-300"
                            : "bg-emerald-500/15 text-emerald-300"
                        }`}
                      >
                        {r.status}
                      </span>
                    </td>
                    <td className="px-4 py-2.5 text-slate-400 max-w-xs truncate">
                      {r.account_summary}
                    </td>
                    <td className="px-4 py-2.5 text-slate-300 max-w-xs truncate">
                      {r.memo || "—"}
                    </td>
                    <td className="px-4 py-2.5 text-right font-mono font-semibold text-slate-100">
                      {formatCents(r.total_debit_cents)}
                    </td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      )}

      {activeTab === "AUDIT_TRAIL" && auditTrail && (
        <div className="rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
          <div className="px-5 py-3.5 border-b border-slate-800 flex items-center gap-2.5">
            <ShieldAlert className="w-4 h-4 text-emerald-400" />
            <div>
              <h3 className="text-sm font-bold text-slate-100">
                Audit Trail Report
              </h3>
              <p className="text-xs text-slate-400">
                {auditTrail.start_date} to {auditTrail.end_date} ·{" "}
                {auditTrail.rows.length} events
              </p>
            </div>
          </div>
          <table className="w-full text-xs">
            <thead className="bg-slate-950 text-slate-400">
              <tr>
                <th className="text-left px-4 py-2.5">Timestamp</th>
                <th className="text-left px-4 py-2.5">Event</th>
                <th className="text-left px-4 py-2.5">Entity</th>
                <th className="text-left px-4 py-2.5">Summary</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {auditTrail.rows
                .filter(
                  (r) =>
                    !q ||
                    r.event_type.toLowerCase().includes(q) ||
                    r.entity_type.toLowerCase().includes(q) ||
                    r.summary.toLowerCase().includes(q)
                )
                .map((r) => (
                  <tr key={r.id} className="hover:bg-slate-800/40">
                    <td className="px-4 py-2.5 font-mono text-slate-400">
                      {r.created_at.slice(0, 19).replace("T", " ")}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-emerald-300">
                      {r.event_type}
                    </td>
                    <td className="px-4 py-2.5 text-slate-300">
                      {r.entity_type}
                    </td>
                    <td className="px-4 py-2.5 text-slate-200">{r.summary}</td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      )}

      {activeTab === "MEMORIZED" && (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          <form
            onSubmit={handleSaveMemorized}
            className="rounded-xl bg-slate-900 border border-slate-800 p-4 space-y-3"
          >
            <div className="flex items-center gap-2 text-sm font-bold text-slate-100">
              <BookmarkPlus className="w-4 h-4 text-emerald-400" />
              Save Memorized Report
            </div>
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Report Name
              </label>
              <input
                type="text"
                required
                value={memName}
                onChange={(e) => setMemName(e.target.value)}
                placeholder="e.g., Monthly Board P&L"
                className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
            </div>
            <div className="grid grid-cols-2 gap-2">
              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  Report Group
                </label>
                <input
                  type="text"
                  value={memGroup}
                  onChange={(e) => setMemGroup(e.target.value)}
                  className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  Report Type
                </label>
                <select
                  value={memType}
                  onChange={(e) => setMemType(e.target.value)}
                  className="w-full px-2 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                >
                  <option value="PNL">Profit &amp; Loss</option>
                  <option value="PNL_PERIOD">P&amp;L by Month/Qtr</option>
                  <option value="BS">Balance Sheet</option>
                  <option value="CF">Cash Flows</option>
                  <option value="SALES_CUSTOMER">Sales by Customer</option>
                  <option value="SALES_ITEM">Sales by Item</option>
                  <option value="OPEN_INVOICES">Open Invoices</option>
                  <option value="UNPAID_BILLS">Unpaid Bills</option>
                  <option value="STOCK_STATUS">Stock Status</option>
                  <option value="UNBILLED_COSTS">Unbilled Job Costs</option>
                  <option value="TX_LIST">Transaction List</option>
                  <option value="AUDIT_TRAIL">Audit Trail</option>
                </select>
              </div>
            </div>
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Notes
              </label>
              <input
                type="text"
                value={memNotes}
                onChange={(e) => setMemNotes(e.target.value)}
                placeholder="Uses current date range, basis & engine"
                className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
            </div>
            <button
              type="submit"
              className="w-full py-2 rounded-lg bg-emerald-500 text-slate-950 text-xs font-bold hover:bg-emerald-400 cursor-pointer"
            >
              Memorize Report Preset
            </button>
          </form>

          <div className="lg:col-span-2 rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
            <div className="px-5 py-3.5 border-b border-slate-800 flex items-center gap-2">
              <Bookmark className="w-4 h-4 text-emerald-400" />
              <h3 className="text-sm font-bold text-slate-100">
                Memorized Reports &amp; Groups ({memorized.length})
              </h3>
            </div>
            {memorized.length === 0 ? (
              <div className="p-8 text-center text-xs text-slate-500">
                No memorized reports saved yet. Save a preset on the left to
                build your Month-End Close report package.
              </div>
            ) : (
              <table className="w-full text-xs">
                <thead className="bg-slate-950 text-slate-400">
                  <tr>
                    <th className="text-left px-4 py-2.5">Group</th>
                    <th className="text-left px-4 py-2.5">Name</th>
                    <th className="text-left px-4 py-2.5">Type</th>
                    <th className="text-left px-4 py-2.5">Dates / Basis</th>
                    <th className="text-right px-4 py-2.5">Actions</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {memorized.map((m) => (
                    <tr key={m.id} className="hover:bg-slate-800/40">
                      <td className="px-4 py-2.5 text-emerald-300 font-semibold">
                        {m.group_name}
                      </td>
                      <td className="px-4 py-2.5 text-slate-100 font-medium">
                        {m.name}
                        {m.notes && (
                          <div className="text-[11px] text-slate-500">
                            {m.notes}
                          </div>
                        )}
                      </td>
                      <td className="px-4 py-2.5 font-mono text-slate-300">
                        {m.report_type}
                      </td>
                      <td className="px-4 py-2.5 text-slate-400">
                        <span className="inline-flex items-center gap-1">
                          <Calendar className="w-3 h-3" /> {m.start_date} →{" "}
                          {m.end_date} ({m.basis})
                        </span>
                      </td>
                      <td className="px-4 py-2.5 text-right space-x-2">
                        <button
                          type="button"
                          onClick={() => onApplyMemorizedReport(m)}
                          className="px-2.5 py-1 rounded bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30 font-semibold cursor-pointer"
                        >
                          Run
                        </button>
                        <button
                          type="button"
                          onClick={() => handleDeleteMemorized(m.id)}
                          className="p-1 rounded text-slate-400 hover:text-rose-400 cursor-pointer"
                          title="Delete"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </div>
      )}
    </div>
  );
};

