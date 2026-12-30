import React, { useEffect, useRef, useState } from "react";
import {
  BarChart3,
  BookOpen,
  Bot,
  Briefcase,
  Building2,
  CalendarClock,
  Check,
  CheckCircle2,
  Clock,
  CreditCard,
  DollarSign,
  FileText,
  FolderTree,
  Home,
  Keyboard,
  Landmark,
  LayoutDashboard,
  Lock,
  Monitor,
  Moon,
  Package,
  PieChart,
  Plus,
  Receipt,
  Scale,
  ScrollText,
  Search,
  Settings,
  ShieldCheck,
  Sun,
  TrendingUp,
  Upload,
  User,
  UserCheck,
  Users,
  Wallet,
  X,
} from "lucide-react";
import { NavSection } from "../App";
import { ActiveUserSession, WorkspaceViewMode } from "../types/ledger";
import { ArSubTab } from "./CustomersArView";
import { ApSubTab } from "./VendorsApView";
import { BankingSubTab } from "./BankingView";
import { CompanyOpsSubTab } from "./OperationsView";
import { ReportSubTab } from "./ReportsView";
import { SettingsTab } from "./CompanySettingsModal";
import { AccountantToolTab } from "./AccountantToolsModal";
import { PlanningSubTab } from "./PlanningAndToolsView";
import { QbPowerSubTab } from "./QbPowerSuiteView";

export interface QuickBooksMenuActionProps {
  companyName: string;
  activeNav: NavSection;
  openWindows: NavSection[];
  navLabels: Record<NavSection, { title: string; shortLabel: string }>;
  showTopIconBar: boolean;
  showLeftSideBar: boolean;
  onToggleTopIconBar: () => void;
  onToggleLeftSideBar: () => void;
  themeMode: "system" | "light" | "dark";
  resolvedTheme: "light" | "dark";
  onSetThemeMode: (m: "system" | "light" | "dark") => void;
  onNavigate: (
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
      | "DASHBOARDS"
      | "PLANNING"
      | "AI_AGENTS"
      | "POWER_SUITE"
      | "BRANDING_AUTOMATION"
      | "SECURITY_BACKUPS"
      | "ACCOUNTING_JOBS"
      | "INVENTORY_PAYROLL"
      | "ENTERPRISE_CONTROLS"
      | "QB_IMPORT",
    options?: {
      accountId?: string;
      reportSubTab?: ReportSubTab;
      arSubTab?: ArSubTab;
      apSubTab?: ApSubTab;
      bankingSubTab?: BankingSubTab;
      opsSubTab?: CompanyOpsSubTab;
      planningSubTab?: PlanningSubTab;
      powerSuiteTab?: QbPowerSubTab;
      journalPresetMemo?: string;
      journalPresetSource?: string;
    }
  ) => void;
  onSelectWindow: (win: NavSection) => void;
  onCloseAllWindows: () => void;
  viewMode: WorkspaceViewMode;
  onSetViewMode: (mode: WorkspaceViewMode) => void;
  onOpenCommandPalette?: () => void;
  onOpenQuickCreate?: () => void;
  isSplitView?: boolean;
  onToggleSplitView?: () => void;
  onLockApp?: () => void;
  activeUser?: ActiveUserSession | null;
  onOpenSecurityBackups?: () => void;
  onOpenSettingsTab: (tab: SettingsTab) => void;
  onOpenAccountantTool?: (tab: AccountantToolTab) => void;
  onOpenFormsModal?: (tab: "CHECKS" | "TEMPLATES" | "ATTACHMENTS") => void;
  onOpenGlobalFind?: () => void;
  onSeedSampleData: () => Promise<void>;
  onSwitchCompany: () => void;
  onCheckForUpdates?: () => void;
}

interface MenuItemDef {
  label?: string;
  shortcut?: string;
  badge?: string;
  checked?: boolean;
  divider?: boolean;
  header?: string;
  onClick?: () => void;
}

