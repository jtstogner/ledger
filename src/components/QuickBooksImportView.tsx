import React, { useRef, useState } from "react";
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  Download,
  FileCode2,
  FileSpreadsheet,
  FolderKanban,
  KeyRound,
  Layers,
  Lock,
  Play,
  Search,
  ShieldCheck,
  Sparkles,
  Unlock,
  Upload,
  Users,
  X,
  XCircle,
} from "lucide-react";
import {
  AccountWithBalance,
  QbExportValidationReport,
  QbImportCommitResult,
  QbImportPreview,
  formatCents,
  formatSubtypeLabel,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { downloadBase64File } from "../lib/pdfExport";

function arrayBufferToBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  let binary = "";
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    const chunk = bytes.subarray(i, i + chunkSize);
    binary += String.fromCharCode(...chunk);
  }
  return btoa(binary);
}

function base64ToUint8Array(b64: string): Uint8Array {
  const binary = atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

interface Props {
  currentCompanyName: string;
  onImportCommitted: () => Promise<void>;
  onNavigateTab: (
    tab: "HOME" | "COA" | "JOURNAL" | "REGISTER" | "REPORTS" | "QB_IMPORT"
  ) => void;
}

export const QuickBooksImportView: React.FC<Props> = ({
  currentCompanyName,
  onImportCommitted,
  onNavigateTab,
}) => {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const rawPayloadRef = useRef<string>("");
  const [fileName, setFileName] = useState<string>("");
  const [rawContent, setRawContent] = useState<string>("");
  const [preview, setPreview] = useState<QbImportPreview | null>(null);
  const [activeSubTab, setActiveSubTab] = useState<
    "TRANSACTIONS" | "ACCOUNTS" | "ENTITIES" | "RAW"
  >("TRANSACTIONS");
  const [createNewCompany, setCreateNewCompany] = useState<boolean>(false);
  const [newCompanyName, setNewCompanyName] = useState<string>(
    "Imported QuickBooks Company"
  );
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [commitResult, setCommitResult] = useState<QbImportCommitResult | null>(
    null
  );
  const [exportedIif, setExportedIif] = useState<string | null>(null);
  const [exportValidation, setExportValidation] =
    useState<QbExportValidationReport | null>(null);
  const [bankAccounts, setBankAccounts] = useState<AccountWithBalance[]>([]);
  const [qboAccountId, setQboAccountId] = useState<string>("");
  const [qbbPassword, setQbbPassword] = useState<string>("");
  const [previewSearch, setPreviewSearch] = useState<string>("");

  React.useEffect(() => {
    ledgerApi
      .listAccounts(false)
      .then((list) => {
        const filtered = list.filter(
          (a) =>
            a.account.account_subtype === "Bank" ||
            a.account.account_subtype === "CreditCard"
        );
        setBankAccounts(filtered);
        if (filtered[0]) setQboAccountId(filtered[0].account.id);
      })
      .catch(() => {});
  }, []);

  const handleValidateExport = async () => {
    setError(null);
    try {
      const rep = await ledgerApi.validateQbExport();
      setExportValidation(rep);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleExportQboMigrationZip = async () => {
    setError(null);
    try {
      const b64 = await ledgerApi.exportQboMigrationPackZip();
      const slug = currentCompanyName.toLowerCase().replace(/[^a-z0-9]+/g, "_");
      downloadBase64File(`${slug}_QBO_Migration_Pack.zip`, b64, "application/zip");
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleExportQbxml = async () => {
    setError(null);
    try {
      const xml = await ledgerApi.exportCompanyQbxml();
      const blob = new Blob([xml], { type: "application/xml;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      const slug = currentCompanyName.toLowerCase().replace(/[^a-z0-9]+/g, "_");
      a.download = `${slug}_qbxml_v13.xml`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleExportRegisterQbo = async () => {
    if (!qboAccountId) {
      setError("Select a Bank or Credit Card account to export to .QBO.");
      return;
    }
    setError(null);
    try {
      const qboText = await ledgerApi.exportAccountToQbo(qboAccountId);
      const blob = new Blob([qboText], { type: "application/vnd.intu.qbo" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `bank_feed_export.qbo`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const runPreview = async (
    name: string,
    content: string,
    passwordOverride?: string
  ) => {
    setLoading(true);
    setError(null);
    setCommitResult(null);
    setExportedIif(null);
    try {
      setFileName(name);
      rawPayloadRef.current = content;
      setRawContent(
        content.length > 8192
          ? `${content.slice(0, 8192)}\n\n... [Truncated ${content.length.toLocaleString()} byte payload for UI responsiveness] ...`
          : content
      );
      const pw = passwordOverride !== undefined ? passwordOverride : qbbPassword;
      const res = await ledgerApi.previewQbImport(name, content, pw);
      setPreview(res);
      if (res.transactions.length > 0) {
        setActiveSubTab("TRANSACTIONS");
      } else if (res.accounts.length > 0) {
        setActiveSubTab("ACCOUNTS");
      }
    } catch (e: unknown) {
      setError(String(e));
      setPreview(null);
    } finally {
      setLoading(false);
    }
  };

  const handleFileUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const lower = file.name.toLowerCase();
    if (lower.endsWith(".qbb") || lower.endsWith(".qbw")) {
      const MAX_QBB_SLICE_BYTES = 24 * 1024 * 1024;
      const slice =
        file.size > MAX_QBB_SLICE_BYTES
          ? file.slice(0, MAX_QBB_SLICE_BYTES)
          : file;
      const buf = await slice.arrayBuffer();
      const b64 = arrayBufferToBase64(buf);
      await runPreview(file.name, `QBB_BASE64:${b64}`);
    } else {
      const MAX_TEXT_SLICE_BYTES = 24 * 1024 * 1024;
      const slice =
        file.size > MAX_TEXT_SLICE_BYTES
          ? file.slice(0, MAX_TEXT_SLICE_BYTES)
          : file;
      const text = await slice.text();
      await runPreview(file.name, text);
    }
    e.target.value = "";
  };

  const handleLoadSample = async (
    format: "IIF" | "QBO" | "QBB_ENCRYPTED",
    presetPassword?: string
  ) => {
    setLoading(true);
    setError(null);
    try {
      if (presetPassword !== undefined) {
        setQbbPassword(presetPassword);
      }
      const sample = await ledgerApi.generateSampleQbFile(format);
      await runPreview(
        sample.file_name,
        sample.content,
        presetPassword !== undefined ? presetPassword : qbbPassword
      );
    } catch (e: unknown) {
      setError(String(e));
      setLoading(false);
    }
  };

  const handleExportEncryptedQbb = async () => {
    setLoading(true);
    setError(null);
    try {
      const pw = qbbPassword.trim() || "quickbooks123";
      if (!qbbPassword.trim()) {
        setQbbPassword(pw);
      }
      const b64 = await ledgerApi.exportCompanyQbb(pw);
      const bytes = base64ToUint8Array(b64);
      const blob = new Blob([bytes.buffer as ArrayBuffer], {
        type: "application/octet-stream",
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${currentCompanyName
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "_")}_encrypted.qbb`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleCommit = async () => {
    if (!preview) return;
    setLoading(true);
    setError(null);
    try {
      const result = await ledgerApi.commitQbImport(
        preview,
        createNewCompany,
        createNewCompany ? newCompanyName : undefined
      );
      setCommitResult(result);
      await onImportCommitted();
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleExportIif = async () => {
    setLoading(true);
    setError(null);
    try {
      const iifText = await ledgerApi.exportCompanyIif();
      setExportedIif(iifText);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const downloadExportedIif = () => {
    if (!exportedIif) return;
    const blob = new Blob([exportedIif], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${currentCompanyName
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "_")}_export.iif`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="flex flex-col h-full bg-slate-950 text-slate-100 overflow-y-auto">
      {/* Header */}
      <div className="px-6 py-4 border-b border-slate-800 bg-slate-900/60 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <h1 className="text-lg font-bold text-white tracking-tight">
              QuickBooks File Import, Staging &amp; Migration Wizard
            </h1>
            <span className="px-2 py-0.5 rounded text-[10px] font-mono uppercase tracking-wider bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
              .IIF · .QBO · .OFX · .QBJ · .CSV · .QBB
            </span>
          </div>
          <p className="text-xs text-slate-400 mt-0.5">
            Stage QuickBooks Desktop Lists &amp; Transactions, verify Trial Balance discrepancy == $0.00, and merge or initialize a company
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <input
            ref={fileInputRef}
            type="file"
            accept=".iif,.qbo,.ofx,.qfx,.qbj,.json,.csv,.qbb,.qbw,.txt"
            onChange={handleFileUpload}
            className="hidden"
          />
          <button
            onClick={() => fileInputRef.current?.click()}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold text-slate-950 transition shadow-sm cursor-pointer"
          >
            <Upload className="w-3.5 h-3.5" />
            Select QuickBooks File (.QBB / .IIF / .QBO)...
          </button>
          <button
            onClick={() => handleLoadSample("QBB_ENCRYPTED", "")}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-purple-300 border border-purple-500/30 transition cursor-pointer"
          >
            <Lock className="w-3.5 h-3.5 text-purple-400" />
            Load Encrypted .QBB Sample
          </button>
          <button
            onClick={() => handleLoadSample("IIF")}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-emerald-300 border border-emerald-500/30 transition cursor-pointer"
          >
            <Sparkles className="w-3.5 h-3.5 text-emerald-400" />
            Load Sample (.IIF)
          </button>
          <button
            onClick={() => handleLoadSample("QBO")}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-sky-300 border border-sky-500/30 transition cursor-pointer"
          >
            <FileCode2 className="w-3.5 h-3.5 text-sky-400" />
            Load Bank Feed (.QBO)
          </button>
          <button
            onClick={handleExportEncryptedQbb}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-purple-200 border border-purple-500/30 transition cursor-pointer"
          >
            <Download className="w-3.5 h-3.5 text-purple-400" />
            Export Encrypted .QBB
          </button>
          <button
            onClick={handleExportIif}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 transition cursor-pointer"
          >
            <Download className="w-3.5 h-3.5 text-amber-400" />
            Export .IIF
          </button>
        </div>
      </div>

      {/* Encrypted .QBB Password / Decryption Key Bar */}
      <div className="px-6 py-3 bg-slate-900/90 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2 text-xs text-slate-300">
          <KeyRound className="w-4 h-4 text-purple-400 shrink-0" />
          <span className="font-semibold text-white">
            Encrypted .QBB Backup Password / Decryption Key:
          </span>
          <span className="text-slate-400 hidden md:inline">
            Supports AES-256-CTR (PBKDF2-HMAC-SHA256), Legacy RC4-SHA256, OLE2 &amp; PKZIP .QBB containers
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <input
            type="password"
            value={qbbPassword}
            onChange={(e) => setQbbPassword(e.target.value)}
            placeholder="Enter .QBB backup password..."
            className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100 font-mono w-56 focus:outline-none focus:border-emerald-500"
          />
          <button
            type="button"
            onClick={() => {
              const demoPw = "quickbooks123";
              setQbbPassword(demoPw);
              if (fileName && rawPayloadRef.current) {
                runPreview(fileName, rawPayloadRef.current, demoPw);
              }
            }}
            className="px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-[11px] font-mono text-purple-300 cursor-pointer"
            title="Fill demo password for the sample encrypted .QBB file"
          >
            Demo Key: quickbooks123
          </button>
          {fileName && rawContent && (
            <button
              type="button"
              onClick={() =>
                runPreview(fileName, rawPayloadRef.current, qbbPassword)
              }
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-purple-500 hover:bg-purple-400 text-slate-950 text-xs font-bold transition cursor-pointer"
            >
              <Unlock className="w-3.5 h-3.5" />
              Unlock &amp; Decrypt .QBB
            </button>
          )}
        </div>
      </div>

      <div className="p-6 space-y-6">
        {error && (
          <div className="p-4 rounded-xl bg-rose-950/60 border border-rose-500/40 text-xs text-rose-200 flex items-start gap-2.5">
            <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
            <div>
              <div className="font-bold text-rose-300">
                QuickBooks Import Error
              </div>
              <div className="mt-0.5">{error}</div>
            </div>
          </div>
        )}

        {/* Commit Success Banner */}
        {commitResult && (
          <div className="p-5 rounded-xl bg-emerald-950/40 border border-emerald-500/40 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div className="flex items-center gap-2.5">
                <CheckCircle2 className="w-5 h-5 text-emerald-400" />
                <div>
                  <h3 className="text-sm font-bold text-white">
                    QuickBooks Import Committed Successfully
                  </h3>
                  <p className="text-xs text-slate-300">
                    Imported{" "}
                    <span className="font-mono font-bold text-emerald-400">
                      {commitResult.imported_accounts}
                    </span>{" "}
                    accounts,{" "}
                    <span className="font-mono font-bold text-emerald-400">
                      {commitResult.imported_entities}
                    </span>{" "}
                    entities (Customers/Vendors/Items/Classes), and{" "}
                    <span className="font-mono font-bold text-emerald-400">
                      {commitResult.imported_transactions}
                    </span>{" "}
                    double-entry transactions.
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-2">
                <button
                  onClick={() => onNavigateTab("COA")}
                  className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-100 border border-slate-700 flex items-center gap-1.5"
                >
                  View Chart of Accounts
                  <ArrowRight className="w-3.5 h-3.5" />
                </button>
                <button
                  onClick={() => onNavigateTab("REPORTS")}
                  className="px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold text-slate-950 flex items-center gap-1.5"
                >
                  Open Financial Statements
                  <ArrowRight className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
            <div className="pt-2 border-t border-emerald-500/20 flex items-center gap-6 text-xs text-slate-300">
              <span>
                Post-Import Trial Balance Debits:{" "}
                <strong className="font-mono text-white">
                  {formatCents(commitResult.trial_balance_total_debits_cents)}
                </strong>
              </span>
              <span>
                Post-Import Trial Balance Credits:{" "}
                <strong className="font-mono text-white">
                  {formatCents(commitResult.trial_balance_total_credits_cents)}
                </strong>
              </span>
              <span className="text-emerald-400 font-semibold">
                ✓ Trial Balance 100% Verified
              </span>
            </div>
          </div>
        )}

        {/* Full QuickBooks Compatibility Export Suite */}
        <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-400 flex items-center gap-1.5">
                <ShieldCheck className="w-4 h-4" />
                Full QuickBooks Compatibility Export Suite (Desktop &amp; Online)
              </h3>
              <p className="text-[11px] text-slate-400 mt-0.5">
                Strict QB Desktop <code className="text-amber-300">.IIF</code> v2 (MM/DD/YYYY dates, canonical TRNSTYPE, Names, Classes, Employees &amp; Terms), QBO 7-CSV Pack (<code className="text-sky-300">.ZIP</code>), <code className="text-emerald-300">.QBXML</code> 13.0, and Web Connect <code className="text-sky-300">.QBO</code>
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={handleValidateExport}
                className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-emerald-300 border border-emerald-500/30 cursor-pointer flex items-center gap-1.5"
              >
                <CheckCircle2 className="w-3.5 h-3.5" />
                Run Compatibility Check
              </button>
              <button
                type="button"
                onClick={handleExportQboMigrationZip}
                className="px-3 py-1.5 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 text-xs font-bold cursor-pointer flex items-center gap-1.5"
              >
                <FileSpreadsheet className="w-3.5 h-3.5" />
                QBO CSV Pack (.zip)
              </button>
              <button
                type="button"
                onClick={handleExportQbxml}
                className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 cursor-pointer flex items-center gap-1.5"
              >
                <FileCode2 className="w-3.5 h-3.5 text-emerald-400" />
                Export .QBXML
              </button>
              {bankAccounts.length > 0 && (
                <div className="flex items-center gap-1.5">
                  <select
                    value={qboAccountId}
                    onChange={(e) => setQboAccountId(e.target.value)}
                    className="px-2 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-[11px] text-slate-200 max-w-44"
                  >
                    {bankAccounts.map((a) => (
                      <option key={a.account.id} value={a.account.id}>
                        {a.account.code} · {a.account.name}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    onClick={handleExportRegisterQbo}
                    className="px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-sky-300 border border-sky-500/30 cursor-pointer"
                  >
                    Export .QBO
                  </button>
                </div>
              )}
            </div>
          </div>

          {exportValidation && (
            <div className="p-3 rounded-lg bg-slate-950 border border-slate-800 space-y-2 text-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="font-semibold text-white">
                  {exportValidation.is_balanced
                    ? "Trial Balance Balanced ($0.00 discrepancy) — Ready for QuickBooks"
                    : `Balance Issue Detected: ${formatCents(exportValidation.trial_balance_diff_cents)}`}
                </span>
                <span className="text-[11px] font-mono text-slate-400">
                  {exportValidation.accounts_count} Accts · {exportValidation.customers_count} Cust · {exportValidation.vendors_count} Vend · {exportValidation.employees_count} Emp · {exportValidation.items_count} Items · {exportValidation.journal_entries_count} JEs
                </span>
              </div>
              {exportValidation.warnings.map((w, i) => (
                <div key={i} className="text-[11px] text-amber-300 flex items-center gap-1.5">
                  <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                  <span>{w}</span>
                </div>
              ))}
              {exportValidation.errors.map((err, i) => (
                <div key={i} className="text-[11px] text-rose-400 flex items-center gap-1.5">
                  <XCircle className="w-3.5 h-3.5 shrink-0" />
                  <span>{err}</span>
                </div>
              ))}
            </div>
          )}
        </div>

        {/* Exported IIF Drawer */}
        {exportedIif && (
          <div className="p-4 rounded-xl border border-amber-500/30 bg-slate-900/80 space-y-3">
            <div className="flex items-center justify-between">
              <div>
                <h3 className="text-xs font-bold uppercase tracking-wider text-amber-400">
                  QuickBooks Intuit Interchange Format (.IIF) Export
                </h3>
                <p className="text-[11px] text-slate-400">
                  Contains !ACCNT, !CUST, !VEND, and !TRNS / !SPL / !ENDTRNS blocks ready for QuickBooks Desktop import
                </p>
              </div>
              <div className="flex items-center gap-2">
                <button
                  onClick={downloadExportedIif}
                  className="px-3 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 text-xs font-semibold flex items-center gap-1.5"
                >
                  <Download className="w-3.5 h-3.5" />
                  Save .IIF File
                </button>
                <button
                  onClick={() => setExportedIif(null)}
                  className="px-2.5 py-1.5 rounded-lg bg-slate-800 text-xs text-slate-300"
                >
                  Close
                </button>
              </div>
            </div>
            <pre className="p-3 rounded-lg bg-slate-950 border border-slate-800 text-[11px] font-mono text-slate-300 overflow-x-auto max-h-64">
              {exportedIif}
            </pre>
          </div>
        )}

        {/* Empty State / Format Guide */}
        {!preview && !loading && (
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
            <div className="lg:col-span-2 p-6 rounded-xl border border-dashed border-slate-700 bg-slate-900/30 flex flex-col items-center justify-center text-center space-y-3">
              <div className="w-12 h-12 rounded-2xl bg-emerald-500/10 border border-emerald-500/30 flex items-center justify-center text-emerald-400">
                <Upload className="w-6 h-6" />
              </div>
              <div>
                <h3 className="text-sm font-semibold text-white">
                  Drop a QuickBooks File or Load a Sample Package
                </h3>
                <p className="text-xs text-slate-400 max-w-lg mt-1">
                  Ledger natively parses QuickBooks Desktop{" "}
                  <code className="text-emerald-400">.IIF</code> (Chart of
                  Accounts, Customers, Vendors, Items, Classes, &amp; Split
                  Transactions), QuickBooks Web Connect{" "}
                  <code className="text-sky-400">.QBO / .OFX / .QFX</code> bank
                  feeds, General Journal{" "}
                  <code className="text-amber-400">.QBJ</code>, and Transaction
                  Detail <code className="text-purple-400">.CSV</code> exports.
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2.5 pt-2">
                <button
                  onClick={() => handleLoadSample("IIF")}
                  className="px-3.5 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold text-slate-950 flex items-center gap-1.5 transition"
                >
                  <Sparkles className="w-3.5 h-3.5" />
                  Try Sample QuickBooks Desktop (.IIF)
                </button>
                <button
                  onClick={() => handleLoadSample("QBO")}
                  className="px-3.5 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 flex items-center gap-1.5 transition"
                >
                  <FileCode2 className="w-3.5 h-3.5 text-sky-400" />
                  Try Sample Web Connect Bank Feed (.QBO)
                </button>
              </div>
            </div>

            <div className="p-5 rounded-xl border border-slate-800 bg-slate-900/50 space-y-3">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Supported QuickBooks Formats
              </h3>
              <ul className="space-y-2 text-xs text-slate-300">
                <li className="flex items-start gap-2">
                  <span className="font-mono text-emerald-400 font-bold">
                    .IIF
                  </span>
                  <span>
                    Intuit Interchange Format — imports Accounts (auto-numbering
                    unnumbered accounts), Customers, Vendors, Items, Classes,
                    and multi-split Transactions.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <span className="font-mono text-sky-400 font-bold">
                    .QBO / .OFX
                  </span>
                  <span>
                    QuickBooks Web Connect bank &amp; credit card feeds with
                    automatic double-entry balancing.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <span className="font-mono text-amber-400 font-bold">
                    .QBJ / .CSV
                  </span>
                  <span>
                    QuickBooks General Journal exchange files &amp; Transaction
                    Detail by Account CSV exports.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <span className="font-mono text-purple-400 font-bold">
                    .QBB / .QBW
                  </span>
                  <span>
                    Encrypted &amp; compressed QuickBooks Backup (
                    <code>45 86 00 00 06 00</code>) decryption via{" "}
                    <code>AES-256-CTR + PBKDF2-HMAC-SHA256</code>,{" "}
                    <code>RC4-SHA256</code>, OLE2 &amp; PKZIP stream unpacking.
                  </span>
                </li>
              </ul>
            </div>
          </div>
        )}

        {/* Staged Preview Panel */}
        {preview && (
          <div className="space-y-5">
            {/* Warnings (e.g., QBB/QBW binary guidance or unnumbered account notes) */}
            {preview.warnings.length > 0 && (
              <div className="p-4 rounded-xl bg-amber-950/40 border border-amber-500/30 space-y-1.5">
                <div className="text-xs font-bold text-amber-300 flex items-center gap-2">
                  <AlertTriangle className="w-4 h-4 text-amber-400" />
                  Import Notes &amp; Diagnostics ({preview.warnings.length})
                </div>
                <ul className="list-disc list-inside text-xs text-amber-200/90 space-y-1">
                  {preview.warnings.map((w, i) => (
                    <li key={i}>{w}</li>
                  ))}
                </ul>
              </div>
            )}

            {/* Summary Metrics & Commit Bar */}
            <div className="p-5 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-col lg:flex-row lg:items-center justify-between gap-4">
              <div className="flex flex-wrap items-center gap-6">
                <div>
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    Staged File
                  </div>
                  <div className="text-sm font-mono font-bold text-white flex items-center gap-2 mt-0.5">
                    {preview.file_name}
                    <span className="px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300 text-[10px]">
                      {preview.detected_format}
                    </span>
                    {preview.encryption_status === "UNLOCKED" && (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-purple-500/20 text-purple-300 border border-purple-500/30 text-[10px]">
                        <ShieldCheck className="w-3 h-3" />
                        DECRYPTED ({preview.encryption_cipher || "AES-256"})
                      </span>
                    )}
                    {preview.encryption_status === "PASSWORD_REQUIRED" && (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-amber-500/20 text-amber-300 border border-amber-500/30 text-[10px]">
                        <Lock className="w-3 h-3" />
                        LOCKED — ENTER PASSWORD ABOVE
                      </span>
                    )}
                    {preview.encryption_status === "INVALID_PASSWORD" && (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-rose-500/20 text-rose-300 border border-rose-500/30 text-[10px]">
                        <AlertTriangle className="w-3 h-3" />
                        INVALID PASSWORD
                      </span>
                    )}
                  </div>
                </div>

                <div>
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    Staged Accounts / Lists
                  </div>
                  <div className="text-sm font-mono font-bold text-slate-100 mt-0.5">
                    {preview.accounts.length} Accts · {preview.entities.length}{" "}
                    Entities
                  </div>
                </div>

                <div>
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    StagedDebits / Credits
                  </div>
                  <div className="text-sm font-mono font-bold text-emerald-400 mt-0.5">
                    {formatCents(preview.total_debit_cents)} /{" "}
                    {formatCents(preview.total_credit_cents)}
                  </div>
                </div>

                <div>
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    Trial Balance Discrepancy
                  </div>
                  <div
                    className={`text-sm font-mono font-bold mt-0.5 ${
                      preview.is_balanced ? "text-emerald-400" : "text-rose-400"
                    }`}
                  >
                    {formatCents(preview.trial_balance_discrepancy_cents)}{" "}
                    {preview.is_balanced ? "✓ BALANCED" : "⚠ UNBALANCED"}
                  </div>
                </div>
              </div>

              {/* Commit Mode & Button */}
              <div className="flex flex-wrap items-center gap-3 pt-3 lg:pt-0 border-t lg:border-t-0 border-slate-800">
                <div className="flex items-center gap-2 bg-slate-950 p-1 rounded-lg border border-slate-800">
                  <button
                    onClick={() => setCreateNewCompany(false)}
                    className={`px-2.5 py-1 rounded text-xs font-medium transition ${
                      !createNewCompany
                        ? "bg-emerald-600 text-slate-950 font-semibold"
                        : "text-slate-400 hover:text-white"
                    }`}
                  >
                    Merge into Current
                  </button>
                  <button
                    onClick={() => setCreateNewCompany(true)}
                    className={`px-2.5 py-1 rounded text-xs font-medium transition ${
                      createNewCompany
                        ? "bg-emerald-600 text-slate-950 font-semibold"
                        : "text-slate-400 hover:text-white"
                    }`}
                  >
                    Replace as New Company
                  </button>
                </div>

                {createNewCompany && (
                  <input
                    type="text"
                    value={newCompanyName}
                    onChange={(e) => setNewCompanyName(e.target.value)}
                    placeholder="New Company Name..."
                    className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white focus:outline-none focus:border-emerald-500"
                  />
                )}

                <button
                  disabled={
                    loading ||
                    !preview.is_balanced ||
                    (preview.accounts.length === 0 &&
                      preview.transactions.length === 0 &&
                      preview.entities.length === 0)
                  }
                  onClick={handleCommit}
                  className="flex items-center gap-1.5 px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-xs font-bold text-slate-950 transition shadow"
                >
                  <Play className="w-3.5 h-3.5" />
                  Commit QuickBooks Import
                </button>
              </div>
            </div>

            {/* Sub-navigation Tabs */}
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 pb-2">
              <div className="flex flex-wrap items-center gap-2">
                <button
                  onClick={() => setActiveSubTab("TRANSACTIONS")}
                  className={`px-3 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition ${
                    activeSubTab === "TRANSACTIONS"
                      ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                      : "text-slate-400 hover:text-white"
                  }`}
                >
                  <FileSpreadsheet className="w-3.5 h-3.5" />
                  Staged Transactions ({preview.transactions.length})
                </button>
                <button
                  onClick={() => setActiveSubTab("ACCOUNTS")}
                  className={`px-3 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition ${
                    activeSubTab === "ACCOUNTS"
                      ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                      : "text-slate-400 hover:text-white"
                  }`}
                >
                  <FolderKanban className="w-3.5 h-3.5" />
                  Staged Chart of Accounts ({preview.accounts.length})
                </button>
                <button
                  onClick={() => setActiveSubTab("ENTITIES")}
                  className={`px-3 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition ${
                    activeSubTab === "ENTITIES"
                      ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                      : "text-slate-400 hover:text-white"
                  }`}
                >
                  <Users className="w-3.5 h-3.5" />
                  Customers, Vendors, Items &amp; Classes ({preview.entities.length})
                </button>
                <button
                  onClick={() => setActiveSubTab("RAW")}
                  className={`px-3 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition ${
                    activeSubTab === "RAW"
                      ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                      : "text-slate-400 hover:text-white"
                  }`}
                >
                  <Layers className="w-3.5 h-3.5" />
                  Raw File Inspector
                </button>
              </div>

              <div className="relative w-64">
                <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                <input
                  type="text"
                  value={previewSearch}
                  onChange={(e) => setPreviewSearch(e.target.value)}
                  placeholder="Search staged items, accounts, $..."
                  className="w-full pl-8 pr-7 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
                />
                {previewSearch && (
                  <button
                    type="button"
                    onClick={() => setPreviewSearch("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>
            </div>

            {/* Tab 1: Staged Transactions */}
            {activeSubTab === "TRANSACTIONS" && (
              <div className="space-y-3">
                {preview.transactions
                  .filter((trns) => {
                    const q = previewSearch.trim().toLowerCase();
                    if (!q) return true;
                    return (
                      trns.entry_number.toLowerCase().includes(q) ||
                      trns.entry_date.toLowerCase().includes(q) ||
                      trns.trns_type.toLowerCase().includes(q) ||
                      trns.memo.toLowerCase().includes(q) ||
                      formatCents(trns.total_debit_cents)
                        .toLowerCase()
                        .includes(q) ||
                      trns.lines.some(
                        (l) =>
                          l.account_code.toLowerCase().includes(q) ||
                          l.account_name.toLowerCase().includes(q) ||
                          l.description.toLowerCase().includes(q) ||
                          (l.entity_name &&
                            l.entity_name.toLowerCase().includes(q)) ||
                          (l.class_name &&
                            l.class_name.toLowerCase().includes(q))
                      )
                    );
                  })
                  .map((trns, idx) => (
                  <div
                    key={idx}
                    className="rounded-xl border border-slate-800 bg-slate-900/40 overflow-hidden"
                  >
                    <div className="px-4 py-2.5 bg-slate-900 border-b border-slate-800 flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2.5">
                        <span className="font-mono text-xs font-bold text-emerald-400">
                          {trns.entry_number}
                        </span>
                        <span className="text-xs text-slate-300 font-mono">
                          {trns.entry_date}
                        </span>
                        <span className="px-2 py-0.5 rounded bg-slate-800 border border-slate-700 text-[10px] font-mono text-sky-300">
                          {trns.trns_type}
                        </span>
                        <span className="text-xs font-medium text-white">
                          {trns.memo}
                        </span>
                      </div>
                      <div className="flex items-center gap-3 text-xs font-mono">
                        <span className="text-slate-300">
                          Dr: {formatCents(trns.total_debit_cents)}
                        </span>
                        <span className="text-slate-300">
                          Cr: {formatCents(trns.total_credit_cents)}
                        </span>
                        {trns.is_balanced ? (
                          <span className="text-emerald-400">✓ Balanced</span>
                        ) : (
                          <span className="text-rose-400">⚠ Unbalanced</span>
                        )}
                      </div>
                    </div>

                    <table className="w-full text-xs text-left">
                      <thead className="text-[10px] uppercase text-slate-400 border-b border-slate-800/70 bg-slate-950/40">
                        <tr>
                          <th className="py-1.5 px-4">Account</th>
                          <th className="py-1.5 px-4">Split Memo</th>
                          <th className="py-1.5 px-4">Name (Customer/Vendor)</th>
                          <th className="py-1.5 px-4">Class</th>
                          <th className="py-1.5 px-4 text-right">Debit</th>
                          <th className="py-1.5 px-4 text-right">Credit</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-800/50">
                        {trns.lines.map((line, lIdx) => (
                          <tr key={lIdx} className="hover:bg-slate-800/30">
                            <td className="py-1.5 px-4 font-medium text-slate-200">
                              <span className="font-mono text-emerald-400 mr-1.5">
                                {line.account_code}
                              </span>
                              {line.account_name}
                            </td>
                            <td className="py-1.5 px-4 text-slate-400">
                              {line.description}
                            </td>
                            <td className="py-1.5 px-4 text-slate-300">
                              {line.entity_name || "—"}
                            </td>
                            <td className="py-1.5 px-4 text-slate-400">
                              {line.class_name || "—"}
                            </td>
                            <td className="py-1.5 px-4 text-right font-mono text-slate-200">
                              {formatCents(line.debit_cents, true)}
                            </td>
                            <td className="py-1.5 px-4 text-right font-mono text-slate-200">
                              {formatCents(line.credit_cents, true)}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ))}
              </div>
            )}

            {/* Tab 2: Staged Accounts */}
            {activeSubTab === "ACCOUNTS" && (
              <div className="rounded-xl border border-slate-800 bg-slate-900/40 overflow-hidden">
                <table className="w-full text-xs text-left">
                  <thead className="text-[11px] uppercase text-slate-400 border-b border-slate-800 bg-slate-900">
                    <tr>
                      <th className="py-2.5 px-4">Code</th>
                      <th className="py-2.5 px-4">Account Name</th>
                      <th className="py-2.5 px-4">Mapped Subtype</th>
                      <th className="py-2.5 px-4">Type</th>
                      <th className="py-2.5 px-4">Normal</th>
                      <th className="py-2.5 px-4">Status</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {preview.accounts
                      .filter((acc) => {
                        const q = previewSearch.trim().toLowerCase();
                        if (!q) return true;
                        return (
                          acc.code.toLowerCase().includes(q) ||
                          acc.name.toLowerCase().includes(q) ||
                          acc.subtype.toLowerCase().includes(q) ||
                          formatSubtypeLabel(acc.subtype)
                            .toLowerCase()
                            .includes(q) ||
                          acc.account_type.toLowerCase().includes(q)
                        );
                      })
                      .map((acc, i) => (
                        <tr key={i} className="hover:bg-slate-800/40">
                          <td className="py-2 px-4 font-mono font-bold text-emerald-400">
                            {acc.code}
                          </td>
                          <td className="py-2 px-4 font-medium text-white">
                            {acc.name}
                          </td>
                          <td className="py-2 px-4 text-slate-300">
                            {formatSubtypeLabel(acc.subtype)}
                          </td>
                          <td className="py-2 px-4 text-slate-400">
                            {acc.account_type}
                          </td>
                          <td className="py-2 px-4 font-mono text-slate-400">
                            {acc.normal_balance}
                          </td>
                          <td className="py-2 px-4">
                            {acc.exists_in_ledger ? (
                              <span className="px-2 py-0.5 rounded bg-slate-800 text-slate-300 text-[10px]">
                                Matches Existing
                              </span>
                            ) : (
                              <span className="px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300 text-[10px]">
                                New Account
                              </span>
                            )}
                          </td>
                        </tr>
                      ))}
                  </tbody>
                </table>
              </div>
            )}

            {/* Tab 3: Staged Entities */}
            {activeSubTab === "ENTITIES" && (
              <div className="rounded-xl border border-slate-800 bg-slate-900/40 overflow-hidden">
                <table className="w-full text-xs text-left">
                  <thead className="text-[11px] uppercase text-slate-400 border-b border-slate-800 bg-slate-900">
                    <tr>
                      <th className="py-2.5 px-4">List Type</th>
                      <th className="py-2.5 px-4">Name</th>
                      <th className="py-2.5 px-4">Company / Subtype</th>
                      <th className="py-2.5 px-4">Details / Address</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {preview.entities
                      .filter((ent) => {
                        const q = previewSearch.trim().toLowerCase();
                        if (!q) return true;
                        return (
                          ent.entity_kind.toLowerCase().includes(q) ||
                          ent.name.toLowerCase().includes(q) ||
                          (ent.company_name &&
                            ent.company_name.toLowerCase().includes(q)) ||
                          (ent.details && ent.details.toLowerCase().includes(q))
                        );
                      })
                      .map((ent, i) => (
                      <tr key={i} className="hover:bg-slate-800/40">
                        <td className="py-2 px-4">
                          <span className="px-2 py-0.5 rounded bg-slate-800 border border-slate-700 font-mono text-[10px] text-emerald-300">
                            {ent.entity_kind}
                          </span>
                        </td>
                        <td className="py-2 px-4 font-medium text-white">
                          {ent.name}
                        </td>
                        <td className="py-2 px-4 text-slate-300">
                          {ent.company_name || "—"}
                        </td>
                        <td className="py-2 px-4 text-slate-400">
                          {ent.details || "—"}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}

            {/* Tab 4: Raw File Inspector */}
            {activeSubTab === "RAW" && (
              <pre className="p-4 rounded-xl bg-slate-900 border border-slate-800 text-xs font-mono text-slate-300 overflow-x-auto max-h-96">
                {rawContent}
              </pre>
            )}
          </div>
        )}
      </div>
    </div>
  );
};

