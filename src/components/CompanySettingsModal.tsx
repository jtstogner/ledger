import React, { useEffect, useState } from "react";
import {
  Building2,
  Download,
  FolderInput,
  HardDrive,
  Lock,
  Mail,
  RefreshCw,
  Search,
  ShieldCheck,
  Sparkles,
  RotateCcw,
  Upload,
  X,
} from "lucide-react";
import {
  AppStoragePreferences,
  AppUpdateStatus,
  AuditLogEntry,
  ChartTemplate,
  CompanyMetadata,
  EmailSettings,
  InitCompanyInput,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { ThemedSelect } from "./ThemedSelect";
import { QuickBooksImportView } from "./QuickBooksImportView";

export type SettingsTab =
  | "SETTINGS"
  | "QB_IMPORT_EXPORT"
  | "EMAIL_UPDATES"
  | "NEW_COMPANY"
  | "AUDIT";

interface Props {
  company: CompanyMetadata;
  dbPath: string;
  initialTab?: SettingsTab;
  onClose: () => void;
  onReinitializeCompany: (input: InitCompanyInput) => Promise<void>;
  onUpdateClosingDate: (closingDate: string | null) => Promise<void>;
  onSeedSampleTransactions: () => Promise<void>;
  onImportCommitted: () => Promise<void>;
  onNavigateAfterImport: (
    tab: "COA" | "JOURNAL" | "REGISTER" | "REPORTS" | "HOME" | "QB_IMPORT"
  ) => void;
  onOpenUpdateModal?: () => void;
  onStorageChanged?: () => Promise<void>;
}

export const CompanySettingsModal: React.FC<Props> = ({
  company,
  dbPath,
  initialTab = "SETTINGS",
  onClose,
  onReinitializeCompany,
  onUpdateClosingDate,
  onSeedSampleTransactions,
  onImportCommitted,
  onNavigateAfterImport,
  onOpenUpdateModal,
  onStorageChanged,
}) => {
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  useEffect(() => {
    setTab(initialTab);
  }, [initialTab]);
  const [closingDate, setClosingDate] = useState(company.closing_date ?? "");
  const [auditLogs, setAuditLogs] = useState<AuditLogEntry[]>([]);
  const [auditSearch, setAuditSearch] = useState("");

  // New company form
  const [name, setName] = useState(company.name);
  const [legalName, setLegalName] = useState(company.legal_name);
  const [currencyCode, setCurrencyCode] = useState(company.currency_code);
  const [fyMonth, setFyMonth] = useState(company.fiscal_year_start_month);
  const [template, setTemplate] = useState<ChartTemplate>("ServiceBusiness");
  const [seedSamples, setSeedSamples] = useState(false);
  const [saving, setSaving] = useState(false);
  const [emailSettings, setEmailSettings] = useState<EmailSettings | null>(null);
  const [emailSavedBanner, setEmailSavedBanner] = useState<string | null>(null);
  const [updateCheck, setUpdateCheck] = useState<AppUpdateStatus | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [autoPromptUpdates, setAutoPromptUpdates] = useState<boolean>(
    () => localStorage.getItem("ledger_auto_prompt_updates") !== "false"
  );
  const [storagePrefs, setStoragePrefs] =
    useState<AppStoragePreferences | null>(null);
  const [moveDestDir, setMoveDestDir] = useState("");
  const [defaultDirInput, setDefaultDirInput] = useState("");
  const [moveExistingOnDirChange, setMoveExistingOnDirChange] = useState(true);
  const [storageMessage, setStorageMessage] = useState<string | null>(null);
  const [storageError, setStorageError] = useState<string | null>(null);

  useEffect(() => {
    if (tab === "SETTINGS") {
      ledgerApi
        .getStoragePreferences()
        .then((prefs) => {
          setStoragePrefs(prefs);
          setDefaultDirInput(prefs.companies_dir);
          setMoveDestDir((prev) => prev || prefs.companies_dir);
        })
        .catch(() => {});
    }
    if (tab === "AUDIT") {
      ledgerApi.listAuditLogs(100).then(setAuditLogs);
    }
    if (tab === "EMAIL_UPDATES") {
      ledgerApi.getEmailSettings().then(setEmailSettings).catch(() => {});
    }
  }, [tab]);

  const handleSaveEmailDefaults = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!emailSettings) return;
    setSaving(true);
    try {
      const saved = await ledgerApi.saveEmailSettings(emailSettings);
      setEmailSettings(saved);
      setEmailSavedBanner("Email sender defaults & reminder templates saved.");
    } finally {
      setSaving(false);
    }
  };

  const handleCheckUpdates = async () => {
    setCheckingUpdate(true);
    try {
      const res = await ledgerApi.checkForAppUpdates();
      setUpdateCheck(res);
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleSaveClosingDate = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      await onUpdateClosingDate(closingDate.trim() || null);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  const handleBrowseDir = async (
    initial: string | undefined,
    title: string,
    onPicked: (dir: string) => void
  ) => {
    setStorageError(null);
    try {
      const chosen = await ledgerApi.pickDirectory(initial, title);
      if (chosen) onPicked(chosen);
    } catch (err: unknown) {
      setStorageError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleMoveActiveLedger = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!moveDestDir.trim()) {
      setStorageError("Enter a destination folder path first.");
      return;
    }
    setSaving(true);
    setStorageError(null);
    setStorageMessage(null);
    try {
      const res = await ledgerApi.moveCompanyFile(dbPath, moveDestDir.trim());
      setStorageMessage(res.message);
      const updated = await ledgerApi.getStoragePreferences().catch(() => null);
      if (updated) setStoragePrefs(updated);
      if (onStorageChanged) await onStorageChanged();
    } catch (err: unknown) {
      setStorageError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleSaveDefaultFolder = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!defaultDirInput.trim()) {
      setStorageError("Enter a default ledger folder path first.");
      return;
    }
    setSaving(true);
    setStorageError(null);
    setStorageMessage(null);
    try {
      const updated = await ledgerApi.setDefaultCompaniesDir(
        defaultDirInput.trim(),
        moveExistingOnDirChange
      );
      setStoragePrefs(updated);
      setDefaultDirInput(updated.companies_dir);
      setStorageMessage(
        `Default ledger folder updated to ${updated.companies_dir}`
      );
      if (onStorageChanged) await onStorageChanged();
    } catch (err: unknown) {
      setStorageError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleInitCompany = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      await onReinitializeCompany({
        name,
        legal_name: legalName,
        currency_code: currencyCode,
        fiscal_year_start_month: fyMonth,
        template,
        seed_sample_data: seedSamples,
      });
      onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-slate-950/80 backdrop-blur-xs flex items-center justify-center p-4">
      <div
        className={`bg-slate-900 border border-slate-800 rounded-2xl w-full p-6 shadow-2xl flex flex-col max-h-[90vh] transition-all ${
          tab === "QB_IMPORT_EXPORT" ? "max-w-5xl" : "max-w-2xl"
        }`}
      >
        <div className="flex items-center justify-between border-b border-slate-800 pb-4 shrink-0">
          <div className="flex items-center gap-2.5">
            <Building2 className="w-5 h-5 text-emerald-400" />
            <div>
              <h3 className="text-lg font-semibold text-slate-100">
                Settings, Company File &amp; QuickBooks Import/Export
              </h3>
              <p className="text-xs font-mono text-slate-400">{dbPath}</p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="text-slate-400 hover:text-slate-200 text-sm cursor-pointer"
          >
            ✕
          </button>
        </div>

        {/* Tabs */}
        <div className="flex flex-wrap items-center gap-2 mt-4 border-b border-slate-800 pb-3 shrink-0">
          <button
            onClick={() => setTab("SETTINGS")}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
              tab === "SETTINGS"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            Period Lock &amp; Sample Data
          </button>
          <button
            onClick={() => setTab("QB_IMPORT_EXPORT")}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
              tab === "QB_IMPORT_EXPORT"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            <Upload className="w-3.5 h-3.5" />
            QuickBooks Import / Export (.IIF / .QBB / .QBO)
          </button>
          <button
            onClick={() => setTab("NEW_COMPANY")}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
              tab === "NEW_COMPANY"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            Initialize / Reset Company
          </button>
          <button
            onClick={() => setTab("EMAIL_UPDATES")}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
              tab === "EMAIL_UPDATES"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            <Mail className="w-3.5 h-3.5" />
            Email &amp; Updates
          </button>
          <button
            onClick={() => setTab("AUDIT")}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
              tab === "AUDIT"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            Audit Trail Log
          </button>
        </div>

        <div className="overflow-y-auto flex-1 min-h-0">

        {tab === "SETTINGS" && (
          <div className="mt-4 space-y-5">
            <form
              onSubmit={handleSaveClosingDate}
              className="p-4 rounded-xl bg-slate-950/70 border border-slate-800 space-y-3"
            >
              <div className="flex items-center gap-2 text-sm font-semibold text-slate-100">
                <Lock className="w-4 h-4 text-amber-400" />
                Closing Date Lock (Prior Period Protection)
              </div>
              <p className="text-xs text-slate-400">
                Prevent posting or voiding journal entries dated on or before
                the closing date.
              </p>
              <div className="flex items-center gap-3">
                <input
                  type="date"
                  value={closingDate}
                  onChange={(e) => setClosingDate(e.target.value)}
                  className="px-3 py-2 bg-slate-900 border border-slate-800 rounded-lg text-sm text-slate-100"
                />
                <button
                  type="button"
                  onClick={() => setClosingDate("")}
                  className="px-3 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs text-slate-300 cursor-pointer"
                >
                  Clear Lock
                </button>
                <button
                  type="submit"
                  disabled={saving}
                  className="px-4 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-semibold cursor-pointer"
                >
                  Save Closing Date
                </button>
              </div>
            </form>

            <div className="p-4 rounded-xl bg-slate-950/70 border border-slate-800 space-y-4">
              <div className="flex items-center gap-2 text-sm font-semibold text-slate-100">
                <HardDrive className="w-4 h-4 text-sky-400" />
                Ledger File Location &amp; Preferences Folder
              </div>

              {storageError && (
                <div className="p-2.5 rounded-lg bg-rose-500/10 border border-rose-500/30 text-xs text-rose-300">
                  {storageError}
                </div>
              )}
              {storageMessage && (
                <div className="p-2.5 rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-xs text-emerald-300">
                  {storageMessage}
                </div>
              )}

              <div className="text-xs text-slate-400 space-y-1">
                <div>
                  <span className="text-slate-300 font-semibold">
                    Active Ledger File:{" "}
                  </span>
                  <span className="font-mono text-slate-200 break-all">
                    {dbPath}
                  </span>
                </div>
                {storagePrefs && (
                  <>
                    <div>
                      <span className="text-slate-300 font-semibold">
                        Preferences Folder:{" "}
                      </span>
                      <span className="font-mono text-slate-400 break-all">
                        {storagePrefs.preferences_dir}
                      </span>
                    </div>
                    <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                      <div className="min-w-0">
                        <span className="text-slate-300 font-semibold">
                          Diagnostics Log:{" "}
                        </span>
                        <span className="font-mono text-slate-400 break-all">
                          {storagePrefs.log_file_path}
                        </span>
                      </div>
                      <button
                        type="button"
                        onClick={() => {
                          setStorageError(null);
                          void ledgerApi
                            .openPathInFileManager(storagePrefs.log_file_path)
                            .catch((err: unknown) =>
                              setStorageError(
                                err instanceof Error ? err.message : String(err)
                              )
                            );
                        }}
                        className="px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-[11px] text-slate-200 shrink-0 cursor-pointer"
                      >
                        Open Logs Folder
                      </button>
                    </div>
                  </>
                )}
              </div>

              <form onSubmit={handleMoveActiveLedger} className="space-y-2">
                <label className="block text-xs font-medium text-slate-300">
                  Move Active Ledger File to Another Folder
                </label>
                <div className="flex flex-wrap items-center gap-2">
                  <input
                    type="text"
                    value={moveDestDir}
                    onChange={(e) => setMoveDestDir(e.target.value)}
                    placeholder="Destination folder path..."
                    className="flex-1 min-w-[220px] px-3 py-1.5 bg-slate-900 border border-slate-800 rounded-lg text-xs font-mono text-slate-100"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      void handleBrowseDir(
                        moveDestDir || storagePrefs?.companies_dir,
                        "Select Destination Folder for Active Ledger",
                        (dir) => setMoveDestDir(dir)
                      )
                    }
                    className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs text-slate-200 cursor-pointer"
                  >
                    Browse...
                  </button>
                  <button
                    type="submit"
                    disabled={saving}
                    className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-sky-600 hover:bg-sky-500 text-white text-xs font-semibold cursor-pointer disabled:opacity-50"
                  >
                    <FolderInput className="w-3.5 h-3.5" />
                    Move Ledger File
                  </button>
                </div>
              </form>

              <form
                onSubmit={handleSaveDefaultFolder}
                className="pt-3 border-t border-slate-800 space-y-2"
              >
                <label className="block text-xs font-medium text-slate-300">
                  Default Storage Folder for New Companies &amp; Backups
                </label>
                <div className="flex flex-wrap items-center gap-2">
                  <input
                    type="text"
                    value={defaultDirInput}
                    onChange={(e) => setDefaultDirInput(e.target.value)}
                    placeholder="Default storage folder..."
                    className="flex-1 min-w-[220px] px-3 py-1.5 bg-slate-900 border border-slate-800 rounded-lg text-xs font-mono text-slate-100"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      void handleBrowseDir(
                        defaultDirInput || storagePrefs?.companies_dir,
                        "Choose Default Ledger Storage Folder",
                        (dir) => setDefaultDirInput(dir)
                      )
                    }
                    className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs text-slate-200 cursor-pointer"
                  >
                    Browse...
                  </button>
                  <button
                    type="submit"
                    disabled={saving}
                    className="px-3.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-semibold cursor-pointer disabled:opacity-50"
                  >
                    Save Default Folder
                  </button>
                </div>
                <label className="flex items-center gap-2 text-xs text-slate-400 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={moveExistingOnDirChange}
                    onChange={(e) =>
                      setMoveExistingOnDirChange(e.target.checked)
                    }
                  />
                  Also move existing ledger files from current default folder
                </label>
              </form>
            </div>

            <div className="p-4 rounded-xl bg-slate-950/70 border border-slate-800 flex items-center justify-between">
              <div>
                <div className="flex items-center gap-2 text-sm font-semibold text-slate-100">
                  <Sparkles className="w-4 h-4 text-emerald-400" />
                  Load Sample SMB Transactions
                </div>
                <p className="text-xs text-slate-400 mt-0.5">
                  Seeds sample owner capital, equipment purchase, client invoice,
                  wire payment, vendor bill, and payroll entries.
                </p>
              </div>
              <button
                onClick={async () => {
                  await onSeedSampleTransactions();
                  onClose();
                }}
                className="px-3.5 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-emerald-300 text-xs font-semibold cursor-pointer shrink-0"
              >
                Seed Sample Data
              </button>
            </div>
          </div>
        )}

        {tab === "NEW_COMPANY" && (
          <form onSubmit={handleInitCompany} className="mt-4 space-y-4">
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-xs font-medium text-slate-300 mb-1">
                  Company Name *
                </label>
                <input
                  type="text"
                  required
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-300 mb-1">
                  Legal Name
                </label>
                <input
                  type="text"
                  value={legalName}
                  onChange={(e) => setLegalName(e.target.value)}
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm text-slate-100"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-xs font-medium text-slate-300 mb-1">
                  Chart of Accounts Industry Template
                </label>
                <ThemedSelect
                  value={template}
                  onChange={(val) => setTemplate(val as ChartTemplate)}
                  size="md"
                  options={[
                    {
                      value: "ServiceBusiness",
                      label: "Service / Consulting Business",
                      badge: "30 Accounts",
                    },
                    {
                      value: "RetailBusiness",
                      label: "Retail & Product Business",
                      badge: "34 Accounts",
                    },
                    {
                      value: "PersonalFinance",
                      label: "Personal Finance (Checking, Cards, Living Categories)",
                      badge: "23 Accounts",
                    },
                    {
                      value: "Blank",
                      label: "Blank (System Equity Only)",
                      badge: "2 Accounts",
                    },
                  ]}
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-300 mb-1">
                  Currency & Fiscal Year Start Month
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={currencyCode}
                    onChange={(e) => setCurrencyCode(e.target.value)}
                    className="w-24 px-3 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm font-mono text-slate-100"
                  />
                  <input
                    type="number"
                    min={1}
                    max={12}
                    value={fyMonth}
                    onChange={(e) => setFyMonth(Number(e.target.value))}
                    className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm text-slate-100"
                  />
                </div>
              </div>
            </div>

            <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
              <input
                type="checkbox"
                checked={seedSamples}
                onChange={(e) => setSeedSamples(e.target.checked)}
                className="rounded border-slate-700 bg-slate-950 text-emerald-500"
              />
              Seed sample SMB transactions on initialization
            </label>

            <div className="flex justify-end gap-2 pt-3 border-t border-slate-800">
              <button
                type="button"
                onClick={onClose}
                className="px-4 py-2 rounded-lg bg-slate-800 text-xs text-slate-300 cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={saving}
                className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-semibold cursor-pointer"
              >
                <RotateCcw className="w-3.5 h-3.5" />
                Initialize Company Ledger
              </button>
            </div>
          </form>
        )}

        {tab === "QB_IMPORT_EXPORT" && (
          <div className="mt-4 rounded-xl border border-slate-800 overflow-hidden">
            <QuickBooksImportView
              currentCompanyName={company.name || "ledger_company"}
              onImportCommitted={onImportCommitted}
              onNavigateTab={(t) => {
                onClose();
                onNavigateAfterImport(t);
              }}
            />
          </div>
        )}

        {tab === "EMAIL_UPDATES" && (
          <div className="mt-4 space-y-5 text-xs">
            {emailSavedBanner && (
              <div className="p-2.5 rounded-lg bg-emerald-500/15 border border-emerald-500/30 text-emerald-300">
                {emailSavedBanner}
              </div>
            )}
            <div className="p-4 rounded-xl bg-slate-950/70 border border-slate-800 space-y-3">
              <div className="flex items-center justify-between">
                <div className="font-semibold text-white flex items-center gap-2">
                  <Download className="w-4 h-4 text-sky-400" />
                  Desktop App Updates (GitHub Releases)
                </div>
                <button
                  type="button"
                  disabled={checkingUpdate}
                  onClick={() => void handleCheckUpdates()}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-sky-600 hover:bg-sky-500 text-white font-semibold cursor-pointer disabled:opacity-50"
                >
                  <RefreshCw className="w-3.5 h-3.5" />
                  {checkingUpdate ? "Checking..." : "Check for Updates"}
                </button>
              </div>
              <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={autoPromptUpdates}
                  onChange={(e) => {
                    const next = e.target.checked;
                    setAutoPromptUpdates(next);
                    localStorage.setItem(
                      "ledger_auto_prompt_updates",
                      next ? "true" : "false"
                    );
                  }}
                />
                Automatically prompt when a new GitHub release is available
              </label>
              {updateCheck && (
                <div className="p-3 rounded-lg bg-slate-900 border border-slate-800 space-y-1.5">
                  <div className="font-mono text-slate-200">
                    Current: v{updateCheck.current_version} · Latest: v
                    {updateCheck.latest_version}
                  </div>
                  {updateCheck.checked_offline ? (
                    <div className="text-amber-300">
                      {updateCheck.error_message ||
                        "Offline or GitHub Releases unavailable."}
                    </div>
                  ) : updateCheck.update_available ? (
                    <div className="space-y-1.5">
                      <div className="flex flex-wrap items-center gap-2">
                        {onOpenUpdateModal && (
                          <button
                            type="button"
                            onClick={onOpenUpdateModal}
                            className="inline-flex items-center gap-1.5 px-3 py-1 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer"
                          >
                            <Download className="w-3.5 h-3.5" />
                            Download &amp; Install v{updateCheck.latest_version}
                          </button>
                        )}
                        <button
                          type="button"
                          onClick={() => {
                            const target =
                              updateCheck.download_url || updateCheck.release_url;
                            void ledgerApi.openExternalUrl(target).catch(() => {
                              window.open(target, "_blank", "noopener,noreferrer");
                            });
                          }}
                          className="inline-flex items-center gap-1 text-sky-400 font-semibold hover:underline cursor-pointer"
                        >
                          Download in Browser →
                        </button>
                      </div>
                      {(updateCheck.asset_name || updateCheck.published_at) && (
                        <div className="text-[10px] text-slate-400 font-mono">
                          {updateCheck.asset_name}
                          {updateCheck.published_at
                            ? ` · ${updateCheck.published_at.slice(0, 10)}`
                            : ""}
                        </div>
                      )}
                    </div>
                  ) : (
                    <div className="text-emerald-400">
                      You are running the latest version.
                    </div>
                  )}
                </div>
              )}
            </div>

            {emailSettings && (
              <form
                onSubmit={handleSaveEmailDefaults}
                className="p-4 rounded-xl bg-slate-950/70 border border-slate-800 space-y-3"
              >
                <div className="font-semibold text-white">
                  Default Email Sender &amp; Overdue Reminder Templates
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                  <div>
                    <label className="block text-[10px] text-slate-400 mb-1">
                      Sender Display Name
                    </label>
                    <input
                      value={emailSettings.sender_name}
                      onChange={(e) =>
                        setEmailSettings({
                          ...emailSettings,
                          sender_name: e.target.value,
                        })
                      }
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-800 text-white"
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] text-slate-400 mb-1">
                      Sender Email
                    </label>
                    <input
                      value={emailSettings.sender_email}
                      onChange={(e) =>
                        setEmailSettings({
                          ...emailSettings,
                          sender_email: e.target.value,
                        })
                      }
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-800 text-white"
                    />
                  </div>
                </div>
                <div>
                  <label className="block text-[10px] text-slate-400 mb-1">
                    Reminder Subject Template (variables: {"{docNumber}"}, {"{customerName}"}, {"{amount}"}, {"{dueDate}"}, {"{daysOverdue}"})
                  </label>
                  <input
                    value={emailSettings.default_reminder_subject}
                    onChange={(e) =>
                      setEmailSettings({
                        ...emailSettings,
                        default_reminder_subject: e.target.value,
                      })
                    }
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-800 text-white"
                  />
                </div>
                <div>
                  <label className="block text-[10px] text-slate-400 mb-1">
                    Reminder Message Template
                  </label>
                  <textarea
                    rows={3}
                    value={emailSettings.default_reminder_body}
                    onChange={(e) =>
                      setEmailSettings({
                        ...emailSettings,
                        default_reminder_body: e.target.value,
                      })
                    }
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-800 text-white"
                  />
                </div>
                <div className="flex justify-end">
                  <button
                    type="submit"
                    disabled={saving}
                    className="px-4 py-2 rounded-lg bg-emerald-500 text-slate-950 font-bold cursor-pointer"
                  >
                    Save Email Settings
                  </button>
                </div>
              </form>
            )}
          </div>
        )}

        {tab === "AUDIT" && (
          <div className="mt-4 space-y-3">
            <div className="relative">
              <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={auditSearch}
                onChange={(e) => setAuditSearch(e.target.value)}
                placeholder="Search audit trail by event type, summary, timestamp..."
                className="w-full pl-8 pr-7 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
              />
              {auditSearch && (
                <button
                  type="button"
                  onClick={() => setAuditSearch("")}
                  className="absolute right-2.5 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              )}
            </div>
            <div className="max-h-72 overflow-y-auto space-y-2 pr-1">
              {auditLogs
                .filter((log) => {
                  const q = auditSearch.trim().toLowerCase();
                  if (!q) return true;
                  return (
                    log.event_type.toLowerCase().includes(q) ||
                    log.summary.toLowerCase().includes(q) ||
                    log.created_at.toLowerCase().includes(q)
                  );
                })
                .map((log) => (
                  <div
                    key={log.id}
                    className="p-3 rounded-lg bg-slate-950 border border-slate-800/80 flex items-start justify-between gap-4 text-xs"
                  >
                    <div className="flex items-start gap-2.5">
                      <ShieldCheck className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
                      <div>
                        <span className="font-mono font-semibold text-emerald-300 mr-2">
                          {log.event_type}
                        </span>
                        <span className="text-slate-200">{log.summary}</span>
                      </div>
                    </div>
                    <span className="font-mono text-[11px] text-slate-500 shrink-0">
                      {log.created_at.slice(0, 19).replace("T", " ")}
                    </span>
                  </div>
                ))}
            </div>
          </div>
        )}
        </div>
      </div>
    </div>
  );
};

