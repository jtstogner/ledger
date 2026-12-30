import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  ArrowLeftRight,
  BarChart3,
  BookOpen,
  Bot,
  Briefcase,
  Building2,
  Columns2,
  Database,
  FolderTree,
  Home,
  Landmark,
  Layers,
  LayoutDashboard,
  Lock,
  Monitor,
  Moon,
  Package,
  Palette,
  Plus,
  Scale,
  Search,
  Settings,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  Sun,
  TrendingUp,
  Truck,
  Upload,
  Users,
  Wallet,
  Workflow,
  X,
  Zap,
} from "lucide-react";
import {
  AccountWithBalance,
  ActiveUserSession,
  AppUpdateStatus,
  CompanyMetadata,
  formatCents,
  InitCompanyInput,
  JournalEntry,
  NewAccountInput,
  NewJournalEntryInput,
  SecurityVaultStatus,
  UpdateAccountInput,
  WorkspaceViewMode,
  todayIsoDate,
} from "./types/ledger";
import { ledgerApi } from "./lib/api";
import { useTheme } from "./lib/theme";
import {
  applyQuickBooksDateShortcut,
  evalQuickBooksMath,
} from "./lib/qbShortcuts";
import { HomeWorkflowView } from "./components/HomeWorkflowView";
import { PersonalFinanceView } from "./components/PersonalFinanceView";
import { DashboardBuilderView } from "./components/DashboardBuilderView";
import {
  PlanningAndToolsView,
  PlanningSubTab,
} from "./components/PlanningAndToolsView";
import { CommandPaletteModal } from "./components/CommandPaletteModal";
import { QuickCreateMenu } from "./components/QuickCreateMenu";
import { AppLockOverlay } from "./components/AppLockOverlay";
import { ChartOfAccountsView } from "./components/ChartOfAccountsView";
import { ArSubTab, CustomersArView } from "./components/CustomersArView";
import { ApSubTab, VendorsApView } from "./components/VendorsApView";
import { BankingSubTab, BankingView } from "./components/BankingView";
import { CompanyOpsSubTab, OperationsView } from "./components/OperationsView";
import { JournalEntriesView } from "./components/JournalEntriesView";
import { AccountRegisterView } from "./components/AccountRegisterView";
import { ReportSubTab, ReportsView } from "./components/ReportsView";
import { QuickBooksImportView } from "./components/QuickBooksImportView";
import { QuickBooksMenuBar } from "./components/QuickBooksMenuBar";
import { CompanySplashScreen } from "./components/CompanySplashScreen";
import { ItemsCenterView } from "./components/ItemsCenterView";
import { GlobalFindModal } from "./components/GlobalFindModal";
import { CheckPrintAndFormsModal } from "./components/CheckPrintAndFormsModal";
import {
  AccountantToolsModal,
  AccountantToolTab,
} from "./components/AccountantToolsModal";
import {
  CompanySettingsModal,
  SettingsTab,
} from "./components/CompanySettingsModal";
import { UpdateCheckModal } from "./components/UpdateCheckModal";
import { AiAgentCopilotView } from "./components/AiAgentCopilotView";
import {
  QbPowerSubTab,
  QbPowerSuiteView,
} from "./components/QbPowerSuiteView";
import { QuickZoomReportModal } from "./components/QuickZoomReportModal";
import { InvoiceBrandingAndAutomationPanel } from "./components/InvoiceBrandingAndAutomationPanel";
import { SecurityBackupsAuthView } from "./components/SecurityBackupsAuthView";
import { AccountingWorkflowsAndJobsView } from "./components/AccountingWorkflowsAndJobsView";
import { InventoryFulfillmentAndPayrollView } from "./components/InventoryFulfillmentAndPayrollView";
import { EnterpriseControlsView } from "./components/EnterpriseControlsView";

export type NavSection =
  | "HOME"
  | "CUSTOMERS_AR"
  | "VENDORS_AP"
  | "BANKING"
  | "COMPANY_OPS"
  | "CHART_OF_ACCOUNTS"
  | "ITEMS_LIST"
  | "JOURNAL_ENTRIES"
  | "ACCOUNT_REGISTER"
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
  | "QB_IMPORT";

const NAV_METADATA: Record<
  NavSection,
  { title: string; shortLabel: string }
> = {
  HOME: {
    title: "Home Page — QuickBooks Workflow Map",
    shortLabel: "Home",
  },
  CUSTOMERS_AR: {
    title: "Customers & Receivables Center (Estimates, Invoicing, Payments, Deposits)",
    shortLabel: "Customers & A/R",
  },
  VENDORS_AP: {
    title: "Vendors & Payables Center (POs, Bills, Pay Bills, Write Checks, 1099s)",
    shortLabel: "Vendors & A/P",
  },
  BANKING: {
    title: "Banking Center, Bank Feeds & Split-Pane Reconciliation",
    shortLabel: "Banking & Reconcile",
  },
  COMPANY_OPS: {
    title:
      "Inventory, Memorized Transactions, Sales Tax, Time & Year-End Closing",
    shortLabel: "Inventory, Tax & Closing",
  },
  CHART_OF_ACCOUNTS: {
    title: "Chart of Accounts",
    shortLabel: "Chart of Accounts",
  },
  ITEMS_LIST: {
    title: "Items & Services List (Services, Non-Inventory & Inventory Parts)",
    shortLabel: "Items & Services",
  },
  JOURNAL_ENTRIES: {
    title: "General Journal Entries (Double-Entry Ledger)",
    shortLabel: "General Journal",
  },
  ACCOUNT_REGISTER: {
    title: "Chronological Account Register",
    shortLabel: "Account Register",
  },
  REPORTS: {
    title: "Financial Statements & Reports (SQLite + DuckDB)",
    shortLabel: "Reports & Financials",
  },
  DASHBOARDS: {
    title: "Custom Dashboards & Widget Builder",
    shortLabel: "Dashboards",
  },
  PLANNING: {
    title: "Forecasting, Goals, Smart Alerts, Tags, Receipt Vault & Backups",
    shortLabel: "Forecast & Vault",
  },
  AI_AGENTS: {
    title: "AI Accounting Agents & Copilot",
    shortLabel: "AI Agents",
  },
  POWER_SUITE: {
    title:
      "QB Power Suite — Centers, Batch Enter, CDR, Payroll, Loans, Warehouses & RBAC",
    shortLabel: "QB Power Suite",
  },
  BRANDING_AUTOMATION: {
    title: "Invoice Branding, Pay-Now Links & Recurring Automation",
    shortLabel: "Branding & Automation",
  },
  SECURITY_BACKUPS: {
    title: "Security Vault, Off-Site Encrypted Backups & Users",
    shortLabel: "Security & Backups",
  },
  ACCOUNTING_JOBS: {
    title:
      "Workflows & Jobs — Credit Cards, NSF, Amortization, Consolidated, Retainers, WIP & COI",
    shortLabel: "Workflows & Jobs",
  },
  INVENTORY_PAYROLL: {
    title:
      "Fulfillment & Payroll — Cycle Counts, Barcodes, Drop-Ship, Serials, Pay Stubs, Timesheets & WC",
    shortLabel: "Fulfillment & Payroll",
  },
  ENTERPRISE_CONTROLS: {
    title:
      "Enterprise Controls — Merge Duplicates, Spend Approvals & Custom Fields",
    shortLabel: "Enterprise Controls",
  },
  QB_IMPORT: {
    title: "QuickBooks File Import, Staging & Migration Wizard",
    shortLabel: "QuickBooks Import / Export",
  },
};

