import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertCircle,
  AlertTriangle,
  BarChart3,
  Briefcase,
  Building2,
  CalendarClock,
  CheckCircle2,
  CreditCard,
  DollarSign,
  FilePlus2,
  FileSpreadsheet,
  FileText,
  Layers,
  Percent,
  Plus,
  Printer,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  Wallet,
  X,
} from "lucide-react";
import { ledgerApi } from "../lib/api";
import {
  AccountWithBalance,
  AmortizationBatchPostResult,
  AmortizationPeriodPreview,
  AmortizationScheduleRecord,
  BatchInvoiceTemplateLine,
  BatchInvoicingResult,
  BillableExpenseItem,
  BouncedCheckNsfRecord,
  CatalogItem,
  ConsolidatedEliminationInput,
  ConsolidatedFinancialReport,
  CreditCardTxnRecord,
  Customer,
  CustomerPayment,
  CustomerRetainerRecord,
  Invoice,
  JobChangeOrderRecord,
  JobWipReport,
  ReconcileCreditCardResult,
  RetainerActivityStatement,
  Vendor,
  VendorComplianceCert,
  centsToInputString,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";

export interface AccountingWorkflowsAndJobsViewProps {
  accounts: AccountWithBalance[];
  onDataChanged: () => Promise<void>;
}

type SubTabId =
  | "CREDIT_CARDS"
  | "NSF_CHECKS"
  | "AMORTIZATION"
  | "BATCH_INVOICING"
  | "CONSOLIDATED"
  | "RETAINERS"
  | "JOB_WIP"
  | "BILLABLE_MARKUP"
  | "SUBCONTRACTOR_COI";

type BannerState = {
  kind: "success" | "error" | "info";
  text: string;
} | null;

const AREA_1_TABS: Array<{
  id: SubTabId;
  label: string;
  icon: React.FC<{ className?: string }>;
  accent: string;
}> = [
  { id: "CREDIT_CARDS", label: "Credit Cards", icon: CreditCard, accent: "text-sky-400" },
  { id: "NSF_CHECKS", label: "NSF Bounced Check", icon: RotateCcw, accent: "text-rose-400" },
  { id: "AMORTIZATION", label: "Amortization & Depr.", icon: CalendarClock, accent: "text-amber-400" },
  { id: "BATCH_INVOICING", label: "Batch Invoicing", icon: FileSpreadsheet, accent: "text-emerald-400" },
  { id: "CONSOLIDATED", label: "Consolidated Reports", icon: Building2, accent: "text-sky-400" },
];

const AREA_2_TABS: Array<{
  id: SubTabId;
  label: string;
  icon: React.FC<{ className?: string }>;
  accent: string;
}> = [
  { id: "RETAINERS", label: "Customer Retainers", icon: Wallet, accent: "text-emerald-400" },
  { id: "JOB_WIP", label: "Job WIP & COs", icon: Briefcase, accent: "text-sky-400" },
  { id: "BILLABLE_MARKUP", label: "Billable Markup", icon: Percent, accent: "text-amber-400" },
  { id: "SUBCONTRACTOR_COI", label: "Subcontractor COI", icon: ShieldCheck, accent: "text-rose-400" },
];

const CERT_TYPES = [
  { value: "GENERAL_LIABILITY", label: "General Liability" },
  { value: "WORKERS_COMP", label: "Workers' Comp" },
  { value: "LICENSE", label: "Contractor License" },
  { value: "AUTO", label: "Commercial Auto" },
  { value: "UMBRELLA", label: "Umbrella / Excess" },
] as const;

const TERMS_OPTIONS = ["Due on Receipt", "Net 15", "Net 30", "Net 45", "Net 60"] as const;

const inputCls =
  "w-full rounded-lg border border-slate-800 bg-slate-900 px-2.5 py-1.5 text-xs text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none";

const selectCls =
  "w-full rounded-lg border border-slate-800 bg-slate-900 px-2.5 py-1.5 text-xs text-slate-100 focus:border-sky-500 focus:outline-none";

const labelCls = "block text-[11px] font-medium text-slate-400 mb-1";

const cardCls = "rounded-xl border border-slate-800 bg-slate-900/70 p-4";

const btnPrimaryCls =
  "inline-flex items-center justify-center gap-1.5 rounded-lg bg-sky-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-sky-500 disabled:cursor-not-allowed disabled:opacity-50 transition-colors";

const btnEmeraldCls =
  "inline-flex items-center justify-center gap-1.5 rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-emerald-500 disabled:cursor-not-allowed disabled:opacity-50 transition-colors";

const btnAmberCls =
  "inline-flex items-center justify-center gap-1.5 rounded-lg bg-amber-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:cursor-not-allowed disabled:opacity-50 transition-colors";

const btnSecondaryCls =
  "inline-flex items-center justify-center gap-1.5 rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-700 disabled:cursor-not-allowed disabled:opacity-50 transition-colors";

const btnDangerGhostCls =
  "inline-flex items-center justify-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium text-rose-400 hover:bg-rose-500/15 transition-colors";

function getErrorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  return String(err);
}

function addDaysIso(dateStr: string, days: number): string {
  const parts = dateStr.split("-").map(Number);
  if (parts.length !== 3 || parts.some(Number.isNaN)) return todayIsoDate();
  const d = new Date(Date.UTC(parts[0], parts[1] - 1, parts[2] + days));
  return d.toISOString().slice(0, 10);
}

function yearStartIso(): string {
  return `${todayIsoDate().slice(0, 4)}-01-01`;
}

function certBadgeClasses(status: string): string {
  switch (status.toUpperCase()) {
    case "EXPIRED":
      return "border-rose-500/40 bg-rose-500/15 text-rose-300";
    case "EXPIRING_SOON":
      return "border-amber-500/40 bg-amber-500/15 text-amber-300";
    case "VALID":
      return "border-emerald-500/40 bg-emerald-500/15 text-emerald-300";
    default:
      return "border-slate-700 bg-slate-800 text-slate-300";
  }
}

function certTypeLabel(certType: string): string {
  return CERT_TYPES.find((c) => c.value === certType)?.label ?? certType;
}

function wipBillingBadgeClasses(status: string): string {
  switch (status.toUpperCase()) {
    case "OVERBILLED":
      return "border-amber-500/40 bg-amber-500/15 text-amber-300";
    case "UNDERBILLED":
      return "border-sky-500/40 bg-sky-500/15 text-sky-300";
    case "ON_TRACK":
      return "border-emerald-500/40 bg-emerald-500/15 text-emerald-300";
    default:
      return "border-slate-700 bg-slate-800 text-slate-300";
  }
}

function coStatusBadgeClasses(status: string): string {
  switch (status.toUpperCase()) {
    case "APPROVED":
      return "border-emerald-500/40 bg-emerald-500/15 text-emerald-300";
    case "PENDING":
      return "border-amber-500/40 bg-amber-500/15 text-amber-300";
    case "REJECTED":
      return "border-rose-500/40 bg-rose-500/15 text-rose-300";
    default:
      return "border-slate-700 bg-slate-800 text-slate-300";
  }
}

function findAccountId(
  accounts: AccountWithBalance[],
  pred: (a: AccountWithBalance) => boolean
): string {
  return accounts.find(pred)?.account.id ?? accounts[0]?.account.id ?? "";
}

const KpiCard: React.FC<{
  label: string;
  value: string;
  sub?: string;
  tone?: "default" | "emerald" | "sky" | "amber" | "rose";
}> = ({ label, value, sub, tone = "default" }) => {
  const valueTone =
    tone === "emerald"
      ? "text-emerald-300"
      : tone === "sky"
        ? "text-sky-300"
        : tone === "amber"
          ? "text-amber-300"
          : tone === "rose"
            ? "text-rose-300"
            : "text-slate-100";
  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-3">
      <div className="text-[11px] font-medium text-slate-400">{label}</div>
      <div className={`mt-1 text-base font-semibold tabular-nums ${valueTone}`}>
        {value}
      </div>
      {sub ? <div className="mt-0.5 text-[11px] text-slate-500">{sub}</div> : null}
    </div>
  );
};

interface TemplateLineDraft {
  key: string;
  item_id: string;
  item_name: string;
  description: string;
  quantity: string;
  unit_price: string;
  income_account_id: string;
  class_name: string;
  is_taxable: boolean;
}

interface EliminationDraft {
  key: string;
  account_code: string;
  description: string;
  amount: string;
}

export const AccountingWorkflowsAndJobsView: React.FC<
  AccountingWorkflowsAndJobsViewProps
