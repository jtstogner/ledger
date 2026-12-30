import React, { useEffect, useMemo, useState } from "react";
import {
  ArrowRight,
  BarChart3,
  BookOpen,
  Briefcase,
  Building2,
  Database,
  FileSpreadsheet,
  FileText,
  Flame,
  LayoutDashboard,
  Lock,
  Palette,
  Receipt,
  Search,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  Truck,
  User,
  Users,
  Workflow,
  Zap,
} from "lucide-react";
import {
  AccountWithBalance,
  PaletteSearchResult,
  WorkspaceViewMode,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

interface Props {
  isOpen: boolean;
  onClose: () => void;
  accounts: AccountWithBalance[];
  viewMode: WorkspaceViewMode;
  onNavigate: (tab: any, options?: any) => void;
  onSetViewMode: (mode: WorkspaceViewMode) => void;
  onCreateBackup: () => Promise<void>;
  onLockApp: () => Promise<void>;
  onRefresh: () => Promise<void>;
}

interface PaletteItem {
  id: string;
  group: string;
  label: string;
  sublabel: string;
  amountCents?: number | null;
  icon: React.ReactNode;
  run: () => void | Promise<void>;
}

const ENTITY_GROUP_ORDER = [
  "ACCOUNT",
  "CUSTOMER",
  "VENDOR",
  "INVOICE",
  "VENDOR_BILL",
  "JOURNAL_ENTRY",
] as const;

const ENTITY_META: Record<
  string,
  { group: string; icon: React.ReactNode }
> = {
  ACCOUNT: {
    group: "Accounts",
    icon: <BookOpen className="w-4 h-4 text-sky-400" />,
  },
  CUSTOMER: {
    group: "Customers",
    icon: <Users className="w-4 h-4 text-emerald-400" />,
  },
  VENDOR: {
    group: "Vendors",
    icon: <Building2 className="w-4 h-4 text-amber-400" />,
  },
  INVOICE: {
    group: "Invoices",
    icon: <FileText className="w-4 h-4 text-violet-400" />,
  },
  VENDOR_BILL: {
    group: "Vendor Bills",
    icon: <Receipt className="w-4 h-4 text-rose-400" />,
  },
  JOURNAL_ENTRY: {
    group: "Journal Entries",
    icon: <FileSpreadsheet className="w-4 h-4 text-indigo-400" />,
  },
};

const SHORTCUT_HINTS = [
  { key: "Ctrl+K", label: "Palette" },
  { key: "Ctrl+I", label: "Invoice" },
  { key: "Ctrl+J", label: "Journal" },
  { key: "Alt+W", label: "Check" },
  { key: "Alt+A", label: "Accounts" },
];

export const CommandPaletteModal: React.FC<Props> = ({
  isOpen,
  onClose,
  accounts,
  viewMode,
  onNavigate,
  onSetViewMode,
  onCreateBackup,
  onLockApp,
  onRefresh,
}) => {
  const [query, setQuery] = useState("");
  const [busyMsg, setBusyMsg] = useState<string | null>(null);
  const [backendHits, setBackendHits] = useState<PaletteSearchResult[]>([]);
  const [searching, setSearching] = useState(false);

  useEffect(() => {
    if (isOpen) {
      setQuery("");
      setBusyMsg(null);
      setBackendHits([]);
      setSearching(false);
    }
  }, [isOpen]);

  // Debounced (180ms) live backend global search
  useEffect(() => {
    if (!isOpen) return;
    const trimmed = query.trim();
    if (trimmed.length < 2) {
      setBackendHits([]);
      setSearching(false);
      return;
    }
    let cancelled = false;
    setSearching(true);
    const timer = window.setTimeout(async () => {
      try {
        const res = await ledgerApi.globalPaletteSearch(trimmed, 20);
        if (!cancelled) {
          setBackendHits(res);
        }
      } catch {
        if (!cancelled) {
          setBackendHits([]);
        }
      } finally {
        if (!cancelled) {
          setSearching(false);
        }
      }
    }, 180);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [isOpen, query]);

  const parsedQuickEntry = useMemo(() => {
    const m = query
      .trim()
      .match(/^(expense|spend|income|deposit)\s+(\d+(?:\.\d{1,2})?)\s+(.+)$/i);
    if (!m) return null;
    const isIncome =
      m[1].toLowerCase() === "income" || m[1].toLowerCase() === "deposit";
    const cents = parseDollarsToCents(m[2]);
    const memo = m[3].trim();
    if (cents <= 0 || !memo) return null;
    return { isIncome, cents, memo };
  }, [query]);

  const navigateSearchResult = (item: PaletteSearchResult) => {
    if (item.entity_type === "ACCOUNT") {
      onNavigate("REGISTER", { accountId: item.id });
      onClose();
      return;
    }
    switch (item.target_tab) {
      case "CHART_OF_ACCOUNTS":
        onNavigate("COA");
        break;
      case "CUSTOMERS_AR":
        onNavigate("CUSTOMERS");
        break;
      case "VENDORS_AP":
        onNavigate("VENDORS_AP");
        break;
      case "JOURNAL_ENTRIES":
        onNavigate("JOURNAL");
        break;
      default:
        onNavigate(item.target_tab);
        break;
    }
    onClose();
  };

  const commands: PaletteItem[] = useMemo(() => {
    const items: PaletteItem[] = [];

    if (parsedQuickEntry) {
      const bank =
        accounts.find((a) => a.account.account_subtype === "Bank") ??
        accounts[0];
      const cat = parsedQuickEntry.isIncome
        ? accounts.find((a) => a.account.account_type === "Revenue")
        : accounts.find((a) => a.account.account_type === "Expense");
      if (bank && cat) {
        items.push({
          id: "quick_add",
          group: "Quick Log",
          label: `${
            parsedQuickEntry.isIncome ? "Log Income" : "Log Expense"
          }: ${formatCents(parsedQuickEntry.cents)} — "${parsedQuickEntry.memo}"`,
          sublabel: `${bank.account.name} ↔ ${cat.account.name}`,
          icon: <Zap className="w-4 h-4 text-amber-400" />,
          run: async () => {
            setBusyMsg("Saving transaction...");
            await ledgerApi.createJournalEntry({
              entry_number: null,
              entry_date: todayIsoDate(),
              memo: parsedQuickEntry.memo,
              post_immediately: true,
              source_type: parsedQuickEntry.isIncome
                ? "PERSONAL_INCOME"
                : "PERSONAL_EXPENSE",
              lines: parsedQuickEntry.isIncome
                ? [
                    {
                      account_id: bank.account.id,
                      description: parsedQuickEntry.memo,
                      debit_cents: parsedQuickEntry.cents,
                      credit_cents: 0,
                    },
                    {
                      account_id: cat.account.id,
                      description: parsedQuickEntry.memo,
                      debit_cents: 0,
                      credit_cents: parsedQuickEntry.cents,
                    },
                  ]
                : [
                    {
                      account_id: cat.account.id,
                      description: parsedQuickEntry.memo,
                      debit_cents: parsedQuickEntry.cents,
                      credit_cents: 0,
                    },
                    {
                      account_id: bank.account.id,
                      description: parsedQuickEntry.memo,
                      debit_cents: 0,
                      credit_cents: parsedQuickEntry.cents,
                    },
                  ],
            });
            await onRefresh();
            onClose();
          },
        });
      }
    }

    items.push(
      {
        id: "nav_dash",
        group: "Dashboards & Planning",
        label: "Custom Dashboards & Widget Builder",
        sublabel: "Open configurable KPI cards, charts & SQL widgets",
        icon: <LayoutDashboard className="w-4 h-4 text-violet-400" />,
        run: () => {
          onNavigate("DASHBOARDS");
          onClose();
        },
      },
      {
        id: "nav_personal_fire",
        group: "Personal Finance",
        label: "Envelopes, Subscriptions & FIRE Simulator",
        sublabel: "PERSONAL · Zero-based budgets, price-hike alerts & retirement chart",
        icon: <Flame className="w-4 h-4 text-emerald-400" />,
        run: () => {
          onSetViewMode("PERSONAL");
          onNavigate("HOME");
          onClose();
        },
      },
      {
        id: "nav_branding_auto",
        group: "Invoicing & Automation",
        label: "Invoice Branding, Pay-Now Links & Recurring Automation",
        sublabel: "BRANDING_AUTOMATION · Custom templates, Stripe/ACH links & reminders",
        icon: <Palette className="w-4 h-4 text-pink-400" />,
        run: () => {
          onNavigate("CUSTOMERS", { arSubTab: "CENTER" });
          onClose();
        },
      },
      {
        id: "nav_tax_nexus",
        group: "Reports & Tax",
        label: "Tax Exports (.TXF), CPA Close Binder & Sales Tax Nexus",
        sublabel: "REPORTS · Schedule C/1120/1065, ZIP close binder & economic nexus",
        icon: <BarChart3 className="w-4 h-4 text-indigo-400" />,
        run: () => {
          onNavigate("REPORTS", { reportSubTab: "TAX_CPA" });
          onClose();
        },
      },
      {
        id: "nav_security_backups",
        group: "Safety & Security",
        label: "Security Vault & Off-Site Encrypted Backups",
        sublabel: "SECURITY_BACKUPS · Master passphrase, encrypted secrets & RBAC audit",
        icon: <ShieldCheck className="w-4 h-4 text-emerald-400" />,
        run: () => {
          onNavigate("PLANNING", { planningSubTab: "BACKUPS_LOCK" });
          onClose();
        },
      },
      {
        id: "nav_accounting_jobs",
        group: "Workflows & Jobs",
        label: "Workflows & Contractor Jobs",
        sublabel:
          "ACCOUNTING_JOBS · Credit cards, NSF, amortization, batch invoicing, consolidated, retainers, WIP & COI",
        icon: <Workflow className="w-4 h-4 text-sky-400" />,
        run: () => {
          onNavigate("ACCOUNTING_JOBS");
          onClose();
        },
      },
      {
        id: "nav_inventory_payroll",
        group: "Fulfillment & Payroll",
        label: "Inventory Fulfillment & Payroll Center",
        sublabel:
          "INVENTORY_PAYROLL · Cycle counts, barcodes, drop-ship, serials, pay stubs, timesheets, benefits & WC",
        icon: <Truck className="w-4 h-4 text-indigo-400" />,
        run: () => {
          onNavigate("INVENTORY_PAYROLL");
          onClose();
        },
      },
      {
        id: "nav_enterprise_controls",
        group: "Enterprise Controls",
        label: "Enterprise Controls (Merge, Approvals & Custom Fields)",
        sublabel:
          "ENTERPRISE_CONTROLS · Merge duplicates, spend approval workflows & custom fields reporting",
        icon: <SlidersHorizontal className="w-4 h-4 text-amber-400" />,
        run: () => {
          onNavigate("ENTERPRISE_CONTROLS");
          onClose();
        },
      },
      {
        id: "nav_forecast",
        group: "Dashboards & Planning",
        label: "30 / 60 / 90-Day Cash Flow Forecast",
        sublabel: "Projected inflows, outflows & low-cash alerts",
        icon: <Sparkles className="w-4 h-4 text-emerald-400" />,
        run: () => {
          onNavigate("PLANNING", { planningSubTab: "FORECAST" });
          onClose();
        },
      },
      {
        id: "nav_goals",
        group: "Dashboards & Planning",
        label: "Savings Goals & Debt Payoff Planner",
        sublabel: "Compare Snowball vs. Avalanche debt payoff",
        icon: <Sparkles className="w-4 h-4 text-amber-400" />,
        run: () => {
          onNavigate("PLANNING", { planningSubTab: "GOALS_DEBT" });
          onClose();
        },
      },
      {
        id: "nav_alerts",
        group: "Dashboards & Planning",
        label: "Smart Alerts & Duplicate Anomaly Detection",
        sublabel: "Review spending spikes, duplicates & overdue items",
        icon: <Sparkles className="w-4 h-4 text-rose-400" />,
        run: () => {
          onNavigate("PLANNING", { planningSubTab: "ALERTS" });
          onClose();
        },
      },
      {
        id: "nav_tags",
        group: "Dashboards & Planning",
        label: "Multi-Tag Transaction Explorer (#tags)",
        sublabel: "Tag transactions and filter across books",
        icon: <Sparkles className="w-4 h-4 text-sky-400" />,
        run: () => {
          onNavigate("PLANNING", { planningSubTab: "TAGS" });
          onClose();
        },
      },
      {
        id: "nav_vault",
        group: "Dashboards & Planning",
        label: "Drag-and-Drop Receipt Vault",
        sublabel: "Upload & preview PDF/image receipts locally",
        icon: <Database className="w-4 h-4 text-sky-400" />,
        run: () => {
          onNavigate("PLANNING", { planningSubTab: "VAULT" });
          onClose();
        },
      },
      {
        id: "nav_live_sync",
        group: "Banking",
        label: "Live Bank Sync & Receipt Auto-Match",
        sublabel: "SimpleFIN / Plaid feeds & one-click receipt linking",
        icon: <Zap className="w-4 h-4 text-emerald-400" />,
        run: () => {
          onNavigate("BANKING", { bankingSubTab: "BANK_FEEDS" });
          onClose();
        },
      },
      {
        id: "nav_reports",
        group: "Reports & Tax",
        label: "Reports Center (P&L, Balance Sheet, CSV/Excel Export)",
        sublabel: "Dual SQLite + DuckDB financial statements",
        icon: <BarChart3 className="w-4 h-4 text-indigo-400" />,
        run: () => {
          onNavigate("REPORTS", { reportSubTab: "PNL" });
          onClose();
        },
      },
      {
        id: "mode_switch",
        group: "Workspace",
        label:
          viewMode === "BUSINESS"
            ? "Switch to Personal Finance View"
            : "Switch to Business Accounting View",
        sublabel: "Toggle simplified individual vs. full QuickBooks view",
        icon:
          viewMode === "BUSINESS" ? (
            <User className="w-4 h-4 text-violet-400" />
          ) : (
            <Briefcase className="w-4 h-4 text-emerald-400" />
          ),
        run: () => {
          onSetViewMode(viewMode === "BUSINESS" ? "PERSONAL" : "BUSINESS");
          onClose();
        },
      },
      {
        id: "act_backup",
        group: "Safety & Security",
        label: "Create Snapshot Backup Now",
        sublabel: "WAL-safe local backup inside backups/",
        icon: <Database className="w-4 h-4 text-emerald-400" />,
        run: async () => {
          await onCreateBackup();
          onClose();
        },
      },
      {
        id: "act_lock",
        group: "Safety & Security",
        label: "Lock Application Screen",
        sublabel: "Require PIN / password to unlock (if configured)",
        icon: <Lock className="w-4 h-4 text-amber-400" />,
        run: async () => {
          await onLockApp();
          onClose();
        },
      }
    );

    for (const a of accounts.slice(0, 20)) {
      items.push({
        id: `reg_${a.account.id}`,
        group: "Account Registers",
        label: `Open Register: ${a.account.code} · ${a.account.name}`,
        sublabel: `Balance: ${formatCents(a.balance_cents)}`,
        amountCents: a.balance_cents,
        icon: <BookOpen className="w-4 h-4 text-slate-400" />,
        run: () => {
          onNavigate("REGISTER", { accountId: a.account.id });
          onClose();
        },
      });
    }

    return items;
  }, [
    accounts,
    onClose,
    onCreateBackup,
    onLockApp,
    onNavigate,
    onRefresh,
    onSetViewMode,
    parsedQuickEntry,
    viewMode,
  ]);

  const filteredCommands = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return commands.slice(0, 14);
    return commands
      .filter(
        (c) =>
          c.id === "quick_add" ||
          c.label.toLowerCase().includes(q) ||
          c.sublabel.toLowerCase().includes(q) ||
          c.group.toLowerCase().includes(q)
      )
      .slice(0, 10);
  }, [commands, query]);

  const groupedBackendHits = useMemo(() => {
    if (backendHits.length === 0) return [];
    const byType = new Map<string, PaletteSearchResult[]>();
    for (const hit of backendHits) {
      const list = byType.get(hit.entity_type) ?? [];
      list.push(hit);
      byType.set(hit.entity_type, list);
    }
    const groups: { entityType: string; label: string; items: PaletteSearchResult[] }[] = [];
    for (const et of ENTITY_GROUP_ORDER) {
      const list = byType.get(et);
      if (list && list.length > 0) {
        groups.push({
          entityType: et,
          label: ENTITY_META[et]?.group ?? et,
          items: list,
        });
        byType.delete(et);
      }
    }
    for (const [et, list] of byType.entries()) {
      groups.push({
        entityType: et,
        label: ENTITY_META[et]?.group ?? et,
        items: list,
      });
    }
    return groups;
  }, [backendHits]);

  const firstAction = useMemo(() => {
    if (filteredCommands[0]?.id === "quick_add") {
      return filteredCommands[0].run;
    }
    if (groupedBackendHits[0]?.items[0]) {
      const hit = groupedBackendHits[0].items[0];
      return () => navigateSearchResult(hit);
    }
    if (filteredCommands[0]) {
      return filteredCommands[0].run;
    }
    return null;
  }, [filteredCommands, groupedBackendHits]);

  if (!isOpen) return null;

  const hasResults =
    filteredCommands.length > 0 || groupedBackendHits.length > 0;

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-950/75 backdrop-blur-xs flex items-start justify-center pt-16 p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-2xl rounded-2xl border border-slate-700 bg-slate-900 shadow-2xl overflow-hidden flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-4 py-3 border-b border-slate-800 flex items-center gap-3">
          <Search className="w-4 h-4 text-emerald-400 shrink-0" />
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") onClose();
              if (e.key === "Enter" && firstAction) {
                void firstAction();
              }
            }}
            placeholder='Search accounts, invoices, vendors, journals or type "expense 42.50 coffee"...'
            className="flex-1 bg-transparent text-sm text-white placeholder-slate-500 focus:outline-none"
          />
          {searching && (
            <span className="text-[10px] font-mono text-emerald-400 shrink-0">
              Searching...
            </span>
          )}
          <span className="text-[10px] font-mono text-slate-500 px-1.5 py-0.5 rounded border border-slate-700">
            ESC
          </span>
        </div>

        {busyMsg && (
          <div className="px-4 py-2 text-xs text-emerald-300 bg-emerald-500/10 border-b border-slate-800">
            {busyMsg}
          </div>
        )}

        <div className="max-h-[420px] overflow-y-auto divide-y divide-slate-800/60">
          {!hasResults ? (
            <div className="p-8 text-center text-xs text-slate-500">
              {searching
                ? "Searching ledger records..."
                : 'No matching commands or records. Try typing "tax", "envelopes", "security", or "expense 25.00 lunch".'}
            </div>
          ) : (
            <>
              {/* Quick Log always floats to the top if present */}
              {filteredCommands
                .filter((c) => c.id === "quick_add")
                .map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => void item.run()}
                    className="w-full px-4 py-2.5 flex items-center justify-between gap-3 text-left bg-amber-500/10 hover:bg-amber-500/20 cursor-pointer transition"
                  >
                    <div className="flex items-center gap-3 min-w-0">
                      {item.icon}
                      <div className="min-w-0">
                        <div className="text-xs font-semibold text-white truncate">
                          {item.label}
                        </div>
                        <div className="text-[11px] text-amber-200/80 truncate">
                          {item.group} · {item.sublabel}
                        </div>
                      </div>
                    </div>
                    <ArrowRight className="w-3.5 h-3.5 text-amber-400 shrink-0" />
                  </button>
                ))}

              {/* Grouped live backend search hits */}
              {groupedBackendHits.map((group) => (
                <div key={group.entityType}>
                  <div className="px-4 py-1.5 bg-slate-950/80 text-[10px] font-bold uppercase tracking-wider text-slate-400 flex items-center justify-between">
                    <span>{group.label}</span>
                    <span className="font-mono text-slate-500">
                      {group.items.length}
                    </span>
                  </div>
                  <div className="divide-y divide-slate-800/40">
                    {group.items.map((hit) => {
                      const meta = ENTITY_META[hit.entity_type];
                      return (
                        <button
                          key={`${hit.entity_type}-${hit.id}`}
                          type="button"
                          onClick={() => navigateSearchResult(hit)}
                          className="w-full px-4 py-2.5 flex items-center justify-between gap-3 text-left hover:bg-slate-800/80 cursor-pointer transition"
                        >
                          <div className="flex items-center gap-3 min-w-0">
                            {meta?.icon ?? (
                              <Search className="w-4 h-4 text-slate-400" />
                            )}
                            <div className="min-w-0">
                              <div className="text-xs font-semibold text-white truncate">
                                {hit.title}
                              </div>
                              <div className="text-[11px] text-slate-400 truncate">
                                {hit.subtitle}
                              </div>
                            </div>
                          </div>
                          <div className="flex items-center gap-2 shrink-0">
                            {hit.amount_cents !== null && (
                              <span className="px-2 py-0.5 rounded-full bg-slate-950 border border-slate-700 font-mono text-[11px] font-semibold text-emerald-300">
                                {formatCents(hit.amount_cents)}
                              </span>
                            )}
                            <ArrowRight className="w-3.5 h-3.5 text-slate-500" />
                          </div>
                        </button>
                      );
                    })}
                  </div>
                </div>
              ))}

              {/* Standard & quick navigation commands */}
              {filteredCommands.filter((c) => c.id !== "quick_add").length >
                0 && (
                <div>
                  {groupedBackendHits.length > 0 && (
                    <div className="px-4 py-1.5 bg-slate-950/80 text-[10px] font-bold uppercase tracking-wider text-slate-400">
                      Commands &amp; Navigation
                    </div>
                  )}
                  <div className="divide-y divide-slate-800/40">
                    {filteredCommands
                      .filter((c) => c.id !== "quick_add")
                      .map((item) => (
                        <button
                          key={item.id}
                          type="button"
                          onClick={() => void item.run()}
                          className="w-full px-4 py-2.5 flex items-center justify-between gap-3 text-left hover:bg-slate-800/80 cursor-pointer transition"
                        >
                          <div className="flex items-center gap-3 min-w-0">
                            {item.icon}
                            <div className="min-w-0">
                              <div className="text-xs font-semibold text-white truncate">
                                {item.label}
                              </div>
                              <div className="text-[11px] text-slate-400 truncate">
                                {item.group} · {item.sublabel}
                              </div>
                            </div>
                          </div>
                          <div className="flex items-center gap-2 shrink-0">
                            {item.amountCents !== undefined &&
                              item.amountCents !== null && (
                                <span className="px-2 py-0.5 rounded-full bg-slate-950 border border-slate-700 font-mono text-[11px] font-semibold text-slate-300">
                                  {formatCents(item.amountCents)}
                                </span>
                              )}
                            <ArrowRight className="w-3.5 h-3.5 text-slate-500" />
                          </div>
                        </button>
                      ))}
                  </div>
                </div>
              )}
            </>
          )}
        </div>

        {/* Compact Keyboard Shortcuts Footer Strip */}
        <div className="px-4 py-2 border-t border-slate-800 bg-slate-950/90 flex flex-wrap items-center justify-between gap-2 text-[10px] text-slate-400">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            {SHORTCUT_HINTS.map((sc) => (
              <span key={sc.key} className="inline-flex items-center gap-1">
                <kbd className="px-1.5 py-0.5 rounded bg-slate-900 border border-slate-700 font-mono text-slate-300">
                  {sc.key}
                </kbd>
                <span>{sc.label}</span>
              </span>
            ))}
          </div>
          <span className="font-mono text-slate-500">Enter to open</span>
        </div>
      </div>
    </div>
  );
};
