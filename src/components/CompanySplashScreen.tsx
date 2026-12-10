import React, { useCallback, useEffect, useState } from "react";
import {
  Building2,
  CheckCircle2,
  Database,
  Folder,
  FolderInput,
  FolderOpen,
  HardDrive,
  Lock,
  Monitor,
  Moon,
  PlusCircle,
  RefreshCw,
  Search,
  ShieldCheck,
  Sparkles,
  Sun,
  Trash2,
  Upload,
  X,
  Zap,
} from "lucide-react";
import {
  AppStoragePreferences,
  ChartTemplate,
  CompanyFileEntry,
  InitCompanyInput,
  WorkspaceViewMode,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { ThemedSelect } from "./ThemedSelect";

interface CompanySplashScreenProps {
  themeMode: "system" | "light" | "dark";
  resolvedTheme: "light" | "dark";
  onSetThemeMode: (mode: "system" | "light" | "dark") => void;
  onCompanyOpened: (preferredMode?: WorkspaceViewMode) => Promise<void>;
  onOpenQbImportAfterSelect: () => Promise<void>;
}

type SplashViewMode = "LIST" | "CREATE_NEW" | "OPEN_PATH_OR_RESTORE";

function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  const mb = kb / 1024;
  return `${mb.toFixed(2)} MB`;
}

