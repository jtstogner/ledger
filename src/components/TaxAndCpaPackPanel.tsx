import React, { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  Archive,
  CheckCircle2,
  Download,
  FileSpreadsheet,
  Printer,
  RefreshCw,
  Sparkles,
} from "lucide-react";
import {
  AccountTaxMapping,
  Form1099FilingSummary,
  TaxLineSummaryReport,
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

export const TaxAndCpaPackPanel: React.FC<Props> = ({
  startDate,
  endDate,
  companyName = "Ledger Company",
}) => {
  const taxYear = Number(endDate.slice(0, 4)) || 2026;
  const [selectedForm, setSelectedForm] = useState("SCHEDULE_C");
  const [summary1099, setSummary1099] = useState<Form1099FilingSummary | null>(null);
  const [mappings, setMappings] = useState<AccountTaxMapping[]>([]);
  const [taxSummary, setTaxSummary] = useState<TaxLineSummaryReport | null>(null);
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
  }, [taxYear, startDate, endDate, selectedForm]);

  useEffect(() => {
    void loadTaxPack();
  }, [loadTaxPack]);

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
    try {
      const txf = await ledgerApi.exportTxf(startDate, endDate, selectedForm);
      const blob = new Blob([txf], { type: "text/plain;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `ledger_tax_${selectedForm.toLowerCase()}_${taxYear}.txf`;
      a.click();
      URL.revokeObjectURL(url);
      setBanner(`Downloaded ${selectedForm} .TXF file for TurboTax / H&R Block.`);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleDownloadCpaZip = async () => {
    setBusy(true);
    setBanner(null);
    setError(null);
    try {
      const b64 = await ledgerApi.exportCpaAuditBundleZip(startDate, endDate);
      downloadBase64File(
        `CPA_YearEnd_Audit_Bundle_${startDate}_to_${endDate}.zip`,
        b64,
        "application/zip"
      );
      setBanner(
        "Generated & downloaded CPA Year-End Audit Bundle (.zip) with P&L, Balance Sheet, Trial Balance, General Ledger, Aging, 1099s, .TXF, Audit Trail & Receipts."
      );
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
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

      {/* One-Click CPA Audit Bundle Banner */}
      <div className="p-5 rounded-2xl border border-emerald-500/30 bg-gradient-to-r from-emerald-950/50 via-slate-900 to-slate-900 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2">
            <Archive className="w-5 h-5 text-emerald-400" />
            <h3 className="text-sm font-bold text-white">
              One-Click CPA Year-End Audit Bundle (.ZIP)
            </h3>
          </div>
          <p className="text-xs text-slate-300 mt-1">
            Packages P&amp;L, Balance Sheet, Trial Balance, General Ledger, A/R &amp; A/P Aging, 1099-NEC IRIS CSV, TurboTax <code className="text-emerald-300">.TXF</code>, Audit Log, and all attached receipts for{" "}
            <span className="font-mono text-emerald-300">
              {startDate} → {endDate}
            </span>
            .
          </p>
        </div>
        <button
          type="button"
          disabled={busy}
          onClick={handleDownloadCpaZip}
          className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold shadow-lg cursor-pointer disabled:opacity-50"
        >
          <Download className="w-4 h-4" />
          {busy ? "Bundling..." : "Download CPA Audit Bundle (.zip)"}
        </button>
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
              Map income &amp; expense accounts to IRS tax lines and export a compliant <code className="text-amber-300">.TXF v042</code> return file.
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
              onClick={handleDownloadTxf}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 text-xs font-bold cursor-pointer"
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

      <PrintableDocumentModal
        companyName={companyName}
        doc={printDoc}
        onClose={() => setPrintDoc(null)}
      />
    </div>
  );
};
