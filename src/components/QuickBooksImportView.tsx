import React, { useEffect, useRef, useState } from "react";
import {
  AlertTriangle,
  Archive,
  ArrowDownToLine,
  ArrowRight,
  ArrowUpFromLine,
  Calendar,
  Check,
  CheckCircle2,
  Cloud,
  Copy,
  Database,
  Download,
  ExternalLink,
  FileCode2,
  FileJson,
  FileSpreadsheet,
  FolderKanban,
  KeyRound,
  Layers,
  Lock,
  Package,
  Play,
  RefreshCw,
  Search,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  Unlock,
  Upload,
  Users,
  X,
  XCircle,
} from "lucide-react";
import {
  AccountWithBalance,
  CsvColumnMapping,
  CsvHeaderInspection,
  LedgerArchiveImportResult,
  LedgerArchivePreview,
  LedgerExportFilter,
  QbDuplicateReport,
  QbExportScope,
  QbExportValidationReport,
  QbImportCommitResult,
  QbImportPreview,
  QboApiConfigSummary,
  QboSyncResult,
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

function downloadTextFile(
  fileName: string,
  content: string,
  mimeType: string
): void {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.click();
  URL.revokeObjectURL(url);
}

function slugifyCompany(name: string): string {
  return (
    name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "_")
      .replace(/^_+|_+$/g, "") || "company"
  );
}

function looksLikeLedgerArchive(fileName: string, content: string): boolean {
  const lower = fileName.toLowerCase();
  if (lower.endsWith(".enc") || lower.endsWith(".ledger.json")) {
    return true;
  }
  const trimmed = content.trimStart();
  if (trimmed.startsWith("LDGRENC1:") || trimmed.startsWith("LDGRENC1")) {
    return true;
  }
  if (lower.endsWith(".json") && trimmed.startsWith("{")) {
    return trimmed.slice(0, 600).includes('"ledger-archive"');
  }
  return false;
}

function generateStateToken(): string {
  if (typeof crypto !== "undefined" && crypto.getRandomValues) {
    const arr = new Uint8Array(12);
    crypto.getRandomValues(arr);
    return Array.from(arr, (b) => b.toString(16).padStart(2, "0")).join("");
  }
  return Math.random().toString(36).slice(2) + Date.now().toString(36);
}

type CenterTab = "EXPORT" | "IMPORT" | "QBO_API";
type DuplicatePolicy = "SKIP" | "CREATE_NEW";

interface Props {
  currentCompanyName: string;
  onImportCommitted: () => Promise<void>;
  onNavigateTab: (
    tab: "HOME" | "COA" | "JOURNAL" | "REGISTER" | "REPORTS" | "QB_IMPORT"
  ) => void;
}

const CSV_FIELD_DEFS: Array<{
  key: keyof Pick<
    CsvColumnMapping,
    | "date_col"
    | "description_col"
    | "amount_col"
    | "debit_col"
    | "credit_col"
    | "account_col"
    | "offset_account_col"
    | "counterparty_col"
    | "doc_number_col"
    | "class_col"
    | "memo_col"
  >;
  label: string;
}> = [
  { key: "date_col", label: "Date" },
  { key: "description_col", label: "Description" },
  { key: "amount_col", label: "Amount" },
  { key: "debit_col", label: "Debit" },
  { key: "credit_col", label: "Credit" },
  { key: "account_col", label: "Account" },
  { key: "offset_account_col", label: "Offset Account" },
  { key: "counterparty_col", label: "Customer/Vendor" },
  { key: "doc_number_col", label: "Doc #" },
  { key: "class_col", label: "Class" },
  { key: "memo_col", label: "Memo" },
];

