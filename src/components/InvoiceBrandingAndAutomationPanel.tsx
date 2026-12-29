import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Bell,
  CalendarClock,
  CheckCircle2,
  CreditCard,
  ExternalLink,
  Eye,
  History,
  Image as ImageIcon,
  Palette,
  Play,
  Plus,
  Printer,
  QrCode,
  RefreshCw,
  Save,
  Trash2,
  Upload,
} from "lucide-react";
import {
  AutomationBatchRunResult,
  AutomationRunHistoryEntry,
  AutomationRunnerSettings,
  Customer,
  InvoiceBrandTemplate,
  PaymentLinkSettings,
  RecurringBillingSchedule,
  ResolvedInvoicePayLink,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { generateQrSvg } from "../lib/qrSvg";
import {
  PrintableDocPayload,
  PrintableDocumentModal,
} from "./PrintableDocumentModal";

interface Props {
  companyName?: string;
  onDataChanged?: () => Promise<void>;
}

type SubTab = "DESIGNER" | "PAYLINKS" | "AUTOMATION";
type FormType = "INVOICE" | "ESTIMATE" | "STATEMENT";

const DEFAULT_TEMPLATE = (formType: FormType): InvoiceBrandTemplate => ({
  form_type: formType,
  logo_data_url: "",
  primary_color: "#1e3a5f",
  accent_color: "#059669",
  font_family: "inter",
  show_logo: true,
  show_item_col: true,
  show_qty_col: true,
  show_rate_col: true,
  show_tax_col: true,
  show_memo: true,
  show_qr_payment: formType === "INVOICE",
  header_title: formType,
  footer_note: "Thank you for your business!",
  payment_instructions: "Please include the invoice number with your payment.",
  updated_at: "",
});

const DEFAULT_PAY_SETTINGS: PaymentLinkSettings = {
  id: "default",
  provider: "STRIPE",
  stripe_payment_link_base: "",
  paypal_me_handle: "",
  ach_bank_name: "",
  ach_routing_masked: "",
  ach_account_masked: "",
  ach_instructions: "",
  custom_pay_url_template: "",
  enabled: false,
  updated_at: "",
};

const DEFAULT_RUNNER: AutomationRunnerSettings = {
  id: "default",
  recurring_enabled: true,
  reminders_enabled: true,
  reminder_buckets_csv: "30,60,90",
  auto_send_smtp: false,
  last_recurring_run_at: null,
  last_reminder_run_at: null,
  updated_at: "",
};

const FONT_OPTIONS = [
  { id: "inter", label: "Inter (Modern Sans)", css: "Inter, system-ui, sans-serif" },
  { id: "sans", label: "System Sans-Serif", css: "ui-sans-serif, system-ui, sans-serif" },
  { id: "serif", label: "Classic Serif", css: "Georgia, Cambria, 'Times New Roman', serif" },
  { id: "mono", label: "Technical Monospace", css: "ui-monospace, SFMono-Regular, Menlo, monospace" },
];

const FREQUENCIES = ["WEEKLY", "BIWEEKLY", "MONTHLY", "QUARTERLY", "ANNUALLY"];

function isSafeLogoUrl(url?: string | null): boolean {
  if (!url) return false;
  const trimmed = url.trim();
  return (
    /^data:image\/(png|jpeg|jpg|gif|webp|svg\+xml);base64,/i.test(trimmed) ||
    /^https:\/\//i.test(trimmed)
  );
}

function isSafeHttpUrl(url?: string | null): boolean {
  if (!url) return false;
  try {
    const parsed = new URL(url.trim());
    return parsed.protocol === "https:" || parsed.protocol === "http:";
  } catch {
    return false;
  }
}

function svgToDataUrl(svg: string): string {
  const bytes = new TextEncoder().encode(svg);
  let bin = "";
  for (let i = 0; i < bytes.length; i++) {
    bin += String.fromCharCode(bytes[i]);
  }
  return `data:image/svg+xml;base64,${btoa(bin)}`;
}

function todayIso(): string {
  return new Date().toISOString().slice(0, 10);
}

export const InvoiceBrandingAndAutomationPanel: React.FC<Props> = ({
  companyName = "Ledger Company",
  onDataChanged,
}) => {
  const [subTab, setSubTab] = useState<SubTab>("DESIGNER");
  const [busy, setBusy] = useState(false);
  const [banner, setBanner] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [printDoc, setPrintDoc] = useState<PrintableDocPayload | null>(null);

  // ── Sub-tab 1: Template Designer ──
  const [formType, setFormType] = useState<FormType>("INVOICE");
  const [template, setTemplate] = useState<InvoiceBrandTemplate>(
    DEFAULT_TEMPLATE("INVOICE")
  );

  // ── Sub-tab 2: Pay-Now Links & QR ──
  const [paySettings, setPaySettings] =
    useState<PaymentLinkSettings>(DEFAULT_PAY_SETTINGS);
  const [testInvNumber, setTestInvNumber] = useState("INV-2026-0042");
  const [testAmountDollars, setTestAmountDollars] = useState("1250.00");
  const [testCustomerName, setTestCustomerName] = useState("Acme Corp");
  const [testCustomerEmail, setTestCustomerEmail] = useState("billing@acme.example");
  const [resolvedPayLink, setResolvedPayLink] =
    useState<ResolvedInvoicePayLink | null>(null);

  // ── Sub-tab 3: Recurring Billing & Reminders ──
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [schedules, setSchedules] = useState<RecurringBillingSchedule[]>([]);
  const [runner, setRunner] = useState<AutomationRunnerSettings>(DEFAULT_RUNNER);
  const [history, setHistory] = useState<AutomationRunHistoryEntry[]>([]);
  const [asOfDate, setAsOfDate] = useState(todayIso());
  const [batchResult, setBatchResult] =
    useState<AutomationBatchRunResult | null>(null);

  // Schedule form state
  const [showSchedForm, setShowSchedForm] = useState(false);
  const [editingSchedId, setEditingSchedId] = useState<string | null>(null);
  const [schedCustomerId, setSchedCustomerId] = useState("");
  const [schedName, setSchedName] = useState("");
  const [schedFrequency, setSchedFrequency] = useState("MONTHLY");
  const [schedNextRun, setSchedNextRun] = useState(todayIso());
  const [schedDaysDue, setSchedDaysDue] = useState("30");
  const [schedAutoEmail, setSchedAutoEmail] = useState(false);
  const [schedActive, setSchedActive] = useState(true);
  const [schedItemDesc, setSchedItemDesc] = useState("Monthly Retainer Services");
  const [schedAmountDollars, setSchedAmountDollars] = useState("1500.00");
  const [schedMemo, setSchedMemo] = useState("");

  const flash = (msg: string) => {
    setError(null);
    setBanner(msg);
  };

  const loadTemplate = useCallback(async (ft: FormType) => {
    try {
      const tpl = await ledgerApi.getInvoiceBrandTemplate(ft);
      setTemplate(tpl);
    } catch {
      setTemplate(DEFAULT_TEMPLATE(ft));
    }
  }, []);

  const loadPaySettings = useCallback(async () => {
    try {
      const s = await ledgerApi.getPaymentLinkSettings();
      setPaySettings(s);
    } catch {
      setPaySettings(DEFAULT_PAY_SETTINGS);
    }
  }, []);

  const loadAutomation = useCallback(async () => {
    try {
      const [custs, scheds, runSet, hist] = await Promise.all([
        ledgerApi.listCustomers().catch(() => [] as Customer[]),
        ledgerApi.listRecurringBillingSchedules().catch(() => [] as RecurringBillingSchedule[]),
        ledgerApi.getAutomationRunnerSettings().catch(() => DEFAULT_RUNNER),
        ledgerApi.listAutomationRunHistory(25).catch(() => [] as AutomationRunHistoryEntry[]),
      ]);
      setCustomers(custs);
      setSchedules(scheds);
      setRunner(runSet);
      setHistory(hist);
      if (!schedCustomerId && custs.length > 0) {
        setSchedCustomerId(custs[0].id);
      }
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, [schedCustomerId]);

  useEffect(() => {
    void loadTemplate(formType);
  }, [formType, loadTemplate]);

  useEffect(() => {
    void loadPaySettings();
    void loadAutomation();
  }, [loadPaySettings, loadAutomation]);

  // ── Template Designer handlers ──
  const handleLogoUpload = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    if (!file.type.startsWith("image/")) {
      setError("Please select a valid image file (PNG, JPG, GIF, WebP, or SVG).");
      return;
    }
    if (file.size > 512 * 1024) {
      setError("Logo image must be smaller than 512 KB.");
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      const result = typeof reader.result === "string" ? reader.result : "";
      if (!isSafeLogoUrl(result)) {
        setError("Unsupported image format.");
        return;
      }
      setTemplate((prev) => ({ ...prev, logo_data_url: result, show_logo: true }));
      flash(`Loaded logo "${file.name}". Click Save Template to persist.`);
    };
    reader.readAsDataURL(file);
  };

  const handleSaveTemplate = async () => {
    setBusy(true);
    setError(null);
    try {
      const saved = await ledgerApi.saveInvoiceBrandTemplate({
        ...template,
        form_type: formType,
      });
      setTemplate(saved);
      flash(`Saved ${formType} brand template.`);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleOpenPrintPreview = async () => {
    setBusy(true);
    try {
      // Save current template so PrintableDocumentModal renders exact current edits
      const saved = await ledgerApi.saveInvoiceBrandTemplate({
        ...template,
        form_type: formType,
      });
      setTemplate(saved);
    } catch {
      // Still open preview with existing saved template
    } finally {
      setBusy(false);
    }

    if (formType === "STATEMENT") {
      setPrintDoc({
        kind: "STATEMENT",
        statementDate: todayIso(),
        customerName: "Sample Customer, LLC",
        customerCompany: "Sample Customer, LLC",
        customerAddress: "123 Market St, Suite 400\nSan Francisco, CA 94105",
        totalBalanceDueCents: 185000,
        rows: [
          {
            date: "2026-11-15",
            docType: "INV",
            docNumber: "INV-1001",
            description: "Advisory Retainer — November",
            chargeCents: 150000,
            creditCents: 0,
            balanceDueCents: 150000,
          },
          {
            date: "2026-12-01",
            docType: "INV",
            docNumber: "INV-1012",
            description: "Platform Support Add-on",
            chargeCents: 35000,
            creditCents: 0,
            balanceDueCents: 185000,
          },
        ],
      });
      return;
    }

    setPrintDoc({
      kind: "VOUCHER",
      docTypeTitle: formType,
      docNumber: formType === "ESTIMATE" ? "EST-2026-0018" : "INV-2026-0042",
      docDate: todayIso(),
      dueOrExpDate: todayIso(),
      termsOrMethod: "Net 30",
      partyLabel: "BILL TO",
      partyName: "Sample Customer, LLC",
      partyAddress: "123 Market St, Suite 400\nSan Francisco, CA 94105",
      statusBadge: formType === "ESTIMATE" ? "PROPOSED" : "OPEN",
      memo: "Thank you for partnering with our team.",
      subtotalCents: 120000,
      taxCents: 9900,
      totalCents: 129900,
      paidOrAppliedCents: formType === "INVOICE" ? 0 : undefined,
      balanceDueCents: formType === "INVOICE" ? 129900 : undefined,
      lines: [
        {
          item: "CONSULT-01",
          description: "Quarterly Financial Advisory & Close Support",
          qty: "8",
          rateCents: 12500,
          amountCents: 100000,
        },
        {
          item: "HOST-02",
          description: "Reporting Portal & Automated Backups",
          qty: "1",
          rateCents: 20000,
          amountCents: 20000,
        },
      ],
    });
  };

  // ── Pay-Now Links handlers ──
  const handleSavePaySettings = async () => {
    setBusy(true);
    setError(null);
    try {
      const saved = await ledgerApi.savePaymentLinkSettings(paySettings);
      setPaySettings(saved);
      flash("Saved Pay-Now link & QR payment settings.");
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleGenerateTestPayLink = async () => {
    setBusy(true);
    setError(null);
    try {
      const cents = Math.round((Number(testAmountDollars) || 0) * 100);
      const res = await ledgerApi.buildInvoicePayLink(
        testInvNumber.trim() || "INV-TEST",
        cents,
        testCustomerName.trim() || "Customer",
        testCustomerEmail.trim() || null
      );
      setResolvedPayLink(res);
      flash("Generated test Pay-Now URL from saved payment link settings.");
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const testQr = useMemo(() => {
    const url = resolvedPayLink?.pay_url?.trim();
    if (!url || !isSafeHttpUrl(url)) return { dataUrl: null, error: null };
    try {
      const svg = generateQrSvg(url, 152);
      return { dataUrl: svgToDataUrl(svg), error: null };
    } catch (e: unknown) {
      return {
        dataUrl: null,
        error: e instanceof Error ? e.message : String(e),
      };
    }
  }, [resolvedPayLink?.pay_url]);

  const designerQrDataUrl = useMemo(() => {
    if (!template.show_qr_payment || formType !== "INVOICE") return null;
    try {
      return svgToDataUrl(generateQrSvg("https://pay.stripe.com/sample-invoice", 76));
    } catch {
      return null;
    }
  }, [template.show_qr_payment, formType]);

  // ── Automation handlers ──
  const resetSchedForm = () => {
    setEditingSchedId(null);
    setSchedCustomerId(customers[0]?.id ?? "");
    setSchedName("");
    setSchedFrequency("MONTHLY");
    setSchedNextRun(todayIso());
    setSchedDaysDue("30");
    setSchedAutoEmail(false);
    setSchedActive(true);
    setSchedItemDesc("Monthly Retainer Services");
    setSchedAmountDollars("1500.00");
    setSchedMemo("");
  };

  const handleEditSchedule = (s: RecurringBillingSchedule) => {
    setEditingSchedId(s.id);
    setSchedCustomerId(s.customer_id);
    setSchedName(s.template_name);
    setSchedFrequency(s.frequency);
    setSchedNextRun(s.next_run_date);
    setSchedDaysDue(String(s.days_until_due));
    setSchedAutoEmail(s.auto_send_email);
    setSchedActive(s.active);
    setSchedMemo(s.memo);
    try {
      const lines = JSON.parse(s.lines_json) as Array<{
        description?: string;
        amount_cents?: number;
        unit_price_cents?: number;
      }>;
      if (lines[0]) {
        setSchedItemDesc(lines[0].description || "Recurring Line");
        const cents = lines[0].amount_cents ?? lines[0].unit_price_cents ?? 0;
        setSchedAmountDollars((cents / 100).toFixed(2));
      }
    } catch {
      // keep defaults
    }
    setShowSchedForm(true);
  };

  const handleSaveSchedule = async (e: React.FormEvent) => {
    e.preventDefault();
    const customer = customers.find((c) => c.id === schedCustomerId);
    if (!customer) {
      setError("Please select a customer for this recurring schedule.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const amountCents = Math.max(0, Math.round((Number(schedAmountDollars) || 0) * 100));
      const linesJson = JSON.stringify([
        {
          item_id: null,
          item_name: schedName.trim() || "Recurring Charge",
          description: schedItemDesc.trim() || schedName.trim(),
          quantity_hundredths: 100,
          unit_price_cents: amountCents,
          amount_cents: amountCents,
          income_account_id: null,
          class_name: null,
          is_taxable: false,
        },
      ]);
      await ledgerApi.upsertRecurringBillingSchedule({
        id: editingSchedId,
        customer_id: customer.id,
        customer_name: customer.name,
        template_name: schedName.trim(),
        frequency: schedFrequency,
        next_run_date: schedNextRun,
        days_until_due: Math.max(0, Number(schedDaysDue) || 30),
        auto_send_email: schedAutoEmail,
        active: schedActive,
        lines_json: linesJson,
        memo: schedMemo.trim(),
      });
      setShowSchedForm(false);
      resetSchedForm();
      await loadAutomation();
      flash("Saved recurring billing schedule.");
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteSchedule = async (id: string) => {
    setBusy(true);
    setError(null);
    try {
      await ledgerApi.deleteRecurringBillingSchedule(id);
      await loadAutomation();
      flash("Deleted recurring billing schedule.");
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSaveRunner = async () => {
    setBusy(true);
    setError(null);
    try {
      const saved = await ledgerApi.saveAutomationRunnerSettings(runner);
      setRunner(saved);
      flash("Saved automation runner & overdue reminder settings.");
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRunRecurring = async (dryRun: boolean) => {
    setBusy(true);
    setError(null);
    try {
      const res = await ledgerApi.runRecurringBillingBatch(asOfDate, dryRun);
      setBatchResult(res);
      await loadAutomation();
      if (!dryRun && onDataChanged) await onDataChanged();
      flash(
        `${dryRun ? "Dry-Run Preview" : "Live Run"} — ${res.summary} (${res.items_processed} item${res.items_processed === 1 ? "" : "s"})`
      );
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRunReminders = async (dryRun: boolean) => {
    setBusy(true);
    setError(null);
    try {
      const res = await ledgerApi.runOverdueRemindersBatch(asOfDate, dryRun);
      setBatchResult(res);
      await loadAutomation();
      flash(
        `${dryRun ? "Dry-Run Preview" : "Live Run"} — ${res.summary} (${res.items_processed} item${res.items_processed === 1 ? "" : "s"})`
      );
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const activeFontCss =
    FONT_OPTIONS.find((f) => f.id === template.font_family)?.css ??
    FONT_OPTIONS[0].css;

  const previewLogoSrc =
    template.show_logo && isSafeLogoUrl(template.logo_data_url)
      ? template.logo_data_url
      : null;

  return (
    <div className="space-y-5">
      {/* Sub-tab bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-3">
        <div className="flex flex-wrap items-center gap-2">
          {[
            { id: "DESIGNER" as SubTab, label: "Template Designer", icon: Palette },
            { id: "PAYLINKS" as SubTab, label: "Pay-Now Links & QR", icon: QrCode },
            { id: "AUTOMATION" as SubTab, label: "Recurring Billing & Reminders", icon: CalendarClock },
          ].map((tab) => {
            const Icon = tab.icon;
            const active = subTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => {
                  setSubTab(tab.id);
                  setBanner(null);
                  setError(null);
                }}
                className={`inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-semibold transition cursor-pointer ${
                  active
                    ? "bg-emerald-500 text-slate-950 shadow"
                    : "bg-slate-900 hover:bg-slate-800 text-slate-300 border border-slate-800"
                }`}
              >
                <Icon className="w-3.5 h-3.5" />
                {tab.label}
              </button>
            );
          })}
        </div>
      </div>

      {banner && (
        <div className="p-3 rounded-xl bg-emerald-500/10 border border-emerald-500/30 text-xs text-emerald-300 flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4 shrink-0" />
          <span>{banner}</span>
        </div>
      )}
      {error && (
        <div className="p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-xs text-rose-300 flex items-center gap-2">
          <AlertTriangle className="w-4 h-4 shrink-0" />
          <span>{error}</span>
        </div>
      )}

      {/* ── SUB-TAB 1: TEMPLATE DESIGNER ── */}
      {subTab === "DESIGNER" && (
        <div className="grid grid-cols-1 xl:grid-cols-12 gap-5">
          {/* Controls */}
          <div className="xl:col-span-5 p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-4">
            <div className="flex items-center justify-between gap-2">
              <div className="text-xs font-bold uppercase tracking-wider text-slate-400">
                Form Type
              </div>
              <div className="inline-flex rounded-lg bg-slate-950 p-0.5 border border-slate-800">
                {(["INVOICE", "ESTIMATE", "STATEMENT"] as FormType[]).map((ft) => (
                  <button
                    key={ft}
                    type="button"
                    onClick={() => setFormType(ft)}
                    className={`px-2.5 py-1 rounded-md text-[11px] font-bold cursor-pointer ${
                      formType === ft
                        ? "bg-emerald-500 text-slate-950"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {ft}
                  </button>
                ))}
              </div>
            </div>

            {/* Logo Upload */}
            <div className="space-y-1.5">
              <label className="block text-[11px] font-semibold text-slate-300">
                Brand Logo
              </label>
              <div className="flex flex-wrap items-center gap-2">
                <label className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs text-slate-100 cursor-pointer">
                  <Upload className="w-3.5 h-3.5 text-emerald-400" />
                  Upload Image
                  <input
                    type="file"
                    accept="image/*"
                    onChange={handleLogoUpload}
                    className="hidden"
                  />
                </label>
                {template.logo_data_url && (
                  <button
                    type="button"
                    onClick={() => setTemplate((p) => ({ ...p, logo_data_url: "" }))}
                    className="px-2.5 py-1.5 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 text-rose-300 text-xs cursor-pointer"
                  >
                    Clear Logo
                  </button>
                )}
              </div>
              {previewLogoSrc && (
                <div className="mt-2 p-2 rounded-lg bg-white inline-flex items-center gap-2 border border-slate-700">
                  <img
                    src={previewLogoSrc}
                    alt="Uploaded brand logo"
                    className="h-9 max-w-[140px] object-contain"
                  />
                </div>
              )}
            </div>

            {/* Colors & Font */}
            <div className="grid grid-cols-2 gap-3 text-xs">
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Primary Color
                </label>
                <div className="flex items-center gap-2">
                  <input
                    type="color"
                    value={template.primary_color}
                    onChange={(e) =>
                      setTemplate((p) => ({ ...p, primary_color: e.target.value }))
                    }
                    className="w-8 h-8 rounded border border-slate-700 bg-slate-950 cursor-pointer"
                  />
                  <input
                    type="text"
                    value={template.primary_color}
                    onChange={(e) =>
                      setTemplate((p) => ({ ...p, primary_color: e.target.value }))
                    }
                    className="flex-1 min-w-0 px-2 py-1.5 rounded bg-slate-950 border border-slate-800 font-mono text-slate-100"
                  />
                </div>
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Accent Color
                </label>
                <div className="flex items-center gap-2">
                  <input
                    type="color"
                    value={template.accent_color}
                    onChange={(e) =>
                      setTemplate((p) => ({ ...p, accent_color: e.target.value }))
                    }
                    className="w-8 h-8 rounded border border-slate-700 bg-slate-950 cursor-pointer"
                  />
                  <input
                    type="text"
                    value={template.accent_color}
                    onChange={(e) =>
                      setTemplate((p) => ({ ...p, accent_color: e.target.value }))
                    }
                    className="flex-1 min-w-0 px-2 py-1.5 rounded bg-slate-950 border border-slate-800 font-mono text-slate-100"
                  />
                </div>
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3 text-xs">
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Font Family
                </label>
                <select
                  value={template.font_family}
                  onChange={(e) =>
                    setTemplate((p) => ({ ...p, font_family: e.target.value }))
                  }
                  className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-slate-100"
                >
                  {FONT_OPTIONS.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.label}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Header Title
                </label>
                <input
                  type="text"
                  value={template.header_title}
                  onChange={(e) =>
                    setTemplate((p) => ({ ...p, header_title: e.target.value }))
                  }
                  placeholder={formType}
                  className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-slate-100"
                />
              </div>
            </div>

            {/* Visibility toggles */}
            <div>
              <div className="text-[10px] text-slate-400 uppercase mb-1.5">
                Visibility Toggles
              </div>
              <div className="grid grid-cols-2 gap-2 text-xs">
                {[
                  { key: "show_logo", label: "Show Logo" },
                  { key: "show_item_col", label: "Item Column" },
                  { key: "show_qty_col", label: "Qty Column" },
                  { key: "show_rate_col", label: "Rate Column" },
                  { key: "show_tax_col", label: "Sales Tax Row" },
                  { key: "show_memo", label: "Memo Field" },
                  { key: "show_qr_payment", label: "Pay-Now QR Code" },
                ].map((opt) => (
                  <label
                    key={opt.key}
                    className="flex items-center gap-2 px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-200 cursor-pointer select-none"
                  >
                    <input
                      type="checkbox"
                      checked={Boolean(
                        template[opt.key as keyof InvoiceBrandTemplate]
                      )}
                      onChange={(e) =>
                        setTemplate((p) => ({
                          ...p,
                          [opt.key]: e.target.checked,
                        }))
                      }
                      className="rounded border-slate-600"
                    />
                    {opt.label}
                  </label>
                ))}
              </div>
            </div>

            {/* Text notes */}
            <div className="space-y-2.5 text-xs">
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Footer Note
                </label>
                <input
                  type="text"
                  value={template.footer_note}
                  onChange={(e) =>
                    setTemplate((p) => ({ ...p, footer_note: e.target.value }))
                  }
                  className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Payment Instructions
                </label>
                <textarea
                  rows={2}
                  value={template.payment_instructions}
                  onChange={(e) =>
                    setTemplate((p) => ({
                      ...p,
                      payment_instructions: e.target.value,
                    }))
                  }
                  className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-slate-100"
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2 pt-1">
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleSaveTemplate()}
                className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold cursor-pointer disabled:opacity-50"
              >
                <Save className="w-3.5 h-3.5" />
                Save Template
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleOpenPrintPreview()}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-100 text-xs font-semibold cursor-pointer"
              >
                <Printer className="w-3.5 h-3.5 text-sky-400" />
                Open Print/PDF Preview
              </button>
            </div>
          </div>

          {/* Live Styled Preview Card */}
          <div className="xl:col-span-7 p-5 rounded-2xl border border-slate-800 bg-slate-950/60 flex flex-col gap-3">
            <div className="flex items-center justify-between text-xs text-slate-400">
              <span className="inline-flex items-center gap-1.5 font-semibold">
                <Eye className="w-3.5 h-3.5 text-emerald-400" />
                Live {formType} Preview
              </span>
              {template.updated_at && (
                <span className="font-mono text-[10px]">
                  Updated {template.updated_at}
                </span>
              )}
            </div>

            <div
              className="rounded-xl bg-white text-slate-900 shadow-xl p-6 space-y-4 border border-slate-200"
              style={{ fontFamily: activeFontCss }}
            >
              <div
                className="flex items-start justify-between border-b-2 pb-3"
                style={{ borderColor: template.primary_color }}
              >
                <div className="flex items-center gap-3">
                  {previewLogoSrc ? (
                    <img
                      src={previewLogoSrc}
                      alt="Brand logo preview"
                      className="h-10 max-w-[120px] object-contain"
                    />
                  ) : template.show_logo ? (
                    <div className="h-10 w-10 rounded-lg bg-slate-100 border border-dashed border-slate-300 flex items-center justify-center text-slate-400">
                      <ImageIcon className="w-4 h-4" />
                    </div>
                  ) : null}
                  <div>
                    <div
                      className="font-black text-base"
                      style={{ color: template.primary_color }}
                    >
                      {companyName}
                    </div>
                    <div className="text-[11px] text-slate-500">
                      Sample Billing Department
                    </div>
                  </div>
                </div>
                <div className="text-right">
                  <div
                    className="text-lg font-black tracking-tight"
                    style={{ color: template.primary_color }}
                  >
                    {template.header_title || formType}
                  </div>
                  <div className="text-[11px] font-mono text-slate-600">
                    #INV-2026-0042 · {todayIso()}
                  </div>
                </div>
              </div>

              <div className="flex justify-between text-xs">
                <div>
                  <div className="text-[10px] font-bold uppercase text-slate-400">
                    Bill To
                  </div>
                  <div className="font-bold">Sample Customer, LLC</div>
                  <div className="text-slate-500 text-[11px]">
                    123 Market St · San Francisco, CA
                  </div>
                </div>
                <div className="text-right">
                  <span
                    className="inline-block px-2 py-0.5 rounded text-[10px] font-bold uppercase border"
                    style={{
                      color: template.accent_color,
                      borderColor: template.accent_color,
                    }}
                  >
                    {formType === "ESTIMATE" ? "PROPOSED" : "OPEN"}
                  </span>
                </div>
              </div>

              <table className="w-full text-[11px] border border-slate-200">
                <thead>
                  <tr
                    className="text-white uppercase text-[10px]"
                    style={{ backgroundColor: template.primary_color }}
                  >
                    {template.show_item_col && (
                      <th className="py-1.5 px-2 text-left">Item</th>
                    )}
                    <th className="py-1.5 px-2 text-left">Description</th>
                    {template.show_qty_col && (
                      <th className="py-1.5 px-2 text-right">Qty</th>
                    )}
                    {template.show_rate_col && (
                      <th className="py-1.5 px-2 text-right">Rate</th>
                    )}
                    <th className="py-1.5 px-2 text-right">Amount</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200">
                  <tr>
                    {template.show_item_col && (
                      <td className="py-1.5 px-2 font-semibold">CONSULT</td>
                    )}
                    <td className="py-1.5 px-2 text-slate-600">
                      Financial Advisory Retainer
                    </td>
                    {template.show_qty_col && (
                      <td className="py-1.5 px-2 text-right font-mono">8</td>
                    )}
                    {template.show_rate_col && (
                      <td className="py-1.5 px-2 text-right font-mono">$150.00</td>
                    )}
                    <td className="py-1.5 px-2 text-right font-mono font-semibold">
                      $1,200.00
                    </td>
                  </tr>
                </tbody>
              </table>

              <div className="grid grid-cols-2 gap-4 items-end pt-1">
                <div className="space-y-2 text-[11px]">
                  {template.show_memo && (
                    <div className="text-slate-600">
                      <span className="font-bold text-slate-700">Memo:</span>{" "}
                      Q4 advisory milestone
                    </div>
                  )}
                  {template.payment_instructions && (
                    <div className="p-2 rounded bg-slate-50 border border-slate-200 text-slate-600">
                      {template.payment_instructions}
                    </div>
                  )}
                  {designerQrDataUrl && (
                    <div className="flex items-center gap-2 pt-1">
                      <img
                        src={designerQrDataUrl}
                        alt="Sample QR"
                        className="w-12 h-12 border border-slate-200"
                      />
                      <span
                        className="text-[10px] font-bold px-2 py-0.5 rounded text-white"
                        style={{ backgroundColor: template.accent_color }}
                      >
                        Scan to Pay
                      </span>
                    </div>
                  )}
                </div>
                <div className="border border-slate-200 text-[11px] divide-y divide-slate-200">
                  <div className="flex justify-between px-2.5 py-1">
                    <span className="text-slate-500">Subtotal</span>
                    <span className="font-mono">$1,200.00</span>
                  </div>
                  {template.show_tax_col && (
                    <div className="flex justify-between px-2.5 py-1">
                      <span className="text-slate-500">Tax</span>
                      <span className="font-mono">$99.00</span>
                    </div>
                  )}
                  <div
                    className="flex justify-between px-2.5 py-1.5 text-white font-bold"
                    style={{ backgroundColor: template.primary_color }}
                  >
                    <span>Total Due</span>
                    <span className="font-mono">
                      {template.show_tax_col ? "$1,299.00" : "$1,200.00"}
                    </span>
                  </div>
                </div>
              </div>

              {template.footer_note && (
                <div className="pt-2 border-t border-slate-200 text-[10px] text-slate-500 text-center">
                  {template.footer_note}
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* ── SUB-TAB 2: PAY-NOW LINKS & QR ── */}
      {subTab === "PAYLINKS" && (
        <div className="grid grid-cols-1 xl:grid-cols-12 gap-5">
          <div className="xl:col-span-7 p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-4 text-xs">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <CreditCard className="w-4 h-4 text-emerald-400" />
                <h3 className="text-sm font-bold text-white">
                  Pay-Now Provider Configuration
                </h3>
              </div>
              <label className="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={paySettings.enabled}
                  onChange={(e) =>
                    setPaySettings((p) => ({ ...p, enabled: e.target.checked }))
                  }
                  className="rounded border-slate-600"
                />
                Enable Pay-Now Links
              </label>
            </div>

            <div>
              <label className="block text-[10px] text-slate-400 uppercase mb-1.5">
                Active Provider
              </label>
              <div className="grid grid-cols-4 gap-2">
                {["STRIPE", "PAYPAL", "ACH", "CUSTOM"].map((prov) => (
                  <button
                    key={prov}
                    type="button"
                    onClick={() =>
                      setPaySettings((p) => ({ ...p, provider: prov }))
                    }
                    className={`py-2 rounded-lg font-bold border cursor-pointer ${
                      paySettings.provider === prov
                        ? "bg-emerald-500 text-slate-950 border-emerald-400"
                        : "bg-slate-950 text-slate-300 border-slate-800 hover:bg-slate-800"
                    }`}
                  >
                    {prov}
                  </button>
                ))}
              </div>
            </div>

            {paySettings.provider === "STRIPE" && (
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Stripe Payment Link Base URL
                </label>
                <input
                  type="url"
                  value={paySettings.stripe_payment_link_base}
                  onChange={(e) =>
                    setPaySettings((p) => ({
                      ...p,
                      stripe_payment_link_base: e.target.value,
                    }))
                  }
                  placeholder="https://buy.stripe.com/your-link"
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-slate-100 font-mono"
                />
                <p className="text-[10px] text-slate-500 mt-1">
                  Automatically appends <code className="text-slate-300">client_reference_id</code> and prefilled email.
                </p>
              </div>
            )}

            {paySettings.provider === "PAYPAL" && (
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  PayPal.me Handle
                </label>
                <input
                  type="text"
                  value={paySettings.paypal_me_handle}
                  onChange={(e) =>
                    setPaySettings((p) => ({
                      ...p,
                      paypal_me_handle: e.target.value,
                    }))
                  }
                  placeholder="YourBusinessHandle"
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-slate-100 font-mono"
                />
              </div>
            )}

            {paySettings.provider === "ACH" && (
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div className="sm:col-span-2">
                  <label className="block text-[10px] text-slate-400 uppercase mb-1">
                    Bank Name
                  </label>
                  <input
                    type="text"
                    value={paySettings.ach_bank_name}
                    onChange={(e) =>
                      setPaySettings((p) => ({
                        ...p,
                        ach_bank_name: e.target.value,
                      }))
                    }
                    placeholder="First Republic / Mercury"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-[10px] text-slate-400 uppercase mb-1">
                    Routing # (Masked)
                  </label>
                  <input
                    type="text"
                    value={paySettings.ach_routing_masked}
                    onChange={(e) =>
                      setPaySettings((p) => ({
                        ...p,
                        ach_routing_masked: e.target.value,
                      }))
                    }
                    placeholder="••••••123"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-slate-100 font-mono"
                  />
                </div>
                <div>
                  <label className="block text-[10px] text-slate-400 uppercase mb-1">
                    Account # (Masked)
                  </label>
                  <input
                    type="text"
                    value={paySettings.ach_account_masked}
                    onChange={(e) =>
                      setPaySettings((p) => ({
                        ...p,
                        ach_account_masked: e.target.value,
                      }))
                    }
                    placeholder="••••••4567"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-slate-100 font-mono"
                  />
                </div>
                <div className="sm:col-span-2">
                  <label className="block text-[10px] text-slate-400 uppercase mb-1">
                    ACH Transfer Instructions
                  </label>
                  <textarea
                    rows={2}
                    value={paySettings.ach_instructions}
                    onChange={(e) =>
                      setPaySettings((p) => ({
                        ...p,
                        ach_instructions: e.target.value,
                      }))
                    }
                    placeholder="Reference your invoice number in the ACH memo field."
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-slate-100"
                  />
                </div>
              </div>
            )}

            {paySettings.provider === "CUSTOM" && (
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Custom Pay URL Template
                </label>
                <input
                  type="text"
                  value={paySettings.custom_pay_url_template}
                  onChange={(e) =>
                    setPaySettings((p) => ({
                      ...p,
                      custom_pay_url_template: e.target.value,
                    }))
                  }
                  placeholder="https://pay.example.com/{invoice_number}?amt={amount}"
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-slate-100 font-mono"
                />
                <p className="text-[10px] text-slate-500 mt-1">
                  Supports <code className="text-slate-300">{"{invoice_number}"}</code>,{" "}
                  <code className="text-slate-300">{"{amount}"}</code>,{" "}
                  <code className="text-slate-300">{"{amount_cents}"}</code>,{" "}
                  <code className="text-slate-300">{"{customer_name}"}</code>.
                </p>
              </div>
            )}

            <button
              type="button"
              disabled={busy}
              onClick={() => void handleSavePaySettings()}
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer disabled:opacity-50"
            >
              <Save className="w-3.5 h-3.5" />
              Save Payment Link Settings
            </button>
          </div>

          {/* Live Test Pay-Now Link & QR */}
          <div className="xl:col-span-5 p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-4 text-xs">
            <h3 className="text-sm font-bold text-white flex items-center gap-2">
              <QrCode className="w-4 h-4 text-sky-400" />
              Live Test Invoice &amp; Scannable QR
            </h3>

            <div className="grid grid-cols-2 gap-2.5">
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Invoice #
                </label>
                <input
                  value={testInvNumber}
                  onChange={(e) => setTestInvNumber(e.target.value)}
                  className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 font-mono text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Amount ($)
                </label>
                <input
                  type="number"
                  step="0.01"
                  value={testAmountDollars}
                  onChange={(e) => setTestAmountDollars(e.target.value)}
                  className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 font-mono text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Customer Name
                </label>
                <input
                  value={testCustomerName}
                  onChange={(e) => setTestCustomerName(e.target.value)}
                  className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Customer Email
                </label>
                <input
                  type="email"
                  value={testCustomerEmail}
                  onChange={(e) => setTestCustomerEmail(e.target.value)}
                  className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-slate-100"
                />
              </div>
            </div>

            <button
              type="button"
              disabled={busy}
              onClick={() => void handleGenerateTestPayLink()}
              className="w-full inline-flex items-center justify-center gap-1.5 px-3 py-2 rounded-xl bg-sky-500 hover:bg-sky-400 text-slate-950 font-bold cursor-pointer"
            >
              <RefreshCw className="w-3.5 h-3.5" />
              Generate Test Pay-Now Link &amp; QR
            </button>

            {resolvedPayLink && (
              <div className="p-4 rounded-xl bg-slate-950 border border-slate-800 space-y-3">
                <div className="flex items-center justify-between">
                  <span className="text-[10px] uppercase font-bold text-slate-400">
                    Resolved ({resolvedPayLink.provider})
                  </span>
                  <span className="font-mono font-bold text-emerald-400">
                    {formatCents(resolvedPayLink.amount_cents)}
                  </span>
                </div>

                {resolvedPayLink.pay_url && isSafeHttpUrl(resolvedPayLink.pay_url) ? (
                  <>
                    <a
                      href={resolvedPayLink.pay_url}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="flex items-center gap-1.5 text-sky-400 hover:underline font-mono text-[11px] break-all"
                    >
                      {resolvedPayLink.pay_url}
                      <ExternalLink className="w-3 h-3 shrink-0" />
                    </a>
                    {testQr.dataUrl ? (
                      <div className="flex flex-col items-center gap-2 pt-2">
                        <div className="p-2.5 rounded-xl bg-white shadow">
                          <img
                            src={testQr.dataUrl}
                            alt="Test Pay-Now QR Code"
                            className="w-[152px] h-[152px]"
                          />
                        </div>
                        <span className="text-[10px] text-slate-400">
                          Pure-TS QR Code (ECC Level L) — scan with phone camera
                        </span>
                      </div>
                    ) : (
                      testQr.error && (
                        <div className="text-[11px] text-amber-400">
                          QR preview unavailable: {testQr.error}
                        </div>
                      )
                    )}
                  </>
                ) : (
                  <div className="text-slate-400 text-[11px]">
                    {resolvedPayLink.ach_summary ||
                      "No URL generated (enable Pay-Now links and save provider settings first)."}
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      )}

      {/* ── SUB-TAB 3: RECURRING BILLING & REMINDERS ── */}
      {subTab === "AUTOMATION" && (
        <div className="space-y-5">
          {/* Runner Settings & Manual Batch Controls */}
          <div className="p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-4 text-xs">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-sm font-bold text-white flex items-center gap-2">
                  <Bell className="w-4 h-4 text-amber-400" />
                  Automation Runner &amp; Overdue Reminder Buckets
                </h3>
                <p className="text-xs text-slate-400">
                  Preview or run recurring invoice generation and overdue A/R reminders (default 30/60/90 day buckets).
                </p>
              </div>
              <div className="flex items-center gap-2">
                <label className="text-[10px] uppercase text-slate-400">
                  As-Of Date
                </label>
                <input
                  type="date"
                  value={asOfDate}
                  onChange={(e) => setAsOfDate(e.target.value)}
                  className="px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-slate-100"
                />
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-4 gap-3 items-end">
              <label className="flex items-center gap-2 px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-slate-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={runner.recurring_enabled}
                  onChange={(e) =>
                    setRunner((r) => ({ ...r, recurring_enabled: e.target.checked }))
                  }
                />
                Recurring Enabled
              </label>
              <label className="flex items-center gap-2 px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-slate-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={runner.reminders_enabled}
                  onChange={(e) =>
                    setRunner((r) => ({ ...r, reminders_enabled: e.target.checked }))
                  }
                />
                Reminders Enabled
              </label>
              <div>
                <label className="block text-[10px] uppercase text-slate-400 mb-1">
                  Reminder Buckets (Days CSV)
                </label>
                <input
                  value={runner.reminder_buckets_csv}
                  onChange={(e) =>
                    setRunner((r) => ({
                      ...r,
                      reminder_buckets_csv: e.target.value,
                    }))
                  }
                  placeholder="30,60,90"
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 font-mono text-slate-100"
                />
              </div>
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleSaveRunner()}
                className="inline-flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer"
              >
                <Save className="w-3.5 h-3.5" />
                Save Runner Settings
              </button>
            </div>

            <div className="flex flex-wrap items-center gap-2 pt-1">
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleRunRecurring(true)}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-100 font-semibold cursor-pointer"
              >
                <Eye className="w-3.5 h-3.5 text-sky-400" />
                Recurring Dry-Run Preview
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleRunRecurring(false)}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 font-bold cursor-pointer"
              >
                <Play className="w-3.5 h-3.5" />
                Run Recurring Now
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleRunReminders(true)}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-100 font-semibold cursor-pointer"
              >
                <Eye className="w-3.5 h-3.5 text-amber-400" />
                Reminders Dry-Run Preview
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleRunReminders(false)}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 font-bold cursor-pointer"
              >
                <Play className="w-3.5 h-3.5" />
                Run Reminders Now
              </button>
            </div>

            {/* Batch Preview / Run Result Table */}
            {batchResult && (
              <div className="space-y-2 pt-2">
                <div className="flex flex-wrap items-center justify-between gap-2 text-[11px]">
                  <span className="font-bold text-slate-200">
                    {batchResult.dry_run ? "DRY-RUN PREVIEW" : "LIVE RUN"} ·{" "}
                    {batchResult.job_type} ({batchResult.as_of_date})
                  </span>
                  <span className="text-emerald-400">{batchResult.summary}</span>
                </div>
                <div className="overflow-x-auto rounded-xl border border-slate-800">
                  <table className="w-full text-xs">
                    <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                      <tr>
                        <th className="px-3 py-2 text-left">Item / Label</th>
                        <th className="px-3 py-2 text-left">Customer</th>
                        <th className="px-3 py-2 text-right">Amount</th>
                        <th className="px-3 py-2 text-center">Due / Bucket</th>
                        <th className="px-3 py-2 text-center">Status</th>
                        <th className="px-3 py-2 text-left">Note</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/70">
                      {batchResult.items.length === 0 ? (
                        <tr>
                          <td colSpan={6} className="px-3 py-4 text-center text-slate-500">
                            No items due for {batchResult.job_type} as of {batchResult.as_of_date}.
                          </td>
                        </tr>
                      ) : (
                        batchResult.items.map((it, idx) => (
                          <tr key={`${it.entity_id}-${idx}`}>
                            <td className="px-3 py-2 font-semibold text-slate-100">
                              {it.label}
                              {it.created_doc_number && (
                                <span className="ml-1.5 font-mono text-emerald-400 text-[10px]">
                                  → #{it.created_doc_number}
                                </span>
                              )}
                            </td>
                            <td className="px-3 py-2 text-slate-300">
                              {it.customer_name}
                              {it.customer_email && (
                                <span className="block text-[10px] text-slate-500">
                                  {it.customer_email}
                                </span>
                              )}
                            </td>
                            <td className="px-3 py-2 text-right font-mono font-bold text-white">
                              {formatCents(it.amount_cents)}
                            </td>
                            <td className="px-3 py-2 text-center font-mono text-slate-300">
                              {it.due_date}
                              {it.bucket_days !== null && (
                                <span className="ml-1 px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300 text-[10px]">
                                  {it.bucket_days}d
                                </span>
                              )}
                            </td>
                            <td className="px-3 py-2 text-center">
                              <span className="px-2 py-0.5 rounded-full bg-slate-800 text-slate-200 text-[10px] font-semibold">
                                {it.status}
                              </span>
                            </td>
                            <td className="px-3 py-2 text-slate-400 text-[11px]">
                              {it.note}
                            </td>
                          </tr>
                        ))
                      )}
                    </tbody>
                  </table>
                </div>
              </div>
            )}
          </div>

          {/* Recurring Billing Schedules CRUD */}
          <div className="p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-3 text-xs">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-sm font-bold text-white">
                Recurring Billing Schedules ({schedules.length})
              </h3>
              <button
                type="button"
                onClick={() => {
                  resetSchedForm();
                  setShowSchedForm((v) => !v);
                }}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" />
                {showSchedForm ? "Cancel" : "New Schedule"}
              </button>
            </div>

            {showSchedForm && (
              <form
                onSubmit={handleSaveSchedule}
                className="p-4 rounded-xl bg-slate-950 border border-slate-800 grid grid-cols-1 md:grid-cols-3 gap-3"
              >
                <div>
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Customer
                  </label>
                  <select
                    required
                    value={schedCustomerId}
                    onChange={(e) => setSchedCustomerId(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100"
                  >
                    {customers.length === 0 && (
                      <option value="">No customers found</option>
                    )}
                    {customers.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Schedule Name
                  </label>
                  <input
                    required
                    value={schedName}
                    onChange={(e) => setSchedName(e.target.value)}
                    placeholder="Monthly Retainer"
                    className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Frequency
                  </label>
                  <select
                    value={schedFrequency}
                    onChange={(e) => setSchedFrequency(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100"
                  >
                    {FREQUENCIES.map((f) => (
                      <option key={f} value={f}>
                        {f}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Next Run Date
                  </label>
                  <input
                    required
                    type="date"
                    value={schedNextRun}
                    onChange={(e) => setSchedNextRun(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 font-mono text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Due In (Days)
                  </label>
                  <input
                    type="number"
                    min="0"
                    value={schedDaysDue}
                    onChange={(e) => setSchedDaysDue(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 font-mono text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Amount ($)
                  </label>
                  <input
                    required
                    type="number"
                    step="0.01"
                    min="0"
                    value={schedAmountDollars}
                    onChange={(e) => setSchedAmountDollars(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 font-mono text-slate-100"
                  />
                </div>
                <div className="md:col-span-2">
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Line Description
                  </label>
                  <input
                    value={schedItemDesc}
                    onChange={(e) => setSchedItemDesc(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Memo
                  </label>
                  <input
                    value={schedMemo}
                    onChange={(e) => setSchedMemo(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100"
                  />
                </div>
                <div className="md:col-span-3 flex flex-wrap items-center justify-between gap-2 pt-1">
                  <div className="flex items-center gap-4">
                    <label className="inline-flex items-center gap-2 text-slate-200 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={schedActive}
                        onChange={(e) => setSchedActive(e.target.checked)}
                      />
                      Active
                    </label>
                    <label className="inline-flex items-center gap-2 text-slate-200 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={schedAutoEmail}
                        onChange={(e) => setSchedAutoEmail(e.target.checked)}
                      />
                      Auto-Email Invoice
                    </label>
                  </div>
                  <button
                    type="submit"
                    disabled={busy}
                    className="px-4 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer"
                  >
                    {editingSchedId ? "Update Schedule" : "Create Schedule"}
                  </button>
                </div>
              </form>
            )}

            <div className="overflow-x-auto rounded-xl border border-slate-800">
              <table className="w-full text-xs">
                <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                  <tr>
                    <th className="px-3 py-2 text-left">Template</th>
                    <th className="px-3 py-2 text-left">Customer</th>
                    <th className="px-3 py-2 text-center">Frequency</th>
                    <th className="px-3 py-2 text-center">Next Run</th>
                    <th className="px-3 py-2 text-center">Runs</th>
                    <th className="px-3 py-2 text-center">Status</th>
                    <th className="px-3 py-2 text-right">Actions</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {schedules.length === 0 ? (
                    <tr>
                      <td colSpan={7} className="px-3 py-5 text-center text-slate-500">
                        No recurring billing schedules configured yet.
                      </td>
                    </tr>
                  ) : (
                    schedules.map((s) => (
                      <tr key={s.id} className="hover:bg-slate-950/60">
                        <td className="px-3 py-2 font-semibold text-slate-100">
                          {s.template_name}
                          {s.memo && (
                            <span className="block text-[10px] text-slate-400">
                              {s.memo}
                            </span>
                          )}
                        </td>
                        <td className="px-3 py-2 text-slate-300">
                          {s.customer_name}
                        </td>
                        <td className="px-3 py-2 text-center">
                          <span className="px-2 py-0.5 rounded bg-slate-800 text-slate-200 text-[10px]">
                            {s.frequency}
                          </span>
                        </td>
                        <td className="px-3 py-2 text-center font-mono text-emerald-300">
                          {s.next_run_date}
                        </td>
                        <td className="px-3 py-2 text-center font-mono text-slate-300">
                          {s.total_runs}
                        </td>
                        <td className="px-3 py-2 text-center">
                          {s.active ? (
                            <span className="px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 text-[10px] font-bold">
                              ACTIVE
                            </span>
                          ) : (
                            <span className="px-2 py-0.5 rounded-full bg-slate-800 text-slate-400 text-[10px]">
                              PAUSED
                            </span>
                          )}
                        </td>
                        <td className="px-3 py-2 text-right space-x-1.5">
                          <button
                            type="button"
                            onClick={() => handleEditSchedule(s)}
                            className="px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px] cursor-pointer"
                          >
                            Edit
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleDeleteSchedule(s.id)}
                            className="p-1 rounded bg-rose-500/10 hover:bg-rose-500/20 text-rose-400 inline-flex items-center cursor-pointer"
                            title="Delete schedule"
                          >
                            <Trash2 className="w-3 h-3" />
                          </button>
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </div>

          {/* Automation Run History Log */}
          <div className="p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-3 text-xs">
            <h3 className="text-sm font-bold text-white flex items-center gap-2">
              <History className="w-4 h-4 text-slate-400" />
              Automation Run History ({history.length})
            </h3>
            <div className="overflow-x-auto rounded-xl border border-slate-800 max-h-64 overflow-y-auto">
              <table className="w-full text-xs">
                <thead className="bg-slate-950 text-slate-400 uppercase text-[10px] sticky top-0">
                  <tr>
                    <th className="px-3 py-2 text-left">Timestamp</th>
                    <th className="px-3 py-2 text-left">Job Type</th>
                    <th className="px-3 py-2 text-center">Mode</th>
                    <th className="px-3 py-2 text-right">Processed</th>
                    <th className="px-3 py-2 text-right">Emailed</th>
                    <th className="px-3 py-2 text-left">Summary</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {history.length === 0 ? (
                    <tr>
                      <td colSpan={6} className="px-3 py-4 text-center text-slate-500">
                        No automation runs logged yet.
                      </td>
                    </tr>
                  ) : (
                    history.map((h) => (
                      <tr key={h.id}>
                        <td className="px-3 py-2 font-mono text-slate-400 text-[11px]">
                          {h.created_at}
                        </td>
                        <td className="px-3 py-2 font-semibold text-slate-200">
                          {h.job_type}
                        </td>
                        <td className="px-3 py-2 text-center">
                          {h.dry_run ? (
                            <span className="px-2 py-0.5 rounded bg-sky-500/15 text-sky-300 text-[10px]">
                              DRY RUN
                            </span>
                          ) : (
                            <span className="px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300 text-[10px] font-bold">
                              LIVE
                            </span>
                          )}
                        </td>
                        <td className="px-3 py-2 text-right font-mono text-white">
                          {h.items_processed}
                        </td>
                        <td className="px-3 py-2 text-right font-mono text-slate-300">
                          {h.items_emailed}
                        </td>
                        <td className="px-3 py-2 text-slate-300">{h.summary}</td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}

      <PrintableDocumentModal
        companyName={companyName}
        doc={printDoc}
        onClose={() => setPrintDoc(null)}
      />
    </div>
  );
};