export const CompanySplashScreen: React.FC<CompanySplashScreenProps> = ({
  themeMode,
  resolvedTheme,
  onSetThemeMode,
  onCompanyOpened,
  onOpenQbImportAfterSelect,
}) => {
  const [viewMode, setViewMode] = useState<SplashViewMode>("LIST");
  const [companies, setCompanies] = useState<CompanyFileEntry[]>([]);
  const [selectedDbPath, setSelectedDbPath] = useState<string>("");
  const [companySearch, setCompanySearch] = useState<string>("");
  const [loading, setLoading] = useState<boolean>(true);
  const [busy, setBusy] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [storagePrefs, setStoragePrefs] =
    useState<AppStoragePreferences | null>(null);
  const [defaultDirPanelOpen, setDefaultDirPanelOpen] = useState(false);
  const [defaultDirInput, setDefaultDirInput] = useState("");
  const [moveExistingOnDirChange, setMoveExistingOnDirChange] = useState(true);
  const [movePanelOpen, setMovePanelOpen] = useState(false);
  const [moveDestDir, setMoveDestDir] = useState("");
  const [moveNewFileName, setMoveNewFileName] = useState("");

  const filteredCompanies = companies.filter((c) => {
    const q = companySearch.trim().toLowerCase();
    if (!q) return true;
    return (
      c.company.name.toLowerCase().includes(q) ||
      c.company.legal_name.toLowerCase().includes(q) ||
      c.file_name.toLowerCase().includes(q) ||
      c.db_path.toLowerCase().includes(q) ||
      c.company.currency_code.toLowerCase().includes(q)
    );
  });

  // Create New Company Wizard State
  const [newName, setNewName] = useState("");
  const [newLegalName, setNewLegalName] = useState("");
  const [newFileSlug, setNewFileSlug] = useState("");
  const [newTargetDir, setNewTargetDir] = useState("");
  const [newCurrency, setNewCurrency] = useState("USD");
  const [newFiscalMonth, setNewFiscalMonth] = useState<number>(1);
  const [newTemplate, setNewTemplate] =
    useState<ChartTemplate>("ServiceBusiness");

  // Open Custom Path or Restore QuickBooks Backup into New Company
  const [customDbPath, setCustomDbPath] = useState("");
  const [restoreCompanyName, setRestoreCompanyName] = useState(
    "Imported QuickBooks Company"
  );

  const loadCompanies = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [list, prefs] = await Promise.all([
        ledgerApi.listCompanyFiles(),
        ledgerApi.getStoragePreferences().catch(() => null),
      ]);
      setCompanies(list);
      if (prefs) {
        setStoragePrefs(prefs);
        setDefaultDirInput((prev) => prev || prefs.companies_dir);
        setNewTargetDir((prev) => prev || prefs.companies_dir);
      }
      setSelectedDbPath((prev) => {
        if (prev && list.some((c) => c.db_path === prev)) return prev;
        const active = list.find((c) => c.is_active);
        return active?.db_path ?? list[0]?.db_path ?? "";
      });
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadCompanies();
  }, [loadCompanies]);

  const selectedCompany = companies.find((c) => c.db_path === selectedDbPath);

  const handleOpenSelected = async (targetPath?: string) => {
    const pathToOpen = targetPath ?? selectedDbPath;
    if (!pathToOpen) return;
    setBusy(true);
    setError(null);
    try {
      await ledgerApi.switchCompanyFile(pathToOpen);
      await onCompanyOpened();
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(false);
    }
  };

  const handleCreateNewCompany = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newName.trim()) {
      setError("Please enter a Company Name.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const input: InitCompanyInput = {
        name: newName.trim(),
        legal_name: (newLegalName.trim() || newName.trim()),
        currency_code: newCurrency,
        fiscal_year_start_month: newFiscalMonth,
        template: newTemplate,
        seed_sample_data: false,
      };
      await ledgerApi.createNewCompanyFile(
        input,
        newFileSlug.trim() || undefined,
        newTargetDir.trim() || undefined
      );
      await onCompanyOpened(
        newTemplate === "PersonalFinance" ? "PERSONAL" : "BUSINESS"
      );
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
      setBusy(false);
    }
  };

  const handleOpenCustomPath = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!customDbPath.trim()) {
      setError("Please enter the path to a .ledger.db company file.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await ledgerApi.switchCompanyFile(customDbPath.trim());
      await onCompanyOpened();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
      setBusy(false);
    }
  };

  const handleCreateAndRestoreQb = async () => {
    const name = restoreCompanyName.trim() || "Imported QuickBooks Company";
    setBusy(true);
    setError(null);
    try {
      await ledgerApi.createNewCompanyFile({
        name,
        legal_name: name,
        currency_code: "USD",
        fiscal_year_start_month: 1,
        template: "ServiceBusiness",
        seed_sample_data: false,
      });
      await onOpenQbImportAfterSelect();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
      setBusy(false);
    }
  };

  const handleOpenSampleCompany = async (template: ChartTemplate) => {
    setBusy(true);
    setError(null);
    try {
      const isPersonal = template === "PersonalFinance";
      const isRetail = template === "RetailBusiness";
      const existing = companies.find((c) =>
        isPersonal
          ? c.company.name.toLowerCase().includes("personal finances")
          : isRetail
          ? c.company.name.toLowerCase().includes("summit outdoor")
          : c.company.name.toLowerCase().includes("northstar")
      );
      if (existing) {
        await ledgerApi.switchCompanyFile(existing.db_path);
        await onCompanyOpened(isPersonal ? "PERSONAL" : "BUSINESS");
        return;
      }

      const name = isPersonal
        ? "My Personal Finances (Sample Individual)"
        : isRetail
        ? "Summit Outdoor Gear Inc. (Sample Retail)"
        : "Northstar Engineering LLC (Sample Service)";
      await ledgerApi.createNewCompanyFile({
        name,
        legal_name: name,
        currency_code: "USD",
        fiscal_year_start_month: 1,
        template,
        seed_sample_data: true,
      });
      await onCompanyOpened(isPersonal ? "PERSONAL" : "BUSINESS");
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
      setBusy(false);
    }
  };

  const handleDeleteCompany = async (entry: CompanyFileEntry) => {
    if (entry.is_active) {
      setError(
        "This company file is currently active on the backend. Open another company first if you wish to delete it."
      );
      return;
    }
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await ledgerApi.deleteCompanyFile(entry.db_path);
      await loadCompanies();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleBrowseFolder = async (
    initialDir: string | undefined,
    title: string,
    onPicked: (dir: string) => void
  ) => {
    setError(null);
    try {
      const chosen = await ledgerApi.pickDirectory(initialDir, title);
      if (chosen) {
        onPicked(chosen);
      }
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveDefaultFolder = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!defaultDirInput.trim()) {
      setError("Please specify a default ledger folder.");
      return;
    }
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const updated = await ledgerApi.setDefaultCompaniesDir(
        defaultDirInput.trim(),
        moveExistingOnDirChange
      );
      setStoragePrefs(updated);
      setDefaultDirInput(updated.companies_dir);
      setNewTargetDir(updated.companies_dir);
      setDefaultDirPanelOpen(false);
      setNotice(`Default ledger folder updated to ${updated.companies_dir}`);
      await loadCompanies();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleMoveCompanyFile = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedCompany) return;
    if (!moveDestDir.trim()) {
      setError("Please choose a destination folder.");
      return;
    }
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await ledgerApi.moveCompanyFile(
        selectedCompany.db_path,
        moveDestDir.trim(),
        moveNewFileName.trim() || undefined
      );
      setMovePanelOpen(false);
      setMoveNewFileName("");
      setSelectedDbPath(res.new_path);
      setNotice(res.message);
      await loadCompanies();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="min-h-screen bg-slate-950 text-slate-100 flex flex-col justify-between select-none">
      {/* Top Bar */}
      <header className="h-11 px-5 bg-slate-900 border-b border-slate-800 flex items-center justify-between">
        <div className="flex items-center gap-2.5">
          <div className="w-6 h-6 rounded-lg bg-emerald-500 text-slate-950 font-black text-xs flex items-center justify-center shadow-sm">
            L
          </div>
          <span className="font-bold text-sm tracking-tight text-slate-100">
            Ledger Desktop
          </span>
          <span className="text-[11px] px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 font-medium">
            Multi-Company Edition
          </span>
        </div>

        <div className="flex items-center gap-3">
          <div className="hidden sm:flex items-center gap-3 text-[11px] text-slate-400">
            <span className="inline-flex items-center gap-1">
              <Database className="w-3.5 h-3.5 text-sky-400" />
              SQLite WAL
            </span>
            <span className="inline-flex items-center gap-1">
              <Zap className="w-3.5 h-3.5 text-amber-400" />
              DuckDB OLAP
            </span>
            <span className="inline-flex items-center gap-1 text-emerald-400">
              <ShieldCheck className="w-3.5 h-3.5" />
              100% Offline
            </span>
          </div>

          <div className="inline-flex items-center p-0.5 rounded-lg bg-slate-950 border border-slate-800 text-[11px]">
            <button
              onClick={() => onSetThemeMode("system")}
              className={`inline-flex items-center gap-1 px-2 py-0.5 rounded font-medium cursor-pointer ${
                themeMode === "system"
                  ? "bg-emerald-500 text-slate-950 font-semibold"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Monitor className="w-3 h-3" />
              OS ({resolvedTheme === "dark" ? "Dark" : "Light"})
            </button>
            <button
              onClick={() => onSetThemeMode("light")}
              className={`px-1.5 py-0.5 rounded cursor-pointer ${
                themeMode === "light"
                  ? "bg-emerald-500 text-slate-950"
                  : "text-slate-400 hover:text-slate-200"
              }`}
              title="Light Mode"
            >
              <Sun className="w-3 h-3" />
            </button>
            <button
              onClick={() => onSetThemeMode("dark")}
              className={`px-1.5 py-0.5 rounded cursor-pointer ${
                themeMode === "dark"
                  ? "bg-emerald-500 text-slate-950"
                  : "text-slate-400 hover:text-slate-200"
              }`}
              title="Dark Mode"
            >
              <Moon className="w-3 h-3" />
            </button>
          </div>
        </div>
      </header>

      {/* Center QuickBooks "No Company Open" Dialog Window */}
      <div className="flex-1 flex items-center justify-center p-6">
        <div className="w-full max-w-5xl rounded-2xl bg-slate-900 border border-slate-800 shadow-2xl overflow-hidden">
          {/* Classic QuickBooks Window Title Bar */}
          <div className="px-6 py-4 bg-slate-950/90 border-b border-slate-800 flex items-center justify-between">
            <div className="flex items-center gap-3">
              <div className="w-10 h-10 rounded-xl bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center text-emerald-400">
                <Building2 className="w-5 h-5" />
              </div>
              <div>
                <h1 className="text-base font-bold text-white">
                  No Company Open — Select or Create a Company File
                </h1>
                <p className="text-xs text-slate-400">
                  Each company is stored in its own isolated offline SQLite +
                  DuckDB file (`.ledger.db`). Double-click any company to open.
                </p>
              </div>
            </div>

            {viewMode !== "LIST" && (
              <button
                onClick={() => {
                  setError(null);
                  setViewMode("LIST");
                }}
                className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 cursor-pointer"
              >
                ← Back to Company List
              </button>
            )}
          </div>

          {error && (
            <div className="mx-6 mt-4 p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-xs text-rose-300">
              {error}
            </div>
          )}

          {notice && (
            <div className="mx-6 mt-4 p-3 rounded-xl bg-emerald-500/10 border border-emerald-500/30 text-xs text-emerald-300 flex items-center justify-between gap-2">
              <span>{notice}</span>
              <button
                type="button"
                onClick={() => setNotice(null)}
                className="text-emerald-400 hover:text-emerald-200 cursor-pointer"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          )}

          {/* VIEW 1: QuickBooks Company Selection List + Right Action Column */}
          {viewMode === "LIST" && (
            <div className="p-6 grid grid-cols-1 lg:grid-cols-12 gap-6">
              {/* Left 8 Columns: Previously Opened Companies Table */}
              <div className="lg:col-span-8 flex flex-col justify-between space-y-4">
                <div>
                  <div className="flex flex-wrap items-center justify-between gap-2 mb-2">
                    <span className="text-xs font-bold uppercase tracking-wider text-slate-400">
                      Select a company you&apos;ve previously opened (
                      {filteredCompanies.length})
                    </span>
                    <div className="flex items-center gap-2">
                      <div className="relative w-56">
                        <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                        <input
                          type="text"
                          value={companySearch}
                          onChange={(e) => setCompanySearch(e.target.value)}
                          placeholder="Search company, file, path..."
                          className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                        />
                        {companySearch && (
                          <button
                            type="button"
                            onClick={() => setCompanySearch("")}
                            className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                          >
                            <X className="w-3 h-3" />
                          </button>
                        )}
                      </div>
                      <button
                        onClick={() => void loadCompanies()}
                        disabled={loading || busy}
                        className="inline-flex items-center gap-1 text-xs text-slate-400 hover:text-slate-200 cursor-pointer"
                      >
                        <RefreshCw
                          className={`w-3.5 h-3.5 ${
                            loading ? "animate-spin" : ""
                          }`}
                        />
                        Refresh
                      </button>
                    </div>
                  </div>

                  <div className="rounded-xl border border-slate-800 bg-slate-950/80 overflow-hidden min-h-[270px] max-h-[340px] overflow-y-auto">
                    {loading ? (
                      <div className="py-20 text-center text-xs text-slate-400">
                        Scanning local company files...
                      </div>
                    ) : filteredCompanies.length === 0 ? (
                      <div className="py-20 text-center text-xs text-slate-400">
                        {companySearch
                          ? `No companies matching "${companySearch}".`
                          : 'No company files found. Click "Create a new company..." to begin.'}
                      </div>
                    ) : (
                      <table className="w-full text-left border-collapse">
                        <thead>
                          <tr className="border-b border-slate-800 bg-slate-900/90 text-[10px] font-bold uppercase tracking-wider text-slate-400">
                            <th className="py-2.5 px-3.5">Company Name</th>
                            <th className="py-2.5 px-3">File Name</th>
                            <th className="py-2.5 px-3">Period / Currency</th>
                            <th className="py-2.5 px-3 text-right">
                              Last Opened / Modified
                            </th>
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-800/70 text-xs">
                          {filteredCompanies.map((entry) => {
                            const selected = entry.db_path === selectedDbPath;
                            return (
                              <tr
                                key={entry.db_path}
                                onClick={() => setSelectedDbPath(entry.db_path)}
                                onDoubleClick={() =>
                                  void handleOpenSelected(entry.db_path)
                                }
                                className={`cursor-pointer transition-colors ${
                                  selected
                                    ? "bg-emerald-500/15 text-white"
                                    : "hover:bg-slate-900/70 text-slate-300"
                                }`}
                              >
                                <td className="py-3 px-3.5">
                                  <div className="flex items-center gap-2">
                                    <Building2
                                      className={`w-4 h-4 shrink-0 ${
                                        selected
                                          ? "text-emerald-400"
                                          : "text-slate-500"
                                      }`}
                                    />
                                    <div>
                                      <div className="font-semibold text-slate-100 flex items-center gap-2">
                                        <span>{entry.company.name}</span>
                                        {entry.is_active && (
                                          <span className="px-1.5 py-0.2 rounded text-[9px] font-mono bg-emerald-500/20 text-emerald-300 border border-emerald-500/30">
                                            Last Active
                                          </span>
                                        )}
                                      </div>
                                      <div className="text-[10px] text-slate-400">
                                        {entry.company.legal_name}
                                      </div>
                                    </div>
                                  </div>
                                </td>
                                <td className="py-3 px-3 font-mono text-[11px] text-slate-300">
                                  <div>{entry.file_name}</div>
                                  <div className="text-[10px] text-slate-500">
                                    {formatFileSize(entry.file_size_bytes)}
                                  </div>
                                </td>
                                <td className="py-3 px-3">
                                  <div className="flex items-center gap-1.5">
                                    <span className="px-1.5 py-0.5 rounded bg-slate-800 font-mono text-[10px] text-slate-300">
                                      {entry.company.currency_code}
                                    </span>
                                    {entry.company.closing_date ? (
                                      <span className="inline-flex items-center gap-1 text-[10px] text-amber-400 font-mono">
                                        <Lock className="w-3 h-3" />≤{" "}
                                        {entry.company.closing_date}
                                      </span>
                                    ) : (
                                      <span className="text-[10px] text-emerald-400">
                                        Open
                                      </span>
                                    )}
                                  </div>
                                </td>
                                <td className="py-3 px-3 text-right font-mono text-[11px] text-slate-400">
                                  {entry.last_modified}
                                </td>
                              </tr>
                            );
                          })}
                        </tbody>
                      </table>
                    )}
                  </div>
                </div>

                {/* QuickBooks "Location:" Path Bar + Default Storage Folder */}
                {selectedCompany && (
                  <div className="p-3 rounded-xl bg-slate-950 border border-slate-800 space-y-3">
                    <div className="flex items-center justify-between gap-3">
                      <div className="flex items-center gap-2 min-w-0">
                        <HardDrive className="w-4 h-4 text-sky-400 shrink-0" />
                        <div className="min-w-0">
                          <div className="text-[10px] uppercase tracking-wider text-slate-500 font-semibold">
                            Location on Disk
                          </div>
                          <div className="text-xs font-mono text-slate-300 truncate">
                            {selectedCompany.db_path}
                          </div>
                        </div>
                      </div>

                      <div className="flex items-center gap-2 shrink-0">
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() => {
                            const dir = selectedCompany.db_path.replace(
                              /[\\/][^\\/]+$/,
                              ""
                            );
                            setMoveDestDir(
                              storagePrefs?.companies_dir || dir
                            );
                            setMoveNewFileName(selectedCompany.file_name);
                            setMovePanelOpen((prev) => !prev);
                          }}
                          className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-sky-500/10 hover:bg-sky-500/20 border border-sky-500/30 text-[11px] text-sky-300 cursor-pointer"
                          title="Move this ledger database to another folder"
                        >
                          <FolderInput className="w-3.5 h-3.5" />
                          Move to Folder...
                        </button>
                        {!selectedCompany.is_active && (
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() =>
                              void handleDeleteCompany(selectedCompany)
                            }
                            className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 border border-rose-500/30 text-[11px] text-rose-300 cursor-pointer"
                            title="Delete this company file from disk"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                            Delete
                          </button>
                        )}
                      </div>
                    </div>

                    {movePanelOpen && (
                      <form
                        onSubmit={handleMoveCompanyFile}
                        className="pt-2.5 border-t border-slate-800 space-y-2"
                      >
                        <div className="grid grid-cols-1 md:grid-cols-12 gap-2">
                          <div className="md:col-span-7 flex gap-1.5">
                            <input
                              type="text"
                              value={moveDestDir}
                              onChange={(e) => setMoveDestDir(e.target.value)}
                              placeholder="Destination folder path..."
                              className="flex-1 px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-[11px] font-mono text-white"
                            />
                            <button
                              type="button"
                              onClick={() =>
                                void handleBrowseFolder(
                                  moveDestDir || storagePrefs?.companies_dir,
                                  "Select Destination Folder for Ledger File",
                                  (dir) => setMoveDestDir(dir)
                                )
                              }
                              className="px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-[11px] text-slate-200 shrink-0 cursor-pointer"
                            >
                              Browse...
                            </button>
                          </div>
                          <div className="md:col-span-3">
                            <input
                              type="text"
                              value={moveNewFileName}
                              onChange={(e) =>
                                setMoveNewFileName(e.target.value)
                              }
                              placeholder="Optional filename.ledger.db"
                              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-[11px] font-mono text-white"
                            />
                          </div>
                          <div className="md:col-span-2 flex gap-1.5 justify-end">
                            <button
                              type="submit"
                              disabled={busy}
                              className="px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-[11px] cursor-pointer"
                            >
                              Move File
                            </button>
                          </div>
                        </div>
                      </form>
                    )}
                  </div>
                )}

                {storagePrefs && (
                  <div className="p-3 rounded-xl bg-slate-950/70 border border-slate-800/80 space-y-2">
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2 min-w-0">
                        <Folder className="w-4 h-4 text-emerald-400 shrink-0" />
                        <div className="min-w-0">
                          <div className="text-[10px] uppercase tracking-wider text-slate-500 font-semibold">
                            Default Storage Folder (Preferences)
                          </div>
                          <div className="text-[11px] font-mono text-slate-300 truncate">
                            {storagePrefs.companies_dir}
                          </div>
                        </div>
                      </div>
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => {
                          setDefaultDirInput(storagePrefs.companies_dir);
                          setDefaultDirPanelOpen((prev) => !prev);
                        }}
                        className="px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-[11px] text-slate-200 shrink-0 cursor-pointer"
                      >
                        Change Folder...
                      </button>
                    </div>

                    {defaultDirPanelOpen && (
                      <form
                        onSubmit={handleSaveDefaultFolder}
                        className="pt-2 border-t border-slate-800 space-y-2"
                      >
                        <div className="flex gap-1.5">
                          <input
                            type="text"
                            value={defaultDirInput}
                            onChange={(e) =>
                              setDefaultDirInput(e.target.value)
                            }
                            placeholder="Default ledger storage folder..."
                            className="flex-1 px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-[11px] font-mono text-white"
                          />
                          <button
                            type="button"
                            onClick={() =>
                              void handleBrowseFolder(
                                defaultDirInput || storagePrefs.companies_dir,
                                "Choose Default Ledger Storage Folder",
                                (dir) => setDefaultDirInput(dir)
                              )
                            }
                            className="px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-[11px] text-slate-200 cursor-pointer"
                          >
                            Browse...
                          </button>
                          <button
                            type="submit"
                            disabled={busy}
                            className="px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-[11px] cursor-pointer"
                          >
                            Save Folder
                          </button>
                        </div>
                        <label className="flex items-center gap-2 text-[11px] text-slate-400 cursor-pointer">
                          <input
                            type="checkbox"
                            checked={moveExistingOnDirChange}
                            onChange={(e) =>
                              setMoveExistingOnDirChange(e.target.checked)
                            }
                          />
                          Move existing ledger files from current default folder
                        </label>
                      </form>
                    )}
                  </div>
                )}
              </div>

              {/* Right 4 Columns: QuickBooks Action Buttons */}
              <div className="lg:col-span-4 flex flex-col justify-between bg-slate-950/60 border border-slate-800 rounded-xl p-4 space-y-4">
                <div className="space-y-2.5">
                  <div className="text-xs font-bold uppercase tracking-wider text-slate-400">
                    Company File Actions
                  </div>

                  <button
                    type="button"
                    disabled={!selectedDbPath || busy}
                    onClick={() => void handleOpenSelected()}
                    className="w-full py-3 px-4 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 font-bold text-sm flex items-center justify-center gap-2 shadow-lg shadow-emerald-500/20 cursor-pointer transition"
                  >
                    <CheckCircle2 className="w-4 h-4" />
                    {busy ? "Opening Company..." : "Open Selected Company"}
                  </button>

                  <div className="my-2 border-t border-slate-800" />

                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => {
                      setError(null);
                      setViewMode("CREATE_NEW");
                    }}
                    className="w-full py-2.5 px-3.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-100 font-semibold text-xs flex items-center gap-2.5 cursor-pointer transition border border-slate-700"
                  >
                    <PlusCircle className="w-4 h-4 text-emerald-400 shrink-0" />
                    <div className="text-left">
                      <div>Create a new company...</div>
                      <div className="text-[10px] font-normal text-slate-400">
                        Start a new `.ledger.db` company file
                      </div>
                    </div>
                  </button>

                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => {
                      setError(null);
                      setViewMode("OPEN_PATH_OR_RESTORE");
                    }}
                    className="w-full py-2.5 px-3.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-100 font-semibold text-xs flex items-center gap-2.5 cursor-pointer transition border border-slate-700"
                  >
                    <Upload className="w-4 h-4 text-sky-400 shrink-0" />
                    <div className="text-left">
                      <div>Open or restore an existing company...</div>
                      <div className="text-[10px] font-normal text-slate-400">
                        Import QuickBooks `.QBB`, `.QBW`, `.IIF` or path
                      </div>
                    </div>
                  </button>
                </div>

                {/* Sample Company Quick-Launchers */}
                <div className="pt-3 border-t border-slate-800 space-y-2">
                  <div className="flex items-center gap-1.5 text-[11px] font-semibold text-slate-400">
                    <Sparkles className="w-3.5 h-3.5 text-amber-400" />
                    Open a Sample Company File
                  </div>
                  <div className="grid grid-cols-3 gap-2">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        void handleOpenSampleCompany("ServiceBusiness")
                      }
                      className="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-left text-[11px] text-slate-300 cursor-pointer transition"
                    >
                      <div className="font-semibold text-emerald-300">
                        Service Sample
                      </div>
                      <div className="text-[10px] text-slate-400 truncate">
                        Northstar Engineering
                      </div>
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        void handleOpenSampleCompany("RetailBusiness")
                      }
                      className="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-left text-[11px] text-slate-300 cursor-pointer transition"
                    >
                      <div className="font-semibold text-amber-300">
                        Retail Sample
                      </div>
                      <div className="text-[10px] text-slate-400 truncate">
                        Summit Outdoor Gear
                      </div>
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        void handleOpenSampleCompany("PersonalFinance")
                      }
                      className="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-left text-[11px] text-slate-300 cursor-pointer transition"
                    >
                      <div className="font-semibold text-violet-300">
                        Personal Sample
                      </div>
                      <div className="text-[10px] text-slate-400 truncate">
                        Individual / Household
                      </div>
                    </button>
                  </div>
                </div>
              </div>
            </div>
          )}

          {/* VIEW 2: Create a New Company Wizard */}
          {viewMode === "CREATE_NEW" && (
            <form onSubmit={handleCreateNewCompany} className="p-6 space-y-5">
              <div className="flex items-center justify-between border-b border-slate-800 pb-3">
                <div>
                  <h2 className="text-sm font-bold text-white">
                    QuickBooks Express Start — Create New Company File
                  </h2>
                  <p className="text-xs text-slate-400">
                    Creates a dedicated `.ledger.db` database inside{" "}
                    <code className="text-emerald-300 font-mono">
                      {newTargetDir ||
                        storagePrefs?.companies_dir ||
                        "your preferences folder"}
                    </code>{" "}
                    with your chosen Chart of Accounts.
                  </p>
                </div>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div>
                  <label className="block text-xs font-semibold text-slate-300 mb-1">
                    Company Name *
                  </label>
                  <input
                    type="text"
                    required
                    value={newName}
                    onChange={(e) => {
                      setNewName(e.target.value);
                      if (!newLegalName) setNewLegalName(e.target.value);
                    }}
                    placeholder="e.g., Cascade Precision Manufacturing LLC"
                    className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-white"
                  />
                </div>

                <div>
                  <label className="block text-xs font-semibold text-slate-300 mb-1">
                    Legal Company Name (for Tax / 1099s / Invoices)
                  </label>
                  <input
                    type="text"
                    value={newLegalName}
                    onChange={(e) => setNewLegalName(e.target.value)}
                    placeholder="Defaults to Company Name"
                    className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-white"
                  />
                </div>

                <div>
                  <label className="block text-xs font-semibold text-slate-300 mb-1">
                    Industry / Chart of Accounts Template
                  </label>
                  <ThemedSelect
                    value={newTemplate}
                    onChange={(val) => setNewTemplate(val as ChartTemplate)}
                    options={[
                      {
                        value: "ServiceBusiness",
                        label:
                          "Service / Consulting / Engineering Business (Standard COA)",
                      },
                      {
                        value: "RetailBusiness",
                        label:
                          "Retail / Wholesale / Inventory Business (COGS & Inventory COA)",
                      },
                      {
                        value: "PersonalFinance",
                        label:
                          "Personal Finance (Checking, Savings, Credit Cards, Household Budget)",
                      },
                      {
                        value: "Blank",
                        label:
                          "Blank Chart of Accounts (Build or Import via IIF/QBB)",
                      },
                    ]}
                  />
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="block text-xs font-semibold text-slate-300 mb-1">
                      Home Currency
                    </label>
                    <ThemedSelect
                      value={newCurrency}
                      onChange={setNewCurrency}
                      options={[
                        { value: "USD", label: "USD ($)" },
                        { value: "CAD", label: "CAD ($)" },
                        { value: "GBP", label: "GBP (£)" },
                        { value: "EUR", label: "EUR (€)" },
                        { value: "AUD", label: "AUD ($)" },
                      ]}
                    />
                  </div>

                  <div>
                    <label className="block text-xs font-semibold text-slate-300 mb-1">
                      Fiscal Year Starts
                    </label>
                    <ThemedSelect
                      value={String(newFiscalMonth)}
                      onChange={(v) => setNewFiscalMonth(Number(v))}
                      options={[
                        { value: "1", label: "January" },
                        { value: "4", label: "April" },
                        { value: "7", label: "July" },
                        { value: "10", label: "October" },
                      ]}
                    />
                  </div>
                </div>

                <div>
                  <label className="block text-xs font-semibold text-slate-300 mb-1">
                    Database File Name Slug (Optional)
                  </label>
                  <input
                    type="text"
                    value={newFileSlug}
                    onChange={(e) => setNewFileSlug(e.target.value)}
                    placeholder="Auto-generated from company name (e.g. cascade_precision)"
                    className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs font-mono text-white"
                  />
                </div>

                <div>
                  <label className="block text-xs font-semibold text-slate-300 mb-1">
                    Save in Folder (Defaults to Preferences Folder)
                  </label>
                  <div className="flex gap-2">
                    <input
                      type="text"
                      value={newTargetDir}
                      onChange={(e) => setNewTargetDir(e.target.value)}
                      placeholder={
                        storagePrefs?.companies_dir || "Default preferences folder"
                      }
                      className="flex-1 px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs font-mono text-white"
                    />
                    <button
                      type="button"
                      onClick={() =>
                        void handleBrowseFolder(
                          newTargetDir || storagePrefs?.companies_dir,
                          "Select Folder for New Company Database",
                          (dir) => setNewTargetDir(dir)
                        )
                      }
                      className="px-3 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-slate-200 shrink-0 cursor-pointer"
                    >
                      Browse...
                    </button>
                  </div>
                </div>
              </div>

              <div className="flex items-center justify-end gap-3 pt-4 border-t border-slate-800">
                <button
                  type="button"
                  onClick={() => setViewMode("LIST")}
                  className="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-300 cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={busy}
                  className="px-5 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                >
                  {busy
                    ? "Creating Company File..."
                    : "Create & Open Company File"}
                </button>
              </div>
            </form>
          )}

          {/* VIEW 3: Open Custom Path or Restore QuickBooks Backup into a New Company */}
          {viewMode === "OPEN_PATH_OR_RESTORE" && (
            <div className="p-6 grid grid-cols-1 md:grid-cols-2 gap-6">
              {/* Option A: Restore / Import QuickBooks File (.QBB, .QBW, .IIF) into a New Company */}
              <div className="p-5 rounded-xl bg-slate-950 border border-slate-800 flex flex-col justify-between space-y-4">
                <div className="space-y-2">
                  <div className="inline-flex items-center gap-2 text-emerald-400 text-xs font-bold uppercase tracking-wider">
                    <Upload className="w-4 h-4" />
                    Restore / Import QuickBooks Company
                  </div>
                  <h3 className="text-sm font-bold text-white">
                    Create a New Company from a QuickBooks File (`.QBB`, `.QBW`,
                    `.IIF`)
                  </h3>
                  <p className="text-xs text-slate-400">
                    Creates a fresh, isolated `.ledger.db` company file and
                    immediately opens the QuickBooks Migration &amp; Decryption
                    Wizard so your imported QuickBooks data stays in its own
                    company file.
                  </p>

                  <div className="pt-2">
                    <label className="block text-xs font-semibold text-slate-300 mb-1">
                      Name for New Company File
                    </label>
                    <input
                      type="text"
                      value={restoreCompanyName}
                      onChange={(e) => setRestoreCompanyName(e.target.value)}
                      placeholder="e.g., Legacy QuickBooks 2024 Restore"
                      className="w-full px-3 py-2 rounded-xl bg-slate-900 border border-slate-800 text-xs text-white"
                    />
                  </div>
                </div>

                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleCreateAndRestoreQb()}
                  className="w-full py-2.5 px-4 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs flex items-center justify-center gap-2 cursor-pointer"
                >
                  <Upload className="w-4 h-4" />
                  Create Company &amp; Launch QuickBooks Import Wizard
                </button>
              </div>

              {/* Option B: Open an Existing .ledger.db File from Disk */}
              <form
                onSubmit={handleOpenCustomPath}
                className="p-5 rounded-xl bg-slate-950 border border-slate-800 flex flex-col justify-between space-y-4"
              >
                <div className="space-y-2">
                  <div className="inline-flex items-center gap-2 text-sky-400 text-xs font-bold uppercase tracking-wider">
                    <FolderOpen className="w-4 h-4" />
                    Open `.ledger.db` File by Path
                  </div>
                  <h3 className="text-sm font-bold text-white">
                    Open a Ledger Database Located Elsewhere on Disk
                  </h3>
                  <p className="text-xs text-slate-400">
                    Enter the absolute or relative file path to an existing{" "}
                    <code className="text-sky-300">.ledger.db</code> file. It
                    will be registered in your previously opened companies list.
                  </p>

                  <div className="pt-2">
                    <label className="block text-xs font-semibold text-slate-300 mb-1">
                      Path to `.ledger.db` File
                    </label>
                    <input
                      type="text"
                      value={customDbPath}
                      onChange={(e) => setCustomDbPath(e.target.value)}
                      placeholder="/path/to/my_company.ledger.db"
                      className="w-full px-3 py-2 rounded-xl bg-slate-900 border border-slate-800 text-xs font-mono text-white"
                    />
                  </div>
                </div>

                <button
                  type="submit"
                  disabled={busy}
                  className="w-full py-2.5 px-4 rounded-xl bg-sky-500 hover:bg-sky-400 text-slate-950 font-bold text-xs flex items-center justify-center gap-2 cursor-pointer"
                >
                  <FolderOpen className="w-4 h-4" />
                  Open `.ledger.db` Company File
                </button>
              </form>
            </div>
          )}
        </div>
      </div>

      {/* Footer */}
      <footer className="h-9 px-6 bg-slate-900/60 border-t border-slate-800 flex items-center justify-between text-[11px] text-slate-500">
        <span>
          QuickBooks Desktop Transition Edition — Multi-Company Manager
        </span>
        <span>
          Tip: Inside any company, use{" "}
          <strong className="text-slate-300">
            File → Close Company / Switch Company
          </strong>{" "}
          to return here anytime.
        </span>
      </footer>
    </div>
  );
};

