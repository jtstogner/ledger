import React, { useEffect, useState } from "react";
import {
  ArrowUpRight,
  BarChart3,
  Briefcase,
  CheckCircle2,
  Clock,
  Database,
  Download,
  FileSpreadsheet,
  GitCompareArrows,
  Layers,
  RefreshCw,
  Search,
  TrendingUp,
  Wallet,
  X,
  Zap,
} from "lucide-react";
import {
  AccountingBasis,
  ApAgingReport,
  ArAgingReport,
  BalanceSheetReport,
  BudgetVsActualReport,
  CashFlowReport,
  GeneralLedgerReport,
  JobProfitabilityReport,
  MemorizedReport,
  ProfitAndLossByClassReport,
  ProfitAndLossReport,
  ReportEngine,
  StatementAccountRow,
  TrialBalanceReport,
  formatCents,
  formatSubtypeLabel,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { exportToExcel } from "../lib/exportUtils";
import {
  ExtendedReportTab,
  ExtendedReportsPanel,
} from "./ExtendedReportsPanel";
import { TaxAndCpaPackPanel } from "./TaxAndCpaPackPanel";

const EXTENDED_TABS: ExtendedReportTab[] = [
  "PNL_PERIOD",
  "SALES_CUSTOMER",
  "SALES_ITEM",
  "OPEN_INVOICES",
  "UNPAID_BILLS",
  "STOCK_STATUS",
  "UNBILLED_COSTS",
  "TX_LIST",
  "AUDIT_TRAIL",
  "MEMORIZED",
];

export type ReportSubTab =
  | "PNL"
  | "BUDGET_VS_ACTUAL"
  | "PNL_CLASS"
  | "JOB_PROFITABILITY"
  | "BS"
  | "CF"
  | "AR_AGING"
  | "AP_AGING"
  | "TB"
  | "GL"
  | "TAX_CPA"
  | ExtendedReportTab;

interface Props {
  initialSubTab?: ReportSubTab;
  onOpenRegister: (accountId: string) => void;
  onInspectJournalEntry: (entryId: string) => void;
  onQuickZoomAccount?: (
    accountId: string,
    accountLabel?: string,
    dateFrom?: string,
    dateTo?: string
  ) => void;
}

export const ReportsView: React.FC<Props> = ({
  initialSubTab = "PNL",
  onOpenRegister,
  onInspectJournalEntry,
  onQuickZoomAccount,
}) => {
  const [reportTab, setReportTab] = useState<ReportSubTab>(initialSubTab);
  const [engine, setEngine] = useState<ReportEngine>("DuckDb");
  const [basis, setBasis] = useState<AccountingBasis>("Accrual");
  const [asOfDate, setAsOfDate] = useState("2026-12-31");
  const [startDate, setStartDate] = useState("2026-01-01");
  const [endDate, setEndDate] = useState("2026-12-31");
  const [reportSearch, setReportSearch] = useState("");
  const [comparePriorPeriod, setComparePriorPeriod] = useState(false);

  const [pnlSqlite, setPnlSqlite] = useState<ProfitAndLossReport | null>(null);
  const [pnlDuckDb, setPnlDuckDb] = useState<ProfitAndLossReport | null>(null);
  const [priorPnl, setPriorPnl] = useState<ProfitAndLossReport | null>(null);
  const [pnlClassSqlite, setPnlClassSqlite] =
    useState<ProfitAndLossByClassReport | null>(null);
  const [pnlClassDuckDb, setPnlClassDuckDb] =
    useState<ProfitAndLossByClassReport | null>(null);
  const [jobProfSqlite, setJobProfSqlite] =
    useState<JobProfitabilityReport | null>(null);
  const [jobProfDuckDb, setJobProfDuckDb] =
    useState<JobProfitabilityReport | null>(null);
  const [bsSqlite, setBsSqlite] = useState<BalanceSheetReport | null>(null);
  const [bsDuckDb, setBsDuckDb] = useState<BalanceSheetReport | null>(null);
  const [priorBs, setPriorBs] = useState<BalanceSheetReport | null>(null);
  const [cfSqlite, setCfSqlite] = useState<CashFlowReport | null>(null);
  const [cfDuckDb, setCfDuckDb] = useState<CashFlowReport | null>(null);
  const [arSqlite, setArSqlite] = useState<ArAgingReport | null>(null);
  const [arDuckDb, setArDuckDb] = useState<ArAgingReport | null>(null);
  const [apSqlite, setApSqlite] = useState<ApAgingReport | null>(null);
  const [apDuckDb, setApDuckDb] = useState<ApAgingReport | null>(null);
  const [tbSqlite, setTbSqlite] = useState<TrialBalanceReport | null>(null);
  const [tbDuckDb, setTbDuckDb] = useState<TrialBalanceReport | null>(null);
  const [glSqlite, setGlSqlite] = useState<GeneralLedgerReport | null>(null);
  const [glDuckDb, setGlDuckDb] = useState<GeneralLedgerReport | null>(null);
  const [bvaSqlite, setBvaSqlite] = useState<BudgetVsActualReport | null>(null);
  const [bvaDuckDb, setBvaDuckDb] = useState<BudgetVsActualReport | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    setReportTab(initialSubTab);
  }, [initialSubTab]);

  // Compute prior period dates (1 year earlier)
  const shiftIsoDateBackOneYear = (iso: string): string => {
    const parts = iso.split("-");
    if (parts.length !== 3) return iso;
    const yr = Number(parts[0]) - 1;
    return `${yr}-${parts[1]}-${parts[2]}`;
  };

  const runReports = async () => {
    setLoading(true);
    try {
      const priorStart = shiftIsoDateBackOneYear(startDate);
      const priorEnd = shiftIsoDateBackOneYear(endDate);
      const priorAsOf = shiftIsoDateBackOneYear(asOfDate);

      const [
        pnlSq,
        pnlDk,
        pnlPrior,
        bvaSq,
        bvaDk,
        pnlClsSq,
        pnlClsDk,
        jobSq,
        jobDk,
        bsSq,
        bsDk,
        bsPrior,
        cfSq,
        cfDk,
        arSq,
        arDk,
        apSq,
        apDk,
        tbSq,
        tbDk,
        glSq,
        glDk,
      ] = await Promise.all([
        ledgerApi.getProfitAndLoss(startDate, endDate, basis, "Sqlite"),
        ledgerApi.getProfitAndLoss(startDate, endDate, basis, "DuckDb"),
        ledgerApi.getProfitAndLoss(priorStart, priorEnd, basis, engine),
        ledgerApi.getBudgetVsActualReport(2026, startDate, endDate, "Sqlite"),
        ledgerApi.getBudgetVsActualReport(2026, startDate, endDate, "DuckDb"),
        ledgerApi.getProfitAndLossByClass(startDate, endDate, "Sqlite"),
        ledgerApi.getProfitAndLossByClass(startDate, endDate, "DuckDb"),
        ledgerApi.getJobProfitabilityReport(startDate, endDate, "Sqlite"),
        ledgerApi.getJobProfitabilityReport(startDate, endDate, "DuckDb"),
        ledgerApi.getBalanceSheet(asOfDate, basis, "Sqlite"),
        ledgerApi.getBalanceSheet(asOfDate, basis, "DuckDb"),
        ledgerApi.getBalanceSheet(priorAsOf, basis, engine),
        ledgerApi.getCashFlowStatement(startDate, endDate, "Sqlite"),
        ledgerApi.getCashFlowStatement(startDate, endDate, "DuckDb"),
        ledgerApi.getArAgingReport(asOfDate, "Sqlite"),
        ledgerApi.getArAgingReport(asOfDate, "DuckDb"),
        ledgerApi.getApAgingReport(asOfDate, "Sqlite"),
        ledgerApi.getApAgingReport(asOfDate, "DuckDb"),
        ledgerApi.getTrialBalance(asOfDate, "Sqlite"),
        ledgerApi.getTrialBalance(asOfDate, "DuckDb"),
        ledgerApi.getGeneralLedgerReport(startDate, endDate, "Sqlite"),
        ledgerApi.getGeneralLedgerReport(startDate, endDate, "DuckDb"),
      ]);
      setPnlSqlite(pnlSq);
      setPnlDuckDb(pnlDk);
      setPriorPnl(pnlPrior);
      setBvaSqlite(bvaSq);
      setBvaDuckDb(bvaDk);
      setPnlClassSqlite(pnlClsSq);
      setPnlClassDuckDb(pnlClsDk);
      setJobProfSqlite(jobSq);
      setJobProfDuckDb(jobDk);
      setBsSqlite(bsSq);
      setBsDuckDb(bsDk);
      setPriorBs(bsPrior);
      setCfSqlite(cfSq);
      setCfDuckDb(cfDk);
      setArSqlite(arSq);
      setArDuckDb(arDk);
      setApSqlite(apSq);
      setApDuckDb(apDk);
      setTbSqlite(tbSq);
      setTbDuckDb(tbDk);
      setGlSqlite(glSq);
      setGlDuckDb(glDk);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    runReports();
  }, [asOfDate, startDate, endDate, basis, engine]);

  const activePnl = engine === "DuckDb" ? pnlDuckDb : pnlSqlite;
  const activeBva = engine === "DuckDb" ? bvaDuckDb : bvaSqlite;
  const activePnlClass = engine === "DuckDb" ? pnlClassDuckDb : pnlClassSqlite;
  const activeJobProf = engine === "DuckDb" ? jobProfDuckDb : jobProfSqlite;
  const activeBs = engine === "DuckDb" ? bsDuckDb : bsSqlite;
  const activeCf = engine === "DuckDb" ? cfDuckDb : cfSqlite;
  const activeAr = engine === "DuckDb" ? arDuckDb : arSqlite;
  const activeAp = engine === "DuckDb" ? apDuckDb : apSqlite;
  const activeTb = engine === "DuckDb" ? tbDuckDb : tbSqlite;
  const activeGl = engine === "DuckDb" ? glDuckDb : glSqlite;

  const sqliteTimeUs =
    reportTab === "PNL"
      ? pnlSqlite?.execution_time_us
      : reportTab === "BUDGET_VS_ACTUAL"
      ? bvaSqlite?.execution_time_us
      : reportTab === "PNL_CLASS"
      ? pnlClassSqlite?.execution_time_us
      : reportTab === "JOB_PROFITABILITY"
      ? jobProfSqlite?.execution_time_us
      : reportTab === "BS"
      ? bsSqlite?.execution_time_us
      : reportTab === "CF"
      ? cfSqlite?.execution_time_us
      : reportTab === "AR_AGING"
      ? arSqlite?.execution_time_us
      : reportTab === "AP_AGING"
      ? apSqlite?.execution_time_us
      : reportTab === "TB"
      ? tbSqlite?.execution_time_us
      : glSqlite?.execution_time_us;

  const duckdbTimeUs =
    reportTab === "PNL"
      ? pnlDuckDb?.execution_time_us
      : reportTab === "BUDGET_VS_ACTUAL"
      ? bvaDuckDb?.execution_time_us
      : reportTab === "PNL_CLASS"
      ? pnlClassDuckDb?.execution_time_us
      : reportTab === "JOB_PROFITABILITY"
      ? jobProfDuckDb?.execution_time_us
      : reportTab === "BS"
      ? bsDuckDb?.execution_time_us
      : reportTab === "CF"
      ? cfDuckDb?.execution_time_us
      : reportTab === "AR_AGING"
      ? arDuckDb?.execution_time_us
      : reportTab === "AP_AGING"
      ? apDuckDb?.execution_time_us
      : reportTab === "TB"
      ? tbDuckDb?.execution_time_us
      : glDuckDb?.execution_time_us;

  const enginesMatch =
    reportTab === "PNL"
      ? pnlSqlite &&
        pnlDuckDb &&
        pnlSqlite.net_income_cents === pnlDuckDb.net_income_cents &&
        pnlSqlite.total_income_cents === pnlDuckDb.total_income_cents
      : reportTab === "BUDGET_VS_ACTUAL"
      ? bvaSqlite &&
        bvaDuckDb &&
        bvaSqlite.actual_net_income_cents === bvaDuckDb.actual_net_income_cents
      : reportTab === "PNL_CLASS"
      ? pnlClassSqlite &&
        pnlClassDuckDb &&
        pnlClassSqlite.total_net_income_cents ===
          pnlClassDuckDb.total_net_income_cents
      : reportTab === "JOB_PROFITABILITY"
      ? jobProfSqlite &&
        jobProfDuckDb &&
        jobProfSqlite.total_profit_cents ===
          jobProfDuckDb.total_profit_cents
      : reportTab === "BS"
      ? bsSqlite &&
        bsDuckDb &&
        bsSqlite.total_assets_cents === bsDuckDb.total_assets_cents &&
        bsSqlite.total_liabilities_and_equity_cents ===
          bsDuckDb.total_liabilities_and_equity_cents
      : reportTab === "CF"
      ? cfSqlite &&
        cfDuckDb &&
        cfSqlite.ending_cash_cents === cfDuckDb.ending_cash_cents
      : reportTab === "AR_AGING"
      ? arSqlite &&
        arDuckDb &&
        arSqlite.grand_total_cents === arDuckDb.grand_total_cents
      : reportTab === "AP_AGING"
      ? apSqlite &&
        apDuckDb &&
        apSqlite.grand_total_cents === apDuckDb.grand_total_cents
      : tbSqlite &&
        tbDuckDb &&
        tbSqlite.total_debit_cents === tbDuckDb.total_debit_cents &&
        tbSqlite.total_credit_cents === tbDuckDb.total_credit_cents;

  const exportCsv = () => {
    const downloadCsv = (filename: string, headers: string[], lines: string[][]) => {
      const csv = [headers.join(","), ...lines.map((l) => l.join(","))].join("\n");
      const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = filename;
      a.click();
      URL.revokeObjectURL(url);
    };

    if (reportTab === "PNL" && activePnl) {
      const headers = ["Section", "Code", "Account Name", "Amount ($)", "% of Income"];
      const lines: string[][] = [];
      for (const r of activePnl.income_rows) {
        lines.push([
          "Income",
          r.account_code,
          `"${r.account_name}"`,
          (r.amount_cents / 100).toFixed(2),
          `${(r.pct_of_income_bps / 100).toFixed(2)}%`,
        ]);
      }
      for (const r of activePnl.cogs_rows) {
        lines.push([
          "COGS",
          r.account_code,
          `"${r.account_name}"`,
          (r.amount_cents / 100).toFixed(2),
          `${(r.pct_of_income_bps / 100).toFixed(2)}%`,
        ]);
      }
      for (const r of activePnl.expense_rows) {
        lines.push([
          "Expense",
          r.account_code,
          `"${r.account_name}"`,
          (r.amount_cents / 100).toFixed(2),
          `${(r.pct_of_income_bps / 100).toFixed(2)}%`,
        ]);
      }
      lines.push([
        "NET INCOME",
        "",
        "",
        (activePnl.net_income_cents / 100).toFixed(2),
        "",
      ]);
      downloadCsv(
        `profit-and-loss-${basis.toLowerCase()}-${startDate}-to-${endDate}.csv`,
        headers,
        lines
      );
    } else if (reportTab === "BUDGET_VS_ACTUAL" && activeBva) {
      const headers = [
        "Section",
        "Code",
        "Account Name",
        "Actual ($)",
        "Budget ($)",
        "Variance ($)",
        "% of Budget",
      ];
      const lines = [...activeBva.income_rows, ...activeBva.expense_rows].map((r) => [
        r.account_type,
        r.account_code,
        `"${r.account_name}"`,
        (r.actual_cents / 100).toFixed(2),
        (r.budget_cents / 100).toFixed(2),
        (r.variance_cents / 100).toFixed(2),
        `${(r.pct_of_budget_bps / 100).toFixed(1)}%`,
      ]);
      downloadCsv(`budget-vs-actual-${activeBva.fiscal_year}.csv`, headers, lines);
    } else if (reportTab === "BS" && activeBs) {
      const headers = ["Section", "Code", "Account Name", "Balance ($)"];
      const lines = [
        ...activeBs.current_asset_rows.map((r) => ["Current Asset", r.account_code, `"${r.account_name}"`, (r.amount_cents / 100).toFixed(2)]),
        ...activeBs.fixed_asset_rows.map((r) => ["Fixed Asset", r.account_code, `"${r.account_name}"`, (r.amount_cents / 100).toFixed(2)]),
        ...activeBs.current_liability_rows.map((r) => ["Current Liability", r.account_code, `"${r.account_name}"`, (r.amount_cents / 100).toFixed(2)]),
        ...activeBs.long_term_liability_rows.map((r) => ["Long-Term Liability", r.account_code, `"${r.account_name}"`, (r.amount_cents / 100).toFixed(2)]),
        ...activeBs.equity_rows.map((r) => ["Equity", r.account_code, `"${r.account_name}"`, (r.amount_cents / 100).toFixed(2)]),
      ];
      downloadCsv(`balance-sheet-${asOfDate}.csv`, headers, lines);
    } else if (reportTab === "AR_AGING" && activeAr) {
      const headers = ["Customer", "Current", "1-30 Days", "31-60 Days", "61-90 Days", "90+ Days", "Total"];
      const lines = activeAr.customer_rows.map((r) => [
        `"${r.customer_name}"`,
        (r.current_cents / 100).toFixed(2),
        (r.days_1_30_cents / 100).toFixed(2),
        (r.days_31_60_cents / 100).toFixed(2),
        (r.days_61_90_cents / 100).toFixed(2),
        (r.over_90_cents / 100).toFixed(2),
        (r.total_balance_cents / 100).toFixed(2),
      ]);
      downloadCsv(`ar-aging-${asOfDate}.csv`, headers, lines);
    } else if (reportTab === "AP_AGING" && activeAp) {
      const headers = ["Vendor", "Current", "1-30 Days", "31-60 Days", "61-90 Days", "90+ Days", "Total"];
      const lines = activeAp.vendor_rows.map((r) => [
        `"${r.vendor_name}"`,
        (r.current_cents / 100).toFixed(2),
        (r.days_1_30_cents / 100).toFixed(2),
        (r.days_31_60_cents / 100).toFixed(2),
        (r.days_61_90_cents / 100).toFixed(2),
        (r.over_90_cents / 100).toFixed(2),
        (r.total_balance_cents / 100).toFixed(2),
      ]);
      downloadCsv(`ap-aging-${asOfDate}.csv`, headers, lines);
    } else if (reportTab === "TB" && activeTb) {
      const headers = [
        "Account Code",
        "Account Name",
        "Type",
        "Subtype",
        "Normal Balance",
        "Debit Balance ($)",
        "Credit Balance ($)",
      ];
      const lines = activeTb.rows.map((r) => [
        r.account_code,
        `"${r.account_name.replace(/"/g, '""')}"`,
        r.account_type,
        r.account_subtype,
        r.normal_balance,
        (r.debit_balance_cents / 100).toFixed(2),
        (r.credit_balance_cents / 100).toFixed(2),
      ]);
      downloadCsv(`trial-balance-${asOfDate}.csv`, headers, lines);
    }
  };

  const handleExportExcel = () => {
    if (reportTab === "PNL" && activePnl) {
      const headers = ["Section", "Code", "Account Name", "Amount", "% of Income"];
      const rows: (string | number)[][] = [
        ...activePnl.income_rows.map((r) => [
          "Income",
          r.account_code,
          r.account_name,
          Number((r.amount_cents / 100).toFixed(2)),
          `${(r.pct_of_income_bps / 100).toFixed(2)}%`,
        ]),
        ...activePnl.expense_rows.map((r) => [
          "Expense",
          r.account_code,
          r.account_name,
          Number((r.amount_cents / 100).toFixed(2)),
          `${(r.pct_of_income_bps / 100).toFixed(2)}%`,
        ]),
        [
          "NET INCOME",
          "",
          "",
          Number((activePnl.net_income_cents / 100).toFixed(2)),
          "",
        ],
      ];
      exportToExcel(
        `profit-and-loss-${basis.toLowerCase()}-${startDate}-to-${endDate}.xls`,
        "ProfitAndLoss",
        headers,
        rows
      );
    } else if (reportTab === "BS" && activeBs) {
      const headers = ["Section", "Code", "Account Name", "Balance"];
      const rows: (string | number)[][] = [
        ...activeBs.current_asset_rows.map((r) => ["Current Asset", r.account_code, r.account_name, Number((r.amount_cents / 100).toFixed(2))]),
        ...activeBs.fixed_asset_rows.map((r) => ["Fixed Asset", r.account_code, r.account_name, Number((r.amount_cents / 100).toFixed(2))]),
        ...activeBs.current_liability_rows.map((r) => ["Current Liability", r.account_code, r.account_name, Number((r.amount_cents / 100).toFixed(2))]),
        ...activeBs.long_term_liability_rows.map((r) => ["Long-Term Liability", r.account_code, r.account_name, Number((r.amount_cents / 100).toFixed(2))]),
        ...activeBs.equity_rows.map((r) => ["Equity", r.account_code, r.account_name, Number((r.amount_cents / 100).toFixed(2))]),
      ];
      exportToExcel(`balance-sheet-${asOfDate}.xls`, "BalanceSheet", headers, rows);
    } else if (reportTab === "TB" && activeTb) {
      const headers = ["Code", "Account Name", "Type", "Subtype", "Debit", "Credit"];
      const rows = activeTb.rows.map((r) => [
        r.account_code,
        r.account_name,
        r.account_type,
        r.account_subtype,
        Number((r.debit_balance_cents / 100).toFixed(2)),
        Number((r.credit_balance_cents / 100).toFixed(2)),
      ]);
      exportToExcel(`trial-balance-${asOfDate}.xls`, "TrialBalance", headers, rows);
    } else if (reportTab === "CF" && activeCf) {
      const headers = ["Activity", "Item", "Amount"];
      const rows: (string | number)[][] = [
        ["Summary", "Net Income", Number((activeCf.net_income_cents / 100).toFixed(2))],
        ...activeCf.operating_adjustments.map((i) => [
          "Operating",
          i.account_name,
          Number((i.amount_cents / 100).toFixed(2)),
        ]),
        ...activeCf.investing_activities.map((i) => [
          "Investing",
          i.account_name,
          Number((i.amount_cents / 100).toFixed(2)),
        ]),
        ...activeCf.financing_activities.map((i) => [
          "Financing",
          i.account_name,
          Number((i.amount_cents / 100).toFixed(2)),
        ]),
        ["Summary", "Ending Cash", Number((activeCf.ending_cash_cents / 100).toFixed(2))],
      ];
      exportToExcel(`cash-flow-${startDate}-to-${endDate}.xls`, "CashFlow", headers, rows);
    } else if (reportTab === "AR_AGING" && activeAr) {
      const headers = ["Customer", "Current", "1-30", "31-60", "61-90", "90+", "Total"];
      const rows = activeAr.customer_rows.map((r) => [
        r.customer_name,
        Number((r.current_cents / 100).toFixed(2)),
        Number((r.days_1_30_cents / 100).toFixed(2)),
        Number((r.days_31_60_cents / 100).toFixed(2)),
        Number((r.days_61_90_cents / 100).toFixed(2)),
        Number((r.over_90_cents / 100).toFixed(2)),
        Number((r.total_balance_cents / 100).toFixed(2)),
      ]);
      exportToExcel(`ar-aging-${asOfDate}.xls`, "ARAging", headers, rows);
    } else if (reportTab === "AP_AGING" && activeAp) {
      const headers = ["Vendor", "Current", "1-30", "31-60", "61-90", "90+", "Total"];
      const rows = activeAp.vendor_rows.map((r) => [
        r.vendor_name,
        Number((r.current_cents / 100).toFixed(2)),
        Number((r.days_1_30_cents / 100).toFixed(2)),
        Number((r.days_31_60_cents / 100).toFixed(2)),
        Number((r.days_61_90_cents / 100).toFixed(2)),
        Number((r.over_90_cents / 100).toFixed(2)),
        Number((r.total_balance_cents / 100).toFixed(2)),
      ]);
      exportToExcel(`ap-aging-${asOfDate}.xls`, "APAging", headers, rows);
    } else {
      exportCsv();
    }
  };

  const usesDateRange =
    reportTab === "PNL" ||
    reportTab === "PNL_CLASS" ||
    reportTab === "JOB_PROFITABILITY" ||
    reportTab === "CF" ||
    reportTab === "GL";

  const rq = reportSearch.trim().toLowerCase();
  const filterStmtRows = (rows: StatementAccountRow[]) =>
    !rq
      ? rows
      : rows.filter(
          (r) =>
            r.account_code.toLowerCase().includes(rq) ||
            r.account_name.toLowerCase().includes(rq) ||
            formatCents(r.amount_cents).toLowerCase().includes(rq)
        );

  return (
    <div className="space-y-6">
      {/* Control Header */}
      <div className="bg-slate-900/90 border border-slate-800 rounded-xl p-5 space-y-4">
        <div className="flex flex-col xl:flex-row xl:items-center xl:justify-between gap-4">
          {/* 9 Report Tabs */}
          <div className="flex flex-wrap items-center gap-1.5">
            <button
              onClick={() => setReportTab("PNL")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "PNL"
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-800 text-slate-300 hover:bg-slate-700"
              }`}
            >
              <TrendingUp className="w-3.5 h-3.5" />
              Profit &amp; Loss
            </button>
            <button
              onClick={() => setReportTab("BUDGET_VS_ACTUAL")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "BUDGET_VS_ACTUAL"
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-800 text-slate-300 hover:bg-slate-700"
              }`}
            >
              <GitCompareArrows className="w-3.5 h-3.5" />
              Budget vs. Actual
            </button>
            <button
              onClick={() => setReportTab("PNL_CLASS")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "PNL_CLASS"
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-800 text-slate-300 hover:bg-slate-700"
              }`}
            >
              <Layers className="w-3.5 h-3.5" />
              P&amp;L by Class
            </button>
            <button
              onClick={() => setReportTab("JOB_PROFITABILITY")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "JOB_PROFITABILITY"
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-800 text-slate-300 hover:bg-slate-700"
              }`}
            >
              <Briefcase className="w-3.5 h-3.5" />
              Job Profitability
            </button>
            <button
              onClick={() => setReportTab("BS")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "BS"
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-800 text-slate-300 hover:bg-slate-700"
              }`}
            >
              <BarChart3 className="w-3.5 h-3.5" />
              Balance Sheet
            </button>
            <button
              onClick={() => setReportTab("CF")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "CF"
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-800 text-slate-300 hover:bg-slate-700"
              }`}
            >
              <Wallet className="w-3.5 h-3.5" />
              Cash Flows
            </button>
            <button
              onClick={() => setReportTab("AR_AGING")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "AR_AGING"
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-800 text-slate-300 hover:bg-slate-700"
              }`}
            >
              <Clock className="w-3.5 h-3.5" />
              A/R Aging
            </button>
            <button
              onClick={() => setReportTab("AP_AGING")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "AP_AGING"
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-800 text-slate-300 hover:bg-slate-700"
              }`}
            >
              <Clock className="w-3.5 h-3.5" />
              A/P Aging
            </button>
            <button
              onClick={() => setReportTab("TB")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "TB"
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-800 text-slate-300 hover:bg-slate-700"
              }`}
            >
              <FileSpreadsheet className="w-3.5 h-3.5" />
              Trial Balance
            </button>
            <button
              onClick={() => setReportTab("GL")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "GL"
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-800 text-slate-300 hover:bg-slate-700"
              }`}
            >
              <Database className="w-3.5 h-3.5" />
              General Ledger
            </button>
            {(
              [
                { id: "PNL_PERIOD", label: "P&L by Month/Qtr" },
                { id: "SALES_CUSTOMER", label: "Sales by Customer" },
                { id: "SALES_ITEM", label: "Sales by Item" },
                { id: "OPEN_INVOICES", label: "Open Invoices" },
                { id: "UNPAID_BILLS", label: "Unpaid Bills" },
                { id: "STOCK_STATUS", label: "Stock Status" },
                { id: "UNBILLED_COSTS", label: "Unbilled Job Costs" },
                { id: "TX_LIST", label: "Tx List / Voided" },
                { id: "AUDIT_TRAIL", label: "Audit Trail" },
                { id: "MEMORIZED", label: "Memorized Reports" },
              ] as { id: ExtendedReportTab; label: string }[]
            ).map((tab) => (
              <button
                key={tab.id}
                onClick={() => setReportTab(tab.id)}
                className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                  reportTab === tab.id
                    ? "bg-emerald-500 text-slate-950"
                    : "bg-slate-800 text-slate-300 hover:bg-slate-700"
                }`}
              >
                {tab.label}
              </button>
            ))}
            <button
              onClick={() => setReportTab("TAX_CPA")}
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                reportTab === "TAX_CPA"
                  ? "bg-amber-500 text-slate-950"
                  : "bg-slate-800 text-amber-300 hover:bg-slate-700"
              }`}
            >
              Tax &amp; CPA Pack (1099 / .TXF / ZIP)
            </button>
          </div>

          {/* Right Controls: Search + Accrual/Cash + YoY Compare + SQLite/DuckDB + Dates */}
          <div className="flex flex-wrap items-center gap-2.5">
            <div className="relative w-52">
              <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={reportSearch}
                onChange={(e) => setReportSearch(e.target.value)}
                placeholder="Search report rows, code, $..."
                className="w-full pl-8 pr-7 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
              />
              {reportSearch && (
                <button
                  type="button"
                  onClick={() => setReportSearch("")}
                  className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              )}
            </div>
            {(reportTab === "PNL" || reportTab === "BS") && (
              <>
                <button
                  type="button"
                  onClick={() => setComparePriorPeriod((v) => !v)}
                  className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-semibold border transition cursor-pointer ${
                    comparePriorPeriod
                      ? "bg-emerald-500/20 text-emerald-300 border-emerald-500/40"
                      : "bg-slate-950 text-slate-400 border-slate-800 hover:text-slate-200"
                  }`}
                >
                  <GitCompareArrows className="w-3.5 h-3.5" />
                  YoY / Prior Period ($ &amp; %)
                </button>
                <div className="inline-flex items-center p-1 rounded-xl bg-slate-950 border border-slate-800">
                  <button
                    onClick={() => setBasis("Accrual")}
                    className={`px-2.5 py-1 rounded-lg text-xs font-semibold transition cursor-pointer ${
                      basis === "Accrual"
                        ? "bg-emerald-500 text-slate-950"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Accrual Basis
                  </button>
                  <button
                    onClick={() => setBasis("Cash")}
                    className={`px-2.5 py-1 rounded-lg text-xs font-semibold transition cursor-pointer ${
                      basis === "Cash"
                        ? "bg-emerald-500 text-slate-950"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Cash Basis
                  </button>
                </div>
              </>
            )}

            <div className="inline-flex items-center p-1 rounded-xl bg-slate-950 border border-slate-800">
              <button
                onClick={() => setEngine("Sqlite")}
                className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                  engine === "Sqlite"
                    ? "bg-sky-500 text-slate-950"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                <Database className="w-3.5 h-3.5" />
                SQLite
              </button>
              <button
                onClick={() => setEngine("DuckDb")}
                className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                  engine === "DuckDb"
                    ? "bg-amber-400 text-slate-950"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                <Zap className="w-3.5 h-3.5" />
                DuckDB
              </button>
            </div>

            {usesDateRange ? (
              <div className="flex items-center gap-2 bg-slate-950 border border-slate-800 rounded-lg px-3 py-1.5">
                <input
                  type="date"
                  value={startDate}
                  onChange={(e) => setStartDate(e.target.value)}
                  className="bg-transparent text-xs text-slate-100 focus:outline-none"
                />
                <span className="text-xs text-slate-500">to</span>
                <input
                  type="date"
                  value={endDate}
                  onChange={(e) => setEndDate(e.target.value)}
                  className="bg-transparent text-xs text-slate-100 focus:outline-none"
                />
              </div>
            ) : (
              <div className="flex items-center gap-2 bg-slate-950 border border-slate-800 rounded-lg px-3 py-1.5">
                <span className="text-xs text-slate-400">As of:</span>
                <input
                  type="date"
                  value={asOfDate}
                  onChange={(e) => setAsOfDate(e.target.value)}
                  className="bg-transparent text-xs text-slate-100 focus:outline-none"
                />
              </div>
            )}

            <button
              onClick={runReports}
              className="p-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-300 cursor-pointer"
              title="Re-execute SQLite & DuckDB Queries"
            >
              <RefreshCw
                className={`w-4 h-4 ${loading ? "animate-spin" : ""}`}
              />
            </button>

            <button
              onClick={exportCsv}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 cursor-pointer"
            >
              <Download className="w-3.5 h-3.5 text-emerald-400" />
              CSV
            </button>
            <button
              onClick={handleExportExcel}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-sky-300 cursor-pointer"
            >
              <FileSpreadsheet className="w-3.5 h-3.5 text-sky-400" />
              Excel
            </button>
          </div>
        </div>

        {/* Dual-Engine Benchmark & Parity Strip */}
        <div className="grid grid-cols-1 md:grid-cols-3 gap-3 pt-2 border-t border-slate-800/80 text-xs">
          <div className="p-3 rounded-lg bg-slate-950/70 border border-slate-800 flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Database className="w-4 h-4 text-sky-400" />
              <span className="text-slate-300 font-medium">
                SQLite Engine Query Time
              </span>
            </div>
            <span className="font-mono font-semibold text-sky-300">
              {sqliteTimeUs ?? 0} µs
            </span>
          </div>

          <div className="p-3 rounded-lg bg-slate-950/70 border border-slate-800 flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Zap className="w-4 h-4 text-amber-400" />
              <span className="text-slate-300 font-medium">
                DuckDB OLAP Query Time
              </span>
            </div>
            <span className="font-mono font-semibold text-amber-300">
              {duckdbTimeUs ?? 0} µs
            </span>
          </div>

          <div className="p-3 rounded-lg bg-emerald-950/40 border border-emerald-800/50 flex items-center justify-between">
            <div className="flex items-center gap-2">
              <CheckCircle2 className="w-4 h-4 text-emerald-400" />
              <span className="text-emerald-200 font-medium">
                SQLite ↔ DuckDB Parity
              </span>
            </div>
            <span className="font-mono font-semibold text-emerald-300">
              {enginesMatch ? "100% Verified Match" : "Syncing..."}
            </span>
          </div>
        </div>
      </div>

      {/* 1. PROFIT & LOSS (INCOME STATEMENT) */}
      {reportTab === "PNL" && activePnl && (
        <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
          <div className="px-6 py-4 bg-slate-950/70 border-b border-slate-800 flex flex-wrap items-center justify-between gap-4">
            <div>
              <h3 className="text-base font-bold text-slate-100">
                Profit &amp; Loss Statement ({activePnl.basis} Basis)
              </h3>
              <p className="text-xs text-slate-400">
                Period {activePnl.start_date} through {activePnl.end_date} ·
                Click any account row to QuickZoom transactions
              </p>
            </div>
            <div className="text-right">
              <div className="text-[10px] uppercase tracking-wider text-slate-400">
                Net Income
              </div>
              <div
                className={`text-lg font-mono font-bold ${
                  activePnl.net_income_cents >= 0
                    ? "text-emerald-400"
                    : "text-rose-400"
                }`}
              >
                {formatCents(activePnl.net_income_cents)}
              </div>
            </div>
          </div>

          <div className="p-6 space-y-6">
            {/* Ordinary Income / Revenue */}
            <StatementSection
              title="Ordinary Income / Revenue"
              rows={filterStmtRows(activePnl.income_rows)}
              priorRows={comparePriorPeriod ? priorPnl?.income_rows : undefined}
              totalLabel="Total Income"
              totalCents={activePnl.total_income_cents}
              priorTotalCents={
                comparePriorPeriod ? priorPnl?.total_income_cents : undefined
              }
              showPctOfIncome
              onOpenRegister={onOpenRegister}
              onQuickZoomAccount={
                onQuickZoomAccount
                  ? (id, label) =>
                      onQuickZoomAccount(id, label, startDate, endDate)
                  : undefined
              }
            />

            {/* Cost of Goods Sold */}
            {activePnl.cogs_rows.length > 0 && (
              <StatementSection
                title="Cost of Goods Sold (COGS)"
                rows={filterStmtRows(activePnl.cogs_rows)}
                priorRows={comparePriorPeriod ? priorPnl?.cogs_rows : undefined}
                totalLabel="Total COGS"
                totalCents={activePnl.total_cogs_cents}
                priorTotalCents={
                  comparePriorPeriod ? priorPnl?.total_cogs_cents : undefined
                }
                showPctOfIncome
                onOpenRegister={onOpenRegister}
                onQuickZoomAccount={
                  onQuickZoomAccount
                    ? (id, label) =>
                        onQuickZoomAccount(id, label, startDate, endDate)
                    : undefined
                }
              />
            )}

            {/* Gross Profit Banner */}
            <div className="px-4 py-3 rounded-lg bg-slate-950 border border-slate-800 flex items-center justify-between">
              <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Gross Profit
              </span>
              <span className="font-mono text-sm font-bold text-emerald-400">
                {formatCents(activePnl.gross_profit_cents)}
              </span>
            </div>

            {/* Operating Expenses */}
            <StatementSection
              title="Operating Expenses"
              rows={filterStmtRows(activePnl.expense_rows)}
              priorRows={comparePriorPeriod ? priorPnl?.expense_rows : undefined}
              totalLabel="Total Operating Expenses"
              totalCents={activePnl.total_expense_cents}
              priorTotalCents={
                comparePriorPeriod ? priorPnl?.total_expense_cents : undefined
              }
              showPctOfIncome
              onOpenRegister={onOpenRegister}
              onQuickZoomAccount={
                onQuickZoomAccount
                  ? (id, label) =>
                      onQuickZoomAccount(id, label, startDate, endDate)
                  : undefined
              }
            />

            {/* Net Ordinary Income */}
            <div className="px-4 py-3 rounded-lg bg-slate-950 border border-slate-800 flex items-center justify-between">
              <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Net Ordinary Operating Income
              </span>
              <span className="font-mono text-sm font-bold text-sky-400">
                {formatCents(activePnl.net_ordinary_income_cents)}
              </span>
            </div>

            {/* Other Income / Other Expense if present */}
            {activePnl.other_income_rows.length > 0 && (
              <StatementSection
                title="Other Income"
                rows={filterStmtRows(activePnl.other_income_rows)}
                priorRows={
                  comparePriorPeriod ? priorPnl?.other_income_rows : undefined
                }
                totalLabel="Total Other Income"
                totalCents={activePnl.total_other_income_cents}
                priorTotalCents={
                  comparePriorPeriod
                    ? priorPnl?.total_other_income_cents
                    : undefined
                }
                showPctOfIncome
                onOpenRegister={onOpenRegister}
                onQuickZoomAccount={
                  onQuickZoomAccount
                    ? (id, label) =>
                        onQuickZoomAccount(id, label, startDate, endDate)
                    : undefined
                }
              />
            )}
            {activePnl.other_expense_rows.length > 0 && (
              <StatementSection
                title="Other Expense"
                rows={filterStmtRows(activePnl.other_expense_rows)}
                priorRows={
                  comparePriorPeriod ? priorPnl?.other_expense_rows : undefined
                }
                totalLabel="Total Other Expense"
                totalCents={activePnl.total_other_expense_cents}
                priorTotalCents={
                  comparePriorPeriod
                    ? priorPnl?.total_other_expense_cents
                    : undefined
                }
                showPctOfIncome
                onOpenRegister={onOpenRegister}
                onQuickZoomAccount={
                  onQuickZoomAccount
                    ? (id, label) =>
                        onQuickZoomAccount(id, label, startDate, endDate)
                    : undefined
                }
              />
            )}

            {/* Bottom-Line Net Income */}
            <div className="px-5 py-4 rounded-xl bg-emerald-950/30 border-2 border-emerald-500/40 flex flex-wrap items-center justify-between gap-4">
              <span className="text-sm font-bold uppercase tracking-wider text-white">
                Net Income ({activePnl.basis} Basis)
              </span>
              <div className="flex items-center gap-5 font-mono">
                {comparePriorPeriod && priorPnl && (
                  <span className="text-xs text-slate-300">
                    Prior: {formatCents(priorPnl.net_income_cents)} · Δ{" "}
                    {formatCents(
                      activePnl.net_income_cents - priorPnl.net_income_cents
                    )}
                  </span>
                )}
                <span className="text-base font-bold text-emerald-400 underline decoration-double">
                  {formatCents(activePnl.net_income_cents)}
                </span>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* 1A-2. PROFIT & LOSS: BUDGET VS. ACTUAL (PHASE 13) */}
      {reportTab === "BUDGET_VS_ACTUAL" && activeBva && (
        <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
          <div className="px-6 py-4 bg-slate-950/70 border-b border-slate-800 flex flex-wrap items-center justify-between gap-4">
            <div>
              <h3 className="text-base font-bold text-slate-100">
                Profit &amp; Loss: Budget vs. Actual (FY {activeBva.fiscal_year})
              </h3>
              <p className="text-xs text-slate-400">
                Engine: {activeBva.engine} · Compares actual YTD posted GL
                activity against 12-month account budgets with $ Variance &amp;
                % of Budget
              </p>
            </div>
            <div className="flex items-center gap-4 text-xs font-mono">
              <div className="px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-800">
                <span className="text-slate-400 mr-1.5">Actual Net:</span>
                <span className="font-bold text-emerald-400">
                  {formatCents(activeBva.actual_net_income_cents)}
                </span>
              </div>
              <div className="px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-800">
                <span className="text-slate-400 mr-1.5">Budget Net:</span>
                <span className="font-bold text-sky-400">
                  {formatCents(activeBva.budget_net_income_cents)}
                </span>
              </div>
              <div className="px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-800">
                <span className="text-slate-400 mr-1.5">Variance:</span>
                <span
                  className={`font-bold ${
                    activeBva.actual_net_income_cents -
                      activeBva.budget_net_income_cents >=
                    0
                      ? "text-emerald-400"
                      : "text-rose-400"
                  }`}
                >
                  {formatCents(
                    activeBva.actual_net_income_cents -
                      activeBva.budget_net_income_cents
                  )}
                </span>
              </div>
            </div>
          </div>

          <div className="p-6 space-y-6">
            <div>
              <h4 className="text-xs font-bold uppercase tracking-wider text-emerald-400 mb-2">
                Revenue Accounts — Actual vs. Budget
              </h4>
              <div className="overflow-x-auto rounded-lg border border-slate-800">
                <table className="w-full text-xs text-left">
                  <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                    <tr>
                      <th className="py-2.5 px-3">Account</th>
                      <th className="py-2.5 px-3 text-right">Actual ($)</th>
                      <th className="py-2.5 px-3 text-right">Budget ($)</th>
                      <th className="py-2.5 px-3 text-right">$ Over/Under Budget</th>
                      <th className="py-2.5 px-3 text-right">% of Budget</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {activeBva.income_rows.map((r) => (
                      <tr
                        key={r.account_id}
                        onClick={() => onOpenRegister(r.account_id)}
                        className="hover:bg-slate-800/40 cursor-pointer"
                      >
                        <td className="py-2 px-3 font-medium text-white">
                          <span className="font-mono text-emerald-400 mr-2">
                            {r.account_code}
                          </span>
                          {r.account_name}
                        </td>
                        <td className="py-2 px-3 text-right font-mono text-slate-100">
                          {formatCents(r.actual_cents)}
                        </td>
                        <td className="py-2 px-3 text-right font-mono text-slate-400">
                          {formatCents(r.budget_cents)}
                        </td>
                        <td
                          className={`py-2 px-3 text-right font-mono font-semibold ${
                            r.variance_cents >= 0
                              ? "text-emerald-400"
                              : "text-rose-400"
                          }`}
                        >
                          {r.variance_cents >= 0 ? "+" : ""}
                          {formatCents(r.variance_cents)}
                        </td>
                        <td className="py-2 px-3 text-right font-mono text-sky-400">
                          {(r.pct_of_budget_bps / 100).toFixed(1)}%
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>

            <div>
              <h4 className="text-xs font-bold uppercase tracking-wider text-amber-400 mb-2">
                Expense Accounts — Actual vs. Budget
              </h4>
              <div className="overflow-x-auto rounded-lg border border-slate-800">
                <table className="w-full text-xs text-left">
                  <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                    <tr>
                      <th className="py-2.5 px-3">Account</th>
                      <th className="py-2.5 px-3 text-right">Actual ($)</th>
                      <th className="py-2.5 px-3 text-right">Budget ($)</th>
                      <th className="py-2.5 px-3 text-right">$ Over/Under Budget</th>
                      <th className="py-2.5 px-3 text-right">% of Budget</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {activeBva.expense_rows.map((r) => (
                      <tr
                        key={r.account_id}
                        onClick={() => onOpenRegister(r.account_id)}
                        className="hover:bg-slate-800/40 cursor-pointer"
                      >
                        <td className="py-2 px-3 font-medium text-white">
                          <span className="font-mono text-amber-400 mr-2">
                            {r.account_code}
                          </span>
                          {r.account_name}
                        </td>
                        <td className="py-2 px-3 text-right font-mono text-slate-100">
                          {formatCents(r.actual_cents)}
                        </td>
                        <td className="py-2 px-3 text-right font-mono text-slate-400">
                          {formatCents(r.budget_cents)}
                        </td>
                        <td
                          className={`py-2 px-3 text-right font-mono font-semibold ${
                            r.variance_cents <= 0
                              ? "text-emerald-400"
                              : "text-rose-400"
                          }`}
                        >
                          {r.variance_cents >= 0 ? "+" : ""}
                          {formatCents(r.variance_cents)}
                        </td>
                        <td className="py-2 px-3 text-right font-mono text-sky-400">
                          {(r.pct_of_budget_bps / 100).toFixed(1)}%
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* 1B. PROFIT & LOSS BY CLASS (MULTI-COLUMN MATRIX) */}
      {reportTab === "PNL_CLASS" && activePnlClass && (
        <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
          <div className="px-6 py-4 bg-slate-950/70 border-b border-slate-800 flex flex-wrap items-center justify-between gap-4">
            <div>
              <h3 className="text-base font-bold text-slate-100">
                Profit &amp; Loss by Class ({activePnlClass.start_date} through{" "}
                {activePnlClass.end_date})
              </h3>
              <p className="text-xs text-slate-400">
                Multi-column departmental / location operating performance matrix
                with Unclassified &amp; Total columns
              </p>
            </div>
            <div className="text-right">
              <div className="text-[10px] uppercase tracking-wider text-slate-400">
                Grand Total Net Income
              </div>
              <div className="text-lg font-mono font-bold text-emerald-400">
                {formatCents(activePnlClass.total_net_income_cents)}
              </div>
            </div>
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse text-xs">
              <thead>
                <tr className="bg-slate-950 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                  <th className="py-3 px-4">Account</th>
                  {activePnlClass.class_names.map((col) => (
                    <th key={col} className="py-3 px-3 text-right">
                      {col}
                    </th>
                  ))}
                  <th className="py-3 px-3 text-right text-slate-400">
                    Unclassified
                  </th>
                  <th className="py-3 px-4 text-right text-emerald-300">
                    TOTAL
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {/* INCOME HEADER */}
                <tr className="bg-slate-950/60">
                  <td
                    colSpan={activePnlClass.class_names.length + 3}
                    className="py-2 px-4 font-bold uppercase tracking-wider text-emerald-400 text-[11px]"
                  >
                    Income / Revenue
                  </td>
                </tr>
                {activePnlClass.income_rows
                  .filter(
                    (r) =>
                      !rq ||
                      r.account_code.toLowerCase().includes(rq) ||
                      r.account_name.toLowerCase().includes(rq)
                  )
                  .map((r) => (
                    <tr
                      key={r.account_id}
                      onClick={() => onOpenRegister(r.account_id)}
                      className="hover:bg-slate-800/40 cursor-pointer"
                    >
                      <td className="py-2.5 px-4">
                        <span className="font-mono text-emerald-400 mr-2">
                          {r.account_code}
                        </span>
                        <span className="text-slate-100 font-medium">
                          {r.account_name}
                        </span>
                      </td>
                      {activePnlClass.class_names.map((col, idx) => (
                        <td
                          key={col}
                          className="py-2.5 px-3 text-right font-mono text-slate-200"
                        >
                          {formatCents(r.class_amounts_cents[idx] || 0)}
                        </td>
                      ))}
                      <td className="py-2.5 px-3 text-right font-mono text-slate-400">
                        {formatCents(r.unclassified_cents)}
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono font-bold text-slate-100">
                        {formatCents(r.total_cents)}
                      </td>
                    </tr>
                  ))}
                <tr className="bg-slate-950 font-bold">
                  <td className="py-2.5 px-4 text-slate-200">Total Income</td>
                  {activePnlClass.class_names.map((col, idx) => (
                    <td
                      key={col}
                      className="py-2.5 px-3 text-right font-mono text-emerald-300"
                    >
                      {formatCents(
                        activePnlClass.class_income_totals_cents[idx] || 0
                      )}
                    </td>
                  ))}
                  <td className="py-2.5 px-3 text-right font-mono text-emerald-300/75">
                    {formatCents(activePnlClass.unclassified_income_cents)}
                  </td>
                  <td className="py-2.5 px-4 text-right font-mono text-emerald-400">
                    {formatCents(activePnlClass.total_income_cents)}
                  </td>
                </tr>

                {/* EXPENSE & COGS HEADER */}
                <tr className="bg-slate-950/60">
                  <td
                    colSpan={activePnlClass.class_names.length + 3}
                    className="py-2 px-4 font-bold uppercase tracking-wider text-amber-400 text-[11px]"
                  >
                    COGS &amp; Operating Expenses
                  </td>
                </tr>
                {activePnlClass.expense_rows
                  .filter(
                    (r) =>
                      !rq ||
                      r.account_code.toLowerCase().includes(rq) ||
                      r.account_name.toLowerCase().includes(rq)
                  )
                  .map((r) => (
                    <tr
                      key={r.account_id}
                      onClick={() => onOpenRegister(r.account_id)}
                      className="hover:bg-slate-800/40 cursor-pointer"
                    >
                      <td className="py-2.5 px-4">
                        <span className="font-mono text-emerald-400 mr-2">
                          {r.account_code}
                        </span>
                        <span className="text-slate-100 font-medium">
                          {r.account_name}
                        </span>
                      </td>
                      {activePnlClass.class_names.map((col, idx) => (
                        <td
                          key={col}
                          className="py-2.5 px-3 text-right font-mono text-slate-200"
                        >
                          {formatCents(r.class_amounts_cents[idx] || 0)}
                        </td>
                      ))}
                      <td className="py-2.5 px-3 text-right font-mono text-slate-400">
                        {formatCents(r.unclassified_cents)}
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono font-bold text-slate-100">
                        {formatCents(r.total_cents)}
                      </td>
                    </tr>
                  ))}
                <tr className="bg-slate-950 font-bold">
                  <td className="py-2.5 px-4 text-slate-200">Total Expenses</td>
                  {activePnlClass.class_names.map((col, idx) => (
                    <td
                      key={col}
                      className="py-2.5 px-3 text-right font-mono text-amber-300"
                    >
                      {formatCents(
                        activePnlClass.class_expense_totals_cents[idx] || 0
                      )}
                    </td>
                  ))}
                  <td className="py-2.5 px-3 text-right font-mono text-amber-300/75">
                    {formatCents(activePnlClass.unclassified_expense_cents)}
                  </td>
                  <td className="py-2.5 px-4 text-right font-mono text-amber-400">
                    {formatCents(activePnlClass.total_expense_cents)}
                  </td>
                </tr>
              </tbody>
              <tfoot>
                <tr className="bg-emerald-950/40 border-t-2 border-emerald-500/40 font-bold text-xs">
                  <td className="py-3.5 px-4 uppercase tracking-wider text-white">
                    Net Income by Class
                  </td>
                  {activePnlClass.class_names.map((col, idx) => (
                    <td
                      key={col}
                      className="py-3.5 px-3 text-right font-mono text-emerald-300"
                    >
                      {formatCents(
                        activePnlClass.class_net_income_cents[idx] || 0
                      )}
                    </td>
                  ))}
                  <td className="py-3.5 px-3 text-right font-mono text-emerald-300/80">
                    {formatCents(activePnlClass.unclassified_net_income_cents)}
                  </td>
                  <td className="py-3.5 px-4 text-right font-mono text-emerald-400 underline decoration-double">
                    {formatCents(activePnlClass.total_net_income_cents)}
                  </td>
                </tr>
              </tfoot>
            </table>
          </div>
        </div>
      )}

      {/* 1C. JOB PROFITABILITY SUMMARY */}
      {reportTab === "JOB_PROFITABILITY" && activeJobProf && (
        <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
          <div className="px-6 py-4 bg-slate-950/70 border-b border-slate-800 flex flex-wrap items-center justify-between gap-4">
            <div>
              <h3 className="text-base font-bold text-slate-100">
                Job Profitability Summary ({activeJobProf.start_date} through{" "}
                {activeJobProf.end_date})
              </h3>
              <p className="text-xs text-slate-400">
                Customer:Job actual revenue vs. direct job costs (vendor bills,
                checks, credit cards) and gross margin (%)
              </p>
            </div>
            <div className="text-right">
              <div className="text-[10px] uppercase tracking-wider text-slate-400">
                Total Job Gross Profit
              </div>
              <div className="text-lg font-mono font-bold text-emerald-400">
                {formatCents(activeJobProf.total_profit_cents)}
              </div>
            </div>
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse text-xs">
              <thead>
                <tr className="bg-slate-950 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                  <th className="py-3 px-4">Customer : Job</th>
                  <th className="py-3 px-4">Company</th>
                  <th className="py-3 px-4 text-right">Act. Revenue ($)</th>
                  <th className="py-3 px-4 text-right">Direct Job Cost ($)</th>
                  <th className="py-3 px-4 text-right">Time Tracked Value</th>
                  <th className="py-3 px-4 text-right">Gross Profit ($)</th>
                  <th className="py-3 px-4 text-right">Gross Margin (%)</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {activeJobProf.rows
                  .filter(
                    (r) =>
                      !rq ||
                      r.customer_name.toLowerCase().includes(rq) ||
                      r.company_name.toLowerCase().includes(rq)
                  )
                  .map((r) => (
                    <tr key={r.customer_id} className="hover:bg-slate-800/40">
                      <td className="py-3 px-4 font-semibold text-slate-100">
                        {r.customer_name}
                      </td>
                      <td className="py-3 px-4 text-slate-400">
                        {r.company_name}
                      </td>
                      <td className="py-3 px-4 text-right font-mono text-emerald-300">
                        {formatCents(r.billed_revenue_cents)}
                      </td>
                      <td className="py-3 px-4 text-right font-mono text-amber-300">
                        {formatCents(r.direct_cost_cents)}
                      </td>
                      <td className="py-3 px-4 text-right font-mono text-slate-400">
                        {formatCents(r.billable_time_cents)}
                      </td>
                      <td
                        className={`py-3 px-4 text-right font-mono font-bold ${
                          r.gross_profit_cents >= 0
                            ? "text-emerald-400"
                            : "text-rose-400"
                        }`}
                      >
                        {formatCents(r.gross_profit_cents)}
                      </td>
                      <td className="py-3 px-4 text-right font-mono text-slate-200">
                        {(r.margin_bps / 100).toFixed(1)}%
                      </td>
                    </tr>
                  ))}
              </tbody>
              <tfoot>
                <tr className="bg-slate-950 border-t-2 border-slate-700 font-bold text-xs">
                  <td
                    colSpan={2}
                    className="py-3.5 px-4 uppercase tracking-wider text-slate-200"
                  >
                    Total All Customers &amp; Jobs
                  </td>
                  <td className="py-3.5 px-4 text-right font-mono text-emerald-400">
                    {formatCents(activeJobProf.total_revenue_cents)}
                  </td>
                  <td className="py-3.5 px-4 text-right font-mono text-amber-400">
                    {formatCents(activeJobProf.total_cost_cents)}
                  </td>
                  <td className="py-3.5 px-4 text-right font-mono text-slate-500">
                    —
                  </td>
                  <td className="py-3.5 px-4 text-right font-mono text-emerald-400 underline decoration-double">
                    {formatCents(activeJobProf.total_profit_cents)}
                  </td>
                  <td className="py-3.5 px-4 text-right font-mono text-slate-200">
                    {activeJobProf.total_revenue_cents > 0
                      ? `${((activeJobProf.total_profit_cents / activeJobProf.total_revenue_cents) * 100).toFixed(1)}%`
                      : "0.0%"}
                  </td>
                </tr>
              </tfoot>
            </table>
          </div>
        </div>
      )}

      {/* 2. BALANCE SHEET */}
      {reportTab === "BS" && activeBs && (
        <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
          <div className="px-6 py-4 bg-slate-950/70 border-b border-slate-800 flex flex-wrap items-center justify-between gap-4">
            <div>
              <h3 className="text-base font-bold text-slate-100">
                Balance Sheet — As of {activeBs.as_of_date} ({activeBs.basis}{" "}
                Basis)
              </h3>
              <p className="text-xs text-slate-400">
                QuickBooks Standard: Prior fiscal years roll into Retained
                Earnings; current YTD Net Income appears in Equity
              </p>
            </div>
            <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-emerald-500/15 border border-emerald-500/30 text-emerald-300 text-xs font-semibold">
              <CheckCircle2 className="w-4 h-4" />
              {activeBs.is_balanced
                ? "Assets = Liabilities + Equity (Balanced)"
                : "Discrepancy Detected"}
            </div>
          </div>

          <div className="p-6 grid grid-cols-1 lg:grid-cols-2 gap-6">
            {/* Left Column: ASSETS */}
            <div className="space-y-5">
              <div className="text-xs font-bold uppercase tracking-wider text-emerald-400 border-b border-slate-800 pb-2">
                Assets
              </div>

              <StatementSection
                title="Current Assets (Bank, A/R, Inventory)"
                rows={filterStmtRows(activeBs.current_asset_rows)}
                priorRows={
                  comparePriorPeriod ? priorBs?.current_asset_rows : undefined
                }
                totalLabel="Total Current Assets"
                totalCents={activeBs.total_current_assets_cents}
                priorTotalCents={
                  comparePriorPeriod
                    ? priorBs?.total_current_assets_cents
                    : undefined
                }
                onOpenRegister={onOpenRegister}
                onQuickZoomAccount={
                  onQuickZoomAccount
                    ? (id, label) =>
                        onQuickZoomAccount(id, label, undefined, asOfDate)
                    : undefined
                }
              />

              {activeBs.fixed_asset_rows.length > 0 && (
                <StatementSection
                  title="Fixed Assets (Property & Equipment)"
                  rows={filterStmtRows(activeBs.fixed_asset_rows)}
                  priorRows={
                    comparePriorPeriod ? priorBs?.fixed_asset_rows : undefined
                  }
                  totalLabel="Total Fixed Assets"
                  totalCents={activeBs.total_fixed_assets_cents}
                  priorTotalCents={
                    comparePriorPeriod
                      ? priorBs?.total_fixed_assets_cents
                      : undefined
                  }
                  onOpenRegister={onOpenRegister}
                  onQuickZoomAccount={
                    onQuickZoomAccount
                      ? (id, label) =>
                          onQuickZoomAccount(id, label, undefined, asOfDate)
                      : undefined
                  }
                />
              )}

              {activeBs.other_asset_rows.length > 0 && (
                <StatementSection
                  title="Other Assets"
                  rows={filterStmtRows(activeBs.other_asset_rows)}
                  priorRows={
                    comparePriorPeriod ? priorBs?.other_asset_rows : undefined
                  }
                  totalLabel="Total Other Assets"
                  totalCents={activeBs.total_other_assets_cents}
                  priorTotalCents={
                    comparePriorPeriod
                      ? priorBs?.total_other_assets_cents
                      : undefined
                  }
                  onOpenRegister={onOpenRegister}
                  onQuickZoomAccount={
                    onQuickZoomAccount
                      ? (id, label) =>
                          onQuickZoomAccount(id, label, undefined, asOfDate)
                      : undefined
                  }
                />
              )}

              <div className="px-4 py-3.5 rounded-xl bg-emerald-950/30 border-2 border-emerald-500/40 flex items-center justify-between">
                <span className="text-xs font-bold uppercase tracking-wider text-white">
                  Total Assets
                </span>
                <span className="font-mono text-base font-bold text-emerald-400 underline decoration-double">
                  {formatCents(activeBs.total_assets_cents)}
                </span>
              </div>
            </div>

            {/* Right Column: LIABILITIES & EQUITY */}
            <div className="space-y-5">
              <div className="text-xs font-bold uppercase tracking-wider text-sky-400 border-b border-slate-800 pb-2">
                Liabilities &amp; Equity
              </div>

              <StatementSection
                title="Current Liabilities (A/P, Credit Cards, Payroll)"
                rows={filterStmtRows(activeBs.current_liability_rows)}
                priorRows={
                  comparePriorPeriod
                    ? priorBs?.current_liability_rows
                    : undefined
                }
                totalLabel="Total Current Liabilities"
                totalCents={activeBs.total_current_liabilities_cents}
                priorTotalCents={
                  comparePriorPeriod
                    ? priorBs?.total_current_liabilities_cents
                    : undefined
                }
                onOpenRegister={onOpenRegister}
                onQuickZoomAccount={
                  onQuickZoomAccount
                    ? (id, label) =>
                        onQuickZoomAccount(id, label, undefined, asOfDate)
                    : undefined
                }
              />

              {activeBs.long_term_liability_rows.length > 0 && (
                <StatementSection
                  title="Long-Term Liabilities"
                  rows={filterStmtRows(activeBs.long_term_liability_rows)}
                  priorRows={
                    comparePriorPeriod
                      ? priorBs?.long_term_liability_rows
                      : undefined
                  }
                  totalLabel="Total Long-Term Liabilities"
                  totalCents={activeBs.total_long_term_liabilities_cents}
                  priorTotalCents={
                    comparePriorPeriod
                      ? priorBs?.total_long_term_liabilities_cents
                      : undefined
                  }
                  onOpenRegister={onOpenRegister}
                  onQuickZoomAccount={
                    onQuickZoomAccount
                      ? (id, label) =>
                          onQuickZoomAccount(id, label, undefined, asOfDate)
                      : undefined
                  }
                />
              )}

              <div className="px-4 py-2.5 rounded-lg bg-slate-950 border border-slate-800 flex items-center justify-between">
                <span className="text-xs font-bold uppercase tracking-wider text-slate-300">
                  Total Liabilities
                </span>
                <span className="font-mono text-sm font-bold text-slate-100">
                  {formatCents(activeBs.total_liabilities_cents)}
                </span>
              </div>

              {/* Equity Section with Dynamic Prior Retained Earnings + Current YTD Net Income */}
              <div className="rounded-xl border border-slate-800 bg-slate-950/40 overflow-hidden">
                <div className="px-4 py-2 bg-slate-950 border-b border-slate-800 text-xs font-bold uppercase tracking-wider text-slate-300">
                  Equity
                </div>
                <div className="divide-y divide-slate-800/60 text-xs">
                  {filterStmtRows(activeBs.equity_rows).map((row) => (
                    <div
                      key={row.account_id}
                      onClick={() =>
                        onQuickZoomAccount
                          ? onQuickZoomAccount(
                              row.account_id,
                              `${row.account_code} ${row.account_name}`,
                              undefined,
                              asOfDate
                            )
                          : onOpenRegister(row.account_id)
                      }
                      title="Click to QuickZoom transactions"
                      className="group px-4 py-2.5 flex items-center justify-between hover:bg-slate-800/40 cursor-pointer"
                    >
                      <div>
                        <span className="font-mono text-emerald-400 mr-2">
                          {row.account_code}
                        </span>
                        <span className="text-slate-200 font-medium group-hover:underline">
                          {row.account_name}
                        </span>
                      </div>
                      <span className="font-mono text-slate-100 group-hover:underline">
                        {formatCents(row.amount_cents)}
                      </span>
                    </div>
                  ))}

                  {activeBs.prior_retained_earnings_cents !== 0 && (
                    <div className="px-4 py-2.5 flex items-center justify-between bg-slate-900/30">
                      <span className="text-slate-300 italic">
                        Retained Earnings (Prior Fiscal Periods Rollover)
                      </span>
                      <span className="font-mono text-slate-200">
                        {formatCents(activeBs.prior_retained_earnings_cents)}
                      </span>
                    </div>
                  )}

                  <div
                    onClick={() => setReportTab("PNL")}
                    className="px-4 py-2.5 flex items-center justify-between bg-emerald-950/20 hover:bg-emerald-950/40 cursor-pointer"
                  >
                    <span className="text-emerald-300 font-semibold">
                      Net Income (Current Fiscal Year-to-Date)
                    </span>
                    <span className="font-mono font-bold text-emerald-400">
                      {formatCents(activeBs.net_income_ytd_cents)}
                    </span>
                  </div>

                  <div className="px-4 py-2.5 bg-slate-950 flex items-center justify-between font-bold">
                    <span className="text-slate-300">Total Equity</span>
                    <span className="font-mono text-slate-100">
                      {formatCents(activeBs.total_equity_cents)}
                    </span>
                  </div>
                </div>
              </div>

              <div className="px-4 py-3.5 rounded-xl bg-emerald-950/30 border-2 border-emerald-500/40 flex items-center justify-between">
                <span className="text-xs font-bold uppercase tracking-wider text-white">
                  Total Liabilities &amp; Equity
                </span>
                <span className="font-mono text-base font-bold text-emerald-400 underline decoration-double">
                  {formatCents(activeBs.total_liabilities_and_equity_cents)}
                </span>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* 3. STATEMENT OF CASH FLOWS */}
      {reportTab === "CF" && activeCf && (
        <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
          <div className="px-6 py-4 bg-slate-950/70 border-b border-slate-800 flex flex-wrap items-center justify-between gap-4">
            <div>
              <h3 className="text-base font-bold text-slate-100">
                Statement of Cash Flows ({activeCf.start_date} to{" "}
                {activeCf.end_date})
              </h3>
              <p className="text-xs text-slate-400">
                Indirect Method: Operating, Investing, &amp; Financing Cash
                Flows reconciled to Bank Ending Cash
              </p>
            </div>
            <div className="text-right">
              <div className="text-[10px] uppercase tracking-wider text-slate-400">
                Ending Cash Balance
              </div>
              <div className="text-lg font-mono font-bold text-emerald-400">
                {formatCents(activeCf.ending_cash_cents)}
              </div>
            </div>
          </div>

          <div className="p-6 space-y-5">
            {/* Operating Activities */}
            <div className="rounded-xl border border-slate-800 bg-slate-950/40 overflow-hidden">
              <div className="px-4 py-2.5 bg-slate-950 border-b border-slate-800 text-xs font-bold uppercase tracking-wider text-emerald-400">
                Operating Activities
              </div>
              <div className="divide-y divide-slate-800/60 text-xs">
                <div className="px-4 py-2.5 flex items-center justify-between font-semibold">
                  <span className="text-slate-200">Net Income</span>
                  <span className="font-mono text-emerald-400">
                    {formatCents(activeCf.net_income_cents)}
                  </span>
                </div>
                {filterStmtRows(activeCf.operating_adjustments).map((row) => (
                  <div
                    key={row.account_id}
                    onClick={() => onOpenRegister(row.account_id)}
                    className="px-4 py-2.5 flex items-center justify-between hover:bg-slate-800/40 cursor-pointer"
                  >
                    <div>
                      <span className="font-mono text-emerald-400 mr-2">
                        {row.account_code}
                      </span>
                      <span className="text-slate-300">{row.account_name}</span>
                    </div>
                    <span className="font-mono text-slate-200">
                      {formatCents(row.amount_cents)}
                    </span>
                  </div>
                ))}
                <div className="px-4 py-2.5 bg-slate-950 flex items-center justify-between font-bold">
                  <span className="text-slate-200">
                    Net Cash Provided by Operating Activities
                  </span>
                  <span className="font-mono text-emerald-400">
                    {formatCents(activeCf.net_cash_from_operating_cents)}
                  </span>
                </div>
              </div>
            </div>

            {/* Investing Activities */}
            <StatementSection
              title="Investing Activities (Fixed & Long-Term Assets)"
              rows={filterStmtRows(activeCf.investing_activities)}
              totalLabel="Net Cash Provided by Investing Activities"
              totalCents={activeCf.net_cash_from_investing_cents}
              onOpenRegister={onOpenRegister}
            />

            {/* Financing Activities */}
            <StatementSection
              title="Financing Activities (Long-Term Debt & Equity)"
              rows={filterStmtRows(activeCf.financing_activities)}
              totalLabel="Net Cash Provided by Financing Activities"
              totalCents={activeCf.net_cash_from_financing_cents}
              onOpenRegister={onOpenRegister}
            />

            {/* Cash Reconciliation Summary */}
            <div className="p-4 rounded-xl bg-slate-950 border border-slate-800 space-y-2 text-xs">
              <div className="flex items-center justify-between text-slate-300">
                <span>Net Cash Increase / (Decrease) for Period</span>
                <span className="font-mono font-bold text-slate-100">
                  {formatCents(activeCf.net_cash_change_cents)}
                </span>
              </div>
              <div className="flex items-center justify-between text-slate-300">
                <span>Cash at Beginning of Period</span>
                <span className="font-mono text-slate-200">
                  {formatCents(activeCf.beginning_cash_cents)}
                </span>
              </div>
              <div className="pt-2 border-t border-slate-800 flex items-center justify-between text-sm font-bold text-white">
                <span>Cash at End of Period</span>
                <span className="font-mono text-emerald-400 underline decoration-double">
                  {formatCents(activeCf.ending_cash_cents)}
                </span>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* 3.5 ACCOUNTS RECEIVABLE AGING SUMMARY & DETAIL */}
      {reportTab === "AR_AGING" && activeAr && (
        <div className="space-y-6">
          {/* Customer Summary Table */}
          <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
            <div className="px-6 py-4 bg-slate-950/70 border-b border-slate-800 flex flex-wrap items-center justify-between gap-4">
              <div>
                <h3 className="text-base font-bold text-slate-100">
                  A/R Aging Summary — As of {activeAr.as_of_date}
                </h3>
                <p className="text-xs text-slate-400">
                  Executed on{" "}
                  <span className="font-mono font-semibold text-emerald-400">
                    {activeAr.engine.toUpperCase()}
                  </span>{" "}
                  in {activeAr.execution_time_us} µs ·{" "}
                  {activeAr.customer_rows.length} customer(s) with open balances
                </p>
              </div>
              <div className="text-right">
                <div className="text-[10px] uppercase tracking-wider text-slate-400">
                  Total Open Receivables
                </div>
                <div className="text-lg font-mono font-bold text-amber-300">
                  {formatCents(activeAr.grand_total_cents)}
                </div>
              </div>
            </div>

            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse text-xs">
                <thead>
                  <tr className="bg-slate-950/60 border-b border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                    <th className="py-3 px-4">Customer : Job</th>
                    <th className="py-3 px-4 text-right">Current</th>
                    <th className="py-3 px-4 text-right">1 - 30 Days</th>
                    <th className="py-3 px-4 text-right">31 - 60 Days</th>
                    <th className="py-3 px-4 text-right">61 - 90 Days</th>
                    <th className="py-3 px-4 text-right">&gt; 90 Days</th>
                    <th className="py-3 px-4 text-right">Total Open</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {activeAr.customer_rows.length === 0 ? (
                    <tr>
                      <td
                        colSpan={7}
                        className="py-8 text-center text-slate-400"
                      >
                        No open customer invoices as of {activeAr.as_of_date}.
                      </td>
                    </tr>
                  ) : (
                    activeAr.customer_rows
                      .filter(
                        (row) =>
                          !rq ||
                          row.customer_name.toLowerCase().includes(rq) ||
                          formatCents(row.total_balance_cents)
                            .toLowerCase()
                            .includes(rq)
                      )
                      .map((row) => (
                        <tr
                          key={row.customer_id}
                          className="hover:bg-slate-800/50 transition-colors"
                        >
                          <td className="py-3 px-4 font-semibold text-slate-100">
                            {row.customer_name}
                          </td>
                          <td className="py-3 px-4 text-right font-mono text-emerald-300 tabular-nums">
                            {formatCents(row.current_cents, true)}
                          </td>
                          <td className="py-3 px-4 text-right font-mono text-sky-300 tabular-nums">
                            {formatCents(row.days_1_30_cents, true)}
                          </td>
                          <td className="py-3 px-4 text-right font-mono text-amber-300 tabular-nums">
                            {formatCents(row.days_31_60_cents, true)}
                          </td>
                          <td className="py-3 px-4 text-right font-mono text-orange-300 tabular-nums">
                            {formatCents(row.days_61_90_cents, true)}
                          </td>
                          <td className="py-3 px-4 text-right font-mono text-rose-400 tabular-nums">
                            {formatCents(row.over_90_cents, true)}
                          </td>
                          <td className="py-3 px-4 text-right font-mono font-bold text-slate-100 tabular-nums">
                            {formatCents(row.total_balance_cents)}
                          </td>
                        </tr>
                      ))
                  )}
                </tbody>
                <tfoot>
                  <tr className="bg-slate-950 border-t-2 border-slate-700 font-bold text-xs">
                    <td className="py-3.5 px-4 text-slate-200 uppercase tracking-wider">
                      Total A/R Aging ({activeAr.engine.toUpperCase()} Engine)
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-emerald-400 tabular-nums">
                      {formatCents(activeAr.total_current_cents)}
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-sky-400 tabular-nums">
                      {formatCents(activeAr.total_1_30_cents)}
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-amber-400 tabular-nums">
                      {formatCents(activeAr.total_31_60_cents)}
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-orange-400 tabular-nums">
                      {formatCents(activeAr.total_61_90_cents)}
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-rose-400 tabular-nums">
                      {formatCents(activeAr.total_over_90_cents)}
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-amber-300 underline decoration-double tabular-nums">
                      {formatCents(activeAr.grand_total_cents)}
                    </td>
                  </tr>
                </tfoot>
              </table>
            </div>
          </div>

          {/* Open Invoices Aging Detail Table */}
          <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
            <div className="px-6 py-3.5 bg-slate-950/70 border-b border-slate-800 flex items-center justify-between">
              <h4 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                A/R Aging Detail — Open Invoices ({activeAr.invoice_rows.length})
              </h4>
              <span className="text-[11px] text-slate-400">
                Chronological open invoice aging breakdown
              </span>
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse text-xs">
                <thead>
                  <tr className="bg-slate-950/60 border-b border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                    <th className="py-2.5 px-4">Invoice #</th>
                    <th className="py-2.5 px-4">Customer : Job</th>
                    <th className="py-2.5 px-4">Invoice Date</th>
                    <th className="py-2.5 px-4">Due Date</th>
                    <th className="py-2.5 px-4 text-right">Days Past Due</th>
                    <th className="py-2.5 px-4">Aging Bucket</th>
                    <th className="py-2.5 px-4 text-right">Total</th>
                    <th className="py-2.5 px-4 text-right">Open Balance</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {activeAr.invoice_rows
                    .filter(
                      (inv) =>
                        !rq ||
                        inv.invoice_number.toLowerCase().includes(rq) ||
                        inv.customer_name.toLowerCase().includes(rq) ||
                        inv.invoice_date.toLowerCase().includes(rq) ||
                        inv.due_date.toLowerCase().includes(rq) ||
                        inv.bucket.toLowerCase().includes(rq) ||
                        formatCents(inv.balance_due_cents)
                          .toLowerCase()
                          .includes(rq) ||
                        formatCents(inv.total_cents).toLowerCase().includes(rq)
                    )
                    .map((inv) => (
                      <tr
                        key={inv.invoice_id}
                        className="hover:bg-slate-800/40"
                      >
                        <td className="py-2.5 px-4 font-mono font-semibold text-emerald-400">
                          {inv.invoice_number}
                        </td>
                        <td className="py-2.5 px-4 text-slate-100 font-medium">
                          {inv.customer_name}
                        </td>
                        <td className="py-2.5 px-4 font-mono text-slate-300">
                          {inv.invoice_date}
                        </td>
                        <td className="py-2.5 px-4 font-mono text-slate-300">
                          {inv.due_date}
                        </td>
                        <td className="py-2.5 px-4 text-right font-mono text-slate-200">
                          {inv.days_past_due > 0
                            ? `${inv.days_past_due}d`
                            : "Current"}
                        </td>
                        <td className="py-2.5 px-4">
                          <span
                            className={`px-2 py-0.5 rounded text-[10px] font-mono ${
                              inv.bucket === "Current"
                                ? "bg-emerald-500/15 text-emerald-300"
                                : inv.bucket === "1 - 30 Days"
                                ? "bg-sky-500/15 text-sky-300"
                                : inv.bucket === "31 - 60 Days"
                                ? "bg-amber-500/15 text-amber-300"
                                : "bg-rose-500/15 text-rose-300"
                            }`}
                          >
                            {inv.bucket}
                          </span>
                        </td>
                        <td className="py-2.5 px-4 text-right font-mono text-slate-300">
                          {formatCents(inv.total_cents)}
                        </td>
                        <td className="py-2.5 px-4 text-right font-mono font-bold text-amber-300">
                          {formatCents(inv.balance_due_cents)}
                        </td>
                      </tr>
                    ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}

      {/* 3C. ACCOUNTS PAYABLE (A/P) AGING SUMMARY & DETAIL */}
      {reportTab === "AP_AGING" && activeAp && (
        <div className="space-y-5">
          <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
            <div className="px-6 py-4 bg-slate-950/70 border-b border-slate-800 flex flex-wrap items-center justify-between gap-4">
              <div>
                <h3 className="text-base font-bold text-slate-100">
                  Accounts Payable (A/P) Aging Summary — As of{" "}
                  {activeAp.as_of_date}
                </h3>
                <p className="text-xs text-slate-400">
                  Executed on{" "}
                  <span className="font-mono font-semibold text-emerald-400">
                    {activeAp.engine.toUpperCase()}
                  </span>{" "}
                  in {activeAp.execution_time_us} µs · Open vendor bills grouped
                  by aging bucket
                </p>
              </div>
              <div className="text-right">
                <div className="text-[10px] uppercase tracking-wider text-slate-400">
                  Total Open A/P Balance
                </div>
                <div className="text-lg font-mono font-bold text-amber-400">
                  {formatCents(activeAp.grand_total_cents)}
                </div>
              </div>
            </div>

            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse text-xs">
                <thead>
                  <tr className="bg-slate-950/60 border-b border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                    <th className="py-3 px-4">Vendor</th>
                    <th className="py-3 px-4 text-right">Current</th>
                    <th className="py-3 px-4 text-right">1 - 30 Days</th>
                    <th className="py-3 px-4 text-right">31 - 60 Days</th>
                    <th className="py-3 px-4 text-right">61 - 90 Days</th>
                    <th className="py-3 px-4 text-right">&gt; 90 Days</th>
                    <th className="py-3 px-4 text-right">Total Open</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {activeAp.vendor_rows.length === 0 ? (
                    <tr>
                      <td
                        colSpan={7}
                        className="py-8 text-center text-slate-400"
                      >
                        No open vendor bills as of {activeAp.as_of_date}.
                      </td>
                    </tr>
                  ) : (
                    activeAp.vendor_rows
                      .filter(
                        (row) =>
                          !rq ||
                          row.vendor_name.toLowerCase().includes(rq) ||
                          formatCents(row.total_balance_cents)
                            .toLowerCase()
                            .includes(rq)
                      )
                      .map((row) => (
                        <tr
                          key={row.vendor_id}
                          className="hover:bg-slate-800/50 transition-colors"
                        >
                          <td className="py-3 px-4 font-semibold text-slate-100">
                            {row.vendor_name}
                          </td>
                          <td className="py-3 px-4 text-right font-mono text-emerald-300 tabular-nums">
                            {formatCents(row.current_cents, true)}
                          </td>
                          <td className="py-3 px-4 text-right font-mono text-sky-300 tabular-nums">
                            {formatCents(row.days_1_30_cents, true)}
                          </td>
                          <td className="py-3 px-4 text-right font-mono text-amber-300 tabular-nums">
                            {formatCents(row.days_31_60_cents, true)}
                          </td>
                          <td className="py-3 px-4 text-right font-mono text-orange-300 tabular-nums">
                            {formatCents(row.days_61_90_cents, true)}
                          </td>
                          <td className="py-3 px-4 text-right font-mono text-rose-400 tabular-nums">
                            {formatCents(row.over_90_cents, true)}
                          </td>
                          <td className="py-3 px-4 text-right font-mono font-bold text-slate-100 tabular-nums">
                            {formatCents(row.total_balance_cents)}
                          </td>
                        </tr>
                      ))
                  )}
                </tbody>
                <tfoot>
                  <tr className="bg-slate-950 border-t-2 border-slate-700 font-bold text-xs">
                    <td className="py-3.5 px-4 text-slate-200 uppercase tracking-wider">
                      Total A/P Aging ({activeAp.engine.toUpperCase()} Engine)
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-emerald-400 tabular-nums">
                      {formatCents(activeAp.total_current_cents)}
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-sky-400 tabular-nums">
                      {formatCents(activeAp.total_1_30_cents)}
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-amber-400 tabular-nums">
                      {formatCents(activeAp.total_31_60_cents)}
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-orange-400 tabular-nums">
                      {formatCents(activeAp.total_61_90_cents)}
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-rose-400 tabular-nums">
                      {formatCents(activeAp.total_over_90_cents)}
                    </td>
                    <td className="py-3.5 px-4 text-right font-mono text-amber-300 underline decoration-double tabular-nums">
                      {formatCents(activeAp.grand_total_cents)}
                    </td>
                  </tr>
                </tfoot>
              </table>
            </div>
          </div>

          {/* Open Bills Aging Detail Table */}
          <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
            <div className="px-6 py-3.5 bg-slate-950/70 border-b border-slate-800 flex items-center justify-between">
              <h4 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                A/P Aging Detail — Open Vendor Bills ({activeAp.bill_rows.length})
              </h4>
              <span className="text-[11px] text-slate-400">
                Chronological open bill aging breakdown
              </span>
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse text-xs">
                <thead>
                  <tr className="bg-slate-950/60 border-b border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                    <th className="py-2.5 px-4">Bill #</th>
                    <th className="py-2.5 px-4">Vendor</th>
                    <th className="py-2.5 px-4">Ref #</th>
                    <th className="py-2.5 px-4">Bill Date</th>
                    <th className="py-2.5 px-4">Due Date</th>
                    <th className="py-2.5 px-4 text-right">Days Past Due</th>
                    <th className="py-2.5 px-4">Aging Bucket</th>
                    <th className="py-2.5 px-4 text-right">Total</th>
                    <th className="py-2.5 px-4 text-right">Open Balance</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {activeAp.bill_rows
                    .filter(
                      (bill) =>
                        !rq ||
                        bill.bill_number.toLowerCase().includes(rq) ||
                        bill.vendor_name.toLowerCase().includes(rq) ||
                        (bill.ref_no && bill.ref_no.toLowerCase().includes(rq)) ||
                        bill.bill_date.toLowerCase().includes(rq) ||
                        bill.due_date.toLowerCase().includes(rq) ||
                        bill.bucket.toLowerCase().includes(rq) ||
                        formatCents(bill.balance_due_cents)
                          .toLowerCase()
                          .includes(rq) ||
                        formatCents(bill.total_cents).toLowerCase().includes(rq)
                    )
                    .map((bill) => (
                    <tr
                      key={bill.bill_id}
                      className="hover:bg-slate-800/40"
                    >
                      <td className="py-2.5 px-4 font-mono font-semibold text-emerald-400">
                        {bill.bill_number}
                      </td>
                      <td className="py-2.5 px-4 text-slate-100 font-medium">
                        {bill.vendor_name}
                      </td>
                      <td className="py-2.5 px-4 font-mono text-slate-400">
                        {bill.ref_no || "—"}
                      </td>
                      <td className="py-2.5 px-4 font-mono text-slate-300">
                        {bill.bill_date}
                      </td>
                      <td className="py-2.5 px-4 font-mono text-slate-300">
                        {bill.due_date}
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono text-slate-200">
                        {bill.days_past_due > 0
                          ? `${bill.days_past_due}d`
                          : "Current"}
                      </td>
                      <td className="py-2.5 px-4">
                        <span
                          className={`px-2 py-0.5 rounded text-[10px] font-mono ${
                            bill.bucket === "Current"
                              ? "bg-emerald-500/15 text-emerald-300"
                              : bill.bucket === "1 - 30 Days"
                              ? "bg-sky-500/15 text-sky-300"
                              : bill.bucket === "31 - 60 Days"
                              ? "bg-amber-500/15 text-amber-300"
                              : "bg-rose-500/15 text-rose-300"
                          }`}
                        >
                          {bill.bucket}
                        </span>
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono text-slate-300">
                        {formatCents(bill.total_cents)}
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono font-bold text-amber-300">
                        {formatCents(bill.balance_due_cents)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}

      {/* 4. TRIAL BALANCE */}
      {reportTab === "TB" && activeTb && (
        <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
          <div className="px-5 py-4 bg-slate-950/70 border-b border-slate-800 flex items-center justify-between">
            <div>
              <h3 className="text-base font-semibold text-slate-100">
                Trial Balance — As of {activeTb.as_of_date}
              </h3>
              <p className="text-xs text-slate-400">
                Executed on{" "}
                <span className="font-mono font-semibold text-emerald-400">
                  {activeTb.engine.toUpperCase()}
                </span>{" "}
                in {activeTb.execution_time_us} µs ·{" "}
                {activeTb.rows.length} active accounts with activity
              </p>
            </div>
            <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-emerald-500/15 border border-emerald-500/30 text-emerald-300 text-xs font-semibold">
              <CheckCircle2 className="w-4 h-4" />
              {activeTb.is_balanced
                ? "Debits = Credits (Balanced)"
                : "Out of Balance"}
            </div>
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse">
              <thead>
                <tr className="bg-slate-950/60 border-b border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                  <th className="py-3 px-4 w-24">Code</th>
                  <th className="py-3 px-4">Account Name</th>
                  <th className="py-3 px-4">Type</th>
                  <th className="py-3 px-4">Subtype</th>
                  <th className="py-3 px-4 text-right">Debit Balance</th>
                  <th className="py-3 px-4 text-right">Credit Balance</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60 text-sm">
                {activeTb.rows
                  .filter(
                    (row) =>
                      !rq ||
                      row.account_code.toLowerCase().includes(rq) ||
                      row.account_name.toLowerCase().includes(rq) ||
                      row.account_type.toLowerCase().includes(rq) ||
                      row.account_subtype.toLowerCase().includes(rq) ||
                      formatSubtypeLabel(row.account_subtype)
                        .toLowerCase()
                        .includes(rq) ||
                      formatCents(row.debit_balance_cents)
                        .toLowerCase()
                        .includes(rq) ||
                      formatCents(row.credit_balance_cents)
                        .toLowerCase()
                        .includes(rq)
                  )
                  .map((row) => (
                    <tr
                      key={row.account_id}
                      onClick={() =>
                        onQuickZoomAccount
                          ? onQuickZoomAccount(
                              row.account_id,
                              `${row.account_code} ${row.account_name}`,
                              undefined,
                              asOfDate
                            )
                          : onOpenRegister(row.account_id)
                      }
                      title="Click to QuickZoom transactions"
                      className="group hover:bg-slate-800/50 transition-colors cursor-pointer"
                    >
                      <td className="py-3 px-4 font-mono text-xs font-semibold text-emerald-400">
                        {row.account_code}
                      </td>
                      <td className="py-3 px-4 font-medium text-slate-100 group-hover:underline">
                        {row.account_name}
                      </td>
                      <td className="py-3 px-4 text-xs text-slate-300">
                        {row.account_type}
                      </td>
                      <td className="py-3 px-4 text-xs text-slate-400">
                        {formatSubtypeLabel(row.account_subtype)}
                      </td>
                      <td className="py-3 px-4 text-right font-mono text-sm text-emerald-300 tabular-nums group-hover:underline">
                        {formatCents(row.debit_balance_cents, true)}
                      </td>
                      <td className="py-3 px-4 text-right font-mono text-sm text-sky-300 tabular-nums group-hover:underline">
                        {formatCents(row.credit_balance_cents, true)}
                      </td>
                    </tr>
                  ))}
              </tbody>
              <tfoot>
                <tr className="bg-slate-950 border-t-2 border-slate-700 text-sm font-bold">
                  <td
                    colSpan={4}
                    className="py-3.5 px-4 text-slate-200 uppercase tracking-wider text-xs"
                  >
                    Total Trial Balance ({activeTb.engine.toUpperCase()} Engine)
                  </td>
                  <td className="py-3.5 px-4 text-right font-mono text-emerald-400 underline decoration-double tabular-nums">
                    {formatCents(activeTb.total_debit_cents)}
                  </td>
                  <td className="py-3.5 px-4 text-right font-mono text-sky-400 underline decoration-double tabular-nums">
                    {formatCents(activeTb.total_credit_cents)}
                  </td>
                </tr>
              </tfoot>
            </table>
          </div>
        </div>
      )}

      {/* 5. GENERAL LEDGER DETAIL */}
      {reportTab === "GL" && activeGl && (
        <div className="space-y-4">
          <div className="bg-slate-900/90 border border-slate-800 rounded-xl p-4 flex items-center justify-between">
            <div>
              <h3 className="text-base font-semibold text-slate-100">
                General Ledger Detail ({activeGl.start_date} to{" "}
                {activeGl.end_date})
              </h3>
              <p className="text-xs text-slate-400">
                Executed on{" "}
                <span className="font-mono font-semibold text-emerald-400">
                  {activeGl.engine.toUpperCase()}
                </span>{" "}
                in {activeGl.execution_time_us} µs ·{" "}
                {activeGl.sections.length} accounts
              </p>
            </div>
            <div className="text-right font-mono text-xs text-slate-300">
              Grand Total Activity:{" "}
              <span className="text-emerald-400 font-semibold">
                DR {formatCents(activeGl.grand_total_debit_cents)}
              </span>{" "}
              ·{" "}
              <span className="text-sky-400 font-semibold">
                CR {formatCents(activeGl.grand_total_credit_cents)}
              </span>
            </div>
          </div>

          {activeGl.sections
            .map((section) => {
              if (!rq) return section;
              const acctMatch =
                section.account_code.toLowerCase().includes(rq) ||
                section.account_name.toLowerCase().includes(rq) ||
                section.account_type.toLowerCase().includes(rq);
              if (acctMatch) return section;
              const matchingLines = section.lines.filter(
                (l) =>
                  l.entry_number.toLowerCase().includes(rq) ||
                  l.entry_date.toLowerCase().includes(rq) ||
                  l.memo.toLowerCase().includes(rq) ||
                  l.line_description.toLowerCase().includes(rq) ||
                  l.split_account_summary.toLowerCase().includes(rq) ||
                  formatCents(l.debit_cents).toLowerCase().includes(rq) ||
                  formatCents(l.credit_cents).toLowerCase().includes(rq) ||
                  formatCents(l.running_balance_cents).toLowerCase().includes(rq)
              );
              return matchingLines.length > 0
                ? { ...section, lines: matchingLines }
                : null;
            })
            .filter((s): s is NonNullable<typeof s> => s !== null)
            .map((section) => (
            <div
              key={section.account_id}
              className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden"
            >
              <div className="px-5 py-3 bg-slate-950/80 border-b border-slate-800 flex items-center justify-between">
                <div className="flex items-center gap-3">
                  <span className="font-mono text-xs font-bold text-emerald-400">
                    {section.account_code}
                  </span>
                  <span className="font-semibold text-sm text-slate-100">
                    {section.account_name}
                  </span>
                  <span className="text-xs px-2 py-0.5 rounded bg-slate-800 text-slate-300">
                    {section.account_type} (Normal:{" "}
                    {section.normal_balance.toUpperCase()})
                  </span>
                </div>
                <div className="font-mono text-xs text-slate-300">
                  Opening: {formatCents(section.opening_balance_cents)} →{" "}
                  <span className="text-emerald-400 font-semibold">
                    Ending: {formatCents(section.ending_balance_cents)}
                  </span>
                </div>
              </div>

              <div className="overflow-x-auto">
                <table className="w-full text-left border-collapse text-xs">
                  <thead>
                    <tr className="bg-slate-950/40 text-slate-400 border-b border-slate-800">
                      <th className="py-2 px-4 w-28">Date</th>
                      <th className="py-2 px-4 w-28">Entry #</th>
                      <th className="py-2 px-4">Memo / Description</th>
                      <th className="py-2 px-4 w-52">Split</th>
                      <th className="py-2 px-4 w-28 text-right">Debit</th>
                      <th className="py-2 px-4 w-28 text-right">Credit</th>
                      <th className="py-2 px-4 w-32 text-right">Balance</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/50">
                    {section.lines.map((line) => (
                      <tr
                        key={line.line_id}
                        onClick={() =>
                          onInspectJournalEntry(line.journal_entry_id)
                        }
                        className="hover:bg-slate-800/40 cursor-pointer"
                      >
                        <td className="py-2 px-4 font-mono text-slate-300">
                          {line.entry_date}
                        </td>
                        <td className="py-2 px-4 font-mono font-semibold text-emerald-400">
                          <span className="inline-flex items-center gap-1">
                            {line.entry_number}
                            <ArrowUpRight className="w-3 h-3" />
                          </span>
                        </td>
                        <td className="py-2 px-4 text-slate-200">
                          {line.memo}
                          {line.line_description &&
                          line.line_description !== line.memo
                            ? ` — ${line.line_description}`
                            : ""}
                        </td>
                        <td className="py-2 px-4 font-mono text-slate-400">
                          {line.split_account_summary}
                        </td>
                        <td className="py-2 px-4 text-right font-mono text-emerald-300 tabular-nums">
                          {formatCents(line.debit_cents, true)}
                        </td>
                        <td className="py-2 px-4 text-right font-mono text-sky-300 tabular-nums">
                          {formatCents(line.credit_cents, true)}
                        </td>
                        <td className="py-2 px-4 text-right font-mono font-semibold text-slate-100 tabular-nums">
                          {formatCents(line.running_balance_cents)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          ))}
        </div>
      )}

      {reportTab === "TAX_CPA" && (
        <TaxAndCpaPackPanel startDate={startDate} endDate={endDate} />
      )}

      {EXTENDED_TABS.includes(reportTab as ExtendedReportTab) && (
        <ExtendedReportsPanel
          activeTab={reportTab as ExtendedReportTab}
          startDate={startDate}
          endDate={endDate}
          asOfDate={asOfDate}
          basis={basis}
          engine={engine}
          search={reportSearch}
          onInspectJournalEntry={onInspectJournalEntry}
          onApplyMemorizedReport={(mem: MemorizedReport) => {
            setStartDate(mem.start_date);
            setEndDate(mem.end_date);
            setAsOfDate(mem.as_of_date);
            if (mem.basis === "Cash" || mem.basis === "Accrual") {
              setBasis(mem.basis);
            }
            if (mem.engine === "Sqlite" || mem.engine === "DuckDb") {
              setEngine(mem.engine);
            }
            setReportTab(mem.report_type as ReportSubTab);
          }}
        />
      )}
    </div>
  );
};

const StatementSection: React.FC<{
  title: string;
  rows: StatementAccountRow[];
  priorRows?: StatementAccountRow[];
  totalLabel: string;
  totalCents: number;
  priorTotalCents?: number;
  showPctOfIncome?: boolean;
  onOpenRegister: (accountId: string) => void;
  onQuickZoomAccount?: (accountId: string, accountLabel?: string) => void;
}> = ({
  title,
  rows,
  priorRows,
  totalLabel,
  totalCents,
  priorTotalCents,
  showPctOfIncome = false,
  onOpenRegister,
  onQuickZoomAccount,
}) => {
  const priorMap = new Map<string, number>();
  if (priorRows) {
    for (const pr of priorRows) {
      priorMap.set(pr.account_id, pr.amount_cents);
    }
  }
  const hasPrior = priorRows !== undefined || priorTotalCents !== undefined;

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-950/40 overflow-hidden">
      <div className="px-4 py-2 bg-slate-950 border-b border-slate-800 flex items-center justify-between text-xs font-bold uppercase tracking-wider text-slate-300">
        <span>{title}</span>
        <span className="text-[10px] text-slate-400">
          {hasPrior
            ? "Current · Prior Period · $ Change · % Change"
            : showPctOfIncome
              ? "Amount · % of Income"
              : "Balance"}
        </span>
      </div>
      <div className="divide-y divide-slate-800/60 text-xs">
        {rows.length === 0 ? (
          <div className="px-4 py-2.5 text-slate-500 italic">
            No activity in period
          </div>
        ) : (
          rows.map((row) => {
            const priorAmt = priorMap.get(row.account_id) || 0;
            const diffCents = row.amount_cents - priorAmt;
            const pctChange =
              priorAmt !== 0
                ? `${((diffCents / Math.abs(priorAmt)) * 100).toFixed(1)}%`
                : "100.0%";
            return (
              <div
                key={row.account_id}
                onClick={() =>
                  onQuickZoomAccount
                    ? onQuickZoomAccount(
                        row.account_id,
                        `${row.account_code} ${row.account_name}`
                      )
                    : onOpenRegister(row.account_id)
                }
                title="Click to QuickZoom transactions"
                className="group px-4 py-2.5 flex items-center justify-between hover:bg-slate-800/40 cursor-pointer transition"
              >
                <div>
                  <span className="font-mono text-emerald-400 mr-2">
                    {row.account_code}
                  </span>
                  <span className="text-slate-200 font-medium group-hover:underline">
                    {row.account_name}
                  </span>
                </div>
                <div className="flex items-center gap-4 font-mono">
                  <span className="text-slate-100 group-hover:underline">
                    {formatCents(row.amount_cents)}
                  </span>
                  {hasPrior && (
                    <>
                      <span className="text-slate-400 w-24 text-right">
                        {formatCents(priorAmt)}
                      </span>
                      <span
                        className={`w-24 text-right ${
                          diffCents >= 0 ? "text-emerald-400" : "text-rose-400"
                        }`}
                      >
                        {diffCents >= 0 ? "+" : ""}
                        {formatCents(diffCents)}
                      </span>
                      <span className="text-slate-400 w-16 text-right">
                        {pctChange}
                      </span>
                    </>
                  )}
                  {!hasPrior && showPctOfIncome && (
                    <span className="text-slate-400 w-16 text-right">
                      {(row.pct_of_income_bps / 100).toFixed(1)}%
                    </span>
                  )}
                </div>
              </div>
            );
          })
        )}
        <div className="px-4 py-2.5 bg-slate-950 flex items-center justify-between font-bold">
          <span className="text-slate-300">{totalLabel}</span>
          <div className="flex items-center gap-4 font-mono">
            <span className="text-slate-100">{formatCents(totalCents)}</span>
            {hasPrior && priorTotalCents !== undefined && (
              <>
                <span className="text-slate-400 w-24 text-right">
                  {formatCents(priorTotalCents)}
                </span>
                <span
                  className={`w-24 text-right ${
                    totalCents - priorTotalCents >= 0
                      ? "text-emerald-400"
                      : "text-rose-400"
                  }`}
                >
                  {totalCents - priorTotalCents >= 0 ? "+" : ""}
                  {formatCents(totalCents - priorTotalCents)}
                </span>
                <span className="text-slate-400 w-16 text-right">
                  {priorTotalCents !== 0
                    ? `${(((totalCents - priorTotalCents) / Math.abs(priorTotalCents)) * 100).toFixed(1)}%`
                    : "100.0%"}
                </span>
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