export const QuickBooksMenuBar: React.FC<QuickBooksMenuActionProps> = ({
  companyName,
  activeNav,
  openWindows,
  navLabels,
  showTopIconBar,
  showLeftSideBar,
  onToggleTopIconBar,
  onToggleLeftSideBar,
  themeMode,
  resolvedTheme,
  onSetThemeMode,
  onNavigate,
  onSelectWindow,
  onCloseAllWindows,
  viewMode,
  onSetViewMode,
  onOpenCommandPalette,
  onOpenQuickCreate,
  isSplitView = false,
  onToggleSplitView,
  onLockApp,
  activeUser,
  onOpenSecurityBackups,
  onOpenSettingsTab,
  onOpenAccountantTool,
  onOpenFormsModal,
  onOpenGlobalFind,
  onSeedSampleData,
  onSwitchCompany,
  onCheckForUpdates,
}) => {
  const [openMenu, setOpenMenu] = useState<string | null>(null);
  const [shortcutsModalOpen, setShortcutsModalOpen] = useState(false);
  const barRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (barRef.current && !barRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
      }
    };
    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  const runAction = (fn?: () => void) => {
    setOpenMenu(null);
    if (fn) fn();
  };

  const menus: { id: string; label: string; items: MenuItemDef[] }[] = [
    {
      id: "FILE",
      label: "File",
      items: [
        {
          label: "New / Create Another Company...",
          shortcut: "Ctrl+N",
          onClick: onSwitchCompany,
        },
        {
          label: "Open or Switch Company (Splash Screen)...",
          badge: "Multi-Co",
          onClick: onSwitchCompany,
        },
        {
          label: "Open or Restore QuickBooks File (.QBB / .QBW)...",
          shortcut: "Ctrl+O",
          badge: "QBB/QBW",
          onClick: () => onOpenSettingsTab("QB_IMPORT_EXPORT"),
        },
        {
          label: "Back Up Company (Encrypted .QBB)...",
          onClick: () => onOpenSettingsTab("QB_IMPORT_EXPORT"),
        },
        { divider: true },
        { header: "Utilities — Import & Export" },
        {
          label: "Import → IIF / Web Connect (.IIF / .QBO / .QBJ)...",
          onClick: () => onOpenSettingsTab("QB_IMPORT_EXPORT"),
        },
        {
          label: "Import → Bank Feeds (.QBO / .OFX / .QFX / .CSV)...",
          onClick: () =>
            onNavigate("BANKING", { bankingSubTab: "BANK_FEEDS" }),
        },
        {
          label: "Export → Lists & Transactions to IIF...",
          onClick: () => onOpenSettingsTab("QB_IMPORT_EXPORT"),
        },
        {
          label: "Accountant's Copy (Export / Import Adjusting Entries)...",
          onClick: () => onOpenAccountantTool?.("CLOSING_COPY"),
        },
        { divider: true },
        {
          label: "Print Forms & Check Queue...",
          onClick: () => onOpenFormsModal?.("CHECKS"),
        },
        {
          label: "Customize Form Templates...",
          onClick: () => onOpenFormsModal?.("TEMPLATES"),
        },
        { divider: true },
        {
          label: "Set Closing Date & Period Lock...",
          onClick: () => onOpenSettingsTab("SETTINGS"),
        },
        {
          label: "Security & Backups (Vault, Off-Site, Users)...",
          onClick: () => onNavigate("SECURITY_BACKUPS"),
        },
        { divider: true },
        {
          label: "Close Company (No Company Open Window)",
          onClick: onSwitchCompany,
        },
      ],
    },
    {
      id: "EDIT",
      label: "Edit",
      items: [
        {
          label: "Find... (Multi-Criteria Transaction Search)",
          shortcut: "Ctrl+F",
          onClick: onOpenGlobalFind,
        },
        { divider: true },
        {
          label: "Use Register",
          shortcut: "Ctrl+R",
          onClick: () => onNavigate("REGISTER"),
        },
        {
          label: "Make General Journal Entries...",
          shortcut: "Ctrl+G",
          onClick: () => onNavigate("JOURNAL"),
        },
        { divider: true },
        {
          label: "Audit Trail Log...",
          onClick: () => onOpenSettingsTab("AUDIT"),
        },
        {
          label: "Preferences & Company Settings...",
          onClick: () => onOpenSettingsTab("SETTINGS"),
        },
      ],
    },
    {
      id: "VIEW",
      label: "View",
      items: [
        {
          label: "Top Icon Bar",
          checked: showTopIconBar,
          onClick: onToggleTopIconBar,
        },
        {
          label: "Left Icon Bar (Open Window List & Balances)",
          checked: showLeftSideBar,
          onClick: onToggleLeftSideBar,
        },
        { divider: true },
        { header: "Appearance & OS Theme Sync" },
        {
          label: `Follow OS Theme (${
            resolvedTheme === "dark" ? "Dark" : "Light"
          })`,
          checked: themeMode === "system",
          onClick: () => onSetThemeMode("system"),
        },
        {
          label: "Light Desktop Mode",
          checked: themeMode === "light",
          onClick: () => onSetThemeMode("light"),
        },
        {
          label: "Dark Desktop Mode",
          checked: themeMode === "dark",
          onClick: () => onSetThemeMode("dark"),
        },
      ],
    },
    {
      id: "LISTS",
      label: "Lists",
      items: [
        {
          label: "Chart of Accounts",
          shortcut: "Ctrl+A",
          onClick: () => onNavigate("COA"),
        },
        {
          label: "Item List (Services, Non-Inventory & Inventory Parts)",
          onClick: () => onNavigate("ITEMS"),
        },
        {
          label: "Memorized Transaction List",
          shortcut: "Ctrl+T",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "MEMORIZED" }),
        },
        { divider: true },
        { header: "Customer & Vendor Profile Lists" },
        {
          label: "Sales Tax Code List",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "SALES_TAX" }),
        },
        {
          label: "Bank Feed Categorization Rules",
          onClick: () => onNavigate("BANKING", { bankingSubTab: "RULES" }),
        },
      ],
    },
    {
      id: "COMPANY",
      label: "Company",
      items: [
        {
          label: "Home Page",
          onClick: () => onNavigate("HOME"),
        },
        {
          label: "Company Information & Settings...",
          onClick: () => onOpenSettingsTab("SETTINGS"),
        },
        {
          label: "Set Closing Date / Period Lock...",
          onClick: () => onOpenSettingsTab("SETTINGS"),
        },
        {
          label: "Closing-Date Password & Reversing Void...",
          onClick: () => onOpenAccountantTool?.("CLOSING_COPY"),
        },
        { divider: true },
        {
          label: "Track Vehicle Mileage...",
          onClick: () => onOpenAccountantTool?.("MILEAGE"),
        },
        {
          label: "Multi-Currency & FX Revaluation...",
          onClick: () => onOpenAccountantTool?.("PAYROLL_FX"),
        },
        {
          label: "Batch Reclassify Transactions...",
          onClick: () => onOpenAccountantTool?.("RECLASSIFY"),
        },
        {
          label: "Verify Data & Rebuild Integrity...",
          onClick: () => onOpenAccountantTool?.("INTEGRITY"),
        },
        { divider: true },
        {
          label: "Make General Journal Entries...",
          shortcut: "Ctrl+G",
          onClick: () => onNavigate("JOURNAL"),
        },
        {
          label: "Memorized Transactions...",
          shortcut: "Ctrl+T",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "MEMORIZED" }),
        },
        {
          label: "Year-End Closing & Retained Earnings Rollover...",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "YEAR_END_CLOSE" }),
        },
        { divider: true },
        { header: "AI & QB Power Suite" },
        {
          label: "AI Agents & Copilot",
          badge: "AI",
          onClick: () => onNavigate("AI_AGENTS"),
        },
        {
          label: "Entity Centers & CRM",
          onClick: () =>
            onNavigate("POWER_SUITE", { powerSuiteTab: "CENTERS" }),
        },
        {
          label: "Batch Enter Transactions",
          onClick: () =>
            onNavigate("POWER_SUITE", { powerSuiteTab: "BATCH_ENTER" }),
        },
        {
          label: "Client Data Review & Cleanup",
          onClick: () =>
            onNavigate("POWER_SUITE", { powerSuiteTab: "CDR_CLEANUP" }),
        },
        {
          label: "Role Permissions (RBAC)",
          onClick: () => onNavigate("POWER_SUITE", { powerSuiteTab: "RBAC" }),
        },
        {
          label: "Branding & Automation (Templates, Pay Links)",
          onClick: () => onNavigate("BRANDING_AUTOMATION"),
        },
        {
          label: "Security & Backups (Vault, Off-Site, Users)",
          onClick: () => onNavigate("SECURITY_BACKUPS"),
        },
        {
          label: "Workflows & Jobs (CC, NSF, Amortization, Consolidated)",
          onClick: () => onNavigate("ACCOUNTING_JOBS"),
        },
        {
          label: "Enterprise Controls (Merge, Approvals, Custom Fields)",
          onClick: () => onNavigate("ENTERPRISE_CONTROLS"),
        },
      ],
    },
    {
      id: "CUSTOMERS",
      label: "Customers",
      items: [
        {
          label: "Customer Center",
          onClick: () => onNavigate("CUSTOMERS", { arSubTab: "CENTER" }),
        },
        {
          label: "QB Power Suite → Entity Centers & CRM",
          onClick: () =>
            onNavigate("POWER_SUITE", { powerSuiteTab: "CENTERS" }),
        },
        {
          label: "Branding & Automation (Templates, Pay Links, Reminders)",
          onClick: () => onNavigate("BRANDING_AUTOMATION"),
        },
        {
          label: "Workflows & Jobs → Retainers, WIP, Markup & Batch Invoicing",
          onClick: () => onNavigate("ACCOUNTING_JOBS"),
        },
        { divider: true },
        {
          label: "Create Estimates (Proposals / Quotes)",
          onClick: () => onNavigate("CUSTOMERS", { arSubTab: "ESTIMATES" }),
        },
        {
          label: "Create Invoices",
          shortcut: "Ctrl+I",
          onClick: () => onNavigate("CUSTOMERS", { arSubTab: "INVOICES" }),
        },
        {
          label: "Enter Sales Receipts",
          onClick: () =>
            onNavigate("CUSTOMERS", { arSubTab: "SALES_RECEIPTS" }),
        },
        {
          label: "Receive Payments",
          onClick: () => onNavigate("CUSTOMERS", { arSubTab: "PAYMENTS" }),
        },
        {
          label: "Create Credit Memos/Refunds",
          onClick: () => onNavigate("CUSTOMERS", { arSubTab: "CREDIT_MEMOS" }),
        },
        {
          label: "Record Deposits (Make Deposits)",
          onClick: () => onNavigate("CUSTOMERS", { arSubTab: "DEPOSITS" }),
        },
        { divider: true },
        {
          label: "Enter Time → Weekly Timesheet / Single Activity",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "TIME_TRACKING" }),
        },
      ],
    },
    {
      id: "VENDORS",
      label: "Vendors",
      items: [
        {
          label: "Vendor Center",
          onClick: () => onNavigate("VENDORS_AP", { apSubTab: "CENTER" }),
        },
        { divider: true },
        {
          label: "Create Purchase Orders",
          onClick: () =>
            onNavigate("VENDORS_AP", { apSubTab: "PURCHASE_ORDERS" }),
        },
        {
          label: "Enter Bills",
          onClick: () => onNavigate("VENDORS_AP", { apSubTab: "BILLS" }),
        },
        {
          label: "Pay Bills",
          onClick: () => onNavigate("VENDORS_AP", { apSubTab: "PAY_BILLS" }),
        },
        {
          label: "Enter Vendor Credits",
          onClick: () =>
            onNavigate("VENDORS_AP", { apSubTab: "VENDOR_CREDITS" }),
        },
        { divider: true },
        { header: "Inventory Activities" },
        {
          label: "Item List (Items & Services)",
          onClick: () => onNavigate("ITEMS"),
        },
        {
          label: "Inventory Valuation & Stock on Hand",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "INVENTORY" }),
        },
        {
          label: "Adjust Quantity/Value on Hand",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "INVENTORY" }),
        },
        {
          label: "Inventory Lots, Serials & SO→PO Drop-Ship...",
          onClick: () => onOpenAccountantTool?.("LOTS_DROPSHIP"),
        },
        {
          label: "Units of Measure (U/M) Sets...",
          onClick: () => onOpenAccountantTool?.("UOM"),
        },
        {
          label: "QB Power Suite → Multi-Warehouse Inventory",
          onClick: () =>
            onNavigate("POWER_SUITE", { powerSuiteTab: "WAREHOUSES" }),
        },
        {
          label: "Fulfillment & Payroll → Cycle Counts, Barcodes & Serials",
          onClick: () => onNavigate("INVENTORY_PAYROLL"),
        },
        {
          label: "Workflows & Jobs → Subcontractor COI & Compliance",
          onClick: () => onNavigate("ACCOUNTING_JOBS"),
        },
        { divider: true },
        { header: "Sales Tax & 1099s" },
        {
          label: "Sales Tax → Manage Sales Tax & Pay Sales Tax",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "SALES_TAX" }),
        },
        {
          label: "Print/E-file 1099s → 1099-NEC Summary",
          onClick: () => onNavigate("VENDORS_AP", { apSubTab: "CENTER" }),
        },
      ],
    },
    {
      id: "EMPLOYEES",
      label: "Employees",
      items: [
        {
          label: "Enter Time (Timesheet & Billable Activities)",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "TIME_TRACKING" }),
        },
        { divider: true },
        {
          label: "Pay Employees (Record Payroll Run)",
          onClick: () =>
            onNavigate("JOURNAL", {
              journalPresetSource: "PAYROLL",
              journalPresetMemo:
                "Semi-monthly Payroll Run & Tax Withholdings",
            }),
        },
        {
          label: "Pay Payroll Liabilities",
          onClick: () =>
            onNavigate("JOURNAL", {
              journalPresetSource: "TAX_PAYMENT",
              journalPresetMemo: "Remit Federal & State Payroll Taxes",
            }),
        },
        { divider: true },
        {
          label: "Payroll Tax Forms (Form 941, W-2 & 1099-NEC)...",
          onClick: () => onOpenAccountantTool?.("PAYROLL_FX"),
        },
        {
          label: "QB Power Suite → Payroll Tax & ACH",
          badge: "Pro",
          onClick: () =>
            onNavigate("POWER_SUITE", { powerSuiteTab: "PAYROLL_TAX" }),
        },
        {
          label: "Fulfillment & Payroll → Pay Stubs, Timesheets & WC",
          onClick: () => onNavigate("INVENTORY_PAYROLL"),
        },
      ],
    },
    {
      id: "BANKING",
      label: "Banking",
      items: [
        {
          label: "Write Checks",
          shortcut: "Ctrl+W",
          onClick: () => onNavigate("VENDORS_AP", { apSubTab: "CHECKS_CC" }),
        },
        {
          label: "Print Checks Queue...",
          onClick: () => onOpenFormsModal?.("CHECKS"),
        },
        {
          label: "Enter Credit Card Charges",
          onClick: () => onNavigate("VENDORS_AP", { apSubTab: "CHECKS_CC" }),
        },
        {
          label: "Make Deposits (Undeposited Funds)",
          onClick: () => onNavigate("CUSTOMERS", { arSubTab: "DEPOSITS" }),
        },
        {
          label: "Transfer Funds...",
          onClick: () =>
            onNavigate("BANKING", { bankingSubTab: "TRANSFERS" }),
        },
        { divider: true },
        {
          label: "Reconcile...",
          onClick: () =>
            onNavigate("BANKING", { bankingSubTab: "RECONCILE" }),
        },
        {
          label: "Use Register",
          shortcut: "Ctrl+R",
          onClick: () => onNavigate("REGISTER"),
        },
        { divider: true },
        { header: "Bank Feeds" },
        {
          label: "Bank Feeds Center (.QBO / .OFX / .CSV)",
          onClick: () =>
            onNavigate("BANKING", { bankingSubTab: "BANK_FEEDS" }),
        },
        {
          label: "Connect Live Bank (SimpleFIN / Plaid)...",
          onClick: () =>
            onNavigate("BANKING", { bankingSubTab: "LIVE_SYNC" }),
        },
        {
          label: "Bank Feed Categorization Rules",
          onClick: () => onNavigate("BANKING", { bankingSubTab: "RULES" }),
        },
        ...(viewMode === "BUSINESS"
          ? [
              { divider: true },
              { header: "QB Power Suite" },
              {
                label: "Batch Enter Transactions",
                onClick: () =>
                  onNavigate("POWER_SUITE", { powerSuiteTab: "BATCH_ENTER" }),
              },
              {
                label: "Loan Manager & Amortization",
                onClick: () =>
                  onNavigate("POWER_SUITE", { powerSuiteTab: "LOANS" }),
              },
              {
                label: "Workflows & Jobs → Credit Cards, NSF & Amortization",
                onClick: () => onNavigate("ACCOUNTING_JOBS"),
              },
            ]
          : []),
      ],
    },
    {
      id: "REPORTS",
      label: "Reports",
      items: [
        { header: "Company & Financial" },
        {
          label: "Profit & Loss Standard (with YoY Comparison)",
          onClick: () => onNavigate("REPORTS", { reportSubTab: "PNL" }),
        },
        {
          label: "Profit & Loss by Class",
          onClick: () =>
            onNavigate("REPORTS", { reportSubTab: "PNL_CLASS" }),
        },
        {
          label: "Balance Sheet Standard (with YoY Comparison)",
          onClick: () => onNavigate("REPORTS", { reportSubTab: "BS" }),
        },
        {
          label: "Statement of Cash Flows",
          onClick: () => onNavigate("REPORTS", { reportSubTab: "CF" }),
        },
        { divider: true },
        { header: "Jobs, Time & Mileage" },
        {
          label: "Job Profitability Summary",
          onClick: () =>
            onNavigate("REPORTS", { reportSubTab: "JOB_PROFITABILITY" }),
        },
        { divider: true },
        { header: "Customers & Vendors" },
        {
          label: "A/R Aging Summary & Detail",
          onClick: () => onNavigate("REPORTS", { reportSubTab: "AR_AGING" }),
        },
        {
          label: "A/P Aging Summary & Detail",
          onClick: () => onNavigate("REPORTS", { reportSubTab: "AP_AGING" }),
        },
        {
          label: "Sales Tax Liability Report",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "SALES_TAX" }),
        },
        {
          label: "Inventory Valuation Summary",
          onClick: () =>
            onNavigate("COMPANY_OPS", { opsSubTab: "INVENTORY" }),
        },
        { divider: true },
        { header: "Accountant & Taxes" },
        {
          label: "Trial Balance (SQLite vs DuckDB)",
          onClick: () => onNavigate("REPORTS", { reportSubTab: "TB" }),
        },
        {
          label: "General Ledger",
          onClick: () => onNavigate("REPORTS", { reportSubTab: "GL" }),
        },
        {
          label: "Audit Trail",
          onClick: () => onOpenSettingsTab("AUDIT"),
        },
        { divider: true },
        { header: "AI & Review" },
        {
          label: "AI Agents & Copilot",
          badge: "AI",
          onClick: () => onNavigate("AI_AGENTS"),
        },
        ...(viewMode === "BUSINESS"
          ? [
              {
                label: "QB Power Suite → Client Data Review & Cleanup",
                onClick: () =>
                  onNavigate("POWER_SUITE", { powerSuiteTab: "CDR_CLEANUP" }),
              },
            ]
          : []),
      ],
    },
    {
      id: "WINDOW",
      label: "Window",
      items: [
        {
          label: "Side-by-Side Split View",
          shortcut: "Alt+S",
          checked: isSplitView,
          onClick: () => onToggleSplitView?.(),
        },
        {
          label: "Close All Open Windows (Keep Home)",
          onClick: onCloseAllWindows,
        },
        { divider: true },
        { header: "Open Windows" },
        ...openWindows.map((w, idx) => ({
          label: `${idx + 1}  ${navLabels[w].shortLabel}`,
          checked: activeNav === w,
          onClick: () => onSelectWindow(w),
        })),
      ],
    },
    {
      id: "HELP",
      label: "Help",
      items: [
        {
          label: "QuickBooks Keyboard Shortcuts & Transition Guide...",
          shortcut: "F1",
          onClick: () => setShortcutsModalOpen(true),
        },
        {
          label: "Open / Import QuickBooks Company File (.QBB/.IIF)...",
          onClick: () => onOpenSettingsTab("QB_IMPORT_EXPORT"),
        },
        {
          label: "Check for Updates (GitHub)...",
          onClick: () => onCheckForUpdates?.(),
        },
        { divider: true },
        {
          label: "Load Sample Company Data",
          onClick: () => {
            void onSeedSampleData();
          },
        },
      ],
    },
  ];

  const iconBarButtons: {
    label: string;
    icon: React.ReactNode;
    active?: boolean;
    dividerAfter?: boolean;
    onClick: () => void;
  }[] = [
    {
      label: "Home",
      icon: <Home className="w-4 h-4 text-sky-400" />,
      active: activeNav === "HOME",
      dividerAfter: true,
      onClick: () => onNavigate("HOME"),
    },
    {
      label: "Customers",
      icon: <Users className="w-4 h-4 text-emerald-400" />,
      active: activeNav === "CUSTOMERS_AR",
      onClick: () => onNavigate("CUSTOMERS", { arSubTab: "CENTER" }),
    },
    {
      label: "Vendors",
      icon: <Building2 className="w-4 h-4 text-amber-400" />,
      active: activeNav === "VENDORS_AP",
      dividerAfter: true,
      onClick: () => onNavigate("VENDORS_AP", { apSubTab: "CENTER" }),
    },
    {
      label: "Invoices",
      icon: <FileText className="w-4 h-4 text-emerald-400" />,
      onClick: () => onNavigate("CUSTOMERS", { arSubTab: "INVOICES" }),
    },
    {
      label: "Receive Pmt",
      icon: <DollarSign className="w-4 h-4 text-sky-400" />,
      onClick: () => onNavigate("CUSTOMERS", { arSubTab: "PAYMENTS" }),
    },
    {
      label: "Deposits",
      icon: <Landmark className="w-4 h-4 text-indigo-400" />,
      dividerAfter: true,
      onClick: () => onNavigate("CUSTOMERS", { arSubTab: "DEPOSITS" }),
    },
    {
      label: "Enter Bills",
      icon: <Receipt className="w-4 h-4 text-amber-400" />,
      onClick: () => onNavigate("VENDORS_AP", { apSubTab: "BILLS" }),
    },
    {
      label: "Pay Bills",
      icon: <CheckCircle2 className="w-4 h-4 text-emerald-400" />,
      onClick: () => onNavigate("VENDORS_AP", { apSubTab: "PAY_BILLS" }),
    },
    {
      label: "Write Checks",
      icon: <CreditCard className="w-4 h-4 text-purple-400" />,
      dividerAfter: true,
      onClick: () => onNavigate("VENDORS_AP", { apSubTab: "CHECKS_CC" }),
    },
    {
      label: "Register",
      icon: <ScrollText className="w-4 h-4 text-sky-400" />,
      active: activeNav === "ACCOUNT_REGISTER",
      onClick: () => onNavigate("REGISTER"),
    },
    {
      label: "Bank Feeds",
      icon: <Wallet className="w-4 h-4 text-emerald-400" />,
      onClick: () => onNavigate("BANKING", { bankingSubTab: "BANK_FEEDS" }),
    },
    {
      label: "Reconcile",
      icon: <CheckCircle2 className="w-4 h-4 text-indigo-400" />,
      dividerAfter: true,
      onClick: () => onNavigate("BANKING", { bankingSubTab: "RECONCILE" }),
    },
    {
      label: "Inventory",
      icon: <Package className="w-4 h-4 text-amber-400" />,
      onClick: () => onNavigate("COMPANY_OPS", { opsSubTab: "INVENTORY" }),
    },
    {
      label: "Memorized",
      icon: <CalendarClock className="w-4 h-4 text-purple-400" />,
      onClick: () => onNavigate("COMPANY_OPS", { opsSubTab: "MEMORIZED" }),
    },
    {
      label: "Enter Time",
      icon: <Clock className="w-4 h-4 text-sky-400" />,
      dividerAfter: true,
      onClick: () =>
        onNavigate("COMPANY_OPS", { opsSubTab: "TIME_TRACKING" }),
    },
    {
      label: "Accts (COA)",
      icon: <FolderTree className="w-4 h-4 text-emerald-400" />,
      active: activeNav === "CHART_OF_ACCOUNTS",
      onClick: () => onNavigate("COA"),
    },
    {
      label: "Journal",
      icon: <Scale className="w-4 h-4 text-sky-400" />,
      active: activeNav === "JOURNAL_ENTRIES",
      onClick: () => onNavigate("JOURNAL"),
    },
    {
      label: "Reports",
      icon: <BarChart3 className="w-4 h-4 text-indigo-400" />,
      active: activeNav === "REPORTS",
      onClick: () => onNavigate("REPORTS", { reportSubTab: "PNL" }),
    },
    {
      label: "Dashboards",
      icon: <LayoutDashboard className="w-4 h-4 text-violet-400" />,
      active: activeNav === "DASHBOARDS",
      onClick: () => onNavigate("DASHBOARDS"),
    },
    {
      label: "Forecast & Vault",
      icon: <TrendingUp className="w-4 h-4 text-emerald-400" />,
      active: activeNav === "PLANNING",
      onClick: () => onNavigate("PLANNING", { planningSubTab: "FORECAST" }),
    },
    {
      label: "AI Agents",
      icon: <Bot className="w-4 h-4 text-violet-400" />,
      active: activeNav === "AI_AGENTS",
      onClick: () => onNavigate("AI_AGENTS"),
    },
    {
      label: "Power Suite",
      icon: <Briefcase className="w-4 h-4 text-amber-400" />,
      active: activeNav === "POWER_SUITE",
      onClick: () => onNavigate("POWER_SUITE", { powerSuiteTab: "CENTERS" }),
    },
  ];

  const personalIconBarButtons: typeof iconBarButtons = [
    {
      label: "Overview",
      icon: <Home className="w-4 h-4 text-violet-400" />,
      active: activeNav === "HOME",
      onClick: () => onNavigate("HOME"),
    },
    {
      label: "Dashboards",
      icon: <LayoutDashboard className="w-4 h-4 text-violet-300" />,
      active: activeNav === "DASHBOARDS",
      dividerAfter: true,
      onClick: () => onNavigate("DASHBOARDS"),
    },
    {
      label: "Checkbook",
      icon: <ScrollText className="w-4 h-4 text-sky-400" />,
      active: activeNav === "ACCOUNT_REGISTER",
      onClick: () => onNavigate("REGISTER"),
    },
    {
      label: "My Accounts",
      icon: <FolderTree className="w-4 h-4 text-emerald-400" />,
      active: activeNav === "CHART_OF_ACCOUNTS",
      dividerAfter: true,
      onClick: () => onNavigate("COA"),
    },
    {
      label: "Bank Sync",
      icon: <Wallet className="w-4 h-4 text-emerald-400" />,
      onClick: () => onNavigate("BANKING", { bankingSubTab: "LIVE_SYNC" }),
    },
    {
      label: "Reconcile",
      icon: <CheckCircle2 className="w-4 h-4 text-indigo-400" />,
      dividerAfter: true,
      onClick: () => onNavigate("BANKING", { bankingSubTab: "RECONCILE" }),
    },
    {
      label: "Forecast/Goals",
      icon: <TrendingUp className="w-4 h-4 text-emerald-400" />,
      active: activeNav === "PLANNING",
      onClick: () => onNavigate("PLANNING", { planningSubTab: "FORECAST" }),
    },
    {
      label: "Recurring",
      icon: <CalendarClock className="w-4 h-4 text-purple-400" />,
      onClick: () => onNavigate("COMPANY_OPS", { opsSubTab: "MEMORIZED" }),
    },
    {
      label: "Budgets",
      icon: <PieChart className="w-4 h-4 text-amber-400" />,
      dividerAfter: true,
      onClick: () => onNavigate("COMPANY_OPS", { opsSubTab: "BUDGETS" }),
    },
    {
      label: "Reports",
      icon: <BarChart3 className="w-4 h-4 text-indigo-400" />,
      active: activeNav === "REPORTS",
      onClick: () => onNavigate("REPORTS", { reportSubTab: "PNL" }),
    },
    {
      label: "AI Agents",
      icon: <Bot className="w-4 h-4 text-violet-400" />,
      active: activeNav === "AI_AGENTS",
      onClick: () => onNavigate("AI_AGENTS"),
    },
  ];

  const visibleMenus =
    viewMode === "PERSONAL"
      ? menus.filter((m) =>
          ["FILE", "VIEW", "LISTS", "BANKING", "REPORTS", "WINDOW", "HELP"].includes(
            m.id
          )
        )
      : menus;
  const visibleIconButtons =
    viewMode === "PERSONAL" ? personalIconBarButtons : iconBarButtons;

  return (
    <div ref={barRef} className="select-none shrink-0 z-40">
      {/* 1. Classic QuickBooks Desktop Top System Menu Bar */}
      <div className="h-8 px-3 bg-slate-900 border-b border-slate-800 flex items-center justify-between text-xs">
        <div className="flex items-center gap-0.5">
          {/* App Badge */}
          <div className="flex items-center gap-1.5 pr-3 mr-1 border-r border-slate-800">
            <span className="w-4 h-4 rounded bg-emerald-500 text-slate-950 font-black text-[10px] flex items-center justify-center">
              L
            </span>
            <span className="font-bold text-slate-100 tracking-tight text-[11px]">
              {companyName}
            </span>
          </div>

          {visibleMenus.map((menu) => {
            const isOpen = openMenu === menu.id;
            return (
              <div key={menu.id} className="relative">
                <button
                  type="button"
                  onClick={() => setOpenMenu(isOpen ? null : menu.id)}
                  onMouseEnter={() => {
                    if (openMenu) setOpenMenu(menu.id);
                  }}
                  className={`px-2.5 py-1 rounded text-[11px] font-medium transition cursor-pointer ${
                    isOpen
                      ? "bg-emerald-500 text-slate-950 font-semibold"
                      : "text-slate-200 hover:bg-slate-800"
                  }`}
                >
                  {menu.label}
                </button>

                {isOpen && (
                  <div className="absolute left-0 mt-1 w-72 rounded-xl bg-slate-900 border border-slate-700 shadow-2xl py-1.5 z-50">
                    {menu.items.map((item, idx) => {
                      if (item.divider) {
                        return (
                          <div
                            key={idx}
                            className="my-1 border-t border-slate-800"
                          />
                        );
                      }
                      if (item.header) {
                        return (
                          <div
                            key={idx}
                            className="px-3 py-1 text-[10px] font-bold uppercase tracking-wider text-slate-500"
                          >
                            {item.header}
                          </div>
                        );
                      }
                      return (
                        <button
                          key={idx}
                          type="button"
                          onClick={() => runAction(item.onClick)}
                          className="w-full px-3 py-1.5 text-left text-xs text-slate-200 hover:bg-emerald-500 hover:text-slate-950 flex items-center justify-between gap-3 group cursor-pointer transition-colors"
                        >
                          <span className="flex items-center gap-2 truncate">
                            {item.checked !== undefined && (
                              <span className="w-3.5 inline-flex justify-center">
                                {item.checked && (
                                  <Check className="w-3.5 h-3.5" />
                                )}
                              </span>
                            )}
                            <span className="truncate">{item.label}</span>
                          </span>
                          <span className="flex items-center gap-1.5 shrink-0">
                            {item.badge && (
                              <span className="px-1.5 py-0.2 rounded text-[9px] font-mono bg-emerald-500/20 text-emerald-300 group-hover:bg-slate-950/20 group-hover:text-slate-950">
                                {item.badge}
                              </span>
                            )}
                            {item.shortcut && (
                              <span className="text-[10px] font-mono text-slate-400 group-hover:text-slate-950/80">
                                {item.shortcut}
                              </span>
                            )}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>
            );
          })}
        </div>

        {/* Right Side: + New, Cmd Palette, Business/Personal Switcher, Switch Company, Lock, Settings & Theme */}
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => onOpenQuickCreate?.()}
            className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-emerald-500 hover:bg-emerald-400 text-[10px] font-bold text-slate-950 cursor-pointer shadow-xs"
            title="Quick Create Transaction (+ New · Alt+N)"
          >
            <Plus className="w-3 h-3" />
            <span>New</span>
          </button>

          <button
            type="button"
            onClick={() => onOpenCommandPalette?.()}
            className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded bg-slate-800/90 hover:bg-slate-700 text-[10px] font-mono text-slate-300 cursor-pointer border border-slate-700"
            title="Command Palette & Quick Log (Ctrl+K)"
          >
            <Search className="w-3 h-3 text-sky-400" />
            <span>Ctrl+K</span>
          </button>

          <button
            type="button"
            onClick={() =>
              onOpenSecurityBackups
                ? onOpenSecurityBackups()
                : onNavigate("SECURITY_BACKUPS")
            }
            className={`inline-flex items-center gap-1 px-2 py-0.5 rounded text-[10px] font-semibold cursor-pointer border transition ${
              activeUser
                ? "bg-emerald-500/15 hover:bg-emerald-500/25 text-emerald-300 border-emerald-500/35"
                : "bg-slate-800/90 hover:bg-slate-700 text-slate-300 border-slate-700"
            }`}
            title={
              activeUser
                ? `Signed in as ${activeUser.display_name || activeUser.username} (${activeUser.role}) — Click to manage Users & Security`
                : "Sign in or configure Security Vault & Users"
            }
          >
            {activeUser ? (
              <>
                <UserCheck className="w-3 h-3 text-emerald-400 shrink-0" />
                <span className="max-w-[140px] truncate">
                  {activeUser.username} · {activeUser.role}
                </span>
              </>
            ) : (
              <>
                <ShieldCheck className="w-3 h-3 text-sky-400 shrink-0" />
                <span>Sign In</span>
              </>
            )}
          </button>

          <button
            type="button"
            onClick={() => onLockApp?.()}
            className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800/90 hover:bg-slate-700 text-[10px] font-semibold text-amber-300 cursor-pointer border border-slate-700"
            title="Lock Application (Ctrl+Shift+L)"
          >
            <Lock className="w-2.5 h-2.5" />
          </button>

          <div
            className="inline-flex items-center p-0.5 rounded bg-slate-950 border border-slate-800 text-[10px]"
            title="Switch between Full Business Accounting and Simplified Personal Finance View"
          >
            <button
              type="button"
              onClick={() => onSetViewMode("BUSINESS")}
              className={`inline-flex items-center gap-1 px-2 py-0.5 rounded font-semibold cursor-pointer ${
                viewMode === "BUSINESS"
                  ? "bg-emerald-500 text-slate-950"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Building2 className="w-2.5 h-2.5" />
              Business
            </button>
            <button
              type="button"
              onClick={() => onSetViewMode("PERSONAL")}
              className={`inline-flex items-center gap-1 px-2 py-0.5 rounded font-semibold cursor-pointer ${
                viewMode === "PERSONAL"
                  ? "bg-violet-500 text-white"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <User className="w-2.5 h-2.5" />
              Personal
            </button>
          </div>

          <button
            onClick={onSwitchCompany}
            className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-emerald-500/15 hover:bg-emerald-500/25 text-[11px] font-semibold text-emerald-300 cursor-pointer border border-emerald-500/30"
            title="Switch or Create Company (No Company Open Splash Screen)"
          >
            <Building2 className="w-3 h-3 text-emerald-400" />
            Switch Company
          </button>

          <button
            onClick={() => setShortcutsModalOpen(true)}
            className="hidden md:inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800/80 hover:bg-slate-800 text-[10px] font-mono text-slate-300 cursor-pointer border border-slate-700/70"
            title="QuickBooks Keyboard Shortcuts"
          >
            <Keyboard className="w-3 h-3 text-emerald-400" />
            Shortcuts
          </button>

          <button
            onClick={() => onOpenSettingsTab("QB_IMPORT_EXPORT")}
            className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-[11px] font-medium text-slate-200 cursor-pointer border border-slate-700"
            title="Settings & QuickBooks Import/Export"
          >
            <Settings className="w-3 h-3 text-emerald-400" />
            Settings
          </button>

          <div className="inline-flex items-center p-0.5 rounded bg-slate-950 border border-slate-800 text-[10px]">
            <button
              onClick={() => onSetThemeMode("system")}
              title={`Follow OS Theme (Currently ${resolvedTheme})`}
              className={`inline-flex items-center gap-1 px-1.5 py-0.5 rounded font-medium cursor-pointer ${
                themeMode === "system"
                  ? "bg-emerald-500 text-slate-950 font-semibold"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Monitor className="w-2.5 h-2.5" />
              OS
            </button>
            <button
              onClick={() => onSetThemeMode("light")}
              title="Light Theme"
              className={`px-1 py-0.5 rounded cursor-pointer ${
                themeMode === "light"
                  ? "bg-emerald-500 text-slate-950"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Sun className="w-2.5 h-2.5" />
            </button>
            <button
              onClick={() => onSetThemeMode("dark")}
              title="Dark Theme"
              className={`px-1 py-0.5 rounded cursor-pointer ${
                themeMode === "dark"
                  ? "bg-emerald-500 text-slate-950"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Moon className="w-2.5 h-2.5" />
            </button>
          </div>
        </div>
      </div>

      {/* 2. Classic QuickBooks Desktop Top Icon Bar */}
      {showTopIconBar && (
        <div className="px-2 py-1 bg-slate-900/90 border-b border-slate-800 flex items-center gap-0.5 overflow-x-auto">
          {visibleIconButtons.map((btn, idx) => (
            <React.Fragment key={idx}>
              <button
                type="button"
                onClick={btn.onClick}
                className={`flex flex-col items-center justify-center px-2.5 py-1 rounded-lg min-w-[58px] transition cursor-pointer ${
                  btn.active
                    ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                    : "text-slate-300 hover:bg-slate-800 hover:text-white border border-transparent"
                }`}
              >
                {btn.icon}
                <span className="text-[10px] font-medium mt-0.5 whitespace-nowrap">
                  {btn.label}
                </span>
              </button>
              {btn.dividerAfter && (
                <div className="h-7 w-px bg-slate-800 mx-1 shrink-0" />
              )}
            </React.Fragment>
          ))}
        </div>
      )}

      {/* 3. Keyboard Shortcuts & QuickBooks Transition Modal */}
      {shortcutsModalOpen && (
        <div className="fixed inset-0 z-50 bg-slate-950/80 backdrop-blur-xs flex items-center justify-center p-4">
          <div className="bg-slate-900 border border-slate-800 rounded-2xl max-w-lg w-full p-5 shadow-2xl">
            <div className="flex items-center justify-between border-b border-slate-800 pb-3">
              <div className="flex items-center gap-2">
                <Keyboard className="w-4 h-4 text-emerald-400" />
                <h3 className="text-sm font-bold text-white">
                  QuickBooks Desktop Keyboard Shortcuts &amp; Menu Reference
                </h3>
              </div>
              <button
                onClick={() => setShortcutsModalOpen(false)}
                className="text-slate-400 hover:text-white cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="mt-3 space-y-2 text-xs">
              {[
                ["Ctrl + K", "Command Palette & Quick Log"],
                ["Ctrl + I", "Create Invoices (Customers → Create Invoices)"],
                ["Ctrl + J", "General Journal Entries"],
                ["Alt + W", "Write Checks (also Ctrl+Shift+W)"],
                ["Alt + A", "Chart of Accounts (also Ctrl+Shift+A)"],
                [
                  "Ctrl + T",
                  "Memorized Transaction List (Lists → Memorized Transaction List)",
                ],
                ["Ctrl + R", "Use Register (Banking → Use Register)"],
                [
                  "Ctrl + G",
                  "Make General Journal Entries (Company → Make General Journal Entries)",
                ],
                [
                  "Ctrl + O",
                  "Open / Import QuickBooks File (.QBB / .QBW / .IIF / .QBO)",
                ],
                ["Alt + N", "+ New Quick-Create Transaction Menu"],
                ["Alt + S", "Toggle Side-by-Side Split View"],
                ["Ctrl + Shift + L", "Lock Vault / Application"],
                ["Ctrl + Enter", "Save & New inside Invoice / Bill / Check / JE"],
                [
                  "Ctrl + Shift + Enter",
                  "Save & Close inside Invoice / Bill / Check / JE",
                ],
              ].map(([key, desc]) => (
                <div
                  key={key}
                  className="flex items-center justify-between py-1.5 px-2.5 rounded-lg bg-slate-950 border border-slate-800"
                >
                  <span className="text-slate-300">{desc}</span>
                  <kbd className="px-2 py-0.5 rounded bg-slate-800 border border-slate-700 font-mono text-[11px] text-emerald-400 shrink-0">
                    {key}
                  </kbd>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