export const App: React.FC = () => {
  const { mode, resolvedTheme, setMode } = useTheme();
  const [activeNav, setActiveNav] = useState<NavSection>("HOME");
  const [openWindows, setOpenWindows] = useState<NavSection[]>([
    "HOME",
    "CUSTOMERS_AR",
    "VENDORS_AP",
    "BANKING",
    "COMPANY_OPS",
    "CHART_OF_ACCOUNTS",
    "REPORTS",
  ]);
  const [arSubTab, setArSubTab] = useState<ArSubTab>("CENTER");
  const [apSubTab, setApSubTab] = useState<ApSubTab>("CENTER");
  const [bankingSubTab, setBankingSubTab] =
    useState<BankingSubTab>("RECONCILE");
  const [opsSubTab, setOpsSubTab] = useState<CompanyOpsSubTab>("INVENTORY");
  const [reportSubTab, setReportSubTab] = useState<ReportSubTab>("PNL");
  const [planningSubTab, setPlanningSubTab] =
    useState<PlanningSubTab>("FORECAST");
  const [powerSuiteInitialTab, setPowerSuiteInitialTab] =
    useState<QbPowerSubTab>("CENTERS");
  const [quickZoom, setQuickZoom] = useState<{
    open: boolean;
    accountId: string | null;
    accountLabel?: string;
    dateFrom?: string;
    dateTo?: string;
  }>({ open: false, accountId: null });
  const [company, setCompany] = useState<CompanyMetadata | null>(null);
  const [dbPath, setDbPath] = useState<string>("");
  const [accounts, setAccounts] = useState<AccountWithBalance[]>([]);
  const [entries, setEntries] = useState<JournalEntry[]>([]);
  const [nextJeNumber, setNextJeNumber] = useState<string>("JE-0001");
  const [selectedRegisterAccountId, setSelectedRegisterAccountId] =
    useState<string>("");
  const [selectedJournalEntryId, setSelectedJournalEntryId] = useState<
    string | null
  >(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [formsModalOpen, setFormsModalOpen] = useState(false);
  const [formsModalInitialTab, setFormsModalInitialTab] = useState<
    "CHECKS" | "TEMPLATES" | "ATTACHMENTS"
  >("CHECKS");
  const [accountantToolsOpen, setAccountantToolsOpen] = useState(false);
  const [accountantToolsInitialTab, setAccountantToolsInitialTab] =
    useState<AccountantToolTab>("RECLASSIFY");
  const [settingsInitialTab, setSettingsInitialTab] =
    useState<SettingsTab>("SETTINGS");
  const [settingsMenuOpen, setSettingsMenuOpen] = useState(false);
  const [showTopIconBar, setShowTopIconBar] = useState(true);
  const [showLeftSideBar, setShowLeftSideBar] = useState(true);
  const [leftBarTab, setLeftBarTab] = useState<
    "SHORTCUTS" | "BALANCES" | "WINDOWS"
  >("SHORTCUTS");
  const [sidebarBalanceSearch, setSidebarBalanceSearch] = useState("");
  const [splashOpen, setSplashOpen] = useState(true);
  const [globalFindOpen, setGlobalFindOpen] = useState(false);
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [quickCreateOpen, setQuickCreateOpen] = useState(false);
  const [splitNav, setSplitNav] = useState<NavSection | null>(null);
  const [appLocked, setAppLocked] = useState(false);
  const [vaultStatus, setVaultStatus] = useState<SecurityVaultStatus | null>(
    null
  );
  const [activeAppUser, setActiveAppUser] = useState<ActiveUserSession | null>(
    null
  );
  const [loading, setLoading] = useState(true);
  const [viewMode, setViewMode] = useState<WorkspaceViewMode>("BUSINESS");
  const [updateStatus, setUpdateStatus] = useState<AppUpdateStatus | null>(null);
  const [updateDismissed, setUpdateDismissed] = useState(false);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [skippedVersion, setSkippedVersion] = useState<string>(
    () => localStorage.getItem("ledger.skippedVersion") || ""
  );
  const autoPromptedVersionRef = useRef<string | null>(null);

  const applyViewMode = useCallback(
    (nextMode: WorkspaceViewMode, pathKey?: string) => {
      setViewMode(nextMode);
      const targetPath = pathKey ?? dbPath;
      if (targetPath) {
        localStorage.setItem(`ledger.viewMode::${targetPath}`, nextMode);
      }
      if (nextMode === "PERSONAL") {
        setActiveNav((curr) =>
          curr === "CUSTOMERS_AR" ||
          curr === "VENDORS_AP" ||
          curr === "ITEMS_LIST" ||
          curr === "JOURNAL_ENTRIES" ||
          curr === "POWER_SUITE" ||
          curr === "BRANDING_AUTOMATION" ||
          curr === "ACCOUNTING_JOBS" ||
          curr === "INVENTORY_PAYROLL" ||
          curr === "ENTERPRISE_CONTROLS"
            ? "HOME"
            : curr
        );
        setSplitNav((curr) =>
          curr === "CUSTOMERS_AR" ||
          curr === "VENDORS_AP" ||
          curr === "ITEMS_LIST" ||
          curr === "JOURNAL_ENTRIES" ||
          curr === "POWER_SUITE" ||
          curr === "BRANDING_AUTOMATION" ||
          curr === "ACCOUNTING_JOBS" ||
          curr === "INVENTORY_PAYROLL" ||
          curr === "ENTERPRISE_CONTROLS"
            ? null
            : curr
        );
      }
    },
    [dbPath]
  );

  const openSettingsTab = useCallback((tab: SettingsTab) => {
    setSettingsInitialTab(tab);
    setSettingsMenuOpen(false);
    setSettingsOpen(true);
  }, []);

  const openNavWindow = useCallback((section: NavSection) => {
    setOpenWindows((prev) =>
      prev.includes(section) ? prev : [...prev, section]
    );
    setActiveNav(section);
  }, []);

  const closeNavWindow = (section: NavSection, e: React.MouseEvent) => {
    e.stopPropagation();
    if (section === "HOME") return; // Keep Home anchored
    setSplitNav((curr) => (curr === section ? null : curr));
    setOpenWindows((prev) => {
      const next = prev.filter((item) => item !== section);
      if (activeNav === section) {
        setActiveNav(next[next.length - 1] ?? "HOME");
      }
      return next.length > 0 ? next : ["HOME"];
    });
  };

  const toggleSplitView = useCallback(() => {
    setSplitNav((curr) => {
      if (curr !== null) return null;
      const candidate: NavSection =
        activeNav === "ACCOUNT_REGISTER"
          ? "BANKING"
          : activeNav === "REPORTS"
          ? viewMode === "PERSONAL"
            ? "ACCOUNT_REGISTER"
            : "JOURNAL_ENTRIES"
          : "ACCOUNT_REGISTER";
      setOpenWindows((prev) =>
        prev.includes(candidate) ? prev : [...prev, candidate]
      );
      return candidate;
    });
  }, [activeNav, viewMode]);

  const openInSplitPane = useCallback((section: NavSection) => {
    setOpenWindows((prev) =>
      prev.includes(section) ? prev : [...prev, section]
    );
    setSplitNav(section);
  }, []);

  const swapSplitPanes = useCallback(() => {
    if (!splitNav) return;
    const prevPrimary = activeNav;
    setActiveNav(splitNav);
    setSplitNav(prevPrimary);
  }, [activeNav, splitNav]);

  const refreshAll = useCallback(async () => {
    const [status, accs, jes, nextNum, vault, user] = await Promise.all([
      ledgerApi.getCompanyStatus(),
      ledgerApi.listAccounts(true),
      ledgerApi.listJournalEntries("ALL"),
      ledgerApi.nextEntryNumber(),
      ledgerApi.getSecurityVaultStatus().catch(() => null),
      ledgerApi.getActiveAppUser().catch(() => null),
    ]);
    setCompany(status.company);
    setDbPath(status.db_path);
    setAccounts(accs);
    setEntries(jes);
    setNextJeNumber(nextNum);
    setVaultStatus(vault);
    setActiveAppUser(user);
    setSelectedRegisterAccountId((prev) => {
      if (prev && accs.some((a) => a.account.id === prev)) return prev;
      const defaultBank = accs.find((a) => a.account.code === "1000");
      return defaultBank?.account.id ?? accs[0]?.account.id ?? "";
    });
    const savedMode = localStorage.getItem(
      `ledger.viewMode::${status.db_path}`
    );
    if (savedMode === "PERSONAL" || savedMode === "BUSINESS") {
      setViewMode(savedMode);
    } else {
      const looksPersonal =
        accs.some(
          (a) =>
            a.account.name === "Personal Checking" ||
            a.account.name === "Groceries"
        ) &&
        !accs.some((a) => a.account.name === "Accounts Receivable (A/R)");
      setViewMode(looksPersonal ? "PERSONAL" : "BUSINESS");
    }
  }, []);

  const checkStartupAppLock = useCallback(async () => {
    try {
      const vault = await ledgerApi.getSecurityVaultStatus().catch(() => null);
      if (vault) {
        setVaultStatus(vault);
        if (vault.configured && !vault.unlocked) {
          setAppLocked(true);
          return;
        }
      }
      const locked = await ledgerApi.hasAppLockPin();
      if (locked) {
        setAppLocked(true);
      }
    } catch {
      // ignore
    }
  }, []);

  const handleLockApp = useCallback(async () => {
    if (vaultStatus?.configured) {
      try {
        const nextStatus = await ledgerApi.lockSecurityVault();
        setVaultStatus(nextStatus);
      } catch {
        // still lock UI overlay
      }
      setAppLocked(true);
      return;
    }
    const hasPin = await ledgerApi.hasAppLockPin();
    if (hasPin) {
      setAppLocked(true);
    } else {
      openNavWindow("SECURITY_BACKUPS");
    }
  }, [openNavWindow, vaultStatus?.configured]);

  const handleCreateQuickBackup = useCallback(async () => {
    await ledgerApi.createLocalBackup("palette_snapshot");
  }, []);

  useEffect(() => {
    refreshAll().finally(() => setLoading(false));
  }, [refreshAll]);

  const handleOpenRegister = (accountId: string) => {
    setSelectedRegisterAccountId(accountId);
    openNavWindow("ACCOUNT_REGISTER");
  };

  const handleInspectJournalEntry = (entryId: string) => {
    setSelectedJournalEntryId(entryId);
    openNavWindow("JOURNAL_ENTRIES");
  };

  const handleQuickZoomAccount = useCallback(
    (
      accountId: string,
      accountLabel?: string,
      dateFrom?: string,
      dateTo?: string
    ) => {
      setQuickZoom({
        open: true,
        accountId,
        accountLabel,
        dateFrom,
        dateTo,
      });
    },
    []
  );

  const handleWorkflowNavigate = useCallback(
    (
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
        | "PERSONAL"
        | "CUSTOMERS_AR"
        | "VENDORS"
        | "ACCOUNTS"
        | "CHART_OF_ACCOUNTS"
        | "JOURNAL_ENTRIES"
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
    ) => {
      if (options?.accountId) {
        setSelectedRegisterAccountId(options.accountId);
      }
      if (options?.reportSubTab) {
        setReportSubTab(options.reportSubTab);
      }
      if (options?.arSubTab) {
        setArSubTab(options.arSubTab);
      }
      if (options?.apSubTab) {
        setApSubTab(options.apSubTab);
      }
      if (options?.bankingSubTab) {
        setBankingSubTab(options.bankingSubTab);
      }
      if (options?.opsSubTab) {
        setOpsSubTab(options.opsSubTab);
      }
      if (options?.planningSubTab) {
        setPlanningSubTab(options.planningSubTab);
      }
      if (options?.powerSuiteTab) {
        setPowerSuiteInitialTab(options.powerSuiteTab);
      }
      if (tab === "QB_IMPORT") {
        openSettingsTab("QB_IMPORT_EXPORT");
        return;
      }
      if (tab === "PERSONAL") {
        applyViewMode("PERSONAL");
        openNavWindow("HOME");
        return;
      }
      const map: Record<
        Exclude<typeof tab, "QB_IMPORT" | "PERSONAL">,
        NavSection
      > = {
        HOME: "HOME",
        COA: "CHART_OF_ACCOUNTS",
        ACCOUNTS: "CHART_OF_ACCOUNTS",
        CHART_OF_ACCOUNTS: "CHART_OF_ACCOUNTS",
        ITEMS: "ITEMS_LIST",
        CUSTOMERS: "CUSTOMERS_AR",
        CUSTOMERS_AR: "CUSTOMERS_AR",
        VENDORS: "VENDORS_AP",
        VENDORS_AP: "VENDORS_AP",
        BANKING: "BANKING",
        COMPANY_OPS: "COMPANY_OPS",
        JOURNAL: "JOURNAL_ENTRIES",
        JOURNAL_ENTRIES: "JOURNAL_ENTRIES",
        REGISTER: "ACCOUNT_REGISTER",
        REPORTS: "REPORTS",
        DASHBOARDS: "DASHBOARDS",
        PLANNING: "PLANNING",
        AI_AGENTS: "AI_AGENTS",
        POWER_SUITE: "POWER_SUITE",
        BRANDING_AUTOMATION: "BRANDING_AUTOMATION",
        SECURITY_BACKUPS: "SECURITY_BACKUPS",
        ACCOUNTING_JOBS: "ACCOUNTING_JOBS",
        INVENTORY_PAYROLL: "INVENTORY_PAYROLL",
        ENTERPRISE_CONTROLS: "ENTERPRISE_CONTROLS",
      };
      openNavWindow(map[tab]);
    },
    [applyViewMode, openNavWindow, openSettingsTab]
  );

  // Global QuickBooks Desktop Keyboard Shortcuts (Ctrl+F, Ctrl+I, Ctrl+W, Ctrl+A, Ctrl+J, Ctrl+T, Ctrl+R, Ctrl+G, Ctrl+O)
  // Plus classic QuickBooks Date Shortcuts (T, +, -, M, H, Y, R) and inline math (+ - * /)
  const runUpdateCheck = useCallback(
    async (forceShowIfOffline = false) => {
      setCheckingUpdates(true);
      try {
        const res = await ledgerApi.checkForAppUpdates();
        if (!res.checked_offline || forceShowIfOffline) {
          setUpdateStatus(res);
        }
        const autoPromptEnabled =
          localStorage.getItem("ledger_auto_prompt_updates") !== "false";
        if (
          res.update_available &&
          res.latest_version !== skippedVersion &&
          autoPromptEnabled &&
          autoPromptedVersionRef.current !== res.latest_version
        ) {
          autoPromptedVersionRef.current = res.latest_version;
          setUpdateModalOpen(true);
        }
      } catch {
        // non-fatal
      } finally {
        setCheckingUpdates(false);
      }
    },
    [skippedVersion]
  );

  useEffect(() => {
    ledgerApi.processDueMemorizedTransactions(todayIsoDate()).catch(() => {});
    ledgerApi.runScheduledBackupNow(false).catch(() => {});
    void runUpdateCheck(false);
    const timer = window.setInterval(() => {
      void runUpdateCheck(false);
    }, 6 * 60 * 60 * 1000);
    return () => window.clearInterval(timer);
  }, [runUpdateCheck]);

  useEffect(() => {
    if (
      !vaultStatus?.configured ||
      !vaultStatus.unlocked ||
      vaultStatus.idle_timeout_minutes <= 0 ||
      appLocked
    ) {
      return;
    }
    const timeoutMs = vaultStatus.idle_timeout_minutes * 60 * 1000;
    let timerId: number | undefined;
    const resetTimer = () => {
      if (timerId !== undefined) {
        window.clearTimeout(timerId);
      }
      timerId = window.setTimeout(() => {
        void ledgerApi
          .lockSecurityVault()
          .then((status) => setVaultStatus(status))
          .catch(() => {})
          .finally(() => setAppLocked(true));
      }, timeoutMs);
    };
    resetTimer();
    const events: (keyof WindowEventMap)[] = [
      "mousemove",
      "keydown",
      "mousedown",
    ];
    for (const evt of events) {
      window.addEventListener(evt, resetTimer, { passive: true });
    }
    return () => {
      if (timerId !== undefined) {
        window.clearTimeout(timerId);
      }
      for (const evt of events) {
        window.removeEventListener(evt, resetTimer);
      }
    };
  }, [
    appLocked,
    vaultStatus?.configured,
    vaultStatus?.idle_timeout_minutes,
    vaultStatus?.unlocked,
  ]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const inputTarget = e.target as HTMLInputElement | null;
      if (
        inputTarget &&
        inputTarget.tagName === "INPUT" &&
        inputTarget.type === "date" &&
        !e.ctrlKey &&
        !e.metaKey &&
        !e.altKey
      ) {
        const nextDate = applyQuickBooksDateShortcut(inputTarget.value, e.key);
        if (nextDate) {
          e.preventDefault();
          const setter = Object.getOwnPropertyDescriptor(
            window.HTMLInputElement.prototype,
            "value"
          )?.set;
          setter?.call(inputTarget, nextDate);
          inputTarget.dispatchEvent(new Event("input", { bubbles: true }));
          return;
        }
      }
      if (
        inputTarget &&
        inputTarget.tagName === "INPUT" &&
        (inputTarget.type === "text" || inputTarget.type === "number") &&
        (e.key === "Enter" || e.key === "Tab")
      ) {
        const evaluated = evalQuickBooksMath(inputTarget.value);
        if (evaluated !== null) {
          const setter = Object.getOwnPropertyDescriptor(
            window.HTMLInputElement.prototype,
            "value"
          )?.set;
          setter?.call(inputTarget, evaluated);
          inputTarget.dispatchEvent(new Event("input", { bubbles: true }));
        }
      }
      const key = e.key.toLowerCase();
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && key === "k") {
        e.preventDefault();
        setCommandPaletteOpen((prev) => !prev);
        return;
      }
      const target = e.target as HTMLElement | null;
      const isEditable =
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable);
      if (isEditable) return;

      if ((e.ctrlKey || e.metaKey) && !e.altKey) {
        if (key === "f" && !e.shiftKey) {
          e.preventDefault();
          setGlobalFindOpen(true);
          return;
        }
        if (key === "i" && !e.shiftKey) {
          e.preventDefault();
          handleWorkflowNavigate("CUSTOMERS", { arSubTab: "INVOICES" });
          return;
        }
        if (key === "j" && !e.shiftKey) {
          e.preventDefault();
          handleWorkflowNavigate("JOURNAL_ENTRIES");
          return;
        }
        if (e.shiftKey && key === "w") {
          e.preventDefault();
          handleWorkflowNavigate("VENDORS_AP", { apSubTab: "CHECKS_CC" });
          return;
        }
        if (e.shiftKey && key === "a") {
          e.preventDefault();
          handleWorkflowNavigate("CHART_OF_ACCOUNTS");
          return;
        }
        if (e.shiftKey && key === "l") {
          e.preventDefault();
          void handleLockApp();
          return;
        }
        if (key === "w" && !e.shiftKey) {
          e.preventDefault();
          handleWorkflowNavigate("VENDORS_AP", { apSubTab: "CHECKS_CC" });
        } else if (key === "a" && !e.shiftKey) {
          e.preventDefault();
          handleWorkflowNavigate("COA");
        } else if (key === "t" && !e.shiftKey) {
          e.preventDefault();
          handleWorkflowNavigate("COMPANY_OPS", { opsSubTab: "MEMORIZED" });
        } else if (key === "r" && !e.shiftKey) {
          e.preventDefault();
          handleWorkflowNavigate("REGISTER");
        } else if (key === "g" && !e.shiftKey) {
          e.preventDefault();
          handleWorkflowNavigate("JOURNAL");
        } else if (key === "o" && !e.shiftKey) {
          e.preventDefault();
          openSettingsTab("QB_IMPORT_EXPORT");
        } else if (key === "n" && !e.shiftKey) {
          e.preventDefault();
          setSplashOpen(true);
        }
      } else if (e.altKey && !e.ctrlKey && !e.metaKey) {
        if (key === "w") {
          e.preventDefault();
          handleWorkflowNavigate("VENDORS_AP", { apSubTab: "CHECKS_CC" });
        } else if (key === "a") {
          e.preventDefault();
          handleWorkflowNavigate("CHART_OF_ACCOUNTS");
        } else if (key === "n") {
          e.preventDefault();
          setQuickCreateOpen((prev) => !prev);
        } else if (key === "s") {
          e.preventDefault();
          toggleSplitView();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleLockApp, handleWorkflowNavigate, openSettingsTab, toggleSplitView]);

  const handleCreateAccount = async (input: NewAccountInput) => {
    await ledgerApi.createAccount(input);
    await refreshAll();
  };

  const handleUpdateAccount = async (input: UpdateAccountInput) => {
    await ledgerApi.updateAccount(input);
    await refreshAll();
  };

  const handleCreateJournalEntry = async (input: NewJournalEntryInput) => {
    await ledgerApi.createJournalEntry(input);
    await refreshAll();
  };

  const handlePostDraft = async (entryId: string) => {
    await ledgerApi.postDraftEntry(entryId);
    await refreshAll();
  };

  const handleReverseEntry = async (entryId: string, reversalDate: string) => {
    await ledgerApi.reverseJournalEntry(entryId, reversalDate);
    await refreshAll();
  };

  const handleVoidEntry = async (entryId: string, reason: string) => {
    await ledgerApi.voidJournalEntry(entryId, reason);
    await refreshAll();
  };

  const handleReinitializeCompany = async (input: InitCompanyInput) => {
    await ledgerApi.initCompany(input);
    await refreshAll();
  };

  const handleUpdateClosingDate = async (closingDate: string | null) => {
    await ledgerApi.updateClosingDate(closingDate);
    await refreshAll();
  };

  const handleSeedSamples = async () => {
    await ledgerApi.seedSampleTransactions();
    await refreshAll();
  };

  // Key balance sheet accounts for QuickBooks "View Balances" panel
  const balanceAccounts = accounts.filter(
    (a) =>
      a.account.is_active &&
      (a.account.account_subtype === "Bank" ||
        a.account.account_subtype === "AccountsReceivable" ||
        a.account.account_subtype === "AccountsPayable" ||
        a.account.account_subtype === "CreditCard" ||
        a.account.account_subtype === "OtherCurrentAsset" ||
        a.account.account_subtype === "OtherCurrentLiability" ||
        a.account.account_subtype === "Inventory")
  );

  const personalAllowedWindows: NavSection[] = [
    "HOME",
    "BANKING",
    "COMPANY_OPS",
    "CHART_OF_ACCOUNTS",
    "ACCOUNT_REGISTER",
    "REPORTS",
    "DASHBOARDS",
    "PLANNING",
    "AI_AGENTS",
    "SECURITY_BACKUPS",
    "QB_IMPORT",
  ];
  const visibleOpenWindows =
    viewMode === "PERSONAL"
      ? openWindows.filter((w) => personalAllowedWindows.includes(w))
      : openWindows;

  const getWindowShortLabel = (win: NavSection): string => {
    if (viewMode === "PERSONAL") {
      switch (win) {
        case "HOME":
          return "Personal Overview";
        case "BANKING":
          return "Bank Sync & Reconcile";
        case "COMPANY_OPS":
          return "Recurring & Budgets";
        case "CHART_OF_ACCOUNTS":
          return "My Accounts";
        case "ACCOUNT_REGISTER":
          return "Checkbook";
        case "REPORTS":
          return "Net Worth & Spending";
        default:
          return NAV_METADATA[win].shortLabel;
      }
    }
    return NAV_METADATA[win].shortLabel;
  };

  if (splashOpen) {
    return (
      <CompanySplashScreen
        themeMode={mode}
        resolvedTheme={resolvedTheme}
        onSetThemeMode={setMode}
        onCompanyOpened={async (preferredMode) => {
          setLoading(true);
          await refreshAll();
          if (preferredMode) {
            const st = await ledgerApi.getCompanyStatus();
            applyViewMode(preferredMode, st.db_path);
          }
          await checkStartupAppLock();
          setActiveNav("HOME");
          setLoading(false);
          setSplashOpen(false);
        }}
        onOpenQbImportAfterSelect={async () => {
          setLoading(true);
          await refreshAll();
          setActiveNav("HOME");
          setLoading(false);
          setSplashOpen(false);
          openSettingsTab("QB_IMPORT_EXPORT");
        }}
      />
    );
  }

  return (
    <div className="h-screen bg-slate-950 text-slate-100 flex flex-col overflow-hidden">
      {/* 1. Classic QuickBooks Top Menu Bar + Top Icon Bar */}
      <QuickBooksMenuBar
        companyName={company?.name ?? "Ledger Desktop"}
        activeNav={activeNav}
        openWindows={openWindows}
        navLabels={NAV_METADATA}
        showTopIconBar={showTopIconBar}
        showLeftSideBar={showLeftSideBar}
        onToggleTopIconBar={() => setShowTopIconBar((prev) => !prev)}
        onToggleLeftSideBar={() => setShowLeftSideBar((prev) => !prev)}
        themeMode={mode}
        resolvedTheme={resolvedTheme}
        onSetThemeMode={setMode}
        onNavigate={handleWorkflowNavigate}
        activeUser={activeAppUser}
        onOpenSecurityBackups={() => openNavWindow("SECURITY_BACKUPS")}
        onSelectWindow={(win) => setActiveNav(win)}
        onCloseAllWindows={() => {
          setOpenWindows(["HOME"]);
          setActiveNav("HOME");
        }}
        viewMode={viewMode}
        onSetViewMode={(m) => applyViewMode(m)}
        onOpenCommandPalette={() => setCommandPaletteOpen(true)}
        onOpenQuickCreate={() => setQuickCreateOpen(true)}
        isSplitView={splitNav !== null}
        onToggleSplitView={toggleSplitView}
        onLockApp={() => void handleLockApp()}
        onOpenSettingsTab={openSettingsTab}
        onOpenAccountantTool={(tab) => {
          setAccountantToolsInitialTab(tab);
          setAccountantToolsOpen(true);
        }}
        onOpenFormsModal={(tab) => {
          setFormsModalInitialTab(tab);
          setFormsModalOpen(true);
        }}
        onOpenGlobalFind={() => setGlobalFindOpen(true)}
        onSeedSampleData={handleSeedSamples}
        onSwitchCompany={() => setSplashOpen(true)}
        onCheckForUpdates={() => {
          setUpdateModalOpen(true);
          void runUpdateCheck(true);
        }}
      />

      {/* 2. Below Menu & Icon Bar: Left Icon Bar + Main Multi-Window Workspace */}
      <div className="flex-1 flex min-h-0">
        {/* Classic QuickBooks Left Icon Bar (My Shortcuts | View Balances | Open Windows) */}
        {showLeftSideBar && (
          <aside className="w-64 bg-slate-900 border-r border-slate-800 flex flex-col justify-between shrink-0 overflow-hidden">
            <div className="flex-1 flex flex-col min-h-0">
              {/* Prominent QuickBooks Online + New Quick-Create Button */}
              <div className="px-2.5 pt-2.5 pb-1">
                <button
                  type="button"
                  onClick={() => setQuickCreateOpen(true)}
                  className="w-full flex items-center justify-center gap-2 py-2 px-3 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs shadow-md shadow-emerald-500/15 transition cursor-pointer"
                  title="Create Invoice, Check, Bill, Journal Entry, or Transfer (Alt+N)"
                >
                  <Plus className="w-4 h-4 stroke-[2.75]" />
                  <span>New</span>
                  <kbd className="ml-auto px-1.5 py-0.5 rounded bg-slate-950/15 text-[9px] font-mono">
                    Alt+N
                  </kbd>
                </button>
              </div>

              {/* QuickBooks Left Bar Mode Switcher */}
              <div className="p-2 border-b border-slate-800 bg-slate-950/60">
                <div className="grid grid-cols-3 gap-1 p-0.5 rounded-lg bg-slate-950 border border-slate-800 text-[10px] font-semibold">
                  <button
                    onClick={() => setLeftBarTab("SHORTCUTS")}
                    className={`py-1.5 px-1 rounded-md transition cursor-pointer ${
                      leftBarTab === "SHORTCUTS"
                        ? "bg-emerald-500 text-slate-950 font-bold"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Shortcuts
                  </button>
                  <button
                    onClick={() => setLeftBarTab("BALANCES")}
                    className={`py-1.5 px-1 rounded-md transition cursor-pointer ${
                      leftBarTab === "BALANCES"
                        ? "bg-emerald-500 text-slate-950 font-bold"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Balances
                  </button>
                  <button
                    onClick={() => setLeftBarTab("WINDOWS")}
                    className={`py-1.5 px-1 rounded-md transition cursor-pointer ${
                      leftBarTab === "WINDOWS"
                        ? "bg-emerald-500 text-slate-950 font-bold"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Windows ({visibleOpenWindows.length})
                  </button>
                </div>
              </div>

              {/* Active Company Status Strip */}
              {company && (
                <div className="mx-2.5 mt-2.5 px-3 py-2 rounded-xl bg-slate-950/90 border border-slate-800">
                  <div className="flex items-center justify-between text-[10px]">
                    <span className="font-semibold text-slate-200 truncate">
                      {company.name}
                    </span>
                    <span className="font-mono text-slate-400 shrink-0 ml-1">
                      {company.currency_code}
                    </span>
                  </div>
                  <div className="flex items-center justify-between mt-1 text-[10px] text-slate-400">
                    <span>Accounting Period</span>
                    {company.closing_date ? (
                      <span className="inline-flex items-center gap-1 text-amber-400 font-mono">
                        <Lock className="w-2.5 h-2.5" />≤ {company.closing_date}
                      </span>
                    ) : (
                      <span className="text-emerald-400 font-medium">
                        Open Period
                      </span>
                    )}
                  </div>
                </div>
              )}

              {/* Tab 1: My Shortcuts + Compact View Balances Preview */}
              {leftBarTab === "SHORTCUTS" && (
                <div className="flex-1 overflow-y-auto px-2.5 py-2.5 space-y-1">
                  <div className="px-2 pb-1 text-[10px] font-bold uppercase tracking-wider text-slate-500">
                    {viewMode === "PERSONAL" ? "Personal Finance" : "My Shortcuts"}
                  </div>

                  <button
                    onClick={() => openNavWindow("HOME")}
                    className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                      activeNav === "HOME"
                        ? "bg-emerald-500 text-slate-950 shadow-sm"
                        : "text-slate-300 hover:bg-slate-800/80"
                    }`}
                  >
                    <span className="flex items-center gap-2">
                      <Home className="w-3.5 h-3.5" />
                      {viewMode === "PERSONAL" ? "Personal Overview" : "Home Page"}
                    </span>
                  </button>

                  {viewMode === "BUSINESS" ? (
                    <>
                      <button
                        onClick={() => openNavWindow("CUSTOMERS_AR")}
                        className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                          activeNav === "CUSTOMERS_AR"
                            ? "bg-emerald-500 text-slate-950 shadow-sm"
                            : "text-slate-300 hover:bg-slate-800/80"
                        }`}
                      >
                        <span className="flex items-center gap-2">
                          <Users className="w-3.5 h-3.5" />
                          Customer Center
                        </span>
                        <span
                          className={`text-[9px] font-mono px-1.5 py-0.5 rounded ${
                            activeNav === "CUSTOMERS_AR"
                              ? "bg-slate-950/20 text-slate-950"
                              : "bg-emerald-500/15 text-emerald-400"
                          }`}
                        >
                          Ctrl+J
                        </span>
                      </button>

                      <button
                        onClick={() => openNavWindow("VENDORS_AP")}
                        className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                          activeNav === "VENDORS_AP"
                            ? "bg-emerald-500 text-slate-950 shadow-sm"
                            : "text-slate-300 hover:bg-slate-800/80"
                        }`}
                      >
                        <span className="flex items-center gap-2">
                          <Building2 className="w-3.5 h-3.5" />
                          Vendor Center
                        </span>
                        <span
                          className={`text-[9px] font-mono px-1.5 py-0.5 rounded ${
                            activeNav === "VENDORS_AP"
                              ? "bg-slate-950/20 text-slate-950"
                              : "bg-amber-500/15 text-amber-400"
                          }`}
                        >
                          A/P
                        </span>
                      </button>
                    </>
                  ) : null}

                  <button
                    onClick={() => openNavWindow("BANKING")}
                    className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                      activeNav === "BANKING"
                        ? "bg-emerald-500 text-slate-950 shadow-sm"
                        : "text-slate-300 hover:bg-slate-800/80"
                    }`}
                  >
                    <span className="flex items-center gap-2">
                      <Landmark className="w-3.5 h-3.5" />
                      {viewMode === "PERSONAL"
                        ? "Bank Sync & Reconcile"
                        : "Banking & Reconcile"}
                    </span>
                    <span
                      className={`text-[9px] font-mono px-1.5 py-0.5 rounded ${
                        activeNav === "BANKING"
                          ? "bg-slate-950/20 text-slate-950"
                          : "bg-sky-500/15 text-sky-400"
                      }`}
                    >
                      Feeds
                    </span>
                  </button>

                  <button
                    onClick={() => {
                      if (viewMode === "PERSONAL") {
                        setOpsSubTab("MEMORIZED");
                      }
                      openNavWindow("COMPANY_OPS");
                    }}
                    className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                      activeNav === "COMPANY_OPS"
                        ? "bg-emerald-500 text-slate-950 shadow-sm"
                        : "text-slate-300 hover:bg-slate-800/80"
                    }`}
                  >
                    <span className="flex items-center gap-2">
                      <Package className="w-3.5 h-3.5" />
                      {viewMode === "PERSONAL"
                        ? "Recurring Bills & Budgets"
                        : "Inventory, Tax & Closing"}
                    </span>
                    <span
                      className={`text-[9px] font-mono px-1.5 py-0.5 rounded ${
                        activeNav === "COMPANY_OPS"
                          ? "bg-slate-950/20 text-slate-950"
                          : "bg-purple-500/15 text-purple-400"
                      }`}
                    >
                      Ctrl+T
                    </span>
                  </button>

                  {viewMode === "BUSINESS" && (
                    <>
                      <button
                        onClick={() => setFormsModalOpen(true)}
                        className="w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold text-slate-300 hover:bg-slate-800/80 transition-colors cursor-pointer"
                      >
                        <span className="flex items-center gap-2">
                          <Layers className="w-3.5 h-3.5 text-sky-400" />
                          Print Checks &amp; Forms
                        </span>
                      </button>

                      <button
                        onClick={() => setAccountantToolsOpen(true)}
                        className="w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold text-slate-300 hover:bg-slate-800/80 transition-colors cursor-pointer"
                      >
                        <span className="flex items-center gap-2">
                          <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
                          Accountant Tools
                        </span>
                      </button>
                    </>
                  )}

                  <button
                    onClick={() => openNavWindow("CHART_OF_ACCOUNTS")}
                    className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                      activeNav === "CHART_OF_ACCOUNTS"
                        ? "bg-emerald-500 text-slate-950 shadow-sm"
                        : "text-slate-300 hover:bg-slate-800/80"
                    }`}
                  >
                    <span className="flex items-center gap-2">
                      <FolderTree className="w-3.5 h-3.5" />
                      {viewMode === "PERSONAL"
                        ? "Accounts & Categories"
                        : "Chart of Accounts"}
                    </span>
                    <span
                      className={`text-[9px] font-mono px-1.5 py-0.5 rounded ${
                        activeNav === "CHART_OF_ACCOUNTS"
                          ? "bg-slate-950/20 text-slate-950"
                          : "bg-slate-800 text-slate-400"
                      }`}
                    >
                      Ctrl+A
                    </span>
                  </button>

                  <button
                    onClick={() => openNavWindow("ACCOUNT_REGISTER")}
                    className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                      activeNav === "ACCOUNT_REGISTER"
                        ? "bg-emerald-500 text-slate-950 shadow-sm"
                        : "text-slate-300 hover:bg-slate-800/80"
                    }`}
                  >
                    <span className="flex items-center gap-2">
                      <BookOpen className="w-3.5 h-3.5" />
                      {viewMode === "PERSONAL"
                        ? "Checkbook Register"
                        : "Account Register"}
                    </span>
                    <span
                      className={`text-[9px] font-mono px-1.5 py-0.5 rounded ${
                        activeNav === "ACCOUNT_REGISTER"
                          ? "bg-slate-950/20 text-slate-950"
                          : "bg-slate-800 text-slate-400"
                      }`}
                    >
                      Ctrl+R
                    </span>
                  </button>

                  {viewMode === "BUSINESS" && (
                    <button
                      onClick={() => openNavWindow("JOURNAL_ENTRIES")}
                      className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                        activeNav === "JOURNAL_ENTRIES"
                          ? "bg-emerald-500 text-slate-950 shadow-sm"
                          : "text-slate-300 hover:bg-slate-800/80"
                      }`}
                    >
                      <span className="flex items-center gap-2">
                        <Scale className="w-3.5 h-3.5" />
                        General Journal
                      </span>
                      <span
                        className={`text-[9px] font-mono px-1.5 py-0.5 rounded ${
                          activeNav === "JOURNAL_ENTRIES"
                            ? "bg-slate-950/20 text-slate-950"
                            : "bg-slate-800 text-slate-400"
                        }`}
                      >
                        Ctrl+G
                      </span>
                    </button>
                  )}

                  <button
                    onClick={() => openNavWindow("REPORTS")}
                    className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                      activeNav === "REPORTS"
                        ? "bg-emerald-500 text-slate-950 shadow-sm"
                        : "text-slate-300 hover:bg-slate-800/80"
                    }`}
                  >
                    <span className="flex items-center gap-2">
                      <BarChart3 className="w-3.5 h-3.5" />
                      {viewMode === "PERSONAL"
                        ? "Net Worth & Spending"
                        : "Report Center"}
                    </span>
                  </button>

                  <button
                    onClick={() => openNavWindow("DASHBOARDS")}
                    className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                      activeNav === "DASHBOARDS"
                        ? "bg-emerald-500 text-slate-950 shadow-sm"
                        : "text-slate-300 hover:bg-slate-800/80"
                    }`}
                  >
                    <span className="flex items-center gap-2">
                      <LayoutDashboard className="w-3.5 h-3.5 text-violet-400" />
                      Dashboards &amp; Widgets
                    </span>
                  </button>

                  <button
                    onClick={() => openNavWindow("PLANNING")}
                    className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                      activeNav === "PLANNING"
                        ? "bg-emerald-500 text-slate-950 shadow-sm"
                        : "text-slate-300 hover:bg-slate-800/80"
                    }`}
                  >
                    <span className="flex items-center gap-2">
                      <Sparkles className="w-3.5 h-3.5 text-emerald-400" />
                      Forecast, Goals &amp; Vault
                    </span>
                  </button>

                  <button
                    onClick={() => openNavWindow("AI_AGENTS")}
                    className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                      activeNav === "AI_AGENTS"
                        ? "bg-emerald-500 text-slate-950 shadow-sm"
                        : "text-slate-300 hover:bg-slate-800/80"
                    }`}
                  >
                    <span className="flex items-center gap-2">
                      <Bot
                        className={`w-3.5 h-3.5 ${
                          activeNav === "AI_AGENTS"
                            ? "text-slate-950"
                            : "text-violet-400"
                        }`}
                      />
                      AI Agents &amp; Copilot
                    </span>
                    <span
                      className={`text-[9px] font-mono px-1.5 py-0.5 rounded ${
                        activeNav === "AI_AGENTS"
                          ? "bg-slate-950/20 text-slate-950"
                          : "bg-violet-500/15 text-violet-400"
                      }`}
                    >
                      AI
                    </span>
                  </button>

                  {viewMode === "BUSINESS" && (
                    <button
                      onClick={() => openNavWindow("POWER_SUITE")}
                      title="Centers, Payroll, Loans, Warehouses, Cleanup & RBAC"
                      className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                        activeNav === "POWER_SUITE"
                          ? "bg-emerald-500 text-slate-950 shadow-sm"
                          : "text-slate-300 hover:bg-slate-800/80"
                      }`}
                    >
                      <span className="flex items-center gap-2 truncate">
                        <Briefcase
                          className={`w-3.5 h-3.5 shrink-0 ${
                            activeNav === "POWER_SUITE"
                              ? "text-slate-950"
                              : "text-amber-400"
                          }`}
                        />
                        <span className="truncate">QB Power Suite</span>
                      </span>
                      <span
                        className={`text-[9px] font-mono px-1.5 py-0.5 rounded shrink-0 ${
                          activeNav === "POWER_SUITE"
                            ? "bg-slate-950/20 text-slate-950"
                            : "bg-amber-500/15 text-amber-400"
                        }`}
                      >
                        Pro
                      </span>
                    </button>
                  )}

                  {viewMode === "BUSINESS" && (
                    <>
                      <button
                        onClick={() => openNavWindow("BRANDING_AUTOMATION")}
                        title="Invoice Templates, Pay-Now Links & Recurring Reminders"
                        className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                          activeNav === "BRANDING_AUTOMATION"
                            ? "bg-emerald-500 text-slate-950 shadow-sm"
                            : "text-slate-300 hover:bg-slate-800/80"
                        }`}
                      >
                        <span className="flex items-center gap-2 truncate">
                          <Palette
                            className={`w-3.5 h-3.5 shrink-0 ${
                              activeNav === "BRANDING_AUTOMATION"
                                ? "text-slate-950"
                                : "text-pink-400"
                            }`}
                          />
                          <span className="truncate">
                            Branding &amp; Automation
                          </span>
                        </span>
                      </button>

                      <button
                        onClick={() => openNavWindow("ACCOUNTING_JOBS")}
                        title="Credit Cards, NSF, Amortization, Consolidated, Retainers, WIP & COI"
                        className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                          activeNav === "ACCOUNTING_JOBS"
                            ? "bg-emerald-500 text-slate-950 shadow-sm"
                            : "text-slate-300 hover:bg-slate-800/80"
                        }`}
                      >
                        <span className="flex items-center gap-2 truncate">
                          <Workflow
                            className={`w-3.5 h-3.5 shrink-0 ${
                              activeNav === "ACCOUNTING_JOBS"
                                ? "text-slate-950"
                                : "text-sky-400"
                            }`}
                          />
                          <span className="truncate">Workflows &amp; Jobs</span>
                        </span>
                      </button>

                      <button
                        onClick={() => openNavWindow("INVENTORY_PAYROLL")}
                        title="Cycle Counts, Barcodes, Drop-Ship, Serials, Pay Stubs, Timesheets & WC"
                        className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                          activeNav === "INVENTORY_PAYROLL"
                            ? "bg-emerald-500 text-slate-950 shadow-sm"
                            : "text-slate-300 hover:bg-slate-800/80"
                        }`}
                      >
                        <span className="flex items-center gap-2 truncate">
                          <Truck
                            className={`w-3.5 h-3.5 shrink-0 ${
                              activeNav === "INVENTORY_PAYROLL"
                                ? "text-slate-950"
                                : "text-indigo-400"
                            }`}
                          />
                          <span className="truncate">
                            Fulfillment &amp; Payroll
                          </span>
                        </span>
                      </button>

                      <button
                        onClick={() => openNavWindow("ENTERPRISE_CONTROLS")}
                        title="Merge Duplicates, Spend Approval Workflows & Custom Fields"
                        className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                          activeNav === "ENTERPRISE_CONTROLS"
                            ? "bg-emerald-500 text-slate-950 shadow-sm"
                            : "text-slate-300 hover:bg-slate-800/80"
                        }`}
                      >
                        <span className="flex items-center gap-2 truncate">
                          <SlidersHorizontal
                            className={`w-3.5 h-3.5 shrink-0 ${
                              activeNav === "ENTERPRISE_CONTROLS"
                                ? "text-slate-950"
                                : "text-amber-400"
                            }`}
                          />
                          <span className="truncate">Enterprise Controls</span>
                        </span>
                      </button>
                    </>
                  )}

                  <button
                    onClick={() => openNavWindow("SECURITY_BACKUPS")}
                    title="Security Vault, Off-Site Encrypted Backups & Users"
                    className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                      activeNav === "SECURITY_BACKUPS"
                        ? "bg-emerald-500 text-slate-950 shadow-sm"
                        : "text-slate-300 hover:bg-slate-800/80"
                    }`}
                  >
                    <span className="flex items-center gap-2 truncate">
                      <ShieldCheck
                        className={`w-3.5 h-3.5 shrink-0 ${
                          activeNav === "SECURITY_BACKUPS"
                            ? "text-slate-950"
                            : "text-emerald-400"
                        }`}
                      />
                      <span className="truncate">Security &amp; Backups</span>
                    </span>
                  </button>

                  {/* Compact QuickBooks "View Balances" Mini-Panel */}
                  <div className="pt-3 mt-2 border-t border-slate-800/80">
                    <div className="px-2 pb-1.5 flex items-center justify-between">
                      <span className="text-[10px] font-bold uppercase tracking-wider text-slate-500">
                        View Balances
                      </span>
                      <button
                        onClick={() => setLeftBarTab("BALANCES")}
                        className="text-[10px] text-emerald-400 hover:underline cursor-pointer"
                      >
                        All ({balanceAccounts.length})
                      </button>
                    </div>
                    <div className="space-y-1">
                      {balanceAccounts.slice(0, 5).map((acc) => (
                        <button
                          key={acc.account.id}
                          onClick={() => handleOpenRegister(acc.account.id)}
                          title="Click to open Account Register"
                          className="w-full px-2 py-1.5 rounded-lg bg-slate-950/70 hover:bg-slate-800/80 border border-slate-800/60 flex items-center justify-between text-[11px] cursor-pointer transition"
                        >
                          <span className="truncate text-slate-300 pr-2">
                            {acc.account.name}
                          </span>
                          <span className="font-mono font-semibold text-emerald-300 shrink-0">
                            {formatCents(acc.balance_cents)}
                          </span>
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              )}

              {/* Tab 2: Full QuickBooks "View Balances" List */}
              {leftBarTab === "BALANCES" && (
                <div className="flex-1 overflow-y-auto px-2.5 py-2.5 space-y-1.5">
                  <div className="px-2 pb-1 flex items-center justify-between">
                    <span className="text-[10px] font-bold uppercase tracking-wider text-slate-500">
                      Key Account Balances
                    </span>
                    <Wallet className="w-3.5 h-3.5 text-emerald-400" />
                  </div>
                  <div className="relative mb-2">
                    <Search className="w-3 h-3 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                    <input
                      type="text"
                      value={sidebarBalanceSearch}
                      onChange={(e) => setSidebarBalanceSearch(e.target.value)}
                      placeholder="Filter accounts..."
                      className="w-full pl-7 pr-6 py-1 rounded-lg bg-slate-950 border border-slate-800 text-[11px] text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                    />
                    {sidebarBalanceSearch && (
                      <button
                        type="button"
                        onClick={() => setSidebarBalanceSearch("")}
                        className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                      >
                        <X className="w-3 h-3" />
                      </button>
                    )}
                  </div>
                  {balanceAccounts
                    .filter((acc) => {
                      const q = sidebarBalanceSearch.trim().toLowerCase();
                      if (!q) return true;
                      return (
                        acc.account.name.toLowerCase().includes(q) ||
                        acc.account.code.toLowerCase().includes(q) ||
                        acc.account.description.toLowerCase().includes(q) ||
                        acc.account.account_subtype.toLowerCase().includes(q) ||
                        formatCents(acc.balance_cents).toLowerCase().includes(q)
                      );
                    })
                    .map((acc) => (
                      <button
                        key={acc.account.id}
                        onClick={() => handleOpenRegister(acc.account.id)}
                        className="w-full p-2 rounded-lg bg-slate-950/80 hover:bg-slate-800 border border-slate-800 text-left cursor-pointer transition"
                      >
                        <div className="flex items-center justify-between text-xs font-medium text-slate-200">
                          <span className="truncate">{acc.account.name}</span>
                          <span className="font-mono font-semibold text-emerald-300 ml-2 shrink-0">
                            {formatCents(acc.balance_cents)}
                          </span>
                        </div>
                        <div className="flex items-center justify-between mt-0.5 text-[10px] text-slate-500">
                          <span className="font-mono">#{acc.account.code}</span>
                          <span>{acc.account.account_subtype}</span>
                        </div>
                      </button>
                    ))}
                </div>
              )}

              {/* Tab 3: QuickBooks Vertical "Open Window List" */}
              {leftBarTab === "WINDOWS" && (
                <div className="flex-1 overflow-y-auto px-2.5 py-2.5 space-y-1">
                  <div className="px-2 pb-1 flex items-center justify-between">
                    <span className="text-[10px] font-bold uppercase tracking-wider text-slate-500">
                      Open Window List
                    </span>
                    <Layers className="w-3.5 h-3.5 text-sky-400" />
                  </div>
                  {visibleOpenWindows.map((win) => {
                    const active = activeNav === win;
                    return (
                      <div
                        key={win}
                        onClick={() => setActiveNav(win)}
                        className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-medium cursor-pointer transition ${
                          active
                            ? "bg-emerald-500 text-slate-950 font-semibold"
                            : "text-slate-300 hover:bg-slate-800"
                        }`}
                      >
                        <span className="truncate">
                          {getWindowShortLabel(win)}
                        </span>
                        {win !== "HOME" && (
                          <button
                            onClick={(e) => closeNavWindow(win, e)}
                            className={`p-0.5 rounded ${
                              active
                                ? "hover:bg-slate-950/20 text-slate-950"
                                : "hover:text-rose-400 text-slate-400"
                            }`}
                            title="Close Window"
                          >
                            <X className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            {/* Bottom Storage Engine Telemetry & Settings Button */}
            <div className="p-2.5 border-t border-slate-800 space-y-2">
              <div className="p-2 rounded-xl bg-slate-950/80 border border-slate-800/80 space-y-1 text-[10px]">
                <div className="flex items-center justify-between text-slate-400">
                  <span className="inline-flex items-center gap-1">
                    <Database className="w-3 h-3 text-sky-400" />
                    OLTP Store
                  </span>
                  <span className="font-mono text-sky-300">SQLite WAL</span>
                </div>
                <div className="flex items-center justify-between text-slate-400">
                  <span className="inline-flex items-center gap-1">
                    <Zap className="w-3 h-3 text-amber-400" />
                    OLAP Reports
                  </span>
                  <span className="font-mono text-amber-300">DuckDB Engine</span>
                </div>
              </div>

              <button
                onClick={() => openSettingsTab("QB_IMPORT_EXPORT")}
                className="w-full flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 transition-colors cursor-pointer"
              >
                <Settings className="w-3.5 h-3.5 text-emerald-400" />
                Settings &amp; QB Import/Export
              </button>
            </div>
          </aside>
        )}

        {/* Main Content Area */}
        <main className="flex-1 flex flex-col min-w-0 min-h-0">
          {/* QuickBooks Open Window Tab Bar */}
          <div className="h-9 px-3 bg-slate-950 border-b border-slate-800 flex items-center justify-between gap-2 overflow-x-auto shrink-0">
            <div className="flex items-center gap-1.5">
              <span className="text-[10px] font-mono uppercase tracking-wider text-slate-500 mr-1">
                Open Windows:
              </span>
              {visibleOpenWindows.map((win) => {
                const active = activeNav === win;
                const isInRightPane = splitNav === win;
                return (
                  <div
                    key={win}
                    onClick={() => setActiveNav(win)}
                    className={`group inline-flex items-center gap-1 px-2.5 py-0.5 rounded text-xs font-medium cursor-pointer transition ${
                      active
                        ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                        : isInRightPane
                        ? "bg-sky-500/15 text-sky-300 border border-sky-500/30"
                        : "bg-slate-900 text-slate-400 hover:text-slate-200 border border-slate-800"
                    }`}
                  >
                    <span>{getWindowShortLabel(win)}</span>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        openInSplitPane(win);
                      }}
                      className={`opacity-0 group-hover:opacity-80 hover:!opacity-100 p-0.5 rounded ${
                        isInRightPane ? "!opacity-100 text-sky-400" : "text-slate-400 hover:text-sky-400"
                      }`}
                      title="Open in Right Split Pane"
                    >
                      <Columns2 className="w-3 h-3" />
                    </button>
                    {win !== "HOME" && (
                      <button
                        onClick={(e) => closeNavWindow(win, e)}
                        className="opacity-60 hover:opacity-100 hover:text-rose-400"
                        title="Close Window"
                      >
                        <X className="w-3 h-3" />
                      </button>
                    )}
                  </div>
                );
              })}
            </div>

            <div className="flex items-center gap-1.5 shrink-0 relative">
              {updateStatus?.update_available &&
                !updateDismissed &&
                skippedVersion !== updateStatus.latest_version && (
                <div className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-emerald-500/20 border border-emerald-500/40 text-emerald-300 text-[11px] font-semibold">
                  <button
                    type="button"
                    onClick={() => setUpdateModalOpen(true)}
                    className="hover:underline cursor-pointer"
                  >
                    Update v{updateStatus.latest_version} Available
                  </button>
                  <button
                    type="button"
                    onClick={() => setUpdateDismissed(true)}
                    className="ml-1 hover:text-white cursor-pointer"
                    title="Dismiss Update Notice"
                  >
                    ×
                  </button>
                </div>
              )}
              <button
                type="button"
                onClick={toggleSplitView}
                className={`inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded text-[11px] font-semibold border transition cursor-pointer ${
                  splitNav !== null
                    ? "bg-sky-500/20 text-sky-300 border-sky-500/40"
                    : "bg-slate-900 text-slate-300 hover:bg-slate-800 border-slate-700"
                }`}
                title="Toggle Side-by-Side Split View (Alt+S)"
              >
                <Columns2 className="w-3 h-3" />
                <span>{splitNav !== null ? "Split On" : "Split View"}</span>
              </button>
              {splitNav !== null && (
                <>
                  <button
                    type="button"
                    onClick={swapSplitPanes}
                    className="inline-flex items-center gap-1 px-2 py-0.5 rounded text-[11px] bg-slate-900 hover:bg-slate-800 text-slate-300 border border-slate-700 cursor-pointer"
                    title="Swap Left & Right Panes"
                  >
                    <ArrowLeftRight className="w-3 h-3" />
                    Swap
                  </button>
                  <button
                    type="button"
                    onClick={() => setSplitNav(null)}
                    className="inline-flex items-center gap-1 px-2 py-0.5 rounded text-[11px] bg-slate-900 hover:bg-rose-950/60 text-slate-300 hover:text-rose-300 border border-slate-700 cursor-pointer"
                    title="Close Split View"
                  >
                    <X className="w-3 h-3" />
                  </button>
                </>
              )}
              {settingsMenuOpen && (
                <div className="absolute right-0 top-7 w-64 rounded-xl bg-slate-900 border border-slate-700 shadow-2xl py-1.5 z-50 text-xs">
                  <button
                    onClick={() => openSettingsTab("QB_IMPORT_EXPORT")}
                    className="w-full px-3.5 py-2 text-left text-slate-200 hover:bg-slate-800 flex items-center gap-2 cursor-pointer"
                  >
                    <Upload className="w-3.5 h-3.5 text-emerald-400" />
                    <div>
                      <div className="font-semibold text-white">
                        QuickBooks Import / Export
                      </div>
                      <div className="text-[10px] text-slate-400">
                        Open .QBB, .QBW, .IIF, .QBO, .QBJ
                      </div>
                    </div>
                  </button>
                </div>
              )}
            </div>
          </div>

          {/* Workspace Subheader */}
          {activeNav !== "HOME" &&
            activeNav !== "QB_IMPORT" &&
            activeNav !== "BANKING" &&
            activeNav !== "COMPANY_OPS" && (
              <header className="h-12 px-6 bg-slate-900/60 border-b border-slate-800 flex items-center justify-between shrink-0">
                <div>
                  <h1 className="text-sm font-bold text-slate-100">
                    {NAV_METADATA[activeNav].title}
                  </h1>
                  <p className="text-[10px] text-slate-400">
                    {dbPath || "Local Company Database"}
                  </p>
                </div>

                <div className="flex items-center gap-2">
                  {viewMode === "BUSINESS" ? (
                    <button
                      onClick={() => openNavWindow("JOURNAL_ENTRIES")}
                      className="px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 cursor-pointer"
                    >
                      + Make Journal Entry (Ctrl+G)
                    </button>
                  ) : (
                    <button
                      onClick={() => openNavWindow("HOME")}
                      className="px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 cursor-pointer"
                    >
                      ← Back to Personal Overview
                    </button>
                  )}
                  <button
                    onClick={() => {
                      setReportSubTab("PNL");
                      openNavWindow("REPORTS");
                    }}
                    className="px-2.5 py-1 rounded-lg bg-emerald-500/15 border border-emerald-500/30 hover:bg-emerald-500/25 text-xs font-semibold text-emerald-300 cursor-pointer"
                  >
                    {viewMode === "PERSONAL"
                      ? "Spending & Net Worth"
                      : "Profit & Loss / Balance Sheet"}
                  </button>
                </div>
              </header>
            )}

        {/* Scrollable Workspace Content (Single or Side-by-Side Split View) */}
        {(() => {
          const renderWorkspaceSection = (
            section: NavSection,
            isSplitPane: boolean
          ) => {
            const onCloseCurrentForm = isSplitPane
              ? () => setSplitNav(null)
              : () => setActiveNav("HOME");
            return (
              <>
                {section === "HOME" &&
                  (viewMode === "PERSONAL" ? (
                    <PersonalFinanceView
                      company={company}
                      accounts={accounts}
                      entries={entries}
                      onNavigateTab={handleWorkflowNavigate}
                      onSwitchToBusiness={() => applyViewMode("BUSINESS")}
                      onRefresh={refreshAll}
                    />
                  ) : (
                    <HomeWorkflowView
                      company={company}
                      accounts={accounts}
                      onNavigateTab={handleWorkflowNavigate}
                      onOpenAccountantTool={(tab) => {
                        setAccountantToolsInitialTab(tab);
                        setAccountantToolsOpen(true);
                      }}
                      onOpenFormsModal={(tab) => {
                        setFormsModalInitialTab(tab);
                        setFormsModalOpen(true);
                      }}
                      onRefresh={refreshAll}
                    />
                  ))}

                {section === "CUSTOMERS_AR" && (
                  <CustomersArView
                    company={company}
                    accounts={accounts}
                    initialSubTab={arSubTab}
                    onRefreshLedger={refreshAll}
                    onOpenRegister={handleOpenRegister}
                    onInspectJournalEntry={handleInspectJournalEntry}
                    onCloseForm={isSplitPane ? () => setSplitNav(null) : undefined}
                  />
                )}

                {section === "VENDORS_AP" && (
                  <VendorsApView
                    company={company}
                    accounts={accounts}
                    initialSubTab={apSubTab}
                    onRefreshLedger={refreshAll}
                    onOpenRegister={handleOpenRegister}
                    onInspectJournalEntry={handleInspectJournalEntry}
                    onCloseForm={isSplitPane ? () => setSplitNav(null) : undefined}
                  />
                )}

                {section === "BANKING" && (
                  <BankingView
                    accounts={accounts}
                    initialSubTab={bankingSubTab}
                    onDataChanged={refreshAll}
                    onOpenRegisterAccount={handleOpenRegister}
                  />
                )}

                {section === "COMPANY_OPS" && (
                  <OperationsView
                    accounts={accounts}
                    initialSubTab={opsSubTab}
                    onDataChanged={refreshAll}
                    onInspectJournalEntry={handleInspectJournalEntry}
                  />
                )}

                {section === "ITEMS_LIST" && (
                  <ItemsCenterView
                    accounts={accounts}
                    onDataChanged={refreshAll}
                  />
                )}

                {section === "CHART_OF_ACCOUNTS" && (
                  <ChartOfAccountsView
                    accounts={accounts}
                    onCreateAccount={handleCreateAccount}
                    onUpdateAccount={handleUpdateAccount}
                    onOpenRegister={handleOpenRegister}
                  />
                )}

                {section === "JOURNAL_ENTRIES" && (
                  <JournalEntriesView
                    accounts={accounts}
                    entries={entries}
                    nextEntryNumber={nextJeNumber}
                    selectedEntryId={selectedJournalEntryId}
                    onCreateEntry={handleCreateJournalEntry}
                    onPostDraft={handlePostDraft}
                    onReverseEntry={handleReverseEntry}
                    onVoidEntry={handleVoidEntry}
                    onOpenRegister={handleOpenRegister}
                    onCloseForm={onCloseCurrentForm}
                  />
                )}

                {section === "ACCOUNT_REGISTER" && (
                  <AccountRegisterView
                    accounts={accounts}
                    selectedAccountId={selectedRegisterAccountId}
                    onSelectAccount={setSelectedRegisterAccountId}
                    onInspectJournalEntry={handleInspectJournalEntry}
                    onDataChanged={refreshAll}
                  />
                )}

                {section === "REPORTS" && (
                  <ReportsView
                    initialSubTab={reportSubTab}
                    onOpenRegister={handleOpenRegister}
                    onInspectJournalEntry={handleInspectJournalEntry}
                    onQuickZoomAccount={handleQuickZoomAccount}
                  />
                )}

                {section === "DASHBOARDS" && (
                  <DashboardBuilderView
                    accounts={accounts}
                    entries={entries}
                    viewMode={viewMode}
                    onNavigateTab={handleWorkflowNavigate}
                  />
                )}

                {section === "PLANNING" && (
                  <PlanningAndToolsView
                    accounts={accounts}
                    entries={entries}
                    initialSubTab={planningSubTab}
                    onNavigateTab={handleWorkflowNavigate}
                    onLockApp={() => void handleLockApp()}
                    onRefreshLedger={refreshAll}
                  />
                )}

                {section === "AI_AGENTS" && (
                  <AiAgentCopilotView
                    accounts={accounts}
                    onDataChanged={refreshAll}
                  />
                )}

                {section === "POWER_SUITE" && (
                  <QbPowerSuiteView
                    accounts={accounts}
                    initialTab={powerSuiteInitialTab}
                    onDataChanged={refreshAll}
                    onQuickZoomAccount={(accountId, accountLabel) =>
                      handleQuickZoomAccount(accountId, accountLabel)
                    }
                  />
                )}

                {section === "BRANDING_AUTOMATION" && (
                  <InvoiceBrandingAndAutomationPanel
                    companyName={company?.name}
                    onDataChanged={refreshAll}
                  />
                )}

                {section === "SECURITY_BACKUPS" && (
                  <SecurityBackupsAuthView
                    onAuthChanged={setActiveAppUser}
                    onVaultStatusChanged={setVaultStatus}
                    onDataChanged={refreshAll}
                  />
                )}

                {section === "ACCOUNTING_JOBS" && (
                  <AccountingWorkflowsAndJobsView
                    accounts={accounts}
                    onDataChanged={refreshAll}
                  />
                )}

                {section === "INVENTORY_PAYROLL" && (
                  <InventoryFulfillmentAndPayrollView
                    accounts={accounts}
                    onDataChanged={refreshAll}
                  />
                )}

                {section === "ENTERPRISE_CONTROLS" && (
                  <EnterpriseControlsView
                    accounts={accounts}
                    onDataChanged={refreshAll}
                  />
                )}

                {section === "QB_IMPORT" && (
                  <QuickBooksImportView
                    currentCompanyName={company?.name || "ledger_company"}
                    onImportCommitted={refreshAll}
                    onNavigateTab={(t) => handleWorkflowNavigate(t)}
                  />
                )}
              </>
            );
          };

          const padForSection = (section: NavSection) =>
            section === "HOME" ||
            section === "QB_IMPORT" ||
            section === "BANKING" ||
            section === "COMPANY_OPS"
              ? ""
              : "p-6";

          const splitOptions = (
            viewMode === "PERSONAL"
              ? personalAllowedWindows
              : (Object.keys(NAV_METADATA) as NavSection[])
          ).filter((s) => s !== "QB_IMPORT");

          if (loading) {
            return (
              <div className="flex-1 py-20 text-center text-sm text-slate-400">
                Loading offline SQLite &amp; DuckDB engines...
              </div>
            );
          }

          if (splitNav !== null) {
            return (
              <div className="flex-1 min-h-0 grid grid-cols-1 xl:grid-cols-2 divide-y xl:divide-y-0 xl:divide-x divide-slate-800 overflow-hidden">
                {/* Primary Left Pane */}
                <div className="h-full min-w-0 overflow-y-auto">
                  <div className={padForSection(activeNav)}>
                    {renderWorkspaceSection(activeNav, false)}
                  </div>
                </div>

                {/* Companion Right Split Pane */}
                <div className="h-full min-w-0 flex flex-col overflow-hidden bg-slate-950/40">
                  <div className="px-4 py-2 bg-slate-900/90 border-b border-slate-800 flex items-center justify-between gap-2 shrink-0">
                    <div className="flex items-center gap-2 min-w-0">
                      <Columns2 className="w-3.5 h-3.5 text-sky-400 shrink-0" />
                      <span className="text-[10px] font-bold uppercase tracking-wider text-sky-400 shrink-0">
                        Split Pane
                      </span>
                      <select
                        value={splitNav}
                        onChange={(e) =>
                          setSplitNav(e.target.value as NavSection)
                        }
                        className="px-2 py-1 rounded bg-slate-950 border border-slate-700 text-xs font-semibold text-slate-100 focus:outline-none focus:border-sky-500"
                      >
                        {splitOptions.map((opt) => (
                          <option key={opt} value={opt}>
                            {getWindowShortLabel(opt)}
                          </option>
                        ))}
                      </select>
                    </div>
                    <div className="flex items-center gap-1.5 shrink-0">
                      <button
                        type="button"
                        onClick={swapSplitPanes}
                        className="inline-flex items-center gap-1 px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 text-[11px] font-medium text-slate-200 cursor-pointer"
                        title="Swap Panes"
                      >
                        <ArrowLeftRight className="w-3 h-3" />
                        Swap
                      </button>
                      <button
                        type="button"
                        onClick={() => setSplitNav(null)}
                        className="p-1 rounded bg-slate-800 hover:bg-rose-950/70 text-slate-300 hover:text-rose-300 cursor-pointer"
                        title="Close Split View"
                      >
                        <X className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                  <div className={`flex-1 overflow-y-auto ${padForSection(splitNav)}`}>
                    {renderWorkspaceSection(splitNav, true)}
                  </div>
                </div>
              </div>
            );
          }

          return (
            <div className={`flex-1 overflow-y-auto ${padForSection(activeNav)}`}>
              {renderWorkspaceSection(activeNav, false)}
            </div>
          );
        })()}
        </main>
      </div>

      {settingsOpen && company && (
        <CompanySettingsModal
          company={company}
          dbPath={dbPath}
          initialTab={settingsInitialTab}
          onClose={() => setSettingsOpen(false)}
          onReinitializeCompany={handleReinitializeCompany}
          onUpdateClosingDate={handleUpdateClosingDate}
          onSeedSampleTransactions={handleSeedSamples}
          onImportCommitted={refreshAll}
          onNavigateAfterImport={(t) => handleWorkflowNavigate(t)}
          onOpenUpdateModal={() => {
            setSettingsOpen(false);
            setUpdateModalOpen(true);
            void runUpdateCheck(true);
          }}
          onStorageChanged={refreshAll}
        />
      )}

      <GlobalFindModal
        isOpen={globalFindOpen}
        onClose={() => setGlobalFindOpen(false)}
        onInspectJournalEntry={handleInspectJournalEntry}
        onOpenAccountRegister={handleOpenRegister}
      />

      <CheckPrintAndFormsModal
        isOpen={formsModalOpen}
        onClose={() => setFormsModalOpen(false)}
        initialTab={formsModalInitialTab}
      />

      <AccountantToolsModal
        isOpen={accountantToolsOpen}
        onClose={() => setAccountantToolsOpen(false)}
        initialTab={accountantToolsInitialTab}
        accounts={accounts}
        entries={entries}
        onRefreshLedger={refreshAll}
      />

      <CommandPaletteModal
        isOpen={commandPaletteOpen}
        onClose={() => setCommandPaletteOpen(false)}
        accounts={accounts}
        viewMode={viewMode}
        onNavigate={handleWorkflowNavigate}
        onSetViewMode={(m) => applyViewMode(m)}
        onCreateBackup={handleCreateQuickBackup}
        onLockApp={handleLockApp}
        onRefresh={refreshAll}
      />

      <QuickCreateMenu
        isOpen={quickCreateOpen}
        onClose={() => setQuickCreateOpen(false)}
        viewMode={viewMode}
        onNavigate={handleWorkflowNavigate}
        onOpenAccountantTool={(tab) => {
          setAccountantToolsInitialTab(tab);
          setAccountantToolsOpen(true);
        }}
        onOpenFormsModal={(tab) => {
          setFormsModalInitialTab(tab);
          setFormsModalOpen(true);
        }}
      />

      <AppLockOverlay
        isLocked={appLocked}
        companyName={company?.name ?? "Ledger Desktop"}
        vaultConfigured={vaultStatus?.configured}
        encryptSecretsAtRest={vaultStatus?.encrypt_secrets_at_rest}
        onUnlocked={() => {
          setAppLocked(false);
          void ledgerApi
            .getSecurityVaultStatus()
            .then(setVaultStatus)
            .catch(() => {});
        }}
      />

      <QuickZoomReportModal
        isOpen={quickZoom.open}
        accountId={quickZoom.accountId}
        accountLabel={quickZoom.accountLabel}
        dateFrom={quickZoom.dateFrom}
        dateTo={quickZoom.dateTo}
        onClose={() => setQuickZoom((prev) => ({ ...prev, open: false }))}
        onOpenRegister={(accountId) => {
          setQuickZoom((prev) => ({ ...prev, open: false }));
          handleOpenRegister(accountId);
        }}
        onInspectJournalEntry={(entryId) => {
          setQuickZoom((prev) => ({ ...prev, open: false }));
          handleInspectJournalEntry(entryId);
        }}
      />

      <UpdateCheckModal
        isOpen={updateModalOpen}
        status={updateStatus}
        checking={checkingUpdates}
        onCheckNow={() => runUpdateCheck(true)}
        onSkipVersion={(ver) => {
          localStorage.setItem("ledger.skippedVersion", ver);
          setSkippedVersion(ver);
        }}
        onClose={() => setUpdateModalOpen(false)}
      />
    </div>
  );
};
