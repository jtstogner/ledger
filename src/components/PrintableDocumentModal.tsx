import React, { useEffect, useMemo, useState } from "react";
import { Printer, X, FileCheck2, Building2, Mail, Package, Download, Send, ExternalLink } from "lucide-react";
import {
  EmailSettings,
  EmployeePayStub,
  FormTemplateConfig,
  InvoiceBrandTemplate,
  ResolvedInvoicePayLink,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { generateQrDataUrl } from "../lib/qrSvg";
import {
  downloadEmlWithPdfAttachment,
  downloadPrintableDocPdf,
  generatePrintableDocPdfBytes,
  getSuggestedPdfFilename,
} from "../lib/pdfExport";

function isSafeLogoUrl(url?: string | null): boolean {
  if (!url) return false;
  const trimmed = url.trim();
  return /^data:image\/(png|jpeg|jpg|gif|webp|svg\+xml);base64,/i.test(trimmed) ||
    /^https:\/\//i.test(trimmed);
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

function safeHexColor(val: string | undefined | null, fallback: string): string {
  if (!val) return fallback;
  const trimmed = val.trim();
  return /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(trimmed) ? trimmed : fallback;
}

function safeFontFamily(val?: string | null): string | undefined {
  if (!val) return undefined;
  const allowed: Record<string, string> = {
    inter: "Inter, system-ui, sans-serif",
    sans: "ui-sans-serif, system-ui, sans-serif",
    serif: "Georgia, Cambria, 'Times New Roman', serif",
    mono: "ui-monospace, SFMono-Regular, Menlo, monospace",
  };
  return allowed[val.toLowerCase()] ?? undefined;
}

export interface PrintableLineItem {
  item: string;
  description: string;
  qty?: string;
  rateCents?: number;
  amountCents: number;
}

export type PrintableDocPayload =
  | {
      kind: "VOUCHER";
      docTypeTitle:
        | "INVOICE"
        | "ESTIMATE"
        | "SALES RECEIPT"
        | "CREDIT MEMO"
        | "PURCHASE ORDER"
        | "VENDOR BILL";
      docNumber: string;
      docDate: string;
      dueOrExpDate?: string;
      dueOrExpLabel?: string;
      termsOrMethod?: string;
      termsOrMethodLabel?: string;
      partyLabel: string;
      partyName: string;
      partyAddress?: string;
      statusBadge?: string;
      memo?: string;
      customerMessage?: string;
      subtotalCents: number;
      taxCents?: number;
      totalCents: number;
      paidOrAppliedCents?: number;
      balanceDueCents?: number;
      lines: PrintableLineItem[];
    }
  | {
      kind: "CHECK";
      checkNumber: string;
      checkDate: string;
      bankAccountName: string;
      payeeName: string;
      payeeAddress?: string;
      amountCents: number;
      memo: string;
      stubLines: {
        refNumber: string;
        description: string;
        amountCents: number;
      }[];
    }
  | {
      kind: "STATEMENT";
      statementDate: string;
      customerName: string;
      customerCompany?: string;
      customerAddress?: string;
      totalBalanceDueCents: number;
      rows: {
        date: string;
        docType: string;
        docNumber: string;
        description: string;
        chargeCents: number;
        creditCents: number;
        balanceDueCents: number;
      }[];
    }
  | {
      kind: "TAX_941";
      year: number;
      quarter: number;
      paycheckCount: number;
      totalWagesCents: number;
      fedTaxWithheldCents: number;
      taxableSsWagesCents: number;
      ssTaxCents: number;
      taxableMedicareWagesCents: number;
      medicareTaxCents: number;
      totalTaxesCents: number;
    }
  | {
      kind: "TAX_W2";
      year: number;
      employeeName: string;
      box1WagesCents: number;
      box2FedTaxCents: number;
      box3SsWagesCents: number;
      box4SsTaxCents: number;
      box5MedicareWagesCents: number;
      box6MedicareTaxCents: number;
      box17StateTaxCents: number;
    }
  | {
      kind: "TAX_940";
      year: number;
      employeeCount: number;
      totalPaymentsCents: number;
      exemptPaymentsCents: number;
      excessPaymentsCents: number;
      taxableFutaWagesCents: number;
      futaTaxCents: number;
      ratePct: number;
    }
  | {
      kind: "TAX_1099";
      taxYear: number;
      vendorName: string;
      vendorCompany?: string;
      vendorTin?: string;
      vendorAddress?: string;
      nonemployeeCompCents: number;
    }
  | {
      kind: "PAY_STUB";
      stub: EmployeePayStub;
    };

interface PrintableDocumentModalProps {
  companyName?: string;
  companyLegalName?: string;
  currencyCode?: string;
  doc: PrintableDocPayload | null;
  onClose: () => void;
}

const ONES = [
  "",
  "One",
  "Two",
  "Three",
  "Four",
  "Five",
  "Six",
  "Seven",
  "Eight",
  "Nine",
  "Ten",
  "Eleven",
  "Twelve",
  "Thirteen",
  "Fourteen",
  "Fifteen",
  "Sixteen",
  "Seventeen",
  "Eighteen",
  "Nineteen",
];

const TENS = [
  "",
  "",
  "Twenty",
  "Thirty",
  "Forty",
  "Fifty",
  "Sixty",
  "Seventy",
  "Eighty",
  "Ninety",
];

function convertChunkToWords(n: number): string {
  if (n === 0) return "";
  if (n < 20) return ONES[n];
  if (n < 100) {
    const t = Math.floor(n / 10);
    const r = n % 10;
    return r === 0 ? TENS[t] : `${TENS[t]}-${ONES[r]}`;
  }
  const h = Math.floor(n / 100);
  const rem = n % 100;
  return rem === 0
    ? `${ONES[h]} Hundred`
    : `${ONES[h]} Hundred ${convertChunkToWords(rem)}`;
}

export function amountCentsToCheckWords(cents: number): string {
  const absCents = Math.max(0, Math.round(Math.abs(cents)));
  const dollars = Math.floor(absCents / 100);
  const remCents = absCents % 100;
  const centsStr = `${String(remCents).padStart(2, "0")}/100`;

  if (dollars === 0) {
    return `Zero and ${centsStr} ********************************************`;
  }

  const scales = ["", "Thousand", "Million", "Billion"];
  let remaining = dollars;
  let scaleIdx = 0;
  const parts: string[] = [];

  while (remaining > 0 && scaleIdx < scales.length) {
    const chunk = remaining % 1000;
    if (chunk > 0) {
      const chunkWords = convertChunkToWords(chunk);
      parts.unshift(
        scales[scaleIdx] ? `${chunkWords} ${scales[scaleIdx]}` : chunkWords
      );
    }
    remaining = Math.floor(remaining / 1000);
    scaleIdx += 1;
  }

  const base = `${parts.join(" ")} and ${centsStr}`;
  const padStars = Math.max(4, 66 - base.length);
  return `${base} ${"*".repeat(padStars)}`;
}

export const PrintableDocumentModal: React.FC<PrintableDocumentModalProps> = ({
  companyName = "Apex Industrial Solutions, Inc.",
  companyLegalName,
  doc,
  onClose,
}) => {
  const [tpl, setTpl] = useState<FormTemplateConfig | null>(null);
  const [brandTpl, setBrandTpl] = useState<InvoiceBrandTemplate | null>(null);
  const [payLink, setPayLink] = useState<ResolvedInvoicePayLink | null>(null);
  const [packingSlipMode, setPackingSlipMode] = useState(false);
  const [showWindowAddress, setShowWindowAddress] = useState(false);
  const [envelopeType, setEnvelopeType] = useState<"NO10" | "NO8_9">("NO10");
  const [showEnvelopeGuides, setShowEnvelopeGuides] = useState(true);
  const [showEmailComposer, setShowEmailComposer] = useState(false);
  const [emailSettings, setEmailSettings] = useState<EmailSettings | null>(null);
  const [emailTo, setEmailTo] = useState("");
  const [emailSubject, setEmailSubject] = useState("");
  const [emailBody, setEmailBody] = useState("");
  const [emailNotice, setEmailNotice] = useState<string | null>(null);

  useEffect(() => {
    setPackingSlipMode(false);
    setShowWindowAddress(false);
    setShowEmailComposer(false);
    setEmailNotice(null);
    setBrandTpl(null);
    setPayLink(null);
    ledgerApi.getEmailSettings().then(setEmailSettings).catch(() => {});
    if (!doc) {
      setTpl(null);
      return;
    }
    if (doc.kind === "VOUCHER") {
      const key = doc.docTypeTitle.replace(/\s+/g, "_");
      ledgerApi
        .getFormTemplate(key)
        .then(setTpl)
        .catch(() => setTpl(null));

      if (doc.docTypeTitle === "INVOICE" || doc.docTypeTitle === "ESTIMATE") {
        ledgerApi
          .getInvoiceBrandTemplate(doc.docTypeTitle)
          .then(setBrandTpl)
          .catch(() => setBrandTpl(null));
      }
      if (doc.docTypeTitle === "INVOICE") {
        const amt =
          doc.balanceDueCents !== undefined && doc.balanceDueCents > 0
            ? doc.balanceDueCents
            : doc.totalCents;
        ledgerApi
          .buildInvoicePayLink(doc.docNumber, amt, doc.partyName)
          .then(setPayLink)
          .catch(() => setPayLink(null));
      }
    } else if (doc.kind === "STATEMENT") {
      setTpl(null);
      ledgerApi
        .getInvoiceBrandTemplate("STATEMENT")
        .then(setBrandTpl)
        .catch(() => setBrandTpl(null));
    } else {
      setTpl(null);
    }
  }, [doc]);

  const safePayUrl =
    payLink?.pay_url && isSafeHttpUrl(payLink.pay_url)
      ? payLink.pay_url.trim()
      : null;

  const qrDataUrl = useMemo(() => {
    if (!brandTpl?.show_qr_payment || !safePayUrl) return null;
    try {
      return generateQrDataUrl(safePayUrl, 108);
    } catch {
      return null;
    }
  }, [brandTpl?.show_qr_payment, safePayUrl]);

  if (!doc) return null;

  const primaryColor = safeHexColor(brandTpl?.primary_color, "#1e3a5f");
  const accentColor = safeHexColor(brandTpl?.accent_color, "#059669");
  const customFontFamily = safeFontFamily(brandTpl?.font_family);
  const logoSrc =
    brandTpl?.show_logo && isSafeLogoUrl(brandTpl.logo_data_url)
      ? brandTpl.logo_data_url.trim()
      : null;
  const showItemCol = brandTpl ? brandTpl.show_item_col : true;
  const showQtyCol = brandTpl ? brandTpl.show_qty_col : true;
  const showRateCol = brandTpl ? brandTpl.show_rate_col : true;
  const showTaxCol = brandTpl ? brandTpl.show_tax_col : true;
  const showMemo = brandTpl ? brandTpl.show_memo : true;

  const effectiveCompanyName =
    tpl?.company_display_name?.trim() || companyName;

  const buildDefaultEmailDraft = () => {
    let subject = "";
    let body = "";
    let docType = "DOCUMENT";
    let docNumber = "";
    if (doc.kind === "VOUCHER") {
      docType = doc.docTypeTitle;
      docNumber = doc.docNumber;
      subject = `${doc.docTypeTitle} #${doc.docNumber} from ${effectiveCompanyName}`;
      body = `Hello ${doc.partyName},\n\nPlease find attached ${doc.docTypeTitle} #${doc.docNumber} dated ${doc.docDate}.\nTotal: ${formatCents(doc.totalCents)}\n\n${tpl?.footer_note || "Thank you for your business!"}`;
    } else if (doc.kind === "CHECK") {
      docType = "CHECK";
      docNumber = doc.checkNumber;
      subject = `Check #${doc.checkNumber} Remittance from ${effectiveCompanyName}`;
      body = `Remittance advice for Check #${doc.checkNumber} (${formatCents(doc.amountCents)}).`;
    } else if (doc.kind === "STATEMENT") {
      docType = "STATEMENT";
      docNumber = doc.statementDate;
      subject = `Account Statement from ${effectiveCompanyName}`;
      body = `Hello ${doc.customerName},\n\nYour statement balance as of ${doc.statementDate} is ${formatCents(doc.totalBalanceDueCents)}.`;
    } else if (doc.kind === "TAX_941") {
      docType = "TAX_941";
      docNumber = `${doc.year}-Q${doc.quarter}`;
      subject = `Form 941 Q${doc.quarter} ${doc.year} Summary - ${effectiveCompanyName}`;
      body = `Form 941 Q${doc.quarter} ${doc.year}\nTotal Wages: ${formatCents(doc.totalWagesCents)}\nTotal Taxes: ${formatCents(doc.totalTaxesCents)}`;
    } else if (doc.kind === "TAX_940") {
      docType = "TAX_940";
      docNumber = `${doc.year}`;
      subject = `Form 940 ${doc.year} FUTA Summary - ${effectiveCompanyName}`;
      body = `Form 940 (${doc.year})\nTotal Payments: ${formatCents(doc.totalPaymentsCents)}\nTaxable FUTA Wages: ${formatCents(doc.taxableFutaWagesCents)}\nFUTA Tax (${doc.ratePct.toFixed(2)}%): ${formatCents(doc.futaTaxCents)}`;
    } else if (doc.kind === "TAX_W2") {
      docType = "TAX_W2";
      docNumber = `${doc.year}-${doc.employeeName}`;
      subject = `${doc.year} Form W-2 Summary for ${doc.employeeName} - ${effectiveCompanyName}`;
      body = `Hello ${doc.employeeName},\n\nYour ${doc.year} Form W-2 Box 1 wages: ${formatCents(doc.box1WagesCents)}.`;
    } else if (doc.kind === "PAY_STUB") {
      docType = "PAY_STUB";
      docNumber = doc.stub.check_number || doc.stub.id;
      subject = `Pay Stub (${doc.stub.pay_date}) for ${doc.stub.employee_name} - ${effectiveCompanyName}`;
      body = `Hello ${doc.stub.employee_name},\n\nPlease find your pay stub for period ${doc.stub.period_start} to ${doc.stub.period_end} (Pay Date: ${doc.stub.pay_date}).\nGross Pay: ${formatCents(doc.stub.gross_pay_cents)}\nNet Pay: ${formatCents(doc.stub.net_pay_cents)}`;
    } else {
      docType = "TAX_1099";
      docNumber = `${doc.taxYear}-${doc.vendorName}`;
      subject = `${doc.taxYear} Form 1099-NEC Summary for ${doc.vendorName} - ${effectiveCompanyName}`;
      body = `Hello ${doc.vendorName},\n\nYour ${doc.taxYear} Form 1099-NEC Box 1 nonemployee compensation: ${formatCents(doc.nonemployeeCompCents)}.`;
    }
    return { subject, body, docType, docNumber };
  };

  const handleToggleEmailComposer = () => {
    if (!showEmailComposer) {
      const draft = buildDefaultEmailDraft();
      setEmailSubject(draft.subject);
      setEmailBody(draft.body);
      setEmailNotice(null);
    }
    setShowEmailComposer((v) => !v);
  };

  const handleDownloadPdf = () => {
    downloadPrintableDocPdf(doc, effectiveCompanyName, companyLegalName);
  };

  const handleDownloadEmlWithPdf = async () => {
    const draft = buildDefaultEmailDraft();
    const pdfBytes = generatePrintableDocPdfBytes(
      doc,
      effectiveCompanyName,
      companyLegalName
    );
    const pdfFilename = getSuggestedPdfFilename(doc);
    downloadEmlWithPdfAttachment({
      fromName: emailSettings?.sender_name || effectiveCompanyName,
      fromEmail: emailSettings?.sender_email || "billing@company.local",
      toEmail: emailTo.trim(),
      subject: emailSubject || draft.subject,
      body: emailBody || draft.body,
      pdfFilename,
      pdfBytes,
    });
    await ledgerApi
      .recordEmailDispatch({
        doc_type: draft.docType,
        doc_number: draft.docNumber,
        recipient_email: emailTo.trim() || "(unsaved recipient)",
        subject: emailSubject || draft.subject,
        delivery_method: "EML_WITH_PDF",
      })
      .catch(() => {});
    setEmailNotice(`Downloaded ${pdfFilename.replace(".pdf", ".eml")} with PDF attached.`);
  };

  const handleOpenMailto = async () => {
    const draft = buildDefaultEmailDraft();
    const subj = emailSubject || draft.subject;
    const body = emailBody || draft.body;
    window.open(
      `mailto:${encodeURIComponent(emailTo.trim())}?subject=${encodeURIComponent(subj)}&body=${encodeURIComponent(body)}`
    );
    await ledgerApi
      .recordEmailDispatch({
        doc_type: draft.docType,
        doc_number: draft.docNumber,
        recipient_email: emailTo.trim() || "(mail client)",
        subject: subj,
        delivery_method: "MAILTO",
      })
      .catch(() => {});
    setEmailNotice("Opened system mail client and recorded outbox log.");
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-xs p-4 overflow-y-auto"
      onClick={onClose}
    >
      <div
        className={`w-full rounded-xl border border-slate-300 dark:border-slate-700 bg-slate-100 dark:bg-slate-900 shadow-2xl overflow-hidden my-auto ${
          doc.kind === "CHECK" ? "max-w-[920px]" : "max-w-4xl"
        }`}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Top Action Ribbon */}
        <div className="flex items-center justify-between px-5 py-3 bg-[#1e3a5f] text-white border-b border-slate-700 print:hidden">
          <div className="flex items-center gap-2.5">
            <FileCheck2 className="w-4 h-4 text-emerald-300" />
            <span className="text-xs font-bold uppercase tracking-wider">
              QuickBooks Print Preview —{" "}
              {doc.kind === "VOUCHER"
                ? `${doc.docTypeTitle} #${doc.docNumber}`
                : doc.kind === "CHECK"
                ? `3-Part Voucher Check #${doc.checkNumber}`
                : doc.kind === "STATEMENT"
                ? `Customer Billing Statement — ${doc.customerName}`
                : doc.kind === "TAX_941"
                ? `Form 941 — Q${doc.quarter} ${doc.year}`
                : doc.kind === "TAX_940"
                ? `Form 940 (${doc.year}) — FUTA Return`
                : doc.kind === "TAX_W2"
                ? `Form W-2 (${doc.year}) — ${doc.employeeName}`
                : doc.kind === "PAY_STUB"
                ? `Pay Stub — ${doc.stub.employee_name} (${doc.stub.pay_date})`
                : `Form 1099-NEC (${doc.taxYear}) — ${doc.vendorName}`}
            </span>
          </div>
          <div className="flex items-center gap-2">
            {doc.kind === "VOUCHER" && (
              <button
                type="button"
                onClick={() => setPackingSlipMode((v) => !v)}
                className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-semibold cursor-pointer ${
                  packingSlipMode
                    ? "bg-amber-500 text-slate-950"
                    : "bg-white/10 hover:bg-white/20 text-white"
                }`}
              >
                <Package className="w-3.5 h-3.5" />
                {packingSlipMode ? "Standard View" : "Packing Slip"}
              </button>
            )}
            {doc.kind === "CHECK" && (
              <>
                {doc.payeeAddress && (
                  <label
                    className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs font-semibold cursor-pointer select-none ${
                      showWindowAddress
                        ? "bg-amber-500 text-slate-950"
                        : "bg-white/10 hover:bg-white/20 text-white"
                    }`}
                    title="Print Payee Name & Mailing Address inside the window envelope zone"
                  >
                    <input
                      type="checkbox"
                      checked={showWindowAddress}
                      onChange={(e) => setShowWindowAddress(e.target.checked)}
                      className="rounded border-slate-400"
                    />
                    Window Address
                  </label>
                )}

                <select
                  value={envelopeType}
                  onChange={(e) =>
                    setEnvelopeType(e.target.value as "NO10" | "NO8_9")
                  }
                  className="px-2 py-1.5 rounded-md bg-white/10 text-white border border-white/20 text-xs font-medium cursor-pointer focus:outline-none"
                  title="Target Window Envelope Format"
                >
                  <option value="NO10" className="text-slate-900">
                    #10 Window Envelope
                  </option>
                  <option value="NO8_9" className="text-slate-900">
                    #8 / #9 Check Envelope
                  </option>
                </select>

                <label
                  className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs font-medium cursor-pointer select-none ${
                    showEnvelopeGuides
                      ? "bg-sky-500/30 border border-sky-300/40 text-white"
                      : "bg-white/10 hover:bg-white/20 text-white"
                  }`}
                  title="Show fold ticks and window alignment overlay"
                >
                  <input
                    type="checkbox"
                    checked={showEnvelopeGuides}
                    onChange={(e) => setShowEnvelopeGuides(e.target.checked)}
                    className="rounded border-slate-400"
                  />
                  Fold &amp; Window Guides
                </label>
              </>
            )}
            <button
              type="button"
              onClick={handleToggleEmailComposer}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-semibold cursor-pointer ${
                showEmailComposer
                  ? "bg-sky-500 text-slate-950"
                  : "bg-sky-600 hover:bg-sky-500 text-white"
              }`}
            >
              <Mail className="w-3.5 h-3.5" />
              Email / .EML
            </button>
            <button
              type="button"
              onClick={handleDownloadPdf}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-amber-500 hover:bg-amber-400 text-slate-950 text-xs font-semibold cursor-pointer"
            >
              <Download className="w-3.5 h-3.5" />
              Download PDF
            </button>
            <button
              type="button"
              onClick={() => window.print()}
              className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-md bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold shadow-xs cursor-pointer"
            >
              <Printer className="w-3.5 h-3.5" />
              Print
            </button>
            <button
              type="button"
              onClick={onClose}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-md bg-white/10 hover:bg-white/20 text-white text-xs font-medium cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
              Close
            </button>
          </div>
        </div>

        {/* Inline Email / .EML Composer */}
        {showEmailComposer && (
          <div className="p-4 bg-slate-900 border-b border-slate-700 text-xs text-slate-100 space-y-2.5 print:hidden">
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Recipient Email
                </label>
                <input
                  type="email"
                  value={emailTo}
                  onChange={(e) => setEmailTo(e.target.value)}
                  placeholder="client@example.com"
                  className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-700 text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">
                  Subject
                </label>
                <input
                  type="text"
                  value={emailSubject}
                  onChange={(e) => setEmailSubject(e.target.value)}
                  className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-700 text-slate-100"
                />
              </div>
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 uppercase mb-1">
                Message Body
              </label>
              <textarea
                rows={3}
                value={emailBody}
                onChange={(e) => setEmailBody(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-700 text-slate-100"
              />
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="text-[11px] text-emerald-400">
                {emailNotice ||
                  "Downloads a ready-to-send .EML draft with the vector PDF already attached (opens in Outlook / Apple Mail / Thunderbird)."}
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={handleDownloadEmlWithPdf}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer"
                >
                  <Download className="w-3.5 h-3.5" />
                  Download .EML (PDF Attached)
                </button>
                <button
                  type="button"
                  onClick={handleOpenMailto}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded bg-sky-600 hover:bg-sky-500 text-white font-semibold cursor-pointer"
                >
                  <Send className="w-3.5 h-3.5" />
                  Open Mail App
                </button>
              </div>
            </div>
          </div>
        )}

        {/* Printable Paper Sheet */}
        <div className="p-6 max-h-[84vh] overflow-auto bg-slate-200/70 dark:bg-slate-950/80">
          <div
            className={`qb-print-sheet mx-auto bg-white text-slate-900 shadow-lg border border-slate-300 font-sans ${
              doc.kind === "CHECK"
                ? "qb-check-sheet w-[8.5in] h-[11in] p-0 relative"
                : "max-w-3xl p-8"
            }`}
            style={
              doc.kind !== "CHECK" && customFontFamily
                ? { fontFamily: customFontFamily }
                : undefined
            }
          >
            {doc.kind === "VOUCHER" && (
              <div>
                {/* Header */}
                <div
                  className="flex items-start justify-between border-b-2 pb-5 mb-6"
                  style={{ borderColor: primaryColor }}
                >
                  <div>
                    <div className="flex items-center gap-3">
                      {logoSrc && (
                        <img
                          src={logoSrc}
                          alt={`${effectiveCompanyName} logo`}
                          className="h-11 max-w-[140px] object-contain"
                        />
                      )}
                      <div>
                        <div
                          className="flex items-center gap-2 font-black text-xl tracking-tight"
                          style={{ color: primaryColor }}
                        >
                          {!logoSrc && <Building2 className="w-5 h-5" />}
                          {effectiveCompanyName}
                        </div>
                        {companyLegalName &&
                          companyLegalName !== effectiveCompanyName && (
                            <div className="text-xs text-slate-500 mt-0.5">
                              {companyLegalName}
                            </div>
                          )}
                      </div>
                    </div>
                    <div className="text-[11px] text-slate-500 mt-1.5">
                      {tpl?.header_note?.trim() ||
                        "Official Accounting Document • Generated by Ledger Desktop"}
                    </div>
                  </div>
                  <div className="text-right">
                    <div
                      className="text-2xl font-black tracking-tight"
                      style={{ color: primaryColor }}
                    >
                      {packingSlipMode
                        ? "PACKING SLIP"
                        : brandTpl?.header_title?.trim() || doc.docTypeTitle}
                    </div>
                    <div className="mt-1 inline-grid grid-cols-2 border border-slate-300 text-xs">
                      <div className="px-2.5 py-1 bg-slate-100 font-semibold border-r border-b border-slate-300">
                        DATE
                      </div>
                      <div className="px-2.5 py-1 bg-slate-100 font-semibold border-b border-slate-300">
                        NUMBER
                      </div>
                      <div className="px-2.5 py-1 font-mono border-r border-slate-300">
                        {doc.docDate}
                      </div>
                      <div className="px-2.5 py-1 font-mono font-bold">
                        {doc.docNumber}
                      </div>
                    </div>
                  </div>
                </div>

                {/* Party & Terms Row */}
                <div className="grid grid-cols-2 gap-6 mb-6">
                  <div className="border border-slate-300 rounded-xs">
                    <div
                      className="text-white text-[11px] font-bold uppercase tracking-wider px-3 py-1"
                      style={{ backgroundColor: primaryColor }}
                    >
                      {doc.partyLabel}
                    </div>
                    <div className="p-3 text-xs space-y-1">
                      <div className="font-bold text-sm text-slate-900">
                        {doc.partyName}
                      </div>
                      {doc.partyAddress && (
                        <div className="text-slate-600 whitespace-pre-line">
                          {doc.partyAddress}
                        </div>
                      )}
                    </div>
                  </div>

                  <div className="flex flex-col justify-between">
                    <div className="grid grid-cols-2 border border-slate-300 text-xs">
                      <div className="px-3 py-1.5 bg-slate-100 font-bold border-r border-b border-slate-300">
                        {doc.termsOrMethodLabel ?? "TERMS"}
                      </div>
                      <div className="px-3 py-1.5 bg-slate-100 font-bold border-b border-slate-300">
                        {doc.dueOrExpLabel ?? "DUE DATE"}
                      </div>
                      <div className="px-3 py-1.5 border-r border-slate-300">
                        {doc.termsOrMethod || "Net 30"}
                      </div>
                      <div className="px-3 py-1.5 font-mono">
                        {doc.dueOrExpDate || doc.docDate}
                      </div>
                    </div>
                    {doc.statusBadge && (
                      <div className="text-right mt-2">
                        <span
                          className="inline-block px-2.5 py-0.5 rounded-xs border text-[11px] font-bold uppercase tracking-wider"
                          style={{ borderColor: accentColor, color: accentColor }}
                        >
                          STATUS: {doc.statusBadge}
                        </span>
                      </div>
                    )}
                  </div>
                </div>

                {/* Line Items Table */}
                <table className="w-full border border-slate-300 text-xs mb-6">
                  <thead>
                    <tr
                      className="text-white uppercase text-[11px]"
                      style={{ backgroundColor: primaryColor }}
                    >
                      {showItemCol && (
                        <th className="py-2 px-3 text-left border-r border-slate-400/40">
                          Item / Account
                        </th>
                      )}
                      <th className="py-2 px-3 text-left border-r border-slate-400/40">
                        Description
                      </th>
                      {showQtyCol && (
                        <th className="py-2 px-3 text-right border-r border-slate-400/40 w-20">
                          Qty
                        </th>
                      )}
                      {!packingSlipMode && (
                        <>
                          {showRateCol && (
                            <th className="py-2 px-3 text-right border-r border-slate-400/40 w-28">
                              Rate
                            </th>
                          )}
                          <th className="py-2 px-3 text-right w-28">Amount</th>
                        </>
                      )}
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200">
                    {doc.lines.map((l, idx) => (
                      <tr key={idx} className="align-top">
                        {showItemCol && (
                          <td className="py-2 px-3 font-semibold border-r border-slate-200">
                            {l.item}
                          </td>
                        )}
                        <td className="py-2 px-3 text-slate-700 border-r border-slate-200">
                          {l.description}
                        </td>
                        {showQtyCol && (
                          <td
                            className={`py-2 px-3 text-right font-mono ${
                              !packingSlipMode ? "border-r border-slate-200" : ""
                            }`}
                          >
                            {l.qty ?? "1"}
                          </td>
                        )}
                        {!packingSlipMode && (
                          <>
                            {showRateCol && (
                              <td className="py-2 px-3 text-right font-mono border-r border-slate-200">
                                {l.rateCents !== undefined
                                  ? formatCents(l.rateCents)
                                  : formatCents(l.amountCents)}
                              </td>
                            )}
                            <td className="py-2 px-3 text-right font-mono font-semibold">
                              {formatCents(l.amountCents)}
                            </td>
                          </>
                        )}
                      </tr>
                    ))}
                  </tbody>
                </table>

                {/* Footer & Totals */}
                <div className="grid grid-cols-2 gap-6 items-end pt-2 border-t border-slate-300">
                  <div className="text-xs space-y-2.5">
                    {doc.customerMessage && (
                      <div>
                        <div className="font-bold text-slate-700 uppercase text-[10px]">
                          Customer Message
                        </div>
                        <div className="italic text-slate-600">
                          {doc.customerMessage}
                        </div>
                      </div>
                    )}
                    {showMemo && doc.memo && (
                      <div>
                        <div className="font-bold text-slate-700 uppercase text-[10px]">
                          Memo
                        </div>
                        <div className="text-slate-600">{doc.memo}</div>
                      </div>
                    )}
                    {brandTpl?.payment_instructions?.trim() && (
                      <div className="rounded border border-slate-200 bg-slate-50 p-2 text-[11px] text-slate-700">
                        <div className="font-bold uppercase text-[10px] text-slate-500 mb-0.5">
                          Payment Instructions
                        </div>
                        <div className="whitespace-pre-line">
                          {brandTpl.payment_instructions}
                        </div>
                      </div>
                    )}
                    {payLink?.ach_summary && !brandTpl?.payment_instructions?.trim() && (
                      <div className="rounded border border-slate-200 bg-slate-50 p-2 text-[11px] text-slate-700">
                        <div className="font-bold uppercase text-[10px] text-slate-500 mb-0.5">
                          ACH / Bank Transfer
                        </div>
                        <div>{payLink.ach_summary}</div>
                      </div>
                    )}
                    {(safePayUrl || qrDataUrl) && !packingSlipMode && (
                      <div className="flex items-center gap-3 rounded border border-slate-200 bg-slate-50 p-2.5">
                        {qrDataUrl && (
                          <img
                            src={qrDataUrl}
                            alt="Scan to pay QR code"
                            className="w-20 h-20 border border-slate-200 bg-white p-0.5 shrink-0"
                          />
                        )}
                        <div className="space-y-1 min-w-0">
                          <div className="text-[10px] font-bold uppercase tracking-wider text-slate-500">
                            Pay Online ({payLink?.provider || "LINK"})
                          </div>
                          {safePayUrl && (
                            <a
                              href={safePayUrl}
                              target="_blank"
                              rel="noopener noreferrer"
                              className="inline-flex items-center gap-1 px-2.5 py-1 rounded text-white text-[11px] font-bold no-underline"
                              style={{ backgroundColor: accentColor }}
                            >
                              Pay Now
                              <ExternalLink className="w-3 h-3" />
                            </a>
                          )}
                          {qrDataUrl && (
                            <div className="text-[10px] text-slate-500">
                              Scan QR code with phone camera to pay
                            </div>
                          )}
                        </div>
                      </div>
                    )}
                    {(brandTpl?.footer_note?.trim() || tpl?.footer_note?.trim()) && (
                      <div className="text-[11px] text-slate-500 pt-1">
                        {brandTpl?.footer_note?.trim() || tpl?.footer_note}
                      </div>
                    )}
                  </div>

                  {!packingSlipMode ? (
                    <div className="border border-slate-300 text-xs divide-y divide-slate-200">
                      <div className="flex justify-between px-3 py-1.5">
                        <span className="text-slate-600">Subtotal</span>
                        <span className="font-mono font-semibold">
                          {formatCents(doc.subtotalCents)}
                        </span>
                      </div>
                      {showTaxCol && (doc.taxCents ?? 0) > 0 && (
                        <div className="flex justify-between px-3 py-1.5">
                          <span className="text-slate-600">Sales Tax</span>
                          <span className="font-mono">
                            {formatCents(doc.taxCents ?? 0)}
                          </span>
                        </div>
                      )}
                      <div className="flex justify-between px-3 py-2 bg-slate-100 font-bold text-sm">
                        <span>Total</span>
                        <span className="font-mono">
                          {formatCents(doc.totalCents)}
                        </span>
                      </div>
                      {doc.paidOrAppliedCents !== undefined && (
                        <div className="flex justify-between px-3 py-1.5 text-slate-600">
                          <span>Payments / Credits Applied</span>
                          <span className="font-mono">
                            -{formatCents(doc.paidOrAppliedCents)}
                          </span>
                        </div>
                      )}
                      {doc.balanceDueCents !== undefined && (
                        <div
                          className="flex justify-between px-3 py-2 text-white font-bold text-sm"
                          style={{ backgroundColor: primaryColor }}
                        >
                          <span>Balance Due</span>
                          <span className="font-mono">
                            {formatCents(doc.balanceDueCents)}
                          </span>
                        </div>
                      )}
                    </div>
                  ) : (
                    <div className="border border-slate-300 p-3 text-xs space-y-2 text-slate-600">
                      <div className="font-bold uppercase text-[10px] text-slate-700">
                        Received By / Inspection
                      </div>
                      <div className="pt-4 border-b border-slate-400" />
                      <div className="flex justify-between text-[10px] text-slate-500">
                        <span>Signature</span>
                        <span>Date</span>
                      </div>
                    </div>
                  )}
                </div>
              </div>
            )}

            {doc.kind === "CHECK" && (
              <div className="relative w-[8.5in] h-[11in] bg-white text-slate-900 select-text">
                {/* Part 1: Standard US Business Check Face (8.5in x 3.5in top section) */}
                <div className="w-[8.5in] h-[3.5in] bg-[#f8fafc] border-b border-dashed border-slate-400 relative overflow-hidden">
                  {/* Top Header: Drawer & Check No / Date */}
                  <div className="absolute top-[0.26in] left-[0.42in] right-[0.42in] flex items-start justify-between">
                    <div>
                      <div className="font-bold text-sm text-slate-900 leading-tight">
                        {companyName}
                      </div>
                      <div className="text-[11px] text-slate-500">
                        Drawn on: {doc.bankAccountName}
                      </div>
                    </div>
                    <div className="text-right">
                      <div className="font-mono font-bold text-base text-slate-900 leading-tight">
                        No. {doc.checkNumber}
                      </div>
                      <div className="text-xs text-slate-600 mt-1">
                        DATE:{" "}
                        <span className="font-mono font-semibold border-b border-slate-400 px-2">
                          {doc.checkDate}
                        </span>
                      </div>
                    </div>
                  </div>

                  {/* Pay to the Order of + Numeric Box */}
                  <div className="absolute top-[0.95in] left-[0.42in] right-[0.42in] flex items-center gap-3">
                    <div className="text-[11px] font-bold uppercase tracking-wider text-slate-600 w-28 shrink-0 leading-tight">
                      PAY TO THE ORDER OF
                    </div>
                    <div className="flex-1 border-b border-slate-400 py-0.5 px-2 font-bold text-sm text-slate-900 truncate">
                      {doc.payeeName}
                    </div>
                    <div className="flex items-center gap-1 shrink-0">
                      <span className="font-bold text-sm">$</span>
                      <div className="border border-slate-500 bg-white px-3 py-1 font-mono font-bold text-sm min-w-[128px] text-right">
                        {formatCents(doc.amountCents).replace(/^\$/, "")}
                      </div>
                    </div>
                  </div>

                  {/* Amount in Words Line */}
                  <div className="absolute top-[1.42in] left-[0.42in] right-[0.42in] flex items-center gap-2">
                    <div className="flex-1 border-b border-slate-400 py-0.5 px-2 font-mono text-xs text-slate-800 truncate">
                      {amountCentsToCheckWords(doc.amountCents)}
                    </div>
                    <span className="text-[11px] font-bold uppercase text-slate-600">
                      DOLLARS
                    </span>
                  </div>

                  {/* Calibrated Window Envelope Address Zone (2.00" - 2.68" from top; left 0.875" for #10 or 0.75" for #8/#9) */}
                  <div
                    className={`absolute top-[1.96in] h-[0.72in] flex flex-col justify-center px-1.5 text-xs leading-snug overflow-hidden ${
                      envelopeType === "NO10"
                        ? "left-[0.875in] w-[4.0in]"
                        : "left-[0.75in] w-[3.5in]"
                    }`}
                  >
                    {showEnvelopeGuides && (
                      <div className="qb-print-hidden absolute inset-0 border border-dashed border-sky-500/80 bg-sky-500/5 rounded-xs pointer-events-none">
                        <span className="absolute -top-0.5 right-1 px-1 bg-white/90 text-[9px] font-mono text-sky-700">
                          {envelopeType === "NO10"
                            ? '#10 Window (0.88"L · 2.0"T)'
                            : '#8/#9 Window (0.75"L · 2.0"T)'}
                        </span>
                      </div>
                    )}
                    {showWindowAddress && doc.payeeAddress && (
                      <div className="relative z-10">
                        <div className="font-semibold text-slate-800 truncate">
                          {doc.payeeName}
                        </div>
                        <div className="text-slate-600 whitespace-pre-line">
                          {doc.payeeAddress}
                        </div>
                      </div>
                    )}
                  </div>

                  {/* Memo & Authorized Signature aligned on the same horizontal plane just above MICR */}
                  <div className="absolute top-[2.72in] left-[0.42in] right-[0.42in] grid grid-cols-2 gap-6 items-start">
                    <div className="flex items-end gap-2">
                      <span className="text-[10px] font-bold uppercase text-slate-500 pb-0.5 shrink-0">
                        MEMO:
                      </span>
                      <span className="flex-1 border-b border-slate-400 text-xs pb-0.5 min-h-[20px] truncate">
                        {doc.memo}
                      </span>
                    </div>
                    <div className="text-right">
                      <div className="border-b border-slate-500 min-h-[20px] pb-0.5" />
                      <div className="text-[10px] uppercase tracking-wider text-slate-500 mt-0.5">
                        AUTHORIZED SIGNATURE
                      </div>
                    </div>
                  </div>

                  {/* Simulated MICR Strip inside bottom 0.35" clear band */}
                  <div className="absolute bottom-[0.10in] left-[0.42in] right-[0.42in] pt-1 border-t border-dashed border-slate-300 text-center font-mono tracking-[0.25em] text-xs text-slate-700">
                    ⑆{doc.checkNumber.replace(/[^0-9]/g, "").padStart(6, "0")}⑆
                    &nbsp;&nbsp;⑈021000021⑈&nbsp;&nbsp;1000489201⑈
                  </div>
                </div>

                {/* Perforation Label at 3.5" (and #8/#9 Fold Line) */}
                {showEnvelopeGuides && (
                  <div className="absolute top-[3.42in] inset-x-0 flex items-center justify-between px-2 pointer-events-none">
                    <span className="px-1.5 bg-white text-[9px] font-mono text-slate-500">
                      ▸ {envelopeType === "NO8_9" ? "FOLD & PERFORATION (3.5\")" : "CHECK PERFORATION (3.5\")"}
                    </span>
                    <span className="px-1.5 bg-white text-[9px] font-mono text-slate-500">
                      (3.5&quot;) ◂
                    </span>
                  </div>
                )}

                {/* #10 Envelope Tri-Fold Line 1 (3.67" from top) & Line 2 (7.33" from top) */}
                {envelopeType === "NO10" && showEnvelopeGuides && (
                  <>
                    <div className="absolute top-[3.67in] inset-x-0 border-t border-dotted border-sky-600/80 flex items-center justify-between px-2 pointer-events-none">
                      <span className="-mt-2 px-1.5 bg-white text-[9px] font-mono font-semibold text-sky-700">
                        ▸ #10 FOLD LINE 1 (3.67&quot; — folds check into window)
                      </span>
                      <span className="-mt-2 px-1.5 bg-white text-[9px] font-mono font-semibold text-sky-700">
                        #10 FOLD (3.67&quot;) ◂
                      </span>
                    </div>
                    <div className="absolute top-[7.33in] inset-x-0 border-t border-dotted border-sky-600/80 flex items-center justify-between px-2 pointer-events-none">
                      <span className="-mt-2 px-1.5 bg-white text-[9px] font-mono font-semibold text-sky-700">
                        ▸ #10 FOLD LINE 2 (7.33&quot; — bottom tri-fold crease)
                      </span>
                      <span className="-mt-2 px-1.5 bg-white text-[9px] font-mono font-semibold text-sky-700">
                        #10 FOLD (7.33&quot;) ◂
                      </span>
                    </div>
                  </>
                )}

                {/* Part 2: Vendor Remittance Stub (3.5in -> 7.0in) */}
                <div className="w-[8.5in] h-[3.5in] px-[0.42in] pt-[0.34in] pb-[0.25in] border-b border-dashed border-slate-400 text-xs flex flex-col justify-between">
                  <div>
                    <div className="flex items-center justify-between border-b border-slate-300 pb-1.5 mb-2">
                      <span className="font-bold text-[10px] uppercase tracking-wider text-slate-500">
                        VENDOR REMITTANCE STUB — DETACH BEFORE DEPOSITING
                      </span>
                      <span className="font-mono text-[11px]">
                        {companyName} • Check #{doc.checkNumber} • {doc.checkDate} • Payee:{" "}
                        <strong>{doc.payeeName}</strong>
                      </span>
                    </div>
                    <table className="w-full text-xs">
                      <thead>
                        <tr className="text-left text-[10px] uppercase text-slate-500 border-b border-slate-200">
                          <th className="py-1">Account / Bill Ref</th>
                          <th className="py-1">Description / Memo</th>
                          <th className="py-1 text-right">Amount</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-100">
                        {doc.stubLines.map((sl, sIdx) => (
                          <tr key={sIdx}>
                            <td className="py-1 font-mono font-semibold">
                              {sl.refNumber}
                            </td>
                            <td className="py-1 text-slate-600">
                              {sl.description}
                            </td>
                            <td className="py-1 text-right font-mono">
                              {formatCents(sl.amountCents)}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                      <tfoot>
                        <tr className="border-t border-slate-300 font-bold">
                          <td colSpan={2} className="py-1.5 text-right pr-3">
                            Total Check Amount:
                          </td>
                          <td className="py-1.5 text-right font-mono">
                            {formatCents(doc.amountCents)}
                          </td>
                        </tr>
                      </tfoot>
                    </table>
                  </div>
                  {showEnvelopeGuides && (
                    <div className="flex items-center justify-between text-[9px] font-mono text-slate-400">
                      <span>▸ PERFORATION (7.0&quot;)</span>
                      <span>(7.0&quot;) ◂</span>
                    </div>
                  )}
                </div>

                {/* Part 3: Company File Voucher Copy (7.0in -> 11.0in) */}
                <div className="w-[8.5in] h-[4.0in] px-[0.42in] pt-[0.42in] pb-[0.30in] text-xs">
                  <div className="flex items-center justify-between border-b border-slate-300 pb-1.5 mb-2">
                    <span className="font-bold text-[10px] uppercase tracking-wider text-slate-500">
                      COMPANY FILE VOUCHER COPY — RETAIN FOR AUDIT TRAIL
                    </span>
                    <span className="font-mono text-[11px]">
                      {companyName} • Check #{doc.checkNumber} • {doc.checkDate} • Payee:{" "}
                      <strong>{doc.payeeName}</strong>
                    </span>
                  </div>
                  <table className="w-full text-xs">
                    <thead>
                      <tr className="text-left text-[10px] uppercase text-slate-500 border-b border-slate-200">
                        <th className="py-1">Account / Bill Ref</th>
                        <th className="py-1">Description / Memo</th>
                        <th className="py-1 text-right">Amount</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                      {doc.stubLines.map((sl, sIdx) => (
                        <tr key={sIdx}>
                          <td className="py-1 font-mono font-semibold">
                            {sl.refNumber}
                          </td>
                          <td className="py-1 text-slate-600">
                            {sl.description}
                          </td>
                          <td className="py-1 text-right font-mono">
                            {formatCents(sl.amountCents)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                    <tfoot>
                      <tr className="border-t border-slate-300 font-bold">
                        <td colSpan={2} className="py-1.5 text-right pr-3">
                          Total Check Amount:
                        </td>
                        <td className="py-1.5 text-right font-mono">
                          {formatCents(doc.amountCents)}
                        </td>
                      </tr>
                    </tfoot>
                  </table>
                </div>
              </div>
            )}

            {doc.kind === "STATEMENT" && (
              <div>
                <div
                  className="flex items-start justify-between border-b-2 pb-4 mb-5"
                  style={{ borderColor: primaryColor }}
                >
                  <div className="flex items-center gap-3">
                    {logoSrc && (
                      <img
                        src={logoSrc}
                        alt={`${companyName} logo`}
                        className="h-10 max-w-[130px] object-contain"
                      />
                    )}
                    <div>
                      <div
                        className="text-xl font-black"
                        style={{ color: primaryColor }}
                      >
                        {companyName}
                      </div>
                      <div className="text-xs text-slate-500 mt-0.5">
                        Customer Billing Statement & Account Activity
                      </div>
                    </div>
                  </div>
                  <div className="text-right">
                    <div
                      className="text-xl font-black"
                      style={{ color: primaryColor }}
                    >
                      {brandTpl?.header_title?.trim() || "STATEMENT"}
                    </div>
                    <div className="text-xs font-mono mt-1">
                      Statement Date: <strong>{doc.statementDate}</strong>
                    </div>
                  </div>
                </div>

                <div className="flex items-center justify-between mb-6 bg-slate-50 border border-slate-300 p-3.5 text-xs">
                  <div>
                    <div className="text-[10px] font-bold uppercase text-slate-500">
                      STATEMENT FOR CUSTOMER
                    </div>
                    <div className="text-sm font-bold text-slate-900 mt-0.5">
                      {doc.customerName}
                    </div>
                    {doc.customerCompany && (
                      <div className="text-slate-600">{doc.customerCompany}</div>
                    )}
                    {doc.customerAddress && (
                      <div className="text-slate-500">{doc.customerAddress}</div>
                    )}
                  </div>
                  <div className="text-right">
                    <div className="text-[10px] font-bold uppercase text-slate-500">
                      TOTAL AMOUNT DUE
                    </div>
                    <div
                      className="text-lg font-mono font-black"
                      style={{ color: primaryColor }}
                    >
                      {formatCents(doc.totalBalanceDueCents)}
                    </div>
                  </div>
                </div>

                <table className="w-full border border-slate-300 text-xs">
                  <thead>
                    <tr
                      className="text-white text-[11px] uppercase"
                      style={{ backgroundColor: primaryColor }}
                    >
                      <th className="py-2 px-2.5 text-left">Date</th>
                      <th className="py-2 px-2.5 text-left">Type</th>
                      <th className="py-2 px-2.5 text-left">Ref #</th>
                      <th className="py-2 px-2.5 text-left">Description</th>
                      <th className="py-2 px-2.5 text-right">Charges</th>
                      <th className="py-2 px-2.5 text-right">Credits / Pmts</th>
                      <th className="py-2 px-2.5 text-right">Open Balance</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200">
                    {doc.rows.map((r, idx) => (
                      <tr key={idx}>
                        <td className="py-1.5 px-2.5 font-mono">{r.date}</td>
                        <td className="py-1.5 px-2.5 font-semibold">
                          {r.docType}
                        </td>
                        <td className="py-1.5 px-2.5 font-mono">
                          {r.docNumber}
                        </td>
                        <td className="py-1.5 px-2.5 text-slate-600">
                          {r.description}
                        </td>
                        <td className="py-1.5 px-2.5 text-right font-mono">
                          {r.chargeCents > 0 ? formatCents(r.chargeCents) : "—"}
                        </td>
                        <td className="py-1.5 px-2.5 text-right font-mono text-emerald-700">
                          {r.creditCents > 0
                            ? `-${formatCents(r.creditCents)}`
                            : "—"}
                        </td>
                        <td className="py-1.5 px-2.5 text-right font-mono font-semibold">
                          {formatCents(r.balanceDueCents)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                  <tfoot>
                    <tr className="bg-slate-100 font-bold border-t-2 border-slate-400">
                      <td colSpan={6} className="py-2 px-3 text-right">
                        Total Ending Balance Due:
                      </td>
                      <td className="py-2 px-2.5 text-right font-mono text-sm">
                        {formatCents(doc.totalBalanceDueCents)}
                      </td>
                    </tr>
                  </tfoot>
                </table>

                {(brandTpl?.payment_instructions?.trim() || brandTpl?.footer_note?.trim()) && (
                  <div className="mt-5 pt-3 border-t border-slate-200 text-[11px] text-slate-600 space-y-1.5">
                    {brandTpl?.payment_instructions?.trim() && (
                      <div className="whitespace-pre-line">
                        <strong className="uppercase text-[10px] text-slate-500 mr-1.5">
                          Payment Instructions:
                        </strong>
                        {brandTpl.payment_instructions}
                      </div>
                    )}
                    {brandTpl?.footer_note?.trim() && (
                      <div className="text-slate-500">{brandTpl.footer_note}</div>
                    )}
                  </div>
                )}
              </div>
            )}

            {doc.kind === "TAX_941" && (
              <div className="space-y-5 text-xs">
                <div className="flex items-start justify-between border-b-2 border-slate-900 pb-3">
                  <div>
                    <div className="text-[10px] font-bold uppercase tracking-wider text-slate-500">
                      Department of the Treasury — Internal Revenue Service (Worksheet)
                    </div>
                    <div className="text-xl font-black text-slate-900 mt-0.5">
                      Form 941: Employer&apos;s QUARTERLY Federal Tax Return
                    </div>
                    <div className="text-xs font-semibold text-slate-700 mt-1">
                      Employer: {effectiveCompanyName}
                      {companyLegalName && companyLegalName !== effectiveCompanyName
                        ? ` (${companyLegalName})`
                        : ""}
                    </div>
                  </div>
                  <div className="border-2 border-slate-900 px-3 py-2 text-right">
                    <div className="text-[10px] font-bold uppercase text-slate-600">
                      Report for Quarter
                    </div>
                    <div className="text-base font-mono font-black">
                      Q{doc.quarter} · {doc.year}
                    </div>
                  </div>
                </div>

                <div className="border border-slate-400 divide-y divide-slate-300">
                  <div className="bg-slate-900 text-white px-3 py-1.5 font-bold uppercase text-[11px]">
                    Part 1: Answer these questions for this quarter
                  </div>
                  <div className="flex justify-between px-3 py-2">
                    <span>
                      <strong>1.</strong> Number of paychecks issued in quarter
                    </span>
                    <span className="font-mono font-bold">{doc.paycheckCount}</span>
                  </div>
                  <div className="flex justify-between px-3 py-2">
                    <span>
                      <strong>2.</strong> Wages, tips, and other compensation
                    </span>
                    <span className="font-mono font-bold">
                      {formatCents(doc.totalWagesCents)}
                    </span>
                  </div>
                  <div className="flex justify-between px-3 py-2">
                    <span>
                      <strong>3.</strong> Federal income tax withheld from wages, tips, and other compensation
                    </span>
                    <span className="font-mono font-bold">
                      {formatCents(doc.fedTaxWithheldCents)}
                    </span>
                  </div>
                  <div className="flex justify-between px-3 py-2 bg-slate-50">
                    <span>
                      <strong>5a.</strong> Taxable social security wages (
                      {formatCents(doc.taxableSsWagesCents)}) × 12.4%
                    </span>
                    <span className="font-mono font-bold">
                      {formatCents(doc.ssTaxCents)}
                    </span>
                  </div>
                  <div className="flex justify-between px-3 py-2 bg-slate-50">
                    <span>
                      <strong>5c.</strong> Taxable Medicare wages &amp; tips (
                      {formatCents(doc.taxableMedicareWagesCents)}) × 2.9%
                    </span>
                    <span className="font-mono font-bold">
                      {formatCents(doc.medicareTaxCents)}
                    </span>
                  </div>
                  <div className="flex justify-between px-3 py-2.5 bg-slate-100 text-sm font-black border-t-2 border-slate-900">
                    <span>
                      <strong>6.</strong> Total taxes before adjustments (Line 3 + Line 5a + Line 5c)
                    </span>
                    <span className="font-mono">
                      {formatCents(doc.totalTaxesCents)}
                    </span>
                  </div>
                </div>

                <div className="grid grid-cols-2 gap-6 pt-4 text-[11px] text-slate-600">
                  <div>
                    <div className="border-b border-slate-500 h-7" />
                    <div className="mt-1">Authorized Officer Signature &amp; Title</div>
                  </div>
                  <div>
                    <div className="border-b border-slate-500 h-7" />
                    <div className="mt-1">Date Signed</div>
                  </div>
                </div>
              </div>
            )}

            {doc.kind === "TAX_940" && (
              <div className="space-y-5 text-xs">
                <div className="flex items-start justify-between border-b-2 border-slate-900 pb-3">
                  <div>
                    <div className="text-[10px] font-bold uppercase tracking-wider text-slate-500">
                      Department of the Treasury — Internal Revenue Service (Worksheet)
                    </div>
                    <div className="text-xl font-black text-slate-900 mt-0.5">
                      Form 940: Employer&apos;s Annual Federal Unemployment (FUTA) Tax Return
                    </div>
                    <div className="text-xs font-semibold text-slate-700 mt-1">
                      Employer: {effectiveCompanyName}
                      {companyLegalName && companyLegalName !== effectiveCompanyName
                        ? ` (${companyLegalName})`
                        : ""}
                    </div>
                  </div>
                  <div className="border-2 border-slate-900 px-3 py-2 text-right">
                    <div className="text-[10px] font-bold uppercase text-slate-600">
                      Tax Year
                    </div>
                    <div className="text-lg font-mono font-black">
                      {doc.year}
                    </div>
                  </div>
                </div>

                <div className="border border-slate-400 divide-y divide-slate-300">
                  <div className="bg-slate-900 text-white px-3 py-1.5 font-bold uppercase text-[11px]">
                    Part 2: Determine your FUTA tax before adjustments
                  </div>
                  <div className="flex justify-between px-3 py-2">
                    <span>
                      <strong>Employees Covered</strong> (active/paid in tax year)
                    </span>
                    <span className="font-mono font-bold">{doc.employeeCount}</span>
                  </div>
                  <div className="flex justify-between px-3 py-2">
                    <span>
                      <strong>3.</strong> Total payments to all employees
                    </span>
                    <span className="font-mono font-bold">
                      {formatCents(doc.totalPaymentsCents)}
                    </span>
                  </div>
                  <div className="flex justify-between px-3 py-2">
                    <span>
                      <strong>4.</strong> Payments exempt from FUTA tax
                    </span>
                    <span className="font-mono font-bold">
                      {formatCents(doc.exemptPaymentsCents)}
                    </span>
                  </div>
                  <div className="flex justify-between px-3 py-2">
                    <span>
                      <strong>5.</strong> Total of payments made to each employee in excess of $7,000
                    </span>
                    <span className="font-mono font-bold">
                      {formatCents(doc.excessPaymentsCents)}
                    </span>
                  </div>
                  <div className="flex justify-between px-3 py-2 bg-slate-50">
                    <span>
                      <strong>6.</strong> Subtotal (Line 4 + Line 5)
                    </span>
                    <span className="font-mono font-bold">
                      {formatCents(doc.exemptPaymentsCents + doc.excessPaymentsCents)}
                    </span>
                  </div>
                  <div className="flex justify-between px-3 py-2 bg-slate-50">
                    <span>
                      <strong>7.</strong> Total taxable FUTA wages (Line 3 − Line 6)
                    </span>
                    <span className="font-mono font-bold">
                      {formatCents(doc.taxableFutaWagesCents)}
                    </span>
                  </div>
                  <div className="flex justify-between px-3 py-2.5 bg-slate-100 text-sm font-black border-t-2 border-slate-900">
                    <span>
                      <strong>8.</strong> FUTA tax before adjustments (Line 7 × {doc.ratePct.toFixed(2)}%)
                    </span>
                    <span className="font-mono">
                      {formatCents(doc.futaTaxCents)}
                    </span>
                  </div>
                </div>

                <div className="grid grid-cols-2 gap-6 pt-4 text-[11px] text-slate-600">
                  <div>
                    <div className="border-b border-slate-500 h-7" />
                    <div className="mt-1">Authorized Officer Signature &amp; Title</div>
                  </div>
                  <div>
                    <div className="border-b border-slate-500 h-7" />
                    <div className="mt-1">Date Signed</div>
                  </div>
                </div>
              </div>
            )}

            {doc.kind === "TAX_W2" && (
              <div className="space-y-4 text-xs">
                <div className="flex items-center justify-between border-b-2 border-slate-900 pb-2">
                  <div>
                    <div className="text-[10px] font-bold uppercase text-slate-500">
                      Copy B — To Be Filed With Employee&apos;s FEDERAL Tax Return
                    </div>
                    <div className="text-xl font-black text-slate-900">
                      Form W-2: Wage and Tax Statement
                    </div>
                  </div>
                  <div className="border-2 border-slate-900 px-3 py-1 font-mono text-lg font-black">
                    {doc.year}
                  </div>
                </div>

                <div className="grid grid-cols-2 border-2 border-slate-900">
                  <div className="border-r border-b border-slate-400 p-2.5">
                    <div className="text-[10px] font-bold uppercase text-slate-500">
                      c. Employer&apos;s name, address, and ZIP code
                    </div>
                    <div className="font-bold text-sm mt-1">
                      {effectiveCompanyName}
                    </div>
                    {companyLegalName && (
                      <div className="text-slate-600">{companyLegalName}</div>
                    )}
                  </div>
                  <div className="grid grid-cols-2 border-b border-slate-400">
                    <div className="border-r border-slate-400 p-2.5">
                      <div className="text-[10px] font-bold text-slate-600">
                        1 Wages, tips, other comp.
                      </div>
                      <div className="font-mono font-bold text-sm mt-1">
                        {formatCents(doc.box1WagesCents)}
                      </div>
                    </div>
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold text-slate-600">
                        2 Federal income tax withheld
                      </div>
                      <div className="font-mono font-bold text-sm mt-1">
                        {formatCents(doc.box2FedTaxCents)}
                      </div>
                    </div>
                  </div>

                  <div className="border-r border-b border-slate-400 p-2.5">
                    <div className="text-[10px] font-bold uppercase text-slate-500">
                      e. Employee&apos;s name
                    </div>
                    <div className="font-bold text-sm mt-1">
                      {doc.employeeName}
                    </div>
                  </div>
                  <div className="grid grid-cols-2 border-b border-slate-400">
                    <div className="border-r border-slate-400 p-2.5">
                      <div className="text-[10px] font-bold text-slate-600">
                        3 Social security wages
                      </div>
                      <div className="font-mono font-bold text-sm mt-1">
                        {formatCents(doc.box3SsWagesCents)}
                      </div>
                    </div>
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold text-slate-600">
                        4 Social security tax withheld
                      </div>
                      <div className="font-mono font-bold text-sm mt-1">
                        {formatCents(doc.box4SsTaxCents)}
                      </div>
                    </div>
                  </div>

                  <div className="border-r border-slate-400 p-2.5">
                    <div className="text-[10px] font-bold text-slate-600">
                      17 State income tax
                    </div>
                    <div className="font-mono font-bold text-sm mt-1">
                      {formatCents(doc.box17StateTaxCents)}
                    </div>
                  </div>
                  <div className="grid grid-cols-2">
                    <div className="border-r border-slate-400 p-2.5">
                      <div className="text-[10px] font-bold text-slate-600">
                        5 Medicare wages and tips
                      </div>
                      <div className="font-mono font-bold text-sm mt-1">
                        {formatCents(doc.box5MedicareWagesCents)}
                      </div>
                    </div>
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold text-slate-600">
                        6 Medicare tax withheld
                      </div>
                      <div className="font-mono font-bold text-sm mt-1">
                        {formatCents(doc.box6MedicareTaxCents)}
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            )}

            {doc.kind === "TAX_1099" && (
              <div className="space-y-4 text-xs">
                <div className="flex items-center justify-between border-b-2 border-slate-900 pb-2">
                  <div>
                    <div className="text-[10px] font-bold uppercase text-slate-500">
                      Copy B — For Recipient (OMB No. 1545-0116)
                    </div>
                    <div className="text-xl font-black text-slate-900">
                      Form 1099-NEC: Nonemployee Compensation
                    </div>
                  </div>
                  <div className="border-2 border-slate-900 px-3 py-1 font-mono text-lg font-black">
                    {doc.taxYear}
                  </div>
                </div>

                <div className="grid grid-cols-2 border-2 border-slate-900">
                  <div className="border-r border-b border-slate-400 p-3 space-y-1">
                    <div className="text-[10px] font-bold uppercase text-slate-500">
                      PAYER&apos;S name, street address, city or town
                    </div>
                    <div className="font-bold text-sm">{effectiveCompanyName}</div>
                    {companyLegalName && (
                      <div className="text-slate-600">{companyLegalName}</div>
                    )}
                  </div>
                  <div className="border-b border-slate-400 p-3 bg-amber-50">
                    <div className="text-[10px] font-bold uppercase text-slate-700">
                      1 Nonemployee compensation
                    </div>
                    <div className="font-mono font-black text-xl text-slate-900 mt-1">
                      {formatCents(doc.nonemployeeCompCents)}
                    </div>
                  </div>

                  <div className="border-r border-slate-400 p-3 space-y-1">
                    <div className="text-[10px] font-bold uppercase text-slate-500">
                      RECIPIENT&apos;S name &amp; TIN
                    </div>
                    <div className="font-bold text-sm">{doc.vendorName}</div>
                    {doc.vendorCompany && (
                      <div className="text-slate-700">{doc.vendorCompany}</div>
                    )}
                    <div className="font-mono text-slate-600">
                      TIN: {doc.vendorTin || "On File / Pending W-9"}
                    </div>
                  </div>
                  <div className="p-3 space-y-1">
                    <div className="text-[10px] font-bold uppercase text-slate-500">
                      Street address / Notes
                    </div>
                    <div className="text-slate-700 whitespace-pre-line">
                      {doc.vendorAddress || "Recipient address per Vendor Center"}
                    </div>
                  </div>
                </div>
              </div>
            )}

            {doc.kind === "PAY_STUB" && (() => {
              const s = doc.stub;
              const currentTotalTaxes =
                s.federal_withholding_cents +
                s.state_withholding_cents +
                s.social_security_cents +
                s.medicare_cents +
                s.additional_medicare_cents;
              const ytdTotalTaxes =
                s.ytd_federal_withholding_cents +
                s.ytd_state_withholding_cents +
                s.ytd_social_security_cents +
                s.ytd_medicare_cents;
              return (
                <div className="space-y-5 text-xs">
                  {/* Company Header */}
                  <div className="flex items-start justify-between border-b-2 border-slate-900 pb-4">
                    <div>
                      <div className="flex items-center gap-2 font-black text-xl text-slate-900 tracking-tight">
                        <Building2 className="w-5 h-5 text-[#1e3a5f]" />
                        {effectiveCompanyName}
                      </div>
                      {companyLegalName &&
                        companyLegalName !== effectiveCompanyName && (
                          <div className="text-xs text-slate-500 mt-0.5">
                            {companyLegalName}
                          </div>
                        )}
                      <div className="text-[11px] text-slate-500 mt-1">
                        Earnings Statement &bull; Retain for Your Records
                      </div>
                    </div>
                    <div className="text-right">
                      <div className="text-xl font-black tracking-tight text-[#1e3a5f]">
                        PAY STUB
                      </div>
                      <div className="mt-1 inline-grid grid-cols-2 border border-slate-300 text-[11px]">
                        <div className="px-2.5 py-1 bg-slate-100 font-bold border-r border-b border-slate-300">
                          CHECK #
                        </div>
                        <div className="px-2.5 py-1 bg-slate-100 font-bold border-b border-slate-300">
                          PAY DATE
                        </div>
                        <div className="px-2.5 py-1 font-mono font-bold border-r border-slate-300">
                          {s.check_number || s.id.slice(0, 8)}
                        </div>
                        <div className="px-2.5 py-1 font-mono">
                          {s.pay_date}
                        </div>
                      </div>
                    </div>
                  </div>

                  {/* Employee Info Strip */}
                  <div className="grid grid-cols-2 sm:grid-cols-4 border border-slate-300 bg-slate-50 divide-x divide-slate-300">
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold uppercase text-slate-500">
                        Employee
                      </div>
                      <div className="font-bold text-sm text-slate-900 mt-0.5">
                        {s.employee_name}
                      </div>
                    </div>
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold uppercase text-slate-500">
                        Role / Filing
                      </div>
                      <div className="font-semibold text-slate-800 mt-0.5">
                        {s.role_title || "Staff"}
                      </div>
                      <div className="text-[10px] text-slate-500">
                        Status: {s.filing_status}
                      </div>
                    </div>
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold uppercase text-slate-500">
                        Pay Period
                      </div>
                      <div className="font-mono text-slate-800 mt-0.5">
                        {s.period_start}
                      </div>
                      <div className="font-mono text-slate-500 text-[10px]">
                        to {s.period_end}
                      </div>
                    </div>
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold uppercase text-slate-500">
                        Tax Year / Source
                      </div>
                      <div className="font-mono font-bold text-slate-800 mt-0.5">
                        {s.pay_year}
                      </div>
                      <div className="text-[10px] text-slate-500 uppercase">
                        {s.source_type}
                      </div>
                    </div>
                  </div>

                  {/* Earnings Table */}
                  <div className="border border-slate-300">
                    <table className="w-full text-xs">
                      <thead>
                        <tr className="bg-[#1e3a5f] text-white uppercase text-[10px]">
                          <th className="text-left px-3 py-1.5 font-bold">Earnings</th>
                          <th className="text-right px-3 py-1.5 font-bold w-32">Current</th>
                          <th className="text-right px-3 py-1.5 font-bold w-32">YTD</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-200">
                        <tr>
                          <td className="px-3 py-2 font-semibold">Gross Pay</td>
                          <td className="px-3 py-2 text-right font-mono font-bold">
                            {formatCents(s.gross_pay_cents)}
                          </td>
                          <td className="px-3 py-2 text-right font-mono font-bold">
                            {formatCents(s.ytd_gross_cents)}
                          </td>
                        </tr>
                        <tr className="bg-slate-50 text-slate-600">
                          <td className="px-3 py-1.5">Federal Taxable Wages</td>
                          <td className="px-3 py-1.5 text-right font-mono">
                            {formatCents(s.federal_taxable_cents)}
                          </td>
                          <td className="px-3 py-1.5 text-right font-mono">&mdash;</td>
                        </tr>
                      </tbody>
                    </table>
                  </div>

                  {/* Taxes & Benefits Side-by-Side */}
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                    {/* Taxes */}
                    <div className="border border-slate-300">
                      <table className="w-full text-xs">
                        <thead>
                          <tr className="bg-slate-800 text-white uppercase text-[10px]">
                            <th className="text-left px-3 py-1.5 font-bold">Taxes Withheld</th>
                            <th className="text-right px-3 py-1.5 font-bold w-24">Current</th>
                            <th className="text-right px-3 py-1.5 font-bold w-24">YTD</th>
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-200">
                          <tr>
                            <td className="px-3 py-1.5">Federal Income Tax</td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.federal_withholding_cents)}
                            </td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.ytd_federal_withholding_cents)}
                            </td>
                          </tr>
                          <tr>
                            <td className="px-3 py-1.5">State Income Tax</td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.state_withholding_cents)}
                            </td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.ytd_state_withholding_cents)}
                            </td>
                          </tr>
                          <tr>
                            <td className="px-3 py-1.5">Social Security</td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.social_security_cents)}
                            </td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.ytd_social_security_cents)}
                            </td>
                          </tr>
                          <tr>
                            <td className="px-3 py-1.5">Medicare</td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.medicare_cents)}
                            </td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.ytd_medicare_cents)}
                            </td>
                          </tr>
                          {s.additional_medicare_cents > 0 && (
                            <tr>
                              <td className="px-3 py-1.5">Additional Medicare</td>
                              <td className="px-3 py-1.5 text-right font-mono">
                                {formatCents(s.additional_medicare_cents)}
                              </td>
                              <td className="px-3 py-1.5 text-right font-mono">&mdash;</td>
                            </tr>
                          )}
                          <tr className="bg-slate-100 font-bold">
                            <td className="px-3 py-1.5">Total Employee Taxes</td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(currentTotalTaxes)}
                            </td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(ytdTotalTaxes)}
                            </td>
                          </tr>
                        </tbody>
                      </table>
                    </div>

                    {/* Benefits & 401(k) Match */}
                    <div className="border border-slate-300">
                      <table className="w-full text-xs">
                        <thead>
                          <tr className="bg-slate-800 text-white uppercase text-[10px]">
                            <th className="text-left px-3 py-1.5 font-bold">
                              Benefits &amp; Match
                            </th>
                            <th className="text-right px-3 py-1.5 font-bold w-24">Current</th>
                            <th className="text-right px-3 py-1.5 font-bold w-24">YTD</th>
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-200">
                          <tr>
                            <td className="px-3 py-1.5">Pre-Tax 401(k)</td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.pre_tax_401k_cents)}
                            </td>
                            <td className="px-3 py-1.5 text-right font-mono">&mdash;</td>
                          </tr>
                          <tr>
                            <td className="px-3 py-1.5">Pre-Tax Health</td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.pre_tax_health_cents)}
                            </td>
                            <td className="px-3 py-1.5 text-right font-mono">&mdash;</td>
                          </tr>
                          <tr className="bg-slate-50 font-semibold">
                            <td className="px-3 py-1.5">Total Pre-Tax Deductions</td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.pre_tax_deductions_cents)}
                            </td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.ytd_pre_tax_deductions_cents)}
                            </td>
                          </tr>
                          <tr>
                            <td className="px-3 py-1.5">Post-Tax Deductions</td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.post_tax_deductions_cents)}
                            </td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.ytd_post_tax_deductions_cents)}
                            </td>
                          </tr>
                          {s.benefit_lines.map((b) => (
                            <tr key={b.benefit_id} className="text-[11px] text-slate-600">
                              <td className="px-3 py-1 pl-5">
                                {b.name}{" "}
                                <span className="text-[9px] uppercase">
                                  ({b.is_pre_tax ? "pre-tax" : "post-tax"})
                                </span>
                              </td>
                              <td className="px-3 py-1 text-right font-mono">
                                {formatCents(b.employee_amount_cents)}
                              </td>
                              <td className="px-3 py-1 text-right font-mono">
                                {b.employer_match_cents > 0
                                  ? `M: ${formatCents(b.employer_match_cents)}`
                                  : "\u2014"}
                              </td>
                            </tr>
                          ))}
                          <tr className="bg-emerald-50 font-bold text-emerald-900">
                            <td className="px-3 py-1.5">Employer 401(k) Match</td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.employer_match_cents)}
                            </td>
                            <td className="px-3 py-1.5 text-right font-mono">
                              {formatCents(s.ytd_employer_match_cents)}
                            </td>
                          </tr>
                        </tbody>
                      </table>
                    </div>
                  </div>

                  {/* Net Pay Box */}
                  <div className="border-2 border-[#1e3a5f] bg-slate-100 p-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-[10px] font-bold uppercase tracking-wider text-slate-600">
                        Net Pay (Take-Home)
                      </div>
                      <div className="font-mono text-2xl font-black text-slate-900 mt-0.5">
                        {formatCents(s.net_pay_cents)}
                      </div>
                    </div>
                    <div className="text-right">
                      <div className="text-[10px] font-bold uppercase tracking-wider text-slate-600">
                        YTD Net Pay
                      </div>
                      <div className="font-mono text-lg font-bold text-[#1e3a5f] mt-0.5">
                        {formatCents(s.ytd_net_pay_cents)}
                      </div>
                    </div>
                  </div>

                  {/* PTO & Employer Tax Footer */}
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                    <div className="border border-slate-300 p-3">
                      <div className="text-[10px] font-bold uppercase text-slate-500 mb-1.5">
                        PTO Summary (Hours)
                      </div>
                      <div className="grid grid-cols-3 gap-2 text-center font-mono">
                        <div className="bg-slate-50 border border-slate-200 p-1.5">
                          <div className="text-[9px] text-slate-500 font-sans uppercase">
                            Accrued
                          </div>
                          <div className="font-bold">
                            {s.pto_accrued_hours.toFixed(2)}
                          </div>
                        </div>
                        <div className="bg-slate-50 border border-slate-200 p-1.5">
                          <div className="text-[9px] text-slate-500 font-sans uppercase">
                            Used
                          </div>
                          <div className="font-bold">
                            {s.pto_used_hours.toFixed(2)}
                          </div>
                        </div>
                        <div className="bg-emerald-50 border border-emerald-200 p-1.5">
                          <div className="text-[9px] text-emerald-700 font-sans uppercase font-bold">
                            Balance
                          </div>
                          <div className="font-bold text-emerald-900">
                            {s.pto_balance_after_hours.toFixed(2)}
                          </div>
                        </div>
                      </div>
                    </div>
                    <div className="border border-slate-300 p-3 flex flex-col justify-between">
                      <div className="text-[10px] font-bold uppercase text-slate-500">
                        Employer Memo / Posting Ref
                      </div>
                      <div className="flex justify-between text-xs mt-1">
                        <span className="text-slate-600">Employer Payroll Taxes:</span>
                        <span className="font-mono font-bold">
                          {formatCents(s.total_employer_tax_cents)}
                        </span>
                      </div>
                      <div className="text-[10px] font-mono text-slate-500 mt-1 truncate">
                        JE Ref: {s.journal_entry_id || "—"}
                      </div>
                    </div>
                  </div>
                </div>
              );
            })()}
          </div>
        </div>
      </div>
    </div>
  );
};
