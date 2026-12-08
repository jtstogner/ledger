import React, { useEffect, useState } from "react";
import {
  ArrowRight,
  BarChart3,
  BookOpen,
  Building2,
  Car,
  CheckCircle2,
  CreditCard,
  DollarSign,
  FileSpreadsheet,
  FileText,
  FolderKanban,
  KeyRound,
  Landmark,
  Layers,
  Package,
  Printer,
  Receipt,
  RefreshCw,
  ScrollText,
  TrendingUp,
  Upload,
  Users,
  Wallet,
} from "lucide-react";
import {
  AccountWithBalance,
  AccountingClass,
  CatalogItem,
  CompanyMetadata,
  Customer,
  Vendor,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { AccountantToolTab } from "./AccountantToolsModal";

interface Props {
  company: CompanyMetadata | null;
  accounts: AccountWithBalance[];
  onNavigateTab: (
    tab:
      | "HOME"
      | "COA"
      | "ITEMS"
      | "CUSTOMERS"
      | "VENDORS_AP"
      | "BANKING"
      | "COMPANY_OPS"
      | "JOURNAL"
      | "REGISTER"
      | "REPORTS"
      | "QB_IMPORT",
    options?: {
      accountId?: string;
      reportSubTab?:
        | "PNL"
        | "PNL_CLASS"
        | "JOB_PROFITABILITY"
        | "BS"
        | "CF"
        | "AR_AGING"
        | "AP_AGING"
        | "TB"
        | "GL";
      arSubTab?:
        | "CENTER"
        | "ESTIMATES"
        | "INVOICES"
        | "SALES_RECEIPTS"
        | "CREDIT_MEMOS"
        | "PAYMENTS"
        | "DEPOSITS";
      apSubTab?:
        | "CENTER"
        | "PURCHASE_ORDERS"
        | "BILLS"
        | "PAY_BILLS"
        | "VENDOR_CREDITS"
        | "CHECKS_CC";
      bankingSubTab?: "RECONCILE" | "BANK_FEEDS" | "RULES" | "TRANSFERS";
      opsSubTab?:
        | "INVENTORY"
        | "MEMORIZED"
        | "SALES_TAX"
        | "TIME_TRACKING"
        | "YEAR_END_CLOSE";
      journalPresetMemo?: string;
      journalPresetSource?: string;
    }
  ) => void;
  onOpenAccountantTool?: (tab: AccountantToolTab) => void;
  onOpenFormsModal?: (tab: "CHECKS" | "TEMPLATES" | "ATTACHMENTS") => void;
  onRefresh: () => Promise<void>;
}

export const HomeWorkflowView: React.FC<Props> = ({
  company,
  accounts,
  onNavigateTab,
  onOpenAccountantTool,
  onOpenFormsModal,
  onRefresh,
}) => {
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [vendors, setVendors] = useState<Vendor[]>([]);
  const [items, setItems] = useState<CatalogItem[]>([]);
  const [classes, setClasses] = useState<AccountingClass[]>([]);
  const [activeEntityDrawer, setActiveEntityDrawer] = useState<
    "CUSTOMERS" | "VENDORS" | "ITEMS" | "CLASSES" | null
  >(null);

  const loadEntities = async () => {
    try {
      const [c, v, i, cl] = await Promise.all([
        ledgerApi.listCustomers(),
        ledgerApi.listVendors(),
        ledgerApi.listItems(),
        ledgerApi.listClasses(),
      ]);
      setCustomers(c);
      setVendors(v);
      setItems(i);
      setClasses(cl);
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    loadEntities();
  }, [accounts]);

  const bankAccounts = accounts.filter(
    (a) => a.account.account_subtype === "Bank" && a.account.is_active
  );
  const arAccount = accounts.find(
    (a) => a.account.account_subtype === "AccountsReceivable"
  );
  const apAccount = accounts.find(
    (a) => a.account.account_subtype === "AccountsPayable"
  );
  const ccAccounts = accounts.filter(
    (a) => a.account.account_subtype === "CreditCard" && a.account.is_active
  );
  const primaryChecking = bankAccounts[0] ?? accounts[0];

  const totalCashCents = bankAccounts.reduce((s, a) => s + a.balance_cents, 0);
  const totalArCents = accounts
    .filter((a) => a.account.account_subtype === "AccountsReceivable")
    .reduce((s, a) => s + a.balance_cents, 0);
  const totalApCents = accounts
    .filter((a) => a.account.account_subtype === "AccountsPayable")
    .reduce((s, a) => s + a.balance_cents, 0);

  return (
    <div className="flex flex-col h-full bg-slate-950 text-slate-100 overflow-y-auto">
      {/* Top Banner */}
      <div className="px-6 py-4 border-b border-slate-800 bg-slate-900/60 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <h1 className="text-lg font-bold text-slate-100 tracking-tight">
              Home Page — QuickBooks Workflow Map
            </h1>
            <span className="px-2 py-0.5 rounded text-[10px] font-mono uppercase tracking-wider bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
              {company?.name || "Active Company"}
            </span>
          </div>
          <p className="text-xs text-slate-400 mt-0.5">
            Click any workflow icon below to record transactions, inspect registers, run financial statements, or import QuickBooks files
          </p>
        </div>

        <div className="flex items-center gap-2.5">
          <button
            onClick={async () => {
              await onRefresh();
              await loadEntities();
            }}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 transition cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            Refresh
          </button>
        </div>
      </div>

      {/* Main Grid: Left Workflow Map + Right Account Balances & Lists */}
      <div className="p-6 grid grid-cols-1 xl:grid-cols-12 gap-6">
        {/* Left 8 Columns: Visual Workflow Lanes */}
        <div className="xl:col-span-8 space-y-4">
          {/* 1. VENDORS LANE */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/40 overflow-hidden">
            <div className="px-4 py-2.5 bg-slate-900/90 border-b border-slate-800 flex items-center justify-between">
              <div className="flex items-center gap-2">
                <span className="w-2 h-2 rounded-full bg-amber-400" />
                <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Vendors &amp; Payables Workflow (Procure-to-Pay)
                </span>
              </div>
              <button
                onClick={() =>
                  onNavigateTab("VENDORS_AP", { apSubTab: "CENTER" })
                }
                className="text-[11px] font-medium text-emerald-400 hover:text-emerald-300 flex items-center gap-1 cursor-pointer"
              >
                Vendor Center &amp; 1099s ({vendors.length}) →
              </button>
            </div>
            <div className="p-4 flex flex-wrap items-center gap-3">
              <WorkflowNode
                icon={<FileText className="w-5 h-5 text-amber-300" />}
                title="Purchase Orders"
                subtitle="Issue PO → Receive Bill"
                onClick={() =>
                  onNavigateTab("VENDORS_AP", { apSubTab: "PURCHASE_ORDERS" })
                }
              />
              <FlowArrow />
              <WorkflowNode
                icon={<Receipt className="w-5 h-5 text-amber-400" />}
                title="Enter Bills"
                subtitle="Record Vendor A/P Bill"
                onClick={() =>
                  onNavigateTab("VENDORS_AP", { apSubTab: "BILLS" })
                }
              />
              <FlowArrow />
              <WorkflowNode
                icon={<CheckCircle2 className="w-5 h-5 text-emerald-400" />}
                title="Pay Bills"
                subtitle="Settle A/P via Check/ACH"
                onClick={() =>
                  onNavigateTab("VENDORS_AP", { apSubTab: "PAY_BILLS" })
                }
              />
              <FlowArrow />
              <WorkflowNode
                icon={<CreditCard className="w-5 h-5 text-purple-400" />}
                title="Write Checks / CC"
                subtitle="3-Part Voucher Checks"
                onClick={() =>
                  onNavigateTab("VENDORS_AP", { apSubTab: "CHECKS_CC" })
                }
              />
            </div>
          </div>

          {/* 2. CUSTOMERS LANE */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/40 overflow-hidden">
            <div className="px-4 py-2.5 bg-slate-900/90 border-b border-slate-800 flex items-center justify-between">
              <div className="flex items-center gap-2">
                <span className="w-2 h-2 rounded-full bg-emerald-400" />
                <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Customers &amp; Receivables Workflow (Order-to-Cash)
                </span>
              </div>
              <button
                onClick={() =>
                  onNavigateTab("CUSTOMERS", { arSubTab: "CENTER" })
                }
                className="text-[11px] font-medium text-emerald-400 hover:text-emerald-300 flex items-center gap-1 cursor-pointer"
              >
                Customer Center ({customers.length}) →
              </button>
            </div>
            <div className="p-4 flex flex-wrap items-center gap-3">
              <WorkflowNode
                icon={<FileSpreadsheet className="w-5 h-5 text-sky-300" />}
                title="Estimates"
                subtitle="Quote → 1-Click Invoice"
                onClick={() =>
                  onNavigateTab("CUSTOMERS", { arSubTab: "ESTIMATES" })
                }
              />
              <FlowArrow />
              <WorkflowNode
                icon={<FileText className="w-5 h-5 text-emerald-400" />}
                title="Create Invoices"
                subtitle="Bill Customer (A/R)"
                onClick={() =>
                  onNavigateTab("CUSTOMERS", { arSubTab: "INVOICES" })
                }
              />
              <FlowArrow />
              <WorkflowNode
                icon={<DollarSign className="w-5 h-5 text-sky-400" />}
                title="Receive Payments"
                subtitle="Into Undeposited Funds"
                onClick={() =>
                  onNavigateTab("CUSTOMERS", { arSubTab: "PAYMENTS" })
                }
              />
              <FlowArrow />
              <WorkflowNode
                icon={<Landmark className="w-5 h-5 text-indigo-400" />}
                title="Record Deposits"
                subtitle="Batch to Bank Checking"
                onClick={() =>
                  onNavigateTab("CUSTOMERS", { arSubTab: "DEPOSITS" })
                }
              />
              <WorkflowNode
                icon={<Receipt className="w-5 h-5 text-purple-400" />}
                title="Sales Receipts"
                subtitle="Immediate Cash/Card Sale"
                onClick={() =>
                  onNavigateTab("CUSTOMERS", { arSubTab: "SALES_RECEIPTS" })
                }
              />
            </div>
          </div>

          {/* 3. EMPLOYEES, TIME, SALES TAX & RECURRING LANE */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/40 overflow-hidden">
            <div className="px-4 py-2.5 bg-slate-900/90 border-b border-slate-800 flex items-center justify-between">
              <div className="flex items-center gap-2">
                <span className="w-2 h-2 rounded-full bg-purple-400" />
                <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Employees, Time Tracking, Sales Tax &amp; Year-End Close
                </span>
              </div>
              <button
                onClick={() =>
                  onNavigateTab("COMPANY_OPS", { opsSubTab: "INVENTORY" })
                }
                className="text-[11px] font-medium text-emerald-400 hover:text-emerald-300 flex items-center gap-1 cursor-pointer"
              >
                Operations &amp; Tax Center →
              </button>
            </div>
            <div className="p-4 flex flex-wrap items-center gap-3">
              <WorkflowNode
                icon={<FileSpreadsheet className="w-5 h-5 text-sky-400" />}
                title="Enter Time"
                subtitle="Billable Hours → Invoice"
                onClick={() =>
                  onNavigateTab("COMPANY_OPS", { opsSubTab: "TIME_TRACKING" })
                }
              />
              <FlowArrow />
              <WorkflowNode
                icon={<Users className="w-5 h-5 text-purple-400" />}
                title="Pay Employees"
                subtitle="Record Payroll Run"
                onClick={() =>
                  onNavigateTab("JOURNAL", {
                    journalPresetSource: "PAYROLL",
                    journalPresetMemo:
                      "Semi-monthly Payroll Run & Tax Withholdings",
                  })
                }
              />
              <FlowArrow />
              <WorkflowNode
                icon={<Receipt className="w-5 h-5 text-amber-400" />}
                title="Manage Sales Tax"
                subtitle="Liability & Pay Sales Tax"
                onClick={() =>
                  onNavigateTab("COMPANY_OPS", { opsSubTab: "SALES_TAX" })
                }
              />
              <FlowArrow />
              <WorkflowNode
                icon={<Building2 className="w-5 h-5 text-emerald-400" />}
                title="Year-End Close"
                subtitle="Roll Retained Earnings"
                onClick={() =>
                  onNavigateTab("COMPANY_OPS", { opsSubTab: "YEAR_END_CLOSE" })
                }
              />
            </div>
          </div>

          {/* 4. COMPANY & FINANCIALS + 5. BANKING */}
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {/* COMPANY */}
            <div className="rounded-xl border border-slate-800 bg-slate-900/40 overflow-hidden">
              <div className="px-4 py-2.5 bg-slate-900/90 border-b border-slate-800 flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <span className="w-2 h-2 rounded-full bg-sky-400" />
                  <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                    Company, Inventory &amp; Memorized
                  </span>
                </div>
              </div>
              <div className="p-4 grid grid-cols-2 gap-2.5">
                <WorkflowNode
                  icon={<FolderKanban className="w-4 h-4 text-emerald-400" />}
                  title="Chart of Accounts"
                  subtitle={`${accounts.length} Accounts`}
                  onClick={() => onNavigateTab("COA")}
                />
                <WorkflowNode
                  icon={<BookOpen className="w-4 h-4 text-sky-400" />}
                  title="Journal Entries"
                  subtitle="General Journal"
                  onClick={() => onNavigateTab("JOURNAL")}
                />
                <WorkflowNode
                  icon={<Package className="w-4 h-4 text-amber-400" />}
                  title="Inventory & Stock"
                  subtitle="Valuation & Adjust Qty"
                  onClick={() =>
                    onNavigateTab("COMPANY_OPS", { opsSubTab: "INVENTORY" })
                  }
                />
                <WorkflowNode
                  icon={<RefreshCw className="w-4 h-4 text-purple-400" />}
                  title="Memorized (Ctrl+T)"
                  subtitle="Recurring Entries"
                  onClick={() =>
                    onNavigateTab("COMPANY_OPS", { opsSubTab: "MEMORIZED" })
                  }
                />
                <WorkflowNode
                  icon={<Package className="w-4 h-4 text-emerald-400" />}
                  title="Items & Services"
                  subtitle={`${items.length} Catalog Items`}
                  onClick={() => onNavigateTab("ITEMS")}
                />
                <WorkflowNode
                  icon={<Layers className="w-4 h-4 text-sky-400" />}
                  title="Classes List"
                  subtitle={`${classes.length} Classes`}
                  onClick={() =>
                    setActiveEntityDrawer(
                      activeEntityDrawer === "CLASSES" ? null : "CLASSES"
                    )
                  }
                />
                <WorkflowNode
                  icon={<Car className="w-4 h-4 text-emerald-400" />}
                  title="Vehicle Mileage"
                  subtitle="IRS Trip Log"
                  onClick={() => onOpenAccountantTool?.("MILEAGE")}
                />
                <WorkflowNode
                  icon={<KeyRound className="w-4 h-4 text-amber-400" />}
                  title="Closing & Copy"
                  subtitle="Period Lock & AJE"
                  onClick={() => onOpenAccountantTool?.("CLOSING_COPY")}
                />
                <WorkflowNode
                  icon={<Package className="w-4 h-4 text-sky-400" />}
                  title="Lots & Drop-Ship"
                  subtitle="Bins & SO→PO"
                  onClick={() => onOpenAccountantTool?.("LOTS_DROPSHIP")}
                />
              </div>
            </div>

            {/* BANKING & REPORTS */}
            <div className="rounded-xl border border-slate-800 bg-slate-900/40 overflow-hidden">
              <div className="px-4 py-2.5 bg-slate-900/90 border-b border-slate-800 flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <span className="w-2 h-2 rounded-full bg-indigo-400" />
                  <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                    Banking, Reconcile &amp; Statements
                  </span>
                </div>
                <button
                  onClick={() =>
                    onNavigateTab("BANKING", { bankingSubTab: "RECONCILE" })
                  }
                  className="text-[11px] font-medium text-emerald-400 hover:text-emerald-300 flex items-center gap-1 cursor-pointer"
                >
                  Banking Center →
                </button>
              </div>
              <div className="p-4 grid grid-cols-2 gap-2.5">
                <WorkflowNode
                  icon={<CheckCircle2 className="w-4 h-4 text-emerald-400" />}
                  title="Reconcile"
                  subtitle="Split-Pane Bank/CC"
                  onClick={() =>
                    onNavigateTab("BANKING", { bankingSubTab: "RECONCILE" })
                  }
                />
                <WorkflowNode
                  icon={<Landmark className="w-4 h-4 text-sky-400" />}
                  title="Bank Feeds & Rules"
                  subtitle="Auto-Match .QBO/.OFX"
                  onClick={() =>
                    onNavigateTab("BANKING", { bankingSubTab: "BANK_FEEDS" })
                  }
                />
                <WorkflowNode
                  icon={<Wallet className="w-4 h-4 text-amber-400" />}
                  title="Transfer Funds"
                  subtitle="Inter-Bank Transfer"
                  onClick={() =>
                    onNavigateTab("BANKING", { bankingSubTab: "TRANSFERS" })
                  }
                />
                <WorkflowNode
                  icon={<ScrollText className="w-4 h-4 text-purple-400" />}
                  title="Check Register"
                  subtitle="Use Account Register"
                  onClick={() =>
                    onNavigateTab("REGISTER", {
                      accountId: primaryChecking?.account.id,
                    })
                  }
                />
                <WorkflowNode
                  icon={<TrendingUp className="w-4 h-4 text-emerald-400" />}
                  title="Profit & Loss"
                  subtitle="Income Statement"
                  onClick={() =>
                    onNavigateTab("REPORTS", { reportSubTab: "PNL" })
                  }
                />
                <WorkflowNode
                  icon={<BarChart3 className="w-4 h-4 text-indigo-400" />}
                  title="Balance Sheet"
                  subtitle="Assets = L + E"
                  onClick={() =>
                    onNavigateTab("REPORTS", { reportSubTab: "BS" })
                  }
                />
                <WorkflowNode
                  icon={<FileSpreadsheet className="w-4 h-4 text-emerald-400" />}
                  title="941 / W-2 & FX"
                  subtitle="Tax Forms & Reval"
                  onClick={() => onOpenAccountantTool?.("PAYROLL_FX")}
                />
                <WorkflowNode
                  icon={<Printer className="w-4 h-4 text-sky-400" />}
                  title="Print Checks Queue"
                  subtitle="Forms & Templates"
                  onClick={() => onOpenFormsModal?.("CHECKS")}
                />
              </div>
            </div>
          </div>

          {/* Optional Entity Drawer (Customers / Vendors / Items / Classes) */}
          {activeEntityDrawer && (
            <div className="rounded-xl border border-emerald-500/30 bg-slate-900/80 p-4">
              <div className="flex items-center justify-between mb-3">
                <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                  {activeEntityDrawer === "CUSTOMERS" &&
                    `Customer Center (${customers.length})`}
                  {activeEntityDrawer === "VENDORS" &&
                    `Vendor Center (${vendors.length})`}
                  {activeEntityDrawer === "ITEMS" &&
                    `Items & Services List (${items.length})`}
                  {activeEntityDrawer === "CLASSES" &&
                    `Accounting Classes (${classes.length})`}
                </h3>
                <button
                  onClick={() => setActiveEntityDrawer(null)}
                  className="text-xs text-slate-400 hover:text-white"
                >
                  Close ✕
                </button>
              </div>

              {activeEntityDrawer === "CUSTOMERS" && (
                <div className="overflow-x-auto">
                  <table className="w-full text-xs text-left">
                    <thead className="text-[11px] uppercase text-slate-400 border-b border-slate-800">
                      <tr>
                        <th className="py-1.5 px-2">Customer Name</th>
                        <th className="py-1.5 px-2">Company</th>
                        <th className="py-1.5 px-2">Terms</th>
                        <th className="py-1.5 px-2">Email</th>
                        <th className="py-1.5 px-2">Phone</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {customers.map((c) => (
                        <tr key={c.id} className="hover:bg-slate-800/40">
                          <td className="py-1.5 px-2 font-medium text-slate-100">
                            {c.name}
                          </td>
                          <td className="py-1.5 px-2 text-slate-300">
                            {c.company_name}
                          </td>
                          <td className="py-1.5 px-2 text-slate-400">
                            {c.terms}
                          </td>
                          <td className="py-1.5 px-2 text-slate-400">
                            {c.email || "—"}
                          </td>
                          <td className="py-1.5 px-2 text-slate-400">
                            {c.phone || "—"}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}

              {activeEntityDrawer === "VENDORS" && (
                <div className="overflow-x-auto">
                  <table className="w-full text-xs text-left">
                    <thead className="text-[11px] uppercase text-slate-400 border-b border-slate-800">
                      <tr>
                        <th className="py-1.5 px-2">Vendor Name</th>
                        <th className="py-1.5 px-2">Company</th>
                        <th className="py-1.5 px-2">1099 Contractor</th>
                        <th className="py-1.5 px-2">Email</th>
                        <th className="py-1.5 px-2">Phone</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {vendors.map((v) => (
                        <tr key={v.id} className="hover:bg-slate-800/40">
                          <td className="py-1.5 px-2 font-medium text-slate-100">
                            {v.name}
                          </td>
                          <td className="py-1.5 px-2 text-slate-300">
                            {v.company_name}
                          </td>
                          <td className="py-1.5 px-2">
                            {v.is_1099_eligible ? (
                              <span className="px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300 text-[10px] font-mono">
                                1099-NEC
                              </span>
                            ) : (
                              <span className="text-slate-500">No</span>
                            )}
                          </td>
                          <td className="py-1.5 px-2 text-slate-400">
                            {v.email || "—"}
                          </td>
                          <td className="py-1.5 px-2 text-slate-400">
                            {v.phone || "—"}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}

              {activeEntityDrawer === "ITEMS" && (
                <div className="overflow-x-auto">
                  <table className="w-full text-xs text-left">
                    <thead className="text-[11px] uppercase text-slate-400 border-b border-slate-800">
                      <tr>
                        <th className="py-1.5 px-2">Item Name</th>
                        <th className="py-1.5 px-2">Type</th>
                        <th className="py-1.5 px-2">Description</th>
                        <th className="py-1.5 px-2 text-right">Rate / Price</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {items.map((item) => (
                        <tr key={item.id} className="hover:bg-slate-800/40">
                          <td className="py-1.5 px-2 font-medium text-slate-100">
                            {item.name}
                          </td>
                          <td className="py-1.5 px-2 text-emerald-400 font-mono text-[11px]">
                            {item.item_type}
                          </td>
                          <td className="py-1.5 px-2 text-slate-400">
                            {item.description}
                          </td>
                          <td className="py-1.5 px-2 text-right font-mono text-slate-200">
                            {formatCents(item.sales_price_cents)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}

              {activeEntityDrawer === "CLASSES" && (
                <div className="flex flex-wrap gap-2">
                  {classes.map((cl) => (
                    <span
                      key={cl.id}
                      className="px-3 py-1.5 rounded-lg bg-slate-800 border border-slate-700 text-xs font-medium text-slate-200"
                    >
                      {cl.name}
                    </span>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>

        {/* Right 4 Columns: Live Account Balances & Quick Links */}
        <div className="xl:col-span-4 space-y-4">
          {/* KPI Summary Cards */}
          <div className="grid grid-cols-3 gap-2.5">
            <div className="p-3 rounded-xl border border-slate-800 bg-slate-900/60">
              <div className="text-[10px] uppercase tracking-wider text-slate-400">
                Total Cash
              </div>
              <div className="text-sm font-mono font-bold text-emerald-400 mt-1">
                {formatCents(totalCashCents)}
              </div>
            </div>
            <div className="p-3 rounded-xl border border-slate-800 bg-slate-900/60">
              <div className="text-[10px] uppercase tracking-wider text-slate-400">
                Receivables (A/R)
              </div>
              <div className="text-sm font-mono font-bold text-sky-400 mt-1">
                {formatCents(totalArCents)}
              </div>
            </div>
            <div className="p-3 rounded-xl border border-slate-800 bg-slate-900/60">
              <div className="text-[10px] uppercase tracking-wider text-slate-400">
                Payables (A/P)
              </div>
              <div className="text-sm font-mono font-bold text-amber-400 mt-1">
                {formatCents(totalApCents)}
              </div>
            </div>
          </div>

          {/* Account Balances Panel (QuickBooks right-hand pane) */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
            <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Wallet className="w-4 h-4 text-emerald-400" />
                <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Account Balances
                </span>
              </div>
              <span className="text-[10px] text-slate-400">
                Click to open Register
              </span>
            </div>

            <div className="divide-y divide-slate-800/60 max-h-96 overflow-y-auto">
              {[...bankAccounts, ...(arAccount ? [arAccount] : []), ...(apAccount ? [apAccount] : []), ...ccAccounts].map(
                (item) => (
                  <button
                    key={item.account.id}
                    onClick={() =>
                      onNavigateTab("REGISTER", {
                        accountId: item.account.id,
                      })
                    }
                    className="w-full px-4 py-2.5 flex items-center justify-between hover:bg-slate-800/50 transition text-left"
                  >
                    <div>
                      <div className="text-xs font-medium text-slate-200 flex items-center gap-1.5">
                        <span className="font-mono text-[11px] text-emerald-400">
                          {item.account.code}
                        </span>
                        <span>{item.account.name}</span>
                      </div>
                      <div className="text-[10px] text-slate-400">
                        {item.account.account_subtype}
                      </div>
                    </div>
                    <div className="text-xs font-mono font-semibold text-slate-100">
                      {formatCents(item.balance_cents)}
                    </div>
                  </button>
                )
              )}
            </div>
          </div>

          {/* Quick Financial Statements Card */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/50 p-4 space-y-2.5">
            <div className="flex items-center justify-between">
              <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Standard Financial Reports
              </span>
              <span className="text-[10px] font-mono text-emerald-400">
                SQLite + DuckDB
              </span>
            </div>
            <div className="space-y-1.5">
              <button
                onClick={() =>
                  onNavigateTab("REPORTS", { reportSubTab: "PNL" })
                }
                className="w-full px-3 py-2 rounded-lg bg-slate-800/70 hover:bg-slate-800 border border-slate-700/60 flex items-center justify-between text-xs text-slate-200 transition"
              >
                <span className="flex items-center gap-2">
                  <TrendingUp className="w-3.5 h-3.5 text-emerald-400" />
                  Profit &amp; Loss (Standard)
                </span>
                <span className="text-[10px] text-slate-400">Accrual / Cash →</span>
              </button>
              <button
                onClick={() =>
                  onNavigateTab("REPORTS", { reportSubTab: "BS" })
                }
                className="w-full px-3 py-2 rounded-lg bg-slate-800/70 hover:bg-slate-800 border border-slate-700/60 flex items-center justify-between text-xs text-slate-200 transition"
              >
                <span className="flex items-center gap-2">
                  <BarChart3 className="w-3.5 h-3.5 text-sky-400" />
                  Balance Sheet (Standard)
                </span>
                <span className="text-[10px] text-slate-400">A = L + E →</span>
              </button>
              <button
                onClick={() =>
                  onNavigateTab("REPORTS", { reportSubTab: "CF" })
                }
                className="w-full px-3 py-2 rounded-lg bg-slate-800/70 hover:bg-slate-800 border border-slate-700/60 flex items-center justify-between text-xs text-slate-200 transition cursor-pointer"
              >
                <span className="flex items-center gap-2">
                  <FileSpreadsheet className="w-3.5 h-3.5 text-indigo-400" />
                  Statement of Cash Flows
                </span>
                <span className="text-[10px] text-slate-400">Indirect Method →</span>
              </button>
              <button
                onClick={() =>
                  onNavigateTab("REPORTS", { reportSubTab: "AR_AGING" })
                }
                className="w-full px-3 py-2 rounded-lg bg-slate-800/70 hover:bg-slate-800 border border-slate-700/60 flex items-center justify-between text-xs text-slate-200 transition cursor-pointer"
              >
                <span className="flex items-center gap-2">
                  <Users className="w-3.5 h-3.5 text-amber-400" />
                  A/R Aging Summary &amp; Detail
                </span>
                <span className="text-[10px] text-slate-400">30/60/90+ Days →</span>
              </button>
              <button
                onClick={() =>
                  onNavigateTab("REPORTS", { reportSubTab: "AP_AGING" })
                }
                className="w-full px-3 py-2 rounded-lg bg-slate-800/70 hover:bg-slate-800 border border-slate-700/60 flex items-center justify-between text-xs text-slate-200 transition cursor-pointer"
              >
                <span className="flex items-center gap-2">
                  <Building2 className="w-3.5 h-3.5 text-rose-400" />
                  A/P Aging Summary &amp; Detail
                </span>
                <span className="text-[10px] text-slate-400">Open Bills →</span>
              </button>
              <button
                onClick={() =>
                  onNavigateTab("REPORTS", { reportSubTab: "TB" })
                }
                className="w-full px-3 py-2 rounded-lg bg-slate-800/70 hover:bg-slate-800 border border-slate-700/60 flex items-center justify-between text-xs text-slate-200 transition"
              >
                <span className="flex items-center gap-2">
                  <CheckCircle2 className="w-3.5 h-3.5 text-amber-400" />
                  Trial Balance &amp; General Ledger
                </span>
                <span className="text-[10px] text-slate-400">Audit View →</span>
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};

const WorkflowNode: React.FC<{
  icon: React.ReactNode;
  title: string;
  subtitle: string;
  onClick: () => void;
}> = ({ icon, title, subtitle, onClick }) => (
  <button
    onClick={onClick}
    className="group flex items-center gap-3 px-3.5 py-2.5 rounded-xl bg-slate-900 hover:bg-slate-800 border border-slate-800 hover:border-emerald-500/40 transition text-left shadow-sm"
  >
    <div className="w-9 h-9 rounded-lg bg-slate-800/90 group-hover:bg-slate-950 flex items-center justify-center border border-slate-700/70 shrink-0">
      {icon}
    </div>
    <div>
      <div className="text-xs font-semibold text-slate-100 group-hover:text-emerald-300 transition">
        {title}
      </div>
      <div className="text-[10px] text-slate-400">{subtitle}</div>
    </div>
  </button>
);

const FlowArrow: React.FC = () => (
  <div className="text-slate-500 hidden sm:flex items-center">
    <ArrowRight className="w-4 h-4" />
  </div>
);
