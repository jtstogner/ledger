import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowLeftRight,
  Building2,
  Calculator,
  CheckCircle2,
  ClipboardPaste,
  Download,
  FileBarChart2,
  FileSpreadsheet,
  FileText,
  Landmark,
  Layers,
  Package,
  Plus,
  RefreshCw,
  Save,
  Search,
  ShieldCheck,
  Sparkles,
  Trash2,
  Users,
  Warehouse,
  X,
} from "lucide-react";
import {
  AccountWithBalance,
  AmortizationRow,
  BatchEnterResult,
  BulkCleanupResult,
  CatalogItem,
  ClientDataReviewReport,
  ComparativeFinancialReport,
  Compliance1099Report,
  CustomReportTemplate,
  Customer,
  Employee,
  EntityCenterDossier,
  Form940Summary,
  Form941Summary,
  LoanRecord,
  NachaEntryInput,
  PayrollTaxBreakdown,
  PayrollTaxRunRecord,
  ReorderPoGenerationResult,
  RoleModulePermission,
  Vendor,
  VendorW9Record,
  VoidedDeletedRow,
  W2W3SummaryReport,
  WarehouseRecord,
  WarehouseStockMatrix,
  WarehouseStockRow,
  centsToInputString,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

export type QbPowerSubTab =
  | "CENTERS"
  | "BATCH_ENTER"
  | "CDR_CLEANUP"
  | "PAYROLL_TAX"
  | "LOANS"
  | "WAREHOUSES"
  | "RBAC";

export interface QbPowerSuiteViewProps {
  accounts: AccountWithBalance[];
  initialTab?: QbPowerSubTab;
  onDataChanged: () => Promise<void>;
  onQuickZoomAccount?: (accountId: string, accountLabel?: string) => void;
}

type BannerState = { kind: "success" | "error" | "info"; text: string } | null;

const TABS: Array<{
  id: QbPowerSubTab;
  label: string;
  icon: React.FC<{ className?: string }>;
  accent: string;
}> = [
  { id: "CENTERS", label: "Entity Centers & CRM", icon: Users, accent: "text-sky-400" },
  { id: "BATCH_ENTER", label: "Batch Enter", icon: FileSpreadsheet, accent: "text-emerald-400" },
  { id: "CDR_CLEANUP", label: "CDR & Cleanup", icon: ShieldCheck, accent: "text-amber-400" },
  { id: "PAYROLL_TAX", label: "Payroll Tax & 1099", icon: Calculator, accent: "text-violet-400" },
  { id: "LOANS", label: "Loan Manager", icon: Landmark, accent: "text-sky-400" },
  { id: "WAREHOUSES", label: "Warehouses", icon: Warehouse, accent: "text-emerald-400" },
  { id: "RBAC", label: "RBAC Permissions", icon: Layers, accent: "text-rose-400" },
];

const RBAC_ROLES = [
  "ADMIN",
  "BOOKKEEPER",
  "AR_CLERK",
  "AP_CLERK",
  "CPA_READONLY",
] as const;

const RBAC_MODULES = [
  "DASHBOARD",
  "CUSTOMERS_AR",
  "VENDORS_AP",
  "BANKING",
  "INVENTORY",
  "PAYROLL",
  "JOURNAL",
  "REPORTS",
  "AI_AGENTS",
  "SETTINGS",
] as const;

const inputCls =
  "rounded-lg border border-slate-800 bg-slate-900 px-2.5 py-1.5 text-xs text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none";

const labelCls = "block text-[11px] font-medium text-slate-400 mb-1";

function downloadTextFile(filename: string, content: string, mime = "text/plain") {
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

function yearStart(year: number): string {
  return `${year}-01-01`;
}

function yearEnd(year: number): string {
  return `${year}-12-31`;
}

function severityClasses(sev: string): string {
  const s = sev.toUpperCase();
  if (s.includes("HIGH") || s.includes("CRIT") || s.includes("ERR")) {
    return "bg-rose-500/15 text-rose-300 border-rose-500/30";
  }
  if (s.includes("MED") || s.includes("WARN")) {
    return "bg-amber-500/15 text-amber-300 border-amber-500/30";
  }
  if (s.includes("OK") || s.includes("PASS")) {
    return "bg-emerald-500/15 text-emerald-300 border-emerald-500/30";
  }
  return "bg-sky-500/15 text-sky-300 border-sky-500/30";
}

function findAccount(
  accounts: AccountWithBalance[],
  pred: (a: AccountWithBalance) => boolean
): string {
  return accounts.find(pred)?.account.id ?? accounts[0]?.account.id ?? "";
}

function AccountOptions({ accounts }: { accounts: AccountWithBalance[] }) {
  return (
    <>
      {accounts.map((a) => (
        <option key={a.account.id} value={a.account.id}>
          {a.account.code} — {a.account.name}
        </option>
      ))}
    </>
  );
}

/* -------------------------------------------------------------------------- */
/* 1. CENTERS (Split-Pane Entity Centers & CRM)                               */
/* -------------------------------------------------------------------------- */

const CentersTab: React.FC<{ notify: (b: BannerState) => void }> = ({ notify }) => {
  const [entityType, setEntityType] = useState<"CUSTOMER" | "VENDOR" | "EMPLOYEE">("CUSTOMER");
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [vendors, setVendors] = useState<Vendor[]>([]);
  const [employees, setEmployees] = useState<Employee[]>([]);
  const [search, setSearch] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [dossier, setDossier] = useState<EntityCenterDossier | null>(null);
  const [dossierTab, setDossierTab] = useState<"TXNS" | "NOTES">("TXNS");
  const [loadingList, setLoadingList] = useState(false);
  const [loadingDossier, setLoadingDossier] = useState(false);

  const [noteType, setNoteType] = useState<"NOTE" | "TODO" | "CALL" | "EMAIL">("NOTE");
  const [noteBody, setNoteBody] = useState("");
  const [noteDueDate, setNoteDueDate] = useState("");
  const [savingNote, setSavingNote] = useState(false);

  const loadEntities = useCallback(async () => {
    setLoadingList(true);
    try {
      const [c, v, e] = await Promise.all([
        ledgerApi.listCustomers(),
        ledgerApi.listVendors(),
        ledgerApi.listEmployees(),
      ]);
      setCustomers(c);
      setVendors(v);
      setEmployees(e);
    } catch (err) {
      notify({ kind: "error", text: `Failed to load entities: ${String(err)}` });
    } finally {
      setLoadingList(false);
    }
  }, [notify]);

  useEffect(() => {
    void loadEntities();
  }, [loadEntities]);

  const entityItems = useMemo(() => {
    const q = search.trim().toLowerCase();
    const raw =
      entityType === "CUSTOMER"
        ? customers.map((c) => ({
            id: c.id,
            name: c.name,
            sub: c.company_name || c.email || c.terms || "Customer",
          }))
        : entityType === "VENDOR"
          ? vendors.map((v) => ({
              id: v.id,
              name: v.name,
              sub: v.company_name || v.email || (v.is_1099_eligible ? "1099 Vendor" : "Vendor"),
            }))
          : employees.map((e) => ({
              id: e.id,
              name: e.name,
              sub: e.role_title || e.email || e.compensation_type,
            }));
    if (!q) return raw;
    return raw.filter(
      (x) =>
        x.name.toLowerCase().includes(q) || x.sub.toLowerCase().includes(q)
    );
  }, [entityType, customers, vendors, employees, search]);

  useEffect(() => {
    if (entityItems.length === 0) {
      setSelectedId(null);
      setDossier(null);
      return;
    }
    if (!selectedId || !entityItems.some((x) => x.id === selectedId)) {
      setSelectedId(entityItems[0].id);
    }
  }, [entityItems, selectedId]);

  const loadDossier = useCallback(async (type: string, id: string) => {
    setLoadingDossier(true);
    try {
      const d = await ledgerApi.getEntityCenterDossier(type, id);
      setDossier(d);
    } catch (err) {
      setDossier(null);
      notify({ kind: "error", text: `Failed to load dossier: ${String(err)}` });
    } finally {
      setLoadingDossier(false);
    }
  }, [notify]);

  useEffect(() => {
    if (selectedId) {
      void loadDossier(entityType, selectedId);
    }
  }, [entityType, selectedId, loadDossier]);

  const handleAddNote = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedId || !noteBody.trim()) return;
    setSavingNote(true);
    try {
      await ledgerApi.addEntityCrmNote({
        entity_type: entityType,
        entity_id: selectedId,
        note_type: noteType,
        body: noteBody.trim(),
        due_date: noteDueDate.trim() || null,
      });
      setNoteBody("");
      setNoteDueDate("");
      await loadDossier(entityType, selectedId);
      notify({ kind: "success", text: `${noteType} added to dossier.` });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    } finally {
      setSavingNote(false);
    }
  };

  const handleToggleTodo = async (noteId: string, completed: boolean) => {
    if (!selectedId) return;
    try {
      await ledgerApi.toggleEntityTodo(noteId, completed);
      await loadDossier(entityType, selectedId);
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleDeleteNote = async (noteId: string) => {
    if (!selectedId) return;
    try {
      await ledgerApi.deleteEntityCrmNote(noteId);
      await loadDossier(entityType, selectedId);
      notify({ kind: "info", text: "Note deleted." });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  return (
    <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 min-h-[540px]">
      {/* Left List */}
      <div className="lg:col-span-4 flex flex-col rounded-xl border border-slate-800 bg-slate-900/60 overflow-hidden">
        <div className="border-b border-slate-800 p-3 space-y-2.5">
          <div className="grid grid-cols-3 gap-1 rounded-lg bg-slate-950 p-1 border border-slate-800">
            {(["CUSTOMER", "VENDOR", "EMPLOYEE"] as const).map((t) => (
              <button
                key={t}
                type="button"
                onClick={() => {
                  setEntityType(t);
                  setSelectedId(null);
                }}
                className={`rounded-md px-2 py-1 text-[11px] font-semibold transition-colors ${
                  entityType === t
                    ? "bg-sky-500 text-slate-950"
                    : "text-slate-400 hover:text-slate-100"
                }`}
              >
                {t === "CUSTOMER" ? "Customers" : t === "VENDOR" ? "Vendors" : "Employees"}
              </button>
            ))}
          </div>
          <div className="relative">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-500" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={`Search ${entityType.toLowerCase()}s...`}
              className={`${inputCls} w-full pl-8`}
            />
          </div>
        </div>
        <div className="flex-1 overflow-auto divide-y divide-slate-800/70 max-h-[520px]">
          {loadingList ? (
            <div className="p-6 text-center text-xs text-slate-400">
              Loading {entityType.toLowerCase()}s...
            </div>
          ) : entityItems.length === 0 ? (
            <div className="p-6 text-center text-xs text-slate-500">
              No {entityType.toLowerCase()}s found.
            </div>
          ) : (
            entityItems.map((item) => {
              const active = item.id === selectedId;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setSelectedId(item.id)}
                  className={`w-full px-3.5 py-2.5 text-left transition-colors ${
                    active
                      ? "bg-sky-500/15 border-l-2 border-l-sky-500"
                      : "hover:bg-slate-800/50 border-l-2 border-l-transparent"
                  }`}
                >
                  <div className="truncate text-xs font-semibold text-slate-100">
                    {item.name}
                  </div>
                  <div className="truncate text-[11px] text-slate-400">
                    {item.sub}
                  </div>
                </button>
              );
            })
          )}
        </div>
      </div>

      {/* Right Dossier */}
      <div className="lg:col-span-8 flex flex-col rounded-xl border border-slate-800 bg-slate-900/60 overflow-hidden">
        {loadingDossier && !dossier ? (
          <div className="flex flex-1 items-center justify-center p-10 text-sm text-slate-400">
            <RefreshCw className="mr-2 h-4 w-4 animate-spin text-sky-400" />
            Loading dossier...
          </div>
        ) : !dossier ? (
          <div className="flex flex-1 flex-col items-center justify-center p-10 text-center text-sm text-slate-500">
            <Building2 className="mb-2 h-8 w-8 text-slate-700" />
            Select a record from the left pane to inspect its CRM dossier.
          </div>
        ) : (
          <>
            <div className="border-b border-slate-800 bg-slate-950/60 p-4 flex flex-wrap items-start justify-between gap-4">
              <div className="min-w-0 space-y-1">
                <div className="flex items-center gap-2">
                  <span className="rounded border border-sky-500/30 bg-sky-500/15 px-2 py-0.5 text-[10px] font-semibold uppercase text-sky-300">
                    {dossier.entity_type}
                  </span>
                  <span className="text-[11px] text-slate-400">
                    {dossier.attachments_count} attachment(s)
                  </span>
                </div>
                <h3 className="text-lg font-semibold text-slate-100 truncate">
                  {dossier.display_name}
                </h3>
                {dossier.subtitle && (
                  <p className="text-xs text-slate-400">{dossier.subtitle}</p>
                )}
                <div className="flex flex-wrap gap-x-4 gap-y-1 pt-1 text-[11px] text-slate-400">
                  {dossier.email && <span>Email: {dossier.email}</span>}
                  {dossier.phone && <span>Phone: {dossier.phone}</span>}
                  {dossier.address && <span>Address: {dossier.address}</span>}
                </div>
              </div>
              <div className="rounded-xl border border-slate-800 bg-slate-900 px-4 py-2.5 text-right">
                <div className="text-[10px] uppercase tracking-wider text-slate-400">
                  Open Balance
                </div>
                <div className="mt-0.5 font-mono text-lg font-semibold text-emerald-400">
                  {formatCents(dossier.open_balance_cents)}
                </div>
              </div>
            </div>

            <div className="flex items-center justify-between border-b border-slate-800 px-4 py-2 bg-slate-950/40">
              <div className="flex items-center gap-1">
                <button
                  type="button"
                  onClick={() => setDossierTab("TXNS")}
                  className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
                    dossierTab === "TXNS"
                      ? "bg-slate-800 text-slate-100"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  Transaction History ({dossier.transactions.length})
                </button>
                <button
                  type="button"
                  onClick={() => setDossierTab("NOTES")}
                  className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
                    dossierTab === "NOTES"
                      ? "bg-slate-800 text-slate-100"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  Notes & Follow-Up To-Dos ({dossier.notes.length})
                </button>
              </div>
              <button
                type="button"
                onClick={() => selectedId && void loadDossier(entityType, selectedId)}
                className="rounded-md p-1.5 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
                title="Refresh dossier"
              >
                <RefreshCw className={`h-3.5 w-3.5 ${loadingDossier ? "animate-spin" : ""}`} />
              </button>
            </div>

            <div className="flex-1 overflow-auto p-4">
              {dossierTab === "TXNS" ? (
                dossier.transactions.length === 0 ? (
                  <div className="py-10 text-center text-xs text-slate-500">
                    No transactions recorded for this entity.
                  </div>
                ) : (
                  <div className="overflow-x-auto">
                    <table className="w-full text-left text-xs">
                      <thead className="border-b border-slate-800 text-[11px] uppercase text-slate-400">
                        <tr>
                          <th className="py-2 pr-3">Date</th>
                          <th className="py-2 pr-3">Type</th>
                          <th className="py-2 pr-3">Doc #</th>
                          <th className="py-2 pr-3">Status</th>
                          <th className="py-2 pr-3">Memo</th>
                          <th className="py-2 pr-3 text-right">Amount</th>
                          <th className="py-2 text-right">Open</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-800/70">
                        {dossier.transactions.map((t) => (
                          <tr key={t.id} className="hover:bg-slate-800/40">
                            <td className="py-2 pr-3 font-mono text-slate-300 whitespace-nowrap">
                              {t.txn_date}
                            </td>
                            <td className="py-2 pr-3 whitespace-nowrap">
                              <span className="rounded border border-slate-700 bg-slate-950 px-1.5 py-0.5 text-[10px] text-slate-300">
                                {t.doc_type}
                              </span>
                            </td>
                            <td className="py-2 pr-3 font-mono text-sky-400 whitespace-nowrap">
                              {t.doc_number}
                            </td>
                            <td className="py-2 pr-3 whitespace-nowrap text-slate-300">
                              {t.status}
                            </td>
                            <td className="py-2 pr-3 text-slate-400 max-w-xs truncate">
                              {t.memo || "—"}
                            </td>
                            <td className="py-2 pr-3 text-right font-mono text-slate-100 whitespace-nowrap">
                              {formatCents(t.amount_cents)}
                            </td>
                            <td className="py-2 text-right font-mono text-amber-400 whitespace-nowrap">
                              {t.open_balance_cents > 0 ? formatCents(t.open_balance_cents) : "—"}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )
              ) : (
                <div className="space-y-4">
                  <form
                    onSubmit={handleAddNote}
                    className="rounded-xl border border-slate-800 bg-slate-950/70 p-3 space-y-2.5"
                  >
                    <div className="flex flex-wrap items-center gap-2">
                      <select
                        value={noteType}
                        onChange={(e) =>
                          setNoteType(e.target.value as "NOTE" | "TODO" | "CALL" | "EMAIL")
                        }
                        className={inputCls}
                      >
                        <option value="NOTE">Note</option>
                        <option value="TODO">Follow-Up To-Do</option>
                        <option value="CALL">Call Log</option>
                        <option value="EMAIL">Email Log</option>
                      </select>
                      <input
                        type="date"
                        value={noteDueDate}
                        onChange={(e) => setNoteDueDate(e.target.value)}
                        className={inputCls}
                        title="Optional due date"
                      />
                      <span className="text-[11px] text-slate-500">
                        Optional follow-up due date
                      </span>
                    </div>
                    <div className="flex gap-2">
                      <input
                        type="text"
                        value={noteBody}
                        onChange={(e) => setNoteBody(e.target.value)}
                        placeholder="Add CRM note, call summary, or follow-up action..."
                        className={`${inputCls} flex-1`}
                      />
                      <button
                        type="submit"
                        disabled={savingNote || !noteBody.trim()}
                        className="inline-flex items-center gap-1.5 rounded-lg bg-sky-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-50"
                      >
                        <Plus className="h-3.5 w-3.5" />
                        Add
                      </button>
                    </div>
                  </form>

                  {dossier.notes.length === 0 ? (
                    <div className="py-8 text-center text-xs text-slate-500">
                      No notes or follow-ups yet.
                    </div>
                  ) : (
                    <div className="space-y-2">
                      {dossier.notes.map((n) => (
                        <div
                          key={n.id}
                          className={`flex items-start gap-3 rounded-xl border p-3 ${
                            n.completed
                              ? "border-slate-800/60 bg-slate-950/40 opacity-70"
                              : "border-slate-800 bg-slate-950/70"
                          }`}
                        >
                          <input
                            type="checkbox"
                            checked={n.completed}
                            onChange={(e) => void handleToggleTodo(n.id, e.target.checked)}
                            className="mt-0.5 h-4 w-4 rounded border-slate-700 bg-slate-900 accent-emerald-500"
                            title="Mark completed"
                          />
                          <div className="min-w-0 flex-1">
                            <div className="flex flex-wrap items-center gap-2 text-[10px]">
                              <span
                                className={`rounded border px-1.5 py-0.5 font-semibold uppercase ${
                                  n.note_type === "TODO"
                                    ? "border-amber-500/30 bg-amber-500/15 text-amber-300"
                                    : n.note_type === "CALL"
                                      ? "border-emerald-500/30 bg-emerald-500/15 text-emerald-300"
                                      : n.note_type === "EMAIL"
                                        ? "border-violet-500/30 bg-violet-500/15 text-violet-300"
                                        : "border-slate-700 bg-slate-800 text-slate-300"
                                }`}
                              >
                                {n.note_type}
                              </span>
                              {n.due_date && (
                                <span className="font-mono text-amber-400">
                                  Due: {n.due_date}
                                </span>
                              )}
                              <span className="text-slate-500">
                                {n.created_at.slice(0, 10)}
                              </span>
                            </div>
                            <p
                              className={`mt-1 text-xs ${
                                n.completed ? "line-through text-slate-500" : "text-slate-200"
                              }`}
                            >
                              {n.body}
                            </p>
                          </div>
                          <button
                            type="button"
                            onClick={() => void handleDeleteNote(n.id)}
                            className="rounded p-1 text-slate-500 hover:bg-rose-500/15 hover:text-rose-400"
                            title="Delete note"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}
            </div>
          </>
        )}
      </div>
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/* 2. BATCH_ENTER (Spreadsheet Batch Entry)                                   */
/* -------------------------------------------------------------------------- */

interface BatchDraftRow {
  key: string;
  txn_date: string;
  doc_number: string;
  counterparty: string;
  primary_account_id: string;
  offset_account_id: string;
  amount: string;
  memo: string;
}

const BatchEnterTab: React.FC<{
  accounts: AccountWithBalance[];
  onDataChanged: () => Promise<void>;
  notify: (b: BannerState) => void;
}> = ({ accounts, onDataChanged, notify }) => {
  const defaultPrimary = useMemo(
    () => findAccount(accounts, (a) => a.account.account_subtype === "Bank"),
    [accounts]
  );
  const defaultOffset = useMemo(
    () =>
      findAccount(
        accounts,
        (a) => a.account.account_type === "Expense" || a.account.account_type === "Revenue"
      ),
    [accounts]
  );

  const makeRow = (idx: number): BatchDraftRow => ({
    key: `${Date.now()}-${idx}-${Math.random().toString(36).slice(2, 6)}`,
    txn_date: todayIsoDate(),
    doc_number: "",
    counterparty: "",
    primary_account_id: defaultPrimary,
    offset_account_id: defaultOffset,
    amount: "",
    memo: "",
  });

  const [txnType, setTxnType] = useState("CHECK");
  const [rows, setRows] = useState<BatchDraftRow[]>(() => [makeRow(1), makeRow(2), makeRow(3)]);
  const [showPaste, setShowPaste] = useState(false);
  const [tsvText, setTsvText] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [result, setResult] = useState<BatchEnterResult | null>(null);

  const resolveAccountId = (raw: string, fallback: string): string => {
    const token = raw.trim().toLowerCase();
    if (!token) return fallback;
    const match = accounts.find(
      (a) =>
        a.account.id.toLowerCase() === token ||
        a.account.code.toLowerCase() === token ||
        a.account.name.toLowerCase() === token ||
        `${a.account.code} - ${a.account.name}`.toLowerCase() === token ||
        `${a.account.code} — ${a.account.name}`.toLowerCase() === token
    );
    return match ? match.account.id : fallback;
  };

  const handleImportTsv = () => {
    const lines = tsvText
      .split(/\r?\n/)
      .map((l) => l.trimEnd())
      .filter((l) => l.trim().length > 0);
    if (lines.length === 0) return;

    const parsed: BatchDraftRow[] = lines.map((line, i) => {
      const cols = line.split("\t");
      return {
        key: `tsv-${Date.now()}-${i}`,
        txn_date: cols[0]?.trim() || todayIsoDate(),
        doc_number: cols[1]?.trim() || "",
        counterparty: cols[2]?.trim() || "",
        primary_account_id: resolveAccountId(cols[3] || "", defaultPrimary),
        offset_account_id: resolveAccountId(cols[4] || "", defaultOffset),
        amount: cols[5]?.trim() || "",
        memo: cols[6]?.trim() || "",
      };
    });
    setRows(parsed);
    setShowPaste(false);
    setTsvText("");
    notify({ kind: "info", text: `Imported ${parsed.length} row(s) from pasted TSV.` });
  };

  const totalCents = useMemo(
    () =>
      rows.reduce((sum, r) => {
        const c = parseDollarsToCents(r.amount || "0");
        return sum + (Number.isFinite(c) ? c : 0);
      }, 0),
    [rows]
  );

  const handleSubmit = async () => {
    const nonEmpty = rows.filter(
      (r) => r.amount.trim() !== "" || r.counterparty.trim() !== "" || r.memo.trim() !== ""
    );
    if (nonEmpty.length === 0) {
      notify({ kind: "error", text: "Add at least one populated row before submitting." });
      return;
    }
    setSubmitting(true);
    setResult(null);
    try {
      const res = await ledgerApi.batchEnterTransactions({
        txn_type: txnType,
        rows: nonEmpty.map((r) => ({
          txn_date: r.txn_date || todayIsoDate(),
          doc_number: r.doc_number.trim(),
          counterparty: r.counterparty.trim(),
          primary_account_id: r.primary_account_id || defaultPrimary,
          offset_account_id: r.offset_account_id || defaultOffset,
          amount_cents: parseDollarsToCents(r.amount || "0"),
          memo: r.memo.trim(),
        })),
      });
      setResult(res);
      await onDataChanged();
      notify({
        kind: res.errors.length > 0 ? "info" : "success",
        text: `Created ${res.created_count} transaction(s)${
          res.errors.length ? ` with ${res.errors.length} error(s).` : "."
        }`,
      });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    } finally {
      setSubmitting(false);
    }
  };

  const updateRow = (key: string, patch: Partial<BatchDraftRow>) => {
    setRows((prev) => prev.map((r) => (r.key === key ? { ...r, ...patch } : r)));
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-900/60 p-4">
        <div className="flex flex-wrap items-center gap-3">
          <div>
            <label className={labelCls}>Transaction Type</label>
            <select
              value={txnType}
              onChange={(e) => setTxnType(e.target.value)}
              className={`${inputCls} font-semibold`}
            >
              <option value="CHECK">Check</option>
              <option value="DEPOSIT">Deposit</option>
              <option value="CREDIT_CARD">Credit Card</option>
              <option value="BILL">Vendor Bill</option>
              <option value="INVOICE">Customer Invoice</option>
              <option value="JOURNAL_ENTRY">Journal Entry</option>
            </select>
          </div>
          <div className="pt-4 flex items-center gap-2">
            <button
              type="button"
              onClick={() => setRows((prev) => [...prev, makeRow(prev.length + 1)])}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs font-medium text-slate-100 hover:bg-slate-700"
            >
              <Plus className="h-3.5 w-3.5" />
              Add Row
            </button>
            <button
              type="button"
              onClick={() => setShowPaste((v) => !v)}
              className="inline-flex items-center gap-1.5 rounded-lg border border-violet-500/40 bg-violet-500/15 px-3 py-1.5 text-xs font-medium text-violet-300 hover:bg-violet-500/25"
            >
              <ClipboardPaste className="h-3.5 w-3.5" />
              Paste TSV from Excel/Sheets
            </button>
          </div>
        </div>
        <div className="flex items-center gap-4">
          <div className="text-right">
            <div className="text-[10px] uppercase tracking-wider text-slate-400">
              Batch Total ({rows.length} rows)
            </div>
            <div className="font-mono text-base font-semibold text-emerald-400">
              {formatCents(totalCents)}
            </div>
          </div>
          <button
            type="button"
            onClick={() => void handleSubmit()}
            disabled={submitting}
            className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-emerald-400 disabled:opacity-50"
          >
            <Save className="h-3.5 w-3.5" />
            {submitting ? "Posting..." : "Post Batch"}
          </button>
        </div>
      </div>

      {showPaste && (
        <div className="rounded-xl border border-violet-500/30 bg-slate-900/80 p-4 space-y-2.5">
          <div className="flex items-center justify-between">
            <div className="text-xs font-semibold text-violet-300">
              Paste Tab-Separated Rows (TSV)
            </div>
            <button
              type="button"
              onClick={() => setShowPaste(false)}
              className="text-slate-400 hover:text-slate-100"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
          <p className="text-[11px] text-slate-400">
            Columns: <code className="text-slate-300">Date	Doc#	Counterparty	PrimaryAcct(Code/Name)	OffsetAcct(Code/Name)	Amount	Memo</code>
          </p>
          <textarea
            rows={5}
            value={tsvText}
            onChange={(e) => setTsvText(e.target.value)}
            placeholder={"2026-12-01\t1045\tOffice Depot\t1000\t6100\t124.50\tPrinter toner\n2026-12-02\t1046\tAcme Supply\t1000\t5000\t480.00\tShop materials"}
            className={`${inputCls} w-full font-mono`}
          />
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={handleImportTsv}
              className="rounded-lg bg-violet-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-violet-400"
            >
              Parse Into Grid
            </button>
          </div>
        </div>
      )}

      <div className="rounded-xl border border-slate-800 bg-slate-900/50 overflow-x-auto">
        <table className="w-full text-left text-xs min-w-[980px]">
          <thead className="border-b border-slate-800 bg-slate-950 text-[11px] uppercase text-slate-400">
            <tr>
              <th className="px-2 py-2.5 w-8">#</th>
              <th className="px-2 py-2.5 w-32">Date</th>
              <th className="px-2 py-2.5 w-24">Doc #</th>
              <th className="px-2 py-2.5 w-40">Counterparty</th>
              <th className="px-2 py-2.5 w-52">Primary Account</th>
              <th className="px-2 py-2.5 w-52">Offset Account</th>
              <th className="px-2 py-2.5 w-28 text-right">Amount ($)</th>
              <th className="px-2 py-2.5">Memo</th>
              <th className="px-2 py-2.5 w-10" />
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-800/70">
            {rows.map((r, i) => (
              <tr key={r.key} className="hover:bg-slate-800/30">
                <td className="px-2 py-1.5 font-mono text-slate-500">{i + 1}</td>
                <td className="px-2 py-1.5">
                  <input
                    type="date"
                    value={r.txn_date}
                    onChange={(e) => updateRow(r.key, { txn_date: e.target.value })}
                    className={`${inputCls} w-full`}
                  />
                </td>
                <td className="px-2 py-1.5">
                  <input
                    type="text"
                    value={r.doc_number}
                    onChange={(e) => updateRow(r.key, { doc_number: e.target.value })}
                    placeholder="Auto"
                    className={`${inputCls} w-full`}
                  />
                </td>
                <td className="px-2 py-1.5">
                  <input
                    type="text"
                    value={r.counterparty}
                    onChange={(e) => updateRow(r.key, { counterparty: e.target.value })}
                    placeholder="Payee / Customer"
                    className={`${inputCls} w-full`}
                  />
                </td>
                <td className="px-2 py-1.5">
                  <select
                    value={r.primary_account_id}
                    onChange={(e) =>
                      updateRow(r.key, { primary_account_id: e.target.value })
                    }
                    className={`${inputCls} w-full`}
                  >
                    <AccountOptions accounts={accounts} />
                  </select>
                </td>
                <td className="px-2 py-1.5">
                  <select
                    value={r.offset_account_id}
                    onChange={(e) =>
                      updateRow(r.key, { offset_account_id: e.target.value })
                    }
                    className={`${inputCls} w-full`}
                  >
                    <AccountOptions accounts={accounts} />
                  </select>
                </td>
                <td className="px-2 py-1.5">
                  <input
                    type="text"
                    value={r.amount}
                    onChange={(e) => updateRow(r.key, { amount: e.target.value })}
                    placeholder="0.00"
                    className={`${inputCls} w-full text-right font-mono`}
                  />
                </td>
                <td className="px-2 py-1.5">
                  <input
                    type="text"
                    value={r.memo}
                    onChange={(e) => updateRow(r.key, { memo: e.target.value })}
                    placeholder="Description..."
                    className={`${inputCls} w-full`}
                  />
                </td>
                <td className="px-2 py-1.5 text-center">
                  <button
                    type="button"
                    onClick={() =>
                      setRows((prev) =>
                        prev.length > 1 ? prev.filter((x) => x.key !== r.key) : prev
                      )
                    }
                    className="rounded p-1 text-slate-500 hover:bg-rose-500/15 hover:text-rose-400"
                    title="Remove row"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {result && (
        <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4 space-y-2">
          <div className="flex items-center gap-2 text-sm font-semibold text-emerald-400">
            <CheckCircle2 className="h-4 w-4" />
            Batch Result: {result.created_count} created
          </div>
          {result.created_entry_ids.length > 0 && (
            <div className="text-[11px] text-slate-400">
              Entry IDs:{" "}
              <span className="font-mono text-slate-300">
                {result.created_entry_ids.slice(0, 8).join(", ")}
                {result.created_entry_ids.length > 8
                  ? ` (+${result.created_entry_ids.length - 8} more)`
                  : ""}
              </span>
            </div>
          )}
          {result.errors.length > 0 && (
            <div className="rounded-lg border border-rose-500/30 bg-rose-500/10 p-3 space-y-1">
              <div className="text-xs font-semibold text-rose-300">
                Row Errors ({result.errors.length})
              </div>
              <ul className="list-disc pl-4 text-xs text-rose-200 space-y-0.5">
                {result.errors.map((err, i) => (
                  <li key={i}>{err}</li>
                ))}
              </ul>
            </div>
          )}
        </div>
      )}
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/* 3. CDR_CLEANUP (Client Data Review, Cleanup, Comparative & Templates)      */
/* -------------------------------------------------------------------------- */

const CdrCleanupTab: React.FC<{
  accounts: AccountWithBalance[];
  onDataChanged: () => Promise<void>;
  onQuickZoomAccount?: (accountId: string, accountLabel?: string) => void;
  notify: (b: BannerState) => void;
}> = ({ accounts, onDataChanged, onQuickZoomAccount, notify }) => {
  const today = todayIsoDate();
  const currentYear = Number(today.slice(0, 4)) || 2026;

  const [asOfDate, setAsOfDate] = useState(today);
  const [cdr, setCdr] = useState<ClientDataReviewReport | null>(null);
  const [loadingCdr, setLoadingCdr] = useState(false);

  const [writeOffMax, setWriteOffMax] = useState("10.00");
  const [writeOffDate, setWriteOffDate] = useState(today);
  const [badDebtAcct, setBadDebtAcct] = useState(() =>
    findAccount(
      accounts,
      (a) =>
        a.account.account_type === "Expense" &&
        a.account.name.toLowerCase().includes("bad")
    ) || findAccount(accounts, (a) => a.account.account_type === "Expense")
  );
  const [depositAcct, setDepositAcct] = useState(() =>
    findAccount(accounts, (a) => a.account.account_subtype === "Bank")
  );
  const [depositDate, setDepositDate] = useState(today);
  const [cleanupResult, setCleanupResult] = useState<BulkCleanupResult | null>(null);

  const [vdFrom, setVdFrom] = useState(yearStart(currentYear));
  const [vdTo, setVdTo] = useState(today);
  const [vdRows, setVdRows] = useState<VoidedDeletedRow[] | null>(null);
  const [expandedVd, setExpandedVd] = useState<string | null>(null);

  // Comparative report
  const [compType, setCompType] = useState<"PNL" | "BALANCE_SHEET">("PNL");
  const [curFrom, setCurFrom] = useState(yearStart(currentYear));
  const [curTo, setCurTo] = useState(today);
  const [priFrom, setPriFrom] = useState(yearStart(currentYear - 1));
  const [priTo, setPriTo] = useState(yearEnd(currentYear - 1));
  const [compReport, setCompReport] = useState<ComparativeFinancialReport | null>(null);
  const [loadingComp, setLoadingComp] = useState(false);

  // Custom Report Templates CRUD
  const [templates, setTemplates] = useState<CustomReportTemplate[]>([]);
  const [tplName, setTplName] = useState("");
  const [tplType, setTplType] = useState("PNL");
  const [tplEditingId, setTplEditingId] = useState<string | null>(null);

  const loadTemplates = useCallback(async () => {
    try {
      const list = await ledgerApi.listCustomReportTemplates();
      setTemplates(list);
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  }, [notify]);

  useEffect(() => {
    void loadTemplates();
  }, [loadTemplates]);

  const runCdr = async () => {
    setLoadingCdr(true);
    try {
      const r = await ledgerApi.runClientDataReview(asOfDate);
      setCdr(r);
      notify({
        kind: r.total_issues > 0 ? "info" : "success",
        text: `Client Data Review finished: ${r.total_issues} issue(s) across ${r.checks.length} checks.`,
      });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    } finally {
      setLoadingCdr(false);
    }
  };

  const handleWriteOff = async () => {
    try {
      const res = await ledgerApi.bulkWriteOffSmallInvoices(
        parseDollarsToCents(writeOffMax || "0"),
        writeOffDate,
        badDebtAcct
      );
      setCleanupResult(res);
      await onDataChanged();
      notify({ kind: "success", text: res.summary });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleClearUndeposited = async () => {
    try {
      const res = await ledgerApi.clearUndepositedFundsBatch(depositAcct, depositDate);
      setCleanupResult(res);
      await onDataChanged();
      notify({ kind: "success", text: res.summary });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleLoadVd = async () => {
    try {
      const rows = await ledgerApi.getVoidedDeletedTransactionsReport(
        vdFrom || undefined,
        vdTo || undefined
      );
      setVdRows(rows);
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleRunComparative = async () => {
    setLoadingComp(true);
    try {
      const r = await ledgerApi.getComparativeFinancialReport(
        compType,
        curFrom,
        curTo,
        priFrom,
        priTo
      );
      setCompReport(r);
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    } finally {
      setLoadingComp(false);
    }
  };

  const handleSaveTemplate = async () => {
    if (!tplName.trim()) {
      notify({ kind: "error", text: "Enter a template name." });
      return;
    }
    try {
      await ledgerApi.saveCustomReportTemplate({
        id: tplEditingId,
        name: tplName.trim(),
        report_type: tplType,
        config_json: JSON.stringify({
          curFrom,
          curTo,
          priFrom,
          priTo,
        }),
      });
      setTplName("");
      setTplEditingId(null);
      await loadTemplates();
      notify({ kind: "success", text: "Report template saved." });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleDeleteTemplate = async (id: string) => {
    try {
      await ledgerApi.deleteCustomReportTemplate(id);
      await loadTemplates();
      notify({ kind: "info", text: "Template deleted." });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const applyTemplate = (t: CustomReportTemplate) => {
    setCompType(t.report_type === "BALANCE_SHEET" ? "BALANCE_SHEET" : "PNL");
    try {
      const cfg = JSON.parse(t.config_json) as {
        curFrom?: string;
        curTo?: string;
        priFrom?: string;
        priTo?: string;
      };
      if (cfg.curFrom) setCurFrom(cfg.curFrom);
      if (cfg.curTo) setCurTo(cfg.curTo);
      if (cfg.priFrom) setPriFrom(cfg.priFrom);
      if (cfg.priTo) setPriTo(cfg.priTo);
    } catch {
      // ignore malformed JSON
    }
    notify({ kind: "info", text: `Loaded template "${t.name}".` });
  };

  return (
    <div className="space-y-5">
      {/* CDR Runner */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-4">
        <div className="flex flex-wrap items-end justify-between gap-3">
          <div>
            <h3 className="text-sm font-semibold text-slate-100 flex items-center gap-2">
              <ShieldCheck className="h-4 w-4 text-amber-400" />
              Client Data Review (CDR)
            </h3>
            <p className="text-xs text-slate-400">
              Audit books for uncategorized balances, stale items, unbalanced entries, and cleanup opportunities.
            </p>
          </div>
          <div className="flex items-end gap-2">
            <div>
              <label className={labelCls}>As-of Date</label>
              <input
                type="date"
                value={asOfDate}
                onChange={(e) => setAsOfDate(e.target.value)}
                className={inputCls}
              />
            </div>
            <button
              type="button"
              onClick={() => void runCdr()}
              disabled={loadingCdr}
              className="inline-flex items-center gap-1.5 rounded-lg bg-amber-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-amber-400 disabled:opacity-50"
            >
              <Sparkles className="h-3.5 w-3.5" />
              {loadingCdr ? "Scanning..." : "Run Client Data Review"}
            </button>
          </div>
        </div>

        {cdr && (
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
            {cdr.checks.map((c) => (
              <div
                key={c.code}
                className="rounded-xl border border-slate-800 bg-slate-950/70 p-3.5 space-y-2"
              >
                <div className="flex items-start justify-between gap-2">
                  <span className="text-xs font-semibold text-slate-100">{c.title}</span>
                  <span
                    className={`shrink-0 rounded border px-1.5 py-0.5 text-[10px] font-semibold uppercase ${severityClasses(
                      c.severity
                    )}`}
                  >
                    {c.severity}
                  </span>
                </div>
                <div className="flex items-baseline gap-3 font-mono text-xs">
                  <span className="text-slate-300">
                    Count: <strong className="text-slate-100">{c.count}</strong>
                  </span>
                  {c.amount_cents !== 0 && (
                    <span className="text-amber-400">{formatCents(c.amount_cents)}</span>
                  )}
                </div>
                <p className="text-[11px] text-slate-400 leading-relaxed">{c.detail}</p>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Cleanup Actions */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-rose-300">
            Bulk Write-Off Small Invoices
          </h4>
          <div className="grid grid-cols-2 gap-2.5">
            <div>
              <label className={labelCls}>Max Balance ($)</label>
              <input
                type="text"
                value={writeOffMax}
                onChange={(e) => setWriteOffMax(e.target.value)}
                className={`${inputCls} w-full font-mono`}
              />
            </div>
            <div>
              <label className={labelCls}>Write-Off Date</label>
              <input
                type="date"
                value={writeOffDate}
                onChange={(e) => setWriteOffDate(e.target.value)}
                className={`${inputCls} w-full`}
              />
            </div>
          </div>
          <div>
            <label className={labelCls}>Bad Debt Expense Account</label>
            <select
              value={badDebtAcct}
              onChange={(e) => setBadDebtAcct(e.target.value)}
              className={`${inputCls} w-full`}
            >
              <AccountOptions accounts={accounts} />
            </select>
          </div>
          <button
            type="button"
            onClick={() => void handleWriteOff()}
            className="rounded-lg bg-rose-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-rose-400"
          >
            Write Off Small Invoices
          </button>
        </div>

        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-emerald-300">
            Clear Undeposited Funds Batch
          </h4>
          <div>
            <label className={labelCls}>Target Bank Deposit Account</label>
            <select
              value={depositAcct}
              onChange={(e) => setDepositAcct(e.target.value)}
              className={`${inputCls} w-full`}
            >
              <AccountOptions accounts={accounts} />
            </select>
          </div>
          <div>
            <label className={labelCls}>Deposit Date</label>
            <input
              type="date"
              value={depositDate}
              onChange={(e) => setDepositDate(e.target.value)}
              className={`${inputCls} w-full`}
            />
          </div>
          <button
            type="button"
            onClick={() => void handleClearUndeposited()}
            className="rounded-lg bg-emerald-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400"
          >
            Batch Deposit Undeposited Funds
          </button>
        </div>
      </div>

      {cleanupResult && (
        <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-3.5 text-xs text-emerald-200 flex flex-wrap items-center justify-between gap-2">
          <span>{cleanupResult.summary}</span>
          <span className="font-mono font-semibold">
            {cleanupResult.affected_count} item(s) · {formatCents(cleanupResult.total_amount_cents)}
          </span>
        </div>
      )}

      {/* Voided / Deleted Transactions Diff Report */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
        <div className="flex flex-wrap items-end justify-between gap-3">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-slate-200 flex items-center gap-2">
            <AlertTriangle className="h-3.5 w-3.5 text-amber-400" />
            Voided / Deleted Transactions Diff Report
          </h4>
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="date"
              value={vdFrom}
              onChange={(e) => setVdFrom(e.target.value)}
              className={inputCls}
            />
            <span className="text-xs text-slate-500">to</span>
            <input
              type="date"
              value={vdTo}
              onChange={(e) => setVdTo(e.target.value)}
              className={inputCls}
            />
            <button
              type="button"
              onClick={() => void handleLoadVd()}
              className="rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs font-medium text-slate-100 hover:bg-slate-700"
            >
              Load Diff Report
            </button>
          </div>
        </div>
        {vdRows && (
          vdRows.length === 0 ? (
            <div className="py-4 text-xs text-slate-500">
              No voided or deleted transactions in this date range.
            </div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-slate-800 text-[11px] uppercase text-slate-400">
                  <tr>
                    <th className="py-2 pr-3">Timestamp</th>
                    <th className="py-2 pr-3">Action</th>
                    <th className="py-2 pr-3">Entity</th>
                    <th className="py-2 pr-3">Actor</th>
                    <th className="py-2 pr-3">Summary</th>
                    <th className="py-2 text-right">Diff</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {vdRows.map((row) => (
                    <React.Fragment key={row.id}>
                      <tr className="hover:bg-slate-800/30">
                        <td className="py-2 pr-3 font-mono text-slate-400 whitespace-nowrap">
                          {row.timestamp.slice(0, 19).replace("T", " ")}
                        </td>
                        <td className="py-2 pr-3">
                          <span className="rounded border border-rose-500/30 bg-rose-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-rose-300">
                            {row.action}
                          </span>
                        </td>
                        <td className="py-2 pr-3 text-slate-300">{row.entity_type}</td>
                        <td className="py-2 pr-3 text-slate-400">{row.actor}</td>
                        <td className="py-2 pr-3 text-slate-200">{row.summary}</td>
                        <td className="py-2 text-right">
                          {row.diff_json ? (
                            <button
                              type="button"
                              onClick={() =>
                                setExpandedVd(expandedVd === row.id ? null : row.id)
                              }
                              className="text-sky-400 hover:underline text-[11px]"
                            >
                              {expandedVd === row.id ? "Hide" : "View Diff"}
                            </button>
                          ) : (
                            <span className="text-slate-600">—</span>
                          )}
                        </td>
                      </tr>
                      {expandedVd === row.id && row.diff_json && (
                        <tr>
                          <td colSpan={6} className="bg-slate-950 p-3">
                            <pre className="max-h-40 overflow-auto text-[11px] font-mono text-slate-300">
                              {row.diff_json}
                            </pre>
                          </td>
                        </tr>
                      )}
                    </React.Fragment>
                  ))}
                </tbody>
              </table>
            </div>
          )
        )}
      </div>

      {/* Comparative Financial Report + Custom Templates */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-4">
        <div className="xl:col-span-8 rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
          <div className="flex flex-wrap items-end justify-between gap-3">
            <h4 className="text-xs font-semibold uppercase tracking-wider text-sky-300 flex items-center gap-2">
              <FileBarChart2 className="h-3.5 w-3.5" />
              Comparative Financial Report
            </h4>
            <button
              type="button"
              onClick={() => void handleRunComparative()}
              disabled={loadingComp}
              className="rounded-lg bg-sky-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-50"
            >
              {loadingComp ? "Running..." : "Run Comparison"}
            </button>
          </div>
          <div className="grid grid-cols-2 sm:grid-cols-5 gap-2">
            <div>
              <label className={labelCls}>Report</label>
              <select
                value={compType}
                onChange={(e) => setCompType(e.target.value as "PNL" | "BALANCE_SHEET")}
                className={`${inputCls} w-full`}
              >
                <option value="PNL">Profit & Loss</option>
                <option value="BALANCE_SHEET">Balance Sheet</option>
              </select>
            </div>
            <div>
              <label className={labelCls}>Current From</label>
              <input
                type="date"
                value={curFrom}
                onChange={(e) => setCurFrom(e.target.value)}
                className={`${inputCls} w-full`}
              />
            </div>
            <div>
              <label className={labelCls}>Current To</label>
              <input
                type="date"
                value={curTo}
                onChange={(e) => setCurTo(e.target.value)}
                className={`${inputCls} w-full`}
              />
            </div>
            <div>
              <label className={labelCls}>Prior From</label>
              <input
                type="date"
                value={priFrom}
                onChange={(e) => setPriFrom(e.target.value)}
                className={`${inputCls} w-full`}
              />
            </div>
            <div>
              <label className={labelCls}>Prior To</label>
              <input
                type="date"
                value={priTo}
                onChange={(e) => setPriTo(e.target.value)}
                className={`${inputCls} w-full`}
              />
            </div>
          </div>

          {compReport && (
            <div className="overflow-x-auto max-h-[360px]">
              <table className="w-full text-left text-xs">
                <thead className="sticky top-0 border-b border-slate-800 bg-slate-950 text-[11px] uppercase text-slate-400">
                  <tr>
                    <th className="py-2 pr-3">Account</th>
                    <th className="py-2 pr-3">Section</th>
                    <th className="py-2 pr-3 text-right">{compReport.current_label}</th>
                    <th className="py-2 pr-3 text-right">{compReport.prior_label}</th>
                    <th className="py-2 pr-3 text-right">Change</th>
                    <th className="py-2 pr-3 text-right">% Chg</th>
                    <th className="py-2 text-right">Drilldown</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {compReport.rows.map((r) => (
                    <tr key={`${r.section}-${r.account_id}`} className="hover:bg-slate-800/40">
                      <td className="py-1.5 pr-3 text-slate-200">
                        <span className="font-mono text-slate-500 mr-1.5">{r.account_code}</span>
                        {r.account_name}
                      </td>
                      <td className="py-1.5 pr-3 text-[10px] uppercase text-slate-400">
                        {r.section}
                      </td>
                      <td className="py-1.5 pr-3 text-right font-mono text-slate-100">
                        {formatCents(r.current_cents)}
                      </td>
                      <td className="py-1.5 pr-3 text-right font-mono text-slate-400">
                        {formatCents(r.prior_cents)}
                      </td>
                      <td
                        className={`py-1.5 pr-3 text-right font-mono ${
                          r.change_cents >= 0 ? "text-emerald-400" : "text-rose-400"
                        }`}
                      >
                        {formatCents(r.change_cents)}
                      </td>
                      <td className="py-1.5 pr-3 text-right font-mono text-slate-300">
                        {r.change_pct !== null ? `${r.change_pct.toFixed(1)}%` : "—"}
                      </td>
                      <td className="py-1.5 text-right">
                        <button
                          type="button"
                          onClick={() =>
                            onQuickZoomAccount?.(
                              r.account_id,
                              `${r.account_code} — ${r.account_name}`
                            )
                          }
                          className="rounded border border-sky-500/30 bg-sky-500/15 px-2 py-0.5 text-[10px] font-semibold text-sky-300 hover:bg-sky-500/25"
                        >
                          QuickZoom
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
                <tfoot className="border-t border-slate-700 bg-slate-950/70 font-mono text-xs font-semibold">
                  <tr>
                    <td colSpan={2} className="py-2 pr-3 text-slate-200">
                      Totals
                    </td>
                    <td className="py-2 pr-3 text-right text-slate-100">
                      {formatCents(compReport.current_total_cents)}
                    </td>
                    <td className="py-2 pr-3 text-right text-slate-400">
                      {formatCents(compReport.prior_total_cents)}
                    </td>
                    <td className="py-2 pr-3 text-right text-sky-400">
                      {formatCents(compReport.current_total_cents - compReport.prior_total_cents)}
                    </td>
                    <td colSpan={2} />
                  </tr>
                </tfoot>
              </table>
            </div>
          )}
        </div>

        {/* Custom Report Templates */}
        <div className="xl:col-span-4 rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-violet-300">
            Custom Report Templates
          </h4>
          <div className="space-y-2 rounded-lg border border-slate-800 bg-slate-950/60 p-3">
            <input
              type="text"
              value={tplName}
              onChange={(e) => setTplName(e.target.value)}
              placeholder="Template name (e.g. YoY Board P&L)"
              className={`${inputCls} w-full`}
            />
            <div className="flex items-center gap-2">
              <select
                value={tplType}
                onChange={(e) => setTplType(e.target.value)}
                className={`${inputCls} flex-1`}
              >
                <option value="PNL">PNL</option>
                <option value="BALANCE_SHEET">BALANCE_SHEET</option>
              </select>
              <button
                type="button"
                onClick={() => void handleSaveTemplate()}
                className="inline-flex items-center gap-1 rounded-lg bg-violet-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-violet-400"
              >
                <Save className="h-3.5 w-3.5" />
                {tplEditingId ? "Update" : "Save"}
              </button>
            </div>
          </div>
          <div className="space-y-2 max-h-60 overflow-auto">
            {templates.length === 0 ? (
              <div className="py-4 text-center text-xs text-slate-500">
                No saved templates yet.
              </div>
            ) : (
              templates.map((t) => (
                <div
                  key={t.id}
                  className="flex items-center justify-between gap-2 rounded-lg border border-slate-800 bg-slate-950/60 px-3 py-2"
                >
                  <button
                    type="button"
                    onClick={() => applyTemplate(t)}
                    className="min-w-0 flex-1 text-left"
                  >
                    <div className="truncate text-xs font-semibold text-slate-100 hover:text-sky-300">
                      {t.name}
                    </div>
                    <div className="text-[10px] text-slate-500">{t.report_type}</div>
                  </button>
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => {
                        setTplEditingId(t.id);
                        setTplName(t.name);
                        setTplType(t.report_type);
                      }}
                      className="rounded px-1.5 py-0.5 text-[10px] text-slate-400 hover:bg-slate-800 hover:text-slate-100"
                    >
                      Edit
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleDeleteTemplate(t.id)}
                      className="rounded p-1 text-slate-500 hover:bg-rose-500/15 hover:text-rose-400"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/* 4. PAYROLL_TAX (Withholding, Runs, 941/940/W-2/W-3, NACHA ACH, W-9/1099)   */
/* -------------------------------------------------------------------------- */

const PayrollTaxTab: React.FC<{
  accounts: AccountWithBalance[];
  onDataChanged: () => Promise<void>;
  notify: (b: BannerState) => void;
}> = ({ accounts, onDataChanged, notify }) => {
  const today = todayIsoDate();
  const currentYear = Number(today.slice(0, 4)) || 2026;
  const [section, setSection] = useState<"RUN" | "FORMS" | "NACHA" | "W9_1099">("RUN");

  const [employees, setEmployees] = useState<Employee[]>([]);
  const [vendors, setVendors] = useState<Vendor[]>([]);
  const [runs, setRuns] = useState<PayrollTaxRunRecord[]>([]);

  // Run Payroll state
  const [employeeId, setEmployeeId] = useState("");
  const [payDate, setPayDate] = useState(today);
  const [periodStart, setPeriodStart] = useState(today);
  const [periodEnd, setPeriodEnd] = useState(today);
  const [grossPay, setGrossPay] = useState("2500.00");
  const [ytdGross, setYtdGross] = useState("0.00");
  const [payPeriods, setPayPeriods] = useState(26);
  const [filingStatus, setFilingStatus] = useState("SINGLE");
  const [allowances, setAllowances] = useState(0);
  const [preTax401k, setPreTax401k] = useState("150.00");
  const [preTaxHealth, setPreTaxHealth] = useState("100.00");
  const [sutaBps, setSutaBps] = useState(270);
  const [ptoAccrued, setPtoAccrued] = useState("4");
  const [ptoUsed, setPtoUsed] = useState("0");
  const [bankAcct, setBankAcct] = useState(() =>
    findAccount(accounts, (a) => a.account.account_subtype === "Bank")
  );
  const [expAcct, setExpAcct] = useState(() =>
    findAccount(
      accounts,
      (a) =>
        a.account.account_type === "Expense" &&
        a.account.name.toLowerCase().includes("payroll")
    ) || findAccount(accounts, (a) => a.account.account_type === "Expense")
  );
  const [liabAcct, setLiabAcct] = useState(() =>
    findAccount(
      accounts,
      (a) =>
        a.account.account_type === "Liability" &&
        a.account.name.toLowerCase().includes("payroll")
    ) || findAccount(accounts, (a) => a.account.account_type === "Liability")
  );
  const [preview, setPreview] = useState<PayrollTaxBreakdown | null>(null);
  const [runningPayroll, setRunningPayroll] = useState(false);

  // Forms state
  const [formYear, setFormYear] = useState(currentYear);
  const [formQuarter, setFormQuarter] = useState(Math.ceil((new Date().getMonth() + 1) / 3));
  const [form941, setForm941] = useState<Form941Summary | null>(null);
  const [form940, setForm940] = useState<Form940Summary | null>(null);
  const [w2w3, setW2w3] = useState<W2W3SummaryReport | null>(null);

  // NACHA state
  const [nachaCompany, setNachaCompany] = useState("ACME LEDGER INC");
  const [nachaEin, setNachaEin] = useState("123456789");
  const [nachaBank, setNachaBank] = useState("FIRST NATIONAL BANK");
  const [nachaRouting, setNachaRouting] = useState("021000021");
  const [nachaDate, setNachaDate] = useState(today);
  const [nachaSec, setNachaSec] = useState("PPD");
  const [nachaEntries, setNachaEntries] = useState<NachaEntryInput[]>([
    {
      recipient_name: "Jane Doe",
      routing_number: "021000021",
      account_number: "1234567890",
      account_type: "CHECKING",
      amount_cents: 185000,
      id_number: "EMP-001",
    },
  ]);
  const [nachaOutput, setNachaOutput] = useState("");

  // W-9 / 1099 state
  const [w9VendorId, setW9VendorId] = useState("");
  const [w9TinType, setW9TinType] = useState("EIN");
  const [w9Tin, setW9Tin] = useState("");
  const [w9LegalName, setW9LegalName] = useState("");
  const [w9Class, setW9Class] = useState("LLC");
  const [w9Date, setW9Date] = useState(today);
  const [w9Eligible, setW9Eligible] = useState(true);
  const [w9Notes, setW9Notes] = useState("");
  const [w9List, setW9List] = useState<VendorW9Record[]>([]);
  const [comp1099Year, setComp1099Year] = useState(currentYear);
  const [comp1099, setComp1099] = useState<Compliance1099Report | null>(null);

  const loadBase = useCallback(async () => {
    try {
      const [emps, vends, taxRuns, w9s] = await Promise.all([
        ledgerApi.listEmployees(),
        ledgerApi.listVendors(),
        ledgerApi.listPayrollTaxRuns(),
        ledgerApi.listVendorW9s(),
      ]);
      setEmployees(emps);
      setVendors(vends);
      setRuns(taxRuns);
      setW9List(w9s);
      if (emps.length > 0 && !employeeId) setEmployeeId(emps[0].id);
      if (vends.length > 0 && !w9VendorId) setW9VendorId(vends[0].id);
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  }, [employeeId, w9VendorId, notify]);

  useEffect(() => {
    void loadBase();
  }, [loadBase]);

  const calcPreview = useCallback(async () => {
    try {
      const b = await ledgerApi.calculatePayrollWithholding({
        gross_pay_cents: parseDollarsToCents(grossPay || "0"),
        ytd_gross_before_cents: parseDollarsToCents(ytdGross || "0"),
        pay_periods_per_year: payPeriods,
        filing_status: filingStatus,
        allowances,
        pre_tax_401k_cents: parseDollarsToCents(preTax401k || "0"),
        pre_tax_health_cents: parseDollarsToCents(preTaxHealth || "0"),
        suta_rate_bps: sutaBps,
      });
      setPreview(b);
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  }, [grossPay, ytdGross, payPeriods, filingStatus, allowances, preTax401k, preTaxHealth, sutaBps, notify]);

  useEffect(() => {
    if (section !== "RUN") return;
    const t = setTimeout(() => {
      void calcPreview();
    }, 220);
    return () => clearTimeout(t);
  }, [section, calcPreview]);

  const handleRunPayroll = async () => {
    if (!employeeId) {
      notify({ kind: "error", text: "Select an employee first." });
      return;
    }
    setRunningPayroll(true);
    try {
      const rec = await ledgerApi.runFullPayrollV2({
        employee_id: employeeId,
        pay_date: payDate,
        period_start: periodStart,
        period_end: periodEnd,
        gross_pay_cents: parseDollarsToCents(grossPay || "0"),
        pay_periods_per_year: payPeriods,
        filing_status: filingStatus,
        pre_tax_401k_cents: parseDollarsToCents(preTax401k || "0"),
        pre_tax_health_cents: parseDollarsToCents(preTaxHealth || "0"),
        suta_rate_bps: sutaBps,
        pto_accrued_hours: Number(ptoAccrued) || 0,
        pto_used_hours: Number(ptoUsed) || 0,
        bank_account_id: bankAcct,
        payroll_expense_account_id: expAcct,
        tax_liability_account_id: liabAcct,
      });
      notify({
        kind: "success",
        text: `Payroll posted for ${rec.employee_name}: Net ${formatCents(rec.breakdown.net_pay_cents)}`,
      });
      await loadBase();
      await onDataChanged();
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    } finally {
      setRunningPayroll(false);
    }
  };

  const loadForms = async () => {
    try {
      const [f941, f940, w2] = await Promise.all([
        ledgerApi.generateForm941Summary(formYear, formQuarter),
        ledgerApi.generateForm940Summary(formYear),
        ledgerApi.generateW2W3Summaries(formYear),
      ]);
      setForm941(f941);
      setForm940(f940);
      setW2w3(w2);
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleBuildNacha = async () => {
    try {
      const txt = await ledgerApi.exportNachaAchFile({
        company_name: nachaCompany,
        company_ein: nachaEin,
        bank_name: nachaBank,
        originating_routing: nachaRouting,
        effective_entry_date: nachaDate,
        sec_code: nachaSec,
        entries: nachaEntries,
      });
      setNachaOutput(txt);
      notify({ kind: "success", text: "NACHA .ACH batch file generated." });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleSaveW9 = async () => {
    if (!w9VendorId || !w9LegalName.trim()) {
      notify({ kind: "error", text: "Select vendor and enter legal name." });
      return;
    }
    try {
      await ledgerApi.upsertVendorW9({
        vendor_id: w9VendorId,
        tin_type: w9TinType,
        tin_masked_or_value: w9Tin.trim(),
        legal_name: w9LegalName.trim(),
        tax_classification: w9Class,
        w9_received_date: w9Date || null,
        is_1099_eligible: w9Eligible,
        notes: w9Notes.trim(),
      });
      await loadBase();
      notify({ kind: "success", text: "Vendor W-9 saved." });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleLoad1099 = async () => {
    try {
      const r = await ledgerApi.get1099ComplianceReport(comp1099Year);
      setComp1099(r);
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-1.5 rounded-xl border border-slate-800 bg-slate-900/60 p-1.5 w-fit">
        {(
          [
            { id: "RUN", label: "Run Payroll & Calc" },
            { id: "FORMS", label: "Forms 941 / 940 / W-2 & W-3" },
            { id: "NACHA", label: "NACHA .ACH Export" },
            { id: "W9_1099", label: "W-9 & 1099 Compliance" },
          ] as const
        ).map((s) => (
          <button
            key={s.id}
            type="button"
            onClick={() => setSection(s.id)}
            className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition-colors ${
              section === s.id
                ? "bg-violet-500 text-slate-950"
                : "text-slate-400 hover:text-slate-100"
            }`}
          >
            {s.label}
          </button>
        ))}
      </div>

      {section === "RUN" && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 xl:grid-cols-12 gap-4">
            <div className="xl:col-span-7 rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
              <h3 className="text-sm font-semibold text-slate-100">Run Full Payroll (V2)</h3>
              <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
                <div className="col-span-2 sm:col-span-1">
                  <label className={labelCls}>Employee</label>
                  <select
                    value={employeeId}
                    onChange={(e) => setEmployeeId(e.target.value)}
                    className={`${inputCls} w-full`}
                  >
                    {employees.length === 0 && <option value="">No employees</option>}
                    {employees.map((e) => (
                      <option key={e.id} value={e.id}>
                        {e.name}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className={labelCls}>Pay Date</label>
                  <input type="date" value={payDate} onChange={(e) => setPayDate(e.target.value)} className={`${inputCls} w-full`} />
                </div>
                <div>
                  <label className={labelCls}>Filing Status</label>
                  <select value={filingStatus} onChange={(e) => setFilingStatus(e.target.value)} className={`${inputCls} w-full`}>
                    <option value="SINGLE">Single</option>
                    <option value="MARRIED">Married</option>
                    <option value="HEAD_OF_HOUSEHOLD">Head of Household</option>
                  </select>
                </div>
                <div>
                  <label className={labelCls}>Period Start</label>
                  <input type="date" value={periodStart} onChange={(e) => setPeriodStart(e.target.value)} className={`${inputCls} w-full`} />
                </div>
                <div>
                  <label className={labelCls}>Period End</label>
                  <input type="date" value={periodEnd} onChange={(e) => setPeriodEnd(e.target.value)} className={`${inputCls} w-full`} />
                </div>
                <div>
                  <label className={labelCls}>Periods / Year</label>
                  <input type="number" value={payPeriods} onChange={(e) => setPayPeriods(Number(e.target.value) || 26)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>Gross Pay ($)</label>
                  <input type="text" value={grossPay} onChange={(e) => setGrossPay(e.target.value)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>YTD Gross Before ($)</label>
                  <input type="text" value={ytdGross} onChange={(e) => setYtdGross(e.target.value)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>Allowances</label>
                  <input type="number" value={allowances} onChange={(e) => setAllowances(Number(e.target.value) || 0)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>401(k) Pre-Tax ($)</label>
                  <input type="text" value={preTax401k} onChange={(e) => setPreTax401k(e.target.value)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>Health Pre-Tax ($)</label>
                  <input type="text" value={preTaxHealth} onChange={(e) => setPreTaxHealth(e.target.value)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>SUTA Rate (bps)</label>
                  <input type="number" value={sutaBps} onChange={(e) => setSutaBps(Number(e.target.value) || 0)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>PTO Accrued (hrs)</label>
                  <input type="number" step="0.5" value={ptoAccrued} onChange={(e) => setPtoAccrued(e.target.value)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>PTO Used (hrs)</label>
                  <input type="number" step="0.5" value={ptoUsed} onChange={(e) => setPtoUsed(e.target.value)} className={`${inputCls} w-full font-mono`} />
                </div>
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
                <div>
                  <label className={labelCls}>Bank Account</label>
                  <select value={bankAcct} onChange={(e) => setBankAcct(e.target.value)} className={`${inputCls} w-full`}>
                    <AccountOptions accounts={accounts} />
                  </select>
                </div>
                <div>
                  <label className={labelCls}>Payroll Expense Acct</label>
                  <select value={expAcct} onChange={(e) => setExpAcct(e.target.value)} className={`${inputCls} w-full`}>
                    <AccountOptions accounts={accounts} />
                  </select>
                </div>
                <div>
                  <label className={labelCls}>Tax Liability Acct</label>
                  <select value={liabAcct} onChange={(e) => setLiabAcct(e.target.value)} className={`${inputCls} w-full`}>
                    <AccountOptions accounts={accounts} />
                  </select>
                </div>
              </div>
              <div className="flex items-center gap-2 pt-1">
                <button
                  type="button"
                  onClick={() => void handleRunPayroll()}
                  disabled={runningPayroll}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-emerald-400 disabled:opacity-50"
                >
                  <Calculator className="h-3.5 w-3.5" />
                  {runningPayroll ? "Posting..." : "Run Full Payroll"}
                </button>
                <button
                  type="button"
                  onClick={() => void calcPreview()}
                  className="rounded-lg border border-slate-700 bg-slate-800 px-3 py-2 text-xs font-medium text-slate-200 hover:bg-slate-700"
                >
                  Recalculate Preview
                </button>
              </div>
            </div>

            <div className="xl:col-span-5 rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
              <h3 className="text-sm font-semibold text-violet-300">Live Withholding Preview</h3>
              {!preview ? (
                <div className="py-10 text-center text-xs text-slate-500">Enter pay details to preview taxes.</div>
              ) : (
                <div className="space-y-1.5 text-xs">
                  {[
                    ["Gross Pay", preview.gross_pay_cents, "text-slate-100"],
                    ["Pre-Tax Deductions", -preview.pre_tax_deductions_cents, "text-slate-400"],
                    ["Federal Taxable", preview.federal_taxable_cents, "text-slate-300"],
                    ["Federal Withholding", -preview.federal_withholding_cents, "text-amber-400"],
                    ["Social Security (EE)", -preview.social_security_employee_cents, "text-amber-400"],
                    ["Medicare (EE)", -preview.medicare_employee_cents, "text-amber-400"],
                    ["Additional Medicare", -preview.additional_medicare_cents, "text-amber-400"],
                  ].map(([lbl, val, cls]) => (
                    <div key={String(lbl)} className="flex justify-between py-1 border-b border-slate-800/70">
                      <span className="text-slate-400">{lbl}</span>
                      <span className={`font-mono ${cls}`}>{formatCents(Number(val))}</span>
                    </div>
                  ))}
                  <div className="flex justify-between py-2 text-sm font-semibold">
                    <span className="text-emerald-300">Net Pay</span>
                    <span className="font-mono text-emerald-400">{formatCents(preview.net_pay_cents)}</span>
                  </div>
                  <div className="pt-2 border-t border-slate-800 space-y-1">
                    <div className="text-[10px] uppercase tracking-wider text-slate-500">Employer Taxes</div>
                    {[
                      ["Social Security (ER)", preview.social_security_employer_cents],
                      ["Medicare (ER)", preview.medicare_employer_cents],
                      ["FUTA", preview.futa_cents],
                      ["SUTA", preview.suta_cents],
                      ["Total Employer Tax", preview.total_employer_tax_cents],
                    ].map(([lbl, val]) => (
                      <div key={String(lbl)} className="flex justify-between text-[11px]">
                        <span className="text-slate-400">{lbl}</span>
                        <span className="font-mono text-sky-400">{formatCents(Number(val))}</span>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </div>

          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5">
            <h4 className="text-xs font-semibold uppercase tracking-wider text-slate-300">
              Payroll Tax Run History ({runs.length})
            </h4>
            {runs.length === 0 ? (
              <div className="py-4 text-xs text-slate-500">No payroll runs recorded yet.</div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-slate-800 text-[11px] uppercase text-slate-400">
                    <tr>
                      <th className="py-2 pr-3">Pay Date</th>
                      <th className="py-2 pr-3">Employee</th>
                      <th className="py-2 pr-3 text-right">Gross</th>
                      <th className="py-2 pr-3 text-right">Fed WH</th>
                      <th className="py-2 pr-3 text-right">FICA (EE)</th>
                      <th className="py-2 pr-3 text-right">Net Pay</th>
                      <th className="py-2 pr-3 text-right">ER Tax</th>
                      <th className="py-2 text-right">PTO Bal</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {runs.map((r) => (
                      <tr key={r.id} className="hover:bg-slate-800/30">
                        <td className="py-2 pr-3 font-mono text-slate-300">{r.pay_date}</td>
                        <td className="py-2 pr-3 text-slate-100">{r.employee_name}</td>
                        <td className="py-2 pr-3 text-right font-mono">{formatCents(r.breakdown.gross_pay_cents)}</td>
                        <td className="py-2 pr-3 text-right font-mono text-amber-400">{formatCents(r.breakdown.federal_withholding_cents)}</td>
                        <td className="py-2 pr-3 text-right font-mono text-amber-400">
                          {formatCents(
                            r.breakdown.social_security_employee_cents +
                              r.breakdown.medicare_employee_cents +
                              r.breakdown.additional_medicare_cents
                          )}
                        </td>
                        <td className="py-2 pr-3 text-right font-mono font-semibold text-emerald-400">
                          {formatCents(r.breakdown.net_pay_cents)}
                        </td>
                        <td className="py-2 pr-3 text-right font-mono text-sky-400">
                          {formatCents(r.breakdown.total_employer_tax_cents)}
                        </td>
                        <td className="py-2 text-right font-mono text-slate-300">
                          {r.pto_balance_after_hours.toFixed(1)}h
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </div>
      )}

      {section === "FORMS" && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-end gap-3 rounded-xl border border-slate-800 bg-slate-900/60 p-4">
            <div>
              <label className={labelCls}>Tax Year</label>
              <input type="number" value={formYear} onChange={(e) => setFormYear(Number(e.target.value) || currentYear)} className={`${inputCls} w-24 font-mono`} />
            </div>
            <div>
              <label className={labelCls}>Quarter (941)</label>
              <select value={formQuarter} onChange={(e) => setFormQuarter(Number(e.target.value))} className={inputCls}>
                <option value={1}>Q1 (Jan–Mar)</option>
                <option value={2}>Q2 (Apr–Jun)</option>
                <option value={3}>Q3 (Jul–Sep)</option>
                <option value={4}>Q4 (Oct–Dec)</option>
              </select>
            </div>
            <button
              type="button"
              onClick={() => void loadForms()}
              className="rounded-lg bg-violet-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-violet-400"
            >
              Generate Tax Forms
            </button>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2">
              <h4 className="text-xs font-semibold uppercase tracking-wider text-sky-300 flex items-center gap-1.5">
                <FileText className="h-3.5 w-3.5" /> Form 941 (Quarterly)
              </h4>
              {!form941 ? (
                <div className="text-xs text-slate-500 py-4">Click Generate Tax Forms to load.</div>
              ) : (
                <div className="space-y-1 text-xs">
                  {[
                    ["Period", `${form941.year} Q${form941.quarter}`],
                    ["Employees Paid", String(form941.employee_count)],
                    ["Total Wages (Line 2)", formatCents(form941.total_wages_cents)],
                    ["Federal Tax Withheld (Line 3)", formatCents(form941.federal_tax_withheld_cents)],
                    ["SS Taxable Wages (Line 5a)", formatCents(form941.ss_taxable_wages_cents)],
                    ["SS Tax", formatCents(form941.ss_tax_cents)],
                    ["Medicare Taxable Wages (Line 5c)", formatCents(form941.medicare_taxable_wages_cents)],
                    ["Medicare Tax", formatCents(form941.medicare_tax_cents)],
                    ["Total Taxes (Line 6)", formatCents(form941.total_taxes_cents)],
                  ].map(([k, v]) => (
                    <div key={k} className="flex justify-between py-1 border-b border-slate-800/60">
                      <span className="text-slate-400">{k}</span>
                      <span className="font-mono text-slate-100">{v}</span>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2">
              <h4 className="text-xs font-semibold uppercase tracking-wider text-amber-300 flex items-center gap-1.5">
                <FileText className="h-3.5 w-3.5" /> Form 940 (Annual FUTA)
              </h4>
              {!form940 ? (
                <div className="text-xs text-slate-500 py-4">Click Generate Tax Forms to load.</div>
              ) : (
                <div className="space-y-1 text-xs">
                  {[
                    ["Tax Year", String(form940.year)],
                    ["Total Payments", formatCents(form940.total_payments_cents)],
                    ["Exempt Payments", formatCents(form940.exempt_payments_cents)],
                    ["Excess Over $7,000/EE", formatCents(form940.excess_over_7k_cents)],
                    ["FUTA Taxable Wages", formatCents(form940.futa_taxable_wages_cents)],
                    ["FUTA Tax Liability", formatCents(form940.futa_tax_cents)],
                  ].map(([k, v]) => (
                    <div key={k} className="flex justify-between py-1 border-b border-slate-800/60">
                      <span className="text-slate-400">{k}</span>
                      <span className="font-mono text-slate-100">{v}</span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>

          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
            <h4 className="text-xs font-semibold uppercase tracking-wider text-emerald-300">
              W-2 Employee Forms & W-3 Transmittal Totals
            </h4>
            {!w2w3 ? (
              <div className="text-xs text-slate-500 py-4">Click Generate Tax Forms to load.</div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-slate-800 text-[11px] uppercase text-slate-400">
                    <tr>
                      <th className="py-2 pr-3">Employee</th>
                      <th className="py-2 pr-3 text-right">Box 1 Wages</th>
                      <th className="py-2 pr-3 text-right">Box 2 Fed WH</th>
                      <th className="py-2 pr-3 text-right">Box 3 SS Wages</th>
                      <th className="py-2 pr-3 text-right">Box 4 SS Tax</th>
                      <th className="py-2 pr-3 text-right">Box 5 Med Wages</th>
                      <th className="py-2 pr-3 text-right">Box 6 Med Tax</th>
                      <th className="py-2 text-right">Box 12d 401(k)</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {w2w3.employee_forms.map((f) => (
                      <tr key={f.employee_id}>
                        <td className="py-2 pr-3 text-slate-100">{f.employee_name}</td>
                        <td className="py-2 pr-3 text-right font-mono">{formatCents(f.wages_box1_cents)}</td>
                        <td className="py-2 pr-3 text-right font-mono">{formatCents(f.federal_withheld_box2_cents)}</td>
                        <td className="py-2 pr-3 text-right font-mono">{formatCents(f.ss_wages_box3_cents)}</td>
                        <td className="py-2 pr-3 text-right font-mono">{formatCents(f.ss_tax_box4_cents)}</td>
                        <td className="py-2 pr-3 text-right font-mono">{formatCents(f.medicare_wages_box5_cents)}</td>
                        <td className="py-2 pr-3 text-right font-mono">{formatCents(f.medicare_tax_box6_cents)}</td>
                        <td className="py-2 text-right font-mono text-violet-300">{formatCents(f.pre_tax_401k_box12d_cents)}</td>
                      </tr>
                    ))}
                  </tbody>
                  <tfoot className="border-t border-slate-700 bg-slate-950/70 font-mono font-semibold">
                    <tr>
                      <td className="py-2 pr-3 text-emerald-300">W-3 Totals ({w2w3.year})</td>
                      <td className="py-2 pr-3 text-right">{formatCents(w2w3.w3_total_wages_cents)}</td>
                      <td className="py-2 pr-3 text-right">{formatCents(w2w3.w3_total_fed_withheld_cents)}</td>
                      <td className="py-2 pr-3 text-right">{formatCents(w2w3.w3_total_ss_wages_cents)}</td>
                      <td className="py-2 pr-3 text-right">{formatCents(w2w3.w3_total_ss_tax_cents)}</td>
                      <td className="py-2 pr-3 text-right">{formatCents(w2w3.w3_total_medicare_wages_cents)}</td>
                      <td className="py-2 pr-3 text-right">{formatCents(w2w3.w3_total_medicare_tax_cents)}</td>
                      <td />
                    </tr>
                  </tfoot>
                </table>
              </div>
            )}
          </div>
        </div>
      )}

      {section === "NACHA" && (
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-4">
          <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-2.5">
            <div>
              <label className={labelCls}>Company Name</label>
              <input value={nachaCompany} onChange={(e) => setNachaCompany(e.target.value)} className={`${inputCls} w-full`} />
            </div>
            <div>
              <label className={labelCls}>Company EIN</label>
              <input value={nachaEin} onChange={(e) => setNachaEin(e.target.value)} className={`${inputCls} w-full font-mono`} />
            </div>
            <div>
              <label className={labelCls}>Origin Bank</label>
              <input value={nachaBank} onChange={(e) => setNachaBank(e.target.value)} className={`${inputCls} w-full`} />
            </div>
            <div>
              <label className={labelCls}>Origin Routing</label>
              <input value={nachaRouting} onChange={(e) => setNachaRouting(e.target.value)} className={`${inputCls} w-full font-mono`} />
            </div>
            <div>
              <label className={labelCls}>Effective Date</label>
              <input type="date" value={nachaDate} onChange={(e) => setNachaDate(e.target.value)} className={`${inputCls} w-full`} />
            </div>
            <div>
              <label className={labelCls}>SEC Code</label>
              <select value={nachaSec} onChange={(e) => setNachaSec(e.target.value)} className={`${inputCls} w-full`}>
                <option value="PPD">PPD (Payroll)</option>
                <option value="CCD">CCD (Corporate)</option>
              </select>
            </div>
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-slate-300">ACH Entry Lines</span>
              <button
                type="button"
                onClick={() =>
                  setNachaEntries((prev) => [
                    ...prev,
                    {
                      recipient_name: "",
                      routing_number: nachaRouting,
                      account_number: "",
                      account_type: "CHECKING",
                      amount_cents: 0,
                      id_number: `EMP-00${prev.length + 1}`,
                    },
                  ])
                }
                className="inline-flex items-center gap-1 rounded-lg border border-slate-700 bg-slate-800 px-2.5 py-1 text-xs text-slate-200 hover:bg-slate-700"
              >
                <Plus className="h-3.5 w-3.5" /> Add Recipient
              </button>
            </div>
            {nachaEntries.map((ent, idx) => (
              <div key={idx} className="grid grid-cols-2 sm:grid-cols-7 gap-2 items-center">
                <input
                  value={ent.recipient_name}
                  onChange={(e) =>
                    setNachaEntries((p) =>
                      p.map((x, i) => (i === idx ? { ...x, recipient_name: e.target.value } : x))
                    )
                  }
                  placeholder="Recipient Name"
                  className={inputCls}
                />
                <input
                  value={ent.routing_number}
                  onChange={(e) =>
                    setNachaEntries((p) =>
                      p.map((x, i) => (i === idx ? { ...x, routing_number: e.target.value } : x))
                    )
                  }
                  placeholder="Routing #"
                  className={`${inputCls} font-mono`}
                />
                <input
                  value={ent.account_number}
                  onChange={(e) =>
                    setNachaEntries((p) =>
                      p.map((x, i) => (i === idx ? { ...x, account_number: e.target.value } : x))
                    )
                  }
                  placeholder="Account #"
                  className={`${inputCls} font-mono`}
                />
                <select
                  value={ent.account_type}
                  onChange={(e) =>
                    setNachaEntries((p) =>
                      p.map((x, i) => (i === idx ? { ...x, account_type: e.target.value } : x))
                    )
                  }
                  className={inputCls}
                >
                  <option value="CHECKING">CHECKING</option>
                  <option value="SAVINGS">SAVINGS</option>
                </select>
                <input
                  defaultValue={centsToInputString(ent.amount_cents)}
                  onBlur={(e) =>
                    setNachaEntries((p) =>
                      p.map((x, i) =>
                        i === idx
                          ? { ...x, amount_cents: parseDollarsToCents(e.target.value) }
                          : x
                      )
                    )
                  }
                  placeholder="Amount ($)"
                  className={`${inputCls} font-mono text-right`}
                />
                <input
                  value={ent.id_number}
                  onChange={(e) =>
                    setNachaEntries((p) =>
                      p.map((x, i) => (i === idx ? { ...x, id_number: e.target.value } : x))
                    )
                  }
                  placeholder="ID #"
                  className={`${inputCls} font-mono`}
                />
                <button
                  type="button"
                  onClick={() => setNachaEntries((p) => p.filter((_, i) => i !== idx))}
                  className="rounded p-1.5 text-slate-500 hover:bg-rose-500/15 hover:text-rose-400 justify-self-end"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            ))}
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void handleBuildNacha()}
              className="rounded-lg bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400"
            >
              Generate NACHA File
            </button>
            {nachaOutput && (
              <button
                type="button"
                onClick={() =>
                  downloadTextFile(`payroll-${nachaDate}.ach`, nachaOutput, "text/plain")
                }
                className="inline-flex items-center gap-1.5 rounded-lg border border-sky-500/40 bg-sky-500/15 px-3 py-1.5 text-xs font-semibold text-sky-300 hover:bg-sky-500/25"
              >
                <Download className="h-3.5 w-3.5" /> Download .ACH
              </button>
            )}
          </div>

          {nachaOutput && (
            <pre className="max-h-56 overflow-auto rounded-xl border border-slate-800 bg-slate-950 p-3 font-mono text-[10px] text-emerald-300">
              {nachaOutput}
            </pre>
          )}
        </div>
      )}

      {section === "W9_1099" && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 xl:grid-cols-12 gap-4">
            <div className="xl:col-span-5 rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5">
              <h4 className="text-xs font-semibold uppercase tracking-wider text-sky-300">
                Upsert Vendor W-9
              </h4>
              <div>
                <label className={labelCls}>Vendor</label>
                <select value={w9VendorId} onChange={(e) => setW9VendorId(e.target.value)} className={`${inputCls} w-full`}>
                  {vendors.map((v) => (
                    <option key={v.id} value={v.id}>{v.name}</option>
                  ))}
                </select>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className={labelCls}>TIN Type</label>
                  <select value={w9TinType} onChange={(e) => setW9TinType(e.target.value)} className={`${inputCls} w-full`}>
                    <option value="EIN">EIN</option>
                    <option value="SSN">SSN</option>
                  </select>
                </div>
                <div>
                  <label className={labelCls}>TIN / Masked</label>
                  <input value={w9Tin} onChange={(e) => setW9Tin(e.target.value)} placeholder="XX-XXXX123" className={`${inputCls} w-full font-mono`} />
                </div>
              </div>
              <div>
                <label className={labelCls}>Legal Name</label>
                <input value={w9LegalName} onChange={(e) => setW9LegalName(e.target.value)} placeholder="Legal entity name" className={`${inputCls} w-full`} />
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className={labelCls}>Classification</label>
                  <select value={w9Class} onChange={(e) => setW9Class(e.target.value)} className={`${inputCls} w-full`}>
                    <option value="INDIVIDUAL">Individual / Sole Prop</option>
                    <option value="LLC">LLC</option>
                    <option value="PARTNERSHIP">Partnership</option>
                    <option value="S_CORP">S-Corp</option>
                    <option value="C_CORP">C-Corp</option>
                  </select>
                </div>
                <div>
                  <label className={labelCls}>W-9 Received Date</label>
                  <input type="date" value={w9Date} onChange={(e) => setW9Date(e.target.value)} className={`${inputCls} w-full`} />
                </div>
              </div>
              <input value={w9Notes} onChange={(e) => setW9Notes(e.target.value)} placeholder="Compliance notes..." className={`${inputCls} w-full`} />
              <label className="flex items-center gap-2 text-xs text-slate-300">
                <input
                  type="checkbox"
                  checked={w9Eligible}
                  onChange={(e) => setW9Eligible(e.target.checked)}
                  className="accent-emerald-500"
                />
                1099-NEC Eligible
              </label>
              <button
                type="button"
                onClick={() => void handleSaveW9()}
                className="rounded-lg bg-sky-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400"
              >
                Save W-9 Record
              </button>
            </div>

            <div className="xl:col-span-7 rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5">
              <h4 className="text-xs font-semibold uppercase tracking-wider text-slate-300">
                W-9 Records on File ({w9List.length})
              </h4>
              {w9List.length === 0 ? (
                <div className="py-6 text-xs text-slate-500">No W-9 records saved yet.</div>
              ) : (
                <div className="overflow-x-auto max-h-72">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-slate-800 text-[11px] uppercase text-slate-400">
                      <tr>
                        <th className="py-2 pr-3">Vendor</th>
                        <th className="py-2 pr-3">TIN</th>
                        <th className="py-2 pr-3">Class</th>
                        <th className="py-2 pr-3">Received</th>
                        <th className="py-2">1099</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/70">
                      {w9List.map((w) => (
                        <tr key={w.vendor_id}>
                          <td className="py-2 pr-3">
                            <div className="font-medium text-slate-100">{w.vendor_name}</div>
                            <div className="text-[10px] text-slate-500">{w.legal_name}</div>
                          </td>
                          <td className="py-2 pr-3 font-mono text-slate-300">{w.tin_type}: {w.tin_masked_or_value}</td>
                          <td className="py-2 pr-3 text-slate-400">{w.tax_classification}</td>
                          <td className="py-2 pr-3 font-mono text-slate-400">{w.w9_received_date || "—"}</td>
                          <td className="py-2">
                            {w.is_1099_eligible ? (
                              <span className="text-emerald-400 font-semibold">Yes</span>
                            ) : (
                              <span className="text-slate-500">No</span>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          </div>

          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
            <div className="flex flex-wrap items-end justify-between gap-2">
              <h4 className="text-xs font-semibold uppercase tracking-wider text-amber-300">
                1099 Compliance & 1099-K Card/TPSO Exclusion Report
              </h4>
              <div className="flex items-center gap-2">
                <input
                  type="number"
                  value={comp1099Year}
                  onChange={(e) => setComp1099Year(Number(e.target.value) || currentYear)}
                  className={`${inputCls} w-24 font-mono`}
                />
                <button
                  type="button"
                  onClick={() => void handleLoad1099()}
                  className="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-amber-400"
                >
                  Run 1099 Audit
                </button>
              </div>
            </div>
            {comp1099 && (
              <>
                <div className="flex flex-wrap gap-4 text-xs">
                  <span className="text-slate-400">
                    Threshold: <strong className="font-mono text-slate-100">{formatCents(comp1099.threshold_cents)}</strong>
                  </span>
                  <span className="text-slate-400">
                    Missing W-9:{" "}
                    <strong className={`font-mono ${comp1099.missing_w9_count > 0 ? "text-rose-400" : "text-emerald-400"}`}>
                      {comp1099.missing_w9_count}
                    </strong>
                  </span>
                </div>
                <div className="overflow-x-auto">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-slate-800 text-[11px] uppercase text-slate-400">
                      <tr>
                        <th className="py-2 pr-3">Vendor</th>
                        <th className="py-2 pr-3 text-right">Total Paid</th>
                        <th className="py-2 pr-3 text-right">Excluded (1099-K)</th>
                        <th className="py-2 pr-3 text-right">Reportable</th>
                        <th className="py-2 pr-3">W-9</th>
                        <th className="py-2">Action Needed</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/70">
                      {comp1099.rows.map((r) => (
                        <tr key={r.vendor_id}>
                          <td className="py-2 pr-3 text-slate-100">{r.vendor_name}</td>
                          <td className="py-2 pr-3 text-right font-mono">{formatCents(r.total_payments_cents)}</td>
                          <td className="py-2 pr-3 text-right font-mono text-slate-400">{formatCents(r.excluded_card_or_tpso_cents)}</td>
                          <td className="py-2 pr-3 text-right font-mono font-semibold text-sky-400">{formatCents(r.reportable_1099_cents)}</td>
                          <td className="py-2 pr-3">
                            {r.has_w9 ? (
                              <span className="text-emerald-400">On File</span>
                            ) : (
                              <span className="text-rose-400 font-semibold">Missing</span>
                            )}
                          </td>
                          <td className="py-2 text-amber-300">{r.action_needed}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/* 5. LOANS (Loan Manager, Amortization Schedule, Split Payment)              */
/* -------------------------------------------------------------------------- */

const LoansTab: React.FC<{
  accounts: AccountWithBalance[];
  onDataChanged: () => Promise<void>;
  notify: (b: BannerState) => void;
}> = ({ accounts, onDataChanged, notify }) => {
  const today = todayIsoDate();
  const [loans, setLoans] = useState<LoanRecord[]>([]);
  const [selectedLoanId, setSelectedLoanId] = useState<string | null>(null);
  const [schedule, setSchedule] = useState<AmortizationRow[]>([]);

  // Create loan form
  const [name, setName] = useState("");
  const [lender, setLender] = useState("");
  const [principal, setPrincipal] = useState("50000.00");
  const [ratePct, setRatePct] = useState("6.50");
  const [termMonths, setTermMonths] = useState(60);
  const [startDate, setStartDate] = useState(today);
  const [escrowMonthly, setEscrowMonthly] = useState("0.00");
  const [liabAcct, setLiabAcct] = useState(() =>
    findAccount(accounts, (a) => a.account.account_type === "Liability")
  );
  const [intAcct, setIntAcct] = useState(() =>
    findAccount(
      accounts,
      (a) =>
        a.account.account_type === "Expense" &&
        a.account.name.toLowerCase().includes("interest")
    ) || findAccount(accounts, (a) => a.account.account_type === "Expense")
  );
  const [escrowAcct, setEscrowAcct] = useState("");

  // Payment form
  const [pmtDate, setPmtDate] = useState(today);
  const [pmtBank, setPmtBank] = useState(() =>
    findAccount(accounts, (a) => a.account.account_subtype === "Bank")
  );
  const [pmtPrincipal, setPmtPrincipal] = useState("");
  const [pmtInterest, setPmtInterest] = useState("");
  const [pmtEscrow, setPmtEscrow] = useState("");
  const [pmtMemo, setPmtMemo] = useState("");

  const loadLoans = useCallback(async () => {
    try {
      const list = await ledgerApi.listLoans();
      setLoans(list);
      if (list.length > 0 && !selectedLoanId) {
        setSelectedLoanId(list[0].id);
      }
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  }, [selectedLoanId, notify]);

  useEffect(() => {
    void loadLoans();
  }, [loadLoans]);

  useEffect(() => {
    if (!selectedLoanId) {
      setSchedule([]);
      return;
    }
    let cancelled = false;
    ledgerApi
      .generateAmortizationSchedule(selectedLoanId)
      .then((rows) => {
        if (cancelled) return;
        setSchedule(rows);
        if (rows[0]) {
          setPmtPrincipal(centsToInputString(rows[0].principal_cents));
          setPmtInterest(centsToInputString(rows[0].interest_cents));
          setPmtEscrow(centsToInputString(rows[0].escrow_cents));
        }
      })
      .catch((err) => {
        if (!cancelled) notify({ kind: "error", text: String(err) });
      });
    return () => {
      cancelled = true;
    };
  }, [selectedLoanId, notify]);

  const handleCreateLoan = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !lender.trim()) {
      notify({ kind: "error", text: "Enter loan name and lender." });
      return;
    }
    try {
      const created = await ledgerApi.createLoan({
        name: name.trim(),
        lender: lender.trim(),
        principal_cents: parseDollarsToCents(principal || "0"),
        annual_rate_bps: Math.round((Number(ratePct) || 0) * 100),
        term_months: Number(termMonths) || 60,
        start_date: startDate,
        escrow_monthly_cents: parseDollarsToCents(escrowMonthly || "0"),
        liability_account_id: liabAcct,
        interest_expense_account_id: intAcct,
        escrow_account_id: escrowAcct || null,
      });
      setName("");
      setLender("");
      setSelectedLoanId(created.id);
      await loadLoans();
      notify({ kind: "success", text: `Loan "${created.name}" created.` });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleRecordPayment = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedLoanId) return;
    try {
      const rec = await ledgerApi.recordLoanPayment({
        loan_id: selectedLoanId,
        payment_date: pmtDate,
        bank_account_id: pmtBank,
        principal_cents: parseDollarsToCents(pmtPrincipal || "0"),
        interest_cents: parseDollarsToCents(pmtInterest || "0"),
        escrow_cents: parseDollarsToCents(pmtEscrow || "0"),
        memo: pmtMemo.trim(),
      });
      setPmtMemo("");
      await loadLoans();
      await onDataChanged();
      notify({
        kind: "success",
        text: `Recorded loan payment ${formatCents(rec.total_payment_cents)}. Remaining: ${formatCents(
          rec.remaining_principal_after_cents
        )}`,
      });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const selectedLoan = loans.find((l) => l.id === selectedLoanId) ?? null;

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-4">
        <form
          onSubmit={handleCreateLoan}
          className="xl:col-span-5 rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5"
        >
          <h3 className="text-sm font-semibold text-sky-300">Create Loan</h3>
          <div className="grid grid-cols-2 gap-2">
            <div>
              <label className={labelCls}>Loan Name</label>
              <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Equipment Term Loan" className={`${inputCls} w-full`} />
            </div>
            <div>
              <label className={labelCls}>Lender</label>
              <input value={lender} onChange={(e) => setLender(e.target.value)} placeholder="First Bank" className={`${inputCls} w-full`} />
            </div>
            <div>
              <label className={labelCls}>Principal ($)</label>
              <input value={principal} onChange={(e) => setPrincipal(e.target.value)} className={`${inputCls} w-full font-mono`} />
            </div>
            <div>
              <label className={labelCls}>Annual Rate (%)</label>
              <input value={ratePct} onChange={(e) => setRatePct(e.target.value)} className={`${inputCls} w-full font-mono`} />
            </div>
            <div>
              <label className={labelCls}>Term (Months)</label>
              <input type="number" value={termMonths} onChange={(e) => setTermMonths(Number(e.target.value) || 12)} className={`${inputCls} w-full font-mono`} />
            </div>
            <div>
              <label className={labelCls}>Start Date</label>
              <input type="date" value={startDate} onChange={(e) => setStartDate(e.target.value)} className={`${inputCls} w-full`} />
            </div>
          </div>
          <div>
            <label className={labelCls}>Monthly Escrow ($)</label>
            <input value={escrowMonthly} onChange={(e) => setEscrowMonthly(e.target.value)} className={`${inputCls} w-full font-mono`} />
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
            <div>
              <label className={labelCls}>Liability Account</label>
              <select value={liabAcct} onChange={(e) => setLiabAcct(e.target.value)} className={`${inputCls} w-full`}>
                <AccountOptions accounts={accounts} />
              </select>
            </div>
            <div>
              <label className={labelCls}>Interest Expense Account</label>
              <select value={intAcct} onChange={(e) => setIntAcct(e.target.value)} className={`${inputCls} w-full`}>
                <AccountOptions accounts={accounts} />
              </select>
            </div>
          </div>
          <div>
            <label className={labelCls}>Escrow Account (Optional)</label>
            <select value={escrowAcct} onChange={(e) => setEscrowAcct(e.target.value)} className={`${inputCls} w-full`}>
              <option value="">None</option>
              <AccountOptions accounts={accounts} />
            </select>
          </div>
          <button type="submit" className="rounded-lg bg-sky-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400">
            Add Loan
          </button>
        </form>

        <div className="xl:col-span-7 space-y-4">
          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5">
            <h3 className="text-sm font-semibold text-slate-100">Active Loans ({loans.length})</h3>
            {loans.length === 0 ? (
              <div className="py-6 text-center text-xs text-slate-500">No loans created yet.</div>
            ) : (
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                {loans.map((l) => (
                  <button
                    key={l.id}
                    type="button"
                    onClick={() => setSelectedLoanId(l.id)}
                    className={`rounded-xl border p-3 text-left transition-colors ${
                      l.id === selectedLoanId
                        ? "border-sky-500 bg-sky-500/10"
                        : "border-slate-800 bg-slate-950/60 hover:border-slate-700"
                    }`}
                  >
                    <div className="flex justify-between items-start gap-2">
                      <div className="min-w-0">
                        <div className="truncate text-xs font-semibold text-slate-100">{l.name}</div>
                        <div className="text-[11px] text-slate-400">{l.lender}</div>
                      </div>
                      <span className="font-mono text-[10px] text-sky-300">
                        {(l.annual_rate_bps / 100).toFixed(2)}%
                      </span>
                    </div>
                    <div className="mt-2 flex justify-between font-mono text-xs">
                      <span className="text-slate-400">Rem:</span>
                      <span className="text-emerald-400 font-semibold">
                        {formatCents(l.remaining_principal_cents)}
                      </span>
                    </div>
                    <div className="flex justify-between font-mono text-[11px] text-slate-500">
                      <span>Monthly P&I</span>
                      <span>{formatCents(l.monthly_payment_cents)}</span>
                    </div>
                  </button>
                ))}
              </div>
            )}
          </div>

          {selectedLoan && (
            <form
              onSubmit={handleRecordPayment}
              className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5"
            >
              <h4 className="text-xs font-semibold uppercase tracking-wider text-emerald-300">
                Record Split Payment — {selectedLoan.name}
              </h4>
              <div className="grid grid-cols-2 sm:grid-cols-5 gap-2">
                <div>
                  <label className={labelCls}>Date</label>
                  <input type="date" value={pmtDate} onChange={(e) => setPmtDate(e.target.value)} className={`${inputCls} w-full`} />
                </div>
                <div>
                  <label className={labelCls}>Principal ($)</label>
                  <input value={pmtPrincipal} onChange={(e) => setPmtPrincipal(e.target.value)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>Interest ($)</label>
                  <input value={pmtInterest} onChange={(e) => setPmtInterest(e.target.value)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>Escrow ($)</label>
                  <input value={pmtEscrow} onChange={(e) => setPmtEscrow(e.target.value)} className={`${inputCls} w-full font-mono`} />
                </div>
                <div>
                  <label className={labelCls}>Total</label>
                  <div className="rounded-lg border border-slate-800 bg-slate-950 px-2.5 py-1.5 font-mono text-xs text-emerald-400">
                    {formatCents(
                      parseDollarsToCents(pmtPrincipal || "0") +
                        parseDollarsToCents(pmtInterest || "0") +
                        parseDollarsToCents(pmtEscrow || "0")
                    )}
                  </div>
                </div>
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                <select value={pmtBank} onChange={(e) => setPmtBank(e.target.value)} className={inputCls}>
                  <AccountOptions accounts={accounts} />
                </select>
                <input value={pmtMemo} onChange={(e) => setPmtMemo(e.target.value)} placeholder="Memo..." className={`${inputCls} sm:col-span-2`} />
              </div>
              <button type="submit" className="rounded-lg bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400">
                Post Split Loan Payment
              </button>
            </form>
          )}
        </div>
      </div>

      {selectedLoan && schedule.length > 0 && (
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-slate-300">
            Amortization Schedule — {selectedLoan.name} ({schedule.length} payments)
          </h4>
          <div className="overflow-x-auto max-h-80">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 border-b border-slate-800 bg-slate-950 text-[11px] uppercase text-slate-400">
                <tr>
                  <th className="py-2 pr-3">#</th>
                  <th className="py-2 pr-3">Due Date</th>
                  <th className="py-2 pr-3 text-right">Payment</th>
                  <th className="py-2 pr-3 text-right">Principal</th>
                  <th className="py-2 pr-3 text-right">Interest</th>
                  <th className="py-2 pr-3 text-right">Escrow</th>
                  <th className="py-2 text-right">Remaining Balance</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {schedule.map((row) => (
                  <tr
                    key={row.payment_number}
                    onClick={() => {
                      setPmtPrincipal(centsToInputString(row.principal_cents));
                      setPmtInterest(centsToInputString(row.interest_cents));
                      setPmtEscrow(centsToInputString(row.escrow_cents));
                    }}
                    className="cursor-pointer hover:bg-slate-800/40"
                    title="Click to load into payment form"
                  >
                    <td className="py-1.5 pr-3 font-mono text-slate-400">{row.payment_number}</td>
                    <td className="py-1.5 pr-3 font-mono text-slate-300">{row.due_date}</td>
                    <td className="py-1.5 pr-3 text-right font-mono">{formatCents(row.payment_cents)}</td>
                    <td className="py-1.5 pr-3 text-right font-mono text-emerald-400">{formatCents(row.principal_cents)}</td>
                    <td className="py-1.5 pr-3 text-right font-mono text-amber-400">{formatCents(row.interest_cents)}</td>
                    <td className="py-1.5 pr-3 text-right font-mono text-slate-400">{formatCents(row.escrow_cents)}</td>
                    <td className="py-1.5 text-right font-mono text-sky-400">{formatCents(row.remaining_balance_cents)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/* 6. WAREHOUSES (Multi-Warehouse Advanced Inventory)                         */
/* -------------------------------------------------------------------------- */

const WarehousesTab: React.FC<{
  accounts: AccountWithBalance[];
  onDataChanged: () => Promise<void>;
  notify: (b: BannerState) => void;
}> = ({ accounts, onDataChanged, notify }) => {
  const today = todayIsoDate();
  const [warehouses, setWarehouses] = useState<WarehouseRecord[]>([]);
  const [items, setItems] = useState<CatalogItem[]>([]);
  const [vendors, setVendors] = useState<Vendor[]>([]);
  const [costing, setCosting] = useState<"FIFO" | "LIFO" | "AVERAGE">("AVERAGE");
  const [matrix, setMatrix] = useState<WarehouseStockMatrix | null>(null);

  // Warehouse CRUD
  const [whEditId, setWhEditId] = useState<string | null>(null);
  const [whCode, setWhCode] = useState("");
  const [whName, setWhName] = useState("");
  const [whAddr, setWhAddr] = useState("");
  const [whDefault, setWhDefault] = useState(false);

  // Site stock editor
  const [stWh, setStWh] = useState("");
  const [stItem, setStItem] = useState("");
  const [stBin, setStBin] = useState("A-01");
  const [stQty, setStQty] = useState("0");
  const [stReorder, setStReorder] = useState("5");
  const [stCost, setStCost] = useState("0.00");

  // Transfer
  const [trFrom, setTrFrom] = useState("");
  const [trTo, setTrTo] = useState("");
  const [trItem, setTrItem] = useState("");
  const [trQty, setTrQty] = useState("1");
  const [trMemo, setTrMemo] = useState("");

  // Landed cost
  const [lcBillRef, setLcBillRef] = useState("");
  const [lcCategory, setLcCategory] = useState("FREIGHT");
  const [lcTotal, setLcTotal] = useState("250.00");
  const [lcInvAcct, setLcInvAcct] = useState(() =>
    findAccount(accounts, (a) => a.account.account_subtype === "Inventory")
  );
  const [lcOffAcct, setLcOffAcct] = useState(() =>
    findAccount(accounts, (a) => a.account.account_subtype === "AccountsPayable")
  );
  const [lcWeight, setLcWeight] = useState("1");
  const [lcItem, setLcItem] = useState("");
  const [lcWh, setLcWh] = useState("");

  // Reorder PO
  const [poVendor, setPoVendor] = useState("");
  const [poDate, setPoDate] = useState(today);
  const [poResult, setPoResult] = useState<ReorderPoGenerationResult | null>(null);

  const loadAll = useCallback(async () => {
    try {
      const [whs, itms, vends, mat] = await Promise.all([
        ledgerApi.listWarehouses(),
        ledgerApi.listItems(),
        ledgerApi.listVendors(),
        ledgerApi.getWarehouseStockMatrix(costing),
      ]);
      setWarehouses(whs);
      setItems(itms);
      setVendors(vends);
      setMatrix(mat);
      if (whs.length > 0) {
        if (!stWh) setStWh(whs[0].id);
        if (!trFrom) setTrFrom(whs[0].id);
        if (!trTo) setTrTo(whs[1]?.id ?? whs[0].id);
        if (!lcWh) setLcWh(whs[0].id);
      }
      if (itms.length > 0) {
        if (!stItem) setStItem(itms[0].id);
        if (!trItem) setTrItem(itms[0].id);
        if (!lcItem) setLcItem(itms[0].id);
      }
      if (vends.length > 0 && !poVendor) setPoVendor(vends[0].id);
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  }, [costing, stWh, trFrom, trTo, lcWh, stItem, trItem, lcItem, poVendor, notify]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const handleSaveWarehouse = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!whCode.trim() || !whName.trim()) return;
    try {
      await ledgerApi.upsertWarehouse({
        id: whEditId,
        code: whCode.trim(),
        name: whName.trim(),
        address: whAddr.trim(),
        is_default: whDefault,
        active: true,
      });
      setWhEditId(null);
      setWhCode("");
      setWhName("");
      setWhAddr("");
      setWhDefault(false);
      await loadAll();
      notify({ kind: "success", text: "Warehouse saved." });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleSaveStock = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await ledgerApi.setWarehouseItemStock({
        warehouse_id: stWh,
        item_id: stItem,
        bin_location: stBin.trim(),
        qty_on_hand: Number(stQty) || 0,
        reorder_point: Number(stReorder) || 0,
        unit_cost_cents: parseDollarsToCents(stCost || "0"),
      });
      await loadAll();
      notify({ kind: "success", text: "Site stock updated." });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleTransfer = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await ledgerApi.transferInventoryBetweenWarehouses({
        transfer_date: today,
        from_warehouse_id: trFrom,
        to_warehouse_id: trTo,
        item_id: trItem,
        qty: Number(trQty) || 0,
        memo: trMemo.trim(),
      });
      setTrMemo("");
      await loadAll();
      notify({ kind: "success", text: "Inventory transferred between warehouses." });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleLandedCost = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await ledgerApi.applyLandedCost({
        applied_date: today,
        bill_ref: lcBillRef.trim() || "LANDED-COST",
        cost_category: lcCategory,
        total_cost_cents: parseDollarsToCents(lcTotal || "0"),
        inventory_asset_account_id: lcInvAcct,
        offset_account_id: lcOffAcct,
        allocations: [
          {
            item_id: lcItem,
            warehouse_id: lcWh,
            weight_or_value: Number(lcWeight) || 1,
          },
        ],
      });
      await loadAll();
      await onDataChanged();
      notify({ kind: "success", text: "Landed cost allocated and journalized." });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const handleReorderPos = async () => {
    if (!poVendor) return;
    try {
      const res = await ledgerApi.generateReorderPurchaseOrders(poVendor, poDate);
      setPoResult(res);
      await onDataChanged();
      notify({ kind: "success", text: `Generated PO ${res.po_number} (${formatCents(res.total_cents)}).` });
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    }
  };

  const loadStockRowIntoEditor = (row: WarehouseStockRow) => {
    setStWh(row.warehouse_id);
    setStItem(row.item_id);
    setStBin(row.bin_location);
    setStQty(String(row.qty_on_hand));
    setStReorder(String(row.reorder_point));
    setStCost(centsToInputString(row.unit_cost_cents));
  };

  return (
    <div className="space-y-4">
      {/* Stock Matrix */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <h3 className="text-sm font-semibold text-emerald-300 flex items-center gap-2">
              <Package className="h-4 w-4" />
              Multi-Warehouse Stock Matrix
            </h3>
            {matrix && (
              <div className="flex items-center gap-3 text-xs font-mono">
                <span className="text-slate-400">Qty: <strong className="text-slate-100">{matrix.total_qty}</strong></span>
                <span className="text-slate-400">Val: <strong className="text-emerald-400">{formatCents(matrix.total_valuation_cents)}</strong></span>
                {matrix.shortage_count > 0 && (
                  <span className="rounded border border-rose-500/30 bg-rose-500/15 px-1.5 py-0.5 text-[10px] text-rose-300">
                    {matrix.shortage_count} low
                  </span>
                )}
              </div>
            )}
          </div>
          <div className="flex items-center gap-1 rounded-lg bg-slate-950 p-1 border border-slate-800">
            {(["FIFO", "LIFO", "AVERAGE"] as const).map((m) => (
              <button
                key={m}
                type="button"
                onClick={() => setCosting(m)}
                className={`rounded-md px-2.5 py-1 text-[11px] font-semibold ${
                  costing === m ? "bg-emerald-500 text-slate-950" : "text-slate-400 hover:text-slate-100"
                }`}
              >
                {m}
              </button>
            ))}
          </div>
        </div>

        <div className="overflow-x-auto max-h-72">
          <table className="w-full text-left text-xs">
            <thead className="sticky top-0 border-b border-slate-800 bg-slate-950 text-[11px] uppercase text-slate-400">
              <tr>
                <th className="py-2 pr-3">Warehouse</th>
                <th className="py-2 pr-3">Item / SKU</th>
                <th className="py-2 pr-3">Bin</th>
                <th className="py-2 pr-3 text-right">Qty</th>
                <th className="py-2 pr-3 text-right">Reorder</th>
                <th className="py-2 pr-3 text-right">Unit Cost</th>
                <th className="py-2 pr-3 text-right">Valuation</th>
                <th className="py-2 text-right">Status</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {(matrix?.rows ?? []).map((r) => (
                <tr
                  key={`${r.warehouse_id}-${r.item_id}`}
                  onClick={() => loadStockRowIntoEditor(r)}
                  className="cursor-pointer hover:bg-slate-800/40"
                >
                  <td className="py-1.5 pr-3 text-slate-200">{r.warehouse_name}</td>
                  <td className="py-1.5 pr-3">
                    <span className="text-slate-100">{r.item_name}</span>
                    {r.sku && <span className="ml-1.5 font-mono text-[10px] text-slate-500">{r.sku}</span>}
                  </td>
                  <td className="py-1.5 pr-3 font-mono text-slate-400">{r.bin_location || "—"}</td>
                  <td className="py-1.5 pr-3 text-right font-mono">{r.qty_on_hand}</td>
                  <td className="py-1.5 pr-3 text-right font-mono text-slate-400">{r.reorder_point}</td>
                  <td className="py-1.5 pr-3 text-right font-mono">{formatCents(r.unit_cost_cents)}</td>
                  <td className="py-1.5 pr-3 text-right font-mono text-emerald-400">{formatCents(r.valuation_cents)}</td>
                  <td className="py-1.5 text-right">
                    {r.below_reorder ? (
                      <span className="rounded border border-rose-500/30 bg-rose-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-rose-300">
                        REORDER
                      </span>
                    ) : (
                      <span className="text-[10px] text-emerald-400">OK</span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>

      {/* Action Panels */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Warehouses CRUD */}
        <form onSubmit={handleSaveWarehouse} className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-sky-300">
            Warehouses ({warehouses.length})
          </h4>
          <div className="flex flex-wrap gap-1.5">
            {warehouses.map((w) => (
              <button
                key={w.id}
                type="button"
                onClick={() => {
                  setWhEditId(w.id);
                  setWhCode(w.code);
                  setWhName(w.name);
                  setWhAddr(w.address);
                  setWhDefault(w.is_default);
                }}
                className="rounded-lg border border-slate-700 bg-slate-950 px-2.5 py-1 text-[11px] text-slate-200 hover:border-sky-500"
              >
                <span className="font-mono text-sky-400 mr-1">{w.code}</span>
                {w.name}
                {w.is_default && <span className="ml-1 text-emerald-400">★</span>}
              </button>
            ))}
          </div>
          <div className="grid grid-cols-3 gap-2">
            <input value={whCode} onChange={(e) => setWhCode(e.target.value)} placeholder="Code (WH-1)" className={inputCls} />
            <input value={whName} onChange={(e) => setWhName(e.target.value)} placeholder="Warehouse Name" className={`${inputCls} col-span-2`} />
          </div>
          <input value={whAddr} onChange={(e) => setWhAddr(e.target.value)} placeholder="Street address..." className={`${inputCls} w-full`} />
          <div className="flex items-center justify-between">
            <label className="flex items-center gap-1.5 text-xs text-slate-300">
              <input type="checkbox" checked={whDefault} onChange={(e) => setWhDefault(e.target.checked)} className="accent-emerald-500" />
              Default warehouse
            </label>
            <button type="submit" className="rounded-lg bg-sky-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400">
              {whEditId ? "Update Warehouse" : "Add Warehouse"}
            </button>
          </div>
        </form>

        {/* Site Stock Editor */}
        <form onSubmit={handleSaveStock} className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-emerald-300">
            Site Stock Editor
          </h4>
          <div className="grid grid-cols-2 gap-2">
            <select value={stWh} onChange={(e) => setStWh(e.target.value)} className={inputCls}>
              {warehouses.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
            </select>
            <select value={stItem} onChange={(e) => setStItem(e.target.value)} className={inputCls}>
              {items.map((it) => <option key={it.id} value={it.id}>{it.name}</option>)}
            </select>
          </div>
          <div className="grid grid-cols-4 gap-2">
            <div>
              <label className={labelCls}>Bin</label>
              <input value={stBin} onChange={(e) => setStBin(e.target.value)} className={`${inputCls} w-full font-mono`} />
            </div>
            <div>
              <label className={labelCls}>Qty</label>
              <input type="number" value={stQty} onChange={(e) => setStQty(e.target.value)} className={`${inputCls} w-full font-mono`} />
            </div>
            <div>
              <label className={labelCls}>Reorder Pt</label>
              <input type="number" value={stReorder} onChange={(e) => setStReorder(e.target.value)} className={`${inputCls} w-full font-mono`} />
            </div>
            <div>
              <label className={labelCls}>Unit Cost ($)</label>
              <input value={stCost} onChange={(e) => setStCost(e.target.value)} className={`${inputCls} w-full font-mono`} />
            </div>
          </div>
          <button type="submit" className="rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400">
            Save Site Stock
          </button>
        </form>

        {/* Inter-Warehouse Transfer */}
        <form onSubmit={handleTransfer} className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-violet-300 flex items-center gap-1.5">
            <ArrowLeftRight className="h-3.5 w-3.5" /> Inter-Warehouse Transfer
          </h4>
          <div className="grid grid-cols-2 gap-2">
            <div>
              <label className={labelCls}>From</label>
              <select value={trFrom} onChange={(e) => setTrFrom(e.target.value)} className={`${inputCls} w-full`}>
                {warehouses.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
              </select>
            </div>
            <div>
              <label className={labelCls}>To</label>
              <select value={trTo} onChange={(e) => setTrTo(e.target.value)} className={`${inputCls} w-full`}>
                {warehouses.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
              </select>
            </div>
          </div>
          <div className="grid grid-cols-3 gap-2">
            <select value={trItem} onChange={(e) => setTrItem(e.target.value)} className={`${inputCls} col-span-2`}>
              {items.map((it) => <option key={it.id} value={it.id}>{it.name}</option>)}
            </select>
            <input type="number" value={trQty} onChange={(e) => setTrQty(e.target.value)} placeholder="Qty" className={`${inputCls} font-mono`} />
          </div>
          <input value={trMemo} onChange={(e) => setTrMemo(e.target.value)} placeholder="Transfer memo..." className={`${inputCls} w-full`} />
          <button type="submit" className="rounded-lg bg-violet-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-violet-400">
            Transfer Stock
          </button>
        </form>

        {/* Landed Cost + Auto Reorder PO */}
        <div className="space-y-4">
          <form onSubmit={handleLandedCost} className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5">
            <h4 className="text-xs font-semibold uppercase tracking-wider text-amber-300">
              Landed Cost Allocation
            </h4>
            <div className="grid grid-cols-3 gap-2">
              <input value={lcBillRef} onChange={(e) => setLcBillRef(e.target.value)} placeholder="Bill Ref" className={inputCls} />
              <select value={lcCategory} onChange={(e) => setLcCategory(e.target.value)} className={inputCls}>
                <option value="FREIGHT">Freight</option>
                <option value="DUTY">Duty / Tariff</option>
                <option value="INSURANCE">Insurance</option>
                <option value="HANDLING">Handling</option>
              </select>
              <input value={lcTotal} onChange={(e) => setLcTotal(e.target.value)} placeholder="Cost ($)" className={`${inputCls} font-mono`} />
            </div>
            <div className="grid grid-cols-3 gap-2">
              <select value={lcItem} onChange={(e) => setLcItem(e.target.value)} className={inputCls}>
                {items.map((it) => <option key={it.id} value={it.id}>{it.name}</option>)}
              </select>
              <select value={lcWh} onChange={(e) => setLcWh(e.target.value)} className={inputCls}>
                {warehouses.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
              </select>
              <input type="number" value={lcWeight} onChange={(e) => setLcWeight(e.target.value)} placeholder="Weight" className={`${inputCls} font-mono`} />
            </div>
            <div className="grid grid-cols-2 gap-2">
              <select value={lcInvAcct} onChange={(e) => setLcInvAcct(e.target.value)} className={inputCls}>
                <AccountOptions accounts={accounts} />
              </select>
              <select value={lcOffAcct} onChange={(e) => setLcOffAcct(e.target.value)} className={inputCls}>
                <AccountOptions accounts={accounts} />
              </select>
            </div>
            <button type="submit" className="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-amber-400">
              Allocate Landed Cost
            </button>
          </form>

          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-2.5">
            <h4 className="text-xs font-semibold uppercase tracking-wider text-rose-300">
              Auto-Generate Reorder POs
            </h4>
            <div className="flex flex-wrap items-center gap-2">
              <select value={poVendor} onChange={(e) => setPoVendor(e.target.value)} className={`${inputCls} flex-1`}>
                {vendors.map((v) => <option key={v.id} value={v.id}>{v.name}</option>)}
              </select>
              <input type="date" value={poDate} onChange={(e) => setPoDate(e.target.value)} className={inputCls} />
              <button
                type="button"
                onClick={() => void handleReorderPos()}
                className="rounded-lg bg-rose-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-rose-400"
              >
                Generate PO
              </button>
            </div>
            {poResult && (
              <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-2.5 text-xs text-emerald-200">
                Created PO <strong className="font-mono">{poResult.po_number}</strong> ({poResult.lines.length} line(s),{" "}
                <strong className="font-mono">{formatCents(poResult.total_cents)}</strong>).
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/* 7. RBAC (Granular Role Module Permissions Matrix)                          */
/* -------------------------------------------------------------------------- */

const RbacTab: React.FC<{ notify: (b: BannerState) => void }> = ({ notify }) => {
  const [selectedRole, setSelectedRole] = useState<string>("BOOKKEEPER");
  const [perms, setPerms] = useState<RoleModulePermission[]>([]);
  const [loading, setLoading] = useState(false);

  const loadPerms = useCallback(async () => {
    setLoading(true);
    try {
      const list = await ledgerApi.listRolePermissions();
      setPerms(list);
    } catch (err) {
      notify({ kind: "error", text: String(err) });
    } finally {
      setLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    void loadPerms();
  }, [loadPerms]);

  const getPerm = (role: string, module: string): RoleModulePermission =>
    perms.find((p) => p.role === role && p.module === module) ?? {
      role,
      module,
      can_view: role === "ADMIN" || role === "CPA_READONLY",
      can_create: role === "ADMIN",
      can_edit: role === "ADMIN",
      can_delete: role === "ADMIN",
      can_approve: role === "ADMIN",
    };

  const toggleFlag = async (
    role: string,
    module: string,
    field: "can_view" | "can_create" | "can_edit" | "can_delete" | "can_approve"
  ) => {
    const current = getPerm(role, module);
    const updated: RoleModulePermission = {
      ...current,
      [field]: !current[field],
    };
    setPerms((prev) => {
      const idx = prev.findIndex((p) => p.role === role && p.module === module);
      if (idx >= 0) {
        const next = [...prev];
        next[idx] = updated;
        return next;
      }
      return [...prev, updated];
    });
    try {
      await ledgerApi.saveRolePermission(updated);
      notify({
        kind: "success",
        text: `Saved ${role} · ${module} (${field.replace("can_", "")}=${updated[field]}).`,
      });
    } catch (err) {
      await loadPerms();
      notify({ kind: "error", text: String(err) });
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-900/60 p-4">
        <div className="flex flex-wrap items-center gap-1.5">
          {RBAC_ROLES.map((r) => (
            <button
              key={r}
              type="button"
              onClick={() => setSelectedRole(r)}
              className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition-colors ${
                selectedRole === r
                  ? "bg-rose-500 text-slate-950"
                  : "border border-slate-800 bg-slate-950 text-slate-400 hover:text-slate-100"
              }`}
            >
              {r}
            </button>
          ))}
        </div>
        <button
          type="button"
          onClick={() => void loadPerms()}
          className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-700"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          Reload Matrix
        </button>
      </div>

      <div className="rounded-xl border border-slate-800 bg-slate-900/60 overflow-x-auto">
        <table className="w-full text-left text-xs">
          <thead className="border-b border-slate-800 bg-slate-950 text-[11px] uppercase text-slate-400">
            <tr>
              <th className="px-4 py-3">Module ({selectedRole})</th>
              <th className="px-4 py-3 text-center">View</th>
              <th className="px-4 py-3 text-center">Create</th>
              <th className="px-4 py-3 text-center">Edit</th>
              <th className="px-4 py-3 text-center">Delete</th>
              <th className="px-4 py-3 text-center">Approve</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-800/70">
            {RBAC_MODULES.map((mod) => {
              const p = getPerm(selectedRole, mod);
              return (
                <tr key={mod} className="hover:bg-slate-800/30">
                  <td className="px-4 py-2.5 font-mono font-semibold text-slate-200">
                    {mod}
                  </td>
                  {(
                    [
                      "can_view",
                      "can_create",
                      "can_edit",
                      "can_delete",
                      "can_approve",
                    ] as const
                  ).map((field) => (
                    <td key={field} className="px-4 py-2.5 text-center">
                      <input
                        type="checkbox"
                        checked={p[field]}
                        onChange={() => void toggleFlag(selectedRole, mod, field)}
                        className="h-4 w-4 cursor-pointer rounded border-slate-700 bg-slate-900 accent-emerald-500"
                      />
                    </td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/* Main QbPowerSuiteView                                                      */
/* -------------------------------------------------------------------------- */

export const QbPowerSuiteView: React.FC<QbPowerSuiteViewProps> = ({
  accounts,
  initialTab = "CENTERS",
  onDataChanged,
  onQuickZoomAccount,
}) => {
  const [activeTab, setActiveTab] = useState<QbPowerSubTab>(initialTab);
  const [banner, setBanner] = useState<BannerState>(null);

  useEffect(() => {
    setActiveTab(initialTab);
  }, [initialTab]);

  const notify = useCallback((b: BannerState) => {
    setBanner(b);
  }, []);

  return (
    <div className="space-y-4 text-slate-100">
      {/* Header & Tab Strip */}
      <div className="rounded-2xl border border-slate-800 bg-slate-950/90 p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-lg font-semibold text-slate-100">
              QuickBooks Power Suite
            </h2>
            <p className="text-xs text-slate-400">
              Entity CRM centers, batch entry, Client Data Review, payroll tax & 1099, loan amortization, multi-warehouse inventory, and RBAC.
            </p>
          </div>
        </div>

        <div className="flex flex-wrap gap-1.5">
          {TABS.map((t) => {
            const Icon = t.icon;
            const active = activeTab === t.id;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => {
                  setActiveTab(t.id);
                  setBanner(null);
                }}
                className={`inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-semibold transition-colors ${
                  active
                    ? "border-sky-500/60 bg-sky-500/15 text-slate-100"
                    : "border-slate-800 bg-slate-900/70 text-slate-400 hover:border-slate-700 hover:text-slate-200"
                }`}
              >
                <Icon className={`h-3.5 w-3.5 ${active ? t.accent : "text-slate-500"}`} />
                {t.label}
              </button>
            );
          })}
        </div>
      </div>

      {banner && (
        <div
          className={`flex items-center justify-between gap-3 rounded-xl border px-4 py-2.5 text-xs ${
            banner.kind === "success"
              ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-200"
              : banner.kind === "error"
                ? "border-rose-500/30 bg-rose-500/10 text-rose-200"
                : "border-sky-500/30 bg-sky-500/10 text-sky-200"
          }`}
        >
          <span>{banner.text}</span>
          <button
            type="button"
            onClick={() => setBanner(null)}
            className="text-current opacity-70 hover:opacity-100"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {activeTab === "CENTERS" && <CentersTab notify={notify} />}
      {activeTab === "BATCH_ENTER" && (
        <BatchEnterTab
          accounts={accounts}
          onDataChanged={onDataChanged}
          notify={notify}
        />
      )}
      {activeTab === "CDR_CLEANUP" && (
        <CdrCleanupTab
          accounts={accounts}
          onDataChanged={onDataChanged}
          onQuickZoomAccount={onQuickZoomAccount}
          notify={notify}
        />
      )}
      {activeTab === "PAYROLL_TAX" && (
        <PayrollTaxTab
          accounts={accounts}
          onDataChanged={onDataChanged}
          notify={notify}
        />
      )}
      {activeTab === "LOANS" && (
        <LoansTab
          accounts={accounts}
          onDataChanged={onDataChanged}
          notify={notify}
        />
      )}
      {activeTab === "WAREHOUSES" && (
        <WarehousesTab
          accounts={accounts}
          onDataChanged={onDataChanged}
          notify={notify}
        />
      )}
      {activeTab === "RBAC" && <RbacTab notify={notify} />}
    </div>
  );
};
