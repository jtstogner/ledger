import React, { useEffect } from "react";
import {
  ArrowLeftRight,
  BookOpen,
  CalendarClock,
  Car,
  CheckCircle2,
  ClipboardList,
  Clock,
  CreditCard,
  DollarSign,
  FileCheck2,
  FileMinus,
  FilePlus2,
  FileSpreadsheet,
  FileText,
  Landmark,
  LayoutDashboard,
  Paperclip,
  Plus,
  Receipt,
  RefreshCw,
  Scale,
  Target,
  TrendingUp,
  UserCheck,
  Wallet,
  X,
} from "lucide-react";
import { WorkspaceViewMode } from "../types/ledger";
import { AccountantToolTab } from "./AccountantToolsModal";
import { QuickBooksMenuActionProps } from "./QuickBooksMenuBar";

interface Props {
  isOpen: boolean;
  onClose: () => void;
  viewMode: WorkspaceViewMode;
  onNavigate: QuickBooksMenuActionProps["onNavigate"];
  onOpenAccountantTool?: (tab: AccountantToolTab) => void;
  onOpenFormsModal?: (tab: "CHECKS" | "TEMPLATES" | "ATTACHMENTS") => void;
}

interface QuickCreateItem {
  label: string;
  sublabel?: string;
  shortcut?: string;
  icon: React.ReactNode;
  onClick: () => void;
}