export const QuickBooksImportView: React.FC<Props> = ({
  currentCompanyName,
  onImportCommitted,
  onNavigateTab,
}) => {
  const [centerTab, setCenterTab] = useState<CenterTab>("IMPORT");

  // Shared Export / Push Scope
  const [dateFrom, setDateFrom] = useState<string>("");
  const [dateTo, setDateTo] = useState<string>("");
  const [adjustingOnly, setAdjustingOnly] = useState<boolean>(false);
  const [enforceQbNameLimits, setEnforceQbNameLimits] = useState<boolean>(true);
  const [includeInactive, setIncludeInactive] = useState<boolean>(true);

  // Shared Feedback
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [statusNotice, setStatusNotice] = useState<string | null>(null);

  // Export Center State
  const [exportValidation, setExportValidation] =
    useState<QbExportValidationReport | null>(null);
  const [exportedIif, setExportedIif] = useState<string | null>(null);
  const [bankAccounts, setBankAccounts] = useState<AccountWithBalance[]>([]);
  const [qboAccountId, setQboAccountId] = useState<string>("");
  const [ledgerEncPassword, setLedgerEncPassword] = useState<string>("");
  const [qbbPassword, setQbbPassword] = useState<string>("");

  // Universal Importer State
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const rawPayloadRef = useRef<string>("");
  const [fileName, setFileName] = useState<string>("");
  const [rawContent, setRawContent] = useState<string>("");
  const [preview, setPreview] = useState<QbImportPreview | null>(null);
  const [duplicateReport, setDuplicateReport] =
    useState<QbDuplicateReport | null>(null);
  const [showAllDuplicates, setShowAllDuplicates] = useState<boolean>(false);
  const [duplicatePolicy, setDuplicatePolicy] =
    useState<DuplicatePolicy>("SKIP");
  const [activeSubTab, setActiveSubTab] = useState<
    "TRANSACTIONS" | "ACCOUNTS" | "ENTITIES" | "RAW"
  >("TRANSACTIONS");
  const [createNewCompany, setCreateNewCompany] = useState<boolean>(false);
  const [newCompanyName, setNewCompanyName] = useState<string>(
    "Imported QuickBooks Company"
  );
  const [commitResult, setCommitResult] = useState<QbImportCommitResult | null>(
    null
  );
  const [previewSearch, setPreviewSearch] = useState<string>("");

  // Ledger Internal Archive Import State
  const [archivePreview, setArchivePreview] =
    useState<LedgerArchivePreview | null>(null);
  const [archiveResult, setArchiveResult] =
    useState<LedgerArchiveImportResult | null>(null);
  const [archiveMode, setArchiveMode] = useState<boolean>(false);
  const [archiveNeedsPassword, setArchiveNeedsPassword] =
    useState<boolean>(false);

  // Interactive CSV Column Mapper State
  const [csvInspection, setCsvInspection] =
    useState<CsvHeaderInspection | null>(null);
  const [csvMapping, setCsvMapping] = useState<CsvColumnMapping | null>(null);
  const [showCsvMapper, setShowCsvMapper] = useState<boolean>(false);

  // QBO Direct API Sync State
  const [qboConfig, setQboConfig] = useState<QboApiConfigSummary | null>(null);
  const [qboEnv, setQboEnv] = useState<string>("sandbox");
  const [qboRealmId, setQboRealmId] = useState<string>("");
  const [qboClientId, setQboClientId] = useState<string>("");
  const [qboClientSecret, setQboClientSecret] = useState<string>("");
  const [qboAccessToken, setQboAccessToken] = useState<string>("");
  const [qboRefreshToken, setQboRefreshToken] = useState<string>("");
  const [qboRedirectUri, setQboRedirectUri] = useState<string>(
    "http://localhost:8765/qbo/callback"
  );
  const [qboStateToken, setQboStateToken] = useState<string>(() =>
    generateStateToken()
  );
  const [qboAuthUrl, setQboAuthUrl] = useState<string>("");
  const [qboAuthCopied, setQboAuthCopied] = useState<boolean>(false);
  const [qboSyncResult, setQboSyncResult] = useState<QboSyncResult | null>(
    null
  );

  const companySlug = slugifyCompany(currentCompanyName);

  useEffect(() => {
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

  const loadQboConfig = async () => {
    try {
      const cfg = await ledgerApi.getQboApiConfig();
      setQboConfig(cfg);
      setQboEnv(cfg.environment || "sandbox");
      setQboRealmId(cfg.realm_id || "");
      setQboClientId(cfg.client_id || "");
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  useEffect(() => {
    if (centerTab === "QBO_API" && !qboConfig) {
      void loadQboConfig();
    }
  }, [centerTab, qboConfig]);

  // Helper builders for scoped exports
  const buildQbScope = (): QbExportScope => ({
    date_from: dateFrom.trim() || null,
    date_to: dateTo.trim() || null,
    adjusting_only: adjustingOnly,
    enforce_qb_name_limits: enforceQbNameLimits,
  });

  const buildLedgerFilter = (): LedgerExportFilter => ({
    date_from: dateFrom.trim() || null,
    date_to: dateTo.trim() || null,
    adjusting_only: adjustingOnly,
    include_inactive: includeInactive,
  });

  const applyDatePreset = (
    preset: "ALL" | "THIS_YEAR" | "LAST_YEAR" | "Q1" | "Q2" | "Q3" | "Q4"
  ) => {
    const year = new Date().getFullYear();
    if (preset === "ALL") {
      setDateFrom("");
      setDateTo("");
    } else if (preset === "THIS_YEAR") {
      setDateFrom(`${year}-01-01`);
      setDateTo(`${year}-12-31`);
    } else if (preset === "LAST_YEAR") {
      setDateFrom(`${year - 1}-01-01`);
      setDateTo(`${year - 1}-12-31`);
    } else if (preset === "Q1") {
      setDateFrom(`${year}-01-01`);
      setDateTo(`${year}-03-31`);
    } else if (preset === "Q2") {
      setDateFrom(`${year}-04-01`);
      setDateTo(`${year}-06-30`);
    } else if (preset === "Q3") {
      setDateFrom(`${year}-07-01`);
      setDateTo(`${year}-09-30`);
    } else if (preset === "Q4") {
      setDateFrom(`${year}-10-01`);
      setDateTo(`${year}-12-31`);
    }
  };

  // ── Export Handlers ────────────────────────────────────────────────────────
  const handleValidateExport = async () => {
    setError(null);
    setStatusNotice(null);
    try {
      const rep = await ledgerApi.validateQbExport();
      setExportValidation(rep);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleExportLedgerDbSnapshot = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const b64 = await ledgerApi.exportCompanyLedgerDbSnapshot();
      downloadBase64File(
        `${companySlug}.ledger.db`,
        b64,
        "application/octet-stream"
      );
      setStatusNotice(`Downloaded ${companySlug}.ledger.db snapshot.`);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleExportLedgerJson = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const json = await ledgerApi.exportCompanyLedgerJson(buildLedgerFilter());
      downloadTextFile(
        `${companySlug}.ledger.json`,
        json,
        "application/json;charset=utf-8"
      );
      setStatusNotice(`Downloaded ${companySlug}.ledger.json archive.`);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleExportLedgerEnc = async () => {
    if (!ledgerEncPassword.trim()) {
      setError("Enter a password to encrypt the .ledger.enc archive.");
      return;
    }
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const enc = await ledgerApi.exportCompanyLedgerEnc(
        ledgerEncPassword,
        buildLedgerFilter()
      );
      downloadTextFile(
        `${companySlug}.ledger.enc`,
        enc,
        "text/plain;charset=utf-8"
      );
      setStatusNotice(
        `Downloaded password-protected ${companySlug}.ledger.enc archive.`
      );
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleExportIif = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const iifText = await ledgerApi.exportCompanyIifScoped(buildQbScope());
      setExportedIif(iifText);
      setStatusNotice("Generated scoped QuickBooks Desktop .IIF v2 preview.");
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleExportQbj = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const qbj = await ledgerApi.exportCompanyQbj(buildQbScope());
      downloadTextFile(
        `${companySlug}.qbj`,
        qbj,
        "application/json;charset=utf-8"
      );
      setStatusNotice(`Downloaded ${companySlug}.qbj General Journal export.`);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleExportQbxml = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const xml = await ledgerApi.exportCompanyQbxmlScoped(buildQbScope());
      downloadTextFile(
        `${companySlug}_qbxml_v13.qbxml`,
        xml,
        "application/xml;charset=utf-8"
      );
      setStatusNotice(`Downloaded ${companySlug}_qbxml_v13.qbxml.`);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleExportQboXlsx = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const b64 = await ledgerApi.exportQboWorkbookXlsx(
        dateFrom.trim() || null,
        dateTo.trim() || null
      );
      downloadBase64File(
        `${companySlug}_QBO_Workbook.xlsx`,
        b64,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
      );
      setStatusNotice(`Downloaded ${companySlug}_QBO_Workbook.xlsx.`);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleExportQboMigrationZip = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const b64 = await ledgerApi.exportQboMigrationPackZipScoped(
        dateFrom.trim() || null,
        dateTo.trim() || null
      );
      downloadBase64File(
        `${companySlug}_QBO_Migration_Pack.zip`,
        b64,
        "application/zip"
      );
      setStatusNotice(`Downloaded ${companySlug}_QBO_Migration_Pack.zip.`);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleExportRegisterQbo = async () => {
    if (!qboAccountId) {
      setError("Select a Bank or Credit Card account to export to .QBO.");
      return;
    }
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const qboText = await ledgerApi.exportAccountToQbo(qboAccountId);
      downloadTextFile(
        `${companySlug}_bank_feed.qbo`,
        qboText,
        "application/vnd.intu.qbo"
      );
      setStatusNotice(`Downloaded ${companySlug}_bank_feed.qbo.`);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleExportEncryptedQbb = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const pw = qbbPassword.trim() || "quickbooks123";
      if (!qbbPassword.trim()) {
        setQbbPassword(pw);
      }
      const b64 = await ledgerApi.exportCompanyQbb(pw);
      downloadBase64File(
        `${companySlug}_encrypted.qbb`,
        b64,
        "application/octet-stream"
      );
      setStatusNotice(`Downloaded encrypted ${companySlug}_encrypted.qbb.`);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  // ── Importer Helpers ───────────────────────────────────────────────────────
  const analyzeDuplicates = async (staged: QbImportPreview) => {
    if (staged.transactions.length === 0) {
      setDuplicateReport(null);
      return;
    }
    try {
      const rep = await ledgerApi.analyzeQbImportDuplicates(staged);
      setDuplicateReport(rep);
    } catch {
      setDuplicateReport(null);
    }
  };

  const runArchivePreview = async (
    name: string,
    content: string,
    passwordOverride?: string
  ) => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    setCommitResult(null);
    setArchiveResult(null);
    setPreview(null);
    setDuplicateReport(null);
    setArchiveMode(true);
    setCsvInspection(null);
    setCsvMapping(null);
    setShowCsvMapper(false);
    setFileName(name);
    rawPayloadRef.current = content;
    setRawContent(
      content.length > 8192
        ? `${content.slice(0, 8192)}\n\n... [Truncated ${content.length.toLocaleString()} byte payload for UI responsiveness] ...`
        : content
    );
    const pw = passwordOverride !== undefined ? passwordOverride : qbbPassword;
    try {
      const res = await ledgerApi.previewLedgerArchive(content, pw);
      setArchivePreview(res);
      setArchiveNeedsPassword(false);
    } catch (e: unknown) {
      const msg = String(e);
      setArchivePreview(null);
      const lowerMsg = msg.toLowerCase();
      if (lowerMsg.includes("password") || lowerMsg.includes("decrypt")) {
        setArchiveNeedsPassword(true);
      } else {
        setArchiveNeedsPassword(false);
      }
      setError(msg);
    } finally {
      setLoading(false);
    }
  };

  const runPreview = async (
    name: string,
    content: string,
    passwordOverride?: string
  ) => {
    setCenterTab("IMPORT");
    if (looksLikeLedgerArchive(name, content)) {
      await runArchivePreview(name, content, passwordOverride);
      return;
    }

    setLoading(true);
    setError(null);
    setStatusNotice(null);
    setCommitResult(null);
    setArchivePreview(null);
    setArchiveResult(null);
    setArchiveMode(false);
    setArchiveNeedsPassword(false);
    setDuplicateReport(null);
    setShowAllDuplicates(false);
    try {
      setFileName(name);
      rawPayloadRef.current = content;
      setRawContent(
        content.length > 8192
          ? `${content.slice(0, 8192)}\n\n... [Truncated ${content.length.toLocaleString()} byte payload for UI responsiveness] ...`
          : content
      );

      // For CSV files, also run header inspection to populate interactive mapper
      if (name.toLowerCase().endsWith(".csv")) {
        try {
          const insp = await ledgerApi.inspectCsvHeaders(content);
          setCsvInspection(insp);
          setCsvMapping(insp.suggested_mapping);
          setShowCsvMapper(true);
        } catch {
          setCsvInspection(null);
          setCsvMapping(null);
          setShowCsvMapper(false);
        }
      } else {
        setCsvInspection(null);
        setCsvMapping(null);
        setShowCsvMapper(false);
      }

      const pw = passwordOverride !== undefined ? passwordOverride : qbbPassword;
      const res = await ledgerApi.previewQbImport(name, content, pw);
      setPreview(res);
      if (res.transactions.length > 0) {
        setActiveSubTab("TRANSACTIONS");
      } else if (res.accounts.length > 0) {
        setActiveSubTab("ACCOUNTS");
      }
      await analyzeDuplicates(res);
    } catch (e: unknown) {
      setError(String(e));
      setPreview(null);
    } finally {
      setLoading(false);
    }
  };

  const handleApplyCsvMapping = async () => {
    if (!csvMapping || !fileName || !rawPayloadRef.current) return;
    setLoading(true);
    setError(null);
    setCommitResult(null);
    setDuplicateReport(null);
    try {
      const res = await ledgerApi.previewCsvWithMapping(
        fileName,
        rawPayloadRef.current,
        csvMapping
      );
      setPreview(res);
      if (res.transactions.length > 0) {
        setActiveSubTab("TRANSACTIONS");
      } else if (res.accounts.length > 0) {
        setActiveSubTab("ACCOUNTS");
      }
      await analyzeDuplicates(res);
      setStatusNotice(
        `Applied "${csvMapping.preset_name}" CSV mapping (${res.transactions.length} txns, ${res.accounts.length} accts).`
      );
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleFileUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const lower = file.name.toLowerCase();
    const MAX_SLICE_BYTES = 24 * 1024 * 1024;
    const slice =
      file.size > MAX_SLICE_BYTES ? file.slice(0, MAX_SLICE_BYTES) : file;

    if (lower.endsWith(".qbb") || lower.endsWith(".qbw")) {
      const buf = await slice.arrayBuffer();
      const b64 = arrayBufferToBase64(buf);
      await runPreview(file.name, `QBB_BASE64:${b64}`);
    } else if (lower.endsWith(".zip")) {
      const buf = await slice.arrayBuffer();
      const b64 = arrayBufferToBase64(buf);
      await runPreview(file.name, `ZIP_BASE64:${b64}`);
    } else if (lower.endsWith(".xlsx")) {
      const buf = await slice.arrayBuffer();
      const b64 = arrayBufferToBase64(buf);
      await runPreview(file.name, `XLSX_BASE64:${b64}`);
    } else {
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

  const handleCommit = async () => {
    if (!preview) return;
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const result = createNewCompany
        ? await ledgerApi.commitQbImport(preview, true, newCompanyName)
        : await ledgerApi.commitQbImportWithPolicy(preview, duplicatePolicy);
      setCommitResult(result);
      setDuplicateReport(null);
      await onImportCommitted();
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleCommitArchive = async () => {
    if (!archivePreview || !rawPayloadRef.current) return;
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const res = await ledgerApi.importLedgerArchive(
        rawPayloadRef.current,
        archivePreview.encrypted ? qbbPassword : null,
        duplicatePolicy
      );
      setArchiveResult(res);
      await onImportCommitted();
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  // ── QBO Direct API Handlers ────────────────────────────────────────────────
  const handleSaveQboConfig = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const updated = await ledgerApi.saveQboApiConfig({
        environment: qboEnv,
        realm_id: qboRealmId.trim(),
        client_id: qboClientId.trim(),
        client_secret: qboClientSecret.trim() || null,
        access_token: qboAccessToken.trim() || null,
        refresh_token: qboRefreshToken.trim() || null,
      });
      setQboConfig(updated);
      setQboClientSecret("");
      setQboAccessToken("");
      setQboRefreshToken("");
      setStatusNotice("Saved QuickBooks Online API credentials.");
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleGenerateOauthUrl = async () => {
    setError(null);
    setStatusNotice(null);
    try {
      const url = await ledgerApi.buildQboAuthorizeUrl(
        qboRedirectUri.trim(),
        qboStateToken.trim() || generateStateToken()
      );
      setQboAuthUrl(url);
      setQboAuthCopied(false);
      setStatusNotice("Generated Intuit OAuth 2.0 authorization URL.");
    } catch (e: unknown) {
      setError(String(e));
    }
  };

  const handleCopyOauthUrl = async () => {
    if (!qboAuthUrl) return;
    try {
      await navigator.clipboard.writeText(qboAuthUrl);
      setQboAuthCopied(true);
      setTimeout(() => setQboAuthCopied(false), 2000);
    } catch {
      setError("Could not copy URL to clipboard.");
    }
  };

  const handleOpenOauthUrl = async () => {
    if (!qboAuthUrl) return;
    try {
      await ledgerApi.openExternalUrl(qboAuthUrl);
    } catch (e: unknown) {
      setError(String(e));
    }
  };

  const handleRefreshQboToken = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    try {
      const updated = await ledgerApi.refreshQboOauthToken();
      setQboConfig(updated);
      setStatusNotice("OAuth access token refreshed successfully.");
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handlePullFromQbo = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    setQboSyncResult(null);
    try {
      const res = await ledgerApi.pullFromQboApi();
      setQboSyncResult(res);
      await loadQboConfig();
      await onImportCommitted();
      setStatusNotice("Pulled data from QuickBooks Online.");
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handlePushToQbo = async () => {
    setLoading(true);
    setError(null);
    setStatusNotice(null);
    setQboSyncResult(null);
    try {
      const res = await ledgerApi.pushToQboApi(
        dateFrom.trim() || null,
        dateTo.trim() || null
      );
      setQboSyncResult(res);
      await loadQboConfig();
      setStatusNotice("Pushed data to QuickBooks Online.");
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const updateCsvMappingCol = (
    key: (typeof CSV_FIELD_DEFS)[number]["key"],
    val: string
  ) => {
    if (!csvMapping) return;
    setCsvMapping({
      ...csvMapping,
      preset_name: "Custom",
      [key]: val === "" ? null : Number(val),
    });
  };

  return (
    <div className="flex flex-col h-full bg-slate-950 text-slate-100 overflow-y-auto">
      {/* Header + Top-level 3 Tabs */}
      <div className="px-6 py-4 border-b border-slate-800 bg-slate-900/60 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex flex-wrap items-center gap-2.5">
            <h1 className="text-lg font-bold text-white tracking-tight">
              Unified Export &amp; Import Center
            </h1>
            <span className="px-2 py-0.5 rounded text-[10px] font-mono uppercase tracking-wider bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
              QuickBooks + Ledger Internal
            </span>
          </div>
          <p className="text-xs text-slate-400 mt-0.5">
            Round-trip .IIF, .QBJ, .QBXML, .XLSX, .ZIP, .QBO, .QBB, encrypted .LEDGER archives, CSV mapping &amp; QBO API sync
          </p>
        </div>

        {/* 3 Crisp Section Tabs */}
        <div className="flex items-center gap-1 p-1 rounded-xl bg-slate-950 border border-slate-800">
          <button
            type="button"
            onClick={() => {
              setCenterTab("EXPORT");
              setError(null);
            }}
            className={`flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
              centerTab === "EXPORT"
                ? "bg-emerald-500 text-slate-950 shadow-sm"
                : "text-slate-300 hover:text-white hover:bg-slate-800/70"
            }`}
          >
            <Download className="w-3.5 h-3.5" />
            Export Center
          </button>
          <button
            type="button"
            onClick={() => {
              setCenterTab("IMPORT");
              setError(null);
            }}
            className={`flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
              centerTab === "IMPORT"
                ? "bg-emerald-500 text-slate-950 shadow-sm"
                : "text-slate-300 hover:text-white hover:bg-slate-800/70"
            }`}
          >
            <Upload className="w-3.5 h-3.5" />
            Universal Importer
          </button>
          <button
            type="button"
            onClick={() => {
              setCenterTab("QBO_API");
              setError(null);
            }}
            className={`flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
              centerTab === "QBO_API"
                ? "bg-sky-500 text-slate-950 shadow-sm"
                : "text-slate-300 hover:text-white hover:bg-slate-800/70"
            }`}
          >
            <Cloud className="w-3.5 h-3.5" />
            QBO Direct API Sync
          </button>
        </div>
      </div>

      {/* Shared Date Scope Controls (Export + QBO Push) */}
      {(centerTab === "EXPORT" || centerTab === "QBO_API") && (
        <div className="px-6 py-3 bg-slate-900/80 border-b border-slate-800 space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-3">
              <div className="flex items-center gap-1.5 text-xs font-semibold text-slate-200">
                <Calendar className="w-3.5 h-3.5 text-emerald-400" />
                <span>Scope:</span>
              </div>
              <div className="flex items-center gap-1.5 text-xs">
                <span className="text-slate-400">From</span>
                <input
                  type="date"
                  value={dateFrom}
                  onChange={(e) => setDateFrom(e.target.value)}
                  className="px-2 py-1 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                />
              </div>
              <div className="flex items-center gap-1.5 text-xs">
                <span className="text-slate-400">To</span>
                <input
                  type="date"
                  value={dateTo}
                  onChange={(e) => setDateTo(e.target.value)}
                  className="px-2 py-1 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
                />
              </div>
              <div className="flex flex-wrap items-center gap-1">
                {(
                  [
                    ["ALL", "All Dates"],
                    ["THIS_YEAR", "This Year"],
                    ["LAST_YEAR", "Last Year"],
                    ["Q1", "Q1"],
                    ["Q2", "Q2"],
                    ["Q3", "Q3"],
                    ["Q4", "Q4"],
                  ] as const
                ).map(([key, label]) => (
                  <button
                    key={key}
                    type="button"
                    onClick={() => applyDatePreset(key)}
                    className="px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 text-[11px] font-medium text-slate-300 border border-slate-700/80 transition cursor-pointer"
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            {centerTab === "EXPORT" && (
              <button
                type="button"
                onClick={handleValidateExport}
                disabled={loading}
                className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-emerald-300 border border-emerald-500/30 cursor-pointer flex items-center gap-1.5 disabled:opacity-50"
              >
                <ShieldCheck className="w-3.5 h-3.5" />
                Validate Export
              </button>
            )}
          </div>

          {centerTab === "EXPORT" && (
            <div className="flex flex-wrap items-center gap-5 text-xs text-slate-300">
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={adjustingOnly}
                  onChange={(e) => setAdjustingOnly(e.target.checked)}
                  className="accent-emerald-500 rounded"
                />
                <span>Adjusting Entries Only</span>
              </label>
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={enforceQbNameLimits}
                  onChange={(e) => setEnforceQbNameLimits(e.target.checked)}
                  className="accent-emerald-500 rounded"
                />
                <span>Enforce QB 31-char Names</span>
              </label>
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={includeInactive}
                  onChange={(e) => setIncludeInactive(e.target.checked)}
                  className="accent-emerald-500 rounded"
                />
                <span>Include Inactive Accounts/Entities (.ledger.*)</span>
              </label>
            </div>
          )}
        </div>
      )}

      {/* Hidden File Picker */}
      <input
        ref={fileInputRef}
        type="file"
        accept=".iif,.qbo,.ofx,.qfx,.qbj,.qbxml,.xml,.csv,.xlsx,.zip,.qbb,.qbw,.json,.enc"
        onChange={handleFileUpload}
        className="hidden"
      />

      {/* Main Content Area */}
      <div className="p-6 space-y-5">
        {/* Global Error / Status Notices */}
        {error && (
          <div className="p-4 rounded-xl bg-rose-950/60 border border-rose-500/40 text-xs text-rose-200 flex items-start justify-between gap-2.5">
            <div className="flex items-start gap-2.5">
              <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
              <div>
                <div className="font-bold text-rose-300">Operation Error</div>
                <div className="mt-0.5 break-all">{error}</div>
              </div>
            </div>
            <button
              type="button"
              onClick={() => setError(null)}
              className="text-rose-400 hover:text-rose-200 cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        )}

        {statusNotice && !error && (
          <div className="px-4 py-2.5 rounded-xl bg-emerald-950/40 border border-emerald-500/30 text-xs text-emerald-200 flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
              <span>{statusNotice}</span>
            </div>
            <button
              type="button"
              onClick={() => setStatusNotice(null)}
              className="text-emerald-400 hover:text-emerald-200 cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        {/* ═══════════════════ TAB 1: EXPORT CENTER ═══════════════════ */}
        {centerTab === "EXPORT" && (
          <div className="space-y-6">
            {/* Validation Output */}
            {exportValidation && (
              <div className="p-4 rounded-xl bg-slate-900 border border-slate-800 space-y-2 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span
                    className={`font-bold flex items-center gap-1.5 ${
                      exportValidation.is_balanced
                        ? "text-emerald-400"
                        : "text-rose-400"
                    }`}
                  >
                    {exportValidation.is_balanced ? (
                      <CheckCircle2 className="w-4 h-4" />
                    ) : (
                      <XCircle className="w-4 h-4" />
                    )}
                    {exportValidation.is_balanced
                      ? "Trial Balance Balanced ($0.00 discrepancy) — Ready for Export"
                      : `Balance Issue Detected: ${formatCents(
                          exportValidation.trial_balance_diff_cents
                        )}`}
                  </span>
                  <span className="text-[11px] font-mono text-slate-400">
                    {exportValidation.accounts_count} Accts ·{" "}
                    {exportValidation.customers_count} Cust ·{" "}
                    {exportValidation.vendors_count} Vend ·{" "}
                    {exportValidation.employees_count} Emp ·{" "}
                    {exportValidation.items_count} Items ·{" "}
                    {exportValidation.journal_entries_count} JEs
                  </span>
                </div>
                {exportValidation.warnings.map((w, i) => (
                  <div
                    key={i}
                    className="text-[11px] text-amber-300 flex items-center gap-1.5"
                  >
                    <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                    <span>{w}</span>
                  </div>
                ))}
                {exportValidation.errors.map((err, i) => (
                  <div
                    key={i}
                    className="text-[11px] text-rose-400 flex items-center gap-1.5"
                  >
                    <XCircle className="w-3.5 h-3.5 shrink-0" />
                    <span>{err}</span>
                  </div>
                ))}
              </div>
            )}

            {/* Section A: Ledger Internal Formats */}
            <div className="space-y-3">
              <div className="flex items-center gap-2">
                <Database className="w-4 h-4 text-emerald-400" />
                <h2 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                  Ledger Internal Formats (Lossless Backup &amp; Portability)
                </h2>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
                <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-col justify-between gap-4">
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-bold text-emerald-400">
                        .ledger.db
                      </span>
                      <span className="px-2 py-0.5 rounded bg-slate-800 text-[10px] text-slate-300 font-mono">
                        SQLite Binary
                      </span>
                    </div>
                    <h3 className="text-sm font-semibold text-white">
                      Database Snapshot
                    </h3>
                    <p className="text-xs text-slate-400">
                      Exact binary copy of the active company SQLite database including attachments, rules, and history.
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleExportLedgerDbSnapshot}
                    className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold transition cursor-pointer disabled:opacity-50"
                  >
                    <Download className="w-3.5 h-3.5" />
                    Download .ledger.db
                  </button>
                </div>

                <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-col justify-between gap-4">
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-bold text-sky-400">
                        .ledger.json
                      </span>
                      <span className="px-2 py-0.5 rounded bg-slate-800 text-[10px] text-slate-300 font-mono">
                        SHA-256 Verified
                      </span>
                    </div>
                    <h3 className="text-sm font-semibold text-white">
                      Portable JSON Archive
                    </h3>
                    <p className="text-xs text-slate-400">
                      Human-readable Ledger archive honoring your date range, adjusting-only, and inactive filters with integrity checksum.
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleExportLedgerJson}
                    className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 text-xs font-bold transition cursor-pointer disabled:opacity-50"
                  >
                    <FileJson className="w-3.5 h-3.5" />
                    Download .ledger.json
                  </button>
                </div>

                <div className="p-4 rounded-xl border border-purple-500/30 bg-slate-900/70 flex flex-col justify-between gap-3">
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-bold text-purple-300">
                        .ledger.enc
                      </span>
                      <span className="px-2 py-0.5 rounded bg-purple-500/15 text-purple-300 border border-purple-500/30 text-[10px] font-mono">
                        AES-256-CTR
                      </span>
                    </div>
                    <h3 className="text-sm font-semibold text-white">
                      Encrypted Archive
                    </h3>
                    <p className="text-xs text-slate-400">
                      Compressed, PBKDF2 + AES-256-CTR + HMAC-SHA256 encrypted portable archive.
                    </p>
                  </div>
                  <div className="space-y-2">
                    <input
                      type="password"
                      value={ledgerEncPassword}
                      onChange={(e) => setLedgerEncPassword(e.target.value)}
                      placeholder="Encryption password..."
                      className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100 font-mono focus:outline-none focus:border-purple-500"
                    />
                    <button
                      type="button"
                      disabled={loading}
                      onClick={handleExportLedgerEnc}
                      className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-purple-500 hover:bg-purple-400 text-slate-950 text-xs font-bold transition cursor-pointer disabled:opacity-50"
                    >
                      <Lock className="w-3.5 h-3.5" />
                      Export .ledger.enc
                    </button>
                  </div>
                </div>
              </div>
            </div>

            {/* Section B: QuickBooks Formats */}
            <div className="space-y-3">
              <div className="flex items-center gap-2">
                <Package className="w-4 h-4 text-amber-400" />
                <h2 className="text-xs font-bold uppercase tracking-wider text-amber-400">
                  QuickBooks Formats (Desktop &amp; Online Compatibility)
                </h2>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
                {/* .IIF v2 */}
                <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-col justify-between gap-4">
                  <div className="space-y-1">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-bold text-amber-400">
                        .IIF v2
                      </span>
                      <span className="text-[10px] font-mono text-slate-400">
                        Scoped
                      </span>
                    </div>
                    <h3 className="text-sm font-semibold text-white">
                      QuickBooks Desktop IIF
                    </h3>
                    <p className="text-xs text-slate-400">
                      Strict Intuit Interchange Format with <code className="text-amber-300">Parent:SubAccount</code> paths, <code className="text-amber-300">CLEAR</code> flags, and linked txn memos.
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleExportIif}
                    className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 text-xs font-bold transition cursor-pointer disabled:opacity-50"
                  >
                    <Download className="w-3.5 h-3.5" />
                    Generate &amp; Preview .IIF
                  </button>
                </div>

                {/* .QBJ */}
                <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-col justify-between gap-4">
                  <div className="space-y-1">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-bold text-emerald-400">
                        .QBJ
                      </span>
                      <span className="text-[10px] font-mono text-slate-400">
                        CPA Import
                      </span>
                    </div>
                    <h3 className="text-sm font-semibold text-white">
                      General Journal Entries
                    </h3>
                    <p className="text-xs text-slate-400">
                      Accountant round-trip JSON exchange with <code className="text-emerald-300">IsAdjustment</code> flags and full account hierarchies.
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleExportQbj}
                    className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-emerald-300 border border-emerald-500/30 text-xs font-semibold transition cursor-pointer disabled:opacity-50"
                  >
                    <FileJson className="w-3.5 h-3.5" />
                    Download .QBJ
                  </button>
                </div>

                {/* .QBXML 13.0 */}
                <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-col justify-between gap-4">
                  <div className="space-y-1">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-bold text-emerald-400">
                        .QBXML 13.0
                      </span>
                      <span className="text-[10px] font-mono text-slate-400">
                        Scoped
                      </span>
                    </div>
                    <h3 className="text-sm font-semibold text-white">
                      QBXML SDK Payload
                    </h3>
                    <p className="text-xs text-slate-400">
                      Parent-sorted XML with <code className="text-emerald-300">&lt;ParentRef&gt;</code>, <code className="text-emerald-300">&lt;IsAdjustment&gt;</code>, and <code className="text-emerald-300">&lt;LinkedTxn&gt;</code> refs.
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleExportQbxml}
                    className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-100 border border-slate-700 text-xs font-semibold transition cursor-pointer disabled:opacity-50"
                  >
                    <FileCode2 className="w-3.5 h-3.5 text-emerald-400" />
                    Download .QBXML
                  </button>
                </div>

                {/* QBO .XLSX */}
                <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-col justify-between gap-4">
                  <div className="space-y-1">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-bold text-sky-400">
                        .XLSX
                      </span>
                      <span className="text-[10px] font-mono text-slate-400">
                        Multi-Sheet
                      </span>
                    </div>
                    <h3 className="text-sm font-semibold text-white">
                      QBO Excel Workbook
                    </h3>
                    <p className="text-xs text-slate-400">
                      Formatted workbook with Chart of Accounts, Customers, Vendors, Products, Trial Balance &amp; General Ledger sheets.
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleExportQboXlsx}
                    className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 text-xs font-bold transition cursor-pointer disabled:opacity-50"
                  >
                    <FileSpreadsheet className="w-3.5 h-3.5" />
                    Download .XLSX Workbook
                  </button>
                </div>

                {/* QBO 7-CSV .ZIP */}
                <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-col justify-between gap-4">
                  <div className="space-y-1">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-bold text-sky-400">
                        .ZIP (7 CSVs)
                      </span>
                      <span className="text-[10px] font-mono text-slate-400">
                        Scoped
                      </span>
                    </div>
                    <h3 className="text-sm font-semibold text-white">
                      QBO Migration CSV Pack
                    </h3>
                    <p className="text-xs text-slate-400">
                      Complete ZIP archive of QBO-ready CSV templates filtered by your selected date range.
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleExportQboMigrationZip}
                    className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-sky-300 border border-sky-500/30 text-xs font-semibold transition cursor-pointer disabled:opacity-50"
                  >
                    <Archive className="w-3.5 h-3.5" />
                    Download 7-CSV .ZIP Pack
                  </button>
                </div>

                {/* .QBO Web Connect */}
                <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-col justify-between gap-3">
                  <div className="space-y-1">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-bold text-sky-400">
                        .QBO
                      </span>
                      <span className="text-[10px] font-mono text-slate-400">
                        Web Connect
                      </span>
                    </div>
                    <h3 className="text-sm font-semibold text-white">
                      Bank / CC Feed Export
                    </h3>
                    <p className="text-xs text-slate-400">
                      Export a single Bank or Credit Card register as an OFX/QBO Web Connect file.
                    </p>
                  </div>
                  <div className="space-y-2">
                    <select
                      value={qboAccountId}
                      onChange={(e) => setQboAccountId(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-200 focus:outline-none focus:border-sky-500"
                    >
                      {bankAccounts.length === 0 ? (
                        <option value="">No Bank/CC accounts found</option>
                      ) : (
                        bankAccounts.map((a) => (
                          <option key={a.account.id} value={a.account.id}>
                            {a.account.code} · {a.account.name}
                          </option>
                        ))
                      )}
                    </select>
                    <button
                      type="button"
                      disabled={loading || !qboAccountId}
                      onClick={handleExportRegisterQbo}
                      className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-sky-300 border border-sky-500/30 text-xs font-semibold transition cursor-pointer disabled:opacity-50"
                    >
                      <Download className="w-3.5 h-3.5" />
                      Export Account .QBO
                    </button>
                  </div>
                </div>

                {/* Encrypted .QBB */}
                <div className="p-4 rounded-xl border border-purple-500/30 bg-slate-900/70 flex flex-col justify-between gap-3">
                  <div className="space-y-1">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-xs font-bold text-purple-300">
                        .QBB
                      </span>
                      <span className="text-[10px] font-mono text-purple-300">
                        Encrypted Backup
                      </span>
                    </div>
                    <h3 className="text-sm font-semibold text-white">
                      Encrypted QuickBooks .QBB
                    </h3>
                    <p className="text-xs text-slate-400">
                      AES-256-CTR encrypted QuickBooks backup container (defaults to <code className="text-purple-300">quickbooks123</code> if blank).
                    </p>
                  </div>
                  <div className="space-y-2">
                    <input
                      type="password"
                      value={qbbPassword}
                      onChange={(e) => setQbbPassword(e.target.value)}
                      placeholder=".QBB password (optional)..."
                      className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100 font-mono focus:outline-none focus:border-purple-500"
                    />
                    <button
                      type="button"
                      disabled={loading}
                      onClick={handleExportEncryptedQbb}
                      className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-purple-500 hover:bg-purple-400 text-slate-950 text-xs font-bold transition cursor-pointer disabled:opacity-50"
                    >
                      <Lock className="w-3.5 h-3.5" />
                      Export Encrypted .QBB
                    </button>
                  </div>
                </div>
              </div>
            </div>

            {/* Exported IIF Preview Drawer */}
            {exportedIif && (
              <div className="p-4 rounded-xl border border-amber-500/30 bg-slate-900/80 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h3 className="text-xs font-bold uppercase tracking-wider text-amber-400">
                      QuickBooks Intuit Interchange Format (.IIF v2) Preview
                    </h3>
                    <p className="text-[11px] text-slate-400">
                      Contains !ACCNT, !CUST, !VEND, and !TRNS / !SPL / !ENDTRNS blocks ready for QuickBooks Desktop
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() =>
                        downloadTextFile(
                          `${companySlug}_export.iif`,
                          exportedIif,
                          "text/plain;charset=utf-8"
                        )
                      }
                      className="px-3 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
                    >
                      <Download className="w-3.5 h-3.5" />
                      Save .IIF File
                    </button>
                    <button
                      type="button"
                      onClick={() => setExportedIif(null)}
                      className="px-2.5 py-1.5 rounded-lg bg-slate-800 text-xs text-slate-300 cursor-pointer"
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
          </div>
        )}

        {/* ═══════════════════ TAB 2: UNIVERSAL IMPORTER ═══════════════════ */}
        {centerTab === "IMPORT" && (
          <div className="space-y-5">
            {/* Toolbar + Password Bar */}
            <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    onClick={() => fileInputRef.current?.click()}
                    className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-xs font-bold text-slate-950 transition shadow-sm cursor-pointer"
                  >
                    <Upload className="w-3.5 h-3.5" />
                    Choose File to Import...
                  </button>
                  <button
                    type="button"
                    onClick={() => handleLoadSample("QBB_ENCRYPTED", "")}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-purple-300 border border-purple-500/30 transition cursor-pointer"
                  >
                    <Lock className="w-3.5 h-3.5 text-purple-400" />
                    Encrypted .QBB Sample
                  </button>
                  <button
                    type="button"
                    onClick={() => handleLoadSample("IIF")}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-emerald-300 border border-emerald-500/30 transition cursor-pointer"
                  >
                    <Sparkles className="w-3.5 h-3.5 text-emerald-400" />
                    Sample .IIF
                  </button>
                  <button
                    type="button"
                    onClick={() => handleLoadSample("QBO")}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-sky-300 border border-sky-500/30 transition cursor-pointer"
                  >
                    <FileCode2 className="w-3.5 h-3.5 text-sky-400" />
                    Sample .QBO
                  </button>
                </div>

                <span className="px-2 py-0.5 rounded text-[10px] font-mono bg-slate-950 border border-slate-800 text-slate-400">
                  .IIF · .QBO · .OFX · .QBJ · .QBXML · .CSV · .XLSX · .ZIP · .QBB · .JSON · .ENC
                </span>
              </div>

              {/* Password / Decryption Key Bar */}
              <div className="pt-3 border-t border-slate-800 flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-2 text-xs text-slate-300">
                  <KeyRound className="w-4 h-4 text-purple-400 shrink-0" />
                  <span className="font-semibold text-white">
                    Backup Password / Key:
                  </span>
                  <span className="text-slate-400 hidden lg:inline">
                    Used to decrypt <code className="text-purple-300">.QBB</code> backups &amp; <code className="text-purple-300">.ledger.enc</code> archives
                  </span>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <input
                    type="password"
                    value={qbbPassword}
                    onChange={(e) => setQbbPassword(e.target.value)}
                    placeholder="Enter password to unlock..."
                    className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100 font-mono w-56 focus:outline-none focus:border-purple-500"
                  />
                  <button
                    type="button"
                    onClick={() => {
                      const demoPw = "quickbooks123";
                      setQbbPassword(demoPw);
                      if (fileName && rawPayloadRef.current) {
                        void runPreview(fileName, rawPayloadRef.current, demoPw);
                      }
                    }}
                    className="px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-[11px] font-mono text-purple-300 cursor-pointer"
                  >
                    Demo Key: quickbooks123
                  </button>
                  {fileName && rawPayloadRef.current && (
                    <button
                      type="button"
                      onClick={() =>
                        void runPreview(
                          fileName,
                          rawPayloadRef.current,
                          qbbPassword
                        )
                      }
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-purple-500 hover:bg-purple-400 text-slate-950 text-xs font-bold transition cursor-pointer"
                    >
                      <Unlock className="w-3.5 h-3.5" />
                      Unlock &amp; Preview
                    </button>
                  )}
                </div>
              </div>
            </div>

            {/* Archive Commit Success Banner */}
            {archiveResult && (
              <div className="p-5 rounded-xl bg-emerald-950/40 border border-emerald-500/40 space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-2.5">
                    <CheckCircle2 className="w-5 h-5 text-emerald-400" />
                    <div>
                      <h3 className="text-sm font-bold text-white">
                        Ledger Archive Imported Successfully
                      </h3>
                      <p className="text-xs text-slate-300">
                        Imported{" "}
                        <strong className="font-mono text-emerald-400">
                          {archiveResult.imported_accounts}
                        </strong>{" "}
                        accounts,{" "}
                        <strong className="font-mono text-emerald-400">
                          {archiveResult.imported_customers}
                        </strong>{" "}
                        customers,{" "}
                        <strong className="font-mono text-emerald-400">
                          {archiveResult.imported_vendors}
                        </strong>{" "}
                        vendors,{" "}
                        <strong className="font-mono text-emerald-400">
                          {archiveResult.imported_items}
                        </strong>{" "}
                        items,{" "}
                        <strong className="font-mono text-emerald-400">
                          {archiveResult.imported_journal_entries}
                        </strong>{" "}
                        journal entries · Skipped{" "}
                        <strong className="font-mono text-amber-300">
                          {archiveResult.skipped_duplicates}
                        </strong>{" "}
                        duplicates.
                      </p>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => onNavigateTab("COA")}
                      className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-100 border border-slate-700 flex items-center gap-1.5 cursor-pointer"
                    >
                      Chart of Accounts
                      <ArrowRight className="w-3.5 h-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => onNavigateTab("REPORTS")}
                      className="px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-xs font-semibold text-slate-950 flex items-center gap-1.5 cursor-pointer"
                    >
                      Reports
                      <ArrowRight className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
                {archiveResult.warnings.length > 0 && (
                  <ul className="list-disc list-inside text-xs text-amber-300 space-y-0.5 pt-2 border-t border-emerald-500/20">
                    {archiveResult.warnings.map((w, i) => (
                      <li key={i}>{w}</li>
                    ))}
                  </ul>
                )}
              </div>
            )}

            {/* QuickBooks Commit Success Banner */}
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
                      type="button"
                      onClick={() => onNavigateTab("COA")}
                      className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-100 border border-slate-700 flex items-center gap-1.5 cursor-pointer"
                    >
                      View Chart of Accounts
                      <ArrowRight className="w-3.5 h-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => onNavigateTab("REPORTS")}
                      className="px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-xs font-semibold text-slate-950 flex items-center gap-1.5 cursor-pointer"
                    >
                      Open Financial Statements
                      <ArrowRight className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
                <div className="pt-2 border-t border-emerald-500/20 flex flex-wrap items-center gap-6 text-xs text-slate-300">
                  <span>
                    Post-Import Trial Balance Debits:{" "}
                    <strong className="font-mono text-white">
                      {formatCents(commitResult.trial_balance_total_debits_cents)}
                    </strong>
                  </span>
                  <span>
                    Post-Import Trial Balance Credits:{" "}
                    <strong className="font-mono text-white">
                      {formatCents(
                        commitResult.trial_balance_total_credits_cents
                      )}
                    </strong>
                  </span>
                  <span className="text-emerald-400 font-semibold">
                    {commitResult.is_trial_balance_verified
                      ? "✓ Trial Balance 100% Verified"
                      : "Check Trial Balance"}
                  </span>
                </div>
              </div>
            )}

            {/* Ledger Internal Archive Password Prompt */}
            {archiveMode && archiveNeedsPassword && !archivePreview && (
              <div className="p-5 rounded-xl border border-purple-500/40 bg-slate-900/70 flex flex-wrap items-center justify-between gap-4">
                <div className="flex items-center gap-3">
                  <Lock className="w-6 h-6 text-purple-400 shrink-0" />
                  <div>
                    <h3 className="text-sm font-bold text-white">
                      Encrypted Ledger Archive Locked
                    </h3>
                    <p className="text-xs text-slate-400">
                      Enter the archive password in the bar above and click{" "}
                      <strong className="text-purple-300">Unlock &amp; Preview</strong>{" "}
                      to inspect and import <code className="text-slate-200">{fileName}</code>.
                    </p>
                  </div>
                </div>
              </div>
            )}

            {/* Ledger Internal Archive Preview Card */}
            {archivePreview && (
              <div className="p-5 rounded-xl border border-emerald-500/30 bg-slate-900/70 space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-4">
                  <div className="space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <FileJson className="w-4 h-4 text-emerald-400" />
                      <h3 className="text-sm font-bold text-white">
                        {archivePreview.company_name || fileName}
                      </h3>
                      <span className="px-2 py-0.5 rounded bg-slate-800 text-[10px] font-mono text-slate-300">
                        Schema v{archivePreview.schema_version}
                      </span>
                      {archivePreview.encrypted && (
                        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-purple-500/20 text-purple-300 border border-purple-500/30 text-[10px] font-mono">
                          <Lock className="w-3 h-3" />
                          DECRYPTED
                        </span>
                      )}
                      {archivePreview.checksum_valid ? (
                        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-emerald-500/20 text-emerald-300 border border-emerald-500/30 text-[10px] font-mono">
                          <ShieldCheck className="w-3 h-3" />
                          CHECKSUM VALID
                        </span>
                      ) : (
                        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-rose-500/20 text-rose-300 border border-rose-500/30 text-[10px] font-mono">
                          <XCircle className="w-3 h-3" />
                          CHECKSUM MISMATCH
                        </span>
                      )}
                    </div>
                    <p className="text-xs text-slate-400">
                      File: <code className="text-slate-200">{fileName}</code> · Exported{" "}
                      <span className="font-mono text-slate-300">
                        {archivePreview.exported_at}
                      </span>
                    </p>
                  </div>

                  {/* Duplicate policy + Commit */}
                  <div className="flex flex-wrap items-center gap-3">
                    <div className="flex items-center gap-2 bg-slate-950 p-1 rounded-lg border border-slate-800 text-xs">
                      <label className="flex items-center gap-1.5 px-2 py-1 rounded cursor-pointer hover:bg-slate-800/70">
                        <input
                          type="radio"
                          name="archiveDupPolicy"
                          checked={duplicatePolicy === "SKIP"}
                          onChange={() => setDuplicatePolicy("SKIP")}
                          className="accent-emerald-500"
                        />
                        <span className="text-slate-200">
                          Skip Duplicates
                        </span>
                      </label>
                      <label className="flex items-center gap-1.5 px-2 py-1 rounded cursor-pointer hover:bg-slate-800/70">
                        <input
                          type="radio"
                          name="archiveDupPolicy"
                          checked={duplicatePolicy === "CREATE_NEW"}
                          onChange={() => setDuplicatePolicy("CREATE_NEW")}
                          className="accent-amber-500"
                        />
                        <span className="text-slate-200">
                          Import All as New
                        </span>
                      </label>
                    </div>
                    <button
                      type="button"
                      disabled={loading || !archivePreview.checksum_valid}
                      onClick={handleCommitArchive}
                      className="flex items-center gap-1.5 px-4 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 disabled:opacity-40 text-xs font-bold text-slate-950 transition cursor-pointer"
                    >
                      <Play className="w-3.5 h-3.5" />
                      Import Ledger Archive
                    </button>
                  </div>
                </div>

                {/* Counts Grid */}
                <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-8 gap-2.5 text-center">
                  {[
                    ["Accounts", archivePreview.accounts_count],
                    ["Customers", archivePreview.customers_count],
                    ["Vendors", archivePreview.vendors_count],
                    ["Employees", archivePreview.employees_count],
                    ["Items", archivePreview.items_count],
                    ["Journal Entries", archivePreview.journal_entries_count],
                    ["Invoices", archivePreview.invoices_count],
                    ["Bills", archivePreview.bills_count],
                  ].map(([label, count]) => (
                    <div
                      key={String(label)}
                      className="p-2.5 rounded-lg bg-slate-950 border border-slate-800"
                    >
                      <div className="text-[10px] uppercase tracking-wider text-slate-400">
                        {label}
                      </div>
                      <div className="text-base font-mono font-bold text-white mt-0.5">
                        {count}
                      </div>
                    </div>
                  ))}
                </div>

                {archivePreview.warnings.length > 0 && (
                  <div className="p-3 rounded-lg bg-amber-950/40 border border-amber-500/30 space-y-1 text-xs text-amber-200">
                    <div className="font-bold text-amber-300 flex items-center gap-1.5">
                      <AlertTriangle className="w-3.5 h-3.5" />
                      Archive Warnings
                    </div>
                    <ul className="list-disc list-inside space-y-0.5">
                      {archivePreview.warnings.map((w, i) => (
                        <li key={i}>{w}</li>
                      ))}
                    </ul>
                  </div>
                )}
              </div>
            )}

            {/* Interactive CSV Column Mapper */}
            {csvInspection && csvMapping && showCsvMapper && (
              <div className="p-5 rounded-xl border border-sky-500/30 bg-slate-900/70 space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex flex-wrap items-center gap-2.5">
                    <SlidersHorizontal className="w-4 h-4 text-sky-400" />
                    <h3 className="text-sm font-bold text-white">
                      Interactive CSV Column Mapper
                    </h3>
                    <span className="px-2 py-0.5 rounded bg-sky-500/15 text-sky-300 border border-sky-500/30 text-[10px] font-mono">
                      Preset: {csvMapping.preset_name || csvInspection.suggested_preset}
                    </span>
                  </div>
                  <div className="flex flex-wrap items-center gap-3 text-xs">
                    <label className="flex items-center gap-1.5 text-slate-300">
                      <span>Delimiter:</span>
                      <select
                        value={csvMapping.delimiter}
                        onChange={(e) =>
                          setCsvMapping({
                            ...csvMapping,
                            delimiter: e.target.value,
                          })
                        }
                        className="px-2 py-1 rounded bg-slate-950 border border-slate-700 text-xs text-slate-100 font-mono"
                      >
                        <option value=",">Comma (,)</option>
                        <option value=";">Semicolon (;)</option>
                        <option value={"\t"}>Tab (\t)</option>
                        <option value="|">Pipe (|)</option>
                      </select>
                    </label>
                    <label className="flex items-center gap-1.5 text-slate-300 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={csvMapping.has_header}
                        onChange={(e) =>
                          setCsvMapping({
                            ...csvMapping,
                            has_header: e.target.checked,
                          })
                        }
                        className="accent-sky-500"
                      />
                      <span>Header Row</span>
                    </label>
                    <button
                      type="button"
                      onClick={() => setShowCsvMapper(false)}
                      className="text-slate-400 hover:text-white cursor-pointer"
                    >
                      Hide
                    </button>
                  </div>
                </div>

                {/* Column Dropdowns */}
                <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-3">
                  {CSV_FIELD_DEFS.map(({ key, label }) => (
                    <label key={key} className="block space-y-1 text-xs">
                      <span className="text-[11px] font-medium text-slate-300">
                        {label}
                      </span>
                      <select
                        value={csvMapping[key] === null ? "" : String(csvMapping[key])}
                        onChange={(e) => updateCsvMappingCol(key, e.target.value)}
                        className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100 focus:outline-none focus:border-sky-500"
                      >
                        <option value="">— Unmapped —</option>
                        {csvInspection.headers.map((h, idx) => (
                          <option key={idx} value={String(idx)}>
                            Col {idx + 1}: {h || `(empty ${idx + 1})`}
                          </option>
                        ))}
                      </select>
                    </label>
                  ))}
                </div>

                {/* Sample Rows Preview */}
                {csvInspection.sample_rows.length > 0 && (
                  <div className="overflow-x-auto rounded-lg border border-slate-800 bg-slate-950">
                    <table className="w-full text-[11px] text-left">
                      <thead className="bg-slate-900 text-slate-400 border-b border-slate-800">
                        <tr>
                          {csvInspection.headers.map((h, idx) => (
                            <th
                              key={idx}
                              className="py-1.5 px-2.5 font-mono whitespace-nowrap"
                            >
                              {h || `Col ${idx + 1}`}
                            </th>
                          ))}
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-800/60">
                        {csvInspection.sample_rows.map((row, rIdx) => (
                          <tr key={rIdx}>
                            {csvInspection.headers.map((_, cIdx) => (
                              <td
                                key={cIdx}
                                className="py-1.5 px-2.5 text-slate-300 whitespace-nowrap max-w-48 truncate"
                              >
                                {row[cIdx] ?? ""}
                              </td>
                            ))}
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}

                <div className="flex justify-end">
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleApplyCsvMapping}
                    className="flex items-center gap-1.5 px-4 py-2 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 text-xs font-bold transition cursor-pointer disabled:opacity-50"
                  >
                    <Check className="w-3.5 h-3.5" />
                    Apply Mapping &amp; Preview
                  </button>
                </div>
              </div>
            )}

            {csvInspection && !showCsvMapper && (
              <div className="flex justify-end">
                <button
                  type="button"
                  onClick={() => setShowCsvMapper(true)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-sky-300 border border-sky-500/30 text-xs font-medium cursor-pointer"
                >
                  <SlidersHorizontal className="w-3.5 h-3.5" />
                  Edit CSV Column Mapping
                </button>
              </div>
            )}

            {/* Empty State / Format Guide */}
            {!preview && !archivePreview && !archiveNeedsPassword && !loading && (
              <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
                <div className="lg:col-span-2 p-6 rounded-xl border border-dashed border-slate-700 bg-slate-900/30 flex flex-col items-center justify-center text-center space-y-3">
                  <div className="w-12 h-12 rounded-2xl bg-emerald-500/10 border border-emerald-500/30 flex items-center justify-center text-emerald-400">
                    <Upload className="w-6 h-6" />
                  </div>
                  <div>
                    <h3 className="text-sm font-semibold text-white">
                      Select a QuickBooks or Ledger Archive File
                    </h3>
                    <p className="text-xs text-slate-400 max-w-lg mt-1">
                      Import <code className="text-emerald-400">.IIF</code>,{" "}
                      <code className="text-sky-400">.QBO / .OFX / .QFX</code>,{" "}
                      <code className="text-amber-400">.QBJ / .QBXML</code>,{" "}
                      <code className="text-sky-300">.XLSX / .ZIP / .CSV</code> (with interactive column mapper),{" "}
                      <code className="text-purple-400">.QBB / .QBW</code>, or Ledger internal{" "}
                      <code className="text-emerald-300">.ledger.json / .ledger.enc</code> archives.
                    </p>
                  </div>
                  <div className="flex flex-wrap items-center justify-center gap-2.5 pt-2">
                    <button
                      type="button"
                      onClick={() => fileInputRef.current?.click()}
                      className="px-3.5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-xs font-bold text-slate-950 flex items-center gap-1.5 transition cursor-pointer"
                    >
                      <Upload className="w-3.5 h-3.5" />
                      Browse Files...
                    </button>
                    <button
                      type="button"
                      onClick={() => handleLoadSample("IIF")}
                      className="px-3.5 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-emerald-300 border border-emerald-500/30 flex items-center gap-1.5 transition cursor-pointer"
                    >
                      <Sparkles className="w-3.5 h-3.5" />
                      Try Sample .IIF
                    </button>
                    <button
                      type="button"
                      onClick={() => handleLoadSample("QBO")}
                      className="px-3.5 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 flex items-center gap-1.5 transition cursor-pointer"
                    >
                      <FileCode2 className="w-3.5 h-3.5 text-sky-400" />
                      Try Sample .QBO
                    </button>
                  </div>
                </div>

                <div className="p-5 rounded-xl border border-slate-800 bg-slate-900/50 space-y-3">
                  <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                    Supported Import Formats
                  </h3>
                  <ul className="space-y-2 text-xs text-slate-300">
                    <li className="flex items-start gap-2">
                      <span className="font-mono text-emerald-400 font-bold shrink-0">
                        .IIF / .QBJ
                      </span>
                      <span>
                        QB Desktop lists, classes, items, adjusting entries &amp; multi-split journals.
                      </span>
                    </li>
                    <li className="flex items-start gap-2">
                      <span className="font-mono text-emerald-300 font-bold shrink-0">
                        .QBXML
                      </span>
                      <span>
                        Full QBXML 13.0 `*Ret` and `*Add` payloads including Invoices, Bills &amp; Checks.
                      </span>
                    </li>
                    <li className="flex items-start gap-2">
                      <span className="font-mono text-sky-400 font-bold shrink-0">
                        .XLSX / .ZIP
                      </span>
                      <span>
                        Multi-sheet Excel workbooks &amp; QBO 7-CSV Migration ZIP packs.
                      </span>
                    </li>
                    <li className="flex items-start gap-2">
                      <span className="font-mono text-amber-400 font-bold shrink-0">
                        .CSV
                      </span>
                      <span>
                        Interactive column mapping with auto-delimiter &amp; preset detection.
                      </span>
                    </li>
                    <li className="flex items-start gap-2">
                      <span className="font-mono text-purple-400 font-bold shrink-0">
                        .QBB / .ENC
                      </span>
                      <span>
                        AES-256-CTR encrypted QuickBooks backups &amp; Ledger `.ledger.enc` / `.ledger.json` archives.
                      </span>
                    </li>
                  </ul>
                </div>
              </div>
            )}

            {/* QuickBooks Staged Preview Panel */}
            {preview && (
              <div className="space-y-5">
                {/* Warnings */}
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

                {/* Duplicate Detection Warning Banner */}
                {duplicateReport && duplicateReport.duplicate_count > 0 && (
                  <div className="p-4 rounded-xl bg-amber-950/50 border border-amber-500/40 space-y-2.5">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2 text-xs font-bold text-amber-300">
                        <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />
                        <span>
                          {duplicateReport.duplicate_count} of{" "}
                          {duplicateReport.total_staged} staged transactions match existing ledger entries
                        </span>
                      </div>
                      {duplicateReport.matches.length > 5 && (
                        <button
                          type="button"
                          onClick={() => setShowAllDuplicates((v) => !v)}
                          className="text-[11px] font-medium text-amber-200 underline cursor-pointer"
                        >
                          {showAllDuplicates
                            ? "Show less"
                            : `Show all ${duplicateReport.matches.length} matches`}
                        </button>
                      )}
                    </div>
                    <div className="grid grid-cols-1 md:grid-cols-2 gap-1.5 text-[11px]">
                      {(showAllDuplicates
                        ? duplicateReport.matches
                        : duplicateReport.matches.slice(0, 5)
                      ).map((m, i) => (
                        <div
                          key={i}
                          className="px-2.5 py-1.5 rounded-lg bg-slate-950/70 border border-amber-500/20 flex items-center justify-between gap-2"
                        >
                          <span className="font-mono text-amber-200 truncate">
                            {m.entry_date} · {m.doc_number || `#${m.staged_index + 1}`}
                          </span>
                          <span className="font-mono text-slate-200 shrink-0">
                            {formatCents(m.amount_cents)}
                          </span>
                          <span className="text-slate-400 truncate max-w-44">
                            {m.reason}
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                {duplicateReport && duplicateReport.duplicate_count === 0 && (
                  <div className="px-4 py-2 rounded-xl bg-emerald-950/30 border border-emerald-500/25 text-xs text-emerald-300 flex items-center gap-2">
                    <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                    <span>
                      Duplicate check passed: 0 duplicates found across{" "}
                      {duplicateReport.total_staged} staged transactions.
                    </span>
                  </div>
                )}

                {/* Summary Metrics & Commit Bar */}
                <div className="p-5 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-col gap-4">
                  <div className="flex flex-wrap items-center justify-between gap-4">
                    <div className="flex flex-wrap items-center gap-6">
                      <div>
                        <div className="text-[10px] uppercase tracking-wider text-slate-400">
                          Staged File
                        </div>
                        <div className="text-sm font-mono font-bold text-white flex flex-wrap items-center gap-2 mt-0.5">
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
                          {preview.accounts.length} Accts ·{" "}
                          {preview.entities.length} Entities
                        </div>
                      </div>

                      <div>
                        <div className="text-[10px] uppercase tracking-wider text-slate-400">
                          Staged Debits / Credits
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
                            preview.is_balanced
                              ? "text-emerald-400"
                              : "text-rose-400"
                          }`}
                        >
                          {formatCents(preview.trial_balance_discrepancy_cents)}{" "}
                          {preview.is_balanced ? "✓ BALANCED" : "⚠ UNBALANCED"}
                        </div>
                      </div>
                    </div>
                  </div>

                  {/* Commit Mode, Duplicate Policy & Commit Button */}
                  <div className="flex flex-wrap items-center justify-between gap-3 pt-3 border-t border-slate-800">
                    <div className="flex flex-wrap items-center gap-3">
                      <div className="flex items-center gap-1 bg-slate-950 p-1 rounded-lg border border-slate-800">
                        <button
                          type="button"
                          onClick={() => setCreateNewCompany(false)}
                          className={`px-2.5 py-1 rounded text-xs font-medium transition cursor-pointer ${
                            !createNewCompany
                              ? "bg-emerald-500 text-slate-950 font-semibold"
                              : "text-slate-400 hover:text-white"
                          }`}
                        >
                          Merge into Current
                        </button>
                        <button
                          type="button"
                          onClick={() => setCreateNewCompany(true)}
                          className={`px-2.5 py-1 rounded text-xs font-medium transition cursor-pointer ${
                            createNewCompany
                              ? "bg-emerald-500 text-slate-950 font-semibold"
                              : "text-slate-400 hover:text-white"
                          }`}
                        >
                          Replace as New Company
                        </button>
                      </div>

                      {!createNewCompany ? (
                        <div className="flex items-center gap-2 bg-slate-950 px-2.5 py-1 rounded-lg border border-slate-800 text-xs">
                          <label className="flex items-center gap-1.5 cursor-pointer">
                            <input
                              type="radio"
                              name="qbDupPolicy"
                              checked={duplicatePolicy === "SKIP"}
                              onChange={() => setDuplicatePolicy("SKIP")}
                              className="accent-emerald-500"
                            />
                            <span className="text-slate-200">
                              Skip Duplicates (Recommended)
                            </span>
                          </label>
                          <label className="flex items-center gap-1.5 cursor-pointer ml-2">
                            <input
                              type="radio"
                              name="qbDupPolicy"
                              checked={duplicatePolicy === "CREATE_NEW"}
                              onChange={() => setDuplicatePolicy("CREATE_NEW")}
                              className="accent-amber-500"
                            />
                            <span className="text-slate-200">
                              Import All as New
                            </span>
                          </label>
                        </div>
                      ) : (
                        <input
                          type="text"
                          value={newCompanyName}
                          onChange={(e) => setNewCompanyName(e.target.value)}
                          placeholder="New Company Name..."
                          className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white focus:outline-none focus:border-emerald-500"
                        />
                      )}
                    </div>

                    <button
                      type="button"
                      disabled={
                        loading ||
                        !preview.is_balanced ||
                        (preview.accounts.length === 0 &&
                          preview.transactions.length === 0 &&
                          preview.entities.length === 0)
                      }
                      onClick={handleCommit}
                      className="flex items-center gap-1.5 px-4 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 disabled:opacity-40 text-xs font-bold text-slate-950 transition shadow cursor-pointer"
                    >
                      <Play className="w-3.5 h-3.5" />
                      Commit Import
                    </button>
                  </div>
                </div>

                {/* Sub-navigation Tabs */}
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 pb-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <button
                      type="button"
                      onClick={() => setActiveSubTab("TRANSACTIONS")}
                      className={`px-3 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition cursor-pointer ${
                        activeSubTab === "TRANSACTIONS"
                          ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                          : "text-slate-400 hover:text-white"
                      }`}
                    >
                      <FileSpreadsheet className="w-3.5 h-3.5" />
                      Staged Transactions ({preview.transactions.length})
                    </button>
                    <button
                      type="button"
                      onClick={() => setActiveSubTab("ACCOUNTS")}
                      className={`px-3 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition cursor-pointer ${
                        activeSubTab === "ACCOUNTS"
                          ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                          : "text-slate-400 hover:text-white"
                      }`}
                    >
                      <FolderKanban className="w-3.5 h-3.5" />
                      Staged Chart of Accounts ({preview.accounts.length})
                    </button>
                    <button
                      type="button"
                      onClick={() => setActiveSubTab("ENTITIES")}
                      className={`px-3 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition cursor-pointer ${
                        activeSubTab === "ENTITIES"
                          ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                          : "text-slate-400 hover:text-white"
                      }`}
                    >
                      <Users className="w-3.5 h-3.5" />
                      Customers, Vendors, Items &amp; Classes ({preview.entities.length})
                    </button>
                    <button
                      type="button"
                      onClick={() => setActiveSubTab("RAW")}
                      className={`px-3 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition cursor-pointer ${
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

                {/* Sub-tab 1: Staged Transactions */}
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
                            <div className="flex flex-wrap items-center gap-2.5">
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
                                <span className="text-emerald-400">
                                  ✓ Balanced
                                </span>
                              ) : (
                                <span className="text-rose-400">
                                  ⚠ Unbalanced
                                </span>
                              )}
                            </div>
                          </div>

                          <table className="w-full text-xs text-left">
                            <thead className="text-[10px] uppercase text-slate-400 border-b border-slate-800/70 bg-slate-950/40">
                              <tr>
                                <th className="py-1.5 px-4">Account</th>
                                <th className="py-1.5 px-4">Split Memo</th>
                                <th className="py-1.5 px-4">
                                  Name (Customer/Vendor)
                                </th>
                                <th className="py-1.5 px-4">Class</th>
                                <th className="py-1.5 px-4 text-right">Debit</th>
                                <th className="py-1.5 px-4 text-right">
                                  Credit
                                </th>
                              </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-800/50">
                              {trns.lines.map((line, lIdx) => (
                                <tr
                                  key={lIdx}
                                  className="hover:bg-slate-800/30"
                                >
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

                {/* Sub-tab 2: Staged Accounts */}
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

                {/* Sub-tab 3: Staged Entities */}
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
                              (ent.details &&
                                ent.details.toLowerCase().includes(q))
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

                {/* Sub-tab 4: Raw File Inspector */}
                {activeSubTab === "RAW" && (
                  <pre className="p-4 rounded-xl bg-slate-900 border border-slate-800 text-xs font-mono text-slate-300 overflow-x-auto max-h-96">
                    {rawContent}
                  </pre>
                )}
              </div>
            )}
          </div>
        )}

        {/* ═══════════════════ TAB 3: QBO DIRECT API SYNC ═══════════════════ */}
        {centerTab === "QBO_API" && (
          <div className="space-y-5">
            {/* Connection Summary Banner */}
            <div className="p-4 rounded-xl border border-slate-800 bg-slate-900/70 flex flex-wrap items-center justify-between gap-4">
              <div className="flex flex-wrap items-center gap-3">
                <Cloud className="w-5 h-5 text-sky-400" />
                <div>
                  <h2 className="text-sm font-bold text-white">
                    QuickBooks Online Direct REST API (OAuth 2.0)
                  </h2>
                  <p className="text-xs text-slate-400">
                    Two-way sync for Chart of Accounts, Customers, Vendors, Items, and Journal Entries
                  </p>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2 text-[11px] font-mono">
                <span className="px-2 py-0.5 rounded bg-slate-800 text-sky-300 border border-slate-700 uppercase">
                  {qboConfig?.environment || qboEnv}
                </span>
                <span
                  className={`px-2 py-0.5 rounded border ${
                    qboConfig?.has_credentials
                      ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                      : "bg-slate-800 text-slate-400 border-slate-700"
                  }`}
                >
                  {qboConfig?.has_credentials
                    ? "Credentials Saved"
                    : "No Credentials"}
                </span>
                <span
                  className={`px-2 py-0.5 rounded border ${
                    qboConfig?.has_tokens
                      ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                      : "bg-slate-800 text-slate-400 border-slate-700"
                  }`}
                >
                  {qboConfig?.has_tokens ? "OAuth Tokens Ready" : "No Tokens"}
                </span>
                <span className="text-slate-400">
                  Last sync:{" "}
                  <strong className="text-slate-200">
                    {qboConfig?.last_sync_at || "Never"}
                  </strong>
                </span>
              </div>
            </div>

            {/* Credentials Form */}
            <div className="p-5 rounded-xl border border-slate-800 bg-slate-900/70 space-y-4">
              <h3 className="text-xs font-bold uppercase tracking-wider text-sky-400">
                API Credentials &amp; OAuth Tokens
              </h3>

              <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4 text-xs">
                <label className="block space-y-1">
                  <span className="text-slate-300 font-medium">Environment</span>
                  <select
                    value={qboEnv}
                    onChange={(e) => setQboEnv(e.target.value)}
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-slate-100 focus:outline-none focus:border-sky-500"
                  >
                    <option value="sandbox">sandbox</option>
                    <option value="production">production</option>
                  </select>
                </label>

                <label className="block space-y-1">
                  <span className="text-slate-300 font-medium">Realm ID (Company ID)</span>
                  <input
                    type="text"
                    value={qboRealmId}
                    onChange={(e) => setQboRealmId(e.target.value)}
                    placeholder="e.g. 9130357999999999"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-slate-100 font-mono focus:outline-none focus:border-sky-500"
                  />
                </label>

                <label className="block space-y-1">
                  <span className="text-slate-300 font-medium">Client ID</span>
                  <input
                    type="text"
                    value={qboClientId}
                    onChange={(e) => setQboClientId(e.target.value)}
                    placeholder="Intuit App Client ID"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-slate-100 font-mono focus:outline-none focus:border-sky-500"
                  />
                </label>

                <label className="block space-y-1">
                  <span className="text-slate-300 font-medium">
                    Client Secret{" "}
                    <span className="text-slate-500 font-normal">
                      (blank preserves saved)
                    </span>
                  </span>
                  <input
                    type="password"
                    value={qboClientSecret}
                    onChange={(e) => setQboClientSecret(e.target.value)}
                    placeholder={
                      qboConfig?.client_secret_masked || "Enter client secret..."
                    }
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-slate-100 font-mono focus:outline-none focus:border-sky-500"
                  />
                </label>

                <label className="block space-y-1">
                  <span className="text-slate-300 font-medium">
                    Access Token{" "}
                    <span className="text-slate-500 font-normal">
                      (blank preserves saved)
                    </span>
                  </span>
                  <input
                    type="password"
                    value={qboAccessToken}
                    onChange={(e) => setQboAccessToken(e.target.value)}
                    placeholder={
                      qboConfig?.access_token_masked || "Enter access token..."
                    }
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-slate-100 font-mono focus:outline-none focus:border-sky-500"
                  />
                </label>

                <label className="block space-y-1">
                  <span className="text-slate-300 font-medium">
                    Refresh Token{" "}
                    <span className="text-slate-500 font-normal">
                      (blank preserves saved)
                    </span>
                  </span>
                  <input
                    type="password"
                    value={qboRefreshToken}
                    onChange={(e) => setQboRefreshToken(e.target.value)}
                    placeholder={
                      qboConfig?.refresh_token_masked || "Enter refresh token..."
                    }
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-slate-100 font-mono focus:outline-none focus:border-sky-500"
                  />
                </label>
              </div>

              {qboConfig?.token_expires_at && (
                <div className="text-[11px] font-mono text-slate-400">
                  Access Token Expires At:{" "}
                  <span className="text-slate-200">
                    {qboConfig.token_expires_at}
                  </span>
                </div>
              )}

              {/* OAuth Helper Inputs */}
              <div className="pt-3 border-t border-slate-800 grid grid-cols-1 md:grid-cols-2 gap-4 text-xs">
                <label className="block space-y-1">
                  <span className="text-slate-300 font-medium">
                    OAuth Redirect URI
                  </span>
                  <input
                    type="text"
                    value={qboRedirectUri}
                    onChange={(e) => setQboRedirectUri(e.target.value)}
                    className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-slate-100 font-mono focus:outline-none focus:border-sky-500"
                  />
                </label>
                <label className="block space-y-1">
                  <span className="text-slate-300 font-medium">
                    OAuth State Token
                  </span>
                  <input
                    type="text"
                    value={qboStateToken}
                    onChange={(e) => setQboStateToken(e.target.value)}
                    className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-slate-100 font-mono focus:outline-none focus:border-sky-500"
                  />
                </label>
              </div>

              {/* Action Buttons */}
              <div className="flex flex-wrap items-center justify-between gap-3 pt-2">
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleSaveQboConfig}
                    className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold transition cursor-pointer disabled:opacity-50"
                  >
                    <Check className="w-3.5 h-3.5" />
                    Save Credentials
                  </button>
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleGenerateOauthUrl}
                    className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-sky-300 border border-sky-500/30 text-xs font-semibold transition cursor-pointer disabled:opacity-50"
                  >
                    <ExternalLink className="w-3.5 h-3.5" />
                    Generate OAuth URL
                  </button>
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handleRefreshQboToken}
                    className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-amber-300 border border-amber-500/30 text-xs font-semibold transition cursor-pointer disabled:opacity-50"
                  >
                    <RefreshCw className="w-3.5 h-3.5" />
                    Refresh Token
                  </button>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handlePullFromQbo}
                    className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 text-xs font-bold transition cursor-pointer disabled:opacity-50"
                  >
                    <ArrowDownToLine className="w-3.5 h-3.5" />
                    Pull from QBO
                  </button>
                  <button
                    type="button"
                    disabled={loading}
                    onClick={handlePushToQbo}
                    className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 text-xs font-bold transition cursor-pointer disabled:opacity-50"
                    title={
                      dateFrom || dateTo
                        ? `Push date range: ${dateFrom || "start"} to ${dateTo || "end"}`
                        : "Push all dates"
                    }
                  >
                    <ArrowUpFromLine className="w-3.5 h-3.5" />
                    Push to QBO
                    {(dateFrom || dateTo) && (
                      <span className="font-mono text-[10px] opacity-80">
                        ({dateFrom || "…"}→{dateTo || "…"})
                      </span>
                    )}
                  </button>
                </div>
              </div>

              {/* Generated OAuth URL Drawer */}
              {qboAuthUrl && (
                <div className="p-3 rounded-lg bg-slate-950 border border-sky-500/30 space-y-2">
                  <div className="text-[11px] font-semibold text-sky-300">
                    Intuit OAuth 2.0 Authorization URL
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <input
                      type="text"
                      readOnly
                      value={qboAuthUrl}
                      className="flex-1 min-w-64 px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-[11px] font-mono text-slate-200"
                    />
                    <button
                      type="button"
                      onClick={handleCopyOauthUrl}
                      className="flex items-center gap-1 px-2.5 py-1.5 rounded bg-slate-800 hover:bg-slate-700 text-xs text-slate-200 border border-slate-700 cursor-pointer"
                    >
                      {qboAuthCopied ? (
                        <Check className="w-3.5 h-3.5 text-emerald-400" />
                      ) : (
                        <Copy className="w-3.5 h-3.5" />
                      )}
                      {qboAuthCopied ? "Copied" : "Copy"}
                    </button>
                    <button
                      type="button"
                      onClick={handleOpenOauthUrl}
                      className="flex items-center gap-1 px-2.5 py-1.5 rounded bg-sky-500 hover:bg-sky-400 text-xs font-semibold text-slate-950 cursor-pointer"
                    >
                      <ExternalLink className="w-3.5 h-3.5" />
                      Open Browser
                    </button>
                  </div>
                </div>
              )}
            </div>

            {/* QBO Sync Result Card */}
            {qboSyncResult && (
              <div className="p-5 rounded-xl border border-emerald-500/40 bg-emerald-950/30 space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <CheckCircle2 className="w-5 h-5 text-emerald-400" />
                    <h3 className="text-sm font-bold text-white">
                      QBO Sync Completed
                    </h3>
                    <span className="px-2 py-0.5 rounded bg-emerald-500/20 text-emerald-300 border border-emerald-500/30 text-[10px] font-mono uppercase">
                      {qboSyncResult.direction}
                    </span>
                  </div>
                  <span className="text-xs font-mono text-slate-300">
                    Synced at: {qboSyncResult.synced_at}
                  </span>
                </div>

                <div className="grid grid-cols-2 sm:grid-cols-5 gap-3 text-center">
                  {[
                    ["Accounts", qboSyncResult.accounts_synced],
                    ["Customers", qboSyncResult.customers_synced],
                    ["Vendors", qboSyncResult.vendors_synced],
                    ["Items", qboSyncResult.items_synced],
                    ["Journal Entries", qboSyncResult.journal_entries_synced],
                  ].map(([label, count]) => (
                    <div
                      key={String(label)}
                      className="p-3 rounded-lg bg-slate-950 border border-slate-800"
                    >
                      <div className="text-[10px] uppercase tracking-wider text-slate-400">
                        {label}
                      </div>
                      <div className="text-lg font-mono font-bold text-emerald-400 mt-0.5">
                        {count}
                      </div>
                    </div>
                  ))}
                </div>

                {qboSyncResult.warnings.length > 0 && (
                  <div className="p-3 rounded-lg bg-amber-950/40 border border-amber-500/30 space-y-1 text-xs text-amber-200">
                    <div className="font-bold text-amber-300 flex items-center gap-1.5">
                      <AlertTriangle className="w-3.5 h-3.5" />
                      Sync Warnings ({qboSyncResult.warnings.length})
                    </div>
                    <ul className="list-disc list-inside space-y-0.5">
                      {qboSyncResult.warnings.map((w, i) => (
                        <li key={i}>{w}</li>
                      ))}
                    </ul>
                  </div>
                )}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
};
