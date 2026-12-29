import React, { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  Archive,
  CheckCircle2,
  Download,
  FileSpreadsheet,
  Globe2,
  Plus,
  Printer,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import {
  AccountTaxMapping,
  CpaCloseBinderResult,
  Form1099FilingSummary,
  SalesTaxFilingWorksheet,
  SalesTaxJurisdiction,
  SalesTaxNexusReport,
  SalesTaxNexusStateRow,
  TaxLineSummaryReport,
  W2EmployeeSummary,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { downloadBase64File } from "../lib/pdfExport";
import { PrintableDocPayload, PrintableDocumentModal } from "./PrintableDocumentModal";

interface Props {
  startDate: string;
  endDate: string;
  companyName?: string;
}

const TAX_FORMS = [
  { id: "SCHEDULE_C", label: "IRS Schedule C (Sole Prop / Single-Member LLC)" },
  { id: "FORM_1120", label: "IRS Form 1120 (C-Corp)" },
  { id: "FORM_1065", label: "IRS Form 1065 (Partnership / Multi-Member LLC)" },
];

const FILING_FREQUENCIES = ["MONTHLY", "QUARTERLY", "ANNUAL"];

function fmtBpsPct(bps: number): string {
  return `${(bps / 100).toFixed(3)}%`;
}

function nexusStatusPill(status: string) {
  switch (status.toUpperCase()) {
    case "REGISTERED":
      return "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30";
    case "EXCEEDED":
      return "bg-rose-500/15 text-rose-300 border border-rose-500/30";
    case "APPROACHING":
      return "bg-amber-500/15 text-amber-300 border border-amber-500/30";
    default:
      return "bg-slate-800 text-slate-300 border border-slate-700";
  }
}

function nexusBarColor(status: string) {
  switch (status.toUpperCase()) {
    case "REGISTERED":
      return "bg-emerald-500";
    case "EXCEEDED":
      return "bg-rose-500";
    case "APPROACHING":
      return "bg-amber-400";
    default:
      return "bg-slate-500";
  }
}

export const TaxAndCpaPackPanel: React.FC<Props> = ({
  startDate,
  endDate,
  companyName = "Ledger Company",
}) => {
  const taxYear = Number(endDate.slice(0, 4)) || 2026;
  const defaultQuarter = Math.min(4, Math.max(1, Math.ceil((Number(endDate.slice(5, 7)) || 12) / 3)));
  const [selectedForm, setSelectedForm] = useState("SCHEDULE_C");
  const [form941Quarter, setForm941Quarter] = useState<number>(defaultQuarter);
  const [summary1099, setSummary1099] = useState<Form1099FilingSummary | null>(null);
  const [mappings, setMappings] = useState<AccountTaxMapping[]>([]);
  const [taxSummary, setTaxSummary] = useState<TaxLineSummaryReport | null>(null);
  const [binderResult, setBinderResult] = useState<CpaCloseBinderResult | null>(null);
  const [w2Options, setW2Options] = useState<W2EmployeeSummary[]>([]);
  const [selectedW2EmployeeId, setSelectedW2EmployeeId] = useState<string>("");

  // Sales Tax & Nexus state
  const [jurisdictions, setJurisdictions] = useState<SalesTaxJurisdiction[]>([]);
  const [nexusReport, setNexusReport] = useState<SalesTaxNexusReport | null>(null);
  const [filingWorksheet, setFilingWorksheet] = useState<SalesTaxFilingWorksheet | null>(null);
  const [showJurForm, setShowJurForm] = useState(false);
  const [editingJurId, setEditingJurId] = useState<string | null>(null);
  const [jurState, setJurState] = useState("CA");
  const [jurCounty, setJurCounty] = useState("");
  const [jurCity, setJurCity] = useState("");
  const [jurName, setJurName] = useState("");
  const [jurStateRate, setJurStateRate] = useState("6.000");
  const [jurCountyRate, setJurCountyRate] = useState("1.000");
  const [jurCityRate, setJurCityRate] = useState("0.250");
  const [jurSpecialRate, setJurSpecialRate] = useState("0.000");
  const [jurFreq, setJurFreq] = useState("QUARTERLY");

  const [busy, setBusy] = useState(false);
  const [banner, setBanner] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [printDoc, setPrintDoc] = useState<PrintableDocPayload | null>(null);

  const loadTaxPack = useCallback(async () => {
    setError(null);
    try {
      const [s1099, maps, tsum] = await Promise.all([
        ledgerApi.get1099FilingSummary(taxYear),
        ledgerApi.listAccountTaxMappings(),
        ledgerApi.getTaxLineSummary(startDate, endDate, selectedForm),
      ]);
      setSummary1099(s1099);
      setMappings(maps);
      setTaxSummary(tsum);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
    // Load Wave 3 Sales Tax & Nexus data independently so partial backends never break core tax views
    try {
      const [jurs, nexus, ws] = await Promise.all([
        ledgerApi.listSalesTaxJurisdictions(),
        ledgerApi.getSalesTaxNexusReport(startDate, endDate),
        ledgerApi.getSalesTaxFilingWorksheet(startDate, endDate),
      ]);
      setJurisdictions(jurs);
      setNexusReport(nexus);
      setFilingWorksheet(ws);
    } catch {
      // Silently tolerate if not yet initialized
    }
  }, [taxYear, startDate, endDate, selectedForm]);

  useEffect(() => {
    void loadTaxPack();
  }, [loadTaxPack]);

  const handlePrint1099 = () => {
    const target =
      summary1099?.eligible_vendors.find((v) => v.meets_threshold) ??
      summary1099?.eligible_vendors[0];
    if (!target) {
      setError("No 1099-eligible vendors found for this tax year.");
      return;
    }
    setPrintDoc({
      kind: "TAX_1099",
      taxYear,
      vendorName: target.vendor_name,
      vendorCompany: target.company_name,
      vendorTin: target.tax_id,
      vendorAddress: target.address,
      nonemployeeCompCents: target.total_paid_cents,
    });
  };

  const handlePrint941 = async () => {
    setBusy(true);
    setError(null);
    try {
      const s = await ledgerApi.generateForm941Summary(taxYear, form941Quarter);
      setPrintDoc({
        kind: "TAX_941",
        year: s.year,
        quarter: s.quarter,
        paycheckCount: s.employee_count,
        totalWagesCents: s.total_wages_cents,
        fedTaxWithheldCents: s.federal_tax_withheld_cents,
        taxableSsWagesCents: s.ss_taxable_wages_cents,
        ssTaxCents: s.ss_tax_cents,
        taxableMedicareWagesCents: s.medicare_taxable_wages_cents,
        medicareTaxCents: s.medicare_tax_cents,
        totalTaxesCents: s.total_taxes_cents,
      });
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handlePrint940 = async () => {
    setBusy(true);
    setError(null);
    try {
      const [s, w2] = await Promise.all([
        ledgerApi.generateForm940Summary(taxYear),
        ledgerApi.generateW2W3Summaries(taxYear).catch(() => null),
      ]);
      const empCount = w2?.employee_forms.length ?? 0;
      const ratePct =
        s.futa_taxable_wages_cents > 0
          ? Number(((s.futa_tax_cents / s.futa_taxable_wages_cents) * 100).toFixed(2))
          : 0.6;
      setPrintDoc({
        kind: "TAX_940",
        year: s.year,
        employeeCount: empCount,
        totalPaymentsCents: s.total_payments_cents,
        exemptPaymentsCents: s.exempt_payments_cents,
        excessPaymentsCents: s.excess_over_7k_cents,
        taxableFutaWagesCents: s.futa_taxable_wages_cents,
        futaTaxCents: s.futa_tax_cents,
        ratePct,
      });
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handlePrintW2 = async (employeeIdOverride?: string) => {
    setBusy(true);
    setError(null);
    try {
      const report = await ledgerApi.generateW2W3Summaries(taxYear);
      setW2Options(report.employee_forms);
      if (report.employee_forms.length === 0) {
        setError(`No W-2 payroll records found for ${taxYear}.`);
        return;
      }
      const targetId = employeeIdOverride || selectedW2EmployeeId;
      const emp =
        report.employee_forms.find((e) => e.employee_id === targetId) ??
        report.employee_forms[0];
      setSelectedW2EmployeeId(emp.employee_id);
      setPrintDoc({
        kind: "TAX_W2",
        year: report.year,
        employeeName: emp.employee_name,
        box1WagesCents: emp.wages_box1_cents,
        box2FedTaxCents: emp.federal_withheld_box2_cents,
        box3SsWagesCents: emp.ss_wages_box3_cents,
        box4SsTaxCents: emp.ss_tax_box4_cents,
        box5MedicareWagesCents: emp.medicare_wages_box5_cents,
        box6MedicareTaxCents: emp.medicare_tax_box6_cents,
        box17StateTaxCents: 0,
      });
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleAutoMap = async () => {
    setBusy(true);
    setBanner(null);
    try {
      await ledgerApi.autoMapTaxLines(selectedForm);
      await loadTaxPack();
      setBanner(`Auto-mapped Chart of Accounts to ${selectedForm} IRS tax lines.`);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleEditMapping = async (
    row: AccountTaxMapping,
    nextCode: string,
    nextLabel: string,
    nextTxf: number
  ) => {
    try {
      await ledgerApi.upsertAccountTaxMapping({
        account_id: row.account_id,
        tax_form: selectedForm,
        tax_line_code: nextCode,
        tax_line_label: nextLabel,
        txf_code: nextTxf,
      });
      await loadTaxPack();
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleDownloadIris1099Csv = async () => {
    setBusy(true);
    try {
      const csv = await ledgerApi.export1099IrisCsv(taxYear);
      const blob = new Blob([csv], { type: "text/csv;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `1099_NEC_IRIS_${taxYear}.csv`;
      a.click();
      URL.revokeObjectURL(url);
      setBanner(`Downloaded IRS IRIS 1099-NEC CSV for ${taxYear}.`);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleDownloadTxf = async () => {
    setBusy(true);
    setError(null);
    try {
      const txf = await ledgerApi.exportTaxTxfByForm(startDate, endDate, selectedForm);
      const blob = new Blob([txf], { type: "text/plain;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `ledger_tax_${selectedForm.toLowerCase()}_${taxYear}.txf`;
      a.click();
      URL.revokeObjectURL(url);
      setBanner(`Downloaded ${selectedForm} .TXF v042 file for TurboTax / H&R Block.`);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleDownloadCpaCloseBinder = async () => {
    setBusy(true);
    setBanner(null);
    setError(null);
    try {
      const res = await ledgerApi.exportCpaCloseBinderZip(startDate, endDate);
      setBinderResult(res);
      downloadBase64File(
        res.file_name || `CPA_Close_Binder_${startDate}_to_${endDate}.zip`,
        res.zip_base64,
        "application/zip"
      );
      setBanner(
        `Downloaded CPA Close Binder (${res.included_files.length} files, SHA-256: ${res.sha256.slice(0, 16)}…).`
      );
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleResetJurForm = () => {
    setEditingJurId(null);
    setJurState("CA");
    setJurCounty("");
    setJurCity("");
    setJurName("");
    setJurStateRate("6.000");
    setJurCountyRate("1.000");
    setJurCityRate("0.250");
    setJurSpecialRate("0.000");
    setJurFreq("QUARTERLY");
  };

  const handleEditJurisdiction = (j: SalesTaxJurisdiction) => {
    setEditingJurId(j.id);
    setJurState(j.state_code);
    setJurCounty(j.county);
    setJurCity(j.city);
    setJurName(j.jurisdiction_name);
    setJurStateRate((j.state_rate_bps / 100).toFixed(3));
    setJurCountyRate((j.county_rate_bps / 100).toFixed(3));
    setJurCityRate((j.city_rate_bps / 100).toFixed(3));
    setJurSpecialRate((j.special_rate_bps / 100).toFixed(3));
    setJurFreq(j.filing_frequency);
    setShowJurForm(true);
  };

  const handleSaveJurisdiction = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await ledgerApi.upsertSalesTaxJurisdiction({
        id: editingJurId,
        state_code: jurState.trim().toUpperCase(),
        county: jurCounty.trim(),
        city: jurCity.trim(),
        jurisdiction_name: jurName.trim(),
        state_rate_bps: Math.round((Number(jurStateRate) || 0) * 100),
        county_rate_bps: Math.round((Number(jurCountyRate) || 0) * 100),
        city_rate_bps: Math.round((Number(jurCityRate) || 0) * 100),
        special_rate_bps: Math.round((Number(jurSpecialRate) || 0) * 100),
        filing_frequency: jurFreq,
        active: true,
      });
      setShowJurForm(false);
      handleResetJurForm();
      await loadTaxPack();
      setBanner("Saved sales tax jurisdiction rate schedule.");
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteJurisdiction = async (id: string) => {
    setBusy(true);
    setError(null);
    try {
      await ledgerApi.deleteSalesTaxJurisdiction(id);
      await loadTaxPack();
      setBanner("Deleted sales tax jurisdiction.");
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleToggleNexusRegistered = async (row: SalesTaxNexusStateRow) => {
    setBusy(true);
    setError(null);
    try {
      await ledgerApi.upsertSalesTaxNexusState({
        state_code: row.state_code,
        state_name: row.state_name,
        sales_threshold_cents: row.sales_threshold_cents,
        txn_threshold: row.txn_threshold,
        period_rule: row.period_rule,
        registered: !row.registered,
        registration_id: row.registration_id,
      });
      await loadTaxPack();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSaveNexusRegId = async (row: SalesTaxNexusStateRow, regId: string) => {
    if (regId === row.registration_id) return;
    try {
      await ledgerApi.upsertSalesTaxNexusState({
        state_code: row.state_code,
        state_name: row.state_name,
        sales_threshold_cents: row.sales_threshold_cents,
        txn_threshold: row.txn_threshold,
        period_rule: row.period_rule,
        registered: row.registered,
        registration_id: regId.trim(),
      });
      await loadTaxPack();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const pnlEligibleMappings = mappings.filter((m) =>
    ["Income", "OtherIncome", "CostOfGoodsSold", "Expense", "OtherExpense"].includes(
      m.account_subtype
    )
  );

  return (
    <div className="space-y-6">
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

      {/* One-Click CPA Close Binder Banner */}
      <div className="p-5 rounded-2xl border border-emerald-500/30 bg-gradient-to-r from-emerald-950/50 via-slate-900 to-slate-900 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <div className="flex items-center gap-2">
              <Archive className="w-5 h-5 text-emerald-400" />
              <h3 className="text-sm font-bold text-white">
                One-Click CPA Close Binder (.ZIP)
              </h3>
            </div>
            <p className="text-xs text-slate-300 mt-1">
              Packages P&amp;L, Balance Sheet, Trial Balance, General Ledger, A/R &amp; A/P Aging, 1099-NEC IRIS CSV, TurboTax{" "}
              <code className="text-emerald-300">.TXF</code>, Sales Tax Worksheet, Audit Log &amp; receipts with a SHA-256 manifest for{" "}
              <span className="font-mono text-emerald-300">
                {startDate} → {endDate}
              </span>
              .
            </p>
          </div>
          <button
            type="button"
            disabled={busy}
            onClick={handleDownloadCpaCloseBinder}
            className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold shadow-lg cursor-pointer disabled:opacity-50"
          >
            <Download className="w-4 h-4" />
            {busy ? "Bundling..." : "One-Click CPA Close Binder"}
          </button>
        </div>

        {binderResult && (
          <div className="p-3 rounded-xl bg-slate-950/80 border border-emerald-500/20 flex flex-wrap items-center justify-between gap-2 text-[11px]">
            <div className="flex items-center gap-2 text-emerald-300">
              <ShieldCheck className="w-4 h-4 shrink-0" />
              <span className="font-semibold">{binderResult.file_name}</span>
              <span className="text-slate-400">
                ({binderResult.included_files.length} files ·{" "}
                {(binderResult.size_bytes / 1024).toFixed(1)} KB)
              </span>
            </div>
            <div className="font-mono text-slate-300 break-all">
              SHA-256: <span className="text-emerald-400">{binderResult.sha256}</span>
            </div>
          </div>
        )}
      </div>

      {/* Print IRS Forms Action Bar */}
      <div className="p-4 rounded-2xl border border-slate-800 bg-slate-900/70 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="text-sm font-bold text-white flex items-center gap-2">
            <Printer className="w-4 h-4 text-sky-400" />
            Print IRS Forms ({taxYear})
          </h3>
          <p className="text-xs text-slate-400">
            Generate printable IRS filing worksheets directly from posted ledger and payroll data.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={handlePrint1099}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-100 cursor-pointer disabled:opacity-50"
          >
            <Printer className="w-3.5 h-3.5 text-amber-400" />
            1099-NEC
          </button>

          <div className="inline-flex items-center rounded-lg border border-slate-700 overflow-hidden">
            {w2Options.length > 1 && (
              <select
                value={selectedW2EmployeeId}
                onChange={(e) => {
                  setSelectedW2EmployeeId(e.target.value);
                  void handlePrintW2(e.target.value);
                }}
                className="bg-slate-950 text-[11px] text-slate-200 px-2 py-1.5 border-r border-slate-700 focus:outline-none"
                title="Select employee for W-2"
              >
                {w2Options.map((w) => (
                  <option key={w.employee_id} value={w.employee_id}>
                    {w.employee_name}
                  </option>
                ))}
              </select>
            )}
            <button
              type="button"
              disabled={busy}
              onClick={() => void handlePrintW2()}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-slate-100 cursor-pointer disabled:opacity-50"
            >
              <Printer className="w-3.5 h-3.5 text-sky-400" />
              W-2
            </button>
          </div>

          <div className="inline-flex items-center rounded-lg border border-slate-700 overflow-hidden">
            <select
              value={form941Quarter}
              onChange={(e) => setForm941Quarter(Number(e.target.value))}
              className="bg-slate-950 text-[11px] text-slate-200 px-2 py-1.5 border-r border-slate-700 focus:outline-none"
              title="Form 941 Quarter"
            >
              <option value={1}>Q1</option>
              <option value={2}>Q2</option>
              <option value={3}>Q3</option>
              <option value={4}>Q4</option>
            </select>
            <button
              type="button"
              disabled={busy}
              onClick={() => void handlePrint941()}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-slate-100 cursor-pointer disabled:opacity-50"
            >
              <Printer className="w-3.5 h-3.5 text-emerald-400" />
              941
            </button>
          </div>

          <button
            type="button"
            disabled={busy}
            onClick={() => void handlePrint940()}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-100 cursor-pointer disabled:opacity-50"
          >
            <Printer className="w-3.5 h-3.5 text-violet-400" />
            940
          </button>
        </div>
      </div>

      {/* Section 1: IRS 1099-NEC Filing */}
      <div className="p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-sm font-bold text-white">
              IRS Form 1099-NEC Filing Summary ({taxYear})
            </h3>
            <p className="text-xs text-slate-400">
              Tracks 1099-eligible contractors against the $600.00 IRS reporting threshold and validates TIN / mailing addresses.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={loadTaxPack}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs text-slate-200 cursor-pointer"
            >
              <RefreshCw className="w-3.5 h-3.5" />
              Refresh
            </button>
            <button
              type="button"
              onClick={handleDownloadIris1099Csv}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 text-xs font-bold cursor-pointer"
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              Export IRS IRIS CSV
            </button>
          </div>
        </div>

        {summary1099 && (
          <>
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 text-xs">
              <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
                <div className="text-slate-400">Reportable Vendors ($600+)</div>
                <div className="text-lg font-bold text-white mt-0.5">
                  {summary1099.reportable_count}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
                <div className="text-slate-400">Total Box 1 Compensation</div>
                <div className="text-lg font-bold text-emerald-400 mt-0.5">
                  {formatCents(summary1099.total_reportable_cents)}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
                <div className="text-slate-400">Missing TIN / Address Alerts</div>
                <div
                  className={`text-lg font-bold mt-0.5 ${
                    summary1099.warning_count > 0 ? "text-amber-400" : "text-emerald-400"
                  }`}
                >
                  {summary1099.warning_count}
                </div>
              </div>
            </div>

            <div className="overflow-x-auto rounded-xl border border-slate-800">
              <table className="w-full text-xs">
                <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                  <tr>
                    <th className="px-3 py-2 text-left">Vendor</th>
                    <th className="px-3 py-2 text-left">TIN / SSN</th>
                    <th className="px-3 py-2 text-left">Mailing Address</th>
                    <th className="px-3 py-2 text-right">YTD Paid</th>
                    <th className="px-3 py-2 text-center">1099 Status</th>
                    <th className="px-3 py-2 text-right">Form 1099-NEC</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {summary1099.eligible_vendors.length === 0 ? (
                    <tr>
                      <td colSpan={6} className="px-3 py-6 text-center text-slate-500">
                        No vendors are marked 1099-eligible yet. Enable &ldquo;1099 Eligible&rdquo; on contractor profiles in Vendors &amp; A/P.
                      </td>
                    </tr>
                  ) : (
                    summary1099.eligible_vendors.map((v) => (
                      <tr key={v.vendor_id} className="hover:bg-slate-950/60">
                        <td className="px-3 py-2.5 font-semibold text-slate-100">
                          {v.vendor_name}
                          {v.company_name && v.company_name !== v.vendor_name && (
                            <span className="block text-[10px] text-slate-400">
                              {v.company_name}
                            </span>
                          )}
                        </td>
                        <td className="px-3 py-2.5 font-mono">
                          {v.missing_tax_id ? (
                            <span className="text-amber-400">Missing TIN</span>
                          ) : (
                            v.tax_id
                          )}
                        </td>
                        <td className="px-3 py-2.5 text-slate-300">
                          {v.missing_address ? (
                            <span className="text-amber-400">Missing Address</span>
                          ) : (
                            v.address
                          )}
                        </td>
                        <td className="px-3 py-2.5 text-right font-mono font-bold text-white">
                          {formatCents(v.total_paid_cents)}
                        </td>
                        <td className="px-3 py-2.5 text-center">
                          {v.meets_threshold ? (
                            <span className="px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 text-[10px] font-semibold">
                              REPORTABLE ($600+)
                            </span>
                          ) : (
                            <span className="px-2 py-0.5 rounded-full bg-slate-800 text-slate-400 text-[10px]">
                              Below $600
                            </span>
                          )}
                        </td>
                        <td className="px-3 py-2.5 text-right">
                          <button
                            type="button"
                            onClick={() =>
                              setPrintDoc({
                                kind: "TAX_1099",
                                taxYear,
                                vendorName: v.vendor_name,
                                vendorCompany: v.company_name,
                                vendorTin: v.tax_id,
                                vendorAddress: v.address,
                                nonemployeeCompCents: v.total_paid_cents,
                              })
                            }
                            className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px] cursor-pointer"
                          >
                            <Printer className="w-3 h-3" />
                            PDF / Print
                          </button>
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </>
        )}
      </div>

      {/* Section 2: Tax Line Mapping & TXF Export */}
      <div className="p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-sm font-bold text-white">
              Tax Line Mapper &amp; TurboTax / H&amp;R Block (.TXF) Export
            </h3>
            <p className="text-xs text-slate-400">
              Map income &amp; expense accounts to IRS tax lines and export a compliant{" "}
              <code className="text-amber-300">.TXF v042</code> return file for Schedule C, Form 1120, or Form 1065.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={selectedForm}
              onChange={(e) => setSelectedForm(e.target.value)}
              className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
            >
              {TAX_FORMS.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.label}
                </option>
              ))}
            </select>
            <button
              type="button"
              onClick={handleAutoMap}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-slate-950 text-xs font-bold cursor-pointer"
            >
              <Sparkles className="w-3.5 h-3.5" />
              Auto-Map Tax Lines
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={handleDownloadTxf}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 text-xs font-bold cursor-pointer disabled:opacity-50"
            >
              <Download className="w-3.5 h-3.5" />
              Export .TXF
            </button>
          </div>
        </div>

        {taxSummary && (
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-xs">
            <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
              <div className="text-slate-400">Gross Tax-Mapped Income</div>
              <div className="text-base font-bold text-emerald-400">
                {formatCents(taxSummary.total_income_cents)}
              </div>
            </div>
            <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
              <div className="text-slate-400">Total Mapped Deductions</div>
              <div className="text-base font-bold text-amber-400">
                {formatCents(taxSummary.total_deductions_cents)}
              </div>
            </div>
            <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
              <div className="text-slate-400">Estimated Taxable Net</div>
              <div className="text-base font-bold text-white">
                {formatCents(taxSummary.estimated_taxable_cents)}
              </div>
            </div>
          </div>
        )}

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <div className="overflow-x-auto rounded-xl border border-slate-800 max-h-72 overflow-y-auto">
            <table className="w-full text-xs">
              <thead className="bg-slate-950 text-slate-400 uppercase text-[10px] sticky top-0">
                <tr>
                  <th className="px-3 py-2 text-left">Account</th>
                  <th className="px-3 py-2 text-left">Tax Line Code</th>
                  <th className="px-3 py-2 text-left">TXF #</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {pnlEligibleMappings.map((m) => (
                  <tr key={m.account_id}>
                    <td className="px-3 py-2 text-slate-200">
                      <span className="font-mono text-slate-400 mr-1.5">{m.account_code}</span>
                      {m.account_name}
                    </td>
                    <td className="px-3 py-2">
                      <input
                        type="text"
                        defaultValue={m.tax_line_code}
                        onBlur={(e) => {
                          if (e.target.value !== m.tax_line_code) {
                            void handleEditMapping(
                              m,
                              e.target.value,
                              m.tax_line_label || e.target.value,
                              m.txf_code || 322
                            );
                          }
                        }}
                        placeholder="e.g. SchedC-L18"
                        className="w-32 px-2 py-1 rounded bg-slate-950 border border-slate-800 text-[11px] font-mono text-slate-100"
                      />
                    </td>
                    <td className="px-3 py-2">
                      <input
                        type="number"
                        defaultValue={m.txf_code || ""}
                        onBlur={(e) => {
                          const v = Number(e.target.value) || 0;
                          if (v !== m.txf_code) {
                            void handleEditMapping(
                              m,
                              m.tax_line_code || "Custom",
                              m.tax_line_label || "Custom Line",
                              v
                            );
                          }
                        }}
                        placeholder="322"
                        className="w-20 px-2 py-1 rounded bg-slate-950 border border-slate-800 text-[11px] font-mono text-slate-100"
                      />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="overflow-x-auto rounded-xl border border-slate-800 max-h-72 overflow-y-auto">
            <table className="w-full text-xs">
              <thead className="bg-slate-950 text-slate-400 uppercase text-[10px] sticky top-0">
                <tr>
                  <th className="px-3 py-2 text-left">IRS Line</th>
                  <th className="px-3 py-2 text-center">TXF</th>
                  <th className="px-3 py-2 text-right">Period Total</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {taxSummary?.rows.map((r) => (
                  <tr key={r.tax_line_code}>
                    <td className="px-3 py-2">
                      <div className="font-semibold text-slate-100">{r.tax_line_label}</div>
                      <div className="text-[10px] font-mono text-slate-400">
                        {r.tax_line_code} ({r.account_count} acct)
                      </div>
                    </td>
                    <td className="px-3 py-2 text-center font-mono text-amber-300">
                      N{r.txf_code}
                    </td>
                    <td className="px-3 py-2 text-right font-mono font-bold text-white">
                      {formatCents(r.total_cents)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>

      {/* Section 3: Sales Tax & Economic Nexus Tracker */}
      <div className="p-5 rounded-2xl border border-slate-800 bg-slate-900/70 space-y-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-sm font-bold text-white flex items-center gap-2">
              <Globe2 className="w-4 h-4 text-emerald-400" />
              Sales Tax &amp; Economic Nexus Tracker
            </h3>
            <p className="text-xs text-slate-400">
              Multi-jurisdiction rate schedules, 15-state economic nexus thresholds, and period filing worksheet ({startDate} → {endDate}).
            </p>
          </div>
          <button
            type="button"
            onClick={() => {
              handleResetJurForm();
              setShowJurForm((v) => !v);
            }}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            {showJurForm ? "Cancel" : "Add Jurisdiction"}
          </button>
        </div>

        {/* Multi-jurisdiction rate schedule CRUD */}
        <div className="space-y-3">
          <div className="text-[11px] font-bold uppercase tracking-wider text-slate-400">
            Multi-Jurisdiction Rate Schedule ({jurisdictions.length})
          </div>

          {showJurForm && (
            <form
              onSubmit={handleSaveJurisdiction}
              className="p-4 rounded-xl bg-slate-950 border border-slate-800 grid grid-cols-2 md:grid-cols-4 gap-3 text-xs"
            >
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">State</label>
                <input
                  required
                  maxLength={2}
                  value={jurState}
                  onChange={(e) => setJurState(e.target.value.toUpperCase())}
                  placeholder="CA"
                  className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100 font-mono"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">County</label>
                <input
                  value={jurCounty}
                  onChange={(e) => setJurCounty(e.target.value)}
                  placeholder="Santa Clara"
                  className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">City</label>
                <input
                  value={jurCity}
                  onChange={(e) => setJurCity(e.target.value)}
                  placeholder="San Jose"
                  className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">Jurisdiction Name</label>
                <input
                  required
                  value={jurName}
                  onChange={(e) => setJurName(e.target.value)}
                  placeholder="CA - San Jose District"
                  className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">State Rate (%)</label>
                <input
                  type="number"
                  step="0.001"
                  value={jurStateRate}
                  onChange={(e) => setJurStateRate(e.target.value)}
                  className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100 font-mono"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">County Rate (%)</label>
                <input
                  type="number"
                  step="0.001"
                  value={jurCountyRate}
                  onChange={(e) => setJurCountyRate(e.target.value)}
                  className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100 font-mono"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">City / Special (%)</label>
                <div className="flex gap-1.5">
                  <input
                    type="number"
                    step="0.001"
                    value={jurCityRate}
                    onChange={(e) => setJurCityRate(e.target.value)}
                    title="City Rate %"
                    className="w-1/2 px-2 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100 font-mono"
                  />
                  <input
                    type="number"
                    step="0.001"
                    value={jurSpecialRate}
                    onChange={(e) => setJurSpecialRate(e.target.value)}
                    title="Special District Rate %"
                    className="w-1/2 px-2 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100 font-mono"
                  />
                </div>
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 uppercase mb-1">Filing Frequency</label>
                <select
                  value={jurFreq}
                  onChange={(e) => setJurFreq(e.target.value)}
                  className="w-full px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-slate-100"
                >
                  {FILING_FREQUENCIES.map((f) => (
                    <option key={f} value={f}>
                      {f}
                    </option>
                  ))}
                </select>
              </div>
              <div className="col-span-2 md:col-span-4 flex justify-end gap-2 pt-1">
                <button
                  type="button"
                  onClick={() => {
                    setShowJurForm(false);
                    handleResetJurForm();
                  }}
                  className="px-3 py-1.5 rounded-lg bg-slate-800 text-slate-300 cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={busy}
                  className="px-4 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer"
                >
                  {editingJurId ? "Update Jurisdiction" : "Save Jurisdiction"}
                </button>
              </div>
            </form>
          )}

          <div className="overflow-x-auto rounded-xl border border-slate-800">
            <table className="w-full text-xs">
              <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                <tr>
                  <th className="px-3 py-2 text-left">State / Jurisdiction</th>
                  <th className="px-3 py-2 text-right">State</th>
                  <th className="px-3 py-2 text-right">County</th>
                  <th className="px-3 py-2 text-right">City</th>
                  <th className="px-3 py-2 text-right">Special</th>
                  <th className="px-3 py-2 text-right">Combined</th>
                  <th className="px-3 py-2 text-center">Frequency</th>
                  <th className="px-3 py-2 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {jurisdictions.length === 0 ? (
                  <tr>
                    <td colSpan={8} className="px-3 py-5 text-center text-slate-500">
                      No custom sales tax jurisdictions configured yet. Click &ldquo;Add Jurisdiction&rdquo; to define state/county/city/district rates.
                    </td>
                  </tr>
                ) : (
                  jurisdictions.map((j) => (
                    <tr key={j.id} className="hover:bg-slate-950/60">
                      <td className="px-3 py-2">
                        <span className="font-mono font-bold text-emerald-400 mr-1.5">
                          {j.state_code}
                        </span>
                        <span className="text-slate-100 font-medium">{j.jurisdiction_name}</span>
                        {(j.county || j.city) && (
                          <div className="text-[10px] text-slate-400">
                            {[j.city, j.county].filter(Boolean).join(", ")}
                          </div>
                        )}
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-slate-300">
                        {fmtBpsPct(j.state_rate_bps)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-slate-300">
                        {fmtBpsPct(j.county_rate_bps)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-slate-300">
                        {fmtBpsPct(j.city_rate_bps)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-slate-300">
                        {fmtBpsPct(j.special_rate_bps)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono font-bold text-white">
                        {fmtBpsPct(j.combined_rate_bps)}
                      </td>
                      <td className="px-3 py-2 text-center">
                        <span className="px-2 py-0.5 rounded bg-slate-800 text-slate-300 text-[10px]">
                          {j.filing_frequency}
                        </span>
                      </td>
                      <td className="px-3 py-2 text-right space-x-1.5">
                        <button
                          type="button"
                          onClick={() => handleEditJurisdiction(j)}
                          className="px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px] cursor-pointer"
                        >
                          Edit
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleDeleteJurisdiction(j.id)}
                          className="p-1 rounded bg-rose-500/10 hover:bg-rose-500/20 text-rose-400 inline-flex items-center cursor-pointer"
                          title="Delete jurisdiction"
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

        {/* 15-State Economic Nexus Monitor */}
        {nexusReport && (
          <div className="space-y-3 pt-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="text-[11px] font-bold uppercase tracking-wider text-slate-400">
                15-State Economic Nexus Monitor
              </div>
              <div className="flex flex-wrap items-center gap-2 text-[11px]">
                <span className="px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 font-semibold">
                  {nexusReport.registered_count} Registered
                </span>
                <span className="px-2 py-0.5 rounded-full bg-rose-500/15 text-rose-300 font-semibold">
                  {nexusReport.exceeded_count} Exceeded
                </span>
                <span className="px-2 py-0.5 rounded-full bg-amber-500/15 text-amber-300 font-semibold">
                  {nexusReport.approaching_count} Approaching
                </span>
              </div>
            </div>

            <div className="overflow-x-auto rounded-xl border border-slate-800 max-h-96 overflow-y-auto">
              <table className="w-full text-xs">
                <thead className="bg-slate-950 text-slate-400 uppercase text-[10px] sticky top-0 z-10">
                  <tr>
                    <th className="px-3 py-2 text-left">State</th>
                    <th className="px-3 py-2 text-right">Period Sales / Threshold</th>
                    <th className="px-3 py-2 text-left w-44">Progress</th>
                    <th className="px-3 py-2 text-right">Txns</th>
                    <th className="px-3 py-2 text-center">Status</th>
                    <th className="px-3 py-2 text-left">Registration</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {nexusReport.states.map((st) => {
                    const maxPct = Math.min(
                      100,
                      Math.max(0, Math.round(Math.max(st.pct_sales_threshold, st.pct_txn_threshold)))
                    );
                    return (
                      <tr key={st.state_code} className="hover:bg-slate-950/60">
                        <td className="px-3 py-2">
                          <span className="font-mono font-bold text-white mr-1.5">
                            {st.state_code}
                          </span>
                          <span className="text-slate-300">{st.state_name}</span>
                        </td>
                        <td className="px-3 py-2 text-right font-mono">
                          <span className="text-white font-semibold">
                            {formatCents(st.sales_cents)}
                          </span>
                          <span className="text-slate-500">
                            {" "}
                            / {formatCents(st.sales_threshold_cents)}
                          </span>
                        </td>
                        <td className="px-3 py-2">
                          <div className="flex items-center gap-2">
                            <div className="flex-1 h-2 rounded-full bg-slate-800 overflow-hidden">
                              <div
                                className={`h-full rounded-full transition-all ${nexusBarColor(st.status)}`}
                                style={{ width: `${maxPct}%` }}
                              />
                            </div>
                            <span className="font-mono text-[10px] text-slate-300 w-9 text-right">
                              {Math.round(st.pct_sales_threshold)}%
                            </span>
                          </div>
                        </td>
                        <td className="px-3 py-2 text-right font-mono text-slate-300">
                          {st.txn_count}
                          {st.txn_threshold > 0 && (
                            <span className="text-slate-500"> / {st.txn_threshold}</span>
                          )}
                        </td>
                        <td className="px-3 py-2 text-center">
                          <span
                            className={`inline-block px-2 py-0.5 rounded-full text-[10px] font-bold uppercase ${nexusStatusPill(
                              st.status
                            )}`}
                          >
                            {st.status}
                          </span>
                        </td>
                        <td className="px-3 py-2">
                          <div className="flex items-center gap-2">
                            <input
                              type="checkbox"
                              checked={st.registered}
                              onChange={() => void handleToggleNexusRegistered(st)}
                              title="Toggle sales tax registration"
                              className="rounded border-slate-600 cursor-pointer"
                            />
                            <input
                              type="text"
                              defaultValue={st.registration_id}
                              onBlur={(e) => void handleSaveNexusRegId(st, e.target.value)}
                              placeholder="Permit #"
                              className="w-24 px-1.5 py-0.5 rounded bg-slate-950 border border-slate-800 text-[10px] font-mono text-slate-200"
                            />
                          </div>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
            {nexusReport.unmapped_sales_cents > 0 && (
              <div className="text-[11px] text-amber-300/90">
                Note: {formatCents(nexusReport.unmapped_sales_cents)} ({nexusReport.unmapped_txn_count} txns) could not be mapped to a state code from customer billing addresses.
              </div>
            )}
          </div>
        )}

        {/* Period Sales Tax Filing Worksheet */}
        {filingWorksheet && (
          <div className="space-y-3 pt-2">
            <div className="text-[11px] font-bold uppercase tracking-wider text-slate-400">
              Period Sales Tax Filing Worksheet ({filingWorksheet.start_date} → {filingWorksheet.end_date})
            </div>
            <div className="overflow-x-auto rounded-xl border border-slate-800">
              <table className="w-full text-xs">
                <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                  <tr>
                    <th className="px-3 py-2 text-left">State / Jurisdiction</th>
                    <th className="px-3 py-2 text-right">Rate</th>
                    <th className="px-3 py-2 text-right">Invoices</th>
                    <th className="px-3 py-2 text-right">Gross Sales</th>
                    <th className="px-3 py-2 text-right">Taxable</th>
                    <th className="px-3 py-2 text-right">Exempt</th>
                    <th className="px-3 py-2 text-right">Tax Collected</th>
                    <th className="px-3 py-2 text-right">Est. Due</th>
                    <th className="px-3 py-2 text-right">Variance</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {filingWorksheet.rows.length === 0 ? (
                    <tr>
                      <td colSpan={9} className="px-3 py-5 text-center text-slate-500">
                        No taxable invoice activity in this filing period.
                      </td>
                    </tr>
                  ) : (
                    filingWorksheet.rows.map((r, i) => (
                      <tr key={`${r.state_code}-${r.jurisdiction_id ?? i}`} className="hover:bg-slate-950/60">
                        <td className="px-3 py-2">
                          <span className="font-mono font-bold text-white mr-1.5">
                            {r.state_code}
                          </span>
                          <span className="text-slate-300">{r.jurisdiction_name}</span>
                        </td>
                        <td className="px-3 py-2 text-right font-mono text-slate-300">
                          {fmtBpsPct(r.combined_rate_bps)}
                        </td>
                        <td className="px-3 py-2 text-right font-mono text-slate-300">
                          {r.invoice_count}
                        </td>
                        <td className="px-3 py-2 text-right font-mono text-slate-200">
                          {formatCents(r.gross_sales_cents)}
                        </td>
                        <td className="px-3 py-2 text-right font-mono text-slate-200">
                          {formatCents(r.taxable_sales_cents)}
                        </td>
                        <td className="px-3 py-2 text-right font-mono text-slate-400">
                          {formatCents(r.exempt_sales_cents)}
                        </td>
                        <td className="px-3 py-2 text-right font-mono text-emerald-400">
                          {formatCents(r.tax_collected_cents)}
                        </td>
                        <td className="px-3 py-2 text-right font-mono font-semibold text-white">
                          {formatCents(r.estimated_tax_due_cents)}
                        </td>
                        <td
                          className={`px-3 py-2 text-right font-mono font-semibold ${
                            r.variance_cents === 0 ? "text-slate-400" : "text-amber-400"
                          }`}
                        >
                          {formatCents(r.variance_cents)}
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
                {filingWorksheet.rows.length > 0 && (
                  <tfoot className="bg-slate-950 font-bold border-t border-slate-700 text-xs">
                    <tr>
                      <td colSpan={3} className="px-3 py-2 text-right text-slate-400">
                        Totals:
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-white">
                        {formatCents(filingWorksheet.total_gross_sales_cents)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-white">
                        {formatCents(filingWorksheet.total_taxable_sales_cents)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-slate-300">
                        {formatCents(filingWorksheet.total_exempt_sales_cents)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-emerald-400">
                        {formatCents(filingWorksheet.total_tax_collected_cents)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-white">
                        {formatCents(filingWorksheet.total_estimated_tax_due_cents)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono text-amber-400">
                        {formatCents(filingWorksheet.total_variance_cents)}
                      </td>
                    </tr>
                  </tfoot>
                )}
              </table>
            </div>
          </div>
        )}
      </div>

      <PrintableDocumentModal
        companyName={companyName}
        doc={printDoc}
        onClose={() => setPrintDoc(null)}
      />
    </div>
  );
};
