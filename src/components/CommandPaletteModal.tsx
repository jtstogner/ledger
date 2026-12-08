import React, { useEffect, useMemo, useState } from "react";
import {
  ArrowRight,
  BarChart3,
  BookOpen,
  Briefcase,
  Database,
  LayoutDashboard,
  Lock,
  Search,
  Sparkles,
  User,
  Zap,
} from "lucide-react";
import {
  AccountWithBalance,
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
  icon: React.ReactNode;
  run: () => void | Promise<void>;
}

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

  useEffect(() => {
    if (isOpen) {
      setQuery("");
      setBusyMsg(null);
    }
  }, [isOpen]);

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
        label: "Live Bank Sync (SimpleFIN Bridge & Plaid)",
        sublabel: "Connect or sync live checking & credit card feeds",
        icon: <Zap className="w-4 h-4 text-emerald-400" />,
        run: () => {
          onNavigate("BANKING", { bankingSubTab: "LIVE_SYNC" });
          onClose();
        },
      },
      {
        id: "nav_reports",
        group: "Reports",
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

  const filtered = useMemo(() => {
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
      .slice(0, 14);
  }, [commands, query]);

  if (!isOpen) return null;

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-950/75 backdrop-blur-xs flex items-start justify-center pt-20 p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-2xl rounded-2xl border border-slate-700 bg-slate-900 shadow-2xl overflow-hidden"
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
              if (e.key === "Enter" && filtered[0]) {
                void filtered[0].run();
              }
            }}
            placeholder='Jump anywhere or type "expense 42.50 coffee" / "income 1500 salary"...'
            className="flex-1 bg-transparent text-sm text-white placeholder-slate-500 focus:outline-none"
          />
          <span className="text-[10px] font-mono text-slate-500 px-1.5 py-0.5 rounded border border-slate-700">
            ESC
          </span>
        </div>

        {busyMsg && (
          <div className="px-4 py-2 text-xs text-emerald-300 bg-emerald-500/10 border-b border-slate-800">
            {busyMsg}
          </div>
        )}

        <div className="max-h-96 overflow-y-auto divide-y divide-slate-800/60">
          {filtered.length === 0 ? (
            <div className="p-8 text-center text-xs text-slate-500">
              No matching commands or accounts. Try typing &quot;forecast&quot;, &quot;dashboard&quot;, &quot;backup&quot;, or &quot;expense 25.00 lunch&quot;.
            </div>
          ) : (
            filtered.map((item) => (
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
                <ArrowRight className="w-3.5 h-3.5 text-slate-500 shrink-0" />
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  );
};
