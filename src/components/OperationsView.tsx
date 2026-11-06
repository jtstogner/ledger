import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Building2,
  Calculator,
  CalendarClock,
  CheckCircle2,
  Clock,
  Coins,
  FileCheck2,
  Lock,
  Package,
  Play,
  Plus,
  Receipt,
  RefreshCw,
  Search,
  ShieldAlert,
  Trash2,
  Users,
  X,
} from "lucide-react";
import {
  AccountWithBalance,
  AuditLogEntry,
  BudgetAccountTarget,
  CatalogItem,
  CurrencyExchangeRate,
  Customer,
  Employee,
  FixedAsset,
  InventoryAdjustmentRecord,
  InventoryValuationReport,
  MemorizedTransaction,
  PayrollSummaryReport,
  SalesTaxCode,
  SalesTaxLiabilityReport,
  TimeActivityEntry,
  Vendor,
  YearEndClosePreview,
  centsToInputString,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { AccountSelect, ThemedSelect } from "./ThemedSelect";

export type CompanyOpsSubTab =
  | "INVENTORY"
  | "PAYROLL"
  | "BUDGETS"
  | "FIXED_ASSETS"
  | "CURRENCY_AUDIT"
  | "MEMORIZED"
  | "SALES_TAX"
  | "TIME_TRACKING"
  | "YEAR_END_CLOSE";

interface OperationsViewProps {
  accounts: AccountWithBalance[];
  initialSubTab?: CompanyOpsSubTab;
  onDataChanged: () => Promise<void>;
  onInspectJournalEntry: (entryId: string) => void;
}

export const OperationsView: React.FC<OperationsViewProps> = ({
  accounts,
  initialSubTab = "INVENTORY",
  onDataChanged,
  onInspectJournalEntry,
}) => {
  const [subTab, setSubTab] = useState<CompanyOpsSubTab>(initialSubTab);
  useEffect(() => {
    setSubTab(initialSubTab);
  }, [initialSubTab]);

  const [bannerError, setBannerError] = useState<string | null>(null);
  const [bannerSuccess, setBannerSuccess] = useState<string | null>(null);
  const [loading, setLoading] = useState<boolean>(false);

  // Shared reference entities
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [vendors, setVendors] = useState<Vendor[]>([]);
  const [items, setItems] = useState<CatalogItem[]>([]);

  // 1. Inventory state
  const [invAsOfDate, setInvAsOfDate] = useState<string>(todayIsoDate);
  const [invReport, setInvReport] = useState<InventoryValuationReport | null>(
    null
  );
  const [invAdjustments, setInvAdjustments] = useState<
    InventoryAdjustmentRecord[]
  >([]);
  const [adjItemId, setAdjItemId] = useState<string>("");
  const [adjDate, setAdjDate] = useState<string>(todayIsoDate);
  const [adjRefNo, setAdjRefNo] = useState<string>("ADJ-1001");
  const [adjNewQty, setAdjNewQty] = useState<string>("12");
  const [adjUnitCostStr, setAdjUnitCostStr] = useState<string>("");
  const [adjAssetAcctId, setAdjAssetAcctId] = useState<string>("");
  const [adjOffsetAcctId, setAdjOffsetAcctId] = useState<string>("");
  const [adjMemo, setAdjMemo] = useState<string>(
    "Physical warehouse cycle count adjustment"
  );

  // Product / Inventory Item Edit Modal state
  const [showProductModal, setShowProductModal] = useState<boolean>(false);
  const [editProdId, setEditProdId] = useState<string | null>(null);
  const [editProdName, setEditProdName] = useState<string>("");
  const [editProdType, setEditProdType] = useState<string>("INVENTORY");
  const [editProdDesc, setEditProdDesc] = useState<string>("");
  const [editProdCostStr, setEditProdCostStr] = useState<string>("95.00");
  const [editProdPriceStr, setEditProdPriceStr] = useState<string>("150.00");
  const [editProdQtyStr, setEditProdQtyStr] = useState<string>("10");
  const [editProdReorderStr, setEditProdReorderStr] = useState<string>("5");
  const [editProdAssetAcctId, setEditProdAssetAcctId] = useState<string>("");
  const [editProdIncomeAcctId, setEditProdIncomeAcctId] = useState<string>("");
  const [editProdExpenseAcctId, setEditProdExpenseAcctId] = useState<string>("");
  const [editProdTaxable, setEditProdTaxable] = useState<boolean>(true);
  const [savingProduct, setSavingProduct] = useState<boolean>(false);

  // 2. Memorized Transactions state
  const [memorizedList, setMemorizedList] = useState<MemorizedTransaction[]>(
    []
  );
  const [memName, setMemName] = useState<string>("");
  const [memCategory, setMemCategory] = useState<string>("BILL");
  const [memFrequency, setMemFrequency] = useState<string>("MONTHLY");
  const [memNextDue, setMemNextDue] = useState<string>(todayIsoDate);
  const [memAutoPost, setMemAutoPost] = useState<boolean>(false);
  const [memMemo, setMemMemo] = useState<string>("");
  const [memDebitAcctId, setMemDebitAcctId] = useState<string>("");
  const [memCreditAcctId, setMemCreditAcctId] = useState<string>("");
  const [memAmountStr, setMemAmountStr] = useState<string>("450.00");

  // 3. Sales Tax state
  const [taxStartDate, setTaxStartDate] = useState<string>("2026-01-01");
  const [taxEndDate, setTaxEndDate] = useState<string>("2026-12-31");
  const [taxCodes, setTaxCodes] = useState<SalesTaxCode[]>([]);
  const [taxReport, setTaxReport] = useState<SalesTaxLiabilityReport | null>(
    null
  );
  const [payTaxDate, setPayTaxDate] = useState<string>(todayIsoDate);
  const [payTaxPeriodEnd, setPayTaxPeriodEnd] = useState<string>(todayIsoDate);
  const [payTaxRefNo, setPayTaxRefNo] = useState<string>("STAX-2026Q4");
  const [payTaxVendorId, setPayTaxVendorId] = useState<string>("");
  const [payTaxBankAcctId, setPayTaxBankAcctId] = useState<string>("");
  const [payTaxPayableAcctId, setPayTaxPayableAcctId] = useState<string>("");
  const [payTaxAmountStr, setPayTaxAmountStr] = useState<string>("500.00");
  const [payTaxMemo, setPayTaxMemo] = useState<string>(
    "Remit accrued state & district sales tax liability"
  );
  const [newTaxCode, setNewTaxCode] = useState<string>("");
  const [newTaxName, setNewTaxName] = useState<string>("");
  const [newTaxRatePct, setNewTaxRatePct] = useState<string>("7.75");

  // 4. Time Tracking state
  const [timeEntries, setTimeEntries] = useState<TimeActivityEntry[]>([]);
  const [timeFilterCustId, setTimeFilterCustId] = useState<string>("");
  const [selectedTimeIds, setSelectedTimeIds] = useState<Set<string>>(
    new Set()
  );
  const [timeDate, setTimeDate] = useState<string>(todayIsoDate);
  const [timeWorker, setTimeWorker] = useState<string>(
    "Elena Vance (Principal Architect)"
  );
  const [timeCustomerId, setTimeCustomerId] = useState<string>("");
  const [timeServiceItemId, setTimeServiceItemId] = useState<string>("");
  const [timeHoursStr, setTimeHoursStr] = useState<string>("3.5");
  const [timeRateStr, setTimeRateStr] = useState<string>("225.00");
  const [timeDesc, setTimeDesc] = useState<string>(
    "Production cluster telemetry architecture & load testing"
  );
  const [timeBillable, setTimeBillable] = useState<boolean>(true);
  const [convInvDate, setConvInvDate] = useState<string>(todayIsoDate);
  const [convDueDate, setConvDueDate] = useState<string>(todayIsoDate);
  const [convArAcctId, setConvArAcctId] = useState<string>("");
  const [convIncomeAcctId, setConvIncomeAcctId] = useState<string>("");
  const [timesheetMode, setTimesheetMode] = useState<"SINGLE" | "WEEKLY">(
    "WEEKLY"
  );
  const [weekStartMonday, setWeekStartMonday] = useState<string>(todayIsoDate);
  const [weeklyDaysHours, setWeeklyDaysHours] = useState<string[]>([
    "4.0",
    "3.5",
    "5.0",
    "4.0",
    "3.5",
    "0",
    "0",
  ]);

  // 5. Year-End Closing state
  const [fyEndDate, setFyEndDate] = useState<string>("2026-12-31");
  const [closePreview, setClosePreview] = useState<YearEndClosePreview | null>(
    null
  );
  const [closeReAcctId, setCloseReAcctId] = useState<string>("");
  const [closeLockPeriod, setCloseLockPeriod] = useState<boolean>(true);
  const [closeMemo, setCloseMemo] = useState<string>(
    "Official Fiscal Year-End Closing Entry — Roll Net Income to Retained Earnings"
  );

  // Universal Search States
  const [invSearch, setInvSearch] = useState("");
  const [memSearch, setMemSearch] = useState("");
  const [taxSearch, setTaxSearch] = useState("");
  const [timeSearch, setTimeSearch] = useState("");
  const [closeSearch, setCloseSearch] = useState("");

  // 6. Employees & Payroll state (Phase 12)
  const [employees, setEmployees] = useState<Employee[]>([]);
  const [payrollReport, setPayrollReport] =
    useState<PayrollSummaryReport | null>(null);
  const [empName, setEmpName] = useState("");
  const [empRole, setEmpRole] = useState("Senior Software Engineer");
  const [empCompType, setEmpCompType] = useState<"SALARY" | "HOURLY">("SALARY");
  const [empAnnualSalaryStr, setEmpAnnualSalaryStr] = useState("120000.00");
  const [empHourlyRateStr, setEmpHourlyRateStr] = useState("65.00");
  const [empFilingStatus, setEmpFilingStatus] = useState("SINGLE");
  const [payPeriodStart, setPayPeriodStart] = useState(todayIsoDate);
  const [payPeriodEnd, setPayPeriodEnd] = useState(todayIsoDate);
  const [payDateStr, setPayDateStr] = useState(todayIsoDate);
  const [payLiabAmountStr, setPayLiabAmountStr] = useState("2500.00");

  // 7. Budgets & Forecasting state (Phase 13)
  const [budgetFiscalYear, setBudgetFiscalYear] = useState<number>(2026);
  const [budgetTargets, setBudgetTargets] = useState<BudgetAccountTarget[]>([]);
  const [budgetAccountId, setBudgetAccountId] = useState<string>("");
  const [budgetMonthlyAmountStr, setBudgetMonthlyAmountStr] =
    useState<string>("5000.00");

  // 8. Fixed Assets & Depreciation state (Phase 16)
  const [fixedAssets, setFixedAssets] = useState<FixedAsset[]>([]);
  const [faNumber, setFaNumber] = useState("FA-1003");
  const [faName, setFaName] = useState("");
  const [faCategory, setFaCategory] = useState("Equipment & Machinery");
  const [faPurchaseDate, setFaPurchaseDate] = useState(todayIsoDate);
  const [faCostStr, setFaCostStr] = useState("24000.00");
  const [faSalvageStr, setFaSalvageStr] = useState("2400.00");
  const [faUsefulMonths, setFaUsefulMonths] = useState("60");
  const [faMethod, setFaMethod] = useState<
    "STRAIGHT_LINE" | "DOUBLE_DECLINING"
  >("STRAIGHT_LINE");

  // 9. Multi-Currency & Audit Trail state (Phase 16)
  const [currencyRates, setCurrencyRates] = useState<CurrencyExchangeRate[]>(
    []
  );
  const [auditLogs, setAuditLogs] = useState<AuditLogEntry[]>([]);
  const [auditSearch, setAuditSearch] = useState("");
  const [fxCode, setFxCode] = useState("CHF");
  const [fxName, setFxName] = useState("Swiss Franc");
  const [fxSymbol, setFxSymbol] = useState("CHF");
  const [fxRateStr, setFxRateStr] = useState("1.1350");

  // Default account IDs
  useEffect(() => {
    if (accounts.length === 0) return;
    const findCode = (c: string) =>
      accounts.find((a) => a.account.code === c)?.account.id ?? "";

    if (!adjAssetAcctId) {
      setAdjAssetAcctId(
        findCode("1300") || findCode("1500") || accounts[0].account.id
      );
    }
    if (!adjOffsetAcctId) {
      setAdjOffsetAcctId(
        findCode("5000") || findCode("6000") || accounts[0].account.id
      );
    }
    if (!memDebitAcctId) {
      setMemDebitAcctId(
        findCode("6600") || findCode("6700") || accounts[0].account.id
      );
    }
    if (!memCreditAcctId) {
      setMemCreditAcctId(
        findCode("1000") || findCode("2050") || accounts[0].account.id
      );
    }
    if (!payTaxBankAcctId) {
      setPayTaxBankAcctId(findCode("1000") || accounts[0].account.id);
    }
    if (!payTaxPayableAcctId) {
      setPayTaxPayableAcctId(
        findCode("2100") || findCode("2300") || accounts[0].account.id
      );
    }
    if (!convArAcctId) {
      setConvArAcctId(findCode("1100") || accounts[0].account.id);
    }
    if (!convIncomeAcctId) {
      setConvIncomeAcctId(findCode("4000") || accounts[0].account.id);
    }
    if (!closeReAcctId) {
      setCloseReAcctId(findCode("3100") || accounts[0].account.id);
    }
    if (!budgetAccountId) {
      setBudgetAccountId(
        findCode("4000") || findCode("6000") || accounts[0].account.id
      );
    }
  }, [
    accounts,
    adjAssetAcctId,
    adjOffsetAcctId,
    memDebitAcctId,
    memCreditAcctId,
    payTaxBankAcctId,
    payTaxPayableAcctId,
    convArAcctId,
    convIncomeAcctId,
    closeReAcctId,
    budgetAccountId,
  ]);

  const loadAllPhase6Data = useCallback(async () => {
    setLoading(true);
    try {
      const [
        custs,
        vends,
        itms,
        invRep,
        invAdjs,
        mems,
        tCodes,
        tRep,
        tEntries,
        yPreview,
        emps,
        payRep,
        bTargets,
        fAssets,
        fxRates,
        aLogs,
      ] = await Promise.all([
        ledgerApi.listCustomers(),
        ledgerApi.listVendors(),
        ledgerApi.listItems(),
        ledgerApi.getInventoryValuationReport(invAsOfDate),
        ledgerApi.listInventoryAdjustments(),
        ledgerApi.listMemorizedTransactions(),
        ledgerApi.listSalesTaxCodes(),
        ledgerApi.getSalesTaxLiabilityReport(taxStartDate, taxEndDate),
        ledgerApi.listTimeEntries(timeFilterCustId || undefined),
        ledgerApi.previewYearEndClose(fyEndDate),
        ledgerApi.listEmployees(),
        ledgerApi.getPayrollSummaryReport("2026-01-01", "2026-12-31"),
        ledgerApi.listBudgetTargets(budgetFiscalYear),
        ledgerApi.listFixedAssets(),
        ledgerApi.listCurrencyRates(),
        ledgerApi.listAuditLogs(200),
      ]);

      setCustomers(custs);
      setVendors(vends);
      setItems(itms);
      setInvReport(invRep);
      setInvAdjustments(invAdjs);
      setMemorizedList(mems);
      setTaxCodes(tCodes);
      setTaxReport(tRep);
      setTimeEntries(tEntries);
      setClosePreview(yPreview);
      setEmployees(emps);
      setPayrollReport(payRep);
      setBudgetTargets(bTargets);
      setFixedAssets(fAssets);
      setCurrencyRates(fxRates);
      setAuditLogs(aLogs);

      if (!adjItemId && invRep.rows.length > 0) {
        const first = invRep.rows[0];
        setAdjItemId(first.item_id);
        setAdjNewQty(String(first.quantity_on_hand));
        setAdjUnitCostStr(centsToInputString(first.average_cost_cents));
      }
      if (!timeCustomerId && custs.length > 0) {
        setTimeCustomerId(custs[0].id);
      }
      if (!timeServiceItemId && itms.length > 0) {
        const svc = itms.find((i) => i.item_type === "Service") ?? itms[0];
        setTimeServiceItemId(svc.id);
      }
      if (!payTaxVendorId && vends.length > 0) {
        setPayTaxVendorId(vends[0].id);
      }
    } catch (err: any) {
      setBannerError(String(err));
    } finally {
      setLoading(false);
    }
  }, [
    invAsOfDate,
    taxStartDate,
    taxEndDate,
    timeFilterCustId,
    fyEndDate,
    adjItemId,
    timeCustomerId,
    timeServiceItemId,
    payTaxVendorId,
  ]);

  useEffect(() => {
    loadAllPhase6Data();
  }, [loadAllPhase6Data]);

  // Handlers
  const handleSelectInventoryItemForAdjustment = (rowItemId: string) => {
    setAdjItemId(rowItemId);
    const found = invReport?.rows.find((r) => r.item_id === rowItemId);
    if (found) {
      setAdjNewQty(String(found.quantity_on_hand));
      setAdjUnitCostStr(centsToInputString(found.average_cost_cents));
    }
  };

  const handleOpenNewProduct = () => {
    setEditProdId(null);
    setEditProdName("");
    setEditProdType("INVENTORY");
    setEditProdDesc("");
    setEditProdCostStr("95.00");
    setEditProdPriceStr("150.00");
    setEditProdQtyStr("10");
    setEditProdReorderStr("5");
    setEditProdAssetAcctId(adjAssetAcctId);
    setEditProdIncomeAcctId(convIncomeAcctId);
    setEditProdExpenseAcctId(adjOffsetAcctId);
    setEditProdTaxable(true);
    setShowProductModal(true);
  };

  const handleOpenEditProduct = (itemId: string) => {
    const cat = items.find((i) => i.id === itemId);
    const valRow = invReport?.rows.find((r) => r.item_id === itemId);
    if (!cat && !valRow) return;
    setEditProdId(itemId);
    setEditProdName(cat?.name ?? valRow?.item_name ?? "");
    setEditProdType(cat?.item_type ?? valRow?.item_type ?? "INVENTORY");
    setEditProdDesc(cat?.description ?? valRow?.description ?? "");
    const costCents =
      valRow?.average_cost_cents ?? cat?.purchase_cost_cents ?? 0;
    const priceCents =
      valRow?.sales_price_cents ?? cat?.sales_price_cents ?? 0;
    setEditProdCostStr(centsToInputString(costCents));
    setEditProdPriceStr(centsToInputString(priceCents));
    setEditProdQtyStr(
      String(valRow?.quantity_on_hand ?? cat?.quantity_on_hand ?? 0)
    );
    setEditProdReorderStr(
      String(valRow?.reorder_point ?? cat?.reorder_point ?? 5)
    );
    setEditProdAssetAcctId(
      valRow?.asset_account_id ?? cat?.asset_account_id ?? adjAssetAcctId
    );
    setEditProdIncomeAcctId(cat?.income_account_id ?? convIncomeAcctId);
    setEditProdExpenseAcctId(
      valRow?.expense_account_id ?? cat?.expense_account_id ?? adjOffsetAcctId
    );
    setEditProdTaxable(cat?.is_taxable ?? true);
    setShowProductModal(true);
  };

  const handleSaveProduct = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingProduct(true);
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const isInv =
        editProdType.toUpperCase().includes("INV") ||
        editProdType.toUpperCase().includes("PART");
      const qty = parseInt(editProdQtyStr, 10);
      const reorderPt = parseInt(editProdReorderStr, 10);
      const saved = await ledgerApi.createCatalogItem({
        id: editProdId,
        name: editProdName.trim(),
        item_type: editProdType,
        description: editProdDesc.trim(),
        purchase_cost_cents: parseDollarsToCents(editProdCostStr),
        sales_price_cents: parseDollarsToCents(editProdPriceStr),
        income_account_id: editProdIncomeAcctId || null,
        expense_account_id: editProdExpenseAcctId || null,
        asset_account_id: isInv ? editProdAssetAcctId || null : null,
        quantity_on_hand: isInv ? (Number.isNaN(qty) ? 0 : qty) : null,
        reorder_point: isInv
          ? Number.isNaN(reorderPt)
            ? 5
            : reorderPt
          : null,
        is_taxable: editProdTaxable,
      });
      setShowProductModal(false);
      setBannerSuccess(
        `${editProdId ? "Updated" : "Created"} product "${saved.name}" (${
          saved.quantity_on_hand
        } on hand @ ${formatCents(saved.purchase_cost_cents)} cost / ${formatCents(
          saved.sales_price_cents
        )} retail).`
      );
      await loadAllPhase6Data();
      await onDataChanged();
    } catch (err: any) {
      setBannerError(String(err));
    } finally {
      setSavingProduct(false);
    }
  };

  const handleCreateInventoryAdjustment = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const newQty = parseInt(adjNewQty, 10);
      if (Number.isNaN(newQty) || newQty < 0) {
        setBannerError("Enter a valid non-negative quantity on hand.");
        return;
      }
      const unitCostCents = adjUnitCostStr.trim()
        ? parseDollarsToCents(adjUnitCostStr)
        : null;

      const rec = await ledgerApi.createInventoryAdjustment({
        adjustment_date: adjDate,
        reference_number: adjRefNo,
        item_id: adjItemId,
        new_qty: newQty,
        unit_cost_cents: unitCostCents,
        inventory_asset_account_id: adjAssetAcctId,
        adjustment_account_id: adjOffsetAcctId,
        memo: adjMemo,
      });

      setBannerSuccess(
        `Inventory adjustment ${rec.reference_number} posted for ${rec.item_name}: ${rec.old_qty} → ${rec.new_qty} units (${formatCents(
          rec.value_change_cents
        )}).`
      );
      await loadAllPhase6Data();
      await onDataChanged();
    } catch (err: any) {
      setBannerError(String(err));
    }
  };

  const handlePostMemorizedNow = async (mem: MemorizedTransaction) => {
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const je = await ledgerApi.postMemorizedTransaction(
        mem.id,
        mem.next_due_date
      );
      setBannerSuccess(
        `Posted memorized transaction "${mem.name}" as Journal Entry ${je.entry_number} (${formatCents(
          je.total_debit_cents
        )}) on ${je.entry_date}.`
      );
      await loadAllPhase6Data();
      await onDataChanged();
    } catch (err: any) {
      setBannerError(String(err));
    }
  };

  const handleCreateMemorized = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const cents = parseDollarsToCents(memAmountStr);
      if (cents <= 0) {
        setBannerError(
          "Memorized transaction amount must be greater than $0.00."
        );
        return;
      }
      const created = await ledgerApi.createMemorizedTransaction({
        name: memName,
        category: memCategory,
        frequency: memFrequency,
        next_due_date: memNextDue,
        auto_post: memAutoPost,
        memo: memMemo || memName,
        lines: [
          {
            account_id: memDebitAcctId,
            description: `${memName} (Debit)`,
            debit_cents: cents,
            credit_cents: 0,
          },
          {
            account_id: memCreditAcctId,
            description: `${memName} (Credit)`,
            debit_cents: 0,
            credit_cents: cents,
          },
        ],
      });
      setMemName("");
      setMemMemo("");
      setBannerSuccess(
        `Memorized recurring template "${created.name}" (${created.frequency}, ${formatCents(
          created.total_amount_cents
        )}).`
      );
      await loadAllPhase6Data();
    } catch (err: any) {
      setBannerError(String(err));
    }
  };

  const handleDeleteMemorized = async (id: string) => {
    setBannerError(null);
    try {
      await ledgerApi.deleteMemorizedTransaction(id);
      await loadAllPhase6Data();
    } catch (err: any) {
      setBannerError(String(err));
    }
  };

  const handleCreateSalesTaxCode = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const pct = parseFloat(newTaxRatePct);
      if (Number.isNaN(pct) || pct < 0) {
        setBannerError("Enter a valid non-negative tax rate percentage.");
        return;
      }
      const rateBps = Math.round(pct * 100);
      const created = await ledgerApi.createSalesTaxCode({
        code: newTaxCode,
        name: newTaxName,
        description: `${newTaxName} (${pct.toFixed(2)}%)`,
        rate_bps: rateBps,
        tax_agency_vendor_id: payTaxVendorId || null,
        tax_payable_account_id: payTaxPayableAcctId,
      });
      setNewTaxCode("");
      setNewTaxName("");
      setBannerSuccess(
        `Saved Sales Tax Code ${created.code} (${(created.rate_bps / 100).toFixed(
          2
        )}%).`
      );
      await loadAllPhase6Data();
    } catch (err: any) {
      setBannerError(String(err));
    }
  };

  const handlePaySalesTax = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const amountCents = parseDollarsToCents(payTaxAmountStr);
      if (amountCents <= 0) {
        setBannerError(
          "Sales tax payment amount must be greater than $0.00."
        );
        return;
      }
      const rem = await ledgerApi.paySalesTax({
        payment_date: payTaxDate,
        period_end_date: payTaxPeriodEnd,
        reference_number: payTaxRefNo,
        tax_agency_vendor_id: payTaxVendorId || null,
        bank_account_id: payTaxBankAcctId,
        tax_payable_account_id: payTaxPayableAcctId,
        amount_cents: amountCents,
        memo: payTaxMemo,
      });
      setBannerSuccess(
        `Recorded sales tax remittance ${rem.reference_number} (${formatCents(
          rem.amount_cents
        )}) from ${rem.bank_account_name}.`
      );
      await loadAllPhase6Data();
      await onDataChanged();
    } catch (err: any) {
      setBannerError(String(err));
    }
  };

  const handleCreateTimeEntry = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const hrs = parseFloat(timeHoursStr);
      if (Number.isNaN(hrs) || hrs <= 0) {
        setBannerError("Enter valid billable hours greater than 0.");
        return;
      }
      const durationMinutes = Math.round(hrs * 60);
      const hourlyRateCents = parseDollarsToCents(timeRateStr);
      const entry = await ledgerApi.createTimeEntry({
        activity_date: timeDate,
        worker_name: timeWorker,
        customer_id: timeCustomerId,
        service_item_id: timeServiceItemId || null,
        description: timeDesc,
        duration_minutes: durationMinutes,
        hourly_rate_cents: hourlyRateCents,
        is_billable: timeBillable,
      });
      setBannerSuccess(
        `Recorded ${(entry.duration_minutes / 60).toFixed(2)} hrs for ${
          entry.customer_name
        } (${formatCents(entry.billable_amount_cents)}).`
      );
      await loadAllPhase6Data();
    } catch (err: any) {
      setBannerError(String(err));
    }
  };

  const handleSaveWeeklyTimesheet = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    const hourlyRateCents = parseDollarsToCents(timeRateStr);
    const baseDate = new Date(`${weekStartMonday}T00:00:00Z`);
    if (Number.isNaN(baseDate.getTime())) {
      setBannerError("Please enter a valid Week Starting Monday date.");
      return;
    }

    const dayLabels = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let createdCount = 0;
    let totalMinutes = 0;

    try {
      for (let i = 0; i < 7; i++) {
        const hrs = parseFloat(weeklyDaysHours[i] || "0");
        if (Number.isNaN(hrs) || hrs <= 0) continue;
        const d = new Date(baseDate.getTime());
        d.setUTCDate(d.getUTCDate() + i);
        const isoDate = d.toISOString().slice(0, 10);
        const mins = Math.round(hrs * 60);
        await ledgerApi.createTimeEntry({
          activity_date: isoDate,
          worker_name: timeWorker,
          customer_id: timeCustomerId,
          service_item_id: timeServiceItemId || null,
          description: `${timeDesc} (${dayLabels[i]} ${isoDate})`,
          duration_minutes: mins,
          hourly_rate_cents: hourlyRateCents,
          is_billable: timeBillable,
        });
        createdCount++;
        totalMinutes += mins;
      }

      if (createdCount === 0) {
        setBannerError(
          "Please enter positive hours in at least one day of the Mon–Sun weekly timesheet grid."
        );
        return;
      }

      setBannerSuccess(
        `Saved Weekly Timesheet (${createdCount} day entries · ${(totalMinutes / 60).toFixed(2)} total hrs) for ${timeWorker}.`
      );
      await loadAllPhase6Data();
    } catch (err: any) {
      setBannerError(String(err));
    }
  };

  const toggleTimeSelection = (entry: TimeActivityEntry) => {
    if (entry.billing_status !== "UNBILLED" || !entry.is_billable) return;
    setSelectedTimeIds((prev) => {
      const next = new Set(prev);
      if (next.has(entry.id)) {
        next.delete(entry.id);
      } else {
        next.add(entry.id);
      }
      return next;
    });
  };

  const selectedUnbilledEntries = useMemo(
    () =>
      timeEntries.filter(
        (t) =>
          selectedTimeIds.has(t.id) &&
          t.billing_status === "UNBILLED" &&
          t.is_billable
      ),
    [timeEntries, selectedTimeIds]
  );

  const handleConvertSelectedTimeToInvoice = async () => {
    setBannerError(null);
    setBannerSuccess(null);
    if (selectedUnbilledEntries.length === 0) {
      setBannerError(
        "Check at least one UNBILLED time activity in the table to convert into a Customer Invoice."
      );
      return;
    }
    const custId = selectedUnbilledEntries[0].customer_id;
    const sameCustIds = selectedUnbilledEntries
      .filter((t) => t.customer_id === custId)
      .map((t) => t.id);

    try {
      const inv = await ledgerApi.convertTimeEntriesToInvoice({
        customer_id: custId,
        time_entry_ids: sameCustIds,
        invoice_date: convInvDate,
        due_date: convDueDate,
        ar_account_id: convArAcctId,
        default_income_account_id: convIncomeAcctId,
        memo: `Billable time activities converted on ${convInvDate}`,
      });
      setSelectedTimeIds(new Set());
      setBannerSuccess(
        `Created and posted Invoice #${inv.invoice_number} for ${
          inv.customer_name
        } (${formatCents(inv.total_cents)}) from ${sameCustIds.length} time activity line(s).`
      );
      await loadAllPhase6Data();
      await onDataChanged();
    } catch (err: any) {
      setBannerError(String(err));
    }
  };

  const handleExecuteYearEndClose = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const rec = await ledgerApi.executeYearEndClose({
        fiscal_year_end_date: fyEndDate,
        retained_earnings_account_id: closeReAcctId,
        set_period_lock_to_fiscal_end: closeLockPeriod,
        memo: closeMemo,
      });
      setBannerSuccess(
        `Fiscal Year-End Close (${rec.fiscal_year_end_date}) completed! Rolled Net Income of ${formatCents(
          rec.net_income_cents
        )} into ${rec.retained_earnings_account_name}.`
      );
      await loadAllPhase6Data();
      await onDataChanged();
    } catch (err: any) {
      setBannerError(String(err));
    }
  };

  const invItemOptions = useMemo(
    () =>
      (invReport?.rows ?? []).map((r) => ({
        value: r.item_id,
        label: `${r.item_name} (${r.quantity_on_hand} on hand @ ${formatCents(
          r.average_cost_cents
        )})`,
      })),
    [invReport]
  );

  const customerOptions = useMemo(
    () =>
      customers.map((c) => ({
        value: c.id,
        label: `${c.name}${c.company_name ? ` — ${c.company_name}` : ""}`,
      })),
    [customers]
  );

  const vendorOptions = useMemo(
    () => [
      { value: "", label: "State Board of Equalization / Default Tax Agency" },
      ...vendors.map((v) => ({
        value: v.id,
        label: v.name,
      })),
    ],
    [vendors]
  );

  const serviceItemOptions = useMemo(
    () =>
      items.map((i) => ({
        value: i.id,
        label: `${i.name} (${i.item_type})`,
      })),
    [items]
  );

  const filteredInvRows = useMemo(() => {
    const rows = invReport?.rows ?? [];
    const q = invSearch.trim().toLowerCase();
    if (!q) return rows;
    return rows.filter(
      (r) =>
        r.item_name.toLowerCase().includes(q) ||
        r.description.toLowerCase().includes(q) ||
        r.item_type.toLowerCase().includes(q) ||
        formatCents(r.asset_value_cents).toLowerCase().includes(q) ||
        formatCents(r.average_cost_cents).toLowerCase().includes(q)
    );
  }, [invReport, invSearch]);

  const filteredInvAdjustments = useMemo(() => {
    const q = invSearch.trim().toLowerCase();
    if (!q) return invAdjustments;
    return invAdjustments.filter(
      (a) =>
        a.reference_number.toLowerCase().includes(q) ||
        a.adjustment_date.toLowerCase().includes(q) ||
        a.item_name.toLowerCase().includes(q) ||
        a.adjustment_account_name.toLowerCase().includes(q) ||
        a.memo.toLowerCase().includes(q) ||
        formatCents(a.value_change_cents).toLowerCase().includes(q)
    );
  }, [invAdjustments, invSearch]);

  const filteredMemorized = useMemo(() => {
    const q = memSearch.trim().toLowerCase();
    if (!q) return memorizedList;
    return memorizedList.filter(
      (m) =>
        m.name.toLowerCase().includes(q) ||
        m.category.toLowerCase().includes(q) ||
        m.frequency.toLowerCase().includes(q) ||
        m.next_due_date.toLowerCase().includes(q) ||
        m.memo.toLowerCase().includes(q) ||
        formatCents(m.total_amount_cents).toLowerCase().includes(q) ||
        m.lines.some(
          (l) =>
            l.account_code.toLowerCase().includes(q) ||
            l.account_name.toLowerCase().includes(q) ||
            l.description.toLowerCase().includes(q)
        )
    );
  }, [memorizedList, memSearch]);

  const filteredTaxRows = useMemo(() => {
    const rows = taxReport?.rows ?? [];
    const q = taxSearch.trim().toLowerCase();
    if (!q) return rows;
    return rows.filter(
      (r) =>
        r.code.toLowerCase().includes(q) ||
        r.name.toLowerCase().includes(q) ||
        r.tax_agency_name.toLowerCase().includes(q) ||
        formatCents(r.gross_sales_cents).toLowerCase().includes(q) ||
        formatCents(r.tax_collected_cents).toLowerCase().includes(q)
    );
  }, [taxReport, taxSearch]);

  const filteredTimeEntries = useMemo(() => {
    const q = timeSearch.trim().toLowerCase();
    if (!q) return timeEntries;
    return timeEntries.filter(
      (t) =>
        t.customer_name.toLowerCase().includes(q) ||
        t.worker_name.toLowerCase().includes(q) ||
        t.description.toLowerCase().includes(q) ||
        t.activity_date.toLowerCase().includes(q) ||
        t.billing_status.toLowerCase().includes(q) ||
        formatCents(t.billable_amount_cents).toLowerCase().includes(q)
    );
  }, [timeEntries, timeSearch]);

  const filteredCloseAccounts = useMemo(() => {
    const all = [
      ...(closePreview?.revenue_accounts ?? []),
      ...(closePreview?.expense_accounts ?? []),
    ];
    const q = closeSearch.trim().toLowerCase();
    if (!q) return all;
    return all.filter(
      (r) =>
        r.account_code.toLowerCase().includes(q) ||
        r.account_name.toLowerCase().includes(q) ||
        r.account_type.toLowerCase().includes(q) ||
        formatCents(r.balance_cents).toLowerCase().includes(q)
    );
  }, [closePreview, closeSearch]);

  // Phase 12–16 Action Handlers
  const handleAddEmployee = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const saved = await ledgerApi.upsertEmployee({
        id: null,
        name: empName,
        email: "",
        phone: "",
        role_title: empRole,
        compensation_type: empCompType,
        annual_salary_cents: parseDollarsToCents(empAnnualSalaryStr),
        hourly_rate_cents: parseDollarsToCents(empHourlyRateStr),
        filing_status: empFilingStatus,
        allowances: 1,
        bank_routing_masked: "****4820",
      });
      setEmpName("");
      setBannerSuccess(`Saved Employee '${saved.name}' (${saved.role_title}).`);
      await loadAllPhase6Data();
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleRunPayrollBatch = async () => {
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const checks = await Promise.all(
        employees
          .filter((e) => e.is_active)
          .map((emp) =>
            ledgerApi.runEmployeePayroll({
              employee_id: emp.id,
              pay_period_start: payPeriodStart,
              pay_period_end: payPeriodEnd,
              pay_date: payDateStr,
              hours_worked_hundredths: 8000,
              bank_account_id:
                payTaxBankAcctId || accounts[0]?.account.id || "",
              expense_account_id: null,
              liability_account_id: null,
              memo: `Bi-weekly payroll run (${payPeriodStart} to ${payPeriodEnd})`,
            })
          )
      );
      const totalGross = checks.reduce((s, c) => s + c.gross_pay_cents, 0);
      const totalNet = checks.reduce((s, c) => s + c.net_pay_cents, 0);
      setBannerSuccess(
        `Processed ${checks.length} Paychecks (Gross: ${formatCents(totalGross)}, Net Disbursed: ${formatCents(totalNet)}) and posted multi-split GL journal entries!`
      );
      await loadAllPhase6Data();
      await onDataChanged();
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handlePayPayrollLiabilities = async () => {
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const amtCents = parseDollarsToCents(payLiabAmountStr);
      await ledgerApi.payPayrollLiabilities({
        payment_date: payDateStr,
        reference_number: "EFTPS-2026Q4",
        bank_account_id: payTaxBankAcctId || accounts[0]?.account.id || "",
        liability_account_id:
          payTaxPayableAcctId || accounts[0]?.account.id || "",
        amount_cents: amtCents,
        memo: "Remit accrued Payroll Tax Liabilities (FIT/SIT/FICA/Medicare)",
      });
      setBannerSuccess(
        `Remitted ${formatCents(amtCents)} in accrued Payroll Tax Liabilities (FIT/SIT/FICA/Medicare) to IRS & State Tax Agencies.`
      );
      await loadAllPhase6Data();
      await onDataChanged();
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleSaveUniformBudget = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const mCents = parseDollarsToCents(budgetMonthlyAmountStr);
      const saved = await ledgerApi.upsertBudgetTarget({
        account_id: budgetAccountId,
        fiscal_year: budgetFiscalYear,
        monthly_cents: Array(12).fill(mCents),
      });
      setBannerSuccess(
        `Saved 12-Month Budget for ${saved.account_code} · ${saved.account_name} (${formatCents(saved.annual_cents)}/yr).`
      );
      await loadAllPhase6Data();
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleAutofillBudgets = async () => {
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const updated = await ledgerApi.autofillBudgetFromActuals(
        budgetFiscalYear,
        500
      );
      setBudgetTargets(updated);
      setBannerSuccess(
        `Auto-populated ${updated.length} P&L account budgets from actual activity (+5.00% growth target).`
      );
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleSaveFixedAsset = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const saved = await ledgerApi.upsertFixedAsset({
        id: null,
        asset_number: faNumber,
        name: faName,
        category: faCategory,
        purchase_date: faPurchaseDate,
        purchase_cost_cents: parseDollarsToCents(faCostStr),
        salvage_value_cents: parseDollarsToCents(faSalvageStr),
        useful_life_months: Math.max(12, Number(faUsefulMonths) || 60),
        depreciation_method: faMethod,
        asset_account_id: null,
        accum_depr_account_id: null,
        depr_expense_account_id: null,
      });
      setFaName("");
      setBannerSuccess(
        `Registered Fixed Asset ${saved.asset_number} · ${saved.name} (${formatCents(saved.purchase_cost_cents)}).`
      );
      await loadAllPhase6Data();
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleDepreciateAsset = async (assetId: string) => {
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const updated = await ledgerApi.recordFixedAssetDepreciation({
        asset_id: assetId,
        depreciation_date: todayIsoDate(),
        months_to_depreciate: 1,
        memo: "Automated Monthly Fixed Asset Depreciation",
      });
      setBannerSuccess(
        `Recorded monthly depreciation for ${updated.asset_number} (${updated.name}) — New Net Book Value: ${formatCents(updated.net_book_value_cents)}.`
      );
      await loadAllPhase6Data();
      await onDataChanged();
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleSaveCurrencyRate = async (e: React.FormEvent) => {
    e.preventDefault();
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const rateMicros = Math.max(
        1,
        Math.round((Number(fxRateStr) || 1) * 1_000_000)
      );
      const saved = await ledgerApi.upsertCurrencyRate({
        currency_code: fxCode,
        currency_name: fxName,
        symbol: fxSymbol,
        rate_to_usd_micros: rateMicros,
      });
      setBannerSuccess(
        `Updated Exchange Rate for ${saved.currency_code} (${saved.currency_name}): 1 ${saved.currency_code} = ${(saved.rate_to_usd_micros / 1_000_000).toFixed(4)} USD.`
      );
      await loadAllPhase6Data();
    } catch (err) {
      setBannerError(String(err));
    }
  };

  return (
    <div className="flex flex-col h-full bg-slate-950 text-slate-100">
      {/* Top Workspace Header & Sub-Tab Bar */}
      <div className="px-6 py-4 border-b border-slate-800 bg-slate-900/60 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <Package className="w-5 h-5 text-emerald-400" />
            <h1 className="text-lg font-bold text-white tracking-tight">
              Inventory, Payroll, Budgets, Fixed Assets, Sales Tax &amp; Year-End Close
            </h1>
          </div>
          <p className="text-xs text-slate-400 mt-0.5">
            Complete QuickBooks Desktop Enterprise operations suite: perpetual
            inventory, payroll &amp; tax withholdings, 12-month budgets, fixed
            asset depreciation, multi-currency rates, and audit trail
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 bg-slate-900 p-1 rounded-xl border border-slate-800">
          {(
            [
              {
                id: "INVENTORY",
                label: "Inventory & Valuation",
                icon: <Package className="w-3.5 h-3.5" />,
              },
              {
                id: "PAYROLL",
                label: `Payroll (${employees.length})`,
                icon: <Users className="w-3.5 h-3.5" />,
              },
              {
                id: "BUDGETS",
                label: "Budgets & Forecast",
                icon: <Calculator className="w-3.5 h-3.5" />,
              },
              {
                id: "FIXED_ASSETS",
                label: `Fixed Assets (${fixedAssets.length})`,
                icon: <Building2 className="w-3.5 h-3.5" />,
              },
              {
                id: "CURRENCY_AUDIT",
                label: "FX & Audit Trail",
                icon: <Coins className="w-3.5 h-3.5" />,
              },
              {
                id: "MEMORIZED",
                label: `Memorized (${memorizedList.length})`,
                icon: <CalendarClock className="w-3.5 h-3.5" />,
              },
              {
                id: "SALES_TAX",
                label: "Sales Tax Center",
                icon: <Receipt className="w-3.5 h-3.5" />,
              },
              {
                id: "TIME_TRACKING",
                label: "Time & Billable Hours",
                icon: <Clock className="w-3.5 h-3.5" />,
              },
              {
                id: "YEAR_END_CLOSE",
                label: "Year-End Closing",
                icon: <Lock className="w-3.5 h-3.5" />,
              },
            ] as {
              id: CompanyOpsSubTab;
              label: string;
              icon: React.ReactNode;
            }[]
          ).map((t) => (
            <button
              key={t.id}
              onClick={() => setSubTab(t.id)}
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
                subTab === t.id
                  ? "bg-emerald-500 text-slate-950 shadow-sm"
                  : "text-slate-300 hover:text-white hover:bg-slate-800"
              }`}
            >
              {t.icon}
              {t.label}
            </button>
          ))}
        </div>
      </div>

      {/* Banners */}
      {bannerError && (
        <div className="mx-6 mt-4 px-4 py-2.5 rounded-lg bg-rose-500/10 border border-rose-500/30 text-rose-300 text-xs flex items-center justify-between">
          <div className="flex items-center gap-2">
            <AlertTriangle className="w-4 h-4 shrink-0 text-rose-400" />
            <span>{bannerError}</span>
          </div>
          <button
            onClick={() => setBannerError(null)}
            className="text-rose-300 hover:text-white font-bold ml-4"
          >
            ✕
          </button>
        </div>
      )}
      {bannerSuccess && (
        <div className="mx-6 mt-4 px-4 py-2.5 rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-emerald-300 text-xs flex items-center justify-between">
          <div className="flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4 shrink-0 text-emerald-400" />
            <span>{bannerSuccess}</span>
          </div>
          <button
            onClick={() => setBannerSuccess(null)}
            className="text-emerald-300 hover:text-white font-bold ml-4"
          >
            ✕
          </button>
        </div>
      )}

      {/* Main Content */}
      <div className="flex-1 overflow-y-auto p-6 space-y-6">
        {/* ═══════════════════════════════════════════════════════════════════
            TAB 1: INVENTORY VALUATION & QUANTITY/VALUE ADJUSTMENTS
           ═══════════════════════════════════════════════════════════════════ */}
        {subTab === "INVENTORY" && (
          <div className="space-y-6">
            {/* Summary KPI Cards */}
            <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Total Units on Hand
                </div>
                <div className="text-xl font-bold font-mono text-white mt-1">
                  {invReport?.total_quantity ?? 0} units
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  Across {invReport?.rows.length ?? 0} Inventory Parts &amp;
                  Assemblies
                </div>
              </div>
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Total Inventory Asset Value
                </div>
                <div className="text-xl font-bold font-mono text-emerald-400 mt-1">
                  {formatCents(invReport?.total_asset_value_cents ?? 0)}
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  Weighted Average Cost Basis (1300)
                </div>
              </div>
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Estimated Retail Value
                </div>
                <div className="text-xl font-bold font-mono text-sky-400 mt-1">
                  {formatCents(invReport?.total_retail_value_cents ?? 0)}
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  Gross margin potential:{" "}
                  {formatCents(
                    (invReport?.total_retail_value_cents ?? 0) -
                      (invReport?.total_asset_value_cents ?? 0)
                  )}
                </div>
              </div>
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Low-Stock Reorder Alerts
                </div>
                <div
                  className={`text-xl font-bold font-mono mt-1 ${
                    (invReport?.reorder_alert_count ?? 0) > 0
                      ? "text-amber-400"
                      : "text-emerald-400"
                  }`}
                >
                  {invReport?.reorder_alert_count ?? 0} item(s)
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  Items at or below Reorder Point
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 xl:grid-cols-12 gap-6">
              {/* Left 8 Columns: Inventory Valuation Summary Table */}
              <div className="xl:col-span-8 rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
                <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex items-center justify-between">
                  <div>
                    <h2 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                      Inventory Valuation Summary (As of {invAsOfDate})
                    </h2>
                    <p className="text-[11px] text-slate-400">
                      Click any row to load into Adjust Quantity/Value, or click{" "}
                      <span className="text-emerald-300 font-semibold">
                        Edit Product
                      </span>{" "}
                      to edit full product details
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <div className="relative w-56">
                      <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                      <input
                        type="text"
                        value={invSearch}
                        onChange={(e) => setInvSearch(e.target.value)}
                        placeholder="Search item, description, value..."
                        className="w-full pl-8 pr-7 py-1 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
                      />
                      {invSearch && (
                        <button
                          type="button"
                          onClick={() => setInvSearch("")}
                          className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                        >
                          <X className="w-3.5 h-3.5" />
                        </button>
                      )}
                    </div>
                    <input
                      type="date"
                      value={invAsOfDate}
                      onChange={(e) => setInvAsOfDate(e.target.value)}
                      className="px-2.5 py-1 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                    />
                    <button
                      type="button"
                      onClick={handleOpenNewProduct}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold cursor-pointer"
                    >
                      <Plus className="w-3.5 h-3.5" />
                      New Product
                    </button>
                    <button
                      onClick={loadAllPhase6Data}
                      className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 cursor-pointer"
                      title="Refresh Valuation"
                    >
                      <RefreshCw
                        className={`w-3.5 h-3.5 ${
                          loading ? "animate-spin" : ""
                        }`}
                      />
                    </button>
                  </div>
                </div>
                <div className="overflow-x-auto">
                  <table className="w-full text-xs text-left">
                    <thead className="text-[10px] uppercase tracking-wider text-slate-400 bg-slate-950/60 border-b border-slate-800">
                      <tr>
                        <th className="py-2.5 px-3">Product / SKU</th>
                        <th className="py-2.5 px-2">Type</th>
                        <th className="py-2.5 px-2 text-right">On Hand</th>
                        <th className="py-2.5 px-2 text-right">Reorder</th>
                        <th className="py-2.5 px-2 text-right">Avg Cost</th>
                        <th className="py-2.5 px-2 text-right">Sales Price</th>
                        <th className="py-2.5 px-2 text-right">Asset Value</th>
                        <th className="py-2.5 px-2 text-right">Retail Value</th>
                        <th className="py-2.5 px-2 text-right">% Inv</th>
                        <th className="py-2.5 px-2 text-center">Status</th>
                        <th className="py-2.5 px-3 text-right">Action</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {filteredInvRows.map((r) => (
                        <tr
                          key={r.item_id}
                          onClick={() =>
                            handleSelectInventoryItemForAdjustment(r.item_id)
                          }
                          onDoubleClick={() => handleOpenEditProduct(r.item_id)}
                          className={`hover:bg-slate-800/50 cursor-pointer transition ${
                            adjItemId === r.item_id ? "bg-emerald-500/10" : ""
                          }`}
                        >
                          <td className="py-2.5 px-3">
                            {r.item_name.includes(" — ") ? (
                              <>
                                <div className="font-semibold text-white">
                                  {r.item_name.split(" — ").slice(1).join(" — ")}
                                </div>
                                <div className="flex items-center gap-1.5 mt-0.5">
                                  <span className="px-1.5 py-0.2 rounded bg-emerald-500/15 text-emerald-300 font-mono text-[10px] font-semibold">
                                    SKU: {r.item_name.split(" — ")[0]}
                                  </span>
                                  <span className="text-[11px] text-slate-400 truncate max-w-xs">
                                    {r.description}
                                  </span>
                                </div>
                              </>
                            ) : (
                              <>
                                <div className="font-semibold text-white">
                                  {r.item_name}
                                </div>
                                <div className="text-[11px] text-slate-400 truncate max-w-xs">
                                  {r.description}
                                </div>
                              </>
                            )}
                          </td>
                          <td className="py-2.5 px-2">
                            <span className="px-2 py-0.5 rounded bg-slate-800 text-slate-300 font-mono text-[10px]">
                              {r.item_type}
                            </span>
                          </td>
                          <td className="py-2.5 px-2 text-right font-mono font-bold text-white">
                            {r.quantity_on_hand}
                          </td>
                          <td className="py-2.5 px-2 text-right font-mono text-slate-400">
                            {r.reorder_point}
                          </td>
                          <td className="py-2.5 px-2 text-right font-mono text-slate-200">
                            {formatCents(r.average_cost_cents)}
                          </td>
                          <td className="py-2.5 px-2 text-right font-mono text-sky-300">
                            {formatCents(r.sales_price_cents)}
                          </td>
                          <td className="py-2.5 px-2 text-right font-mono font-semibold text-emerald-400">
                            {formatCents(r.asset_value_cents)}
                          </td>
                          <td className="py-2.5 px-2 text-right font-mono text-sky-400">
                            {formatCents(r.retail_value_cents)}
                          </td>
                          <td className="py-2.5 px-2 text-right font-mono text-slate-300">
                            {(r.percent_of_total_bps / 100).toFixed(1)}%
                          </td>
                          <td className="py-2.5 px-2 text-center">
                            {r.needs_reorder ? (
                              <span className="px-2 py-0.5 rounded bg-amber-500/15 text-amber-300 border border-amber-500/30 font-mono text-[10px]">
                                REORDER
                              </span>
                            ) : (
                              <span className="px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 font-mono text-[10px]">
                                IN STOCK
                              </span>
                            )}
                          </td>
                          <td
                            className="py-2.5 px-3 text-right"
                            onClick={(e) => e.stopPropagation()}
                          >
                            <button
                              type="button"
                              onClick={() => handleOpenEditProduct(r.item_id)}
                              className="px-2.5 py-1 rounded-md border border-emerald-500/40 bg-emerald-500/10 hover:bg-emerald-500/20 text-emerald-300 text-[11px] font-semibold cursor-pointer"
                            >
                              Edit Product
                            </button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>

              {/* Right 4 Columns: Adjust Quantity/Value on Hand Form */}
              <form
                onSubmit={handleCreateInventoryAdjustment}
                className="xl:col-span-4 rounded-xl border border-slate-800 bg-slate-900/50 p-4 space-y-3"
              >
                <div className="border-b border-slate-800 pb-2.5">
                  <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                    Adjust Quantity / Value on Hand
                  </h3>
                  <p className="text-[11px] text-slate-400 mt-0.5">
                    Automatically posts a balanced{" "}
                    <span className="font-mono text-slate-300">INV_ADJUST</span>{" "}
                    Journal Entry
                  </p>
                </div>

                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Inventory Item / Assembly
                  </label>
                  <ThemedSelect
                    value={adjItemId}
                    onChange={handleSelectInventoryItemForAdjustment}
                    options={invItemOptions}
                  />
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Adjustment Date
                    </label>
                    <input
                      type="date"
                      value={adjDate}
                      onChange={(e) => setAdjDate(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Reference #
                    </label>
                    <input
                      type="text"
                      value={adjRefNo}
                      onChange={(e) => setAdjRefNo(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                    />
                  </div>
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      New Quantity on Hand
                    </label>
                    <input
                      type="number"
                      min={0}
                      value={adjNewQty}
                      onChange={(e) => setAdjNewQty(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Unit Average Cost ($)
                    </label>
                    <input
                      type="text"
                      value={adjUnitCostStr}
                      onChange={(e) => setAdjUnitCostStr(e.target.value)}
                      placeholder="250.00"
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono text-right"
                    />
                  </div>
                </div>

                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Inventory Asset Account (1300)
                  </label>
                  <AccountSelect
                    accounts={accounts}
                    value={adjAssetAcctId}
                    onChange={setAdjAssetAcctId}
                  />
                </div>

                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Adjustment Offset Account (COGS / Shrinkage)
                  </label>
                  <AccountSelect
                    accounts={accounts}
                    value={adjOffsetAcctId}
                    onChange={setAdjOffsetAcctId}
                  />
                </div>

                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Adjustment Memo
                  </label>
                  <input
                    type="text"
                    value={adjMemo}
                    onChange={(e) => setAdjMemo(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                  />
                </div>

                <button
                  type="submit"
                  className="w-full py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs transition cursor-pointer"
                >
                  Post Inventory Adjustment
                </button>
              </form>
            </div>

            {/* Inventory Adjustments Audit History */}
            {invAdjustments.length > 0 && (
              <div className="rounded-xl border border-slate-800 bg-slate-900/40 overflow-hidden">
                <div className="px-4 py-2.5 bg-slate-900 border-b border-slate-800">
                  <span className="text-xs font-bold uppercase tracking-wider text-slate-300">
                    Inventory Adjustment History ({filteredInvAdjustments.length})
                  </span>
                </div>
                <div className="overflow-x-auto">
                  <table className="w-full text-xs text-left">
                    <thead className="text-[10px] uppercase tracking-wider text-slate-400 bg-slate-950/60 border-b border-slate-800">
                      <tr>
                        <th className="py-2 px-3">Date</th>
                        <th className="py-2 px-3">Ref #</th>
                        <th className="py-2 px-3">Item</th>
                        <th className="py-2 px-3 text-right">Qty Change</th>
                        <th className="py-2 px-3 text-right">Value Change</th>
                        <th className="py-2 px-3">Adjustment Account</th>
                        <th className="py-2 px-3">Memo</th>
                        <th className="py-2 px-3 text-right">GL Entry</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {filteredInvAdjustments.map((a) => (
                        <tr key={a.id} className="hover:bg-slate-800/40">
                          <td className="py-2 px-3 font-mono text-slate-300">
                            {a.adjustment_date}
                          </td>
                          <td className="py-2 px-3 font-mono font-semibold text-white">
                            {a.reference_number}
                          </td>
                          <td className="py-2 px-3 text-slate-200">
                            {a.item_name}
                          </td>
                          <td className="py-2 px-3 text-right font-mono text-white">
                            {a.old_qty} → {a.new_qty} (
                            {a.qty_change >= 0
                              ? `+${a.qty_change}`
                              : a.qty_change}
                            )
                          </td>
                          <td
                            className={`py-2 px-3 text-right font-mono font-semibold ${
                              a.value_change_cents >= 0
                                ? "text-emerald-400"
                                : "text-rose-400"
                            }`}
                          >
                            {formatCents(a.value_change_cents)}
                          </td>
                          <td className="py-2 px-3 text-slate-300">
                            {a.adjustment_account_name}
                          </td>
                          <td className="py-2 px-3 text-slate-400">{a.memo}</td>
                          <td className="py-2 px-3 text-right">
                            <button
                              onClick={() =>
                                onInspectJournalEntry(a.journal_entry_id)
                              }
                              className="text-emerald-400 hover:underline font-mono text-[11px] cursor-pointer"
                            >
                              Inspect JE →
                            </button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            )}
          </div>
        )}

        {/* ═══════════════════════════════════════════════════════════════════
            TAB 2: MEMORIZED (RECURRING) TRANSACTIONS (QuickBooks Ctrl+T)
           ═══════════════════════════════════════════════════════════════════ */}
        {subTab === "MEMORIZED" && (
          <div className="grid grid-cols-1 xl:grid-cols-12 gap-6">
            {/* Left 8 Columns: Memorized Transaction List */}
            <div className="xl:col-span-8 rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
              <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex items-center justify-between gap-3">
                <div>
                  <h2 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                    Memorized Transaction List ({filteredMemorized.length})
                  </h2>
                  <p className="text-[11px] text-slate-400">
                    Click &ldquo;Enter / Post Now&rdquo; to post the scheduled
                    entry and advance Next Due Date
                  </p>
                </div>
                <div className="relative w-64">
                  <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                  <input
                    type="text"
                    value={memSearch}
                    onChange={(e) => setMemSearch(e.target.value)}
                    placeholder="Search template, account, frequency, $..."
                    className="w-full pl-8 pr-7 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
                  />
                  {memSearch && (
                    <button
                      type="button"
                      onClick={() => setMemSearch("")}
                      className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              </div>

              <div className="overflow-x-auto">
                <table className="w-full text-xs text-left">
                  <thead className="text-[10px] uppercase tracking-wider text-slate-400 bg-slate-950/60 border-b border-slate-800">
                    <tr>
                      <th className="py-2.5 px-3">Template Name</th>
                      <th className="py-2.5 px-3">Type</th>
                      <th className="py-2.5 px-3">Frequency</th>
                      <th className="py-2.5 px-3">Next Due</th>
                      <th className="py-2.5 px-3">Last Posted</th>
                      <th className="py-2.5 px-3 text-right">Amount</th>
                      <th className="py-2.5 px-3 text-right">Actions</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {filteredMemorized.map((m) => (
                      <tr key={m.id} className="hover:bg-slate-800/40">
                        <td className="py-2.5 px-3">
                          <div className="font-semibold text-white">
                            {m.name}
                          </div>
                          <div className="text-[11px] text-slate-400">
                            {m.lines
                              .map(
                                (l) => `${l.account_code} ${l.account_name}`
                              )
                              .join(" ↔ ")}
                          </div>
                        </td>
                        <td className="py-2.5 px-3">
                          <span className="px-2 py-0.5 rounded bg-slate-800 text-slate-200 font-mono text-[10px]">
                            {m.category}
                          </span>
                        </td>
                        <td className="py-2.5 px-3 font-mono text-sky-400">
                          {m.frequency}
                        </td>
                        <td className="py-2.5 px-3 font-mono font-semibold text-amber-300">
                          {m.next_due_date}
                        </td>
                        <td className="py-2.5 px-3 font-mono text-slate-400">
                          {m.last_posted_date || "Never"}
                        </td>
                        <td className="py-2.5 px-3 text-right font-mono font-bold text-emerald-400">
                          {formatCents(m.total_amount_cents)}
                        </td>
                        <td className="py-2.5 px-3 text-right">
                          <div className="inline-flex items-center gap-1.5">
                            <button
                              onClick={() => handlePostMemorizedNow(m)}
                              className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-[11px] cursor-pointer"
                            >
                              <Play className="w-3 h-3" />
                              Enter Now
                            </button>
                            <button
                              onClick={() => handleDeleteMemorized(m.id)}
                              className="p-1 rounded-lg bg-slate-800 hover:bg-rose-500/20 text-slate-400 hover:text-rose-400 cursor-pointer"
                              title="Delete Memorized Template"
                            >
                              <Trash2 className="w-3.5 h-3.5" />
                            </button>
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>

            {/* Right 4 Columns: Memorize New Recurring Transaction */}
            <form
              onSubmit={handleCreateMemorized}
              className="xl:col-span-4 rounded-xl border border-slate-800 bg-slate-900/50 p-4 space-y-3"
            >
              <div className="border-b border-slate-800 pb-2.5">
                <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                  + Memorize Recurring Transaction
                </h3>
                <p className="text-[11px] text-slate-400 mt-0.5">
                  Save a recurring lease, bill, payroll, or depreciation entry
                </p>
              </div>

              <div>
                <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                  Template Name
                </label>
                <input
                  type="text"
                  required
                  value={memName}
                  onChange={(e) => setMemName(e.target.value)}
                  placeholder="e.g. Monthly Fiber Internet Service"
                  className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Category
                  </label>
                  <ThemedSelect
                    value={memCategory}
                    onChange={setMemCategory}
                    options={[
                      { value: "BILL", label: "Recurring Bill" },
                      { value: "CHECK", label: "Recurring Check / ACH" },
                      { value: "PAYROLL", label: "Payroll Template" },
                      { value: "DEPRECIATION", label: "Depreciation" },
                      { value: "GENERAL", label: "General Journal" },
                    ]}
                  />
                </div>
                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Frequency
                  </label>
                  <ThemedSelect
                    value={memFrequency}
                    onChange={setMemFrequency}
                    options={[
                      { value: "WEEKLY", label: "Weekly" },
                      { value: "BIWEEKLY", label: "Bi-Weekly (Every 2 Wks)" },
                      { value: "MONTHLY", label: "Monthly" },
                      { value: "QUARTERLY", label: "Quarterly" },
                      { value: "ANNUALLY", label: "Annually" },
                    ]}
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Next Due Date
                  </label>
                  <input
                    type="date"
                    value={memNextDue}
                    onChange={(e) => setMemNextDue(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                  />
                </div>
                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Amount ($)
                  </label>
                  <input
                    type="text"
                    value={memAmountStr}
                    onChange={(e) => setMemAmountStr(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono text-right"
                  />
                </div>
              </div>

              <div>
                <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                  Debit Account (Expense / Asset)
                </label>
                <AccountSelect
                  accounts={accounts}
                  value={memDebitAcctId}
                  onChange={setMemDebitAcctId}
                />
              </div>

              <div>
                <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                  Credit Account (Bank / Card / Liability)
                </label>
                <AccountSelect
                  accounts={accounts}
                  value={memCreditAcctId}
                  onChange={setMemCreditAcctId}
                />
              </div>

              <div>
                <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                  Memo
                </label>
                <input
                  type="text"
                  value={memMemo}
                  onChange={(e) => setMemMemo(e.target.value)}
                  placeholder="Optional recurring memo"
                  className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                />
              </div>

              <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={memAutoPost}
                  onChange={(e) => setMemAutoPost(e.target.checked)}
                />
                Mark as Auto-Enter on Due Date
              </label>

              <button
                type="submit"
                className="w-full py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs transition cursor-pointer flex items-center justify-center gap-1.5"
              >
                <Plus className="w-3.5 h-3.5" />
                Memorize Transaction
              </button>
            </form>
          </div>
        )}

        {/* ═══════════════════════════════════════════════════════════════════
            TAB 3: SALES TAX CENTER (Liability Report, Codes & Pay Sales Tax)
           ═══════════════════════════════════════════════════════════════════ */}
        {subTab === "SALES_TAX" && (
          <div className="space-y-6">
            {/* Sales Tax KPIs */}
            <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Gross Invoiced Sales
                </div>
                <div className="text-xl font-bold font-mono text-white mt-1">
                  {formatCents(taxReport?.total_gross_sales_cents ?? 0)}
                </div>
              </div>
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Taxable Sales
                </div>
                <div className="text-xl font-bold font-mono text-sky-400 mt-1">
                  {formatCents(taxReport?.total_taxable_sales_cents ?? 0)}
                </div>
              </div>
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Sales Tax Collected
                </div>
                <div className="text-xl font-bold font-mono text-amber-400 mt-1">
                  {formatCents(taxReport?.total_tax_collected_cents ?? 0)}
                </div>
              </div>
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  2100 · Sales Tax Payable Balance
                </div>
                <div className="text-xl font-bold font-mono text-emerald-400 mt-1">
                  {formatCents(
                    taxReport?.current_tax_payable_balance_cents ?? 0
                  )}
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 xl:grid-cols-12 gap-6">
              {/* Left 8 Columns: Sales Tax Liability Report + Add Tax Code */}
              <div className="xl:col-span-8 space-y-6">
                <div className="rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
                  <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <h2 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                        Sales Tax Liability Report ({taxStartDate} to{" "}
                        {taxEndDate})
                      </h2>
                    </div>
                    <div className="flex items-center gap-2">
                      <div className="relative w-52">
                        <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                        <input
                          type="text"
                          value={taxSearch}
                          onChange={(e) => setTaxSearch(e.target.value)}
                          placeholder="Search code, agency..."
                          className="w-full pl-8 pr-7 py-1 rounded bg-slate-950 border border-slate-700 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
                        />
                        {taxSearch && (
                          <button
                            type="button"
                            onClick={() => setTaxSearch("")}
                            className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                          >
                            <X className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
                      <input
                        type="date"
                        value={taxStartDate}
                        onChange={(e) => setTaxStartDate(e.target.value)}
                        className="px-2 py-1 rounded bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                      />
                      <span className="text-xs text-slate-400">to</span>
                      <input
                        type="date"
                        value={taxEndDate}
                        onChange={(e) => setTaxEndDate(e.target.value)}
                        className="px-2 py-1 rounded bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                      />
                    </div>
                  </div>
                  <div className="overflow-x-auto">
                    <table className="w-full text-xs text-left">
                      <thead className="text-[10px] uppercase tracking-wider text-slate-400 bg-slate-950/60 border-b border-slate-800">
                        <tr>
                          <th className="py-2.5 px-3">Code</th>
                          <th className="py-2.5 px-3">Jurisdiction / Name</th>
                          <th className="py-2.5 px-3 text-right">Rate</th>
                          <th className="py-2.5 px-3 text-right">
                            Gross Sales
                          </th>
                          <th className="py-2.5 px-3 text-right">
                            Taxable Sales
                          </th>
                          <th className="py-2.5 px-3 text-right">
                            Tax Collected
                          </th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-800/60">
                        {filteredTaxRows.map((r) => (
                          <tr key={r.code_id} className="hover:bg-slate-800/40">
                            <td className="py-2.5 px-3 font-mono font-bold text-emerald-400">
                              {r.code}
                            </td>
                            <td className="py-2.5 px-3">
                              <div className="font-medium text-white">
                                {r.name}
                              </div>
                              <div className="text-[11px] text-slate-400">
                                Agency: {r.tax_agency_name}
                              </div>
                            </td>
                            <td className="py-2.5 px-3 text-right font-mono text-slate-200">
                              {(r.rate_bps / 100).toFixed(2)}%
                            </td>
                            <td className="py-2.5 px-3 text-right font-mono text-slate-200">
                              {formatCents(r.gross_sales_cents)}
                            </td>
                            <td className="py-2.5 px-3 text-right font-mono text-sky-400">
                              {formatCents(r.taxable_sales_cents)}
                            </td>
                            <td className="py-2.5 px-3 text-right font-mono font-bold text-amber-400">
                              {formatCents(r.tax_collected_cents)}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>

                {/* Add New Tax Code inline bar */}
                <form
                  onSubmit={handleCreateSalesTaxCode}
                  className="rounded-xl border border-slate-800 bg-slate-900/40 p-4 flex flex-wrap items-end gap-3"
                >
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      New Tax Code
                    </label>
                    <input
                      type="text"
                      required
                      value={newTaxCode}
                      onChange={(e) => setNewTaxCode(e.target.value)}
                      placeholder="TX-STATE"
                      className="w-28 px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                    />
                  </div>
                  <div className="flex-1 min-w-[180px]">
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Jurisdiction Name
                    </label>
                    <input
                      type="text"
                      required
                      value={newTaxName}
                      onChange={(e) => setNewTaxName(e.target.value)}
                      placeholder="Texas Comptroller Sales Tax"
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Rate (%)
                    </label>
                    <input
                      type="text"
                      required
                      value={newTaxRatePct}
                      onChange={(e) => setNewTaxRatePct(e.target.value)}
                      className="w-24 px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono text-right"
                    />
                  </div>
                  <button
                    type="submit"
                    className="px-3.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-emerald-400 cursor-pointer"
                  >
                    + Add Tax Rate
                  </button>
                </form>
              </div>

              {/* Right 4 Columns: Pay Sales Tax Window */}
              <form
                onSubmit={handlePaySalesTax}
                className="xl:col-span-4 rounded-xl border border-slate-800 bg-slate-900/50 p-4 space-y-3"
              >
                <div className="border-b border-slate-800 pb-2.5">
                  <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                    Pay Sales Tax (Remit Liability)
                  </h3>
                  <p className="text-[11px] text-slate-400 mt-0.5">
                    Debits <span className="font-mono">2100 Sales Tax Payable</span>{" "}
                    and credits Bank Checking
                  </p>
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Payment Date
                    </label>
                    <input
                      type="date"
                      value={payTaxDate}
                      onChange={(e) => setPayTaxDate(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Tax Period Ending
                    </label>
                    <input
                      type="date"
                      value={payTaxPeriodEnd}
                      onChange={(e) => setPayTaxPeriodEnd(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                    />
                  </div>
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Check / EFT Ref #
                    </label>
                    <input
                      type="text"
                      value={payTaxRefNo}
                      onChange={(e) => setPayTaxRefNo(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Remittance Amount ($)
                    </label>
                    <input
                      type="text"
                      value={payTaxAmountStr}
                      onChange={(e) => setPayTaxAmountStr(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono text-right"
                    />
                  </div>
                </div>

                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Tax Agency Vendor
                  </label>
                  <ThemedSelect
                    value={payTaxVendorId}
                    onChange={setPayTaxVendorId}
                    options={vendorOptions}
                  />
                </div>

                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Pay From Bank Account
                  </label>
                  <AccountSelect
                    accounts={accounts}
                    value={payTaxBankAcctId}
                    onChange={setPayTaxBankAcctId}
                  />
                </div>

                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Sales Tax Payable Liability Account
                  </label>
                  <AccountSelect
                    accounts={accounts}
                    value={payTaxPayableAcctId}
                    onChange={setPayTaxPayableAcctId}
                  />
                </div>

                <button
                  type="submit"
                  className="w-full py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs transition cursor-pointer"
                >
                  Record Sales Tax Payment
                </button>
              </form>
            </div>
          </div>
        )}

        {/* ═══════════════════════════════════════════════════════════════════
            TAB 4: TIME TRACKING & BILLABLE HOURS TO INVOICE
           ═══════════════════════════════════════════════════════════════════ */}
        {subTab === "TIME_TRACKING" && (
          <div className="grid grid-cols-1 xl:grid-cols-12 gap-6">
            {/* Left 8 Columns: Billable Time Entries & Convert to Invoice */}
            <div className="xl:col-span-8 space-y-4">
              <div className="rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
                <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <h2 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                      Time Activity Log &amp; Unbilled Consulting Hours
                    </h2>
                    <p className="text-[11px] text-slate-400">
                      Check <span className="font-mono text-amber-300">UNBILLED</span>{" "}
                      rows below to convert directly into a posted Customer
                      Invoice
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <div className="relative w-56">
                      <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                      <input
                        type="text"
                        value={timeSearch}
                        onChange={(e) => setTimeSearch(e.target.value)}
                        placeholder="Search worker, description, $..."
                        className="w-full pl-8 pr-7 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
                      />
                      {timeSearch && (
                        <button
                          type="button"
                          onClick={() => setTimeSearch("")}
                          className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                        >
                          <X className="w-3.5 h-3.5" />
                        </button>
                      )}
                    </div>
                    <div className="w-56">
                      <ThemedSelect
                        value={timeFilterCustId}
                        onChange={setTimeFilterCustId}
                        options={[
                          { value: "", label: "All Customers & Jobs" },
                          ...customerOptions,
                        ]}
                      />
                    </div>
                  </div>
                </div>

                <div className="overflow-x-auto">
                  <table className="w-full text-xs text-left">
                    <thead className="text-[10px] uppercase tracking-wider text-slate-400 bg-slate-950/60 border-b border-slate-800">
                      <tr>
                        <th className="py-2.5 px-3 text-center">Bill</th>
                        <th className="py-2.5 px-3">Date</th>
                        <th className="py-2.5 px-3">Customer:Job</th>
                        <th className="py-2.5 px-3">Employee / Vendor</th>
                        <th className="py-2.5 px-3 text-right">Hours</th>
                        <th className="py-2.5 px-3 text-right">Rate</th>
                        <th className="py-2.5 px-3 text-right">Amount</th>
                        <th className="py-2.5 px-3 text-center">Status</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {filteredTimeEntries.map((t) => {
                        const checked = selectedTimeIds.has(t.id);
                        const canSelect =
                          t.is_billable && t.billing_status === "UNBILLED";
                        return (
                          <tr
                            key={t.id}
                            onClick={() => toggleTimeSelection(t)}
                            className={`hover:bg-slate-800/40 ${
                              canSelect ? "cursor-pointer" : ""
                            } ${checked ? "bg-emerald-500/10" : ""}`}
                          >
                            <td className="py-2.5 px-3 text-center">
                              <input
                                type="checkbox"
                                disabled={!canSelect}
                                checked={checked}
                                onChange={() => {}}
                              />
                            </td>
                            <td className="py-2.5 px-3 font-mono text-slate-300">
                              {t.activity_date}
                            </td>
                            <td className="py-2.5 px-3 font-semibold text-white">
                              {t.customer_name}
                            </td>
                            <td className="py-2.5 px-3">
                              <div className="text-slate-200">
                                {t.worker_name}
                              </div>
                              <div className="text-[11px] text-slate-400">
                                {t.description}
                              </div>
                            </td>
                            <td className="py-2.5 px-3 text-right font-mono font-bold text-white">
                              {(t.duration_minutes / 60).toFixed(2)}
                            </td>
                            <td className="py-2.5 px-3 text-right font-mono text-slate-300">
                              {formatCents(t.hourly_rate_cents)}/hr
                            </td>
                            <td className="py-2.5 px-3 text-right font-mono font-semibold text-emerald-400">
                              {formatCents(t.billable_amount_cents)}
                            </td>
                            <td className="py-2.5 px-3 text-center">
                              <span
                                className={`px-2 py-0.5 rounded font-mono text-[10px] ${
                                  t.billing_status === "BILLED"
                                    ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                                    : t.billing_status === "UNBILLED"
                                    ? "bg-amber-500/15 text-amber-300 border border-amber-500/30"
                                    : "bg-slate-800 text-slate-400"
                                }`}
                              >
                                {t.billing_status}
                              </span>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>

                {/* Convert Selected Time to Invoice Bar */}
                <div className="p-4 bg-slate-900/90 border-t border-slate-800 flex flex-wrap items-center justify-between gap-3">
                  <div className="text-xs text-slate-300">
                    Selected Unbilled Activities:{" "}
                    <span className="font-mono font-bold text-white">
                      {selectedUnbilledEntries.length}
                    </span>{" "}
                    · Total Billable:{" "}
                    <span className="font-mono font-bold text-emerald-400">
                      {formatCents(
                        selectedUnbilledEntries.reduce(
                          (s, e) => s + e.billable_amount_cents,
                          0
                        )
                      )}
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <input
                      type="date"
                      value={convInvDate}
                      onChange={(e) => setConvInvDate(e.target.value)}
                      className="px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                    />
                    <button
                      type="button"
                      onClick={handleConvertSelectedTimeToInvoice}
                      className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                    >
                      <FileCheck2 className="w-3.5 h-3.5" />
                      Convert Selected Time to Customer Invoice
                    </button>
                  </div>
                </div>
              </div>
            </div>

            {/* Right 4 Columns: Weekly Timesheet Grid (Mon–Sun) OR Single Time Activity */}
            <form
              onSubmit={
                timesheetMode === "WEEKLY"
                  ? handleSaveWeeklyTimesheet
                  : handleCreateTimeEntry
              }
              className="xl:col-span-4 rounded-xl border border-slate-800 bg-slate-900/50 p-4 space-y-3"
            >
              <div className="border-b border-slate-800 pb-2.5 flex items-center justify-between gap-2">
                <div>
                  <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                    {timesheetMode === "WEEKLY"
                      ? "Weekly Timesheet Grid (Mon–Sun)"
                      : "+ Single Time Activity"}
                  </h3>
                  <p className="text-[11px] text-slate-400 mt-0.5">
                    Log employee or contractor hours against a Customer:Job
                  </p>
                </div>
                <div className="inline-flex rounded-lg bg-slate-950 border border-slate-800 p-0.5 text-[11px]">
                  <button
                    type="button"
                    onClick={() => setTimesheetMode("WEEKLY")}
                    className={`px-2 py-1 rounded font-semibold ${
                      timesheetMode === "WEEKLY"
                        ? "bg-emerald-500 text-slate-950"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Weekly Grid
                  </button>
                  <button
                    type="button"
                    onClick={() => setTimesheetMode("SINGLE")}
                    className={`px-2 py-1 rounded font-semibold ${
                      timesheetMode === "SINGLE"
                        ? "bg-emerald-500 text-slate-950"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Single Day
                  </button>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    {timesheetMode === "WEEKLY"
                      ? "Week Starting (Mon)"
                      : "Activity Date"}
                  </label>
                  <input
                    type="date"
                    value={
                      timesheetMode === "WEEKLY" ? weekStartMonday : timeDate
                    }
                    onChange={(e) =>
                      timesheetMode === "WEEKLY"
                        ? setWeekStartMonday(e.target.value)
                        : setTimeDate(e.target.value)
                    }
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                  />
                </div>
                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Employee / Contractor
                  </label>
                  <input
                    type="text"
                    required
                    value={timeWorker}
                    onChange={(e) => setTimeWorker(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                  />
                </div>
              </div>

              <div>
                <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                  Customer:Job
                </label>
                <ThemedSelect
                  value={timeCustomerId}
                  onChange={setTimeCustomerId}
                  options={customerOptions}
                />
              </div>

              <div>
                <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                  Service Item
                </label>
                <ThemedSelect
                  value={timeServiceItemId}
                  onChange={setTimeServiceItemId}
                  options={serviceItemOptions}
                />
              </div>

              {timesheetMode === "WEEKLY" ? (
                <div className="rounded-lg border border-slate-800 bg-slate-950/60 p-2.5 space-y-2">
                  <div className="flex items-center justify-between text-[10px] uppercase tracking-wider text-slate-400 font-semibold">
                    <span>Mon–Sun Daily Hours</span>
                    <span className="font-mono text-emerald-400">
                      Total:{" "}
                      {weeklyDaysHours
                        .reduce((s, v) => s + (parseFloat(v || "0") || 0), 0)
                        .toFixed(1)}{" "}
                      hrs
                    </span>
                  </div>
                  <div className="grid grid-cols-7 gap-1.5">
                    {["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map(
                      (day, idx) => (
                        <div key={day} className="text-center">
                          <div className="text-[10px] font-mono text-slate-400 mb-1">
                            {day}
                          </div>
                          <input
                            type="text"
                            value={weeklyDaysHours[idx] ?? "0"}
                            onChange={(e) =>
                              setWeeklyDaysHours((prev) =>
                                prev.map((v, i) =>
                                  i === idx ? e.target.value : v
                                )
                              )
                            }
                            className="w-full px-1 py-1.5 rounded bg-slate-900 border border-slate-700 text-xs font-mono text-center text-white focus:border-emerald-500 focus:outline-none"
                          />
                        </div>
                      )
                    )}
                  </div>
                  <div className="flex items-center justify-between pt-1">
                    <span className="text-[10px] uppercase tracking-wider text-slate-400 font-semibold">
                      Hourly Rate ($/hr)
                    </span>
                    <input
                      type="text"
                      value={timeRateStr}
                      onChange={(e) => setTimeRateStr(e.target.value)}
                      className="w-28 px-2 py-1 rounded bg-slate-900 border border-slate-700 text-xs text-white font-mono text-right"
                    />
                  </div>
                </div>
              ) : (
                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Hours Worked
                    </label>
                    <input
                      type="text"
                      value={timeHoursStr}
                      onChange={(e) => setTimeHoursStr(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono text-right"
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                      Hourly Rate ($/hr)
                    </label>
                    <input
                      type="text"
                      value={timeRateStr}
                      onChange={(e) => setTimeRateStr(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono text-right"
                    />
                  </div>
                </div>
              )}

              <div>
                <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                  Work Description / Notes
                </label>
                <input
                  type="text"
                  value={timeDesc}
                  onChange={(e) => setTimeDesc(e.target.value)}
                  className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                />
              </div>

              <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={timeBillable}
                  onChange={(e) => setTimeBillable(e.target.checked)}
                />
                Billable to Customer
              </label>

              <button
                type="submit"
                className="w-full py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs transition cursor-pointer"
              >
                {timesheetMode === "WEEKLY"
                  ? "+ Save Weekly Timesheet (Mon–Sun)"
                  : "+ Record Time Activity"}
              </button>
            </form>
          </div>
        )}

        {/* ═══════════════════════════════════════════════════════════════════
            TAB 5: YEAR-END CLOSING & RETAINED EARNINGS ROLLOVER
           ═══════════════════════════════════════════════════════════════════ */}
        {subTab === "YEAR_END_CLOSE" && (
          <div className="space-y-6">
            {/* Year-End Summary Cards */}
            <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Total Revenue to Close
                </div>
                <div className="text-xl font-bold font-mono text-emerald-400 mt-1">
                  {formatCents(closePreview?.total_revenue_cents ?? 0)}
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  {closePreview?.revenue_accounts.length ?? 0} active income
                  account(s)
                </div>
              </div>
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Total Expenses to Close
                </div>
                <div className="text-xl font-bold font-mono text-rose-400 mt-1">
                  {formatCents(closePreview?.total_expense_cents ?? 0)}
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  {closePreview?.expense_accounts.length ?? 0} active expense
                  account(s)
                </div>
              </div>
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Net Income Rollover
                </div>
                <div className="text-xl font-bold font-mono text-sky-400 mt-1">
                  {formatCents(closePreview?.net_income_cents ?? 0)}
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  Transferred to Retained Earnings
                </div>
              </div>
              <div className="p-4 rounded-xl bg-slate-900/70 border border-slate-800">
                <div className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
                  Post-Close Retained Earnings
                </div>
                <div className="text-xl font-bold font-mono text-white mt-1">
                  {formatCents(
                    closePreview?.post_close_retained_earnings_cents ?? 0
                  )}
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  Current:{" "}
                  {formatCents(
                    closePreview?.current_retained_earnings_cents ?? 0
                  )}
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 xl:grid-cols-12 gap-6">
              {/* Left 8 Columns: Income & Expense Accounts Preview */}
              <div className="xl:col-span-8 rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
                <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex items-center justify-between gap-3">
                  <div>
                    <h2 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                      Fiscal Year-End Income &amp; Expense Closing Schedule (As
                      of {fyEndDate})
                    </h2>
                  </div>
                  <div className="relative w-64">
                    <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                    <input
                      type="text"
                      value={closeSearch}
                      onChange={(e) => setCloseSearch(e.target.value)}
                      placeholder="Search account code, name, $..."
                      className="w-full pl-8 pr-7 py-1 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
                    />
                    {closeSearch && (
                      <button
                        type="button"
                        onClick={() => setCloseSearch("")}
                        className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                      >
                        <X className="w-3.5 h-3.5" />
                      </button>
                    )}
                  </div>
                </div>
                <div className="overflow-x-auto">
                  <table className="w-full text-xs text-left">
                    <thead className="text-[10px] uppercase tracking-wider text-slate-400 bg-slate-950/60 border-b border-slate-800">
                      <tr>
                        <th className="py-2 px-3">Code</th>
                        <th className="py-2 px-3">Account Name</th>
                        <th className="py-2 px-3">Type</th>
                        <th className="py-2 px-3 text-right">
                          Pre-Close Balance
                        </th>
                        <th className="py-2 px-3 text-right">
                          Post-Close Balance
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {filteredCloseAccounts.map((row) => (
                        <tr
                          key={row.account_id}
                          className="hover:bg-slate-800/40"
                        >
                          <td className="py-2 px-3 font-mono font-bold text-slate-300">
                            {row.account_code}
                          </td>
                          <td className="py-2 px-3 text-white font-medium">
                            {row.account_name}
                          </td>
                          <td className="py-2 px-3 font-mono text-[10px] text-slate-400">
                            {row.account_type}
                          </td>
                          <td
                            className={`py-2 px-3 text-right font-mono font-semibold ${
                              row.account_type === "REVENUE"
                                ? "text-emerald-400"
                                : "text-amber-300"
                            }`}
                          >
                            {formatCents(row.balance_cents)}
                          </td>
                          <td className="py-2 px-3 text-right font-mono text-slate-500">
                            $0.00
                          </td>
                        </tr>
                      ))}
                      {(closePreview?.revenue_accounts.length ?? 0) === 0 &&
                        (closePreview?.expense_accounts.length ?? 0) === 0 && (
                          <tr>
                            <td
                              colSpan={5}
                              className="py-8 text-center text-slate-400"
                            >
                              All Revenue &amp; Expense accounts are already
                              closed ($0.00 balance) as of {fyEndDate}.
                            </td>
                          </tr>
                        )}
                    </tbody>
                  </table>
                </div>
              </div>

              {/* Right 4 Columns: Execute Year-End Close Form */}
              <form
                onSubmit={handleExecuteYearEndClose}
                className="xl:col-span-4 rounded-xl border border-slate-800 bg-slate-900/50 p-4 space-y-3"
              >
                <div className="border-b border-slate-800 pb-2.5">
                  <div className="flex items-center gap-2">
                    <ShieldAlert className="w-4 h-4 text-amber-400" />
                    <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                      Execute Year-End Close
                    </h3>
                  </div>
                  <p className="text-[11px] text-slate-400 mt-0.5">
                    Posts a balanced{" "}
                    <span className="font-mono text-slate-300">
                      YEAR_END_CLOSE
                    </span>{" "}
                    Journal Entry rolling Net Income into Retained Earnings
                  </p>
                </div>

                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Fiscal Year-End Date
                  </label>
                  <input
                    type="date"
                    value={fyEndDate}
                    onChange={(e) => setFyEndDate(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                  />
                </div>

                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Retained Earnings Equity Account (3100)
                  </label>
                  <AccountSelect
                    accounts={accounts}
                    value={closeReAcctId}
                    onChange={setCloseReAcctId}
                  />
                </div>

                <div>
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Closing Entry Memo
                  </label>
                  <input
                    type="text"
                    value={closeMemo}
                    onChange={(e) => setCloseMemo(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                  />
                </div>

                <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={closeLockPeriod}
                    onChange={(e) => setCloseLockPeriod(e.target.checked)}
                  />
                  Set Company Period Lock (Closing Date) to {fyEndDate}
                </label>

                <button
                  type="submit"
                  className="w-full py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs transition cursor-pointer"
                >
                  Close Fiscal Year &amp; Roll Retained Earnings
                </button>
              </form>
            </div>
          </div>
        )}

        {/* ============================================================ */}
        {/* SUB-TAB 6: EMPLOYEES & PAYROLL CENTER (PHASE 12)             */}
        {/* ============================================================ */}
        {subTab === "PAYROLL" && (
          <div className="space-y-6">
            <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
              <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                  Active Employees
                </span>
                <div className="text-2xl font-bold font-mono text-white mt-1">
                  {employees.length}
                </div>
              </div>
              <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                  YTD Gross Payroll
                </span>
                <div className="text-2xl font-bold font-mono text-emerald-400 mt-1">
                  {formatCents(payrollReport?.total_gross_pay_cents ?? 0)}
                </div>
              </div>
              <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                  YTD Net Disbursed
                </span>
                <div className="text-2xl font-bold font-mono text-sky-400 mt-1">
                  {formatCents(payrollReport?.total_net_pay_cents ?? 0)}
                </div>
              </div>
              <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                  Employer Tax Match
                </span>
                <div className="text-2xl font-bold font-mono text-amber-400 mt-1">
                  {formatCents(payrollReport?.total_employer_taxes_cents ?? 0)}
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 xl:grid-cols-12 gap-6 items-start">
              {/* Left 8 Cols: Employee Roster & Payroll Summary */}
              <div className="xl:col-span-8 space-y-5">
                <div className="rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
                  <div className="px-4 py-3 border-b border-slate-800 bg-slate-900/90 flex flex-wrap items-center justify-between gap-2">
                    <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                      Employee Roster &amp; Compensation ({employees.length})
                    </span>
                    <div className="flex items-center gap-2">
                      <button
                        type="button"
                        onClick={handleRunPayrollBatch}
                        className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                      >
                        <Play className="w-3.5 h-3.5" />
                        Run Bi-Weekly Payroll Batch
                      </button>
                      <button
                        type="button"
                        onClick={handlePayPayrollLiabilities}
                        className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-amber-500/20 hover:bg-amber-500/30 text-amber-300 border border-amber-500/30 font-semibold text-xs cursor-pointer"
                      >
                        Pay Tax Liabilities ({formatCents(parseDollarsToCents(payLiabAmountStr))})
                      </button>
                    </div>
                  </div>
                  <table className="w-full text-xs text-left">
                    <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                      <tr>
                        <th className="py-2.5 px-3">Employee Name</th>
                        <th className="py-2.5 px-3">Role / Department</th>
                        <th className="py-2.5 px-3">Type</th>
                        <th className="py-2.5 px-3">Filing Status</th>
                        <th className="py-2.5 px-3 text-right">Compensation</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {employees.map((emp) => (
                        <tr key={emp.id} className="hover:bg-slate-800/40">
                          <td className="py-2.5 px-3 font-semibold text-white">
                            {emp.name}
                          </td>
                          <td className="py-2.5 px-3 text-slate-300">
                            {emp.role_title}
                          </td>
                          <td className="py-2.5 px-3 font-mono text-[10px] text-emerald-400">
                            {emp.compensation_type}
                          </td>
                          <td className="py-2.5 px-3 font-mono text-slate-400">
                            {emp.filing_status} ({emp.allowances} allow.)
                          </td>
                          <td className="py-2.5 px-3 text-right font-mono font-bold text-slate-100">
                            {emp.compensation_type === "SALARY"
                              ? `${formatCents(emp.annual_salary_cents)}/yr`
                              : `${formatCents(emp.hourly_rate_cents)}/hr`}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>

                {/* Recent Paychecks */}
                <div className="rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
                  <div className="px-4 py-3 border-b border-slate-800 bg-slate-900/90">
                    <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                      Processed Paychecks ({payrollReport?.paychecks.length ?? 0})
                    </span>
                  </div>
                  <table className="w-full text-xs text-left">
                    <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                      <tr>
                        <th className="py-2 px-3">Check #</th>
                        <th className="py-2 px-3">Employee</th>
                        <th className="py-2 px-3">Pay Date</th>
                        <th className="py-2 px-3 text-right">Gross</th>
                        <th className="py-2 px-3 text-right">Taxes Withheld</th>
                        <th className="py-2 px-3 text-right">Net Pay</th>
                        <th className="py-2 px-3 text-right">Employer Tax</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {(payrollReport?.paychecks ?? []).map((chk) => (
                        <tr key={chk.id} className="hover:bg-slate-800/40">
                          <td className="py-2 px-3 font-mono font-bold text-emerald-400">
                            {chk.check_number}
                          </td>
                          <td className="py-2 px-3 text-white font-medium">
                            {chk.employee_name}
                          </td>
                          <td className="py-2 px-3 font-mono text-slate-300">
                            {chk.pay_date}
                          </td>
                          <td className="py-2 px-3 text-right font-mono text-slate-200">
                            {formatCents(chk.gross_pay_cents)}
                          </td>
                          <td className="py-2 px-3 text-right font-mono text-rose-400">
                            {formatCents(
                              chk.federal_withholding_cents +
                                chk.state_withholding_cents +
                                chk.employee_ss_cents +
                                chk.employee_medicare_cents
                            )}
                          </td>
                          <td className="py-2 px-3 text-right font-mono font-bold text-emerald-400">
                            {formatCents(chk.net_pay_cents)}
                          </td>
                          <td className="py-2 px-3 text-right font-mono text-amber-300">
                            {formatCents(chk.employer_taxes_cents)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>

              {/* Right 4 Cols: Add Employee Form */}
              <form
                onSubmit={handleAddEmployee}
                className="xl:col-span-4 rounded-xl border border-slate-800 bg-slate-900/50 p-4 space-y-3"
              >
                <div className="border-b border-slate-800 pb-2.5">
                  <span className="text-xs font-bold uppercase tracking-wider text-white">
                    Add Employee to Roster
                  </span>
                </div>
                <div>
                  <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                    Full Name
                  </label>
                  <input
                    type="text"
                    required
                    value={empName}
                    onChange={(e) => setEmpName(e.target.value)}
                    placeholder="e.g. Marcus Sterling"
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                  />
                </div>
                <div>
                  <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                    Role / Title
                  </label>
                  <input
                    type="text"
                    value={empRole}
                    onChange={(e) => setEmpRole(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                  />
                </div>
                <div className="grid grid-cols-2 gap-2">
                  <div>
                    <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                      Pay Type
                    </label>
                    <ThemedSelect
                      value={empCompType}
                      onChange={(val) =>
                        setEmpCompType(val as "SALARY" | "HOURLY")
                      }
                      options={[
                        { value: "SALARY", label: "Salaried" },
                        { value: "HOURLY", label: "Hourly" },
                      ]}
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                      W-4 Filing
                    </label>
                    <ThemedSelect
                      value={empFilingStatus}
                      onChange={setEmpFilingStatus}
                      options={[
                        { value: "SINGLE", label: "Single" },
                        { value: "MARRIED", label: "Married" },
                      ]}
                    />
                  </div>
                </div>
                {empCompType === "SALARY" ? (
                  <div>
                    <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                      Annual Salary ($)
                    </label>
                    <input
                      type="text"
                      value={empAnnualSalaryStr}
                      onChange={(e) => setEmpAnnualSalaryStr(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                    />
                  </div>
                ) : (
                  <div>
                    <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                      Hourly Rate ($)
                    </label>
                    <input
                      type="text"
                      value={empHourlyRateStr}
                      onChange={(e) => setEmpHourlyRateStr(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                    />
                  </div>
                )}
                <button
                  type="submit"
                  className="w-full py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                >
                  Save Employee
                </button>
              </form>
            </div>
          </div>
        )}

        {/* ============================================================ */}
        {/* SUB-TAB 7: BUDGETS & FORECASTING (PHASE 13)                  */}
        {/* ============================================================ */}
        {subTab === "BUDGETS" && (
          <div className="space-y-6">
            <div className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-slate-800 bg-slate-900/70 p-4">
              <div>
                <h2 className="text-sm font-bold text-white">
                  FY {budgetFiscalYear} Account Budgets (12-Month Matrix)
                </h2>
                <p className="text-xs text-slate-400">
                  Set monthly revenue and expense budgets or auto-populate from
                  actual GL balances (+5% growth). View variance in Reports →
                  Budget vs. Actual.
                </p>
              </div>
              <button
                type="button"
                onClick={handleAutofillBudgets}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
              >
                <RefreshCw className="w-3.5 h-3.5" />
                Auto-Fill from Actuals (+5% Growth)
              </button>
            </div>

            <form
              onSubmit={handleSaveUniformBudget}
              className="rounded-xl border border-slate-800 bg-slate-900/50 p-4 flex flex-wrap items-end gap-4"
            >
              <div className="flex-1 min-w-[260px]">
                <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                  P&amp;L Account
                </label>
                <AccountSelect
                  accounts={accounts.filter(
                    (a) =>
                      a.account.account_type === "Revenue" ||
                      a.account.account_type === "Expense"
                  )}
                  value={budgetAccountId}
                  onChange={setBudgetAccountId}
                />
              </div>
              <div className="w-44">
                <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                  Monthly Target ($)
                </label>
                <input
                  type="text"
                  value={budgetMonthlyAmountStr}
                  onChange={(e) => setBudgetMonthlyAmountStr(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                />
              </div>
              <button
                type="submit"
                className="px-4 py-2 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 font-bold text-xs cursor-pointer"
              >
                Apply Across 12 Months
              </button>
            </form>

            <div className="rounded-xl border border-slate-800 bg-slate-900/50 overflow-x-auto">
              <table className="w-full text-xs text-left">
                <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                  <tr>
                    <th className="py-2.5 px-3">Account</th>
                    <th className="py-2.5 px-3">Type</th>
                    <th className="py-2.5 px-3 text-right">Jan</th>
                    <th className="py-2.5 px-3 text-right">Apr</th>
                    <th className="py-2.5 px-3 text-right">Jul</th>
                    <th className="py-2.5 px-3 text-right">Oct</th>
                    <th className="py-2.5 px-3 text-right">Annual Budget</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {budgetTargets.map((b) => (
                    <tr key={b.account_id} className="hover:bg-slate-800/40">
                      <td className="py-2.5 px-3 font-medium text-white">
                        <span className="font-mono text-emerald-400 mr-1.5">
                          {b.account_code}
                        </span>
                        {b.account_name}
                      </td>
                      <td className="py-2.5 px-3 font-mono text-[10px] text-slate-400">
                        {b.account_type}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono text-slate-300">
                        {formatCents(b.monthly_cents[0] ?? 0)}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono text-slate-300">
                        {formatCents(b.monthly_cents[3] ?? 0)}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono text-slate-300">
                        {formatCents(b.monthly_cents[6] ?? 0)}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono text-slate-300">
                        {formatCents(b.monthly_cents[9] ?? 0)}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono font-bold text-emerald-400">
                        {formatCents(b.annual_cents)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {/* ============================================================ */}
        {/* SUB-TAB 8: FIXED ASSET MANAGER & DEPRECIATION (PHASE 16)     */}
        {/* ============================================================ */}
        {subTab === "FIXED_ASSETS" && (
          <div className="grid grid-cols-1 xl:grid-cols-12 gap-6 items-start">
            <div className="xl:col-span-8 rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
              <div className="px-4 py-3 border-b border-slate-800 bg-slate-900/90">
                <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Fixed Asset Register &amp; Automated Depreciation ({fixedAssets.length})
                </span>
              </div>
              <table className="w-full text-xs text-left">
                <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                  <tr>
                    <th className="py-2.5 px-3">Asset #</th>
                    <th className="py-2.5 px-3">Description / Category</th>
                    <th className="py-2.5 px-3">Method</th>
                    <th className="py-2.5 px-3 text-right">Cost</th>
                    <th className="py-2.5 px-3 text-right">Accum. Depr.</th>
                    <th className="py-2.5 px-3 text-right">Net Book Value</th>
                    <th className="py-2.5 px-3 text-right">Action</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {fixedAssets.map((fa) => (
                    <tr key={fa.id} className="hover:bg-slate-800/40">
                      <td className="py-2.5 px-3 font-mono font-bold text-emerald-400">
                        {fa.asset_number}
                      </td>
                      <td className="py-2.5 px-3">
                        <div className="font-semibold text-white">{fa.name}</div>
                        <div className="text-[10px] text-slate-400">
                          {fa.category} · Acquired {fa.purchase_date} (
                          {fa.useful_life_months} mos)
                        </div>
                      </td>
                      <td className="py-2.5 px-3 font-mono text-[10px] text-sky-400">
                        {fa.depreciation_method}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono text-slate-200">
                        {formatCents(fa.purchase_cost_cents)}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono text-amber-400">
                        {formatCents(fa.accumulated_depreciation_cents)}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono font-bold text-emerald-400">
                        {formatCents(fa.net_book_value_cents)}
                      </td>
                      <td className="py-2.5 px-3 text-right">
                        <button
                          type="button"
                          onClick={() => handleDepreciateAsset(fa.id)}
                          className="px-2.5 py-1 rounded bg-emerald-500/20 hover:bg-emerald-500/30 text-emerald-300 border border-emerald-500/30 font-semibold text-[11px] cursor-pointer"
                        >
                          Post Monthly Depr.
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            <form
              onSubmit={handleSaveFixedAsset}
              className="xl:col-span-4 rounded-xl border border-slate-800 bg-slate-900/50 p-4 space-y-3"
            >
              <div className="border-b border-slate-800 pb-2">
                <span className="text-xs font-bold uppercase tracking-wider text-white">
                  Register New Fixed Asset
                </span>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                    Asset Tag #
                  </label>
                  <input
                    type="text"
                    required
                    value={faNumber}
                    onChange={(e) => setFaNumber(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                  />
                </div>
                <div>
                  <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                    Acquired Date
                  </label>
                  <input
                    type="date"
                    value={faPurchaseDate}
                    onChange={(e) => setFaPurchaseDate(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                  />
                </div>
              </div>
              <div>
                <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                  Asset Name
                </label>
                <input
                  type="text"
                  required
                  value={faName}
                  onChange={(e) => setFaName(e.target.value)}
                  placeholder="e.g. CNC Milling Center"
                  className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                />
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                    Cost ($)
                  </label>
                  <input
                    type="text"
                    value={faCostStr}
                    onChange={(e) => setFaCostStr(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                  />
                </div>
                <div>
                  <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                    Salvage ($)
                  </label>
                  <input
                    type="text"
                    value={faSalvageStr}
                    onChange={(e) => setFaSalvageStr(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                  />
                </div>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                    Useful Life (Months)
                  </label>
                  <input
                    type="number"
                    value={faUsefulMonths}
                    onChange={(e) => setFaUsefulMonths(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                  />
                </div>
                <div>
                  <label className="block text-[10px] font-semibold uppercase text-slate-400 mb-1">
                    Method
                  </label>
                  <ThemedSelect
                    value={faMethod}
                    onChange={(v) =>
                      setFaMethod(v as "STRAIGHT_LINE" | "DOUBLE_DECLINING")
                    }
                    options={[
                      { value: "STRAIGHT_LINE", label: "Straight-Line" },
                      { value: "DOUBLE_DECLINING", label: "Double-Declining" },
                    ]}
                  />
                </div>
              </div>
              <button
                type="submit"
                className="w-full py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
              >
                Save Fixed Asset
              </button>
            </form>
          </div>
        )}

        {/* ============================================================ */}
        {/* SUB-TAB 9: MULTI-CURRENCY & AUDIT TRAIL EXPLORER (PHASE 16)  */}
        {/* ============================================================ */}
        {subTab === "CURRENCY_AUDIT" && (
          <div className="grid grid-cols-1 xl:grid-cols-12 gap-6 items-start">
            {/* Left 5 Cols: Multi-Currency Exchange Rates */}
            <div className="xl:col-span-5 space-y-4">
              <div className="rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
                <div className="px-4 py-3 border-b border-slate-800 bg-slate-900/90">
                  <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                    Multi-Currency Exchange Rates ({currencyRates.length})
                  </span>
                </div>
                <table className="w-full text-xs text-left">
                  <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                    <tr>
                      <th className="py-2 px-3">ISO</th>
                      <th className="py-2 px-3">Currency</th>
                      <th className="py-2 px-3 text-right">1 Unit in USD</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {currencyRates.map((fx) => (
                      <tr key={fx.currency_code} className="hover:bg-slate-800/40">
                        <td className="py-2 px-3 font-mono font-bold text-emerald-400">
                          {fx.currency_code} ({fx.symbol})
                        </td>
                        <td className="py-2 px-3 text-white">
                          {fx.currency_name}
                        </td>
                        <td className="py-2 px-3 text-right font-mono font-bold text-slate-100">
                          ${(fx.rate_to_usd_micros / 1_000_000).toFixed(4)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>

              <form
                onSubmit={handleSaveCurrencyRate}
                className="rounded-xl border border-slate-800 bg-slate-900/50 p-4 space-y-3"
              >
                <span className="text-xs font-bold uppercase tracking-wider text-white block">
                  Add / Update Exchange Rate
                </span>
                <div className="grid grid-cols-3 gap-2">
                  <input
                    type="text"
                    value={fxCode}
                    onChange={(e) => setFxCode(e.target.value)}
                    placeholder="CHF"
                    className="px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                  />
                  <input
                    type="text"
                    value={fxSymbol}
                    onChange={(e) => setFxSymbol(e.target.value)}
                    placeholder="Symbol"
                    className="px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                  />
                  <input
                    type="text"
                    value={fxRateStr}
                    onChange={(e) => setFxRateStr(e.target.value)}
                    placeholder="1.1350"
                    className="px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                  />
                </div>
                <input
                  type="text"
                  value={fxName}
                  onChange={(e) => setFxName(e.target.value)}
                  placeholder="Currency Name"
                  className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                />
                <button
                  type="submit"
                  className="w-full py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                >
                  Save Exchange Rate
                </button>
              </form>
            </div>

            {/* Right 7 Cols: Searchable Audit Trail Explorer */}
            <div className="xl:col-span-7 rounded-xl border border-slate-800 bg-slate-900/50 overflow-hidden">
              <div className="px-4 py-3 border-b border-slate-800 bg-slate-900/90 flex items-center justify-between gap-2">
                <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Immutable Audit Trail Explorer ({auditLogs.length})
                </span>
                <div className="relative w-64">
                  <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                  <input
                    type="text"
                    value={auditSearch}
                    onChange={(e) => setAuditSearch(e.target.value)}
                    placeholder="Filter action, entity, details..."
                    className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-200"
                  />
                </div>
              </div>
              <div className="max-h-[480px] overflow-y-auto">
                <table className="w-full text-xs text-left">
                  <thead className="bg-slate-950 text-slate-400 uppercase text-[10px] sticky top-0">
                    <tr>
                      <th className="py-2 px-3">Timestamp</th>
                      <th className="py-2 px-3">Action</th>
                      <th className="py-2 px-3">Entity</th>
                      <th className="py-2 px-3">Audit Details</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {auditLogs
                      .filter((log) => {
                        const q = auditSearch.trim().toLowerCase();
                        if (!q) return true;
                        return (
                          log.event_type.toLowerCase().includes(q) ||
                          log.entity_type.toLowerCase().includes(q) ||
                          log.summary.toLowerCase().includes(q)
                        );
                      })
                      .map((log) => (
                        <tr key={log.id} className="hover:bg-slate-800/40">
                          <td className="py-2 px-3 font-mono text-[11px] text-slate-400 whitespace-nowrap">
                            {log.created_at.slice(0, 19).replace("T", " ")}
                          </td>
                          <td className="py-2 px-3 font-mono text-[10px] text-emerald-400">
                            {log.event_type}
                          </td>
                          <td className="py-2 px-3 font-mono text-[10px] text-sky-400">
                            {log.entity_type}
                          </td>
                          <td className="py-2 px-3 text-slate-200">
                            {log.summary}
                          </td>
                        </tr>
                      ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Product / Inventory Asset Edit Modal */}
      {showProductModal && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-xs p-4"
          onClick={() => setShowProductModal(false)}
        >
          <div
            className="w-full max-w-2xl rounded-xl border border-slate-700 bg-slate-900 text-slate-100 shadow-2xl overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between px-5 py-3 bg-[#1e3a5f] text-white">
              <div className="flex items-center gap-2.5">
                <Package className="w-4 h-4 text-emerald-300" />
                <span className="text-xs font-bold uppercase tracking-wider">
                  {editProdId
                    ? `Edit Inventory Product — ${editProdName}`
                    : "New Inventory Product / Part"}
                </span>
              </div>
              <button
                type="button"
                onClick={() => setShowProductModal(false)}
                className="text-white/80 hover:text-white cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <form onSubmit={handleSaveProduct} className="p-5 space-y-4 text-xs">
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
                <div>
                  <label className="block font-semibold text-slate-300 mb-1">
                    Product / Item Type
                  </label>
                  <ThemedSelect
                    value={editProdType}
                    onChange={setEditProdType}
                    options={[
                      {
                        value: "INVENTORY",
                        label: "Inventory Part (Tracked Stock & Avg Cost)",
                      },
                      {
                        value: "Inventory Assembly",
                        label: "Inventory Assembly (Bundled Kit / BOM)",
                      },
                      {
                        value: "NON_INVENTORY",
                        label: "Non-Inventory Part (Materials / Supplies)",
                      },
                      {
                        value: "SERVICE",
                        label: "Service (Hourly / Retainer / Consulting)",
                      },
                    ]}
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-300 mb-1">
                    Product Name / SKU Code
                  </label>
                  <input
                    type="text"
                    required
                    value={editProdName}
                    onChange={(e) => setEditProdName(e.target.value)}
                    placeholder="e.g. 02152 or Dental Handpiece Kit"
                    className="w-full px-3 py-1.5 rounded-lg border border-slate-700 bg-slate-950 text-white font-semibold"
                  />
                </div>
              </div>

              <div>
                <label className="block font-semibold text-slate-300 mb-1">
                  Product Description (Sales, Purchase Orders &amp; Bills)
                </label>
                <input
                  type="text"
                  value={editProdDesc}
                  onChange={(e) => setEditProdDesc(e.target.value)}
                  placeholder="Full product description, specifications, and preferred vendor..."
                  className="w-full px-3 py-1.5 rounded-lg border border-slate-700 bg-slate-950 text-white"
                />
              </div>

              <div className="grid grid-cols-2 md:grid-cols-4 gap-3 p-3.5 rounded-xl border border-slate-800 bg-slate-950/60">
                <div>
                  <label className="block font-semibold text-slate-300 mb-1">
                    Purchase Cost ($)
                  </label>
                  <input
                    type="text"
                    value={editProdCostStr}
                    onChange={(e) => setEditProdCostStr(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg border border-slate-700 bg-slate-900 text-white font-mono"
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-300 mb-1">
                    Sales Price ($)
                  </label>
                  <input
                    type="text"
                    value={editProdPriceStr}
                    onChange={(e) => setEditProdPriceStr(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg border border-slate-700 bg-slate-900 text-white font-mono"
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-300 mb-1">
                    Qty on Hand
                  </label>
                  <input
                    type="number"
                    min={0}
                    value={editProdQtyStr}
                    onChange={(e) => setEditProdQtyStr(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg border border-slate-700 bg-slate-900 text-white font-mono font-bold"
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-300 mb-1">
                    Reorder Point
                  </label>
                  <input
                    type="number"
                    min={0}
                    value={editProdReorderStr}
                    onChange={(e) => setEditProdReorderStr(e.target.value)}
                    className="w-full px-2.5 py-1.5 rounded-lg border border-slate-700 bg-slate-900 text-white font-mono"
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                <div>
                  <label className="block font-semibold text-slate-300 mb-1">
                    Inventory Asset Account
                  </label>
                  <AccountSelect
                    accounts={accounts.filter(
                      (a) => a.account.account_type === "Asset"
                    )}
                    value={editProdAssetAcctId}
                    onChange={setEditProdAssetAcctId}
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-300 mb-1">
                    Income Account (Sales)
                  </label>
                  <AccountSelect
                    accounts={accounts.filter(
                      (a) => a.account.account_type === "Revenue"
                    )}
                    value={editProdIncomeAcctId}
                    onChange={setEditProdIncomeAcctId}
                  />
                </div>
                <div>
                  <label className="block font-semibold text-slate-300 mb-1">
                    COGS / Expense Account
                  </label>
                  <AccountSelect
                    accounts={accounts.filter(
                      (a) => a.account.account_type === "Expense"
                    )}
                    value={editProdExpenseAcctId}
                    onChange={setEditProdExpenseAcctId}
                  />
                </div>
              </div>

              <label className="flex items-center gap-2 pt-1 cursor-pointer">
                <input
                  type="checkbox"
                  checked={editProdTaxable}
                  onChange={(e) => setEditProdTaxable(e.target.checked)}
                  className="rounded border-slate-600"
                />
                <span className="font-medium text-slate-300">
                  Subject to Sales Tax by default
                </span>
              </label>

              <div className="flex items-center justify-end gap-2 pt-3 border-t border-slate-800">
                <button
                  type="button"
                  onClick={() => setShowProductModal(false)}
                  className="px-3.5 py-1.5 rounded-lg border border-slate-700 text-xs font-medium text-slate-300 hover:bg-slate-800 cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={savingProduct}
                  className="px-4 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold shadow-xs cursor-pointer"
                >
                  {savingProduct
                    ? "Saving..."
                    : editProdId
                      ? "Save Product Changes"
                      : "Create Product"}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};