export const QuickCreateMenu: React.FC<Props> = ({
  isOpen,
  onClose,
  viewMode,
  onNavigate,
  onOpenAccountantTool,
  onOpenFormsModal,
}) => {
  useEffect(() => {
    if (!isOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, onClose]);

  if (!isOpen) return null;

  const pick = (fn: () => void) => {
    fn();
    onClose();
  };

  const businessColumns: {
    title: string;
    accentClass: string;
    items: QuickCreateItem[];
  }[] = [
    {
      title: "Customers",
      accentClass: "text-emerald-400 border-emerald-500/30 bg-emerald-500/10",
      items: [
        {
          label: "Invoice",
          sublabel: "Bill customer A/R",
          shortcut: "Ctrl+I",
          icon: <FileText className="w-4 h-4 text-emerald-400" />,
          onClick: () => pick(() => onNavigate("CUSTOMERS", { arSubTab: "INVOICES" })),
        },
        {
          label: "Receive Payment",
          sublabel: "Apply customer funds",
          icon: <DollarSign className="w-4 h-4 text-sky-400" />,
          onClick: () => pick(() => onNavigate("CUSTOMERS", { arSubTab: "PAYMENTS" })),
        },
        {
          label: "Estimate / Quote",
          sublabel: "Proposal for Customer:Job",
          icon: <ClipboardList className="w-4 h-4 text-indigo-400" />,
          onClick: () => pick(() => onNavigate("CUSTOMERS", { arSubTab: "ESTIMATES" })),
        },
        {
          label: "Sales Receipt",
          sublabel: "Immediate cash/card sale",
          icon: <Receipt className="w-4 h-4 text-emerald-300" />,
          onClick: () => pick(() => onNavigate("CUSTOMERS", { arSubTab: "SALES_RECEIPTS" })),
        },
        {
          label: "Sales Order",
          sublabel: "Backorder & drop-ship",
          icon: <FilePlus2 className="w-4 h-4 text-sky-300" />,
          onClick: () => pick(() => onNavigate("CUSTOMERS", { arSubTab: "SALES_ORDERS" })),
        },
        {
          label: "Credit Memo",
          sublabel: "Credit customer balance",
          icon: <FileMinus className="w-4 h-4 text-amber-400" />,
          onClick: () => pick(() => onNavigate("CUSTOMERS", { arSubTab: "CREDIT_MEMOS" })),
        },
        {
          label: "Customer Refund",
          sublabel: "Refund overpayment/credit",
          icon: <RefreshCw className="w-4 h-4 text-rose-400" />,
          onClick: () => pick(() => onNavigate("CUSTOMERS", { arSubTab: "REFUNDS" })),
        },
      ],
    },
    {
      title: "Vendors",
      accentClass: "text-amber-400 border-amber-500/30 bg-amber-500/10",
      items: [
        {
          label: "Write Check",
          sublabel: "Paper check or ACH",
          shortcut: "Ctrl+W",
          icon: <Landmark className="w-4 h-4 text-emerald-400" />,
          onClick: () => pick(() => onNavigate("VENDORS_AP", { apSubTab: "CHECKS_CC" })),
        },
        {
          label: "Enter Bill",
          sublabel: "Record A/P vendor bill",
          icon: <Receipt className="w-4 h-4 text-amber-400" />,
          onClick: () => pick(() => onNavigate("VENDORS_AP", { apSubTab: "BILLS" })),
        },
        {
          label: "Pay Bills",
          sublabel: "Batch settle open A/P",
          icon: <CheckCircle2 className="w-4 h-4 text-emerald-400" />,
          onClick: () => pick(() => onNavigate("VENDORS_AP", { apSubTab: "PAY_BILLS" })),
        },
        {
          label: "Purchase Order",
          sublabel: "Order inventory or items",
          icon: <FileText className="w-4 h-4 text-amber-300" />,
          onClick: () => pick(() => onNavigate("VENDORS_AP", { apSubTab: "PURCHASE_ORDERS" })),
        },
        {
          label: "Vendor Credit",
          sublabel: "Record supplier credit",
          icon: <FileMinus className="w-4 h-4 text-rose-400" />,
          onClick: () => pick(() => onNavigate("VENDORS_AP", { apSubTab: "VENDOR_CREDITS" })),
        },
        {
          label: "Credit Card Charge",
          sublabel: "Direct CC expense entry",
          icon: <CreditCard className="w-4 h-4 text-purple-400" />,
          onClick: () => pick(() => onNavigate("VENDORS_AP", { apSubTab: "CHECKS_CC" })),
        },
      ],
    },
    {
      title: "Employees & Time",
      accentClass: "text-sky-400 border-sky-500/30 bg-sky-500/10",
      items: [
        {
          label: "Weekly Timesheet",
          sublabel: "Billable & payroll hours",
          icon: <Clock className="w-4 h-4 text-sky-400" />,
          onClick: () => pick(() => onNavigate("COMPANY_OPS", { opsSubTab: "TIME_TRACKING" })),
        },
        {
          label: "Mileage Log",
          sublabel: "Track IRS business miles",
          icon: <Car className="w-4 h-4 text-amber-400" />,
          onClick: () => pick(() => onOpenAccountantTool?.("MILEAGE")),
        },
        {
          label: "Payroll Run",
          sublabel: "Run paychecks & liabilities",
          icon: <UserCheck className="w-4 h-4 text-emerald-400" />,
          onClick: () => pick(() => onNavigate("COMPANY_OPS", { opsSubTab: "PAYROLL" })),
        },
        {
          label: "Payroll & 1099 Forms",
          sublabel: "941, W-2 & 1099-NEC forms",
          icon: <FileSpreadsheet className="w-4 h-4 text-indigo-400" />,
          onClick: () => pick(() => onOpenAccountantTool?.("PAYROLL_FX")),
        },
        {
          label: "Print Check Queue",
          sublabel: "Batch print voucher checks",
          icon: <FileCheck2 className="w-4 h-4 text-sky-300" />,
          onClick: () => pick(() => onOpenFormsModal?.("CHECKS")),
        },
      ],
    },
    {
      title: "Other",
      accentClass: "text-violet-400 border-violet-500/30 bg-violet-500/10",
      items: [
        {
          label: "Bank Deposit",
          sublabel: "Deposit undeposited funds",
          icon: <Landmark className="w-4 h-4 text-indigo-400" />,
          onClick: () => pick(() => onNavigate("CUSTOMERS", { arSubTab: "DEPOSITS" })),
        },
        {
          label: "Transfer Funds",
          sublabel: "Move between accounts",
          icon: <ArrowLeftRight className="w-4 h-4 text-sky-400" />,
          onClick: () => pick(() => onNavigate("BANKING", { bankingSubTab: "TRANSFERS" })),
        },
        {
          label: "General Journal Entry",
          sublabel: "Balanced debit/credit split",
          shortcut: "Ctrl+G",
          icon: <Scale className="w-4 h-4 text-emerald-400" />,
          onClick: () => pick(() => onNavigate("JOURNAL")),
        },
        {
          label: "Reconcile Account",
          sublabel: "Split-pane bank statement",
          icon: <CheckCircle2 className="w-4 h-4 text-emerald-300" />,
          onClick: () => pick(() => onNavigate("BANKING", { bankingSubTab: "RECONCILE" })),
        },
        {
          label: "Memorized Transaction",
          sublabel: "Recurring bills & entries",
          shortcut: "Ctrl+T",
          icon: <CalendarClock className="w-4 h-4 text-purple-400" />,
          onClick: () => pick(() => onNavigate("COMPANY_OPS", { opsSubTab: "MEMORIZED" })),
        },
        {
          label: "Receipt Vault",
          sublabel: "Upload & attach receipts",
          icon: <Paperclip className="w-4 h-4 text-amber-400" />,
          onClick: () => pick(() => onNavigate("PLANNING", { planningSubTab: "VAULT" })),
        },
      ],
    },
  ];

  const personalColumns: {
    title: string;
    accentClass: string;
    items: QuickCreateItem[];
  }[] = [
    {
      title: "Money & Spending",
      accentClass: "text-emerald-400 border-emerald-500/30 bg-emerald-500/10",
      items: [
        {
          label: "Quick Income / Expense",
          sublabel: "Personal Overview entry",
          icon: <Wallet className="w-4 h-4 text-emerald-400" />,
          onClick: () => pick(() => onNavigate("HOME")),
        },
        {
          label: "Checkbook Register",
          sublabel: "Add or edit register rows",
          shortcut: "Ctrl+R",
          icon: <BookOpen className="w-4 h-4 text-sky-400" />,
          onClick: () => pick(() => onNavigate("REGISTER")),
        },
        {
          label: "Transfer Between Accounts",
          sublabel: "Checking → Savings / Card",
          icon: <ArrowLeftRight className="w-4 h-4 text-indigo-400" />,
          onClick: () => pick(() => onNavigate("BANKING", { bankingSubTab: "TRANSFERS" })),
        },
        {
          label: "Reconcile Statement",
          sublabel: "Match bank or card balance",
          icon: <CheckCircle2 className="w-4 h-4 text-emerald-300" />,
          onClick: () => pick(() => onNavigate("BANKING", { bankingSubTab: "RECONCILE" })),
        },
        {
          label: "Live Bank Sync",
          sublabel: "SimpleFIN / Plaid / CSV",
          icon: <Landmark className="w-4 h-4 text-sky-300" />,
          onClick: () => pick(() => onNavigate("BANKING", { bankingSubTab: "LIVE_SYNC" })),
        },
      ],
    },
    {
      title: "Planning & Vault",
      accentClass: "text-violet-400 border-violet-500/30 bg-violet-500/10",
      items: [
        {
          label: "Cash Flow Forecast",
          sublabel: "30 / 60 / 90-day outlook",
          icon: <TrendingUp className="w-4 h-4 text-emerald-400" />,
          onClick: () => pick(() => onNavigate("PLANNING", { planningSubTab: "FORECAST" })),
        },
        {
          label: "Savings Goals & Debt Payoff",
          sublabel: "Avalanche vs. Snowball",
          icon: <Target className="w-4 h-4 text-amber-400" />,
          onClick: () => pick(() => onNavigate("PLANNING", { planningSubTab: "GOALS_DEBT" })),
        },
        {
          label: "Recurring Bills & Budgets",
          sublabel: "Monthly subscriptions & caps",
          shortcut: "Ctrl+T",
          icon: <CalendarClock className="w-4 h-4 text-purple-400" />,
          onClick: () => pick(() => onNavigate("COMPANY_OPS", { opsSubTab: "MEMORIZED" })),
        },
        {
          label: "Receipt Vault",
          sublabel: "Drop & archive receipts",
          icon: <Paperclip className="w-4 h-4 text-sky-400" />,
          onClick: () => pick(() => onNavigate("PLANNING", { planningSubTab: "VAULT" })),
        },
        {
          label: "Custom Dashboards",
          sublabel: "Build widgets & KPI cards",
          icon: <LayoutDashboard className="w-4 h-4 text-violet-400" />,
          onClick: () => pick(() => onNavigate("DASHBOARDS")),
        },
      ],
    },
  ];

  const columns = viewMode === "PERSONAL" ? personalColumns : businessColumns;

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-950/75 backdrop-blur-xs flex items-start justify-center pt-16 p-4"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className={`bg-slate-900 border border-slate-700 rounded-2xl shadow-2xl w-full overflow-hidden ${
          viewMode === "PERSONAL" ? "max-w-2xl" : "max-w-5xl"
        }`}
      >
        <div className="px-5 py-3.5 bg-slate-950/90 border-b border-slate-800 flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <span className="inline-flex items-center justify-center w-7 h-7 rounded-full bg-emerald-500 text-slate-950 font-bold shadow">
              <Plus className="w-4 h-4" />
            </span>
            <div>
              <h2 className="text-sm font-bold text-slate-100">
                Create New ({viewMode === "PERSONAL" ? "Personal Finance" : "Quick Create"})
              </h2>
              <p className="text-[11px] text-slate-400">
                Jump straight into any transaction or workflow · Shortcut:{" "}
                <kbd className="px-1.5 py-0.5 rounded bg-slate-800 border border-slate-700 font-mono text-[10px] text-emerald-400">
                  Alt+N
                </kbd>
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg text-slate-400 hover:text-slate-100 hover:bg-slate-800 cursor-pointer"
            title="Close (Esc)"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div
          className={`p-5 grid gap-5 ${
            viewMode === "PERSONAL"
              ? "grid-cols-1 md:grid-cols-2"
              : "grid-cols-1 sm:grid-cols-2 lg:grid-cols-4"
          }`}
        >
          {columns.map((col) => (
            <div key={col.title} className="space-y-2.5">
              <div
                className={`px-3 py-1.5 rounded-lg border text-[11px] font-bold uppercase tracking-wider ${col.accentClass}`}
              >
                {col.title}
              </div>
              <div className="space-y-1">
                {col.items.map((item) => (
                  <button
                    key={item.label}
                    type="button"
                    onClick={item.onClick}
                    className="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg text-left hover:bg-slate-800/80 border border-transparent hover:border-slate-700 transition cursor-pointer group"
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <span className="shrink-0 p-1.5 rounded-md bg-slate-950 border border-slate-800 group-hover:border-slate-700">
                        {item.icon}
                      </span>
                      <div className="min-w-0">
                        <div className="text-xs font-semibold text-slate-100 truncate">
                          {item.label}
                        </div>
                        {item.sublabel && (
                          <div className="text-[10px] text-slate-400 truncate">
                            {item.sublabel}
                          </div>
                        )}
                      </div>
                    </div>
                    {item.shortcut && (
                      <kbd className="px-1.5 py-0.5 rounded bg-slate-950 border border-slate-800 font-mono text-[9px] text-slate-400 shrink-0">
                        {item.shortcut}
                      </kbd>
                    )}
                  </button>
                ))}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