> = ({ accounts, onDataChanged }) => {
  const [activeTab, setActiveTab] = useState<SubTabId>("CREDIT_CARDS");
  const [banner, setBanner] = useState<BannerState>(null);
  const [busy, setBusy] = useState(false);

  // Reference datasets
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [vendors, setVendors] = useState<Vendor[]>([]);
  const [items, setItems] = useState<CatalogItem[]>([]);
  const [invoices, setInvoices] = useState<Invoice[]>([]);
  const [payments, setPayments] = useState<CustomerPayment[]>([]);

  // Account subsets
  const creditCardAccounts = useMemo(() => {
    const cc = accounts.filter((a) => a.account.account_subtype === "CreditCard");
    return cc.length > 0
      ? cc
      : accounts.filter((a) => a.account.account_type === "Liability");
  }, [accounts]);

  const bankAccounts = useMemo(
    () => accounts.filter((a) => a.account.account_subtype === "Bank"),
    [accounts]
  );

  const arAccounts = useMemo(
    () => accounts.filter((a) => a.account.account_subtype === "AccountsReceivable"),
    [accounts]
  );

  const expenseAccounts = useMemo(
    () => accounts.filter((a) => a.account.account_type === "Expense"),
    [accounts]
  );

  const incomeAccounts = useMemo(
    () => accounts.filter((a) => a.account.account_type === "Revenue"),
    [accounts]
  );

  const liabilityAccounts = useMemo(
    () => accounts.filter((a) => a.account.account_type === "Liability"),
    [accounts]
  );

  const accountOptions = useCallback(
    (list: AccountWithBalance[]) =>
      (list.length > 0 ? list : accounts).map((a) => (
        <option key={a.account.id} value={a.account.id}>
          {a.account.code} — {a.account.name}
        </option>
      )),
    [accounts]
  );

  const notify = useCallback((kind: "success" | "error" | "info", text: string) => {
    setBanner({ kind, text });
  }, []);

  const loadReferenceData = useCallback(async () => {
    try {
      const [c, v, it, inv, pay] = await Promise.all([
        ledgerApi.listCustomers(),
        ledgerApi.listVendors(),
        ledgerApi.listItems(),
        ledgerApi.listInvoices(),
        ledgerApi.listCustomerPayments(false),
      ]);
      setCustomers(c);
      setVendors(v);
      setItems(it);
      setInvoices(inv);
      setPayments(pay);
    } catch (err) {
      notify("error", `Failed to load reference data: ${getErrorMessage(err)}`);
    }
  }, [notify]);

  useEffect(() => {
    void loadReferenceData();
  }, [loadReferenceData]);

  // ── 1. Credit Cards state ──────────────────────────────────────────────────
  const [ccAccountId, setCcAccountId] = useState("");
  const [ccTxns, setCcTxns] = useState<CreditCardTxnRecord[]>([]);
  const [ccSelectedIds, setCcSelectedIds] = useState<string[]>([]);
  const [ccTxnType, setCcTxnType] = useState<"CHARGE" | "CREDIT">("CHARGE");
  const [ccDate, setCcDate] = useState(todayIsoDate());
  const [ccVendorId, setCcVendorId] = useState("");
  const [ccPayeeName, setCcPayeeName] = useState("");
  const [ccRefNo, setCcRefNo] = useState("");
  const [ccExpenseAccountId, setCcExpenseAccountId] = useState("");
  const [ccAmount, setCcAmount] = useState("");
  const [ccMemo, setCcMemo] = useState("");
  const [ccCustomerJobId, setCcCustomerJobId] = useState("");
  const [ccIsBillable, setCcIsBillable] = useState(false);
  const [ccMarkupPct, setCcMarkupPct] = useState("0");

  const [ccStmtDate, setCcStmtDate] = useState(todayIsoDate());
  const [ccStmtEndingBalance, setCcStmtEndingBalance] = useState("");
  const [ccPaymentAction, setCcPaymentAction] = useState<"WRITE_CHECK" | "ENTER_BILL" | "NONE">("WRITE_CHECK");
  const [ccPaymentAmount, setCcPaymentAmount] = useState("");
  const [ccBankAccountId, setCcBankAccountId] = useState("");
  const [ccBillVendorId, setCcBillVendorId] = useState("");
  const [ccPayDate, setCcPayDate] = useState(todayIsoDate());
  const [ccDueDate, setCcDueDate] = useState(addDaysIso(todayIsoDate(), 30));
  const [ccPayRefNo, setCcPayRefNo] = useState("");
  const [ccPayMemo, setCcPayMemo] = useState("");
  const [ccLastReconcile, setCcLastReconcile] = useState<ReconcileCreditCardResult | null>(null);

  useEffect(() => {
    if (!ccAccountId && creditCardAccounts.length > 0) {
      setCcAccountId(creditCardAccounts[0].account.id);
    }
    if (!ccExpenseAccountId) {
      setCcExpenseAccountId(
        findAccountId(accounts, (a) => a.account.account_type === "Expense")
      );
    }
    if (!ccBankAccountId) {
      setCcBankAccountId(
        findAccountId(accounts, (a) => a.account.account_subtype === "Bank")
      );
    }
  }, [accounts, ccAccountId, ccBankAccountId, ccExpenseAccountId, creditCardAccounts]);

  const loadCreditCardTxns = useCallback(async () => {
    try {
      const rows = await ledgerApi.listCreditCardTxns(ccAccountId || null, 200);
      setCcTxns(rows);
      setCcSelectedIds((prev) =>
        prev.filter((id) => rows.some((r) => r.id === id && !r.reconciled))
      );
    } catch (err) {
      notify("error", `Failed to load credit card register: ${getErrorMessage(err)}`);
    }
  }, [ccAccountId, notify]);

  useEffect(() => {
    if (activeTab === "CREDIT_CARDS") {
      void loadCreditCardTxns();
    }
  }, [activeTab, loadCreditCardTxns]);

  const ccSelectedNetCents = useMemo(() => {
    const selectedSet = new Set(ccSelectedIds);
    return ccTxns
      .filter((t) => selectedSet.has(t.id))
      .reduce(
        (sum, t) => sum + (t.txn_type === "CREDIT" ? -t.amount_cents : t.amount_cents),
        0
      );
  }, [ccSelectedIds, ccTxns]);

  const handleRecordCcTxn = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!ccAccountId || !ccExpenseAccountId) {
      notify("error", "Select both a Credit Card account and an Expense/Offset account.");
      return;
    }
    const amountCents = parseDollarsToCents(ccAmount);
    if (amountCents <= 0) {
      notify("error", "Enter a positive transaction amount.");
      return;
    }
    setBusy(true);
    try {
      await ledgerApi.recordCreditCardTxn({
        card_account_id: ccAccountId,
        txn_type: ccTxnType,
        txn_date: ccDate,
        vendor_id: ccVendorId || null,
        payee_name: ccPayeeName.trim(),
        ref_no: ccRefNo.trim(),
        expense_account_id: ccExpenseAccountId,
        amount_cents: amountCents,
        memo: ccMemo.trim(),
        customer_job_id: ccCustomerJobId || null,
        is_billable: ccIsBillable,
        markup_pct: Number.parseFloat(ccMarkupPct) || 0,
      });
      setCcAmount("");
      setCcRefNo("");
      setCcMemo("");
      setCcPayeeName("");
      notify("success", `Recorded credit card ${ccTxnType.toLowerCase()}.`);
      await Promise.all([loadCreditCardTxns(), onDataChanged()]);
    } catch (err) {
      notify("error", `Failed to record credit card transaction: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleReconcileCc = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!ccAccountId) {
      notify("error", "Select a credit card account to reconcile.");
      return;
    }
    const payCents =
      ccPaymentAction === "NONE" ? 0 : parseDollarsToCents(ccPaymentAmount);
    if (ccPaymentAction !== "NONE" && payCents <= 0) {
      notify("error", "Enter a positive payment amount or switch payment action to None.");
      return;
    }
    if (ccPaymentAction === "WRITE_CHECK" && !ccBankAccountId) {
      notify("error", "Select a bank account for Write Check.");
      return;
    }
    if (ccPaymentAction === "ENTER_BILL" && !ccBillVendorId) {
      notify("error", "Select a vendor for Enter Bill.");
      return;
    }
    setBusy(true);
    try {
      const res = await ledgerApi.reconcileCreditCardAndPay({
        card_account_id: ccAccountId,
        statement_date: ccStmtDate,
        statement_ending_balance_cents: parseDollarsToCents(ccStmtEndingBalance),
        txn_ids: ccSelectedIds,
        payment_action: ccPaymentAction,
        payment_amount_cents: payCents,
        bank_account_id: ccPaymentAction === "WRITE_CHECK" ? ccBankAccountId : null,
        vendor_id: ccPaymentAction === "ENTER_BILL" ? ccBillVendorId : null,
        payment_date: ccPayDate || null,
        due_date: ccPaymentAction === "ENTER_BILL" ? ccDueDate : null,
        ref_no: ccPayRefNo.trim(),
        memo: ccPayMemo.trim(),
      });
      setCcLastReconcile(res);
      setCcSelectedIds([]);
      setCcPaymentAmount("");
      setCcPayRefNo("");
      setCcPayMemo("");
      notify(
        "success",
        `Reconciled ${res.reconciled_txn_count} transaction(s) (${res.payment_action}).`
      );
      await Promise.all([loadCreditCardTxns(), onDataChanged()]);
    } catch (err) {
      notify("error", `Credit card reconciliation failed: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  // ── 2. NSF Bounced Check state ─────────────────────────────────────────────
  const [nsfPaymentId, setNsfPaymentId] = useState("");
  const [nsfDate, setNsfDate] = useState(todayIsoDate());
  const [nsfBankAccountId, setNsfBankAccountId] = useState("");
  const [nsfArAccountId, setNsfArAccountId] = useState("");
  const [nsfBankFee, setNsfBankFee] = useState("");
  const [nsfBankFeeAccountId, setNsfBankFeeAccountId] = useState("");
  const [nsfCustomerFee, setNsfCustomerFee] = useState("");
  const [nsfFeeIncomeAccountId, setNsfFeeIncomeAccountId] = useState("");
  const [nsfMemo, setNsfMemo] = useState("");
  const [nsfHistory, setNsfHistory] = useState<BouncedCheckNsfRecord[]>([]);

  const selectedNsfPayment = useMemo(
    () => payments.find((p) => p.id === nsfPaymentId) ?? null,
    [nsfPaymentId, payments]
  );

  useEffect(() => {
    if (!nsfPaymentId && payments.length > 0) {
      setNsfPaymentId(payments[0].id);
    }
  }, [nsfPaymentId, payments]);

  const loadNsfHistory = useCallback(async () => {
    try {
      const rows = await ledgerApi.listBouncedChecks(100);
      setNsfHistory(rows);
    } catch (err) {
      notify("error", `Failed to load NSF history: ${getErrorMessage(err)}`);
    }
  }, [notify]);

  useEffect(() => {
    if (activeTab === "NSF_CHECKS") {
      void loadNsfHistory();
    }
  }, [activeTab, loadNsfHistory]);

  const handleRecordNsf = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!nsfPaymentId) {
      notify("error", "Select a customer payment that bounced.");
      return;
    }
    setBusy(true);
    try {
      const rec = await ledgerApi.recordBouncedCheckNsf({
        customer_payment_id: nsfPaymentId,
        nsf_date: nsfDate,
        bank_account_id: nsfBankAccountId || null,
        ar_account_id: nsfArAccountId || null,
        bank_fee_expense_account_id: nsfBankFeeAccountId || null,
        fee_income_account_id: nsfFeeIncomeAccountId || null,
        bank_nsf_fee_cents: parseDollarsToCents(nsfBankFee),
        customer_nsf_fee_cents: parseDollarsToCents(nsfCustomerFee),
        memo: nsfMemo.trim(),
      });
      setNsfBankFee("");
      setNsfCustomerFee("");
      setNsfMemo("");
      notify(
        "success",
        `NSF recorded for ${rec.customer_name} (${formatCents(rec.check_amount_cents)}).`
      );
      await Promise.all([loadNsfHistory(), loadReferenceData(), onDataChanged()]);
    } catch (err) {
      notify("error", `Failed to record NSF bounced check: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  // ── 3. Amortization & Depreciation state ───────────────────────────────────
  const [amortSchedules, setAmortSchedules] = useState<AmortizationScheduleRecord[]>([]);
  const [amortName, setAmortName] = useState("");
  const [amortType, setAmortType] = useState<"PREPAID_EXPENSE" | "DEFERRED_REVENUE">("PREPAID_EXPENSE");
  const [amortSourceAccountId, setAmortSourceAccountId] = useState("");
  const [amortTargetAccountId, setAmortTargetAccountId] = useState("");
  const [amortTotalAmount, setAmortTotalAmount] = useState("");
  const [amortStartDate, setAmortStartDate] = useState(todayIsoDate());
  const [amortMonths, setAmortMonths] = useState("12");
  const [amortMemo, setAmortMemo] = useState("");

  const [amortAsOfDate, setAmortAsOfDate] = useState(todayIsoDate());
  const [amortIncludeFixedAssets, setAmortIncludeFixedAssets] = useState(true);
  const [amortBatchResult, setAmortBatchResult] = useState<AmortizationBatchPostResult | null>(null);
  const [amortPreviewSchedule, setAmortPreviewSchedule] = useState<AmortizationScheduleRecord | null>(null);
  const [amortPreviewRows, setAmortPreviewRows] = useState<AmortizationPeriodPreview[]>([]);

  useEffect(() => {
    if (!amortSourceAccountId) {
      setAmortSourceAccountId(
        findAccountId(accounts, (a) => a.account.account_subtype === "OtherCurrentAsset")
      );
    }
    if (!amortTargetAccountId) {
      setAmortTargetAccountId(
        findAccountId(accounts, (a) => a.account.account_type === "Expense")
      );
    }
  }, [accounts, amortSourceAccountId, amortTargetAccountId]);

  const loadAmortSchedules = useCallback(async () => {
    try {
      const rows = await ledgerApi.listAmortizationSchedules();
      setAmortSchedules(rows);
    } catch (err) {
      notify("error", `Failed to load amortization schedules: ${getErrorMessage(err)}`);
    }
  }, [notify]);

  useEffect(() => {
    if (activeTab === "AMORTIZATION") {
      void loadAmortSchedules();
    }
  }, [activeTab, loadAmortSchedules]);

  const handleCreateAmortSchedule = async (e: React.FormEvent) => {
    e.preventDefault();
    const totalCents = parseDollarsToCents(amortTotalAmount);
    const months = Number.parseInt(amortMonths, 10);
    if (!amortName.trim() || totalCents <= 0 || !months || months < 1) {
      notify("error", "Provide a schedule name, positive amount, and at least 1 month.");
      return;
    }
    setBusy(true);
    try {
      await ledgerApi.createAmortizationSchedule({
        name: amortName.trim(),
        schedule_type: amortType,
        source_account_id: amortSourceAccountId,
        target_account_id: amortTargetAccountId,
        total_amount_cents: totalCents,
        start_date: amortStartDate,
        months,
        memo: amortMemo.trim(),
      });
      setAmortName("");
      setAmortTotalAmount("");
      setAmortMemo("");
      notify("success", "Amortization schedule created.");
      await loadAmortSchedules();
    } catch (err) {
      notify("error", `Failed to create schedule: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleOpenAmortPreview = async (sched: AmortizationScheduleRecord) => {
    setBusy(true);
    try {
      const rows = await ledgerApi.previewAmortizationSchedule(sched.id);
      setAmortPreviewSchedule(sched);
      setAmortPreviewRows(rows);
    } catch (err) {
      notify("error", `Failed to preview schedule: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleRunAmortBatch = async (dryRun: boolean) => {
    setBusy(true);
    try {
      const res = await ledgerApi.postDueAmortizationAndDepreciation(
        amortAsOfDate,
        amortIncludeFixedAssets,
        dryRun
      );
      setAmortBatchResult(res);
      notify(
        dryRun ? "info" : "success",
        `${dryRun ? "Dry-run preview" : "Posted"}: ${res.amortization_posted_count} amort (${formatCents(res.amortization_total_cents)}), ${res.depreciation_posted_count} depr (${formatCents(res.depreciation_total_cents)}).`
      );
      if (!dryRun) {
        await Promise.all([loadAmortSchedules(), onDataChanged()]);
      }
    } catch (err) {
      notify("error", `Batch amortization/depreciation failed: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  // ── 4. Batch Invoicing state ───────────────────────────────────────────────
  const [batchMode, setBatchMode] = useState<"SHARED_TEMPLATE" | "UNBILLED_TIME">("SHARED_TEMPLATE");
  const [batchDate, setBatchDate] = useState(todayIsoDate());
  const [batchDueDate, setBatchDueDate] = useState(addDaysIso(todayIsoDate(), 30));
  const [batchTerms, setBatchTerms] = useState("Net 30");
  const [batchArAccountId, setBatchArAccountId] = useState("");
  const [batchIncomeAccountId, setBatchIncomeAccountId] = useState("");
  const [batchTaxPct, setBatchTaxPct] = useState("0");
  const [batchMemo, setBatchMemo] = useState("");
  const [batchCustomerMsg, setBatchCustomerMsg] = useState("");
  const [batchPostImmediately, setBatchPostImmediately] = useState(true);
  const [batchCustomerIds, setBatchCustomerIds] = useState<string[]>([]);
  const [batchLines, setBatchLines] = useState<TemplateLineDraft[]>([
    {
      key: "line-1",
      item_id: "",
      item_name: "",
      description: "Monthly retainer / recurring service",
      quantity: "1",
      unit_price: "0.00",
      income_account_id: "",
      class_name: "",
      is_taxable: false,
    },
  ]);
  const [batchResult, setBatchResult] = useState<BatchInvoicingResult | null>(null);

  useEffect(() => {
    if (!batchArAccountId && arAccounts.length > 0) {
      setBatchArAccountId(arAccounts[0].account.id);
    }
    if (!batchIncomeAccountId && incomeAccounts.length > 0) {
      setBatchIncomeAccountId(incomeAccounts[0].account.id);
    }
  }, [arAccounts, batchArAccountId, batchIncomeAccountId, incomeAccounts]);

  const handleRunBatchInvoicing = async (dryRun: boolean) => {
    if (batchMode === "SHARED_TEMPLATE" && batchCustomerIds.length === 0) {
      notify("error", "Select at least one customer for Shared Template batch invoicing.");
      return;
    }
    const template_lines: BatchInvoiceTemplateLine[] =
      batchMode === "SHARED_TEMPLATE"
        ? batchLines
            .filter((l) => l.description.trim() || l.item_name.trim())
            .map((l) => ({
              item_id: l.item_id || null,
              item_name: l.item_name.trim(),
              description: l.description.trim(),
              quantity_hundredths: Math.max(
                1,
                Math.round((Number.parseFloat(l.quantity) || 0) * 100)
              ),
              unit_price_cents: parseDollarsToCents(l.unit_price),
              income_account_id: l.income_account_id || batchIncomeAccountId || null,
              class_name: l.class_name.trim() || null,
              is_taxable: l.is_taxable,
            }))
        : [];
    if (batchMode === "SHARED_TEMPLATE" && template_lines.length === 0) {
      notify("error", "Add at least one invoice template line.");
      return;
    }
    setBusy(true);
    try {
      const res = await ledgerApi.runBatchInvoicing({
        mode: batchMode,
        invoice_date: batchDate,
        due_date: batchDueDate,
        terms: batchTerms,
        ar_account_id: batchArAccountId || null,
        tax_rate_bps: Math.round((Number.parseFloat(batchTaxPct) || 0) * 100),
        memo: batchMemo.trim(),
        customer_message: batchCustomerMsg.trim(),
        post_immediately: batchPostImmediately,
        dry_run: dryRun,
        customer_ids: batchCustomerIds,
        template_lines,
        default_income_account_id: batchIncomeAccountId || null,
      });
      setBatchResult(res);
      notify(
        dryRun ? "info" : "success",
        `${dryRun ? "Dry-run" : "Generated"} ${res.invoice_count} invoice(s) totaling ${formatCents(res.total_billed_cents)}.`
      );
      if (!dryRun) {
        await Promise.all([loadReferenceData(), onDataChanged()]);
      }
    } catch (err) {
      notify("error", `Batch invoicing failed: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  // ── 5. Consolidated Reports state ──────────────────────────────────────────
  const [consDbPaths, setConsDbPaths] = useState<string[]>([""]);
  const [consStartDate, setConsStartDate] = useState(yearStartIso());
  const [consEndDate, setConsEndDate] = useState(todayIsoDate());
  const [consAsOfDate, setConsAsOfDate] = useState(todayIsoDate());
  const [consBasis, setConsBasis] = useState<"ACCRUAL" | "CASH">("ACCRUAL");
  const [consEliminations, setConsEliminations] = useState<EliminationDraft[]>([]);
  const [consReport, setConsReport] = useState<ConsolidatedFinancialReport | null>(null);

  const handleGenerateConsolidated = async () => {
    const cleanPaths = consDbPaths.map((p) => p.trim()).filter(Boolean);
    const eliminations: ConsolidatedEliminationInput[] = consEliminations
      .filter((e) => e.account_code.trim())
      .map((e) => ({
        account_code: e.account_code.trim(),
        description: e.description.trim() || "Intercompany elimination",
        amount_cents: parseDollarsToCents(e.amount),
      }));
    setBusy(true);
    try {
      const rep = await ledgerApi.generateConsolidatedFinancials({
        company_db_paths: cleanPaths,
        start_date: consStartDate,
        end_date: consEndDate,
        as_of_date: consAsOfDate,
        basis: consBasis,
        eliminations,
      });
      setConsReport(rep);
      notify(
        "success",
        `Generated consolidated statements across ${rep.companies.length} company file(s).`
      );
    } catch (err) {
      notify("error", `Consolidated report failed: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  // ── 6. Customer Retainers state ────────────────────────────────────────────
  const [retainers, setRetainers] = useState<CustomerRetainerRecord[]>([]);
  const [retCustomerId, setRetCustomerId] = useState("");
  const [retDate, setRetDate] = useState(todayIsoDate());
  const [retAmount, setRetAmount] = useState("");
  const [retBankAccountId, setRetBankAccountId] = useState("");
  const [retLiabilityAccountId, setRetLiabilityAccountId] = useState("");
  const [retRefNo, setRetRefNo] = useState("");
  const [retMemo, setRetMemo] = useState("");

  const [drawRetainerId, setDrawRetainerId] = useState("");
  const [drawDate, setDrawDate] = useState(todayIsoDate());
  const [drawAmount, setDrawAmount] = useState("");
  const [drawOffsetAccountId, setDrawOffsetAccountId] = useState("");
  const [drawInvoiceId, setDrawInvoiceId] = useState("");
  const [drawMemo, setDrawMemo] = useState("");
  const [retStatement, setRetStatement] = useState<RetainerActivityStatement | null>(null);

  useEffect(() => {
    if (!retCustomerId && customers.length > 0) setRetCustomerId(customers[0].id);
    if (!retBankAccountId && bankAccounts.length > 0) {
      setRetBankAccountId(bankAccounts[0].account.id);
    }
    if (!retLiabilityAccountId) {
      setRetLiabilityAccountId(
        findAccountId(accounts, (a) => a.account.account_subtype === "OtherCurrentLiability")
      );
    }
    if (!drawOffsetAccountId) {
      setDrawOffsetAccountId(
        findAccountId(accounts, (a) => a.account.account_subtype === "AccountsReceivable")
      );
    }
  }, [accounts, bankAccounts, customers, drawOffsetAccountId, retBankAccountId, retCustomerId, retLiabilityAccountId]);

  const loadRetainers = useCallback(async () => {
    try {
      const rows = await ledgerApi.listCustomerRetainers(null);
      setRetainers(rows);
      if (!drawRetainerId) {
        const firstOpen = rows.find((r) => r.remaining_cents > 0) ?? rows[0];
        if (firstOpen) setDrawRetainerId(firstOpen.id);
      }
    } catch (err) {
      notify("error", `Failed to load retainers: ${getErrorMessage(err)}`);
    }
  }, [drawRetainerId, notify]);

  useEffect(() => {
    if (activeTab === "RETAINERS") {
      void loadRetainers();
    }
  }, [activeTab, loadRetainers]);

  const selectedDrawRetainer = useMemo(
    () => retainers.find((r) => r.id === drawRetainerId) ?? null,
    [drawRetainerId, retainers]
  );

  const openInvoicesForRetainerCustomer = useMemo(() => {
    if (!selectedDrawRetainer) return invoices.filter((i) => i.balance_due_cents > 0);
    return invoices.filter(
      (i) =>
        i.customer_id === selectedDrawRetainer.customer_id &&
        i.balance_due_cents > 0 &&
        i.status !== "Voided"
    );
  }, [invoices, selectedDrawRetainer]);

  const handleRecordRetainer = async (e: React.FormEvent) => {
    e.preventDefault();
    const amountCents = parseDollarsToCents(retAmount);
    if (!retCustomerId || amountCents <= 0) {
      notify("error", "Select a customer and enter a positive retainer deposit.");
      return;
    }
    setBusy(true);
    try {
      const rec = await ledgerApi.recordCustomerRetainer({
        customer_id: retCustomerId,
        received_date: retDate,
        amount_cents: amountCents,
        bank_account_id: retBankAccountId || null,
        liability_account_id: retLiabilityAccountId || null,
        reference_number: retRefNo.trim(),
        memo: retMemo.trim(),
      });
      setRetAmount("");
      setRetRefNo("");
      setRetMemo("");
      setDrawRetainerId(rec.id);
      notify("success", `Deposited retainer ${rec.retainer_number} (${formatCents(rec.original_amount_cents)}).`);
      await Promise.all([loadRetainers(), onDataChanged()]);
    } catch (err) {
      notify("error", `Failed to deposit retainer: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleApplyDrawdown = async (e: React.FormEvent) => {
    e.preventDefault();
    const amountCents = parseDollarsToCents(drawAmount);
    if (!drawRetainerId || amountCents <= 0) {
      notify("error", "Select a retainer and enter a positive drawdown amount.");
      return;
    }
    setBusy(true);
    try {
      await ledgerApi.applyRetainerDrawdown({
        retainer_id: drawRetainerId,
        drawdown_date: drawDate,
        amount_cents: amountCents,
        offset_account_id: drawInvoiceId ? null : drawOffsetAccountId || null,
        invoice_id: drawInvoiceId || null,
        memo: drawMemo.trim(),
      });
      setDrawAmount("");
      setDrawInvoiceId("");
      setDrawMemo("");
      notify("success", `Applied retainer drawdown (${formatCents(amountCents)}).`);
      await Promise.all([loadRetainers(), loadReferenceData(), onDataChanged()]);
    } catch (err) {
      notify("error", `Failed to apply drawdown: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleOpenRetainerStatement = async (retainerId: string) => {
    setBusy(true);
    try {
      const stmt = await ledgerApi.getRetainerActivityStatement(retainerId);
      setRetStatement(stmt);
    } catch (err) {
      notify("error", `Failed to load retainer statement: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  // ── 7. Job WIP & Change Orders state ───────────────────────────────────────
  const [wipJobId, setWipJobId] = useState("");
  const [wipAsOfDate, setWipAsOfDate] = useState(todayIsoDate());
  const [wipReport, setWipReport] = useState<JobWipReport | null>(null);
  const [changeOrders, setChangeOrders] = useState<JobChangeOrderRecord[]>([]);

  const [budgetRev, setBudgetRev] = useState("");
  const [budgetCost, setBudgetCost] = useState("");
  const [budgetLabor, setBudgetLabor] = useState("");
  const [budgetMaterials, setBudgetMaterials] = useState("");
  const [budgetSub, setBudgetSub] = useState("");
  const [budgetNotes, setBudgetNotes] = useState("");

  const [coNumber, setCoNumber] = useState("");
  const [coDate, setCoDate] = useState(todayIsoDate());
  const [coDesc, setCoDesc] = useState("");
  const [coRevDelta, setCoRevDelta] = useState("");
  const [coCostDelta, setCoCostDelta] = useState("");
  const [coStatus, setCoStatus] = useState<"APPROVED" | "PENDING" | "REJECTED">("APPROVED");
  const [coApprovedBy, setCoApprovedBy] = useState("");

  useEffect(() => {
    if (!wipJobId && customers.length > 0) setWipJobId(customers[0].id);
  }, [customers, wipJobId]);

  const loadJobWip = useCallback(async () => {
    if (!wipJobId) return;
    try {
      const [wip, cos] = await Promise.all([
        ledgerApi.getJobEstimatesVsActualsWip(wipJobId, wipAsOfDate),
        ledgerApi.listJobChangeOrders(wipJobId),
      ]);
      setWipReport(wip);
      setChangeOrders(cos);
      setBudgetRev(centsToInputString(wip.original_estimated_revenue_cents));
      setBudgetCost(centsToInputString(wip.original_estimated_cost_cents));
    } catch (err) {
      notify("error", `Failed to load Job WIP report: ${getErrorMessage(err)}`);
    }
  }, [notify, wipAsOfDate, wipJobId]);

  useEffect(() => {
    if (activeTab === "JOB_WIP" && wipJobId) {
      void loadJobWip();
    }
  }, [activeTab, loadJobWip, wipJobId]);

  const handleSaveJobBudget = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!wipJobId) return;
    setBusy(true);
    try {
      await ledgerApi.upsertJobCostBudget({
        customer_job_id: wipJobId,
        estimated_revenue_cents: parseDollarsToCents(budgetRev),
        estimated_cost_cents: parseDollarsToCents(budgetCost),
        estimated_labor_cents: parseDollarsToCents(budgetLabor),
        estimated_materials_cents: parseDollarsToCents(budgetMaterials),
        estimated_subcontractor_cents: parseDollarsToCents(budgetSub),
        notes: budgetNotes.trim(),
      });
      notify("success", "Job cost budget saved.");
      await loadJobWip();
    } catch (err) {
      notify("error", `Failed to save job budget: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleCreateChangeOrder = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!wipJobId || !coDesc.trim()) {
      notify("error", "Select a job and provide a change order description.");
      return;
    }
    setBusy(true);
    try {
      await ledgerApi.createJobChangeOrder({
        customer_job_id: wipJobId,
        co_number: coNumber.trim() || null,
        order_date: coDate,
        description: coDesc.trim(),
        revenue_delta_cents: parseDollarsToCents(coRevDelta),
        cost_delta_cents: parseDollarsToCents(coCostDelta),
        status: coStatus,
        approved_by: coApprovedBy.trim(),
      });
      setCoNumber("");
      setCoDesc("");
      setCoRevDelta("");
      setCoCostDelta("");
      setCoApprovedBy("");
      notify("success", "Change order recorded.");
      await loadJobWip();
    } catch (err) {
      notify("error", `Failed to create change order: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  // ── 8. Billable Markup state ───────────────────────────────────────────────
  const [billableFilterJobId, setBillableFilterJobId] = useState("");
  const [billableOnlyUnbilled, setBillableOnlyUnbilled] = useState(true);
  const [billableItems, setBillableItems] = useState<BillableExpenseItem[]>([]);
  const [billableSelectedIds, setBillableSelectedIds] = useState<string[]>([]);

  const [beJobId, setBeJobId] = useState("");
  const [beVendorId, setBeVendorId] = useState("");
  const [beDate, setBeDate] = useState(todayIsoDate());
  const [beExpenseAccountId, setBeExpenseAccountId] = useState("");
  const [beIncomeAccountId, setBeIncomeAccountId] = useState("");
  const [beDesc, setBeDesc] = useState("");
  const [beCost, setBeCost] = useState("");
  const [beMarkupPct, setBeMarkupPct] = useState("15");
  const [beSourceRef, setBeSourceRef] = useState("");

  const [beInvDate, setBeInvDate] = useState(todayIsoDate());
  const [beInvDueDate, setBeInvDueDate] = useState(addDaysIso(todayIsoDate(), 30));
  const [beInvTerms, setBeInvTerms] = useState("Net 30");
  const [beInvTaxPct, setBeInvTaxPct] = useState("0");
  const [beInvMemo, setBeInvMemo] = useState("");
  const [beInvMsg, setBeInvMsg] = useState("");
  const [beInvPostNow, setBeInvPostNow] = useState(true);

  useEffect(() => {
    if (!beJobId && customers.length > 0) setBeJobId(customers[0].id);
    if (!beExpenseAccountId) {
      setBeExpenseAccountId(
        findAccountId(accounts, (a) => a.account.account_type === "Expense")
      );
    }
    if (!beIncomeAccountId) {
      setBeIncomeAccountId(
        findAccountId(accounts, (a) => a.account.account_type === "Revenue")
      );
    }
  }, [accounts, beExpenseAccountId, beIncomeAccountId, beJobId, customers]);

  const loadBillableExpenses = useCallback(async () => {
    try {
      const rows = await ledgerApi.listBillableExpenses(
        billableFilterJobId || null,
        billableOnlyUnbilled
      );
      setBillableItems(rows);
      setBillableSelectedIds((prev) =>
        prev.filter((id) => rows.some((r) => r.id === id && r.billing_status === "UNBILLED"))
      );
    } catch (err) {
      notify("error", `Failed to load billable expenses: ${getErrorMessage(err)}`);
    }
  }, [billableFilterJobId, billableOnlyUnbilled, notify]);

  useEffect(() => {
    if (activeTab === "BILLABLE_MARKUP") {
      void loadBillableExpenses();
    }
  }, [activeTab, loadBillableExpenses]);

  const liveBeCostCents = parseDollarsToCents(beCost);
  const liveBeMarkup = Number.parseFloat(beMarkupPct) || 0;
  const liveBeBillableCents = Math.round(liveBeCostCents * (1 + liveBeMarkup / 100));

  const selectedBillableSummary = useMemo(() => {
    const selectedSet = new Set(billableSelectedIds);
    const chosen = billableItems.filter((i) => selectedSet.has(i.id));
    const uniqueJobs = Array.from(new Set(chosen.map((c) => c.customer_job_id)));
    return {
      count: chosen.length,
      costCents: chosen.reduce((s, c) => s + c.cost_cents, 0),
      billableCents: chosen.reduce((s, c) => s + c.billable_amount_cents, 0),
      uniqueJobs,
    };
  }, [billableItems, billableSelectedIds]);

  const handleRecordBillableExpense = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!beJobId || !beDesc.trim() || liveBeCostCents <= 0) {
      notify("error", "Select a job, enter a description, and specify a positive cost.");
      return;
    }
    setBusy(true);
    try {
      await ledgerApi.recordBillableExpense({
        customer_job_id: beJobId,
        vendor_id: beVendorId || null,
        expense_date: beDate,
        expense_account_id: beExpenseAccountId || null,
        income_account_id: beIncomeAccountId || null,
        description: beDesc.trim(),
        cost_cents: liveBeCostCents,
        markup_pct: Math.max(0, liveBeMarkup),
        source_ref: beSourceRef.trim(),
      });
      setBeDesc("");
      setBeCost("");
      setBeSourceRef("");
      notify("success", `Logged billable expense (${formatCents(liveBeBillableCents)} billable).`);
      await loadBillableExpenses();
    } catch (err) {
      notify("error", `Failed to log billable expense: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleInvoiceSelectedBillables = async () => {
    if (selectedBillableSummary.count === 0) {
      notify("error", "Select at least one unbilled expense item.");
      return;
    }
    if (selectedBillableSummary.uniqueJobs.length > 1) {
      notify("error", "Select expenses belonging to a single customer/job per invoice.");
      return;
    }
    setBusy(true);
    try {
      const inv = await ledgerApi.invoiceBillableExpenses({
        customer_job_id: selectedBillableSummary.uniqueJobs[0],
        item_ids: billableSelectedIds,
        invoice_date: beInvDate,
        due_date: beInvDueDate,
        terms: beInvTerms,
        tax_rate_bps: Math.round((Number.parseFloat(beInvTaxPct) || 0) * 100),
        memo: beInvMemo.trim(),
        customer_message: beInvMsg.trim(),
        post_immediately: beInvPostNow,
      });
      setBillableSelectedIds([]);
      setBeInvMemo("");
      notify(
        "success",
        `Created invoice ${inv.invoice_number} for ${formatCents(inv.total_cents)}.`
      );
      await Promise.all([loadBillableExpenses(), loadReferenceData(), onDataChanged()]);
    } catch (err) {
      notify("error", `Failed to invoice billable expenses: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  // ── 9. Subcontractor COI state ─────────────────────────────────────────────
  const [coiAsOfDate, setCoiAsOfDate] = useState(todayIsoDate());
  const [coiWindowDays, setCoiWindowDays] = useState("30");
  const [coiCerts, setCoiCerts] = useState<VendorComplianceCert[]>([]);
  const [coiEditId, setCoiEditId] = useState<string | null>(null);
  const [coiVendorId, setCoiVendorId] = useState("");
  const [coiCertType, setCoiCertType] = useState("GENERAL_LIABILITY");
  const [coiPolicyNo, setCoiPolicyNo] = useState("");
  const [coiCarrier, setCoiCarrier] = useState("");
  const [coiCoverageLimit, setCoiCoverageLimit] = useState("1000000.00");
  const [coiEffectiveDate, setCoiEffectiveDate] = useState(todayIsoDate());
  const [coiExpirationDate, setCoiExpirationDate] = useState(addDaysIso(todayIsoDate(), 365));
  const [coiNotes, setCoiNotes] = useState("");

  const [coiCheckVendorId, setCoiCheckVendorId] = useState("");
  const [coiWarnings, setCoiWarnings] = useState<string[] | null>(null);

  useEffect(() => {
    if (!coiVendorId && vendors.length > 0) setCoiVendorId(vendors[0].id);
    if (!coiCheckVendorId && vendors.length > 0) setCoiCheckVendorId(vendors[0].id);
  }, [coiCheckVendorId, coiVendorId, vendors]);

  const loadCoiCerts = useCallback(async () => {
    try {
      const days = Math.max(0, Number.parseInt(coiWindowDays, 10) || 30);
      const rows = await ledgerApi.listVendorComplianceCerts(coiAsOfDate, days);
      setCoiCerts(rows);
    } catch (err) {
      notify("error", `Failed to load COI certificates: ${getErrorMessage(err)}`);
    }
  }, [coiAsOfDate, coiWindowDays, notify]);

  useEffect(() => {
    if (activeTab === "SUBCONTRACTOR_COI") {
      void loadCoiCerts();
    }
  }, [activeTab, loadCoiCerts]);

  const coiCounts = useMemo(
    () => ({
      expired: coiCerts.filter((c) => c.status === "EXPIRED").length,
      expiring: coiCerts.filter((c) => c.status === "EXPIRING_SOON").length,
      valid: coiCerts.filter((c) => c.status === "VALID").length,
    }),
    [coiCerts]
  );

  const resetCoiForm = () => {
    setCoiEditId(null);
    setCoiCertType("GENERAL_LIABILITY");
    setCoiPolicyNo("");
    setCoiCarrier("");
    setCoiCoverageLimit("1000000.00");
    setCoiEffectiveDate(todayIsoDate());
    setCoiExpirationDate(addDaysIso(todayIsoDate(), 365));
    setCoiNotes("");
  };

  const handleSaveCoiCert = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!coiVendorId || !coiExpirationDate) {
      notify("error", "Select a vendor and expiration date.");
      return;
    }
    setBusy(true);
    try {
      await ledgerApi.upsertVendorComplianceCert({
        id: coiEditId,
        vendor_id: coiVendorId,
        cert_type: coiCertType,
        policy_or_license_number: coiPolicyNo.trim(),
        carrier_or_issuer: coiCarrier.trim(),
        coverage_limit_cents: parseDollarsToCents(coiCoverageLimit),
        effective_date: coiEffectiveDate,
        expiration_date: coiExpirationDate,
        notes: coiNotes.trim(),
      });
      notify("success", coiEditId ? "Updated compliance certificate." : "Added compliance certificate.");
      resetCoiForm();
      await loadCoiCerts();
    } catch (err) {
      notify("error", `Failed to save compliance certificate: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteCoiCert = async (id: string) => {
    setBusy(true);
    try {
      await ledgerApi.deleteVendorComplianceCert(id);
      if (coiEditId === id) resetCoiForm();
      notify("success", "Deleted compliance certificate.");
      await loadCoiCerts();
    } catch (err) {
      notify("error", `Failed to delete certificate: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleCheckVendorCoiWarnings = async () => {
    if (!coiCheckVendorId) return;
    setBusy(true);
    try {
      const warnings = await ledgerApi.checkVendorCoiWarnings(
        coiCheckVendorId,
        coiAsOfDate
      );
      setCoiWarnings(warnings);
    } catch (err) {
      notify("error", `COI warning lookup failed: ${getErrorMessage(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleRefreshActive = async () => {
    await loadReferenceData();
    if (activeTab === "CREDIT_CARDS") await loadCreditCardTxns();
    if (activeTab === "NSF_CHECKS") await loadNsfHistory();
    if (activeTab === "AMORTIZATION") await loadAmortSchedules();
    if (activeTab === "RETAINERS") await loadRetainers();
    if (activeTab === "JOB_WIP") await loadJobWip();
    if (activeTab === "BILLABLE_MARKUP") await loadBillableExpenses();
    if (activeTab === "SUBCONTRACTOR_COI") await loadCoiCerts();
  };

  const renderTabButton = (tab: {
    id: SubTabId;
    label: string;
    icon: React.FC<{ className?: string }>;
    accent: string;
  }) => {
    const Icon = tab.icon;
    const isActive = activeTab === tab.id;
    return (
      <button
        key={tab.id}
        type="button"
        onClick={() => setActiveTab(tab.id)}
        className={`inline-flex shrink-0 items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition-colors ${
          isActive
            ? "border-sky-500/60 bg-sky-500/15 text-slate-100"
            : "border-transparent bg-transparent text-slate-400 hover:bg-slate-800/70 hover:text-slate-200"
        }`}
      >
        <Icon className={`h-3.5 w-3.5 ${isActive ? tab.accent : "text-slate-500"}`} />
        {tab.label}
      </button>
    );
  };

  return (
    <div className="flex h-full flex-col bg-slate-950 text-slate-100">
      {/* Header */}
      <div className="border-b border-slate-800 bg-slate-950/95 px-5 py-3.5 print:hidden">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="flex items-center gap-2 text-base font-semibold text-slate-100">
              <Layers className="h-4 w-4 text-sky-400" />
              Accounting Workflows & Contractor Jobs
            </h1>
            <p className="mt-0.5 text-xs text-slate-400">
              Credit cards, NSF reversals, amortization, batch invoicing, consolidations, retainers, WIP, billable markup & COI compliance.
            </p>
          </div>
          <button
            type="button"
            onClick={() => void handleRefreshActive()}
            disabled={busy}
            className={btnSecondaryCls}
          >
            <RefreshCw className={`h-3.5 w-3.5 ${busy ? "animate-spin" : ""}`} />
            Refresh
          </button>
        </div>

        {/* Scrollable grouped tab bar */}
        <div className="mt-3 flex items-center gap-1 overflow-x-auto pb-1">
          <div className="flex items-center gap-1">
            {AREA_1_TABS.map(renderTabButton)}
          </div>
          <div className="mx-1.5 h-5 w-px shrink-0 bg-slate-800" />
          <div className="flex items-center gap-1">
            {AREA_2_TABS.map(renderTabButton)}
          </div>
        </div>
      </div>

      {/* Main Content */}
      <div className="flex-1 overflow-y-auto p-5 space-y-4 print:hidden">
        {banner ? (
          <div
            className={`flex items-center justify-between gap-3 rounded-xl border px-3.5 py-2.5 text-xs ${
              banner.kind === "success"
                ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-200"
                : banner.kind === "error"
                  ? "border-rose-500/40 bg-rose-500/10 text-rose-200"
                  : "border-sky-500/40 bg-sky-500/10 text-sky-200"
            }`}
          >
            <div className="flex items-center gap-2">
              {banner.kind === "success" ? (
                <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
              ) : banner.kind === "error" ? (
                <AlertCircle className="h-4 w-4 shrink-0 text-rose-400" />
              ) : (
                <AlertTriangle className="h-4 w-4 shrink-0 text-sky-400" />
              )}
              <span>{banner.text}</span>
            </div>
            <button
              type="button"
              onClick={() => setBanner(null)}
              className="rounded p-0.5 hover:bg-slate-800/70"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        ) : null}

        {/* ── 1. CREDIT CARDS ── */}
        {activeTab === "CREDIT_CARDS" ? (
          <div className="space-y-4">
            <div className="flex flex-wrap items-end justify-between gap-3">
              <div className="w-full max-w-sm">
                <label className={labelCls}>Credit Card Liability Account</label>
                <select
                  className={selectCls}
                  value={ccAccountId}
                  onChange={(e) => setCcAccountId(e.target.value)}
                >
                  {accountOptions(creditCardAccounts)}
                </select>
              </div>
              <div className="flex items-center gap-3">
                <KpiCard
                  label="Register Rows"
                  value={String(ccTxns.length)}
                  sub={`${ccTxns.filter((t) => !t.reconciled).length} unreconciled`}
                />
                <KpiCard
                  label="Selected Net"
                  value={formatCents(ccSelectedNetCents)}
                  sub={`${ccSelectedIds.length} checked`}
                  tone="sky"
                />
              </div>
            </div>

            <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
              {/* Record Charge / Credit */}
              <form onSubmit={handleRecordCcTxn} className={`${cardCls} xl:col-span-5 space-y-3`}>
                <div className="flex items-center justify-between">
                  <h2 className="text-sm font-semibold text-slate-100">Record Card Charge / Credit</h2>
                  <div className="inline-flex rounded-lg border border-slate-800 bg-slate-950 p-0.5">
                    {(["CHARGE", "CREDIT"] as const).map((t) => (
                      <button
                        key={t}
                        type="button"
                        onClick={() => setCcTxnType(t)}
                        className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors ${
                          ccTxnType === t
                            ? t === "CHARGE"
                              ? "bg-rose-500/20 text-rose-300"
                              : "bg-emerald-500/20 text-emerald-300"
                            : "text-slate-400 hover:text-slate-200"
                        }`}
                      >
                        {t === "CHARGE" ? "Charge" : "Credit / Refund"}
                      </button>
                    ))}
                  </div>
                </div>
                <div className="grid grid-cols-2 gap-2.5">
                  <div>
                    <label className={labelCls}>Date</label>
                    <input type="date" className={inputCls} value={ccDate} onChange={(e) => setCcDate(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Amount ($)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} placeholder="0.00" value={ccAmount} onChange={(e) => setCcAmount(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Vendor (optional)</label>
                    <select
                      className={selectCls}
                      value={ccVendorId}
                      onChange={(e) => {
                        setCcVendorId(e.target.value);
                        const v = vendors.find((x) => x.id === e.target.value);
                        if (v && !ccPayeeName) setCcPayeeName(v.name);
                      }}
                    >
                      <option value="">— None —</option>
                      {vendors.map((v) => (
                        <option key={v.id} value={v.id}>{v.name}</option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Payee Name</label>
                    <input className={inputCls} placeholder="Merchant name" value={ccPayeeName} onChange={(e) => setCcPayeeName(e.target.value)} />
                  </div>
                  <div className="col-span-2">
                    <label className={labelCls}>Expense / Offset Account</label>
                    <select className={selectCls} value={ccExpenseAccountId} onChange={(e) => setCcExpenseAccountId(e.target.value)} required>
                      {accountOptions(expenseAccounts)}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Ref #</label>
                    <input className={inputCls} placeholder="Receipt / auth #" value={ccRefNo} onChange={(e) => setCcRefNo(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Customer / Job (optional)</label>
                    <select className={selectCls} value={ccCustomerJobId} onChange={(e) => setCcCustomerJobId(e.target.value)}>
                      <option value="">— None —</option>
                      {customers.map((c) => (
                        <option key={c.id} value={c.id}>{c.name}</option>
                      ))}
                    </select>
                  </div>
                  <div className="col-span-2">
                    <label className={labelCls}>Memo</label>
                    <input className={inputCls} placeholder="Transaction notes" value={ccMemo} onChange={(e) => setCcMemo(e.target.value)} />
                  </div>
                  <div className="flex items-center gap-2">
                    <input
                      id="cc-billable"
                      type="checkbox"
                      checked={ccIsBillable}
                      onChange={(e) => setCcIsBillable(e.target.checked)}
                      className="h-3.5 w-3.5 rounded border-slate-700 bg-slate-900 accent-sky-500"
                    />
                    <label htmlFor="cc-billable" className="text-xs text-slate-300">
                      Billable to job
                    </label>
                  </div>
                  {ccIsBillable ? (
                    <div>
                      <label className={labelCls}>Markup %</label>
                      <input type="number" step="0.1" min="0" className={inputCls} value={ccMarkupPct} onChange={(e) => setCcMarkupPct(e.target.value)} />
                    </div>
                  ) : null}
                </div>
                <button type="submit" disabled={busy} className={btnPrimaryCls}>
                  <Plus className="h-3.5 w-3.5" />
                  Record {ccTxnType === "CHARGE" ? "Charge" : "Credit"}
                </button>
              </form>

              {/* Reconcile & Pay */}
              <form onSubmit={handleReconcileCc} className={`${cardCls} xl:col-span-7 space-y-3`}>
                <div className="flex items-center justify-between">
                  <h2 className="text-sm font-semibold text-slate-100">Reconcile & Pay Statement</h2>
                  <span className="rounded-full border border-slate-700 bg-slate-800 px-2 py-0.5 text-[11px] text-slate-300">
                    {ccSelectedIds.length} selected · {formatCents(ccSelectedNetCents)}
                  </span>
                </div>
                <div className="grid grid-cols-2 gap-2.5 md:grid-cols-3">
                  <div>
                    <label className={labelCls}>Statement Date</label>
                    <input type="date" className={inputCls} value={ccStmtDate} onChange={(e) => setCcStmtDate(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Statement Ending Balance ($)</label>
                    <input type="number" step="0.01" className={inputCls} placeholder="0.00" value={ccStmtEndingBalance} onChange={(e) => setCcStmtEndingBalance(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Payment Action</label>
                    <select
                      className={selectCls}
                      value={ccPaymentAction}
                      onChange={(e) => setCcPaymentAction(e.target.value as "WRITE_CHECK" | "ENTER_BILL" | "NONE")}
                    >
                      <option value="WRITE_CHECK">Write Check (Pay Now)</option>
                      <option value="ENTER_BILL">Enter Bill (Pay Later)</option>
                      <option value="NONE">None (Reconcile Only)</option>
                    </select>
                  </div>
                  {ccPaymentAction !== "NONE" ? (
                    <>
                      <div>
                        <label className={labelCls}>Payment Amount ($)</label>
                        <input type="number" step="0.01" min="0" className={inputCls} placeholder="0.00" value={ccPaymentAmount} onChange={(e) => setCcPaymentAmount(e.target.value)} />
                      </div>
                      <div>
                        <label className={labelCls}>Payment Date</label>
                        <input type="date" className={inputCls} value={ccPayDate} onChange={(e) => setCcPayDate(e.target.value)} />
                      </div>
                      {ccPaymentAction === "WRITE_CHECK" ? (
                        <div>
                          <label className={labelCls}>Bank Account</label>
                          <select className={selectCls} value={ccBankAccountId} onChange={(e) => setCcBankAccountId(e.target.value)}>
                            {accountOptions(bankAccounts)}
                          </select>
                        </div>
                      ) : (
                        <>
                          <div>
                            <label className={labelCls}>Vendor</label>
                            <select className={selectCls} value={ccBillVendorId} onChange={(e) => setCcBillVendorId(e.target.value)}>
                              <option value="">— Select Vendor —</option>
                              {vendors.map((v) => (
                                <option key={v.id} value={v.id}>{v.name}</option>
                              ))}
                            </select>
                          </div>
                          <div>
                            <label className={labelCls}>Bill Due Date</label>
                            <input type="date" className={inputCls} value={ccDueDate} onChange={(e) => setCcDueDate(e.target.value)} />
                          </div>
                        </>
                      )}
                      <div>
                        <label className={labelCls}>Ref #</label>
                        <input className={inputCls} placeholder="Check / ref #" value={ccPayRefNo} onChange={(e) => setCcPayRefNo(e.target.value)} />
                      </div>
                      <div className="col-span-2">
                        <label className={labelCls}>Memo</label>
                        <input className={inputCls} placeholder="Statement reconciliation memo" value={ccPayMemo} onChange={(e) => setCcPayMemo(e.target.value)} />
                      </div>
                    </>
                  ) : null}
                </div>
                <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                  <button
                    type="button"
                    onClick={() => setCcPaymentAmount(centsToInputString(Math.max(0, ccSelectedNetCents)))}
                    className={btnSecondaryCls}
                  >
                    Use Selected Net as Payment
                  </button>
                  <button type="submit" disabled={busy} className={btnEmeraldCls}>
                    <CheckCircle2 className="h-3.5 w-3.5" />
                    Reconcile & {ccPaymentAction === "WRITE_CHECK" ? "Write Check" : ccPaymentAction === "ENTER_BILL" ? "Enter Bill" : "Close"}
                  </button>
                </div>
                {ccLastReconcile ? (
                  <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-2.5 text-xs text-emerald-200">
                    Last reconciliation ({ccLastReconcile.statement_date}):{" "}
                    <strong>{ccLastReconcile.reconciled_txn_count}</strong> txns, net{" "}
                    <strong>{formatCents(ccLastReconcile.net_reconciled_cents)}</strong>, action{" "}
                    <strong>{ccLastReconcile.payment_action}</strong>
                    {ccLastReconcile.payment_amount_cents > 0
                      ? ` (${formatCents(ccLastReconcile.payment_amount_cents)})`
                      : ""}
                    {ccLastReconcile.vendor_bill_number
                      ? ` · Bill ${ccLastReconcile.vendor_bill_number}`
                      : ""}
                  </div>
                ) : null}
              </form>
            </div>

            {/* Register Table */}
            <div className={cardCls}>
              <div className="mb-2 flex items-center justify-between">
                <h3 className="text-xs font-semibold uppercase tracking-wide text-slate-400">
                  Credit Card Register
                </h3>
                <button
                  type="button"
                  onClick={() => {
                    const unreconciled = ccTxns.filter((t) => !t.reconciled).map((t) => t.id);
                    setCcSelectedIds(
                      ccSelectedIds.length === unreconciled.length ? [] : unreconciled
                    );
                  }}
                  className="text-[11px] font-medium text-sky-400 hover:text-sky-300"
                >
                  Toggle All Unreconciled
                </button>
              </div>
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-slate-800 text-[11px] text-slate-400">
                    <tr>
                      <th className="py-2 pr-2 w-8"></th>
                      <th className="py-2 pr-3">Date</th>
                      <th className="py-2 pr-3">Type</th>
                      <th className="py-2 pr-3">Payee</th>
                      <th className="py-2 pr-3">Account</th>
                      <th className="py-2 pr-3">Ref</th>
                      <th className="py-2 pr-3">Status</th>
                      <th className="py-2 text-right">Amount</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {ccTxns.length === 0 ? (
                      <tr>
                        <td colSpan={8} className="py-6 text-center text-slate-500">
                          No credit card transactions recorded for this account yet.
                        </td>
                      </tr>
                    ) : (
                      ccTxns.map((t) => {
                        const checked = ccSelectedIds.includes(t.id);
                        return (
                          <tr key={t.id} className="hover:bg-slate-800/40">
                            <td className="py-2 pr-2">
                              <input
                                type="checkbox"
                                disabled={t.reconciled}
                                checked={checked}
                                onChange={(e) =>
                                  setCcSelectedIds((prev) =>
                                    e.target.checked
                                      ? [...prev, t.id]
                                      : prev.filter((id) => id !== t.id)
                                  )
                                }
                                className="h-3.5 w-3.5 rounded border-slate-700 bg-slate-900 accent-sky-500"
                              />
                            </td>
                            <td className="py-2 pr-3 tabular-nums text-slate-300">{t.txn_date}</td>
                            <td className="py-2 pr-3">
                              <span
                                className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${
                                  t.txn_type === "CREDIT"
                                    ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-300"
                                    : "border-rose-500/40 bg-rose-500/15 text-rose-300"
                                }`}
                              >
                                {t.txn_type}
                              </span>
                            </td>
                            <td className="py-2 pr-3 text-slate-200">{t.payee_name || "—"}</td>
                            <td className="py-2 pr-3 text-slate-400">{t.expense_account_name}</td>
                            <td className="py-2 pr-3 text-slate-400">{t.ref_no || "—"}</td>
                            <td className="py-2 pr-3">
                              {t.reconciled ? (
                                <span className="rounded-full border border-emerald-500/40 bg-emerald-500/15 px-2 py-0.5 text-[10px] text-emerald-300">
                                  Reconciled
                                </span>
                              ) : (
                                <span className="rounded-full border border-amber-500/40 bg-amber-500/15 px-2 py-0.5 text-[10px] text-amber-300">
                                  Unreconciled
                                </span>
                              )}
                            </td>
                            <td
                              className={`py-2 text-right font-medium tabular-nums ${
                                t.txn_type === "CREDIT" ? "text-emerald-300" : "text-slate-100"
                              }`}
                            >
                              {t.txn_type === "CREDIT" ? "-" : ""}
                              {formatCents(t.amount_cents)}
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
        ) : null}

        {/* ── 2. NSF BOUNCED CHECK ── */}
        {activeTab === "NSF_CHECKS" ? (
          <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
            <form onSubmit={handleRecordNsf} className={`${cardCls} xl:col-span-5 space-y-3`}>
              <h2 className="text-sm font-semibold text-slate-100">NSF Bounced Check Wizard</h2>
              <div>
                <label className={labelCls}>Customer Payment to Reverse</label>
                <select className={selectCls} value={nsfPaymentId} onChange={(e) => setNsfPaymentId(e.target.value)} required>
                  <option value="">— Select Payment —</option>
                  {payments.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.payment_number} · {p.customer_name} · {formatCents(p.total_amount_cents)} ({p.payment_date})
                    </option>
                  ))}
                </select>
              </div>
              {selectedNsfPayment ? (
                <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-2.5 text-xs space-y-1">
                  <div className="flex justify-between">
                    <span className="text-slate-400">Customer</span>
                    <span className="text-slate-200 font-medium">{selectedNsfPayment.customer_name}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-slate-400">Original Deposit To</span>
                    <span className="text-slate-300">{selectedNsfPayment.deposit_to_account_name}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-slate-400">Check Amount</span>
                    <span className="text-rose-300 font-semibold tabular-nums">
                      {formatCents(selectedNsfPayment.total_amount_cents)}
                    </span>
                  </div>
                </div>
              ) : null}
              <div className="grid grid-cols-2 gap-2.5">
                <div>
                  <label className={labelCls}>NSF Return Date</label>
                  <input type="date" className={inputCls} value={nsfDate} onChange={(e) => setNsfDate(e.target.value)} required />
                </div>
                <div>
                  <label className={labelCls}>Bank Account (optional)</label>
                  <select className={selectCls} value={nsfBankAccountId} onChange={(e) => setNsfBankAccountId(e.target.value)}>
                    <option value="">Auto (original deposit)</option>
                    {accountOptions(bankAccounts)}
                  </select>
                </div>
                <div>
                  <label className={labelCls}>A/R Account (optional)</label>
                  <select className={selectCls} value={nsfArAccountId} onChange={(e) => setNsfArAccountId(e.target.value)}>
                    <option value="">Auto (A/R)</option>
                    {accountOptions(arAccounts)}
                  </select>
                </div>
                <div />
                <div>
                  <label className={labelCls}>Bank NSF Fee ($)</label>
                  <input type="number" step="0.01" min="0" className={inputCls} placeholder="0.00" value={nsfBankFee} onChange={(e) => setNsfBankFee(e.target.value)} />
                </div>
                <div>
                  <label className={labelCls}>Fee Expense Account</label>
                  <select className={selectCls} value={nsfBankFeeAccountId} onChange={(e) => setNsfBankFeeAccountId(e.target.value)}>
                    <option value="">Auto (Bank Fees)</option>
                    {accountOptions(expenseAccounts)}
                  </select>
                </div>
                <div>
                  <label className={labelCls}>Re-Bill Customer Fee ($)</label>
                  <input type="number" step="0.01" min="0" className={inputCls} placeholder="0.00" value={nsfCustomerFee} onChange={(e) => setNsfCustomerFee(e.target.value)} />
                </div>
                <div>
                  <label className={labelCls}>Fee Income Account</label>
                  <select className={selectCls} value={nsfFeeIncomeAccountId} onChange={(e) => setNsfFeeIncomeAccountId(e.target.value)}>
                    <option value="">Auto (NSF Fee Income)</option>
                    {accountOptions(incomeAccounts)}
                  </select>
                </div>
                <div className="col-span-2">
                  <label className={labelCls}>Memo</label>
                  <input className={inputCls} placeholder="Bank return reason / reference" value={nsfMemo} onChange={(e) => setNsfMemo(e.target.value)} />
                </div>
              </div>
              <button type="submit" disabled={busy || !nsfPaymentId} className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg bg-rose-600 px-3 py-2 text-xs font-medium text-white hover:bg-rose-500 disabled:opacity-50 transition-colors">
                <RotateCcw className="h-3.5 w-3.5" />
                Reverse Payment & Record NSF
              </button>
            </form>

            <div className={`${cardCls} xl:col-span-7`}>
              <h2 className="mb-3 text-sm font-semibold text-slate-100">Bounced Check History</h2>
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-slate-800 text-[11px] text-slate-400">
                    <tr>
                      <th className="py-2 pr-3">NSF Date</th>
                      <th className="py-2 pr-3">Customer</th>
                      <th className="py-2 pr-3 text-right">Check Amt</th>
                      <th className="py-2 pr-3 text-right">Bank Fee</th>
                      <th className="py-2 pr-3 text-right">Re-Billed</th>
                      <th className="py-2 pr-3">Memo</th>
                      <th className="py-2">Artifacts</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {nsfHistory.length === 0 ? (
                      <tr>
                        <td colSpan={7} className="py-6 text-center text-slate-500">
                          No bounced checks recorded yet.
                        </td>
                      </tr>
                    ) : (
                      nsfHistory.map((r) => (
                        <tr key={r.id} className="hover:bg-slate-800/40">
                          <td className="py-2 pr-3 tabular-nums text-slate-300">{r.nsf_date}</td>
                          <td className="py-2 pr-3 font-medium text-slate-200">{r.customer_name}</td>
                          <td className="py-2 pr-3 text-right tabular-nums text-rose-300">
                            {formatCents(r.check_amount_cents)}
                          </td>
                          <td className="py-2 pr-3 text-right tabular-nums text-amber-300">
                            {formatCents(r.bank_nsf_fee_cents, true)}
                          </td>
                          <td className="py-2 pr-3 text-right tabular-nums text-sky-300">
                            {formatCents(r.customer_nsf_fee_cents, true)}
                          </td>
                          <td className="py-2 pr-3 text-slate-400 max-w-[180px] truncate">
                            {r.memo || "—"}
                          </td>
                          <td className="py-2 space-x-1">
                            {r.reversal_je_id ? (
                              <span className="rounded border border-slate-700 bg-slate-800 px-1.5 py-0.5 text-[10px] text-slate-300">
                                Rev JE
                              </span>
                            ) : null}
                            {r.fee_invoice_id ? (
                              <span className="rounded border border-sky-500/40 bg-sky-500/15 px-1.5 py-0.5 text-[10px] text-sky-300">
                                Fee Inv
                              </span>
                            ) : null}
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        ) : null}

        {/* ── 3. AMORTIZATION & DEPRECIATION ── */}
        {activeTab === "AMORTIZATION" ? (
          <div className="space-y-4">
            <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
              <form onSubmit={handleCreateAmortSchedule} className={`${cardCls} xl:col-span-6 space-y-3`}>
                <div className="flex items-center justify-between">
                  <h2 className="text-sm font-semibold text-slate-100">Create Schedule</h2>
                  <select
                    className="rounded-lg border border-slate-800 bg-slate-950 px-2.5 py-1 text-[11px] text-slate-200 focus:border-sky-500 focus:outline-none"
                    value={amortType}
                    onChange={(e) => setAmortType(e.target.value as "PREPAID_EXPENSE" | "DEFERRED_REVENUE")}
                  >
                    <option value="PREPAID_EXPENSE">Prepaid Expense</option>
                    <option value="DEFERRED_REVENUE">Deferred Revenue</option>
                  </select>
                </div>
                <div className="grid grid-cols-2 gap-2.5">
                  <div className="col-span-2">
                    <label className={labelCls}>Schedule Name</label>
                    <input className={inputCls} placeholder="Annual Insurance Prepaid / Annual SaaS Contract" value={amortName} onChange={(e) => setAmortName(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Source Account ({amortType === "PREPAID_EXPENSE" ? "Prepaid Asset" : "Deferred Liability"})</label>
                    <select className={selectCls} value={amortSourceAccountId} onChange={(e) => setAmortSourceAccountId(e.target.value)}>
                      {accountOptions(accounts)}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Target Account ({amortType === "PREPAID_EXPENSE" ? "Expense" : "Revenue"})</label>
                    <select className={selectCls} value={amortTargetAccountId} onChange={(e) => setAmortTargetAccountId(e.target.value)}>
                      {accountOptions(amortType === "PREPAID_EXPENSE" ? expenseAccounts : incomeAccounts)}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Total Amount ($)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} placeholder="12000.00" value={amortTotalAmount} onChange={(e) => setAmortTotalAmount(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Start Date</label>
                    <input type="date" className={inputCls} value={amortStartDate} onChange={(e) => setAmortStartDate(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Term (Months)</label>
                    <input type="number" min="1" max="360" className={inputCls} value={amortMonths} onChange={(e) => setAmortMonths(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Memo</label>
                    <input className={inputCls} placeholder="Optional reference" value={amortMemo} onChange={(e) => setAmortMemo(e.target.value)} />
                  </div>
                </div>
                <button type="submit" disabled={busy} className={btnPrimaryCls}>
                  <Plus className="h-3.5 w-3.5" />
                  Create Amortization Schedule
                </button>
              </form>

              <div className={`${cardCls} xl:col-span-6 space-y-3`}>
                <h2 className="text-sm font-semibold text-slate-100">Batch Post Due Entries</h2>
                <p className="text-xs text-slate-400">
                  Run straight-line amortization for active schedules and optionally include due fixed-asset depreciation through the selected date.
                </p>
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div>
                    <label className={labelCls}>Post Due As Of Date</label>
                    <input type="date" className={inputCls} value={amortAsOfDate} onChange={(e) => setAmortAsOfDate(e.target.value)} />
                  </div>
                  <div className="flex items-end pb-1.5">
                    <label className="flex items-center gap-2 text-xs text-slate-200 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={amortIncludeFixedAssets}
                        onChange={(e) => setAmortIncludeFixedAssets(e.target.checked)}
                        className="h-3.5 w-3.5 rounded border-slate-700 bg-slate-900 accent-amber-500"
                      />
                      Include Fixed Asset Depreciation
                    </label>
                  </div>
                </div>
                <div className="flex flex-wrap gap-2">
                  <button type="button" disabled={busy} onClick={() => void handleRunAmortBatch(true)} className={btnSecondaryCls}>
                    <BarChart3 className="h-3.5 w-3.5" />
                    Dry-Run Preview
                  </button>
                  <button type="button" disabled={busy} onClick={() => void handleRunAmortBatch(false)} className={btnAmberCls}>
                    <CheckCircle2 className="h-3.5 w-3.5" />
                    Post Due Amortization & Depreciation
                  </button>
                </div>

                {amortBatchResult ? (
                  <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3 space-y-2">
                    <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                      <span className="font-semibold text-slate-200">
                        {amortBatchResult.dry_run ? "Dry-Run Preview" : "Posted Result"} (as of {amortBatchResult.as_of_date})
                      </span>
                      <span className="text-slate-400">
                        Amort: <strong className="text-amber-300">{amortBatchResult.amortization_posted_count}</strong> ({formatCents(amortBatchResult.amortization_total_cents)}) · Depr: <strong className="text-sky-300">{amortBatchResult.depreciation_posted_count}</strong> ({formatCents(amortBatchResult.depreciation_total_cents)})
                      </span>
                    </div>
                    {amortBatchResult.items.length > 0 ? (
                      <div className="max-h-40 overflow-y-auto">
                        <table className="w-full text-left text-[11px]">
                          <thead className="text-slate-500 border-b border-slate-800">
                            <tr>
                              <th className="py-1 pr-2">Kind</th>
                              <th className="py-1 pr-2">Name</th>
                              <th className="py-1 pr-2">Period</th>
                              <th className="py-1 text-right">Amount</th>
                            </tr>
                          </thead>
                          <tbody className="divide-y divide-slate-800/60">
                            {amortBatchResult.items.map((item, idx) => (
                              <tr key={`${item.reference_id}-${item.period_date}-${idx}`}>
                                <td className="py-1 pr-2 text-slate-400">{item.kind}</td>
                                <td className="py-1 pr-2 text-slate-200">{item.name}</td>
                                <td className="py-1 pr-2 tabular-nums text-slate-400">{item.period_date}</td>
                                <td className="py-1 text-right tabular-nums text-slate-100">{formatCents(item.amount_cents)}</td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    ) : (
                      <div className="text-[11px] text-slate-500">Nothing due as of {amortBatchResult.as_of_date}.</div>
                    )}
                  </div>
                ) : null}
              </div>
            </div>

            {/* Schedules Table */}
            <div className={cardCls}>
              <h3 className="mb-3 text-xs font-semibold uppercase tracking-wide text-slate-400">
                Amortization Schedules
              </h3>
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-slate-800 text-[11px] text-slate-400">
                    <tr>
                      <th className="py-2 pr-3">Name</th>
                      <th className="py-2 pr-3">Type</th>
                      <th className="py-2 pr-3">Accounts</th>
                      <th className="py-2 pr-3">Progress</th>
                      <th className="py-2 pr-3 text-right">Total</th>
                      <th className="py-2 pr-3 text-right">Remaining</th>
                      <th className="py-2 pr-3">Status</th>
                      <th className="py-2 text-right">Preview</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {amortSchedules.length === 0 ? (
                      <tr>
                        <td colSpan={8} className="py-6 text-center text-slate-500">
                          No amortization schedules created yet.
                        </td>
                      </tr>
                    ) : (
                      amortSchedules.map((s) => {
                        const pct = s.months > 0 ? Math.min(100, (s.posted_months / s.months) * 100) : 0;
                        return (
                          <tr key={s.id} className="hover:bg-slate-800/40">
                            <td className="py-2 pr-3 font-medium text-slate-200">{s.name}</td>
                            <td className="py-2 pr-3">
                              <span className={`rounded-full border px-2 py-0.5 text-[10px] ${
                                s.schedule_type === "PREPAID_EXPENSE"
                                  ? "border-amber-500/40 bg-amber-500/15 text-amber-300"
                                  : "border-sky-500/40 bg-sky-500/15 text-sky-300"
                              }`}>
                                {s.schedule_type === "PREPAID_EXPENSE" ? "Prepaid" : "Deferred"}
                              </span>
                            </td>
                            <td className="py-2 pr-3 text-[11px] text-slate-400">
                              {s.source_account_name} → {s.target_account_name}
                            </td>
                            <td className="py-2 pr-3 w-36">
                              <div className="flex items-center gap-2">
                                <div className="h-1.5 flex-1 rounded-full bg-slate-800 overflow-hidden">
                                  <div className="h-full bg-emerald-500" style={{ width: `${pct}%` }} />
                                </div>
                                <span className="text-[10px] tabular-nums text-slate-400">
                                  {s.posted_months}/{s.months}
                                </span>
                              </div>
                            </td>
                            <td className="py-2 pr-3 text-right tabular-nums text-slate-200">{formatCents(s.total_amount_cents)}</td>
                            <td className="py-2 pr-3 text-right tabular-nums text-amber-300">{formatCents(s.remaining_amount_cents)}</td>
                            <td className="py-2 pr-3">
                              <span className={`rounded-full border px-2 py-0.5 text-[10px] ${
                                s.status === "COMPLETED"
                                  ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-300"
                                  : "border-sky-500/40 bg-sky-500/15 text-sky-300"
                              }`}>
                                {s.status}
                              </span>
                            </td>
                            <td className="py-2 text-right">
                              <button
                                type="button"
                                onClick={() => void handleOpenAmortPreview(s)}
                                className="inline-flex items-center gap-1 rounded-md border border-slate-700 bg-slate-800 px-2 py-1 text-[11px] text-slate-200 hover:bg-slate-700"
                              >
                                <FileText className="h-3 w-3" />
                                Schedule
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
        ) : null}

        {/* ── 4. BATCH INVOICING ── */}
        {activeTab === "BATCH_INVOICING" ? (
          <div className="space-y-4">
            <div className={cardCls}>
              <div className="flex flex-wrap items-center justify-between gap-3 mb-4">
                <h2 className="text-sm font-semibold text-slate-100">Batch Invoice Generator</h2>
                <div className="inline-flex rounded-lg border border-slate-800 bg-slate-950 p-0.5">
                  <button
                    type="button"
                    onClick={() => setBatchMode("SHARED_TEMPLATE")}
                    className={`rounded-md px-3 py-1 text-xs font-medium transition-colors ${
                      batchMode === "SHARED_TEMPLATE"
                        ? "bg-emerald-500/20 text-emerald-300"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Shared Template
                  </button>
                  <button
                    type="button"
                    onClick={() => setBatchMode("UNBILLED_TIME")}
                    className={`rounded-md px-3 py-1 text-xs font-medium transition-colors ${
                      batchMode === "UNBILLED_TIME"
                        ? "bg-sky-500/20 text-sky-300"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Unbilled Time Entries
                  </button>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-2.5 md:grid-cols-6">
                <div>
                  <label className={labelCls}>Invoice Date</label>
                  <input type="date" className={inputCls} value={batchDate} onChange={(e) => setBatchDate(e.target.value)} />
                </div>
                <div>
                  <label className={labelCls}>Due Date</label>
                  <input type="date" className={inputCls} value={batchDueDate} onChange={(e) => setBatchDueDate(e.target.value)} />
                </div>
                <div>
                  <label className={labelCls}>Terms</label>
                  <select className={selectCls} value={batchTerms} onChange={(e) => setBatchTerms(e.target.value)}>
                    {TERMS_OPTIONS.map((t) => (
                      <option key={t} value={t}>{t}</option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className={labelCls}>Tax Rate (%)</label>
                  <input type="number" step="0.01" min="0" className={inputCls} value={batchTaxPct} onChange={(e) => setBatchTaxPct(e.target.value)} />
                </div>
                <div>
                  <label className={labelCls}>A/R Account</label>
                  <select className={selectCls} value={batchArAccountId} onChange={(e) => setBatchArAccountId(e.target.value)}>
                    {accountOptions(arAccounts)}
                  </select>
                </div>
                <div>
                  <label className={labelCls}>Default Income Acct</label>
                  <select className={selectCls} value={batchIncomeAccountId} onChange={(e) => setBatchIncomeAccountId(e.target.value)}>
                    {accountOptions(incomeAccounts)}
                  </select>
                </div>
                <div className="col-span-2 md:col-span-3">
                  <label className={labelCls}>Memo</label>
                  <input className={inputCls} placeholder="Batch billing memo" value={batchMemo} onChange={(e) => setBatchMemo(e.target.value)} />
                </div>
                <div className="col-span-2 md:col-span-2">
                  <label className={labelCls}>Customer Message</label>
                  <input className={inputCls} placeholder="Thank you for your business!" value={batchCustomerMsg} onChange={(e) => setBatchCustomerMsg(e.target.value)} />
                </div>
                <div className="flex items-end pb-1.5">
                  <label className="flex items-center gap-2 text-xs text-slate-200 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={batchPostImmediately}
                      onChange={(e) => setBatchPostImmediately(e.target.checked)}
                      className="h-3.5 w-3.5 rounded border-slate-700 bg-slate-900 accent-emerald-500"
                    />
                    Post immediately
                  </label>
                </div>
              </div>

              {batchMode === "SHARED_TEMPLATE" ? (
                <div className="mt-4 grid grid-cols-1 gap-4 lg:grid-cols-12">
                  {/* Customer Selector */}
                  <div className="lg:col-span-4 rounded-lg border border-slate-800 bg-slate-950/60 p-3">
                    <div className="mb-2 flex items-center justify-between">
                      <span className="text-xs font-semibold text-slate-200">
                        Customers ({batchCustomerIds.length})
                      </span>
                      <div className="space-x-2 text-[11px]">
                        <button
                          type="button"
                          onClick={() => setBatchCustomerIds(customers.map((c) => c.id))}
                          className="text-sky-400 hover:text-sky-300"
                        >
                          All
                        </button>
                        <button
                          type="button"
                          onClick={() => setBatchCustomerIds([])}
                          className="text-slate-400 hover:text-slate-200"
                        >
                          Clear
                        </button>
                      </div>
                    </div>
                    <div className="max-h-56 overflow-y-auto space-y-1">
                      {customers.map((c) => {
                        const checked = batchCustomerIds.includes(c.id);
                        return (
                          <label
                            key={c.id}
                            className={`flex items-center gap-2 rounded-md px-2 py-1 text-xs cursor-pointer ${
                              checked ? "bg-emerald-500/10 text-emerald-200" : "text-slate-300 hover:bg-slate-800/50"
                            }`}
                          >
                            <input
                              type="checkbox"
                              checked={checked}
                              onChange={(e) =>
                                setBatchCustomerIds((prev) =>
                                  e.target.checked ? [...prev, c.id] : prev.filter((id) => id !== c.id)
                                )
                              }
                              className="h-3.5 w-3.5 rounded border-slate-700 bg-slate-900 accent-emerald-500"
                            />
                            <span className="truncate">{c.name}</span>
                          </label>
                        );
                      })}
                    </div>
                  </div>

                  {/* Template Lines */}
                  <div className="lg:col-span-8 rounded-lg border border-slate-800 bg-slate-950/60 p-3 space-y-2">
                    <div className="flex items-center justify-between">
                      <span className="text-xs font-semibold text-slate-200">Shared Template Lines</span>
                      <button
                        type="button"
                        onClick={() =>
                          setBatchLines((prev) => [
                            ...prev,
                            {
                              key: `line-${Date.now()}`,
                              item_id: "",
                              item_name: "",
                              description: "",
                              quantity: "1",
                              unit_price: "0.00",
                              income_account_id: batchIncomeAccountId,
                              class_name: "",
                              is_taxable: false,
                            },
                          ])
                        }
                        className="inline-flex items-center gap-1 text-[11px] font-medium text-sky-400 hover:text-sky-300"
                      >
                        <Plus className="h-3 w-3" /> Add Line
                      </button>
                    </div>
                    <div className="space-y-2">
                      {batchLines.map((line, idx) => (
                        <div key={line.key} className="grid grid-cols-12 gap-2 items-center">
                          <select
                            className={`${selectCls} col-span-3`}
                            value={line.item_id}
                            onChange={(e) => {
                              const item = items.find((i) => i.id === e.target.value);
                              setBatchLines((prev) =>
                                prev.map((l, i) =>
                                  i === idx
                                    ? {
                                        ...l,
                                        item_id: e.target.value,
                                        item_name: item?.name ?? "",
                                        description: item?.description || l.description,
                                        unit_price: item ? centsToInputString(item.sales_price_cents) : l.unit_price,
                                        income_account_id: item?.income_account_id || l.income_account_id,
                                        is_taxable: item?.is_taxable ?? l.is_taxable,
                                      }
                                    : l
                                )
                              );
                            }}
                          >
                            <option value="">Item (optional)</option>
                            {items.map((it) => (
                              <option key={it.id} value={it.id}>{it.name}</option>
                            ))}
                          </select>
                          <input
                            className={`${inputCls} col-span-4`}
                            placeholder="Description"
                            value={line.description}
                            onChange={(e) =>
                              setBatchLines((prev) =>
                                prev.map((l, i) => (i === idx ? { ...l, description: e.target.value } : l))
                              )
                            }
                          />
                          <input
                            type="number"
                            step="0.01"
                            min="0"
                            className={`${inputCls} col-span-1`}
                            placeholder="Qty"
                            value={line.quantity}
                            onChange={(e) =>
                              setBatchLines((prev) =>
                                prev.map((l, i) => (i === idx ? { ...l, quantity: e.target.value } : l))
                              )
                            }
                          />
                          <input
                            type="number"
                            step="0.01"
                            min="0"
                            className={`${inputCls} col-span-2`}
                            placeholder="Price"
                            value={line.unit_price}
                            onChange={(e) =>
                              setBatchLines((prev) =>
                                prev.map((l, i) => (i === idx ? { ...l, unit_price: e.target.value } : l))
                              )
                            }
                          />
                          <label className="col-span-1 flex items-center justify-center gap-1 text-[10px] text-slate-400">
                            <input
                              type="checkbox"
                              checked={line.is_taxable}
                              onChange={(e) =>
                                setBatchLines((prev) =>
                                  prev.map((l, i) => (i === idx ? { ...l, is_taxable: e.target.checked } : l))
                                )
                              }
                              className="h-3 w-3 accent-sky-500"
                            />
                            Tax
                          </label>
                          <button
                            type="button"
                            disabled={batchLines.length <= 1}
                            onClick={() => setBatchLines((prev) => prev.filter((_, i) => i !== idx))}
                            className="col-span-1 flex justify-center text-rose-400 hover:text-rose-300 disabled:opacity-30"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </div>
                      ))}
                    </div>
                  </div>
                </div>
              ) : (
                <div className="mt-4 rounded-lg border border-sky-500/30 bg-sky-500/10 p-3 text-xs text-sky-200">
                  Groups all unbilled time entries across customers and generates one invoice per customer. Optionally run a Dry-Run Preview first to verify counts and amounts.
                </div>
              )}

              <div className="mt-4 flex flex-wrap gap-2">
                <button type="button" disabled={busy} onClick={() => void handleRunBatchInvoicing(true)} className={btnSecondaryCls}>
                  <BarChart3 className="h-3.5 w-3.5" />
                  Dry-Run Preview
                </button>
                <button type="button" disabled={busy} onClick={() => void handleRunBatchInvoicing(false)} className={btnEmeraldCls}>
                  <FilePlus2 className="h-3.5 w-3.5" />
                  Generate Invoices
                </button>
              </div>
            </div>

            {batchResult ? (
              <div className={cardCls}>
                <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                  <h3 className="text-xs font-semibold uppercase tracking-wide text-slate-400">
                    {batchResult.dry_run ? "Dry-Run Preview" : "Generated Invoices"} ({batchResult.mode})
                  </h3>
                  <span className="text-xs text-slate-300">
                    <strong>{batchResult.invoice_count}</strong> invoice(s) · Total{" "}
                    <strong className="text-emerald-300">{formatCents(batchResult.total_billed_cents)}</strong>
                  </span>
                </div>
                <div className="overflow-x-auto">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-slate-800 text-[11px] text-slate-400">
                      <tr>
                        <th className="py-2 pr-3">Customer</th>
                        <th className="py-2 pr-3">Invoice #</th>
                        <th className="py-2 pr-3 text-right">Lines</th>
                        <th className="py-2 pr-3 text-right">Subtotal</th>
                        <th className="py-2 pr-3 text-right">Tax</th>
                        <th className="py-2 text-right">Total</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/70">
                      {batchResult.invoices.map((row) => (
                        <tr key={`${row.customer_id}-${row.invoice_number ?? "dry"}`}>
                          <td className="py-2 pr-3 font-medium text-slate-200">{row.customer_name}</td>
                          <td className="py-2 pr-3 tabular-nums text-sky-300">{row.invoice_number ?? "(preview)"}</td>
                          <td className="py-2 pr-3 text-right tabular-nums text-slate-400">{row.line_count}</td>
                          <td className="py-2 pr-3 text-right tabular-nums text-slate-300">{formatCents(row.subtotal_cents)}</td>
                          <td className="py-2 pr-3 text-right tabular-nums text-slate-400">{formatCents(row.tax_cents)}</td>
                          <td className="py-2 text-right tabular-nums font-medium text-emerald-300">{formatCents(row.total_cents)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            ) : null}
          </div>
        ) : null}

        {/* ── 5. CONSOLIDATED REPORTS ── */}
        {activeTab === "CONSOLIDATED" ? (
          <div className="space-y-4">
            <div className={`${cardCls} space-y-4`}>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h2 className="text-sm font-semibold text-slate-100">Consolidated Multi-Company Financials</h2>
                  <p className="text-xs text-slate-400">
                    Combines the active company database with any additional read-only <code className="text-sky-300">.db</code> company files and applies intercompany eliminations.
                  </p>
                </div>
                <div className="inline-flex rounded-lg border border-slate-800 bg-slate-950 p-0.5">
                  {(["ACCRUAL", "CASH"] as const).map((b) => (
                    <button
                      key={b}
                      type="button"
                      onClick={() => setConsBasis(b)}
                      className={`rounded-md px-2.5 py-1 text-[11px] font-medium ${
                        consBasis === b ? "bg-sky-500/20 text-sky-300" : "text-slate-400 hover:text-slate-200"
                      }`}
                    >
                      {b === "ACCRUAL" ? "Accrual" : "Cash"}
                    </button>
                  ))}
                </div>
              </div>

              <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
                <div>
                  <label className={labelCls}>P&L Start Date</label>
                  <input type="date" className={inputCls} value={consStartDate} onChange={(e) => setConsStartDate(e.target.value)} />
                </div>
                <div>
                  <label className={labelCls}>P&L End Date</label>
                  <input type="date" className={inputCls} value={consEndDate} onChange={(e) => setConsEndDate(e.target.value)} />
                </div>
                <div>
                  <label className={labelCls}>Balance Sheet As Of Date</label>
                  <input type="date" className={inputCls} value={consAsOfDate} onChange={(e) => setConsAsOfDate(e.target.value)} />
                </div>
              </div>

              <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                {/* Additional DB Paths */}
                <div className="rounded-lg border border-slate-800 bg-slate-950/60 p-3 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold text-slate-200">Additional Company .db Paths</span>
                    <button
                      type="button"
                      onClick={() => setConsDbPaths((prev) => [...prev, ""])}
                      className="inline-flex items-center gap-1 text-[11px] font-medium text-sky-400 hover:text-sky-300"
                    >
                      <Plus className="h-3 w-3" /> Add File
                    </button>
                  </div>
                  {consDbPaths.map((p, idx) => (
                    <div key={idx} className="flex items-center gap-2">
                      <input
                        className={inputCls}
                        placeholder="/path/to/subsidiary.db"
                        value={p}
                        onChange={(e) =>
                          setConsDbPaths((prev) => prev.map((val, i) => (i === idx ? e.target.value : val)))
                        }
                      />
                      <button
                        type="button"
                        onClick={() => setConsDbPaths((prev) => prev.filter((_, i) => i !== idx))}
                        className="text-rose-400 hover:text-rose-300"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))}
                  {consDbPaths.length === 0 ? (
                    <p className="text-[11px] text-slate-500">Only active company will be included.</p>
                  ) : null}
                </div>

                {/* Eliminations */}
                <div className="rounded-lg border border-slate-800 bg-slate-950/60 p-3 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold text-slate-200">
                      Intercompany Eliminations <span className="font-normal text-slate-500">(use negative to reduce)</span>
                    </span>
                    <button
                      type="button"
                      onClick={() =>
                        setConsEliminations((prev) => [
                          ...prev,
                          { key: `elim-${Date.now()}`, account_code: "", description: "", amount: "" },
                        ])
                      }
                      className="inline-flex items-center gap-1 text-[11px] font-medium text-amber-400 hover:text-amber-300"
                    >
                      <Plus className="h-3 w-3" /> Add Elimination
                    </button>
                  </div>
                  {consEliminations.map((el, idx) => (
                    <div key={el.key} className="grid grid-cols-12 gap-2 items-center">
                      <input
                        className={`${inputCls} col-span-3`}
                        placeholder="Acct code"
                        value={el.account_code}
                        onChange={(e) =>
                          setConsEliminations((prev) =>
                            prev.map((x, i) => (i === idx ? { ...x, account_code: e.target.value } : x))
                          )
                        }
                      />
                      <input
                        className={`${inputCls} col-span-5`}
                        placeholder="Description"
                        value={el.description}
                        onChange={(e) =>
                          setConsEliminations((prev) =>
                            prev.map((x, i) => (i === idx ? { ...x, description: e.target.value } : x))
                          )
                        }
                      />
                      <input
                        type="number"
                        step="0.01"
                        className={`${inputCls} col-span-3`}
                        placeholder="-5000.00"
                        value={el.amount}
                        onChange={(e) =>
                          setConsEliminations((prev) =>
                            prev.map((x, i) => (i === idx ? { ...x, amount: e.target.value } : x))
                          )
                        }
                      />
                      <button
                        type="button"
                        onClick={() => setConsEliminations((prev) => prev.filter((_, i) => i !== idx))}
                        className="col-span-1 flex justify-center text-rose-400 hover:text-rose-300"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))}
                  {consEliminations.length === 0 ? (
                    <p className="text-[11px] text-slate-500">No intercompany eliminations configured.</p>
                  ) : null}
                </div>
              </div>

              <button type="button" disabled={busy} onClick={() => void handleGenerateConsolidated()} className={btnPrimaryCls}>
                <Building2 className="h-3.5 w-3.5" />
                Generate Consolidated Statements
              </button>
            </div>

            {consReport ? (
              <div className="space-y-4">
                <div className="grid grid-cols-2 gap-3 md:grid-cols-5">
                  <KpiCard label="Companies" value={String(consReport.companies.length)} sub={`${consReport.basis} basis`} />
                  <KpiCard label="Consolidated Net Income" value={formatCents(consReport.pl_net_income_cents)} tone={consReport.pl_net_income_cents >= 0 ? "emerald" : "rose"} />
                  <KpiCard label="Total Assets" value={formatCents(consReport.bs_total_assets_cents)} tone="sky" />
                  <KpiCard label="Total Liab. & Equity" value={formatCents(consReport.bs_total_liabilities_and_equity_cents)} tone={consReport.bs_balanced ? "emerald" : "rose"} sub={consReport.bs_balanced ? "Balanced" : "Out of balance"} />
                  <KpiCard label="Eliminations" value={String(consReport.total_eliminations_count)} tone="amber" />
                </div>

                {/* Side-by-side Consolidated P&L and Balance Sheet */}
                <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
                  {/* P&L */}
                  <div className={cardCls}>
                    <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-slate-400">
                      Consolidated Profit & Loss ({consReport.start_date} → {consReport.end_date})
                    </h3>
                    <div className="overflow-x-auto">
                      <table className="w-full text-left text-[11px]">
                        <thead className="border-b border-slate-800 text-slate-400">
                          <tr>
                            <th className="py-1.5 pr-2">Account</th>
                            {consReport.companies.map((c) => (
                              <th key={c.company_id} className="py-1.5 pr-2 text-right whitespace-nowrap">
                                {c.company_name}
                              </th>
                            ))}
                            <th className="py-1.5 pr-2 text-right text-amber-300">Elim.</th>
                            <th className="py-1.5 text-right text-emerald-300">Total</th>
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-800/60">
                          {consReport.pl_rows.map((r) => (
                            <tr key={r.account_code}>
                              <td className="py-1.5 pr-2 text-slate-200 whitespace-nowrap">
                                <span className="text-slate-500 mr-1">{r.account_code}</span>
                                {r.account_name}
                              </td>
                              {r.company_amounts_cents.map((amt, i) => (
                                <td key={i} className="py-1.5 pr-2 text-right tabular-nums text-slate-300">
                                  {formatCents(amt, true)}
                                </td>
                              ))}
                              <td className="py-1.5 pr-2 text-right tabular-nums text-amber-300">
                                {formatCents(r.elimination_cents, true)}
                              </td>
                              <td className="py-1.5 text-right tabular-nums font-medium text-slate-100">
                                {formatCents(r.consolidated_cents)}
                              </td>
                            </tr>
                          ))}
                          <tr className="border-t border-slate-700 bg-slate-800/50 font-semibold">
                            <td className="py-2 pr-2 text-slate-100" colSpan={consReport.companies.length + 2}>
                              Net Income (Income {formatCents(consReport.pl_total_income_cents)} − Exp {formatCents(consReport.pl_total_expense_cents)})
                            </td>
                            <td className={`py-2 text-right tabular-nums ${consReport.pl_net_income_cents >= 0 ? "text-emerald-300" : "text-rose-300"}`}>
                              {formatCents(consReport.pl_net_income_cents)}
                            </td>
                          </tr>
                        </tbody>
                      </table>
                    </div>
                  </div>

                  {/* Balance Sheet */}
                  <div className={cardCls}>
                    <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-slate-400">
                      Consolidated Balance Sheet (as of {consReport.as_of_date})
                    </h3>
                    <div className="overflow-x-auto">
                      <table className="w-full text-left text-[11px]">
                        <thead className="border-b border-slate-800 text-slate-400">
                          <tr>
                            <th className="py-1.5 pr-2">Account</th>
                            {consReport.companies.map((c) => (
                              <th key={c.company_id} className="py-1.5 pr-2 text-right whitespace-nowrap">
                                {c.company_name}
                              </th>
                            ))}
                            <th className="py-1.5 pr-2 text-right text-amber-300">Elim.</th>
                            <th className="py-1.5 text-right text-sky-300">Total</th>
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-800/60">
                          {consReport.bs_rows.map((r) => (
                            <tr key={r.account_code}>
                              <td className="py-1.5 pr-2 text-slate-200 whitespace-nowrap">
                                <span className="text-slate-500 mr-1">{r.account_code}</span>
                                {r.account_name}
                              </td>
                              {r.company_amounts_cents.map((amt, i) => (
                                <td key={i} className="py-1.5 pr-2 text-right tabular-nums text-slate-300">
                                  {formatCents(amt, true)}
                                </td>
                              ))}
                              <td className="py-1.5 pr-2 text-right tabular-nums text-amber-300">
                                {formatCents(r.elimination_cents, true)}
                              </td>
                              <td className="py-1.5 text-right tabular-nums font-medium text-slate-100">
                                {formatCents(r.consolidated_cents)}
                              </td>
                            </tr>
                          ))}
                          <tr className="border-t border-slate-700 bg-slate-800/50 font-semibold">
                            <td className="py-2 pr-2 text-slate-100" colSpan={consReport.companies.length + 2}>
                              Total Assets / Total L&E ({formatCents(consReport.bs_total_liabilities_cents)} + {formatCents(consReport.bs_total_equity_cents)})
                            </td>
                            <td className="py-2 text-right tabular-nums text-sky-300">
                              {formatCents(consReport.bs_total_assets_cents)}
                            </td>
                          </tr>
                        </tbody>
                      </table>
                    </div>
                  </div>
                </div>
              </div>
            ) : null}
          </div>
        ) : null}

        {/* ── 6. CUSTOMER RETAINERS ── */}
        {activeTab === "RETAINERS" ? (
          <div className="space-y-4">
            <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
              <form onSubmit={handleRecordRetainer} className={`${cardCls} space-y-3`}>
                <h2 className="text-sm font-semibold text-slate-100">Deposit Customer Retainer</h2>
                <div className="grid grid-cols-2 gap-2.5">
                  <div className="col-span-2">
                    <label className={labelCls}>Customer</label>
                    <select className={selectCls} value={retCustomerId} onChange={(e) => setRetCustomerId(e.target.value)} required>
                      {customers.map((c) => (
                        <option key={c.id} value={c.id}>{c.name}</option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Received Date</label>
                    <input type="date" className={inputCls} value={retDate} onChange={(e) => setRetDate(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Deposit Amount ($)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} placeholder="0.00" value={retAmount} onChange={(e) => setRetAmount(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Trust / Bank Account</label>
                    <select className={selectCls} value={retBankAccountId} onChange={(e) => setRetBankAccountId(e.target.value)}>
                      {accountOptions(bankAccounts)}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Retainer Liability Account</label>
                    <select className={selectCls} value={retLiabilityAccountId} onChange={(e) => setRetLiabilityAccountId(e.target.value)}>
                      {accountOptions(liabilityAccounts)}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Reference #</label>
                    <input className={inputCls} placeholder="Check / wire #" value={retRefNo} onChange={(e) => setRetRefNo(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Memo</label>
                    <input className={inputCls} placeholder="Trust agreement memo" value={retMemo} onChange={(e) => setRetMemo(e.target.value)} />
                  </div>
                </div>
                <button type="submit" disabled={busy} className={btnEmeraldCls}>
                  <Wallet className="h-3.5 w-3.5" />
                  Record Retainer Deposit
                </button>
              </form>

              <form onSubmit={handleApplyDrawdown} className={`${cardCls} space-y-3`}>
                <h2 className="text-sm font-semibold text-slate-100">Apply Retainer Drawdown</h2>
                <div className="grid grid-cols-2 gap-2.5">
                  <div className="col-span-2">
                    <label className={labelCls}>Retainer</label>
                    <select className={selectCls} value={drawRetainerId} onChange={(e) => setDrawRetainerId(e.target.value)} required>
                      <option value="">— Select Retainer —</option>
                      {retainers.map((r) => (
                        <option key={r.id} value={r.id}>
                          {r.retainer_number} · {r.customer_name} · Rem: {formatCents(r.remaining_cents)}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Drawdown Date</label>
                    <input type="date" className={inputCls} value={drawDate} onChange={(e) => setDrawDate(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>
                      Amount ($) {selectedDrawRetainer ? `(max ${formatCents(selectedDrawRetainer.remaining_cents)})` : ""}
                    </label>
                    <input type="number" step="0.01" min="0" className={inputCls} placeholder="0.00" value={drawAmount} onChange={(e) => setDrawAmount(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Link Open Invoice (optional)</label>
                    <select className={selectCls} value={drawInvoiceId} onChange={(e) => setDrawInvoiceId(e.target.value)}>
                      <option value="">— Standalone Offset —</option>
                      {openInvoicesForRetainerCustomer.map((inv) => (
                        <option key={inv.id} value={inv.id}>
                          {inv.invoice_number} · Due {formatCents(inv.balance_due_cents)}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Offset Account (if no invoice)</label>
                    <select className={selectCls} disabled={Boolean(drawInvoiceId)} value={drawOffsetAccountId} onChange={(e) => setDrawOffsetAccountId(e.target.value)}>
                      {accountOptions(accounts)}
                    </select>
                  </div>
                  <div className="col-span-2">
                    <label className={labelCls}>Memo</label>
                    <input className={inputCls} placeholder="Drawdown description" value={drawMemo} onChange={(e) => setDrawMemo(e.target.value)} />
                  </div>
                </div>
                <button type="submit" disabled={busy || !drawRetainerId} className={btnPrimaryCls}>
                  <DollarSign className="h-3.5 w-3.5" />
                  Apply Drawdown
                </button>
              </form>
            </div>

            <div className={cardCls}>
              <h3 className="mb-3 text-xs font-semibold uppercase tracking-wide text-slate-400">
                Retainer Balances
              </h3>
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-slate-800 text-[11px] text-slate-400">
                    <tr>
                      <th className="py-2 pr-3">Retainer #</th>
                      <th className="py-2 pr-3">Customer</th>
                      <th className="py-2 pr-3">Received</th>
                      <th className="py-2 pr-3 text-right">Original</th>
                      <th className="py-2 pr-3 text-right">Drawn</th>
                      <th className="py-2 pr-3 text-right">Remaining</th>
                      <th className="py-2 pr-3">Status</th>
                      <th className="py-2 text-right">Statement</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {retainers.length === 0 ? (
                      <tr>
                        <td colSpan={8} className="py-6 text-center text-slate-500">
                          No customer retainers recorded yet.
                        </td>
                      </tr>
                    ) : (
                      retainers.map((r) => (
                        <tr key={r.id} className="hover:bg-slate-800/40">
                          <td className="py-2 pr-3 font-medium text-sky-300 tabular-nums">{r.retainer_number}</td>
                          <td className="py-2 pr-3 text-slate-200">{r.customer_name}</td>
                          <td className="py-2 pr-3 tabular-nums text-slate-400">{r.received_date}</td>
                          <td className="py-2 pr-3 text-right tabular-nums text-slate-200">{formatCents(r.original_amount_cents)}</td>
                          <td className="py-2 pr-3 text-right tabular-nums text-amber-300">{formatCents(r.drawn_amount_cents)}</td>
                          <td className="py-2 pr-3 text-right tabular-nums font-semibold text-emerald-300">{formatCents(r.remaining_cents)}</td>
                          <td className="py-2 pr-3">
                            <span className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${
                              r.status === "EXHAUSTED"
                                ? "border-slate-700 bg-slate-800 text-slate-400"
                                : "border-emerald-500/40 bg-emerald-500/15 text-emerald-300"
                            }`}>
                              {r.status}
                            </span>
                          </td>
                          <td className="py-2 text-right">
                            <button
                              type="button"
                              onClick={() => void handleOpenRetainerStatement(r.id)}
                              className="inline-flex items-center gap-1 rounded-md border border-slate-700 bg-slate-800 px-2 py-1 text-[11px] text-slate-200 hover:bg-slate-700"
                            >
                              <Printer className="h-3 w-3" />
                              Activity
                            </button>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        ) : null}

        {/* ── 7. JOB WIP & CHANGE ORDERS ── */}
        {activeTab === "JOB_WIP" ? (
          <div className="space-y-4">
            <div className="flex flex-wrap items-end gap-3">
              <div className="w-full max-w-xs">
                <label className={labelCls}>Customer / Job</label>
                <select className={selectCls} value={wipJobId} onChange={(e) => setWipJobId(e.target.value)}>
                  {customers.map((c) => (
                    <option key={c.id} value={c.id}>{c.name}</option>
                  ))}
                </select>
              </div>
              <div>
                <label className={labelCls}>As Of Date</label>
                <input type="date" className={inputCls} value={wipAsOfDate} onChange={(e) => setWipAsOfDate(e.target.value)} />
              </div>
              <button type="button" disabled={busy || !wipJobId} onClick={() => void loadJobWip()} className={btnSecondaryCls}>
                <RefreshCw className="h-3.5 w-3.5" />
                Refresh WIP
              </button>
              {wipReport ? (
                <span className={`ml-auto rounded-full border px-3 py-1 text-xs font-semibold ${wipBillingBadgeClasses(wipReport.billing_status)}`}>
                  {wipReport.billing_status.replace("_", " ")} · {formatCents(wipReport.over_under_billing_cents)}
                </span>
              ) : null}
            </div>

            {wipReport ? (
              <div className="space-y-3">
                <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
                  <KpiCard label="Original Est. Revenue" value={formatCents(wipReport.original_estimated_revenue_cents)} sub={`Est. Cost: ${formatCents(wipReport.original_estimated_cost_cents)}`} />
                  <KpiCard label="Approved Change Orders" value={formatCents(wipReport.approved_co_revenue_cents)} sub={`${wipReport.approved_co_count} approved · ${wipReport.pending_co_count} pending · Cost Δ ${formatCents(wipReport.approved_co_cost_cents)}`} tone="sky" />
                  <KpiCard label="Revised Contract" value={formatCents(wipReport.revised_estimated_revenue_cents)} sub={`Revised Cost: ${formatCents(wipReport.revised_estimated_cost_cents)}`} tone="emerald" />
                  <KpiCard label="Actual Cost To Date" value={formatCents(wipReport.actual_total_cost_cents)} sub={`Remaining: ${formatCents(wipReport.estimated_remaining_cost_cents)}`} tone="amber" />
                </div>

                {/* % Complete Bar & Earned Revenue */}
                <div className={cardCls}>
                  <div className="flex flex-wrap items-center justify-between gap-2 mb-2">
                    <div className="text-xs font-semibold text-slate-200">
                      Percent Complete: <span className="text-sky-300 tabular-nums">{wipReport.percent_complete.toFixed(1)}%</span>
                    </div>
                    <div className="text-xs text-slate-400">
                      Earned Revenue WIP: <strong className="text-emerald-300 tabular-nums">{formatCents(wipReport.earned_revenue_wip_cents)}</strong> · Billed: <strong className="text-slate-200 tabular-nums">{formatCents(wipReport.actual_billed_revenue_cents)}</strong> · Margin Variance: <strong className={`tabular-nums ${wipReport.margin_variance_cents >= 0 ? "text-emerald-300" : "text-rose-300"}`}>{formatCents(wipReport.margin_variance_cents)}</strong>
                    </div>
                  </div>
                  <div className="h-3 w-full overflow-hidden rounded-full bg-slate-800">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-sky-500 to-emerald-400 transition-all"
                      style={{ width: `${Math.max(0, Math.min(100, wipReport.percent_complete))}%` }}
                    />
                  </div>
                  <div className="mt-2.5 flex flex-wrap gap-4 text-[11px] text-slate-400">
                    <span>Bills: {formatCents(wipReport.actual_bill_cost_cents)}</span>
                    <span>Disbursements: {formatCents(wipReport.actual_disbursement_cost_cents)}</span>
                    <span>Billable Exp.: {formatCents(wipReport.actual_billable_expense_cost_cents)}</span>
                    <span>Journal Entries: {formatCents(wipReport.actual_je_cost_cents)}</span>
                    <span>Est. Margin: {formatCents(wipReport.estimated_gross_margin_cents)}</span>
                    <span>Actual Margin: {formatCents(wipReport.actual_gross_margin_cents)}</span>
                    <span>Unbilled Exp.: {formatCents(wipReport.unbilled_billable_expense_cents)}</span>
                  </div>
                </div>
              </div>
            ) : null}

            <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
              {/* Budget Editor */}
              <form onSubmit={handleSaveJobBudget} className={`${cardCls} xl:col-span-5 space-y-3`}>
                <h2 className="text-sm font-semibold text-slate-100">Job Cost Budget Editor</h2>
                <div className="grid grid-cols-2 gap-2.5">
                  <div>
                    <label className={labelCls}>Est. Revenue ($)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} value={budgetRev} onChange={(e) => setBudgetRev(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Est. Total Cost ($)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} value={budgetCost} onChange={(e) => setBudgetCost(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Est. Labor ($)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} value={budgetLabor} onChange={(e) => setBudgetLabor(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Est. Materials ($)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} value={budgetMaterials} onChange={(e) => setBudgetMaterials(e.target.value)} />
                  </div>
                  <div className="col-span-2">
                    <label className={labelCls}>Est. Subcontractor ($)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} value={budgetSub} onChange={(e) => setBudgetSub(e.target.value)} />
                  </div>
                  <div className="col-span-2">
                    <label className={labelCls}>Notes</label>
                    <input className={inputCls} placeholder="Scope / assumptions" value={budgetNotes} onChange={(e) => setBudgetNotes(e.target.value)} />
                  </div>
                </div>
                <button type="submit" disabled={busy || !wipJobId} className={btnPrimaryCls}>
                  <CheckCircle2 className="h-3.5 w-3.5" />
                  Save Job Budget
                </button>
              </form>

              {/* Change Orders */}
              <div className={`${cardCls} xl:col-span-7 space-y-3`}>
                <h2 className="text-sm font-semibold text-slate-100">Change Orders</h2>
                <form onSubmit={handleCreateChangeOrder} className="grid grid-cols-2 gap-2.5 md:grid-cols-6 rounded-lg border border-slate-800 bg-slate-950/60 p-3">
                  <div>
                    <label className={labelCls}>CO # (auto)</label>
                    <input className={inputCls} placeholder="CO-001" value={coNumber} onChange={(e) => setCoNumber(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Date</label>
                    <input type="date" className={inputCls} value={coDate} onChange={(e) => setCoDate(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Revenue Δ ($)</label>
                    <input type="number" step="0.01" className={inputCls} placeholder="0.00" value={coRevDelta} onChange={(e) => setCoRevDelta(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Cost Δ ($)</label>
                    <input type="number" step="0.01" className={inputCls} placeholder="0.00" value={coCostDelta} onChange={(e) => setCoCostDelta(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Status</label>
                    <select className={selectCls} value={coStatus} onChange={(e) => setCoStatus(e.target.value as "APPROVED" | "PENDING" | "REJECTED")}>
                      <option value="APPROVED">Approved</option>
                      <option value="PENDING">Pending</option>
                      <option value="REJECTED">Rejected</option>
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Approved By</label>
                    <input className={inputCls} placeholder="Client name" value={coApprovedBy} onChange={(e) => setCoApprovedBy(e.target.value)} />
                  </div>
                  <div className="col-span-2 md:col-span-4">
                    <input className={inputCls} placeholder="Change order description..." value={coDesc} onChange={(e) => setCoDesc(e.target.value)} required />
                  </div>
                  <div className="col-span-2 flex justify-end">
                    <button type="submit" disabled={busy || !wipJobId} className={btnEmeraldCls}>
                      <Plus className="h-3.5 w-3.5" /> Add Change Order
                    </button>
                  </div>
                </form>

                <div className="overflow-x-auto">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-slate-800 text-[11px] text-slate-400">
                      <tr>
                        <th className="py-2 pr-3">CO #</th>
                        <th className="py-2 pr-3">Date</th>
                        <th className="py-2 pr-3">Description</th>
                        <th className="py-2 pr-3 text-right">Rev Δ</th>
                        <th className="py-2 pr-3 text-right">Cost Δ</th>
                        <th className="py-2">Status</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/70">
                      {changeOrders.length === 0 ? (
                        <tr>
                          <td colSpan={6} className="py-5 text-center text-slate-500">
                            No change orders for this job yet.
                          </td>
                        </tr>
                      ) : (
                        changeOrders.map((co) => (
                          <tr key={co.id}>
                            <td className="py-2 pr-3 font-medium text-sky-300 tabular-nums">{co.co_number}</td>
                            <td className="py-2 pr-3 tabular-nums text-slate-400">{co.order_date}</td>
                            <td className="py-2 pr-3 text-slate-200">{co.description}</td>
                            <td className="py-2 pr-3 text-right tabular-nums text-emerald-300">{formatCents(co.revenue_delta_cents)}</td>
                            <td className="py-2 pr-3 text-right tabular-nums text-amber-300">{formatCents(co.cost_delta_cents)}</td>
                            <td className="py-2">
                              <span className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${coStatusBadgeClasses(co.status)}`}>
                                {co.status}
                              </span>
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
        ) : null}

        {/* ── 8. BILLABLE MARKUP ── */}
        {activeTab === "BILLABLE_MARKUP" ? (
          <div className="space-y-4">
            <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
              <form onSubmit={handleRecordBillableExpense} className={`${cardCls} xl:col-span-5 space-y-3`}>
                <h2 className="text-sm font-semibold text-slate-100">Log Billable Expense w/ Markup</h2>
                <div className="grid grid-cols-2 gap-2.5">
                  <div>
                    <label className={labelCls}>Customer / Job</label>
                    <select className={selectCls} value={beJobId} onChange={(e) => setBeJobId(e.target.value)} required>
                      {customers.map((c) => (
                        <option key={c.id} value={c.id}>{c.name}</option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Vendor (optional)</label>
                    <select className={selectCls} value={beVendorId} onChange={(e) => setBeVendorId(e.target.value)}>
                      <option value="">— None —</option>
                      {vendors.map((v) => (
                        <option key={v.id} value={v.id}>{v.name}</option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Date</label>
                    <input type="date" className={inputCls} value={beDate} onChange={(e) => setBeDate(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Source Ref</label>
                    <input className={inputCls} placeholder="PO / receipt #" value={beSourceRef} onChange={(e) => setBeSourceRef(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Expense Account</label>
                    <select className={selectCls} value={beExpenseAccountId} onChange={(e) => setBeExpenseAccountId(e.target.value)}>
                      {accountOptions(expenseAccounts)}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Income Account</label>
                    <select className={selectCls} value={beIncomeAccountId} onChange={(e) => setBeIncomeAccountId(e.target.value)}>
                      {accountOptions(incomeAccounts)}
                    </select>
                  </div>
                  <div className="col-span-2">
                    <label className={labelCls}>Description</label>
                    <input className={inputCls} placeholder="Materials, permits, pass-through costs..." value={beDesc} onChange={(e) => setBeDesc(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Cost ($)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} placeholder="0.00" value={beCost} onChange={(e) => setBeCost(e.target.value)} required />
                  </div>
                  <div>
                    <label className={labelCls}>Markup %</label>
                    <input type="number" step="0.1" min="0" className={inputCls} value={beMarkupPct} onChange={(e) => setBeMarkupPct(e.target.value)} />
                  </div>
                </div>
                {/* Live Billable Preview */}
                <div className="flex items-center justify-between rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs">
                  <span className="text-amber-200">
                    Live Billable Preview ({liveBeMarkup.toFixed(1)}% markup)
                  </span>
                  <span className="font-semibold tabular-nums text-amber-300">
                    {formatCents(liveBeBillableCents)}
                  </span>
                </div>
                <button type="submit" disabled={busy} className={btnPrimaryCls}>
                  <Plus className="h-3.5 w-3.5" />
                  Log Billable Expense
                </button>
              </form>

              {/* Invoice Selected Panel */}
              <div className={`${cardCls} xl:col-span-7 space-y-3`}>
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <h2 className="text-sm font-semibold text-slate-100">Create Invoice from Selected</h2>
                  <span className="rounded-full border border-slate-700 bg-slate-800 px-2.5 py-0.5 text-[11px] text-slate-300">
                    {selectedBillableSummary.count} selected · Cost {formatCents(selectedBillableSummary.costCents)} →{" "}
                    <strong className="text-emerald-300">{formatCents(selectedBillableSummary.billableCents)}</strong>
                  </span>
                </div>
                <div className="grid grid-cols-2 gap-2.5 md:grid-cols-4">
                  <div>
                    <label className={labelCls}>Invoice Date</label>
                    <input type="date" className={inputCls} value={beInvDate} onChange={(e) => setBeInvDate(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Due Date</label>
                    <input type="date" className={inputCls} value={beInvDueDate} onChange={(e) => setBeInvDueDate(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Terms</label>
                    <select className={selectCls} value={beInvTerms} onChange={(e) => setBeInvTerms(e.target.value)}>
                      {TERMS_OPTIONS.map((t) => (
                        <option key={t} value={t}>{t}</option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Tax Rate (%)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} value={beInvTaxPct} onChange={(e) => setBeInvTaxPct(e.target.value)} />
                  </div>
                  <div className="col-span-2">
                    <label className={labelCls}>Memo</label>
                    <input className={inputCls} placeholder="Reimbursable expenses" value={beInvMemo} onChange={(e) => setBeInvMemo(e.target.value)} />
                  </div>
                  <div className="col-span-2">
                    <label className={labelCls}>Customer Message</label>
                    <input className={inputCls} placeholder="Optional message" value={beInvMsg} onChange={(e) => setBeInvMsg(e.target.value)} />
                  </div>
                </div>
                <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                  <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={beInvPostNow}
                      onChange={(e) => setBeInvPostNow(e.target.checked)}
                      className="h-3.5 w-3.5 rounded border-slate-700 bg-slate-900 accent-emerald-500"
                    />
                    Post invoice immediately
                  </label>
                  <button
                    type="button"
                    disabled={busy || selectedBillableSummary.count === 0}
                    onClick={() => void handleInvoiceSelectedBillables()}
                    className={btnEmeraldCls}
                  >
                    <FilePlus2 className="h-3.5 w-3.5" />
                    Create Invoice from Selected
                  </button>
                </div>
                {selectedBillableSummary.uniqueJobs.length > 1 ? (
                  <div className="rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-200">
                    Selected items span multiple jobs. Please select expenses for one customer/job at a time.
                  </div>
                ) : null}
              </div>
            </div>

            <div className={cardCls}>
              <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-3">
                  <select
                    className="rounded-lg border border-slate-800 bg-slate-950 px-2.5 py-1 text-xs text-slate-200"
                    value={billableFilterJobId}
                    onChange={(e) => setBillableFilterJobId(e.target.value)}
                  >
                    <option value="">All Customers / Jobs</option>
                    {customers.map((c) => (
                      <option key={c.id} value={c.id}>{c.name}</option>
                    ))}
                  </select>
                  <label className="flex items-center gap-1.5 text-xs text-slate-300 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={billableOnlyUnbilled}
                      onChange={(e) => setBillableOnlyUnbilled(e.target.checked)}
                      className="h-3.5 w-3.5 accent-sky-500"
                    />
                    Unbilled only
                  </label>
                </div>
              </div>
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-slate-800 text-[11px] text-slate-400">
                    <tr>
                      <th className="py-2 pr-2 w-8"></th>
                      <th className="py-2 pr-3">Date</th>
                      <th className="py-2 pr-3">Customer / Job</th>
                      <th className="py-2 pr-3">Description</th>
                      <th className="py-2 pr-3 text-right">Cost</th>
                      <th className="py-2 pr-3 text-right">Markup</th>
                      <th className="py-2 pr-3 text-right">Billable</th>
                      <th className="py-2">Status</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {billableItems.length === 0 ? (
                      <tr>
                        <td colSpan={8} className="py-6 text-center text-slate-500">
                          No matching billable expenses found.
                        </td>
                      </tr>
                    ) : (
                      billableItems.map((item) => {
                        const checked = billableSelectedIds.includes(item.id);
                        const unbilled = item.billing_status === "UNBILLED";
                        return (
                          <tr key={item.id} className="hover:bg-slate-800/40">
                            <td className="py-2 pr-2">
                              <input
                                type="checkbox"
                                disabled={!unbilled}
                                checked={checked}
                                onChange={(e) =>
                                  setBillableSelectedIds((prev) =>
                                    e.target.checked
                                      ? [...prev, item.id]
                                      : prev.filter((id) => id !== item.id)
                                  )
                                }
                                className="h-3.5 w-3.5 accent-emerald-500"
                              />
                            </td>
                            <td className="py-2 pr-3 tabular-nums text-slate-400">{item.expense_date}</td>
                            <td className="py-2 pr-3 font-medium text-slate-200">{item.customer_job_name}</td>
                            <td className="py-2 pr-3 text-slate-300">{item.description}</td>
                            <td className="py-2 pr-3 text-right tabular-nums text-slate-300">{formatCents(item.cost_cents)}</td>
                            <td className="py-2 pr-3 text-right tabular-nums text-amber-300">{item.markup_pct.toFixed(1)}%</td>
                            <td className="py-2 pr-3 text-right tabular-nums font-medium text-emerald-300">{formatCents(item.billable_amount_cents)}</td>
                            <td className="py-2">
                              <span className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${
                                unbilled
                                  ? "border-amber-500/40 bg-amber-500/15 text-amber-300"
                                  : "border-emerald-500/40 bg-emerald-500/15 text-emerald-300"
                              }`}>
                                {item.billing_status}
                              </span>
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
        ) : null}

        {/* ── 9. SUBCONTRACTOR COI ── */}
        {activeTab === "SUBCONTRACTOR_COI" ? (
          <div className="space-y-4">
            <div className="grid grid-cols-2 gap-3 md:grid-cols-5">
              <KpiCard label="Expired" value={String(coiCounts.expired)} tone="rose" />
              <KpiCard label="Expiring Soon" value={String(coiCounts.expiring)} sub={`Within ${coiWindowDays}d`} tone="amber" />
              <KpiCard label="Valid" value={String(coiCounts.valid)} tone="emerald" />
              <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-3">
                <label className={labelCls}>As Of Date</label>
                <input type="date" className={inputCls} value={coiAsOfDate} onChange={(e) => setCoiAsOfDate(e.target.value)} />
              </div>
              <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-3">
                <label className={labelCls}>Warning Window (Days)</label>
                <input type="number" min="1" max="365" className={inputCls} value={coiWindowDays} onChange={(e) => setCoiWindowDays(e.target.value)} />
              </div>
            </div>

            <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
              {/* Upsert Form */}
              <form onSubmit={handleSaveCoiCert} className={`${cardCls} xl:col-span-5 space-y-3`}>
                <div className="flex items-center justify-between">
                  <h2 className="text-sm font-semibold text-slate-100">
                    {coiEditId ? "Edit Compliance Certificate" : "Add COI / License"}
                  </h2>
                  {coiEditId ? (
                    <button type="button" onClick={resetCoiForm} className="text-[11px] text-slate-400 hover:text-slate-200">
                      Cancel Edit
                    </button>
                  ) : null}
                </div>
                <div className="grid grid-cols-2 gap-2.5">
                  <div>
                    <label className={labelCls}>Subcontractor / Vendor</label>
                    <select className={selectCls} value={coiVendorId} onChange={(e) => setCoiVendorId(e.target.value)} required>
                      {vendors.map((v) => (
                        <option key={v.id} value={v.id}>{v.name}</option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Certificate Type</label>
                    <select className={selectCls} value={coiCertType} onChange={(e) => setCoiCertType(e.target.value)}>
                      {CERT_TYPES.map((ct) => (
                        <option key={ct.value} value={ct.value}>{ct.label}</option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className={labelCls}>Policy / License #</label>
                    <input className={inputCls} placeholder="GL-123456" value={coiPolicyNo} onChange={(e) => setCoiPolicyNo(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Carrier / Issuer</label>
                    <input className={inputCls} placeholder="Insurer name" value={coiCarrier} onChange={(e) => setCoiCarrier(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Coverage Limit ($)</label>
                    <input type="number" step="0.01" min="0" className={inputCls} value={coiCoverageLimit} onChange={(e) => setCoiCoverageLimit(e.target.value)} />
                  </div>
                  <div>
                    <label className={labelCls}>Effective Date</label>
                    <input type="date" className={inputCls} value={coiEffectiveDate} onChange={(e) => setCoiEffectiveDate(e.target.value)} />
                  </div>
                  <div className="col-span-2">
                    <label className={labelCls}>Expiration Date</label>
                    <input type="date" className={inputCls} value={coiExpirationDate} onChange={(e) => setCoiExpirationDate(e.target.value)} required />
                  </div>
                  <div className="col-span-2">
                    <label className={labelCls}>Notes</label>
                    <input className={inputCls} placeholder="Additional insured endorsement, limits..." value={coiNotes} onChange={(e) => setCoiNotes(e.target.value)} />
                  </div>
                </div>
                <button type="submit" disabled={busy} className={btnPrimaryCls}>
                  <ShieldCheck className="h-3.5 w-3.5" />
                  {coiEditId ? "Update Certificate" : "Save Certificate"}
                </button>
              </form>

              {/* Vendor Warning Lookup + Certs List */}
              <div className="xl:col-span-7 space-y-4">
                <div className={`${cardCls} space-y-3`}>
                  <h2 className="text-sm font-semibold text-slate-100">Vendor COI Warning Lookup</h2>
                  <div className="flex flex-wrap items-end gap-2">
                    <div className="flex-1 min-w-[200px]">
                      <label className={labelCls}>Vendor</label>
                      <select className={selectCls} value={coiCheckVendorId} onChange={(e) => setCoiCheckVendorId(e.target.value)}>
                        {vendors.map((v) => (
                          <option key={v.id} value={v.id}>{v.name}</option>
                        ))}
                      </select>
                    </div>
                    <button type="button" disabled={busy || !coiCheckVendorId} onClick={() => void handleCheckVendorCoiWarnings()} className={btnAmberCls}>
                      <ShieldAlert className="h-3.5 w-3.5" />
                      Check Compliance
                    </button>
                  </div>
                  {coiWarnings !== null ? (
                    coiWarnings.length === 0 ? (
                      <div className="flex items-center gap-2 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-xs text-emerald-200">
                        <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                        No COI warnings for this vendor as of {coiAsOfDate}.
                      </div>
                    ) : (
                      <ul className="space-y-1.5">
                        {coiWarnings.map((w, i) => (
                          <li key={i} className="flex items-start gap-2 rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-200">
                            <AlertTriangle className="h-4 w-4 shrink-0 text-rose-400 mt-0.5" />
                            <span>{w}</span>
                          </li>
                        ))}
                      </ul>
                    )
                  ) : null}
                </div>

                <div className={cardCls}>
                  <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-slate-400">
                    Subcontractor Certificates
                  </h3>
                  <div className="overflow-x-auto">
                    <table className="w-full text-left text-xs">
                      <thead className="border-b border-slate-800 text-[11px] text-slate-400">
                        <tr>
                          <th className="py-2 pr-3">Vendor</th>
                          <th className="py-2 pr-3">Type</th>
                          <th className="py-2 pr-3">Policy #</th>
                          <th className="py-2 pr-3">Expires</th>
                          <th className="py-2 pr-3 text-right">Days</th>
                          <th className="py-2 pr-3">Status</th>
                          <th className="py-2 text-right">Actions</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-800/70">
                        {coiCerts.length === 0 ? (
                          <tr>
                            <td colSpan={7} className="py-5 text-center text-slate-500">
                              No compliance certificates on file yet.
                            </td>
                          </tr>
                        ) : (
                          coiCerts.map((c) => (
                            <tr key={c.id} className="hover:bg-slate-800/40">
                              <td className="py-2 pr-3 font-medium text-slate-200">{c.vendor_name}</td>
                              <td className="py-2 pr-3 text-slate-300">{certTypeLabel(c.cert_type)}</td>
                              <td className="py-2 pr-3 tabular-nums text-slate-400">{c.policy_or_license_number || "—"}</td>
                              <td className="py-2 pr-3 tabular-nums text-slate-300">{c.expiration_date}</td>
                              <td className={`py-2 pr-3 text-right tabular-nums font-medium ${
                                c.days_until_expiry < 0
                                  ? "text-rose-300"
                                  : c.days_until_expiry <= (Number.parseInt(coiWindowDays, 10) || 30)
                                    ? "text-amber-300"
                                    : "text-emerald-300"
                              }`}>
                                {c.days_until_expiry}d
                              </td>
                              <td className="py-2 pr-3">
                                <span className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${certBadgeClasses(c.status)}`}>
                                  {c.status.replace("_", " ")}
                                </span>
                              </td>
                              <td className="py-2 text-right whitespace-nowrap space-x-1">
                                <button
                                  type="button"
                                  onClick={() => {
                                    setCoiEditId(c.id);
                                    setCoiVendorId(c.vendor_id);
                                    setCoiCertType(c.cert_type);
                                    setCoiPolicyNo(c.policy_or_license_number);
                                    setCoiCarrier(c.carrier_or_issuer);
                                    setCoiCoverageLimit(centsToInputString(c.coverage_limit_cents));
                                    setCoiEffectiveDate(c.effective_date);
                                    setCoiExpirationDate(c.expiration_date);
                                    setCoiNotes(c.notes);
                                  }}
                                  className="rounded px-2 py-1 text-[11px] text-sky-400 hover:bg-sky-500/15"
                                >
                                  Edit
                                </button>
                                <button
                                  type="button"
                                  onClick={() => void handleDeleteCoiCert(c.id)}
                                  className={btnDangerGhostCls}
                                >
                                  <Trash2 className="h-3 w-3" />
                                </button>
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
          </div>
        ) : null}
      </div>

      {/* ── Amortization Preview Drawer ── */}
      {amortPreviewSchedule ? (
        <div className="fixed inset-0 z-50 flex justify-end bg-black/60 backdrop-blur-xs">
          <div className="flex h-full w-full max-w-2xl flex-col border-l border-slate-800 bg-slate-950 p-5 shadow-2xl">
            <div className="flex items-start justify-between border-b border-slate-800 pb-3">
              <div>
                <h3 className="text-sm font-semibold text-slate-100">
                  {amortPreviewSchedule.name}
                </h3>
                <p className="text-xs text-slate-400">
                  {amortPreviewSchedule.source_account_name} → {amortPreviewSchedule.target_account_name} · {formatCents(amortPreviewSchedule.total_amount_cents)} over {amortPreviewSchedule.months} months
                </p>
              </div>
              <button
                type="button"
                onClick={() => setAmortPreviewSchedule(null)}
                className="rounded-lg p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="mt-4 flex-1 overflow-y-auto">
              <table className="w-full text-left text-xs">
                <thead className="sticky top-0 bg-slate-950 border-b border-slate-800 text-[11px] text-slate-400">
                  <tr>
                    <th className="py-2 pr-3">#</th>
                    <th className="py-2 pr-3">Period Date</th>
                    <th className="py-2 pr-3 text-right">Amount</th>
                    <th className="py-2 pr-3 text-right">Cumulative</th>
                    <th className="py-2 pr-3 text-right">Remaining</th>
                    <th className="py-2">Status</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {amortPreviewRows.map((p) => (
                    <tr key={p.period_number}>
                      <td className="py-2 pr-3 tabular-nums text-slate-400">{p.period_number}</td>
                      <td className="py-2 pr-3 tabular-nums text-slate-200">{p.period_date}</td>
                      <td className="py-2 pr-3 text-right tabular-nums text-slate-100">{formatCents(p.amount_cents)}</td>
                      <td className="py-2 pr-3 text-right tabular-nums text-slate-300">{formatCents(p.cumulative_cents)}</td>
                      <td className="py-2 pr-3 text-right tabular-nums text-amber-300">{formatCents(p.remaining_cents)}</td>
                      <td className="py-2">
                        {p.posted ? (
                          <span className="rounded-full border border-emerald-500/40 bg-emerald-500/15 px-2 py-0.5 text-[10px] text-emerald-300">
                            Posted
                          </span>
                        ) : (
                          <span className="rounded-full border border-slate-700 bg-slate-800 px-2 py-0.5 text-[10px] text-slate-400">
                            Scheduled
                          </span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      ) : null}

      {/* ── Printable Retainer Activity Statement Drawer ── */}
      {retStatement ? (
        <div className="fixed inset-0 z-50 flex justify-end bg-black/60 backdrop-blur-xs print:static print:bg-white print:block">
          <div className="flex h-full w-full max-w-2xl flex-col border-l border-slate-800 bg-slate-950 p-5 shadow-2xl print:max-w-none print:border-0 print:bg-white print:text-black print:shadow-none">
            <div className="flex items-start justify-between border-b border-slate-800 pb-3 print:border-slate-300">
              <div>
                <h3 className="text-base font-semibold text-slate-100 print:text-black">
                  Retainer Activity Statement
                </h3>
                <p className="text-xs text-slate-400 print:text-slate-600">
                  {retStatement.retainer.retainer_number} · {retStatement.retainer.customer_name}
                </p>
              </div>
              <div className="flex items-center gap-2 print:hidden">
                <button type="button" onClick={() => window.print()} className={btnPrimaryCls}>
                  <Printer className="h-3.5 w-3.5" />
                  Print
                </button>
                <button
                  type="button"
                  onClick={() => setRetStatement(null)}
                  className="rounded-lg p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
            </div>
            <div className="mt-4 grid grid-cols-3 gap-3">
              <div className="rounded-lg border border-slate-800 bg-slate-900 p-3 print:border-slate-300 print:bg-slate-50">
                <div className="text-[11px] text-slate-400 print:text-slate-600">Total Deposited</div>
                <div className="mt-1 text-sm font-semibold tabular-nums text-emerald-300 print:text-black">
                  {formatCents(retStatement.total_deposited_cents)}
                </div>
              </div>
              <div className="rounded-lg border border-slate-800 bg-slate-900 p-3 print:border-slate-300 print:bg-slate-50">
                <div className="text-[11px] text-slate-400 print:text-slate-600">Total Drawn</div>
                <div className="mt-1 text-sm font-semibold tabular-nums text-amber-300 print:text-black">
                  {formatCents(retStatement.total_drawn_cents)}
                </div>
              </div>
              <div className="rounded-lg border border-slate-800 bg-slate-900 p-3 print:border-slate-300 print:bg-slate-50">
                <div className="text-[11px] text-slate-400 print:text-slate-600">Ending Balance</div>
                <div className="mt-1 text-sm font-semibold tabular-nums text-sky-300 print:text-black">
                  {formatCents(retStatement.ending_balance_cents)}
                </div>
              </div>
            </div>
            <div className="mt-4 flex-1 overflow-y-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-slate-800 text-[11px] text-slate-400 print:border-slate-300 print:text-slate-600">
                  <tr>
                    <th className="py-2 pr-3">Date</th>
                    <th className="py-2 pr-3">Type</th>
                    <th className="py-2 pr-3">Ref</th>
                    <th className="py-2 pr-3">Description</th>
                    <th className="py-2 pr-3 text-right">Deposit</th>
                    <th className="py-2 pr-3 text-right">Drawdown</th>
                    <th className="py-2 text-right">Balance</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70 print:divide-slate-200">
                  {retStatement.lines.map((line, i) => (
                    <tr key={`${line.journal_entry_id}-${i}`}>
                      <td className="py-2 pr-3 tabular-nums text-slate-300 print:text-black">{line.entry_date}</td>
                      <td className="py-2 pr-3 text-slate-400 print:text-slate-700">{line.entry_type}</td>
                      <td className="py-2 pr-3 text-slate-400 print:text-slate-700">{line.reference || "—"}</td>
                      <td className="py-2 pr-3 text-slate-200 print:text-black">{line.description}</td>
                      <td className="py-2 pr-3 text-right tabular-nums text-emerald-300 print:text-black">
                        {formatCents(line.deposit_cents, true)}
                      </td>
                      <td className="py-2 pr-3 text-right tabular-nums text-amber-300 print:text-black">
                        {formatCents(line.drawdown_cents, true)}
                      </td>
                      <td className="py-2 text-right tabular-nums font-medium text-slate-100 print:text-black">
                        {formatCents(line.running_balance_cents)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
};
