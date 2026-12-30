import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowLeftRight,
  ArrowRight,
  BarChart3,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  Edit3,
  GitMerge,
  Loader2,
  Play,
  Plus,
  RefreshCw,
  Save,
  Send,
  ShieldCheck,
  SlidersHorizontal,
  Trash2,
  X,
  XCircle,
} from "lucide-react";
import {
  AccountWithBalance,
  CatalogItem,
  CustomFieldDefinition,
  CustomFieldSummaryReport,
  CustomFieldValueEntry,
  Customer,
  Invoice,
  JournalEntry,
  MergeRecordsPreview,
  MergeRecordsResult,
  PurchaseOrder,
  SpendApprovalRequestRecord,
  SpendApprovalRule,
  Vendor,
  VendorBill,
  formatCents,
  parseDollarsToCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

type ActiveTab = "merge" | "approvals" | "custom-fields";
type MergeEntityType = "ACCOUNT" | "CUSTOMER" | "VENDOR" | "ITEM";
type ApprovalInboxFilter = "PENDING" | "APPROVED" | "REJECTED" | "ALL";
type CfDataType = "TEXT" | "NUMBER" | "DATE" | "DROPDOWN" | "BOOLEAN";
type CfAppliesTo =
  | "CUSTOMER"
  | "VENDOR"
  | "ITEM"
  | "ACCOUNT"
  | "INVOICE"
  | "BILL"
  | "PO"
  | "JOURNAL"
  | "ALL";
type CfEditableEntityType = Exclude<CfAppliesTo, "ALL">;

interface RecordOption {
  id: string;
  label: string;
  meta: string;
  isActive: boolean;
}

const MERGE_ENTITY_TYPES: { value: MergeEntityType; label: string }[] = [
  { value: "ACCOUNT", label: "Accounts" },
  { value: "CUSTOMER", label: "Customers" },
  { value: "VENDOR", label: "Vendors" },
  { value: "ITEM", label: "Items" },
];

// Values match qb_enterprise_controls::normalize_approval_doc_type
const RULE_DOC_TYPES: { value: string; label: string }[] = [
  { value: "ANY", label: "Any Document" },
  { value: "BILL", label: "Vendor Bill" },
  { value: "PO", label: "Purchase Order" },
  { value: "CHECK", label: "Check" },
  { value: "CREDIT_CARD", label: "Credit Card" },
  { value: "JOURNAL", label: "Journal Entry" },
];

const SUBMIT_DOC_TYPES = RULE_DOC_TYPES.filter((d) => d.value !== "ANY");

const SUGGESTED_ROLES = [
  "ADMIN",
  "OWNER",
  "CONTROLLER",
  "MANAGER",
  "ACCOUNTANT",
  "BOOKKEEPER",
];

const CF_DATA_TYPES: { value: CfDataType; label: string }[] = [
  { value: "TEXT", label: "Text" },
  { value: "NUMBER", label: "Number" },
  { value: "DATE", label: "Date" },
  { value: "DROPDOWN", label: "Dropdown" },
  { value: "BOOLEAN", label: "Boolean" },
];

// Values match qb_enterprise_controls::normalize_cf_entity_type
const CF_APPLIES_TO_OPTIONS: { value: CfAppliesTo; label: string }[] = [
  { value: "CUSTOMER", label: "Customer" },
  { value: "VENDOR", label: "Vendor" },
  { value: "ITEM", label: "Item" },
  { value: "ACCOUNT", label: "Account" },
  { value: "INVOICE", label: "Invoice" },
  { value: "BILL", label: "Vendor Bill" },
  { value: "PO", label: "Purchase Order" },
  { value: "JOURNAL", label: "Journal Entry" },
  { value: "ALL", label: "All Entities" },
];

const CF_ENTITY_TYPE_OPTIONS = CF_APPLIES_TO_OPTIONS.filter(
  (opt): opt is { value: CfEditableEntityType; label: string } =>
    opt.value !== "ALL"
);

function formatDocTypeLabel(docType: string): string {
  const match = RULE_DOC_TYPES.find((d) => d.value === docType);
  return match ? match.label : docType;
}

function formatEntityTypeLabel(entityType: string): string {
  const match = CF_APPLIES_TO_OPTIONS.find((d) => d.value === entityType);
  return match ? match.label : entityType;
}

function formatIsoShort(iso: string | null | undefined): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso.slice(0, 10);
  return d.toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
    year: "numeric",
  });
}

function slugifyPreview(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");
}

function extractErrorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  return "An unexpected error occurred.";
}

const inputCls =
  "w-full rounded-md border border-slate-700 bg-slate-900 px-3 py-1.5 text-sm text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none focus:ring-1 focus:ring-sky-500 disabled:opacity-50";

const selectCls =
  "w-full rounded-md border border-slate-700 bg-slate-900 px-3 py-1.5 text-sm text-slate-100 focus:border-sky-500 focus:outline-none focus:ring-1 focus:ring-sky-500 disabled:opacity-50";

const labelCls = "mb-1 block text-xs font-medium text-slate-400";

const cardCls = "rounded-xl border border-slate-800 bg-slate-900/60";

const secondaryBtnCls =
  "inline-flex items-center gap-1.5 rounded-md border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs font-medium text-slate-200 transition hover:bg-slate-700 hover:text-white disabled:cursor-not-allowed disabled:opacity-50";

const primaryBtnCls =
  "inline-flex items-center gap-1.5 rounded-md bg-sky-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-sky-500 disabled:cursor-not-allowed disabled:opacity-50";

function StatusBadge({ status }: { status: string }) {
  const upper = status.toUpperCase();
  if (upper === "APPROVED") {
    return (
      <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/15 px-2 py-0.5 text-[11px] font-semibold text-emerald-300">
        <CheckCircle2 className="h-3 w-3" />
        APPROVED
      </span>
    );
  }
  if (upper === "REJECTED") {
    return (
      <span className="inline-flex items-center gap-1 rounded-full border border-rose-500/30 bg-rose-500/15 px-2 py-0.5 text-[11px] font-semibold text-rose-300">
        <XCircle className="h-3 w-3" />
        REJECTED
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1 rounded-full border border-amber-500/30 bg-amber-500/15 px-2 py-0.5 text-[11px] font-semibold text-amber-300">
      <Clock className="h-3 w-3" />
      {upper}
    </span>
  );
}

export const EnterpriseControlsView: React.FC<{
  accounts: AccountWithBalance[];
  onDataChanged: () => Promise<void>;
}> = ({ accounts, onDataChanged }) => {
  const [activeTab, setActiveTab] = useState<ActiveTab>("merge");
  const [banner, setBanner] = useState<{
    kind: "success" | "error";
    text: string;
  } | null>(null);

  // Shared reference lists
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [vendors, setVendors] = useState<Vendor[]>([]);
  const [items, setItems] = useState<CatalogItem[]>([]);
  const [invoices, setInvoices] = useState<Invoice[]>([]);
  const [vendorBills, setVendorBills] = useState<VendorBill[]>([]);
  const [purchaseOrders, setPurchaseOrders] = useState<PurchaseOrder[]>([]);
  const [journalEntries, setJournalEntries] = useState<JournalEntry[]>([]);
  const [loadingRefs, setLoadingRefs] = useState(false);

  // Tab 1: Merge Duplicate Records
  const [mergeEntityType, setMergeEntityType] =
    useState<MergeEntityType>("CUSTOMER");
  const [sourceId, setSourceId] = useState("");
  const [targetId, setTargetId] = useState("");
  const [mergePreview, setMergePreview] = useState<MergeRecordsPreview | null>(
    null
  );
  const [mergeConfirmed, setMergeConfirmed] = useState(false);
  const [mergeResult, setMergeResult] = useState<MergeRecordsResult | null>(
    null
  );
  const [previewingMerge, setPreviewingMerge] = useState(false);
  const [executingMerge, setExecutingMerge] = useState(false);

  // Tab 2: Spend Approval Workflows
  const [approvalRules, setApprovalRules] = useState<SpendApprovalRule[]>([]);
  const [approvalRequests, setApprovalRequests] = useState<
    SpendApprovalRequestRecord[]
  >([]);
  const [inboxFilter, setInboxFilter] =
    useState<ApprovalInboxFilter>("PENDING");
  const [loadingApprovals, setLoadingApprovals] = useState(false);
  const [editingRuleId, setEditingRuleId] = useState<string | null>(null);
  const [ruleName, setRuleName] = useState("");
  const [ruleDocType, setRuleDocType] = useState("BILL");
  const [ruleThresholdDollars, setRuleThresholdDollars] = useState("1000.00");
  const [ruleRole, setRuleRole] = useState("MANAGER");
  const [ruleStepOrder, setRuleStepOrder] = useState("1");
  const [ruleActive, setRuleActive] = useState(true);
  const [savingRule, setSavingRule] = useState(false);
  const [confirmDeleteRuleId, setConfirmDeleteRuleId] = useState<string | null>(
    null
  );

  // Quick submit test request form
  const [reqDocType, setReqDocType] = useState("BILL");
  const [reqDocId, setReqDocId] = useState(
    () => `test-${Math.random().toString(36).slice(2, 8)}`
  );
  const [reqDocNumber, setReqDocNumber] = useState("BILL-TEST-001");
  const [reqAmountDollars, setReqAmountDollars] = useState("2500.00");
  const [reqVendorOrPayee, setReqVendorOrPayee] = useState("Acme Supplies");
  const [reqMemo, setReqMemo] = useState("Approval workflow test request");
  const [submittingRequest, setSubmittingRequest] = useState(false);

  // Per-request decision notes and busy state
  const [decisionNotes, setDecisionNotes] = useState<Record<string, string>>(
    {}
  );
  const [decidingRequestId, setDecidingRequestId] = useState<string | null>(
    null
  );

  // Tab 3: Custom Fields & Reporting
  const [cfDefinitions, setCfDefinitions] = useState<CustomFieldDefinition[]>(
    []
  );
  const [cfFilterAppliesTo, setCfFilterAppliesTo] = useState<string>("ALL_DEFS");
  const [loadingCfDefs, setLoadingCfDefs] = useState(false);

  // Field Definition designer form
  const [editingCfId, setEditingCfId] = useState<string | null>(null);
  const [cfName, setCfName] = useState("");
  const [cfKey, setCfKey] = useState("");
  const [cfDataType, setCfDataType] = useState<CfDataType>("TEXT");
  const [cfAppliesTo, setCfAppliesTo] = useState<CfAppliesTo>("CUSTOMER");
  const [cfDropdownCsv, setCfDropdownCsv] = useState("");
  const [cfSortOrder, setCfSortOrder] = useState("0");
  const [cfIsRequired, setCfIsRequired] = useState(false);
  const [cfActive, setCfActive] = useState(true);
  const [savingCfDef, setSavingCfDef] = useState(false);
  const [confirmDeleteCfId, setConfirmDeleteCfId] = useState<string | null>(
    null
  );

  // Entity Value Editor
  const [valEntityType, setValEntityType] =
    useState<CfEditableEntityType>("CUSTOMER");
  const [valEntityId, setValEntityId] = useState("");
  const [cfValues, setCfValues] = useState<CustomFieldValueEntry[]>([]);
  const [cfDraftValues, setCfDraftValues] = useState<Record<string, string>>(
    {}
  );
  const [loadingCfValues, setLoadingCfValues] = useState(false);
  const [savingCfValues, setSavingCfValues] = useState(false);

  // Grouped Custom Field Report
  const [reportDefId, setReportDefId] = useState("");
  const [cfReport, setCfReport] = useState<CustomFieldSummaryReport | null>(
    null
  );
  const [loadingReport, setLoadingReport] = useState(false);
  const [expandedGroups, setExpandedGroups] = useState<Record<string, boolean>>(
    {}
  );

  const notifySuccess = useCallback((text: string) => {
    setBanner({ kind: "success", text });
  }, []);

  const notifyError = useCallback((err: unknown) => {
    setBanner({ kind: "error", text: extractErrorMessage(err) });
  }, []);

  const loadReferenceData = useCallback(async () => {
    setLoadingRefs(true);
    try {
      const [custs, vends, catItems, invs, bills, pos, jes] = await Promise.all([
        ledgerApi.listCustomers(),
        ledgerApi.listVendors(),
        ledgerApi.listItems(),
        ledgerApi.listInvoices(),
        ledgerApi.listVendorBills(),
        ledgerApi.listPurchaseOrders(),
        ledgerApi.listJournalEntries(),
      ]);
      setCustomers(custs);
      setVendors(vends);
      setItems(catItems);
      setInvoices(invs);
      setVendorBills(bills);
      setPurchaseOrders(pos);
      setJournalEntries(jes);
    } catch (err) {
      notifyError(err);
    } finally {
      setLoadingRefs(false);
    }
  }, [notifyError]);

  const loadApprovalRules = useCallback(async () => {
    try {
      const rules = await ledgerApi.listSpendApprovalRules();
      setApprovalRules(rules);
    } catch (err) {
      notifyError(err);
    }
  }, [notifyError]);

  const loadApprovalRequests = useCallback(
    async (filter: ApprovalInboxFilter) => {
      setLoadingApprovals(true);
      try {
        const reqs = await ledgerApi.listSpendApprovalRequests(
          filter === "ALL" ? null : filter
        );
        setApprovalRequests(reqs);
      } catch (err) {
        notifyError(err);
      } finally {
        setLoadingApprovals(false);
      }
    },
    [notifyError]
  );

  const loadCustomFieldDefinitions = useCallback(async () => {
    setLoadingCfDefs(true);
    try {
      const defs = await ledgerApi.listCustomFieldDefinitions(null);
      setCfDefinitions(defs);
      setReportDefId((prev) => {
        if (prev && defs.some((d) => d.id === prev)) return prev;
        return defs.find((d) => d.active)?.id ?? defs[0]?.id ?? "";
      });
    } catch (err) {
      notifyError(err);
    } finally {
      setLoadingCfDefs(false);
    }
  }, [notifyError]);

  useEffect(() => {
    void loadReferenceData();
    void loadApprovalRules();
    void loadCustomFieldDefinitions();
  }, [loadReferenceData, loadApprovalRules, loadCustomFieldDefinitions]);

  useEffect(() => {
    void loadApprovalRequests(inboxFilter);
  }, [inboxFilter, loadApprovalRequests]);

  const handleRefreshAll = async () => {
    setBanner(null);
    await Promise.all([
      loadReferenceData(),
      loadApprovalRules(),
      loadApprovalRequests(inboxFilter),
      loadCustomFieldDefinitions(),
      onDataChanged(),
    ]);
  };

  // Build entity options helper
  const getEntityOptions = useCallback(
    (type: MergeEntityType | CfEditableEntityType): RecordOption[] => {
      switch (type) {
        case "ACCOUNT":
          return accounts.map((a) => ({
            id: a.account.id,
            label: `${a.account.code} — ${a.account.name}`,
            meta: `${a.account.account_type} · ${formatCents(a.balance_cents)}`,
            isActive: a.account.is_active,
          }));
        case "CUSTOMER":
          return customers.map((c) => ({
            id: c.id,
            label: c.company_name ? `${c.name} (${c.company_name})` : c.name,
            meta: c.email || c.terms || "Customer",
            isActive: c.is_active,
          }));
        case "VENDOR":
          return vendors.map((v) => ({
            id: v.id,
            label: v.company_name ? `${v.name} (${v.company_name})` : v.name,
            meta: v.email || v.terms || "Vendor",
            isActive: v.is_active,
          }));
        case "ITEM":
          return items.map((i) => ({
            id: i.id,
            label: i.name,
            meta: `${i.item_type} · ${formatCents(i.sales_price_cents)}`,
            isActive: i.is_active,
          }));
        case "INVOICE":
          return invoices.map((inv) => ({
            id: inv.id,
            label: `${inv.invoice_number} — ${inv.customer_name}`,
            meta: `${inv.invoice_date} · ${formatCents(inv.total_cents)}`,
            isActive: inv.status !== "Voided",
          }));
        case "BILL":
          return vendorBills.map((b) => ({
            id: b.id,
            label: `${b.bill_number} — ${b.vendor_name}`,
            meta: `${b.bill_date} · ${formatCents(b.total_cents)}`,
            isActive: b.status !== "Voided",
          }));
        case "PO":
          return purchaseOrders.map((po) => ({
            id: po.id,
            label: `${po.po_number} — ${po.vendor_name}`,
            meta: `${po.po_date} · ${formatCents(po.total_cents)}`,
            isActive: po.status !== "Closed",
          }));
        case "JOURNAL":
          return journalEntries.map((je) => ({
            id: je.id,
            label: `${je.entry_number} — ${je.memo || "Journal Entry"}`,
            meta: `${je.entry_date} · ${formatCents(je.total_debit_cents)}`,
            isActive: je.status !== "Voided",
          }));
      }
    },
    [
      accounts,
      customers,
      vendors,
      items,
      invoices,
      vendorBills,
      purchaseOrders,
      journalEntries,
    ]
  );

  // ── Tab 1: Merge Handlers ────────────────────────────────────────────────
  const mergeOptions = useMemo(
    () => getEntityOptions(mergeEntityType),
    [getEntityOptions, mergeEntityType]
  );

  const selectedSourceOption = useMemo(
    () => mergeOptions.find((o) => o.id === sourceId) ?? null,
    [mergeOptions, sourceId]
  );
  const selectedTargetOption = useMemo(
    () => mergeOptions.find((o) => o.id === targetId) ?? null,
    [mergeOptions, targetId]
  );

  const resetMergePreview = () => {
    setMergePreview(null);
    setMergeConfirmed(false);
  };

  const handleMergeTypeChange = (nextType: MergeEntityType) => {
    setMergeEntityType(nextType);
    setSourceId("");
    setTargetId("");
    setMergeResult(null);
    resetMergePreview();
  };

  const handleSwapMerge = () => {
    const prevSource = sourceId;
    const prevTarget = targetId;
    setSourceId(prevTarget);
    setTargetId(prevSource);
    resetMergePreview();
  };

  const handlePreviewMerge = async () => {
    if (!sourceId || !targetId) {
      notifyError("Select both a source (duplicate) and a target record.");
      return;
    }
    if (sourceId === targetId) {
      notifyError("Source and target records must be different.");
      return;
    }
    setBanner(null);
    setMergeResult(null);
    setMergeConfirmed(false);
    setPreviewingMerge(true);
    try {
      const preview = await ledgerApi.previewMergeRecords(
        mergeEntityType,
        sourceId,
        targetId
      );
      setMergePreview(preview);
    } catch (err) {
      setMergePreview(null);
      notifyError(err);
    } finally {
      setPreviewingMerge(false);
    }
  };

  const handleExecuteMerge = async () => {
    if (!mergePreview || !mergeConfirmed || sourceId === targetId) return;
    setBanner(null);
    setExecutingMerge(true);
    try {
      const res = await ledgerApi.executeMergeRecords(
        mergeEntityType,
        sourceId,
        targetId
      );
      setMergeResult(res);
      setMergePreview(null);
      setMergeConfirmed(false);
      setSourceId("");
      setTargetId("");
      await Promise.all([loadReferenceData(), onDataChanged()]);
      notifySuccess(
        `Merged "${res.source_name}" into "${res.target_name}" (${res.total_repointed_rows} row${res.total_repointed_rows === 1 ? "" : "s"} repointed).`
      );
    } catch (err) {
      notifyError(err);
    } finally {
      setExecutingMerge(false);
    }
  };

  const sortedImpacts = useMemo(() => {
    if (!mergePreview) return [];
    return [...mergePreview.table_impacts].sort((a, b) => {
      if (b.affected_rows !== a.affected_rows) {
        return b.affected_rows - a.affected_rows;
      }
      return a.table_name.localeCompare(b.table_name);
    });
  }, [mergePreview]);

  // ── Tab 2: Spend Approval Handlers ───────────────────────────────────────
  const resetRuleForm = () => {
    setEditingRuleId(null);
    setRuleName("");
    setRuleDocType("BILL");
    setRuleThresholdDollars("1000.00");
    setRuleRole("MANAGER");
    setRuleStepOrder("1");
    setRuleActive(true);
  };

  const handleEditRule = (rule: SpendApprovalRule) => {
    setEditingRuleId(rule.id);
    setRuleName(rule.name);
    setRuleDocType(rule.doc_type);
    setRuleThresholdDollars((rule.threshold_cents / 100).toFixed(2));
    setRuleRole(rule.required_role);
    setRuleStepOrder(String(rule.step_order));
    setRuleActive(rule.active);
  };

  const handleSaveRule = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!ruleName.trim()) {
      notifyError("Approval rule name is required.");
      return;
    }
    if (!ruleRole.trim()) {
      notifyError("Required role is required.");
      return;
    }
    const thresholdCents = parseDollarsToCents(ruleThresholdDollars);
    if (thresholdCents < 0) {
      notifyError("Threshold amount cannot be negative.");
      return;
    }
    const stepOrder = Math.max(1, parseInt(ruleStepOrder, 10) || 1);
    setBanner(null);
    setSavingRule(true);
    try {
      await ledgerApi.upsertSpendApprovalRule({
        id: editingRuleId,
        name: ruleName.trim(),
        doc_type: ruleDocType,
        threshold_cents: thresholdCents,
        required_role: ruleRole.trim().toUpperCase(),
        step_order: stepOrder,
        active: ruleActive,
      });
      await loadApprovalRules();
      notifySuccess(
        editingRuleId
          ? `Updated approval rule "${ruleName.trim()}".`
          : `Created approval rule "${ruleName.trim()}".`
      );
      resetRuleForm();
    } catch (err) {
      notifyError(err);
    } finally {
      setSavingRule(false);
    }
  };

  const handleToggleRuleActive = async (rule: SpendApprovalRule) => {
    setBanner(null);
    try {
      await ledgerApi.upsertSpendApprovalRule({
        id: rule.id,
        name: rule.name,
        doc_type: rule.doc_type,
        threshold_cents: rule.threshold_cents,
        required_role: rule.required_role,
        step_order: rule.step_order,
        active: !rule.active,
      });
      await loadApprovalRules();
      notifySuccess(
        `Rule "${rule.name}" ${!rule.active ? "activated" : "deactivated"}.`
      );
    } catch (err) {
      notifyError(err);
    }
  };

  const handleDeleteRule = async (id: string) => {
    setBanner(null);
    try {
      await ledgerApi.deleteSpendApprovalRule(id);
      setConfirmDeleteRuleId(null);
      if (editingRuleId === id) resetRuleForm();
      await loadApprovalRules();
      notifySuccess("Deleted spend approval rule.");
    } catch (err) {
      notifyError(err);
    }
  };

  const handleSubmitApprovalRequest = async (e: React.FormEvent) => {
    e.preventDefault();
    const docIdTrimmed = reqDocId.trim();
    if (!docIdTrimmed) {
      notifyError("Document ID is required to submit a test request.");
      return;
    }
    const amountCents = parseDollarsToCents(reqAmountDollars);
    if (amountCents < 0) {
      notifyError("Amount cannot be negative.");
      return;
    }
    setBanner(null);
    setSubmittingRequest(true);
    try {
      const created = await ledgerApi.submitForSpendApproval({
        doc_type: reqDocType,
        doc_id: docIdTrimmed,
        doc_number: reqDocNumber.trim() || null,
        amount_cents: amountCents,
        vendor_or_payee: reqVendorOrPayee.trim() || null,
        memo: reqMemo.trim() || null,
      });
      setReqDocId(`test-${Math.random().toString(36).slice(2, 8)}`);
      const nextFilter: ApprovalInboxFilter =
        created.status === "PENDING" ? "PENDING" : "ALL";
      setInboxFilter(nextFilter);
      await loadApprovalRequests(nextFilter);
      notifySuccess(
        `Submitted ${created.doc_number || created.doc_id} (${formatCents(created.amount_cents)}) — status: ${created.status}.`
      );
    } catch (err) {
      notifyError(err);
    } finally {
      setSubmittingRequest(false);
    }
  };

  const handleDecideApproval = async (requestId: string, approve: boolean) => {
    setBanner(null);
    setDecidingRequestId(requestId);
    try {
      const note = decisionNotes[requestId]?.trim() || null;
      const updated = await ledgerApi.decideSpendApproval(
        requestId,
        approve,
        note
      );
      setDecisionNotes((prev) => {
        const next = { ...prev };
        delete next[requestId];
        return next;
      });
      await loadApprovalRequests(inboxFilter);
      notifySuccess(
        approve
          ? updated.status === "PENDING"
            ? `Approved step ${updated.current_step - 1} of ${updated.total_steps}. Advanced to step ${updated.current_step} (${updated.required_role ?? "next approver"}).`
            : `Approved ${updated.doc_number || updated.doc_id} (${updated.status}).`
          : `Rejected ${updated.doc_number || updated.doc_id}.`
      );
    } catch (err) {
      notifyError(err);
    } finally {
      setDecidingRequestId(null);
    }
  };

  const activeRuleCount = useMemo(
    () => approvalRules.filter((r) => r.active).length,
    [approvalRules]
  );

  // ── Tab 3: Custom Fields & Reporting Handlers ────────────────────────────
  const filteredCfDefinitions = useMemo(() => {
    if (cfFilterAppliesTo === "ALL_DEFS") return cfDefinitions;
    return cfDefinitions.filter((d) => d.applies_to === cfFilterAppliesTo);
  }, [cfDefinitions, cfFilterAppliesTo]);

  const activeCfCount = useMemo(
    () => cfDefinitions.filter((d) => d.active).length,
    [cfDefinitions]
  );

  const resetCfForm = () => {
    setEditingCfId(null);
    setCfName("");
    setCfKey("");
    setCfDataType("TEXT");
    setCfAppliesTo("CUSTOMER");
    setCfDropdownCsv("");
    setCfSortOrder("0");
    setCfIsRequired(false);
    setCfActive(true);
  };

  const handleEditCfDef = (def: CustomFieldDefinition) => {
    setEditingCfId(def.id);
    setCfName(def.name);
    setCfKey(def.field_key);
    setCfDataType(def.data_type as CfDataType);
    setCfAppliesTo(def.applies_to as CfAppliesTo);
    setCfDropdownCsv(def.dropdown_options.join(", "));
    setCfSortOrder(String(def.sort_order));
    setCfIsRequired(def.is_required);
    setCfActive(def.active);
  };

  const handleSaveCfDef = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!cfName.trim()) {
      notifyError("Custom field name is required.");
      return;
    }
    const parsedOptions =
      cfDataType === "DROPDOWN"
        ? Array.from(
            new Set(
              cfDropdownCsv
                .split(",")
                .map((s) => s.trim())
                .filter(Boolean)
            )
          )
        : [];
    if (cfDataType === "DROPDOWN" && parsedOptions.length === 0) {
      notifyError("Dropdown fields require at least one option (comma-separated).");
      return;
    }
    setBanner(null);
    setSavingCfDef(true);
    try {
      const saved = await ledgerApi.upsertCustomFieldDefinition({
        id: editingCfId,
        name: cfName.trim(),
        field_key: cfKey.trim() || null,
        data_type: cfDataType,
        applies_to: cfAppliesTo,
        dropdown_options: cfDataType === "DROPDOWN" ? parsedOptions : [],
        is_required: cfIsRequired,
        active: cfActive,
        sort_order: parseInt(cfSortOrder, 10) || 0,
      });
      await loadCustomFieldDefinitions();
      if (valEntityId && (saved.applies_to === valEntityType || saved.applies_to === "ALL")) {
        void loadEntityCfValues(valEntityType, valEntityId);
      }
      notifySuccess(
        editingCfId
          ? `Updated custom field "${saved.name}".`
          : `Created custom field "${saved.name}" (${saved.field_key}).`
      );
      resetCfForm();
    } catch (err) {
      notifyError(err);
    } finally {
      setSavingCfDef(false);
    }
  };

  const handleDeleteCfDef = async (id: string) => {
    setBanner(null);
    try {
      await ledgerApi.deleteCustomFieldDefinition(id);
      setConfirmDeleteCfId(null);
      if (editingCfId === id) resetCfForm();
      if (cfReport?.definition.id === id) setCfReport(null);
      await loadCustomFieldDefinitions();
      if (valEntityId) {
        void loadEntityCfValues(valEntityType, valEntityId);
      }
      notifySuccess("Deleted custom field definition.");
    } catch (err) {
      notifyError(err);
    }
  };

  const valEntityOptions = useMemo(
    () => getEntityOptions(valEntityType),
    [getEntityOptions, valEntityType]
  );

  const loadEntityCfValues = useCallback(
    async (entityType: CfEditableEntityType, entityId: string) => {
      if (!entityId) {
        setCfValues([]);
        setCfDraftValues({});
        return;
      }
      setLoadingCfValues(true);
      try {
        const entries = await ledgerApi.getEntityCustomFieldValues(
          entityType,
          entityId
        );
        setCfValues(entries);
        const draft: Record<string, string> = {};
        for (const entry of entries) {
          draft[entry.definition_id] = entry.value_text;
        }
        setCfDraftValues(draft);
      } catch (err) {
        notifyError(err);
      } finally {
        setLoadingCfValues(false);
      }
    },
    [notifyError]
  );

  useEffect(() => {
    void loadEntityCfValues(valEntityType, valEntityId);
  }, [valEntityType, valEntityId, loadEntityCfValues]);

  const handleSaveCfValues = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!valEntityId || cfValues.length === 0) return;
    setBanner(null);
    setSavingCfValues(true);
    try {
      const payload = cfValues.map((v) => ({
        definition_id: v.definition_id,
        value_text: cfDraftValues[v.definition_id] ?? "",
      }));
      const saved = await ledgerApi.setEntityCustomFieldValues(
        valEntityType,
        valEntityId,
        payload
      );
      setCfValues(saved);
      const nextDraft: Record<string, string> = {};
      for (const entry of saved) {
        nextDraft[entry.definition_id] = entry.value_text;
      }
      setCfDraftValues(nextDraft);
      notifySuccess("Saved custom field values.");
    } catch (err) {
      notifyError(err);
    } finally {
      setSavingCfValues(false);
    }
  };

  const handleRunCfReport = useCallback(
    async (defIdOverride?: string) => {
      const targetDefId = defIdOverride ?? reportDefId;
      if (!targetDefId) {
        notifyError("Select a custom field definition to report on.");
        return;
      }
      setBanner(null);
      setLoadingReport(true);
      try {
        const report = await ledgerApi.queryCustomFieldReport(targetDefId);
        setCfReport(report);
        setReportDefId(targetDefId);
        const autoExpand: Record<string, boolean> = {};
        if (report.groups.length > 0) {
          autoExpand[report.groups[0].value] = true;
        }
        setExpandedGroups(autoExpand);
      } catch (err) {
        setCfReport(null);
        notifyError(err);
      } finally {
        setLoadingReport(false);
      }
    },
    [reportDefId, notifyError]
  );

  const toggleGroupExpand = (key: string) => {
    setExpandedGroups((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const setAllGroupsExpanded = (expand: boolean) => {
    if (!cfReport) return;
    const next: Record<string, boolean> = {};
    for (const g of cfReport.groups) {
      next[g.value] = expand;
    }
    setExpandedGroups(next);
  };

  return (
    <div className="min-h-full bg-slate-950 text-slate-100 p-6 space-y-5">
      {/* Header */}
      <div className="flex flex-col gap-4 md:flex-row md:items-center md:justify-between border-b border-slate-800 pb-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-100">
            Enterprise Controls
          </h1>
          <p className="mt-0.5 text-sm text-slate-400">
            Atomic duplicate record merging, multi-step spend approval rules,
            and custom field definitions with grouped reporting.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <span className="rounded-md border border-slate-800 bg-slate-900 px-2.5 py-1 text-xs text-slate-300">
            <span className="font-semibold text-sky-400">{activeRuleCount}</span>{" "}
            active rules
          </span>
          <span className="rounded-md border border-slate-800 bg-slate-900 px-2.5 py-1 text-xs text-slate-300">
            <span className="font-semibold text-emerald-400">
              {activeCfCount}
            </span>{" "}
            custom fields
          </span>
          <button
            type="button"
            onClick={() => void handleRefreshAll()}
            disabled={loadingRefs}
            className={secondaryBtnCls}
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${loadingRefs ? "animate-spin" : ""}`}
            />
            Refresh
          </button>
        </div>
      </div>

      {/* Feedback Banner */}
      {banner && (
        <div
          className={`flex items-start justify-between gap-3 rounded-lg border px-4 py-2.5 text-sm ${
            banner.kind === "success"
              ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-200"
              : "border-rose-500/40 bg-rose-500/10 text-rose-200"
          }`}
        >
          <div className="flex items-start gap-2">
            {banner.kind === "success" ? (
              <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-400" />
            ) : (
              <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-rose-400" />
            )}
            <span>{banner.text}</span>
          </div>
          <button
            type="button"
            onClick={() => setBanner(null)}
            className="text-slate-400 hover:text-slate-200"
            aria-label="Dismiss notification"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      )}

      {/* 3-Tab Switcher */}
      <div className="flex flex-wrap gap-1 rounded-lg border border-slate-800 bg-slate-900/80 p-1 w-fit">
        <button
          type="button"
          onClick={() => setActiveTab("merge")}
          className={`inline-flex items-center gap-2 rounded-md px-3.5 py-2 text-xs font-semibold transition ${
            activeTab === "merge"
              ? "bg-slate-800 text-sky-300 shadow-sm ring-1 ring-slate-700"
              : "text-slate-400 hover:text-slate-200"
          }`}
        >
          <GitMerge className="h-3.5 w-3.5" />
          Merge Duplicate Records
        </button>
        <button
          type="button"
          onClick={() => setActiveTab("approvals")}
          className={`inline-flex items-center gap-2 rounded-md px-3.5 py-2 text-xs font-semibold transition ${
            activeTab === "approvals"
              ? "bg-slate-800 text-sky-300 shadow-sm ring-1 ring-slate-700"
              : "text-slate-400 hover:text-slate-200"
          }`}
        >
          <ShieldCheck className="h-3.5 w-3.5" />
          Spend Approval Workflows
          {inboxFilter === "PENDING" && approvalRequests.length > 0 && (
            <span className="rounded-full bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-bold text-amber-300">
              {approvalRequests.length}
            </span>
          )}
        </button>
        <button
          type="button"
          onClick={() => setActiveTab("custom-fields")}
          className={`inline-flex items-center gap-2 rounded-md px-3.5 py-2 text-xs font-semibold transition ${
            activeTab === "custom-fields"
              ? "bg-slate-800 text-sky-300 shadow-sm ring-1 ring-slate-700"
              : "text-slate-400 hover:text-slate-200"
          }`}
        >
          <SlidersHorizontal className="h-3.5 w-3.5" />
          Custom Fields &amp; Reporting
        </button>
      </div>

      {/* ===================================================================== */}
      {/* TAB 1: MERGE DUPLICATE RECORDS                                        */}
      {/* ===================================================================== */}
      {activeTab === "merge" && (
        <div className="space-y-5">
          <div className={`${cardCls} p-5 space-y-5`}>
            <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
              <div>
                <h2 className="text-sm font-semibold text-slate-100">
                  Select Record Type &amp; Duplicates
                </h2>
                <p className="text-xs text-slate-400">
                  Preview every foreign-key and polymorphic table affected
                  before executing an atomic merge.
                </p>
              </div>
              <div className="flex flex-wrap gap-1 rounded-md border border-slate-800 bg-slate-950 p-1">
                {MERGE_ENTITY_TYPES.map((t) => (
                  <button
                    key={t.value}
                    type="button"
                    onClick={() => handleMergeTypeChange(t.value)}
                    className={`rounded px-2.5 py-1 text-xs font-medium transition ${
                      mergeEntityType === t.value
                        ? "bg-sky-600 text-white"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {t.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-1 gap-4 md:grid-cols-[1fr_auto_1fr] md:items-end">
              {/* Source */}
              <div>
                <label className={labelCls}>
                  Source Record (duplicate to merge away)
                </label>
                <select
                  value={sourceId}
                  onChange={(e) => {
                    setSourceId(e.target.value);
                    setMergeResult(null);
                    resetMergePreview();
                  }}
                  className={selectCls}
                >
                  <option value="">Select source {mergeEntityType.toLowerCase()}…</option>
                  {mergeOptions.map((opt) => (
                    <option
                      key={opt.id}
                      value={opt.id}
                      disabled={opt.id === targetId}
                    >
                      {opt.label}
                      {!opt.isActive ? " [Inactive]" : ""}
                    </option>
                  ))}
                </select>
                {selectedSourceOption && (
                  <p className="mt-1 text-[11px] text-rose-300/90">
                    Will be merged away · {selectedSourceOption.meta}
                  </p>
                )}
              </div>

              {/* Swap button */}
              <div className="flex justify-center md:pb-5">
                <button
                  type="button"
                  onClick={handleSwapMerge}
                  disabled={!sourceId && !targetId}
                  title="Swap source and target"
                  className={secondaryBtnCls}
                >
                  <ArrowLeftRight className="h-3.5 w-3.5" />
                </button>
              </div>

              {/* Target */}
              <div>
                <label className={labelCls}>
                  Target Record (record to keep)
                </label>
                <select
                  value={targetId}
                  onChange={(e) => {
                    setTargetId(e.target.value);
                    setMergeResult(null);
                    resetMergePreview();
                  }}
                  className={selectCls}
                >
                  <option value="">Select target {mergeEntityType.toLowerCase()}…</option>
                  {mergeOptions.map((opt) => (
                    <option
                      key={opt.id}
                      value={opt.id}
                      disabled={opt.id === sourceId}
                    >
                      {opt.label}
                      {!opt.isActive ? " [Inactive]" : ""}
                    </option>
                  ))}
                </select>
                {selectedTargetOption && (
                  <p className="mt-1 text-[11px] text-emerald-300/90">
                    Will be retained · {selectedTargetOption.meta}
                  </p>
                )}
              </div>
            </div>

            {sourceId && targetId && sourceId === targetId && (
              <div className="rounded-md border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-xs text-rose-300">
                Source and target cannot be the same record.
              </div>
            )}

            <div className="flex items-center gap-3 pt-1">
              <button
                type="button"
                onClick={() => void handlePreviewMerge()}
                disabled={
                  !sourceId ||
                  !targetId ||
                  sourceId === targetId ||
                  previewingMerge
                }
                className={primaryBtnCls}
              >
                {previewingMerge ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <GitMerge className="h-3.5 w-3.5" />
                )}
                Preview Impact
              </button>
              <span className="text-xs text-slate-500">
                {mergeOptions.length} {mergeEntityType.toLowerCase()} record
                {mergeOptions.length === 1 ? "" : "s"} loaded
              </span>
            </div>
          </div>

          {/* Preview Impact Results */}
          {mergePreview && (
            <div className={`${cardCls} overflow-hidden`}>
              <div className="border-b border-slate-800 bg-slate-900 px-5 py-4 flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
                <div className="flex flex-wrap items-center gap-2 text-sm">
                  <span className="rounded bg-rose-500/15 px-2 py-0.5 text-rose-300 font-medium border border-rose-500/30">
                    {mergePreview.source_name}
                  </span>
                  <ArrowRight className="h-4 w-4 text-slate-500" />
                  <span className="rounded bg-emerald-500/15 px-2 py-0.5 text-emerald-300 font-medium border border-emerald-500/30">
                    {mergePreview.target_name}
                  </span>
                </div>
                <div className="text-xs text-slate-300">
                  Total affected rows:{" "}
                  <span className="font-mono text-sm font-semibold text-sky-300">
                    {mergePreview.total_affected_rows.toLocaleString()}
                  </span>
                </div>
              </div>

              <div className="p-5 space-y-4">
                {mergePreview.warnings.length > 0 && (
                  <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 p-3.5 space-y-1.5">
                    <div className="flex items-center gap-2 text-xs font-semibold text-amber-300">
                      <AlertTriangle className="h-4 w-4" />
                      Warnings ({mergePreview.warnings.length})
                    </div>
                    <ul className="list-disc pl-5 text-xs text-amber-200/90 space-y-1">
                      {mergePreview.warnings.map((w, idx) => (
                        <li key={idx}>{w}</li>
                      ))}
                    </ul>
                  </div>
                )}

                <div className="overflow-x-auto rounded-lg border border-slate-800">
                  <table className="w-full text-left text-xs">
                    <thead className="bg-slate-950/80 text-slate-400">
                      <tr>
                        <th className="px-3.5 py-2 font-medium">Table</th>
                        <th className="px-3.5 py-2 font-medium">Column</th>
                        <th className="px-3.5 py-2 text-right font-medium">
                          Affected Rows
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/80">
                      {sortedImpacts.length === 0 ? (
                        <tr>
                          <td
                            colSpan={3}
                            className="px-3.5 py-4 text-center text-slate-500"
                          >
                            No downstream references found for this record.
                          </td>
                        </tr>
                      ) : (
                        sortedImpacts.map((imp, idx) => (
                          <tr
                            key={`${imp.table_name}-${imp.column_name}-${idx}`}
                            className={
                              imp.affected_rows > 0
                                ? "bg-sky-500/5"
                                : "text-slate-500"
                            }
                          >
                            <td className="px-3.5 py-2 font-mono text-slate-200">
                              {imp.table_name}
                            </td>
                            <td className="px-3.5 py-2 font-mono text-slate-400">
                              {imp.column_name}
                            </td>
                            <td className="px-3.5 py-2 text-right font-mono">
                              <span
                                className={
                                  imp.affected_rows > 0
                                    ? "rounded bg-sky-500/20 px-2 py-0.5 font-semibold text-sky-300"
                                    : "text-slate-500"
                                }
                              >
                                {imp.affected_rows}
                              </span>
                            </td>
                          </tr>
                        ))
                      )}
                    </tbody>
                  </table>
                </div>

                {/* Confirmation Gate */}
                <div className="rounded-lg border border-rose-500/30 bg-rose-950/20 p-4 space-y-3">
                  <label className="flex items-start gap-2.5 cursor-pointer select-none">
                    <input
                      type="checkbox"
                      checked={mergeConfirmed}
                      onChange={(e) => setMergeConfirmed(e.target.checked)}
                      className="mt-0.5 h-4 w-4 rounded border-slate-600 bg-slate-900 text-rose-600 focus:ring-rose-500"
                    />
                    <span className="text-xs text-slate-200 leading-relaxed">
                      I understand this merge is{" "}
                      <strong className="text-rose-300">irreversible</strong>{" "}
                      and will atomically repoint{" "}
                      <strong className="text-slate-100">
                        {mergePreview.total_affected_rows}
                      </strong>{" "}
                      row{mergePreview.total_affected_rows === 1 ? "" : "s"} from{" "}
                      <strong className="text-rose-300">
                        {mergePreview.source_name}
                      </strong>{" "}
                      into{" "}
                      <strong className="text-emerald-300">
                        {mergePreview.target_name}
                      </strong>
                      .
                    </span>
                  </label>

                  <div className="flex items-center justify-end gap-2">
                    <button
                      type="button"
                      onClick={resetMergePreview}
                      className={secondaryBtnCls}
                    >
                      Cancel
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleExecuteMerge()}
                      disabled={!mergeConfirmed || executingMerge}
                      className="inline-flex items-center gap-1.5 rounded-md bg-rose-600 px-3.5 py-1.5 text-xs font-semibold text-white transition hover:bg-rose-500 disabled:cursor-not-allowed disabled:opacity-40"
                    >
                      {executingMerge ? (
                        <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      ) : (
                        <GitMerge className="h-3.5 w-3.5" />
                      )}
                      Merge Records Atomically
                    </button>
                  </div>
                </div>
              </div>
            </div>
          )}

          {/* Post-merge receipt */}
          {mergeResult && (
            <div className="rounded-xl border border-emerald-500/30 bg-emerald-950/15 p-5 space-y-2">
              <div className="flex items-center gap-2 text-sm font-semibold text-emerald-300">
                <CheckCircle2 className="h-4 w-4" />
                Merge Completed Atomically
              </div>
              <p className="text-xs text-slate-300">
                Merged <span className="font-medium">{mergeResult.source_name}</span>{" "}
                into <span className="font-medium">{mergeResult.target_name}</span>{" "}
                ({mergeResult.entity_type}). Repointed{" "}
                <span className="font-mono font-semibold text-emerald-300">
                  {mergeResult.total_repointed_rows}
                </span>{" "}
                row{mergeResult.total_repointed_rows === 1 ? "" : "s"}. Source{" "}
                {mergeResult.source_removed
                  ? "removed"
                  : mergeResult.source_deactivated
                    ? "deactivated"
                    : "retained"}
                . Completed {formatIsoShort(mergeResult.completed_at)}.
              </p>
            </div>
          )}
        </div>
      )}

      {/* ===================================================================== */}
      {/* TAB 2: SPEND APPROVAL WORKFLOWS                                       */}
      {/* ===================================================================== */}
      {activeTab === "approvals" && (
        <div className="space-y-5">
          {/* Top Grid: Rules Form + Quick Submit Test Request */}
          <div className="grid grid-cols-1 gap-5 xl:grid-cols-3">
            {/* Rules Form */}
            <form
              onSubmit={(e) => void handleSaveRule(e)}
              className={`${cardCls} p-5 space-y-3 xl:col-span-2`}
            >
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-semibold text-slate-100">
                  {editingRuleId ? "Edit Approval Rule" : "New Approval Rule"}
                </h2>
                {editingRuleId && (
                  <button
                    type="button"
                    onClick={resetRuleForm}
                    className="text-xs text-slate-400 hover:text-slate-200"
                  >
                    Cancel edit
                  </button>
                )}
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
                <div className="sm:col-span-2 lg:col-span-1">
                  <label className={labelCls}>Rule Name</label>
                  <input
                    type="text"
                    value={ruleName}
                    onChange={(e) => setRuleName(e.target.value)}
                    placeholder="e.g. Manager Approval > $1k"
                    className={inputCls}
                    required
                  />
                </div>
                <div>
                  <label className={labelCls}>Document Type</label>
                  <select
                    value={ruleDocType}
                    onChange={(e) => setRuleDocType(e.target.value)}
                    className={selectCls}
                  >
                    {RULE_DOC_TYPES.map((dt) => (
                      <option key={dt.value} value={dt.value}>
                        {dt.label} ({dt.value})
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className={labelCls}>Threshold ($)</label>
                  <input
                    type="text"
                    value={ruleThresholdDollars}
                    onChange={(e) => setRuleThresholdDollars(e.target.value)}
                    placeholder="1000.00"
                    className={inputCls}
                  />
                </div>
                <div>
                  <label className={labelCls}>Required Role</label>
                  <input
                    type="text"
                    list="approval-role-suggestions"
                    value={ruleRole}
                    onChange={(e) => setRuleRole(e.target.value.toUpperCase())}
                    placeholder="MANAGER"
                    className={inputCls}
                    required
                  />
                  <datalist id="approval-role-suggestions">
                    {SUGGESTED_ROLES.map((r) => (
                      <option key={r} value={r} />
                    ))}
                  </datalist>
                </div>
                <div>
                  <label className={labelCls}>Step Order</label>
                  <input
                    type="number"
                    min={1}
                    value={ruleStepOrder}
                    onChange={(e) => setRuleStepOrder(e.target.value)}
                    className={inputCls}
                  />
                </div>
                <div className="flex items-end pb-1.5">
                  <label className="inline-flex items-center gap-2 cursor-pointer text-xs text-slate-300">
                    <input
                      type="checkbox"
                      checked={ruleActive}
                      onChange={(e) => setRuleActive(e.target.checked)}
                      className="h-4 w-4 rounded border-slate-600 bg-slate-900 text-sky-500"
                    />
                    Active rule
                  </label>
                </div>
              </div>

              <div className="flex items-center justify-between pt-1">
                <p className="text-[11px] text-slate-500">
                  Matching active rules execute in ascending step order.
                  Decisions require the matching role or ADMIN.
                </p>
                <button
                  type="submit"
                  disabled={savingRule}
                  className={primaryBtnCls}
                >
                  {savingRule ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : editingRuleId ? (
                    <Save className="h-3.5 w-3.5" />
                  ) : (
                    <Plus className="h-3.5 w-3.5" />
                  )}
                  {editingRuleId ? "Save Rule" : "Add Rule"}
                </button>
              </div>
            </form>

            {/* Quick Submit Test Request */}
            <form
              onSubmit={(e) => void handleSubmitApprovalRequest(e)}
              className={`${cardCls} p-5 space-y-3`}
            >
              <h2 className="text-sm font-semibold text-slate-100">
                Submit Test Request
              </h2>
              <div className="grid grid-cols-2 gap-2.5">
                <div>
                  <label className={labelCls}>Doc Type</label>
                  <select
                    value={reqDocType}
                    onChange={(e) => setReqDocType(e.target.value)}
                    className={selectCls}
                  >
                    {SUBMIT_DOC_TYPES.map((dt) => (
                      <option key={dt.value} value={dt.value}>
                        {dt.label}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className={labelCls}>Amount ($)</label>
                  <input
                    type="text"
                    value={reqAmountDollars}
                    onChange={(e) => setReqAmountDollars(e.target.value)}
                    placeholder="2500.00"
                    className={inputCls}
                  />
                </div>
                <div>
                  <label className={labelCls}>Doc Number</label>
                  <input
                    type="text"
                    value={reqDocNumber}
                    onChange={(e) => setReqDocNumber(e.target.value)}
                    placeholder="BILL-001"
                    className={inputCls}
                  />
                </div>
                <div>
                  <label className={labelCls}>Doc ID</label>
                  <input
                    type="text"
                    value={reqDocId}
                    onChange={(e) => setReqDocId(e.target.value)}
                    placeholder="test-doc-id"
                    className={inputCls}
                    required
                  />
                </div>
                <div className="col-span-2">
                  <label className={labelCls}>Vendor / Payee</label>
                  <input
                    type="text"
                    value={reqVendorOrPayee}
                    onChange={(e) => setReqVendorOrPayee(e.target.value)}
                    placeholder="Acme Supplies"
                    className={inputCls}
                  />
                </div>
                <div className="col-span-2">
                  <label className={labelCls}>Memo</label>
                  <input
                    type="text"
                    value={reqMemo}
                    onChange={(e) => setReqMemo(e.target.value)}
                    placeholder="Optional memo"
                    className={inputCls}
                  />
                </div>
              </div>
              <button
                type="submit"
                disabled={submittingRequest}
                className={`${primaryBtnCls} w-full justify-center`}
              >
                {submittingRequest ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Send className="h-3.5 w-3.5" />
                )}
                Submit for Spend Approval
              </button>
            </form>
          </div>

          {/* Rules CRUD Table */}
          <div className={`${cardCls} overflow-hidden`}>
            <div className="border-b border-slate-800 px-5 py-3 flex items-center justify-between">
              <h3 className="text-sm font-semibold text-slate-100">
                Configured Approval Rules ({approvalRules.length})
              </h3>
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="bg-slate-950/70 text-slate-400">
                  <tr>
                    <th className="px-4 py-2.5 font-medium">Step</th>
                    <th className="px-4 py-2.5 font-medium">Rule Name</th>
                    <th className="px-4 py-2.5 font-medium">Doc Type</th>
                    <th className="px-4 py-2.5 text-right font-medium">
                      Threshold
                    </th>
                    <th className="px-4 py-2.5 font-medium">Required Role</th>
                    <th className="px-4 py-2.5 font-medium">Status</th>
                    <th className="px-4 py-2.5 text-right font-medium">
                      Actions
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/80">
                  {approvalRules.length === 0 ? (
                    <tr>
                      <td
                        colSpan={7}
                        className="px-4 py-6 text-center text-slate-500"
                      >
                        No spend approval rules configured yet. Add one above to
                        gate high-value bills, POs, or checks.
                      </td>
                    </tr>
                  ) : (
                    approvalRules.map((rule) => (
                      <tr key={rule.id} className="hover:bg-slate-800/30">
                        <td className="px-4 py-2.5 font-mono text-slate-300">
                          #{rule.step_order}
                        </td>
                        <td className="px-4 py-2.5 font-medium text-slate-100">
                          {rule.name}
                        </td>
                        <td className="px-4 py-2.5">
                          <span className="rounded bg-slate-800 border border-slate-700 px-2 py-0.5 text-[11px] font-mono text-slate-300">
                            {formatDocTypeLabel(rule.doc_type)}
                          </span>
                        </td>
                        <td className="px-4 py-2.5 text-right font-mono text-slate-200">
                          {formatCents(rule.threshold_cents)}
                        </td>
                        <td className="px-4 py-2.5">
                          <span className="rounded bg-sky-500/15 border border-sky-500/30 px-2 py-0.5 text-[11px] font-semibold text-sky-300">
                            {rule.required_role}
                          </span>
                        </td>
                        <td className="px-4 py-2.5">
                          <button
                            type="button"
                            onClick={() => void handleToggleRuleActive(rule)}
                            className={`rounded-full px-2 py-0.5 text-[11px] font-semibold border transition ${
                              rule.active
                                ? "border-emerald-500/30 bg-emerald-500/15 text-emerald-300 hover:bg-emerald-500/25"
                                : "border-slate-700 bg-slate-800 text-slate-400 hover:text-slate-200"
                            }`}
                          >
                            {rule.active ? "Active" : "Inactive"}
                          </button>
                        </td>
                        <td className="px-4 py-2.5 text-right">
                          <div className="inline-flex items-center gap-1.5">
                            <button
                              type="button"
                              onClick={() => handleEditRule(rule)}
                              className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-sky-300"
                              title="Edit rule"
                            >
                              <Edit3 className="h-3.5 w-3.5" />
                            </button>
                            {confirmDeleteRuleId === rule.id ? (
                              <div className="inline-flex items-center gap-1">
                                <button
                                  type="button"
                                  onClick={() => void handleDeleteRule(rule.id)}
                                  className="rounded bg-rose-600 px-1.5 py-0.5 text-[10px] font-semibold text-white hover:bg-rose-500"
                                >
                                  Delete
                                </button>
                                <button
                                  type="button"
                                  onClick={() => setConfirmDeleteRuleId(null)}
                                  className="rounded bg-slate-800 px-1.5 py-0.5 text-[10px] text-slate-300 hover:bg-slate-700"
                                >
                                  No
                                </button>
                              </div>
                            ) : (
                              <button
                                type="button"
                                onClick={() => setConfirmDeleteRuleId(rule.id)}
                                className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-rose-400"
                                title="Delete rule"
                              >
                                <Trash2 className="h-3.5 w-3.5" />
                              </button>
                            )}
                          </div>
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </div>

          {/* Approval Inbox */}
          <div className={`${cardCls} overflow-hidden`}>
            <div className="border-b border-slate-800 px-5 py-3 flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
              <div className="flex items-center gap-2">
                <h3 className="text-sm font-semibold text-slate-100">
                  Approval Inbox
                </h3>
                {loadingApprovals && (
                  <Loader2 className="h-3.5 w-3.5 animate-spin text-slate-400" />
                )}
              </div>
              <div className="flex flex-wrap gap-1 rounded-md border border-slate-800 bg-slate-950 p-1">
                {(
                  ["PENDING", "APPROVED", "REJECTED", "ALL"] as ApprovalInboxFilter[]
                ).map((f) => (
                  <button
                    key={f}
                    type="button"
                    onClick={() => setInboxFilter(f)}
                    className={`rounded px-2.5 py-1 text-[11px] font-semibold transition ${
                      inboxFilter === f
                        ? "bg-sky-600 text-white"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {f}
                  </button>
                ))}
              </div>
            </div>

            <div className="divide-y divide-slate-800">
              {approvalRequests.length === 0 ? (
                <div className="px-5 py-8 text-center text-xs text-slate-500">
                  No approval requests matching filter{" "}
                  <span className="font-semibold text-slate-300">
                    {inboxFilter}
                  </span>
                  .
                </div>
              ) : (
                approvalRequests.map((req) => {
                  const isBusy = decidingRequestId === req.id;
                  const noteValue = decisionNotes[req.id] ?? "";
                  return (
                    <div key={req.id} className="p-5 space-y-3">
                      <div className="flex flex-col gap-3 md:flex-row md:items-start md:justify-between">
                        <div className="space-y-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <StatusBadge status={req.status} />
                            <span className="rounded bg-slate-800 border border-slate-700 px-2 py-0.5 text-[11px] font-mono text-slate-300">
                              {formatDocTypeLabel(req.doc_type)}
                            </span>
                            <span className="font-mono text-sm font-semibold text-slate-100">
                              {req.doc_number || req.doc_id}
                            </span>
                            <span className="text-sm font-semibold text-emerald-300 font-mono">
                              {formatCents(req.amount_cents)}
                            </span>
                          </div>
                          <div className="text-xs text-slate-400 flex flex-wrap gap-x-3 gap-y-1">
                            {req.vendor_or_payee && (
                              <span>
                                Payee:{" "}
                                <span className="text-slate-200">
                                  {req.vendor_or_payee}
                                </span>
                              </span>
                            )}
                            <span>
                              Requested by:{" "}
                              <span className="text-slate-300">
                                {req.requested_by}
                              </span>
                            </span>
                            <span>{formatIsoShort(req.created_at)}</span>
                            {req.memo && (
                              <span className="italic text-slate-400">
                                &ldquo;{req.memo}&rdquo;
                              </span>
                            )}
                          </div>
                        </div>

                        <div className="flex flex-wrap items-center gap-2 text-xs">
                          <span className="rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1 font-mono text-slate-300">
                            Step {req.current_step} of {req.total_steps}
                          </span>
                          {req.matched_rule_name && (
                            <span className="rounded-md border border-slate-700 bg-slate-800/80 px-2.5 py-1 text-slate-300">
                              {req.matched_rule_name}
                            </span>
                          )}
                          {req.required_role && (
                            <span className="rounded-md border border-sky-500/30 bg-sky-500/15 px-2.5 py-1 font-semibold text-sky-300">
                              Role: {req.required_role}
                            </span>
                          )}
                        </div>
                      </div>

                      {/* Step progress pills */}
                      {req.steps.length > 0 && (
                        <div className="flex flex-wrap gap-2">
                          {req.steps.map((st) => {
                            const isCurrent =
                              req.status === "PENDING" &&
                              st.step_number === req.current_step;
                            return (
                              <div
                                key={`${req.id}-step-${st.step_number}`}
                                className={`rounded-md border px-2.5 py-1.5 text-[11px] ${
                                  st.status === "APPROVED"
                                    ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-200"
                                    : st.status === "REJECTED"
                                      ? "border-rose-500/30 bg-rose-500/10 text-rose-200"
                                      : isCurrent
                                        ? "border-amber-500/40 bg-amber-500/10 text-amber-200"
                                        : "border-slate-800 bg-slate-950 text-slate-500"
                                }`}
                              >
                                <span className="font-semibold">
                                  Step {st.step_number}: {st.required_role}
                                </span>{" "}
                                · {st.status}
                                {st.decided_by ? ` (${st.decided_by})` : ""}
                                {st.decision_note ? ` — "${st.decision_note}"` : ""}
                              </div>
                            );
                          })}
                        </div>
                      )}

                      {/* Decision controls for PENDING */}
                      {req.status === "PENDING" ? (
                        <div className="flex flex-col gap-2 sm:flex-row sm:items-center pt-1">
                          <input
                            type="text"
                            value={noteValue}
                            onChange={(e) =>
                              setDecisionNotes((prev) => ({
                                ...prev,
                                [req.id]: e.target.value,
                              }))
                            }
                            placeholder="Optional decision note…"
                            className={`${inputCls} sm:max-w-md`}
                          />
                          <div className="flex items-center gap-2">
                            <button
                              type="button"
                              onClick={() =>
                                void handleDecideApproval(req.id, true)
                              }
                              disabled={isBusy}
                              className="inline-flex items-center gap-1.5 rounded-md bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-emerald-500 disabled:opacity-50"
                            >
                              {isBusy ? (
                                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                              ) : (
                                <Check className="h-3.5 w-3.5" />
                              )}
                              Approve
                            </button>
                            <button
                              type="button"
                              onClick={() =>
                                void handleDecideApproval(req.id, false)
                              }
                              disabled={isBusy}
                              className="inline-flex items-center gap-1.5 rounded-md bg-rose-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-rose-500 disabled:opacity-50"
                            >
                              <XCircle className="h-3.5 w-3.5" />
                              Reject
                            </button>
                          </div>
                        </div>
                      ) : (
                        req.decided_by && (
                          <div className="text-[11px] text-slate-400">
                            Final decision by{" "}
                            <span className="text-slate-200 font-medium">
                              {req.decided_by}
                            </span>{" "}
                            on {formatIsoShort(req.decided_at)}
                            {req.decision_note ? ` — "${req.decision_note}"` : ""}
                          </div>
                        )
                      )}
                    </div>
                  );
                })
              )}
            </div>
          </div>
        </div>
      )}

      {/* ===================================================================== */}
      {/* TAB 3: CUSTOM FIELDS & REPORTING                                      */}
      {/* ===================================================================== */}
      {activeTab === "custom-fields" && (
        <div className="space-y-5">
          {/* Definitions Designer */}
          <div className="grid grid-cols-1 gap-5 xl:grid-cols-3">
            <form
              onSubmit={(e) => void handleSaveCfDef(e)}
              className={`${cardCls} p-5 space-y-3`}
            >
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-semibold text-slate-100">
                  {editingCfId
                    ? "Edit Custom Field"
                    : "New Field Definition"}
                </h2>
                {editingCfId && (
                  <button
                    type="button"
                    onClick={resetCfForm}
                    className="text-xs text-slate-400 hover:text-slate-200"
                  >
                    Cancel edit
                  </button>
                )}
              </div>

              <div className="space-y-2.5">
                <div>
                  <label className={labelCls}>Display Name</label>
                  <input
                    type="text"
                    value={cfName}
                    onChange={(e) => setCfName(e.target.value)}
                    placeholder="e.g. Sales Region"
                    className={inputCls}
                    required
                  />
                </div>
                <div>
                  <label className={labelCls}>Field Key (optional)</label>
                  <input
                    type="text"
                    value={cfKey}
                    onChange={(e) => setCfKey(e.target.value)}
                    placeholder={slugifyPreview(cfName) || "sales_region"}
                    className={`${inputCls} font-mono`}
                  />
                </div>
                <div className="grid grid-cols-2 gap-2.5">
                  <div>
                    <label className={labelCls}>Data Type</label>
                    <select
                      value={cfDataType}
                      onChange={(e) =>
                        setCfDataType(e.target.value as CfDataType)
                      }
                      className={selectCls}
                    >
                      {CF_DATA_TYPES.map((dt) => (
                        <option key={dt.value} value={dt.value}>
                          {dt.label}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Applies To</label>
                    <select
                      value={cfAppliesTo}
                      onChange={(e) =>
                        setCfAppliesTo(e.target.value as CfAppliesTo)
                      }
                      className={selectCls}
                    >
                      {CF_APPLIES_TO_OPTIONS.map((opt) => (
                        <option key={opt.value} value={opt.value}>
                          {opt.label}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>

                {cfDataType === "DROPDOWN" && (
                  <div>
                    <label className={labelCls}>
                      Dropdown Options (comma-separated)
                    </label>
                    <input
                      type="text"
                      value={cfDropdownCsv}
                      onChange={(e) => setCfDropdownCsv(e.target.value)}
                      placeholder="North, South, East, West"
                      className={inputCls}
                    />
                  </div>
                )}

                <div className="grid grid-cols-2 gap-2.5 items-end">
                  <div>
                    <label className={labelCls}>Sort Order</label>
                    <input
                      type="number"
                      value={cfSortOrder}
                      onChange={(e) => setCfSortOrder(e.target.value)}
                      className={inputCls}
                    />
                  </div>
                  <div className="flex items-center gap-4 pb-1.5">
                    <label className="inline-flex items-center gap-1.5 text-xs text-slate-300 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={cfIsRequired}
                        onChange={(e) => setCfIsRequired(e.target.checked)}
                        className="h-3.5 w-3.5 rounded border-slate-600 bg-slate-900 text-sky-500"
                      />
                      Required
                    </label>
                    <label className="inline-flex items-center gap-1.5 text-xs text-slate-300 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={cfActive}
                        onChange={(e) => setCfActive(e.target.checked)}
                        className="h-3.5 w-3.5 rounded border-slate-600 bg-slate-900 text-sky-500"
                      />
                      Active
                    </label>
                  </div>
                </div>
              </div>

              <button
                type="submit"
                disabled={savingCfDef}
                className={`${primaryBtnCls} w-full justify-center`}
              >
                {savingCfDef ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : editingCfId ? (
                  <Save className="h-3.5 w-3.5" />
                ) : (
                  <Plus className="h-3.5 w-3.5" />
                )}
                {editingCfId ? "Update Field Definition" : "Create Custom Field"}
              </button>
            </form>

            {/* Definitions List */}
            <div className={`${cardCls} overflow-hidden xl:col-span-2 flex flex-col`}>
              <div className="border-b border-slate-800 px-5 py-3 flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                <div className="flex items-center gap-2">
                  <h3 className="text-sm font-semibold text-slate-100">
                    Field Definitions ({filteredCfDefinitions.length})
                  </h3>
                  {loadingCfDefs && (
                    <Loader2 className="h-3.5 w-3.5 animate-spin text-slate-400" />
                  )}
                </div>
                <select
                  value={cfFilterAppliesTo}
                  onChange={(e) => setCfFilterAppliesTo(e.target.value)}
                  className="rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1 text-xs text-slate-200 focus:border-sky-500 focus:outline-none"
                >
                  <option value="ALL_DEFS">Filter: All Entities</option>
                  {CF_APPLIES_TO_OPTIONS.map((opt) => (
                    <option key={opt.value} value={opt.value}>
                      {opt.label}
                    </option>
                  ))}
                </select>
              </div>

              <div className="overflow-x-auto flex-1">
                <table className="w-full text-left text-xs">
                  <thead className="bg-slate-950/70 text-slate-400">
                    <tr>
                      <th className="px-4 py-2.5 font-medium">Name / Key</th>
                      <th className="px-4 py-2.5 font-medium">Type</th>
                      <th className="px-4 py-2.5 font-medium">Applies To</th>
                      <th className="px-4 py-2.5 font-medium">Flags</th>
                      <th className="px-4 py-2.5 text-right font-medium">
                        Actions
                      </th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/80">
                    {filteredCfDefinitions.length === 0 ? (
                      <tr>
                        <td
                          colSpan={5}
                          className="px-4 py-8 text-center text-slate-500"
                        >
                          No custom field definitions yet. Create one on the
                          left to start tagging records.
                        </td>
                      </tr>
                    ) : (
                      filteredCfDefinitions.map((def) => (
                        <tr key={def.id} className="hover:bg-slate-800/30">
                          <td className="px-4 py-2.5">
                            <div className="font-medium text-slate-100">
                              {def.name}
                            </div>
                            <div className="font-mono text-[11px] text-slate-500">
                              {def.field_key}
                              {def.data_type === "DROPDOWN" &&
                                def.dropdown_options.length > 0 && (
                                  <span className="ml-2 text-slate-400">
                                    [{def.dropdown_options.join(", ")}]
                                  </span>
                                )}
                            </div>
                          </td>
                          <td className="px-4 py-2.5">
                            <span className="rounded border border-slate-700 bg-slate-800 px-2 py-0.5 text-[11px] font-mono text-sky-300">
                              {def.data_type}
                            </span>
                          </td>
                          <td className="px-4 py-2.5 text-slate-300">
                            {formatEntityTypeLabel(def.applies_to)}
                          </td>
                          <td className="px-4 py-2.5">
                            <div className="flex flex-wrap gap-1">
                              {def.is_required && (
                                <span className="rounded bg-amber-500/15 border border-amber-500/30 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300">
                                  REQ
                                </span>
                              )}
                              <span
                                className={`rounded px-1.5 py-0.5 text-[10px] font-semibold border ${
                                  def.active
                                    ? "bg-emerald-500/15 border-emerald-500/30 text-emerald-300"
                                    : "bg-slate-800 border-slate-700 text-slate-400"
                                }`}
                              >
                                {def.active ? "Active" : "Inactive"}
                              </span>
                            </div>
                          </td>
                          <td className="px-4 py-2.5 text-right">
                            <div className="inline-flex items-center gap-1">
                              <button
                                type="button"
                                onClick={() => void handleRunCfReport(def.id)}
                                className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-emerald-300"
                                title="Run grouped report"
                              >
                                <BarChart3 className="h-3.5 w-3.5" />
                              </button>
                              <button
                                type="button"
                                onClick={() => handleEditCfDef(def)}
                                className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-sky-300"
                                title="Edit definition"
                              >
                                <Edit3 className="h-3.5 w-3.5" />
                              </button>
                              {confirmDeleteCfId === def.id ? (
                                <div className="inline-flex items-center gap-1">
                                  <button
                                    type="button"
                                    onClick={() =>
                                      void handleDeleteCfDef(def.id)
                                    }
                                    className="rounded bg-rose-600 px-1.5 py-0.5 text-[10px] font-semibold text-white hover:bg-rose-500"
                                  >
                                    Delete
                                  </button>
                                  <button
                                    type="button"
                                    onClick={() => setConfirmDeleteCfId(null)}
                                    className="rounded bg-slate-800 px-1.5 py-0.5 text-[10px] text-slate-300 hover:bg-slate-700"
                                  >
                                    No
                                  </button>
                                </div>
                              ) : (
                                <button
                                  type="button"
                                  onClick={() => setConfirmDeleteCfId(def.id)}
                                  className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-rose-400"
                                  title="Delete definition"
                                >
                                  <Trash2 className="h-3.5 w-3.5" />
                                </button>
                              )}
                            </div>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </div>

          {/* Entity Value Editor */}
          <form
            onSubmit={(e) => void handleSaveCfValues(e)}
            className={`${cardCls} p-5 space-y-4`}
          >
            <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
              <div>
                <h3 className="text-sm font-semibold text-slate-100">
                  Entity Custom Field Value Editor
                </h3>
                <p className="text-xs text-slate-400">
                  Pick any entity record to inspect and update its custom field
                  values.
                </p>
              </div>
              <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 sm:w-[460px]">
                <div>
                  <label className={labelCls}>Entity Type</label>
                  <select
                    value={valEntityType}
                    onChange={(e) => {
                      setValEntityType(e.target.value as CfEditableEntityType);
                      setValEntityId("");
                    }}
                    className={selectCls}
                  >
                    {CF_ENTITY_TYPE_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {opt.label}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className={labelCls}>Record</label>
                  <select
                    value={valEntityId}
                    onChange={(e) => setValEntityId(e.target.value)}
                    className={selectCls}
                  >
                    <option value="">
                      Select {formatEntityTypeLabel(valEntityType).toLowerCase()}…
                    </option>
                    {valEntityOptions.map((opt) => (
                      <option key={opt.id} value={opt.id}>
                        {opt.label}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
            </div>

            {!valEntityId ? (
              <div className="rounded-lg border border-dashed border-slate-800 bg-slate-950/50 px-4 py-6 text-center text-xs text-slate-500">
                Select a record above to edit its custom field values.
              </div>
            ) : loadingCfValues ? (
              <div className="flex items-center justify-center gap-2 py-6 text-xs text-slate-400">
                <Loader2 className="h-4 w-4 animate-spin" />
                Loading custom field values…
              </div>
            ) : cfValues.length === 0 ? (
              <div className="rounded-lg border border-dashed border-slate-800 bg-slate-950/50 px-4 py-6 text-center text-xs text-slate-500">
                No active custom field definitions apply to{" "}
                <span className="font-semibold text-slate-300">
                  {formatEntityTypeLabel(valEntityType)}
                </span>
                .
              </div>
            ) : (
              <div className="space-y-4">
                <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
                  {cfValues.map((entry) => {
                    const draft = cfDraftValues[entry.definition_id] ?? "";
                    const setDraft = (val: string) =>
                      setCfDraftValues((prev) => ({
                        ...prev,
                        [entry.definition_id]: val,
                      }));
                    return (
                      <div
                        key={entry.definition_id}
                        className="rounded-lg border border-slate-800 bg-slate-950/60 p-3"
                      >
                        <label className="mb-1.5 flex items-center justify-between text-xs font-medium text-slate-300">
                          <span>
                            {entry.name}
                            {entry.is_required && (
                              <span className="ml-1 text-amber-400">*</span>
                            )}
                          </span>
                          <span className="font-mono text-[10px] text-slate-500">
                            {entry.data_type}
                          </span>
                        </label>

                        {entry.data_type === "DROPDOWN" ? (
                          <select
                            value={draft}
                            onChange={(e) => setDraft(e.target.value)}
                            className={selectCls}
                          >
                            <option value="">— Select —</option>
                            {entry.dropdown_options.map((opt) => (
                              <option key={opt} value={opt}>
                                {opt}
                              </option>
                            ))}
                          </select>
                        ) : entry.data_type === "BOOLEAN" ? (
                          <select
                            value={draft}
                            onChange={(e) => setDraft(e.target.value)}
                            className={selectCls}
                          >
                            <option value="">— Unset —</option>
                            <option value="true">Yes (true)</option>
                            <option value="false">No (false)</option>
                          </select>
                        ) : entry.data_type === "DATE" ? (
                          <input
                            type="date"
                            value={draft}
                            onChange={(e) => setDraft(e.target.value)}
                            className={inputCls}
                          />
                        ) : entry.data_type === "NUMBER" ? (
                          <input
                            type="number"
                            step="any"
                            value={draft}
                            onChange={(e) => setDraft(e.target.value)}
                            placeholder="0"
                            className={inputCls}
                          />
                        ) : (
                          <input
                            type="text"
                            value={draft}
                            onChange={(e) => setDraft(e.target.value)}
                            placeholder={`Enter ${entry.name.toLowerCase()}…`}
                            className={inputCls}
                          />
                        )}
                      </div>
                    );
                  })}
                </div>
                <div className="flex justify-end">
                  <button
                    type="submit"
                    disabled={savingCfValues}
                    className={primaryBtnCls}
                  >
                    {savingCfValues ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Save className="h-3.5 w-3.5" />
                    )}
                    Save Custom Field Values
                  </button>
                </div>
              </div>
            )}
          </form>

          {/* Grouped Custom Field Report */}
          <div className={`${cardCls} overflow-hidden`}>
            <div className="border-b border-slate-800 px-5 py-3.5 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
              <div>
                <h3 className="text-sm font-semibold text-slate-100">
                  Grouped Custom Field Report
                </h3>
                <p className="text-xs text-slate-400">
                  Aggregate entity counts and dollar totals grouped by custom
                  field value.
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <select
                  value={reportDefId}
                  onChange={(e) => setReportDefId(e.target.value)}
                  className="rounded-md border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs text-slate-100 focus:border-sky-500 focus:outline-none min-w-[220px]"
                >
                  <option value="">Select field definition…</option>
                  {cfDefinitions.map((def) => (
                    <option key={def.id} value={def.id}>
                      {def.name} ({formatEntityTypeLabel(def.applies_to)} ·{" "}
                      {def.data_type})
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  onClick={() => void handleRunCfReport()}
                  disabled={!reportDefId || loadingReport}
                  className={primaryBtnCls}
                >
                  {loadingReport ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Play className="h-3.5 w-3.5" />
                  )}
                  Run Report
                </button>
              </div>
            </div>

            {!cfReport ? (
              <div className="px-5 py-8 text-center text-xs text-slate-500">
                Choose a custom field definition and click{" "}
                <strong className="text-slate-300">Run Report</strong> to view
                grouped counts, dollar totals, and entity drill-downs.
              </div>
            ) : (
              <div className="p-5 space-y-4">
                {/* Report KPI strip */}
                <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
                  <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3">
                    <div className="text-[11px] text-slate-400">Field</div>
                    <div className="mt-0.5 text-sm font-semibold text-slate-100 truncate">
                      {cfReport.definition.name}
                    </div>
                  </div>
                  <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3">
                    <div className="text-[11px] text-slate-400">Groups</div>
                    <div className="mt-0.5 font-mono text-sm font-semibold text-sky-300">
                      {cfReport.groups.length}
                    </div>
                  </div>
                  <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3">
                    <div className="text-[11px] text-slate-400">
                      Total Entities
                    </div>
                    <div className="mt-0.5 font-mono text-sm font-semibold text-slate-100">
                      {cfReport.total_entities}
                    </div>
                  </div>
                  <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3">
                    <div className="text-[11px] text-slate-400">
                      Grand Total
                    </div>
                    <div className="mt-0.5 font-mono text-sm font-semibold text-emerald-300">
                      {formatCents(cfReport.grand_total_cents)}
                    </div>
                  </div>
                </div>

                {cfReport.groups.length > 0 && (
                  <div className="flex justify-end gap-2">
                    <button
                      type="button"
                      onClick={() => setAllGroupsExpanded(true)}
                      className={secondaryBtnCls}
                    >
                      Expand All
                    </button>
                    <button
                      type="button"
                      onClick={() => setAllGroupsExpanded(false)}
                      className={secondaryBtnCls}
                    >
                      Collapse All
                    </button>
                  </div>
                )}

                <div className="overflow-x-auto rounded-lg border border-slate-800">
                  <table className="w-full text-left text-xs">
                    <thead className="bg-slate-950/80 text-slate-400">
                      <tr>
                        <th className="px-4 py-2.5 font-medium">
                          Field Value Group
                        </th>
                        <th className="px-4 py-2.5 text-right font-medium">
                          Entities
                        </th>
                        <th className="px-4 py-2.5 w-36 font-medium">Share</th>
                        <th className="px-4 py-2.5 text-right font-medium">
                          Total Amount
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/80">
                      {cfReport.groups.length === 0 ? (
                        <tr>
                          <td
                            colSpan={4}
                            className="px-4 py-6 text-center text-slate-500"
                          >
                            No tagged entities found for this custom field yet.
                          </td>
                        </tr>
                      ) : (
                        cfReport.groups.map((grp) => {
                          const isOpen = !!expandedGroups[grp.value];
                          const pct =
                            cfReport.total_entities > 0
                              ? Math.round(
                                  (grp.entity_count / cfReport.total_entities) *
                                    100
                                )
                              : 0;
                          return (
                            <React.Fragment key={grp.value || "__empty__"}>
                              <tr
                                onClick={() => toggleGroupExpand(grp.value)}
                                className="cursor-pointer bg-slate-900/60 hover:bg-slate-800/50 transition"
                              >
                                <td className="px-4 py-2.5 font-medium text-slate-100">
                                  <div className="inline-flex items-center gap-2">
                                    {isOpen ? (
                                      <ChevronDown className="h-3.5 w-3.5 text-sky-400" />
                                    ) : (
                                      <ChevronRight className="h-3.5 w-3.5 text-slate-500" />
                                    )}
                                    <span>
                                      {grp.value ? (
                                        grp.value
                                      ) : (
                                        <span className="italic text-slate-400">
                                          (Unset)
                                        </span>
                                      )}
                                    </span>
                                  </div>
                                </td>
                                <td className="px-4 py-2.5 text-right font-mono text-slate-200">
                                  {grp.entity_count}
                                </td>
                                <td className="px-4 py-2.5">
                                  <div className="flex items-center gap-2">
                                    <div className="h-1.5 flex-1 rounded-full bg-slate-800 overflow-hidden">
                                      <div
                                        className="h-full rounded-full bg-sky-500"
                                        style={{ width: `${pct}%` }}
                                      />
                                    </div>
                                    <span className="w-8 text-right font-mono text-[10px] text-slate-400">
                                      {pct}%
                                    </span>
                                  </div>
                                </td>
                                <td className="px-4 py-2.5 text-right font-mono font-semibold text-emerald-300">
                                  {formatCents(grp.total_amount_cents)}
                                </td>
                              </tr>
                              {isOpen &&
                                grp.entities.map((ent) => (
                                  <tr
                                    key={`${grp.value}-${ent.entity_type}-${ent.entity_id}`}
                                    className="bg-slate-950/70"
                                  >
                                    <td
                                      colSpan={2}
                                      className="pl-10 pr-4 py-2 text-slate-300"
                                    >
                                      <span className="mr-2 rounded border border-slate-800 bg-slate-900 px-1.5 py-0.5 font-mono text-[10px] text-slate-400">
                                        {ent.entity_type}
                                      </span>
                                      <span>{ent.entity_label}</span>
                                    </td>
                                    <td className="px-4 py-2 font-mono text-[10px] text-slate-500 truncate max-w-[160px]">
                                      {ent.entity_id}
                                    </td>
                                    <td className="px-4 py-2 text-right font-mono text-slate-300">
                                      {formatCents(ent.amount_cents)}
                                    </td>
                                  </tr>
                                ))}
                            </React.Fragment>
                          );
                        })
                      )}
                    </tbody>
                  </table>
                </div>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
};
