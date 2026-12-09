import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  ArrowUpRight,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  ClipboardList,
  CreditCard,
  DollarSign,
  FileCheck2,
  FileMinus,
  FileText,
  Landmark,
  Mail,
  Package,
  Paperclip,
  Plus,
  Printer,
  Receipt,
  Search,
  Send,
  Trash2,
  UserPlus,
  Users,
  X,
} from "lucide-react";
import {
  AccountWithBalance,
  AccountingClass,
  BankDeposit,
  CatalogItem,
  CompanyMetadata,
  CreditMemo,
  Customer,
  CustomerPayment,
  EmailOutboxLogEntry,
  Estimate,
  Invoice,
  NewInvoiceLineInput,
  OverdueInvoiceReminder,
  SalesOrder,
  SalesReceipt,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import {
  downloadEmlWithPdfAttachment,
  generatePrintableDocPdfBytes,
} from "../lib/pdfExport";
import { AccountSelect, ThemedSelect } from "./ThemedSelect";
import {
  PrintableDocPayload,
  PrintableDocumentModal,
} from "./PrintableDocumentModal";
import { CustomerRefundsPanel } from "./CustomerRefundsPanel";
import { CheckPrintAndFormsModal } from "./CheckPrintAndFormsModal";

export type ArSubTab =
  | "CENTER"
  | "ESTIMATES"
  | "SALES_ORDERS"
  | "INVOICES"
  | "SALES_RECEIPTS"
  | "CREDIT_MEMOS"
  | "PAYMENTS"
  | "REFUNDS"
  | "DEPOSITS";

interface Props {
  initialSubTab?: ArSubTab;
  company?: CompanyMetadata | null;
  accounts: AccountWithBalance[];
  onRefreshLedger: () => Promise<void>;
  onInspectJournalEntry: (entryId: string) => void;
  onOpenRegister: (accountId: string) => void;
  onCloseForm?: () => void;
}

export const CustomersArView: React.FC<Props> = ({
  initialSubTab = "CENTER",
  company = null,
  accounts,
  onRefreshLedger,
  onInspectJournalEntry,
  onOpenRegister,
  onCloseForm,
}) => {
  const [subTab, setSubTab] = useState<ArSubTab>(initialSubTab);
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [items, setItems] = useState<CatalogItem[]>([]);
  const [classes, setClasses] = useState<AccountingClass[]>([]);
  const [invoices, setInvoices] = useState<Invoice[]>([]);
  const [payments, setPayments] = useState<CustomerPayment[]>([]);
  const [undepositedPayments, setUndepositedPayments] = useState<
    CustomerPayment[]
  >([]);
  const [deposits, setDeposits] = useState<BankDeposit[]>([]);
  const [estimates, setEstimates] = useState<Estimate[]>([]);
  const [salesOrders, setSalesOrders] = useState<SalesOrder[]>([]);
  const [salesReceipts, setSalesReceipts] = useState<SalesReceipt[]>([]);
  const [creditMemos, setCreditMemos] = useState<CreditMemo[]>([]);
  const [overdueReminders, setOverdueReminders] = useState<
    OverdueInvoiceReminder[]
  >([]);
  const [outboxLogs, setOutboxLogs] = useState<EmailOutboxLogEntry[]>([]);
  const [showRemindersDrawer, setShowRemindersDrawer] = useState(false);
  const [estimateSearch, setEstimateSearch] = useState<string>("");
  const [salesOrderSearch, setSalesOrderSearch] = useState<string>("");
  const [receiptSearch, setReceiptSearch] = useState<string>("");
  const [creditMemoSearch, setCreditMemoSearch] = useState<string>("");
  const [printDoc, setPrintDoc] = useState<PrintableDocPayload | null>(null);
  const [attachmentTarget, setAttachmentTarget] = useState<{
    entityType: string;
    entityId: string;
  } | null>(null);
  const [browsedInvoiceIdx, setBrowsedInvoiceIdx] = useState<number>(-1);

  // Estimate Form State
  const [estCustomerId, setEstCustomerId] = useState("");
  const [estDate, setEstDate] = useState(todayIsoDate);
  const [estExpDate, setEstExpDate] = useState(todayIsoDate);
  const [estItemId, setEstItemId] = useState("");
  const [estDesc, setEstDesc] = useState("");
  const [estQtyStr, setEstQtyStr] = useState("1");
  const [estRateStr, setEstRateStr] = useState("1500.00");
  const [estClassName, setEstClassName] = useState("");
  const [estMemo, setEstMemo] = useState("");

  // Sales Order Form State
  const [soCustomerId, setSoCustomerId] = useState("");
  const [soDate, setSoDate] = useState(todayIsoDate);
  const [soShipDate, setSoShipDate] = useState(todayIsoDate);
  const [soItemId, setSoItemId] = useState("");
  const [soDesc, setSoDesc] = useState("");
  const [soQtyStr, setSoQtyStr] = useState("10");
  const [soRateStr, setSoRateStr] = useState("125.00");
  const [soClassName, setSoClassName] = useState("");
  const [soMemo, setSoMemo] = useState("");

  // Sales Receipt Form State
  const [srCustomerId, setSrCustomerId] = useState("");
  const [srDate, setSrDate] = useState(todayIsoDate);
  const [srMethod, setSrMethod] = useState("CREDIT_CARD");
  const [srRef, setSrRef] = useState("");
  const [srItemId, setSrItemId] = useState("");
  const [srDesc, setSrDesc] = useState("");
  const [srQtyStr, setSrQtyStr] = useState("1");
  const [srRateStr, setSrRateStr] = useState("450.00");
  const [srClassName, setSrClassName] = useState("");
  const [srMemo, setSrMemo] = useState("");

  // Credit Memo Form State
  const [cmCustomerId, setCmCustomerId] = useState("");
  const [cmDate, setCmDate] = useState(todayIsoDate);
  const [cmItemId, setCmItemId] = useState("");
  const [cmDesc, setCmDesc] = useState("");
  const [cmAmountStr, setCmAmountStr] = useState("250.00");
  const [cmClassName, setCmClassName] = useState("");
  const [cmMemo, setCmMemo] = useState("");
  const [cmApplyInvoiceId, setCmApplyInvoiceId] = useState("");
  const [nextInvNum, setNextInvNum] = useState<string>("INV-1001");
  const [selectedCustomerId, setSelectedCustomerId] = useState<string>("");
  const [custSearch, setCustSearch] = useState<string>("");
  const [custTxSearch, setCustTxSearch] = useState<string>("");
  const [invoiceSearch, setInvoiceSearch] = useState<string>("");
  const [depositSearch, setDepositSearch] = useState<string>("");
  const [error, setError] = useState<string | null>(null);
  const [banner, setBanner] = useState<string | null>(null);

  // Modals for New Customer / Job and New Catalog Item
  const [showNewCustomerModal, setShowNewCustomerModal] = useState(false);
  const [newCustName, setNewCustName] = useState("");
  const [newCustCompany, setNewCustCompany] = useState("");
  const [newCustParentId, setNewCustParentId] = useState("");
  const [newCustEmail, setNewCustEmail] = useState("");
  const [newCustPhone, setNewCustPhone] = useState("");
  const [newCustAddress, setNewCustAddress] = useState("");
  const [newCustTerms, setNewCustTerms] = useState("Net 30");
  const [newCustCreditLimit, setNewCustCreditLimit] = useState("10000.00");

  const [showNewItemModal, setShowNewItemModal] = useState(false);
  const [newItemName, setNewItemName] = useState("");
  const [newItemType, setNewItemType] = useState("SERVICE");
  const [newItemDesc, setNewItemDesc] = useState("");
  const [newItemPrice, setNewItemPrice] = useState("150.00");
  const [newItemTaxable, setNewItemTaxable] = useState(false);

  // Create Invoice Form State
  const [invCustomerId, setInvCustomerId] = useState("");
  const [invNumber, setInvNumber] = useState("");
  const [invDate, setInvDate] = useState(todayIsoDate);
  const [invTerms, setInvTerms] = useState("Net 30");
  const [invDueDate, setInvDueDate] = useState(todayIsoDate);
  const [invMemo, setInvMemo] = useState("");
  const [invMessage, setInvMessage] = useState(
    "Thank you for your business! Please remit via ACH or check."
  );
  const [invTaxRatePct, setInvTaxRatePct] = useState("0.00");
  const [invLines, setInvLines] = useState<
    {
      itemId: string;
      itemName: string;
      description: string;
      qtyStr: string;
      rateStr: string;
      incomeAccountId: string;
      className: string;
      isTaxable: boolean;
    }[]
  >([
    {
      itemId: "",
      itemName: "",
      description: "",
      qtyStr: "1",
      rateStr: "0.00",
      incomeAccountId: "",
      className: "",
      isTaxable: false,
    },
  ]);

  // Receive Payments Form State
  const [pmtCustomerId, setPmtCustomerId] = useState("");
  const [pmtDate, setPmtDate] = useState(todayIsoDate);
  const [pmtMethod, setPmtMethod] = useState("CHECK");
  const [pmtRef, setPmtRef] = useState("");
  const [pmtDepositToId, setPmtDepositToId] = useState("");
  const [pmtMemo, setPmtMemo] = useState("");
  const [pmtAllocations, setPmtAllocations] = useState<Record<string, string>>(
    {}
  );

  // Make Deposits Form State
  const [depDate, setDepDate] = useState(todayIsoDate);
  const [depBankAccountId, setDepBankAccountId] = useState("");
  const [depMemo, setDepMemo] = useState(
    "Batch deposit from Undeposited Funds"
  );
  const [depSelectedPaymentIds, setDepSelectedPaymentIds] = useState<string[]>(
    []
  );
  const [depFeeStr, setDepFeeStr] = useState("0.00");

  useEffect(() => {
    setSubTab(initialSubTab);
  }, [initialSubTab]);

  const loadArData = useCallback(async () => {
    try {
      const [
        custs,
        itms,
        cls,
        invs,
        pmts,
        undep,
        deps,
        nextNum,
        ests,
        sos,
        srs,
        cms,
      ] = await Promise.all([
        ledgerApi.listCustomers(),
        ledgerApi.listItems(),
        ledgerApi.listClasses(),
        ledgerApi.listInvoices(),
        ledgerApi.listCustomerPayments(false),
        ledgerApi.listCustomerPayments(true),
        ledgerApi.listBankDeposits(),
        ledgerApi.nextInvoiceNumber(),
        ledgerApi.listEstimates(),
        ledgerApi.listSalesOrders(),
        ledgerApi.listSalesReceipts(),
        ledgerApi.listCreditMemos(),
      ]);
      setCustomers(custs);
      setItems(itms);
      setClasses(cls);
      setInvoices(invs);
      setPayments(pmts);
      setUndepositedPayments(undep);
      setDeposits(deps);
      setNextInvNum(nextNum);
      setInvNumber(nextNum);
      setEstimates(ests);
      setSalesOrders(sos);
      setSalesReceipts(srs);
      setCreditMemos(cms);

      ledgerApi
        .listOverdueInvoiceReminders(todayIsoDate())
        .then(setOverdueReminders)
        .catch(() => {});
      ledgerApi
        .listEmailOutboxLogs(15)
        .then(setOutboxLogs)
        .catch(() => {});

      if (custs.length > 0) {
        setSelectedCustomerId((prev) => prev || custs[0].id);
        setInvCustomerId((prev) => prev || custs[0].id);
        setPmtCustomerId((prev) => prev || custs[0].id);
        setEstCustomerId((prev) => prev || custs[0].id);
        setSoCustomerId((prev) => prev || custs[0].id);
        setSrCustomerId((prev) => prev || custs[0].id);
        setCmCustomerId((prev) => prev || custs[0].id);
      }
      if (itms.length > 0) {
        setEstItemId((prev) => prev || itms[0].id);
        setSoItemId((prev) => prev || itms[0].id);
        setSrItemId((prev) => prev || itms[0].id);
        setCmItemId((prev) => prev || itms[0].id);
      }

      setDepSelectedPaymentIds(undep.map((u) => u.id));
    } catch (e: unknown) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    loadArData();
  }, [loadArData]);

  // Default account IDs
  const defaultIncomeAccount = useMemo(
    () =>
      accounts.find((a) => a.account.code === "4000") ??
      accounts.find((a) => a.account.account_type === "Revenue"),
    [accounts]
  );

  const undepositedFundsAccount = useMemo(
    () =>
      accounts.find((a) => a.account.code === "1200") ??
      accounts.find((a) =>
        a.account.name.toLowerCase().includes("undeposited")
      ),
    [accounts]
  );

  const primaryBankAccount = useMemo(
    () =>
      accounts.find((a) => a.account.code === "1000") ??
      accounts.find((a) => a.account.account_subtype === "Bank"),
    [accounts]
  );

  useEffect(() => {
    if (undepositedFundsAccount && !pmtDepositToId) {
      setPmtDepositToId(undepositedFundsAccount.account.id);
    }
    if (primaryBankAccount && !depBankAccountId) {
      setDepBankAccountId(primaryBankAccount.account.id);
    }
  }, [
    undepositedFundsAccount,
    primaryBankAccount,
    pmtDepositToId,
    depBankAccountId,
  ]);

  // Compute open balance per customer from open invoices
  const customerOpenBalances = useMemo(() => {
    const map: Record<string, number> = {};
    for (const inv of invoices) {
      if (inv.status === "Open" || inv.status === "Partial") {
        map[inv.customer_id] =
          (map[inv.customer_id] ?? 0) + inv.balance_due_cents;
      }
    }
    return map;
  }, [invoices]);

  // Auto-update due date when invoice date or terms change
  const updateTermsAndDueDate = (dateStr: string, termsStr: string) => {
    setInvDate(dateStr);
    setInvTerms(termsStr);
    const days =
      termsStr === "Due on Receipt"
        ? 0
        : termsStr === "Net 15"
        ? 15
        : termsStr === "Net 60"
        ? 60
        : 30;
    const parts = dateStr.split("-").map(Number);
    if (parts.length === 3 && !parts.some(Number.isNaN)) {
      const dt = new Date(Date.UTC(parts[0], parts[1] - 1, parts[2] + days));
      setInvDueDate(dt.toISOString().slice(0, 10));
    }
  };

  // Auto-populate payment allocations when customer changes in Receive Payments
  useEffect(() => {
    const openForCust = invoices.filter(
      (i) =>
        i.customer_id === pmtCustomerId &&
        (i.status === "Open" || i.status === "Partial") &&
        i.balance_due_cents > 0
    );
    const nextAllocs: Record<string, string> = {};
    for (const inv of openForCust) {
      nextAllocs[inv.id] = (inv.balance_due_cents / 100).toFixed(2);
    }
    setPmtAllocations(nextAllocs);
  }, [pmtCustomerId, invoices]);

  const handleSaveNewCustomer = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const created = await ledgerApi.createCustomer({
        name: newCustName,
        company_name: newCustCompany || newCustName,
        parent_id: newCustParentId || null,
        email: newCustEmail,
        phone: newCustPhone,
        billing_address: newCustAddress,
        terms: newCustTerms,
        credit_limit_cents: parseDollarsToCents(newCustCreditLimit),
      });
      setShowNewCustomerModal(false);
      setNewCustName("");
      setNewCustCompany("");
      setNewCustParentId("");
      setNewCustEmail("");
      setNewCustPhone("");
      setNewCustAddress("");
      await loadArData();
      setSelectedCustomerId(created.id);
      setInvCustomerId(created.id);
      setBanner(`Saved Customer '${created.name}'`);
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const handleSaveNewItem = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const created = await ledgerApi.createCatalogItem({
        name: newItemName,
        item_type: newItemType,
        description: newItemDesc,
        sales_price_cents: parseDollarsToCents(newItemPrice),
        purchase_cost_cents: 0,
        income_account_id: defaultIncomeAccount?.account.id ?? null,
        expense_account_id: null,
        is_taxable: newItemTaxable,
      });
      setShowNewItemModal(false);
      setNewItemName("");
      setNewItemDesc("");
      await loadArData();
      setBanner(`Saved Item '${created.name}'`);
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  // Invoice totals preview
  const invoiceTotals = useMemo(() => {
    let subtotalCents = 0;
    let taxableSubtotalCents = 0;
    for (const l of invLines) {
      const qtyHundredths = Math.round((Number(l.qtyStr) || 0) * 100);
      const rateCents = parseDollarsToCents(l.rateStr);
      const amt = Math.round((qtyHundredths * rateCents) / 100);
      subtotalCents += amt;
      if (l.isTaxable) {
        taxableSubtotalCents += amt;
      }
    }
    const taxRateBps = Math.round((Number(invTaxRatePct) || 0) * 100);
    const taxCents = Math.round((taxableSubtotalCents * taxRateBps) / 10000);
    return {
      subtotalCents,
      taxRateBps,
      taxCents,
      totalCents: subtotalCents + taxCents,
    };
  }, [invLines, invTaxRatePct]);

  const resetInvoiceForm = useCallback(
    (numOverride?: string) => {
      setBrowsedInvoiceIdx(-1);
      setInvNumber(numOverride ?? nextInvNum);
      setInvDate(todayIsoDate());
      setInvDueDate(todayIsoDate());
      setInvMemo("");
      setInvMessage(
        "Thank you for your business! Please remit via ACH or check."
      );
      setInvLines([
        {
          itemId: "",
          itemName: "",
          description: "",
          qtyStr: "1",
          rateStr: "0.00",
          incomeAccountId: "",
          className: "",
          isTaxable: false,
        },
      ]);
    },
    [nextInvNum]
  );

  const submitInvoice = async (afterSave: "NEW" | "CLOSE") => {
    setError(null);
    setBanner(null);
    try {
      const formattedLines: NewInvoiceLineInput[] = invLines.map((l) => {
        const qtyHundredths = Math.max(
          1,
          Math.round((Number(l.qtyStr) || 1) * 100)
        );
        const unitPriceCents = parseDollarsToCents(l.rateStr);
        const amountCents = Math.round((qtyHundredths * unitPriceCents) / 100);
        return {
          item_id: l.itemId || null,
          item_name: l.itemName || "Consulting Services",
          description: l.description,
          quantity_hundredths: qtyHundredths,
          unit_price_cents: unitPriceCents,
          amount_cents: amountCents,
          income_account_id:
            l.incomeAccountId || defaultIncomeAccount?.account.id || null,
          class_name: l.className || null,
          is_taxable: l.isTaxable,
        };
      });

      const created = await ledgerApi.createInvoice({
        invoice_number: invNumber || null,
        customer_id: invCustomerId,
        invoice_date: invDate,
        due_date: invDueDate,
        terms: invTerms,
        ar_account_id: null,
        memo: invMemo,
        customer_message: invMessage,
        tax_rate_bps: invoiceTotals.taxRateBps,
        post_immediately: true,
        lines: formattedLines,
      });

      await loadArData();
      await onRefreshLedger();
      setBanner(
        `Posted Invoice ${created.invoice_number} for ${
          created.customer_name
        } (${formatCents(created.total_cents)}) — A/R & Revenue Journal Entry recorded.`
      );
      resetInvoiceForm();
      if (afterSave === "CLOSE") {
        if (onCloseForm) {
          onCloseForm();
        } else {
          setSubTab("CENTER");
        }
      }
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const handleCreateInvoice = async (e: React.FormEvent) => {
    e.preventDefault();
    await submitInvoice("NEW");
  };

  const handleReceivePayment = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBanner(null);
    try {
      const allocations = Object.entries(pmtAllocations)
        .map(([invoice_id, strVal]) => ({
          invoice_id,
          amount_cents: parseDollarsToCents(strVal),
        }))
        .filter((a) => a.amount_cents > 0);

      const pmt = await ledgerApi.receiveCustomerPayment({
        customer_id: pmtCustomerId,
        payment_date: pmtDate,
        payment_method: pmtMethod,
        reference_number: pmtRef || "CHK-101",
        deposit_to_account_id: pmtDepositToId || null,
        memo: pmtMemo,
        allocations,
      });

      await loadArData();
      await onRefreshLedger();
      setPmtRef("");
      setPmtMemo("");
      setBanner(
        `Recorded Customer Payment ${pmt.payment_number} (${formatCents(
          pmt.total_amount_cents
        )}) into ${pmt.deposit_to_account_name}.`
      );
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const handleMakeDeposit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBanner(null);
    try {
      const dep = await ledgerApi.createBankDeposit({
        deposit_date: depDate,
        bank_account_id: depBankAccountId,
        memo: depMemo,
        payment_ids: depSelectedPaymentIds,
        fee_account_id: null,
        fee_cents: parseDollarsToCents(depFeeStr),
      });
      await loadArData();
      await onRefreshLedger();
      setDepFeeStr("0.00");
      setBanner(
        `Recorded Batch Bank Deposit ${dep.deposit_number}: Net ${formatCents(
          dep.net_deposit_cents
        )} deposited into ${dep.bank_account_name}.`
      );
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const filteredCustomers = useMemo(() => {
    const q = custSearch.trim().toLowerCase();
    if (!q) return customers;
    return customers.filter(
      (c) =>
        c.name.toLowerCase().includes(q) ||
        c.company_name.toLowerCase().includes(q) ||
        c.email.toLowerCase().includes(q) ||
        c.phone.toLowerCase().includes(q) ||
        c.billing_address.toLowerCase().includes(q) ||
        c.terms.toLowerCase().includes(q)
    );
  }, [customers, custSearch]);

  const selectedCustomer = customers.find((c) => c.id === selectedCustomerId);
  const customerInvoices = useMemo(() => {
    const base = invoices.filter((i) => i.customer_id === selectedCustomerId);
    const q = custTxSearch.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (i) =>
        i.invoice_number.toLowerCase().includes(q) ||
        i.invoice_date.toLowerCase().includes(q) ||
        i.due_date.toLowerCase().includes(q) ||
        i.memo.toLowerCase().includes(q) ||
        i.status.toLowerCase().includes(q) ||
        formatCents(i.total_cents).toLowerCase().includes(q) ||
        i.lines.some(
          (l) =>
            l.item_name.toLowerCase().includes(q) ||
            l.description.toLowerCase().includes(q)
        )
    );
  }, [invoices, selectedCustomerId, custTxSearch]);

  const customerPayments = useMemo(() => {
    const base = payments.filter((p) => p.customer_id === selectedCustomerId);
    const q = custTxSearch.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (p) =>
        p.payment_number.toLowerCase().includes(q) ||
        p.payment_date.toLowerCase().includes(q) ||
        p.payment_method.toLowerCase().includes(q) ||
        p.reference_number.toLowerCase().includes(q) ||
        p.memo.toLowerCase().includes(q) ||
        p.deposit_to_account_name.toLowerCase().includes(q) ||
        formatCents(p.total_amount_cents).toLowerCase().includes(q)
    );
  }, [payments, selectedCustomerId, custTxSearch]);

  const filteredAllInvoices = useMemo(() => {
    const q = invoiceSearch.trim().toLowerCase();
    if (!q) return invoices;
    return invoices.filter(
      (i) =>
        i.invoice_number.toLowerCase().includes(q) ||
        i.customer_name.toLowerCase().includes(q) ||
        i.invoice_date.toLowerCase().includes(q) ||
        i.due_date.toLowerCase().includes(q) ||
        i.memo.toLowerCase().includes(q) ||
        i.status.toLowerCase().includes(q) ||
        formatCents(i.total_cents).toLowerCase().includes(q) ||
        i.lines.some(
          (l) =>
            l.item_name.toLowerCase().includes(q) ||
            l.description.toLowerCase().includes(q)
        )
    );
  }, [invoices, invoiceSearch]);

  const filteredDeposits = useMemo(() => {
    const q = depositSearch.trim().toLowerCase();
    if (!q) return deposits;
    return deposits.filter(
      (d) =>
        d.deposit_number.toLowerCase().includes(q) ||
        d.deposit_date.toLowerCase().includes(q) ||
        d.bank_account_name.toLowerCase().includes(q) ||
        d.memo.toLowerCase().includes(q) ||
        formatCents(d.net_deposit_cents).toLowerCase().includes(q)
    );
  }, [deposits, depositSearch]);
  const openInvoicesForPaymentCustomer = invoices.filter(
    (i) =>
      i.customer_id === pmtCustomerId &&
      (i.status === "Open" || i.status === "Partial") &&
      i.balance_due_cents > 0
  );

  const totalOpenArCents = invoices
    .filter((i) => i.status === "Open" || i.status === "Partial")
    .reduce((s, i) => s + i.balance_due_cents, 0);

  const totalUndepositedCents = undepositedPayments.reduce(
    (s, p) => s + p.total_amount_cents,
    0
  );

  const filteredEstimates = useMemo(() => {
    const q = estimateSearch.trim().toLowerCase();
    if (!q) return estimates;
    return estimates.filter(
      (e) =>
        e.estimate_number.toLowerCase().includes(q) ||
        e.customer_name.toLowerCase().includes(q) ||
        e.estimate_date.toLowerCase().includes(q) ||
        e.memo.toLowerCase().includes(q) ||
        e.status.toLowerCase().includes(q) ||
        formatCents(e.total_cents).toLowerCase().includes(q)
    );
  }, [estimates, estimateSearch]);

  const filteredSalesOrders = useMemo(() => {
    const q = salesOrderSearch.trim().toLowerCase();
    if (!q) return salesOrders;
    return salesOrders.filter(
      (so) =>
        so.so_number.toLowerCase().includes(q) ||
        so.customer_name.toLowerCase().includes(q) ||
        so.so_date.toLowerCase().includes(q) ||
        so.status.toLowerCase().includes(q) ||
        so.memo.toLowerCase().includes(q) ||
        formatCents(so.total_cents).toLowerCase().includes(q)
    );
  }, [salesOrders, salesOrderSearch]);

  const filteredSalesReceipts = useMemo(() => {
    const q = receiptSearch.trim().toLowerCase();
    if (!q) return salesReceipts;
    return salesReceipts.filter(
      (sr) =>
        sr.receipt_number.toLowerCase().includes(q) ||
        sr.customer_name.toLowerCase().includes(q) ||
        sr.receipt_date.toLowerCase().includes(q) ||
        sr.payment_method.toLowerCase().includes(q) ||
        sr.reference_number.toLowerCase().includes(q) ||
        sr.memo.toLowerCase().includes(q) ||
        formatCents(sr.total_cents).toLowerCase().includes(q)
    );
  }, [salesReceipts, receiptSearch]);

  const filteredCreditMemos = useMemo(() => {
    const q = creditMemoSearch.trim().toLowerCase();
    if (!q) return creditMemos;
    return creditMemos.filter(
      (cm) =>
        cm.credit_memo_number.toLowerCase().includes(q) ||
        cm.customer_name.toLowerCase().includes(q) ||
        cm.credit_date.toLowerCase().includes(q) ||
        cm.memo.toLowerCase().includes(q) ||
        cm.status.toLowerCase().includes(q) ||
        formatCents(cm.total_cents).toLowerCase().includes(q)
    );
  }, [creditMemos, creditMemoSearch]);

  const handleCreateEstimate = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const selectedItem = items.find((i) => i.id === estItemId);
      const qtyHundredths = Math.max(
        1,
        Math.round((Number(estQtyStr) || 1) * 100)
      );
      const unitPriceCents = parseDollarsToCents(estRateStr);
      const amountCents = Math.round((qtyHundredths * unitPriceCents) / 100);
      const created = await ledgerApi.createEstimate({
        estimate_number: null,
        customer_id: estCustomerId,
        estimate_date: estDate,
        expiration_date: estExpDate,
        memo: estMemo,
        customer_message:
          "Proposal valid through expiration date. Ready for 1-click conversion to Invoice.",
        tax_rate_bps: 0,
        lines: [
          {
            item_id: estItemId || null,
            item_name: selectedItem?.name ?? "Consulting & Engineering",
            description:
              estDesc || selectedItem?.description || "Proposed scope of work",
            quantity_hundredths: qtyHundredths,
            unit_price_cents: unitPriceCents,
            amount_cents: amountCents,
            income_account_id: defaultIncomeAccount?.account.id ?? null,
            class_name: estClassName || null,
            is_taxable: false,
          },
        ],
      });
      setEstDesc("");
      setEstMemo("");
      await loadArData();
      setBanner(
        `Created Estimate ${created.estimate_number} for ${
          created.customer_name
        } (${formatCents(created.total_cents)})`
      );
    } catch (err) {
      setError(String(err));
    }
  };

  const handleConvertEstimate = async (estimateId: string) => {
    setError(null);
    try {
      const inv = await ledgerApi.convertEstimateToInvoice(estimateId);
      await loadArData();
      await onRefreshLedger();
      setBanner(
        `Converted Estimate into Posted Invoice ${inv.invoice_number} (${formatCents(
          inv.total_cents
        )})!`
      );
    } catch (err) {
      setError(String(err));
    }
  };

  const handleConvertEstimateProgress = async (
    estimateId: string,
    pct: number
  ) => {
    setError(null);
    try {
      const inv = await ledgerApi.convertEstimateProgressToInvoice({
        estimate_id: estimateId,
        percentage_bps: pct * 100,
        invoice_date: estDate,
        due_date: estExpDate,
        ar_account_id: null,
      });
      await loadArData();
      await onRefreshLedger();
      setBanner(
        `Created ${pct}% Progress Invoice ${inv.invoice_number} (${formatCents(
          inv.total_cents
        )}) from Estimate!`
      );
    } catch (err) {
      setError(String(err));
    }
  };

  const handleCreateSalesOrder = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const selectedItem = items.find((i) => i.id === soItemId);
      const qtyHundredths = Math.max(
        1,
        Math.round((Number(soQtyStr) || 1) * 100)
      );
      const unitPriceCents = parseDollarsToCents(soRateStr);
      const amountCents = Math.round((qtyHundredths * unitPriceCents) / 100);
      const created = await ledgerApi.createSalesOrder({
        so_number: null,
        customer_id: soCustomerId,
        so_date: soDate,
        ship_date: soShipDate,
        memo: soMemo,
        customer_message:
          "Sales Order committed. Ready for partial or full fulfillment into Invoice.",
        tax_rate_bps: 0,
        lines: [
          {
            item_id: soItemId || null,
            item_name: selectedItem?.name ?? "Standard Product",
            description:
              soDesc || selectedItem?.description || "Sales Order Line",
            quantity_hundredths: qtyHundredths,
            unit_price_cents: unitPriceCents,
            amount_cents: amountCents,
            income_account_id: defaultIncomeAccount?.account.id ?? null,
            class_name: soClassName || null,
            is_taxable: false,
          },
        ],
      });
      setSoDesc("");
      setSoMemo("");
      await loadArData();
      setBanner(
        `Created Sales Order ${created.so_number} for ${created.customer_name} (${formatCents(created.total_cents)})!`
      );
    } catch (err) {
      setError(String(err));
    }
  };

  const handleFulfillSalesOrder = async (so: SalesOrder, fraction: number) => {
    setError(null);
    try {
      const lineSpecs = so.lines
        .map((l) => {
          const remaining = Math.max(
            0,
            l.quantity_ordered_hundredths - l.quantity_fulfilled_hundredths
          );
          const toFulfill =
            fraction >= 1
              ? remaining
              : Math.max(100, Math.round(remaining * fraction));
          return {
            line_number: l.line_number,
            quantity_to_fulfill_hundredths: Math.min(remaining, toFulfill),
          };
        })
        .filter((s) => s.quantity_to_fulfill_hundredths > 0);
      if (lineSpecs.length === 0) {
        setError("All lines on this Sales Order are already fulfilled.");
        return;
      }
      const inv = await ledgerApi.fulfillSalesOrderToInvoice({
        sales_order_id: so.id,
        invoice_date: so.so_date,
        due_date: so.ship_date || so.so_date,
        ar_account_id: null,
        line_specs: lineSpecs,
      });
      await loadArData();
      await onRefreshLedger();
      setBanner(
        `Fulfilled Sales Order ${so.so_number} (${Math.round(fraction * 100)}%) into Posted Invoice ${inv.invoice_number} (${formatCents(inv.total_cents)})!`
      );
    } catch (err) {
      setError(String(err));
    }
  };

  const handleAssessFinanceCharges = async () => {
    setError(null);
    try {
      const created = await ledgerApi.assessFinanceCharges({
        as_of_date: todayIsoDate(),
        annual_rate_bps: 1800,
        min_charge_cents: 500,
        grace_days: 30,
        ar_account_id: null,
        income_account_id: null,
      });
      await loadArData();
      await onRefreshLedger();
      if (created.length === 0) {
        setBanner(
          "No overdue customer balances required a new finance charge invoice today."
        );
      } else {
        setBanner(
          `Assessed ${created.length} Finance Charge Invoice(s) at 18.00% APR ($5.00 min) across overdue customer balances!`
        );
      }
    } catch (err) {
      setError(String(err));
    }
  };

  const handleCreateSalesReceipt = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const selectedItem = items.find((i) => i.id === srItemId);
      const qtyHundredths = Math.max(
        1,
        Math.round((Number(srQtyStr) || 1) * 100)
      );
      const unitPriceCents = parseDollarsToCents(srRateStr);
      const amountCents = Math.round((qtyHundredths * unitPriceCents) / 100);
      const created = await ledgerApi.createSalesReceipt({
        receipt_number: null,
        customer_id: srCustomerId,
        receipt_date: srDate,
        payment_method: srMethod,
        reference_number: srRef || "POS",
        deposit_to_account_id: undepositedFundsAccount?.account.id ?? null,
        memo: srMemo,
        tax_rate_bps: 0,
        lines: [
          {
            item_id: srItemId || null,
            item_name: selectedItem?.name ?? "Point-of-Sale Service",
            description:
              srDesc || selectedItem?.description || "Immediate POS Sale",
            quantity_hundredths: qtyHundredths,
            unit_price_cents: unitPriceCents,
            amount_cents: amountCents,
            income_account_id: defaultIncomeAccount?.account.id ?? null,
            class_name: srClassName || null,
            is_taxable: false,
          },
        ],
      });
      setSrDesc("");
      setSrMemo("");
      setSrRef("");
      await loadArData();
      await onRefreshLedger();
      setBanner(
        `Recorded Sales Receipt ${created.receipt_number} (${formatCents(
          created.total_cents
        )}) into ${created.deposit_to_account_name}!`
      );
    } catch (err) {
      setError(String(err));
    }
  };

  const handleCreateCreditMemo = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const selectedItem = items.find((i) => i.id === cmItemId);
      const amtCents = parseDollarsToCents(cmAmountStr);
      const created = await ledgerApi.createCreditMemo({
        credit_memo_number: null,
        customer_id: cmCustomerId,
        credit_date: cmDate,
        ar_account_id: null,
        memo: cmMemo,
        tax_rate_bps: 0,
        apply_to_invoice_id: cmApplyInvoiceId || null,
        lines: [
          {
            item_id: cmItemId || null,
            item_name: selectedItem?.name ?? "Customer Credit Adjustment",
            description: cmDesc || "Credit memo adjustment",
            quantity_hundredths: 100,
            unit_price_cents: amtCents,
            amount_cents: amtCents,
            income_account_id: defaultIncomeAccount?.account.id ?? null,
            class_name: cmClassName || null,
            is_taxable: false,
          },
        ],
      });
      setCmDesc("");
      setCmMemo("");
      setCmApplyInvoiceId("");
      await loadArData();
      await onRefreshLedger();
      setBanner(
        `Issued Credit Memo ${created.credit_memo_number} (${formatCents(
          created.total_cents
        )})!`
      );
    } catch (err) {
      setError(String(err));
    }
  };

  const handleApplyCreditMemo = async (
    creditMemoId: string,
    invoiceId: string
  ) => {
    setError(null);
    try {
      const updated = await ledgerApi.applyCreditMemoToInvoice(
        creditMemoId,
        invoiceId
      );
      await loadArData();
      await onRefreshLedger();
      setBanner(
        `Applied Credit Memo ${updated.credit_memo_number} to Invoice ${updated.applied_invoice_number}!`
      );
    } catch (err) {
      setError(String(err));
    }
  };

  const handlePrintInvoice = (inv: Invoice) => {
    const cust = customers.find((c) => c.id === inv.customer_id);
    setPrintDoc({
      kind: "VOUCHER",
      docTypeTitle: "INVOICE",
      docNumber: inv.invoice_number,
      docDate: inv.invoice_date,
      dueOrExpDate: inv.due_date,
      dueOrExpLabel: "DUE DATE",
      termsOrMethod: inv.terms,
      termsOrMethodLabel: "TERMS",
      partyLabel: "BILL TO",
      partyName: inv.customer_name,
      partyAddress: cust?.billing_address || cust?.email,
      statusBadge: inv.status,
      memo: inv.memo,
      customerMessage: inv.customer_message,
      subtotalCents: inv.subtotal_cents,
      taxCents: inv.tax_cents,
      totalCents: inv.total_cents,
      paidOrAppliedCents: inv.amount_paid_cents,
      balanceDueCents: inv.balance_due_cents,
      lines: inv.lines.map((l) => ({
        item: l.item_name,
        description: l.description,
        qty: (l.quantity_hundredths / 100).toFixed(2),
        rateCents: l.unit_price_cents,
        amountCents: l.amount_cents,
      })),
    });
  };

  const handlePrintCustomerStatement = async (cust: Customer) => {
    try {
      const stmt = await ledgerApi.getCustomerStatement(
        cust.id,
        "2020-01-01",
        "2026-12-31"
      );
      setPrintDoc({
        kind: "STATEMENT",
        statementDate: todayIsoDate(),
        customerName: stmt.customer_name || cust.name,
        customerCompany: cust.company_name,
        customerAddress: cust.billing_address,
        totalBalanceDueCents: stmt.ending_balance_cents,
        rows: stmt.lines.map((l) => ({
          date: l.date,
          docType: l.doc_type,
          docNumber: l.doc_number,
          description: l.description,
          chargeCents: l.charge_cents,
          creditCents: l.credit_cents,
          balanceDueCents: l.running_balance_cents,
        })),
      });
    } catch {
      const custInvs = invoices.filter((i) => i.customer_id === cust.id);
      const custPmts = payments.filter((p) => p.customer_id === cust.id);
      const rows = [
        ...custInvs.map((i) => ({
          date: i.invoice_date,
          docType: "Invoice",
          docNumber: i.invoice_number,
          description: i.memo || `Due ${i.due_date}`,
          chargeCents: i.total_cents,
          creditCents: i.amount_paid_cents,
          balanceDueCents: i.balance_due_cents,
        })),
        ...custPmts.map((p) => ({
          date: p.payment_date,
          docType: "Payment",
          docNumber: p.payment_number,
          description: `${p.payment_method} ${p.reference_number}`,
          chargeCents: 0,
          creditCents: p.total_amount_cents,
          balanceDueCents: 0,
        })),
      ].sort((a, b) => a.date.localeCompare(b.date));

      setPrintDoc({
        kind: "STATEMENT",
        statementDate: todayIsoDate(),
        customerName: cust.name,
        customerCompany: cust.company_name,
        customerAddress: cust.billing_address,
        totalBalanceDueCents: customerOpenBalances[cust.id] ?? 0,
        rows,
      });
    }
  };

  const browseInvoiceByStep = (delta: number) => {
    if (invoices.length === 0) return;
    let nextIdx = browsedInvoiceIdx + delta;
    if (nextIdx < 0) nextIdx = 0;
    if (nextIdx >= invoices.length) nextIdx = invoices.length - 1;
    setBrowsedInvoiceIdx(nextIdx);
    const inv = invoices[nextIdx];
    setInvCustomerId(inv.customer_id);
    setInvNumber(inv.invoice_number);
    setInvDate(inv.invoice_date);
    setInvDueDate(inv.due_date);
    setInvTerms(inv.terms);
    setInvMemo(inv.memo);
    setInvMessage(inv.customer_message);
    setInvTaxRatePct((inv.tax_rate_bps / 100).toFixed(2));
    if (inv.lines.length > 0) {
      setInvLines(
        inv.lines.map((l) => ({
          itemId: l.item_id ?? "",
          itemName: l.item_name,
          description: l.description,
          qtyStr: (l.quantity_hundredths / 100).toString(),
          rateStr: (l.unit_price_cents / 100).toFixed(2),
          incomeAccountId: l.income_account_id,
          className: l.class_name ?? "",
          isTaxable: l.is_taxable,
        }))
      );
    }
  };

  return (
    <div className="space-y-5">
      {/* Top Sub-Navigation & KPI Strip */}
      <div className="bg-slate-900/90 border border-slate-800 rounded-xl p-4 flex flex-col lg:flex-row lg:items-center lg:justify-between gap-4">
        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={() => setSubTab("CENTER")}
            className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "CENTER"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            <Users className="w-3.5 h-3.5" />
            Customer Center ({customers.length})
          </button>
          <button
            onClick={() => setSubTab("ESTIMATES")}
            className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "ESTIMATES"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            <ClipboardList className="w-3.5 h-3.5" />
            Estimates ({estimates.length})
          </button>
          <button
            onClick={() => setSubTab("SALES_ORDERS")}
            className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "SALES_ORDERS"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            <Package className="w-3.5 h-3.5" />
            Sales Orders ({salesOrders.length})
          </button>
          <button
            onClick={() => setSubTab("INVOICES")}
            className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "INVOICES"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            <FileText className="w-3.5 h-3.5" />
            Create Invoices ({invoices.length})
          </button>
          <button
            onClick={() => setSubTab("SALES_RECEIPTS")}
            className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "SALES_RECEIPTS"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            <Receipt className="w-3.5 h-3.5" />
            Sales Receipts ({salesReceipts.length})
          </button>
          <button
            onClick={() => setSubTab("CREDIT_MEMOS")}
            className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "CREDIT_MEMOS"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            <FileMinus className="w-3.5 h-3.5" />
            Credit Memos ({creditMemos.length})
          </button>
          <button
            onClick={() => setSubTab("PAYMENTS")}
            className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "PAYMENTS"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            <DollarSign className="w-3.5 h-3.5" />
            Receive Payments ({payments.length})
          </button>
          <button
            onClick={() => setSubTab("REFUNDS")}
            className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "REFUNDS"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            Customer Refunds
          </button>
          <button
            onClick={() => setSubTab("DEPOSITS")}
            className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "DEPOSITS"
                ? "bg-emerald-500 text-slate-950"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            <Landmark className="w-3.5 h-3.5" />
            Make Deposits
            {undepositedPayments.length > 0 && (
              <span
                className={`px-1.5 py-0.5 rounded text-[10px] font-mono ${
                  subTab === "DEPOSITS"
                    ? "bg-slate-950/20 text-slate-950"
                    : "bg-amber-500/20 text-amber-300"
                }`}
              >
                {undepositedPayments.length} Pending
              </span>
            )}
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-4 text-xs">
          <div className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800">
            <span className="text-slate-400 mr-2">Open A/R:</span>
            <span className="font-mono font-bold text-sky-400">
              {formatCents(totalOpenArCents)}
            </span>
          </div>
          <div className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800">
            <span className="text-slate-400 mr-2">Undeposited Funds:</span>
            <span className="font-mono font-bold text-amber-400">
              {formatCents(totalUndepositedCents)}
            </span>
          </div>
          <button
            onClick={() => setShowNewCustomerModal(true)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-medium border border-slate-700 cursor-pointer"
          >
            <UserPlus className="w-3.5 h-3.5 text-emerald-400" />
            + Customer:Job
          </button>
          <button
            onClick={() => setShowNewItemModal(true)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-medium border border-slate-700 cursor-pointer"
          >
            <Package className="w-3.5 h-3.5 text-amber-400" />
            + Service/Item
          </button>
        </div>
      </div>

      {error && (
        <div className="p-3.5 rounded-xl bg-rose-950/60 border border-rose-500/40 text-xs text-rose-200">
          {error}
        </div>
      )}

      {banner && (
        <div className="p-3.5 rounded-xl bg-emerald-950/50 border border-emerald-500/40 text-xs text-emerald-200 flex items-center justify-between">
          <span className="flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4 text-emerald-400" />
            {banner}
          </span>
          <button
            onClick={() => setBanner(null)}
            className="text-slate-400 hover:text-white"
          >
            ✕
          </button>
        </div>
      )}

      {overdueReminders.length > 0 && (
        <div className="rounded-xl border border-amber-500/35 bg-amber-950/20 p-3.5 text-xs space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-amber-300 font-semibold">
              <Mail className="w-4 h-4" />
              <span>
                {overdueReminders.length} Overdue Invoice
                {overdueReminders.length > 1 ? "s" : ""} Ready for Payment Reminder (
                {formatCents(
                  overdueReminders.reduce((s, r) => s + r.balance_due_cents, 0)
                )}
                )
              </span>
            </div>
            <button
              type="button"
              onClick={() => setShowRemindersDrawer((v) => !v)}
              className="px-3 py-1 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 font-bold cursor-pointer"
            >
              {showRemindersDrawer
                ? "Hide Overdue Reminders"
                : "Review & Send Reminders"}
            </button>
          </div>
          {showRemindersDrawer && (
            <div className="space-y-2 pt-2 border-t border-amber-500/20">
              {overdueReminders.map((rem) => {
                const invObj = invoices.find((i) => i.id === rem.invoice_id);
                const custObj = customers.find((c) => c.id === rem.customer_id);
                return (
                  <div
                    key={rem.invoice_id}
                    className="p-2.5 rounded-lg bg-slate-950/80 border border-slate-800 flex flex-wrap items-center justify-between gap-3"
                  >
                    <div>
                      <span className="font-mono font-bold text-white mr-2">
                        {rem.invoice_number}
                      </span>
                      <span className="font-semibold text-slate-200 mr-2">
                        {rem.customer_name}
                      </span>
                      <span className="px-1.5 py-0.5 rounded bg-rose-500/15 text-rose-300 font-mono text-[10px]">
                        {rem.days_overdue}d overdue · Due {rem.due_date}
                      </span>
                      <div className="text-[11px] text-slate-400 mt-0.5">
                        {rem.customer_email || "(no email on customer card)"} ·{" "}
                        {rem.suggested_subject}
                      </div>
                    </div>
                    <div className="flex items-center gap-2">
                      <span className="font-mono font-bold text-amber-300 mr-1">
                        {formatCents(rem.balance_due_cents)}
                      </span>
                      <button
                        type="button"
                        onClick={async () => {
                          const compName = company?.name || "Ledger Company";
                          const pdfBytes = invObj
                            ? generatePrintableDocPdfBytes(
                                {
                                  kind: "VOUCHER",
                                  docTypeTitle: "INVOICE",
                                  docNumber: invObj.invoice_number,
                                  docDate: invObj.invoice_date,
                                  dueOrExpDate: invObj.due_date,
                                  dueOrExpLabel: "Due Date",
                                  termsOrMethod: invObj.terms,
                                  termsOrMethodLabel: "Terms",
                                  partyLabel: "Bill To",
                                  partyName: invObj.customer_name,
                                  partyAddress: custObj?.billing_address,
                                  statusBadge: invObj.status,
                                  memo: invObj.memo,
                                  subtotalCents: invObj.subtotal_cents,
                                  taxCents: invObj.tax_cents,
                                  totalCents: invObj.total_cents,
                                  balanceDueCents: invObj.balance_due_cents,
                                  lines: invObj.lines.map((l) => ({
                                    item: l.item_name,
                                    description: l.description,
                                    qty: (l.quantity_hundredths / 100).toString(),
                                    rateCents: l.unit_price_cents,
                                    amountCents: l.amount_cents,
                                  })),
                                },
                                compName,
                                company?.legal_name
                              )
                            : generatePrintableDocPdfBytes(
                                {
                                  kind: "STATEMENT",
                                  statementDate: todayIsoDate(),
                                  customerName: rem.customer_name,
                                  totalBalanceDueCents: rem.balance_due_cents,
                                  rows: [],
                                },
                                compName,
                                company?.legal_name
                              );
                          const settings = await ledgerApi
                            .getEmailSettings()
                            .catch(() => null);
                          downloadEmlWithPdfAttachment({
                            fromName: settings?.sender_name || compName,
                            fromEmail:
                              settings?.sender_email || "billing@company.local",
                            toEmail: rem.customer_email,
                            subject: rem.suggested_subject,
                            body: rem.suggested_body,
                            pdfFilename: `reminder_invoice_${rem.invoice_number}.pdf`,
                            pdfBytes,
                          });
                          await ledgerApi
                            .recordEmailDispatch({
                              doc_type: "REMINDER",
                              doc_number: rem.invoice_number,
                              recipient_email:
                                rem.customer_email || "(eml draft)",
                              subject: rem.suggested_subject,
                              delivery_method: "EML_WITH_PDF",
                            })
                            .catch(() => {});
                          ledgerApi
                            .listEmailOutboxLogs(15)
                            .then(setOutboxLogs)
                            .catch(() => {});
                          setBanner(
                            `Generated .EML reminder with PDF for ${rem.invoice_number}.`
                          );
                        }}
                        className="px-2.5 py-1 rounded bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer"
                      >
                        .EML + PDF
                      </button>
                      <button
                        type="button"
                        onClick={async () => {
                          window.open(
                            `mailto:${encodeURIComponent(
                              rem.customer_email
                            )}?subject=${encodeURIComponent(
                              rem.suggested_subject
                            )}&body=${encodeURIComponent(rem.suggested_body)}`
                          );
                          await ledgerApi
                            .recordEmailDispatch({
                              doc_type: "REMINDER",
                              doc_number: rem.invoice_number,
                              recipient_email:
                                rem.customer_email || "(mail client)",
                              subject: rem.suggested_subject,
                              delivery_method: "MAILTO",
                            })
                            .catch(() => {});
                          ledgerApi
                            .listEmailOutboxLogs(15)
                            .then(setOutboxLogs)
                            .catch(() => {});
                        }}
                        className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-sky-600 hover:bg-sky-500 text-white font-semibold cursor-pointer"
                      >
                        <Send className="w-3 h-3" />
                        Mail
                      </button>
                    </div>
                  </div>
                );
              })}
              {outboxLogs.length > 0 && (
                <div className="text-[11px] text-slate-400 pt-1">
                  Recent Dispatches:{" "}
                  {outboxLogs
                    .slice(0, 3)
                    .map(
                      (o) =>
                        `${o.doc_type} ${o.doc_number} -> ${o.recipient_email}`
                    )
                    .join(" · ")}
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {/* TAB 1: CUSTOMER CENTER */}
      {subTab === "CENTER" && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
          {/* Left 4 Cols: Customer:Job Directory */}
          <div className="lg:col-span-4 bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden flex flex-col">
            <div className="px-4 py-3 bg-slate-950 border-b border-slate-800 space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Customers &amp; Jobs ({filteredCustomers.length})
                </span>
                <span className="text-[11px] text-slate-400">Open Balance</span>
              </div>
              <div className="relative">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={custSearch}
                  onChange={(e) => setCustSearch(e.target.value)}
                  placeholder="Search customer, job, email, address..."
                  className="w-full pl-8 pr-6 py-1.5 rounded-lg bg-slate-900 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                />
                {custSearch && (
                  <button
                    type="button"
                    onClick={() => setCustSearch("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>
            </div>
            <div className="divide-y divide-slate-800/60 max-h-[540px] overflow-y-auto">
              {filteredCustomers.map((c) => {
                const openBal = customerOpenBalances[c.id] ?? 0;
                const isJob = c.parent_id !== null || c.name.includes(":");
                return (
                  <button
                    key={c.id}
                    onClick={() => setSelectedCustomerId(c.id)}
                    className={`w-full px-4 py-3 flex items-center justify-between text-left transition cursor-pointer ${
                      selectedCustomerId === c.id
                        ? "bg-emerald-500/15 border-l-2 border-emerald-400"
                        : "hover:bg-slate-800/50"
                    }`}
                  >
                    <div className={isJob ? "pl-3" : ""}>
                      <div className="text-xs font-semibold text-slate-100">
                        {isJob ? `↳ ${c.name}` : c.name}
                      </div>
                      <div className="text-[11px] text-slate-400">
                        {c.company_name} · {c.terms}
                      </div>
                    </div>
                    <div
                      className={`text-xs font-mono font-semibold ${
                        openBal > 0 ? "text-amber-400" : "text-slate-400"
                      }`}
                    >
                      {formatCents(openBal)}
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Right 8 Cols: Customer Detail & Transactions */}
          <div className="lg:col-span-8 space-y-4">
            {selectedCustomer && (
              <div className="bg-slate-900/90 border border-slate-800 rounded-xl p-5 space-y-4">
                <div className="flex flex-wrap items-start justify-between gap-4 border-b border-slate-800 pb-4">
                  <div>
                    <div className="flex items-center gap-2.5">
                      <h2 className="text-base font-bold text-white">
                        {selectedCustomer.name}
                      </h2>
                      <span className="px-2 py-0.5 rounded bg-slate-800 text-[11px] font-mono text-emerald-400">
                        {selectedCustomer.terms}
                      </span>
                    </div>
                    <p className="text-xs text-slate-400 mt-0.5">
                      {selectedCustomer.company_name} ·{" "}
                      {selectedCustomer.billing_address || "No billing address"}{" "}
                      · {selectedCustomer.email || "No email"}
                    </p>
                  </div>

                  <div className="flex flex-wrap items-center gap-2">
                    <button
                      type="button"
                      onClick={() =>
                        handlePrintCustomerStatement(selectedCustomer)
                      }
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 cursor-pointer"
                    >
                      <Printer className="w-3.5 h-3.5 text-sky-400" />
                      Print Statement
                    </button>
                    <button
                      type="button"
                      onClick={handleAssessFinanceCharges}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-amber-500/20 hover:bg-amber-500/30 text-xs font-semibold text-amber-300 border border-amber-500/40 cursor-pointer"
                      title="Assess 18% APR Finance Charge Invoices on overdue customer balances"
                    >
                      Assess Overdue Finance Charges
                    </button>
                    <button
                      onClick={() => {
                        setInvCustomerId(selectedCustomer.id);
                        setSubTab("INVOICES");
                      }}
                      className="px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold text-slate-950 cursor-pointer"
                    >
                      + Create Invoice
                    </button>
                    <button
                      onClick={() => {
                        setPmtCustomerId(selectedCustomer.id);
                        setSubTab("PAYMENTS");
                      }}
                      className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 cursor-pointer"
                    >
                      Receive Payment
                    </button>
                  </div>
                </div>

                {/* Customer Transactions Filter */}
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
                    Invoices for {selectedCustomer.name} (
                    {customerInvoices.length})
                  </h3>
                  <div className="relative w-64">
                    <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                    <input
                      type="text"
                      value={custTxSearch}
                      onChange={(e) => setCustTxSearch(e.target.value)}
                      placeholder="Filter customer invoices & payments..."
                      className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                    />
                    {custTxSearch && (
                      <button
                        type="button"
                        onClick={() => setCustTxSearch("")}
                        className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                      >
                        <X className="w-3 h-3" />
                      </button>
                    )}
                  </div>
                </div>

                {/* Customer Invoices Table */}
                <div>
                  <div className="overflow-x-auto rounded-lg border border-slate-800">
                    <table className="w-full text-xs text-left">
                      <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                        <tr>
                          <th className="py-2 px-3">Invoice #</th>
                          <th className="py-2 px-3">Date</th>
                          <th className="py-2 px-3">Due Date</th>
                          <th className="py-2 px-3">Status</th>
                          <th className="py-2 px-3 text-right">Total</th>
                          <th className="py-2 px-3 text-right">Balance Due</th>
                          <th className="py-2 px-3 text-right">Action</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-800/60">
                        {customerInvoices.length === 0 ? (
                          <tr>
                            <td
                              colSpan={7}
                              className="py-4 text-center text-slate-500"
                            >
                              No invoices recorded for this customer yet.
                            </td>
                          </tr>
                        ) : (
                          customerInvoices.map((inv) => (
                            <tr key={inv.id} className="hover:bg-slate-800/40">
                              <td className="py-2 px-3 font-mono font-bold text-emerald-400">
                                {inv.invoice_number}
                              </td>
                              <td className="py-2 px-3 font-mono text-slate-300">
                                {inv.invoice_date}
                              </td>
                              <td className="py-2 px-3 font-mono text-slate-300">
                                {inv.due_date}
                              </td>
                              <td className="py-2 px-3">
                                <InvoiceStatusBadge status={inv.status} />
                              </td>
                              <td className="py-2 px-3 text-right font-mono text-slate-200">
                                {formatCents(inv.total_cents)}
                              </td>
                              <td className="py-2 px-3 text-right font-mono font-bold text-amber-400">
                                {formatCents(inv.balance_due_cents)}
                              </td>
                              <td className="py-2 px-3 text-right">
                                {inv.journal_entry_id && (
                                  <button
                                    onClick={() =>
                                      onInspectJournalEntry(
                                        inv.journal_entry_id!
                                      )
                                    }
                                    className="text-sky-400 hover:underline inline-flex items-center gap-0.5"
                                  >
                                    GL
                                    <ArrowUpRight className="w-3 h-3" />
                                  </button>
                                )}
                              </td>
                            </tr>
                          ))
                        )}
                      </tbody>
                    </table>
                  </div>
                </div>

                {/* Customer Payments Table */}
                <div>
                  <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300 mb-2">
                    Payments Received ({customerPayments.length})
                  </h3>
                  <div className="overflow-x-auto rounded-lg border border-slate-800">
                    <table className="w-full text-xs text-left">
                      <thead className="bg-slate-950 text-slate-400 uppercase text-[10px]">
                        <tr>
                          <th className="py-2 px-3">Payment #</th>
                          <th className="py-2 px-3">Date</th>
                          <th className="py-2 px-3">Method / Ref</th>
                          <th className="py-2 px-3">Deposited To</th>
                          <th className="py-2 px-3 text-right">Amount</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-800/60">
                        {customerPayments.length === 0 ? (
                          <tr>
                            <td
                              colSpan={5}
                              className="py-4 text-center text-slate-500"
                            >
                              No payments received from this customer yet.
                            </td>
                          </tr>
                        ) : (
                          customerPayments.map((p) => (
                            <tr key={p.id} className="hover:bg-slate-800/40">
                              <td className="py-2 px-3 font-mono font-bold text-emerald-400">
                                {p.payment_number}
                              </td>
                              <td className="py-2 px-3 font-mono text-slate-300">
                                {p.payment_date}
                              </td>
                              <td className="py-2 px-3 text-slate-300">
                                {p.payment_method} · {p.reference_number}
                              </td>
                              <td className="py-2 px-3 text-slate-400">
                                {p.deposit_to_account_name}
                              </td>
                              <td className="py-2 px-3 text-right font-mono font-bold text-emerald-400">
                                {formatCents(p.total_amount_cents)}
                              </td>
                            </tr>
                          ))
                        )}
                      </tbody>
                    </table>
                  </div>
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* TAB 2: CREATE INVOICES (PAPER DOCUMENT METAPHOR) */}
      {subTab === "INVOICES" && (() => {
        const selectedInvCustomer = customers.find((c) => c.id === invCustomerId);
        return (
        <div className="space-y-6">
          <form
            onSubmit={handleCreateInvoice}
            onKeyDown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
                e.preventDefault();
                void submitInvoice(e.shiftKey ? "CLOSE" : "NEW");
              }
            }}
            className="qb-invoice-sheet rounded-xl overflow-hidden"
          >
            {/* QuickBooks Classic Paper-Form Top Ribbon */}
            <div className="px-5 py-2.5 bg-slate-950/90 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => browseInvoiceByStep(1)}
                  className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 cursor-pointer"
                  title="Browse Previous Invoice"
                >
                  <ChevronLeft className="w-3.5 h-3.5" />
                  Previous
                </button>
                <button
                  type="button"
                  onClick={() => browseInvoiceByStep(-1)}
                  className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 cursor-pointer"
                  title="Browse Next Invoice"
                >
                  Next
                  <ChevronRight className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => resetInvoiceForm()}
                  className="px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-emerald-300 border border-slate-700 cursor-pointer"
                >
                  New Blank
                </button>
                {browsedInvoiceIdx >= 0 && invoices[browsedInvoiceIdx] && (
                  <button
                    type="button"
                    onClick={() =>
                      handlePrintInvoice(invoices[browsedInvoiceIdx])
                    }
                    className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-xs font-semibold text-white cursor-pointer"
                  >
                    <Printer className="w-3.5 h-3.5" />
                    Print
                  </button>
                )}
              </div>

              <div className="flex items-center gap-3 text-[11px] text-slate-400">
                <span className="px-2 py-0.5 rounded bg-emerald-500/10 border border-emerald-500/25 text-emerald-400 font-semibold">
                  Paper Form
                </span>
                <span>
                  Posts Debit <span className="font-mono">A/R (1100)</span> · Credit Revenue
                </span>
              </div>
            </div>

            <div className="p-6 space-y-5">
              {/* Paper Masthead + 2x2 Metadata Box */}
              <div className="flex flex-wrap items-start justify-between gap-6 pb-4 border-b border-slate-800/70">
                <div className="space-y-1">
                  <div className="text-lg font-extrabold tracking-tight text-slate-100">
                    {company?.name || "Active Company"}
                  </div>
                  {company?.legal_name && company.legal_name !== company.name && (
                    <div className="text-xs text-slate-400">
                      {company.legal_name}
                    </div>
                  )}
                  <div className="pt-2">
                    <span className="text-2xl font-black tracking-[0.18em] uppercase text-emerald-500">
                      INVOICE
                    </span>
                  </div>
                </div>

                {/* Ruled 2x2 Metadata Grid */}
                <div className="qb-invoice-box rounded-lg overflow-hidden min-w-[320px]">
                  <div className="grid grid-cols-2 divide-x divide-y divide-slate-700/60 text-xs">
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold uppercase tracking-wider text-slate-400 mb-1">
                        Date
                      </div>
                      <input
                        type="date"
                        value={invDate}
                        onChange={(e) =>
                          updateTermsAndDueDate(e.target.value, invTerms)
                        }
                        className="w-full px-2 py-1 rounded bg-slate-950 border border-slate-800 text-xs text-slate-100"
                      />
                    </div>
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold uppercase tracking-wider text-slate-400 mb-1">
                        Invoice #
                      </div>
                      <input
                        type="text"
                        value={invNumber}
                        onChange={(e) => setInvNumber(e.target.value)}
                        className="w-full px-2 py-1 rounded bg-slate-950 border border-slate-800 text-xs font-mono font-bold text-emerald-400"
                      />
                    </div>
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold uppercase tracking-wider text-slate-400 mb-1">
                        Terms
                      </div>
                      <ThemedSelect
                        value={invTerms}
                        onChange={(val) => updateTermsAndDueDate(invDate, val)}
                        options={[
                          { value: "Due on Receipt", label: "Due on Receipt" },
                          { value: "Net 15", label: "Net 15" },
                          { value: "Net 30", label: "Net 30" },
                          { value: "Net 60", label: "Net 60" },
                        ]}
                      />
                    </div>
                    <div className="p-2.5">
                      <div className="text-[10px] font-bold uppercase tracking-wider text-slate-400 mb-1">
                        Due Date
                      </div>
                      <input
                        type="date"
                        value={invDueDate}
                        onChange={(e) => setInvDueDate(e.target.value)}
                        className="w-full px-2 py-1 rounded bg-slate-950 border border-slate-800 text-xs text-slate-100"
                      />
                    </div>
                  </div>
                </div>
              </div>

              {/* BILL TO Ruled Box */}
              <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 items-stretch">
                <div className="lg:col-span-7 qb-invoice-box rounded-lg overflow-hidden">
                  <div className="px-3 py-1.5 bg-slate-800/40 border-b border-slate-700/60 text-[10px] font-bold uppercase tracking-wider text-slate-300">
                    Bill To (Customer:Job)
                  </div>
                  <div className="p-3 space-y-2">
                    <ThemedSelect
                      value={invCustomerId}
                      onChange={(val) => setInvCustomerId(val)}
                      options={customers.map((c) => ({
                        value: c.id,
                        label: c.name,
                        sublabel: c.terms,
                      }))}
                    />
                    {selectedInvCustomer && (
                      <div className="text-[11px] text-slate-400 space-y-0.5 pl-0.5">
                        {selectedInvCustomer.company_name && (
                          <div className="font-semibold text-slate-200">
                            {selectedInvCustomer.company_name}
                          </div>
                        )}
                        {selectedInvCustomer.billing_address && (
                          <div className="whitespace-pre-line">
                            {selectedInvCustomer.billing_address}
                          </div>
                        )}
                        <div className="flex flex-wrap gap-3 text-[10px] text-slate-400">
                          {selectedInvCustomer.email && (
                            <span>{selectedInvCustomer.email}</span>
                          )}
                          {selectedInvCustomer.phone && (
                            <span>{selectedInvCustomer.phone}</span>
                          )}
                        </div>
                      </div>
                    )}
                  </div>
                </div>

                <div className="lg:col-span-5 qb-invoice-box rounded-lg p-3.5 flex flex-col justify-between">
                  <div className="text-[10px] font-bold uppercase tracking-wider text-slate-400">
                    Balance Due
                  </div>
                  <div className="text-3xl font-mono font-extrabold text-emerald-400 tabular-nums tracking-tight">
                    {formatCents(invoiceTotals.totalCents)}
                  </div>
                  <div className="text-[11px] text-slate-400 flex items-center justify-between pt-2 border-t border-slate-700/50">
                    <span>Lines: {invLines.length}</span>
                    <span>
                      Press{" "}
                      <kbd className="px-1 py-0.5 rounded bg-slate-800 text-[10px] font-mono">
                        Tab
                      </kbd>{" "}
                      at end of last Rate to add row
                    </span>
                  </div>
                </div>
              </div>

            {/* Line Items Table */}
            <div className="rounded-xl border border-slate-800 overflow-hidden">
              <table className="w-full text-xs text-left">
                <thead className="bg-slate-950 text-slate-400 uppercase text-[10px] border-b border-slate-800">
                  <tr>
                    <th className="py-2.5 px-3 w-48">Item / Service</th>
                    <th className="py-2.5 px-3">Description</th>
                    <th className="py-2.5 px-3 w-20 text-right">Qty</th>
                    <th className="py-2.5 px-3 w-28 text-right">Rate ($)</th>
                    <th className="py-2.5 px-3 w-36">Class</th>
                    <th className="py-2.5 px-3 w-16 text-center">Tax</th>
                    <th className="py-2.5 px-3 w-28 text-right">Amount</th>
                    <th className="py-2.5 px-2 w-10" />
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {invLines.map((line, idx) => {
                    const lineAmt = Math.round(
                      (Number(line.qtyStr) || 0) *
                        parseDollarsToCents(line.rateStr)
                    );
                    return (
                      <tr key={idx} className="bg-slate-900/40">
                        <td className="p-2">
                          <ThemedSelect
                            value={line.itemId}
                            placeholder="Select Item..."
                            onChange={(val) => {
                              const found = items.find((i) => i.id === val);
                              setInvLines((prev) =>
                                prev.map((row, rIdx) =>
                                  rIdx === idx
                                    ? {
                                        ...row,
                                        itemId: val,
                                        itemName: found?.name ?? row.itemName,
                                        description:
                                          found?.description ?? row.description,
                                        rateStr: found
                                          ? (
                                              found.sales_price_cents / 100
                                            ).toFixed(2)
                                          : row.rateStr,
                                        isTaxable:
                                          found?.is_taxable ?? row.isTaxable,
                                      }
                                    : row
                                )
                              );
                            }}
                            options={items.map((it) => ({
                              value: it.id,
                              label: it.name,
                              sublabel: formatCents(it.sales_price_cents),
                            }))}
                          />
                        </td>
                        <td className="p-2">
                          <input
                            type="text"
                            value={line.description}
                            onChange={(e) =>
                              setInvLines((prev) =>
                                prev.map((row, rIdx) =>
                                  rIdx === idx
                                    ? { ...row, description: e.target.value }
                                    : row
                                )
                              )
                            }
                            placeholder="Service or product description..."
                            className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs text-slate-100"
                          />
                        </td>
                        <td className="p-2">
                          <input
                            type="number"
                            step="0.25"
                            value={line.qtyStr}
                            onChange={(e) =>
                              setInvLines((prev) =>
                                prev.map((row, rIdx) =>
                                  rIdx === idx
                                    ? { ...row, qtyStr: e.target.value }
                                    : row
                                )
                              )
                            }
                            className="w-full px-2 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs text-right font-mono text-slate-100"
                          />
                        </td>
                        <td className="p-2">
                          <input
                            type="text"
                            value={line.rateStr}
                            onChange={(e) =>
                              setInvLines((prev) =>
                                prev.map((row, rIdx) =>
                                  rIdx === idx
                                    ? { ...row, rateStr: e.target.value }
                                    : row
                                )
                              )
                            }
                            onKeyDown={(e) => {
                              if (
                                idx === invLines.length - 1 &&
                                e.key === "Tab" &&
                                !e.shiftKey &&
                                (line.description.trim() !== "" ||
                                  parseDollarsToCents(line.rateStr) > 0)
                              ) {
                                setInvLines((prev) => [
                                  ...prev,
                                  {
                                    itemId: "",
                                    itemName: "",
                                    description: "",
                                    qtyStr: "1",
                                    rateStr: "0.00",
                                    incomeAccountId: "",
                                    className: "",
                                    isTaxable: false,
                                  },
                                ]);
                              }
                            }}
                            className="w-full px-2 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs text-right font-mono text-slate-100"
                          />
                        </td>
                        <td className="p-2">
                          <ThemedSelect
                            value={line.className}
                            placeholder="Class..."
                            onChange={(val) =>
                              setInvLines((prev) =>
                                prev.map((row, rIdx) =>
                                  rIdx === idx
                                    ? { ...row, className: val }
                                    : row
                                )
                              )
                            }
                            options={[
                              { value: "", label: "No Class" },
                              ...classes.map((cl) => ({
                                value: cl.name,
                                label: cl.name,
                              })),
                            ]}
                          />
                        </td>
                        <td className="p-2 text-center">
                          <input
                            type="checkbox"
                            checked={line.isTaxable}
                            onChange={(e) =>
                              setInvLines((prev) =>
                                prev.map((row, rIdx) =>
                                  rIdx === idx
                                    ? { ...row, isTaxable: e.target.checked }
                                    : row
                                )
                              )
                            }
                          />
                        </td>
                        <td className="p-2 text-right font-mono font-semibold text-slate-200">
                          {formatCents(lineAmt)}
                        </td>
                        <td className="p-2 text-center">
                          {invLines.length > 1 && (
                            <button
                              type="button"
                              onClick={() =>
                                setInvLines((prev) =>
                                  prev.filter((_, rIdx) => rIdx !== idx)
                                )
                              }
                              className="text-slate-500 hover:text-rose-400"
                            >
                              <Trash2 className="w-3.5 h-3.5" />
                            </button>
                          )}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
              <div className="p-2.5 bg-slate-950 border-t border-slate-800 flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      setInvLines((prev) => [
                        ...prev,
                        {
                          itemId: "",
                          itemName: "",
                          description: "",
                          qtyStr: "1",
                          rateStr: "0.00",
                          incomeAccountId: "",
                          className: "",
                          isTaxable: false,
                        },
                      ])
                    }
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-emerald-400 cursor-pointer"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    Add Invoice Line
                  </button>
                  <button
                    type="button"
                    onClick={async () => {
                      if (!invCustomerId) return;
                      const costs =
                        await ledgerApi.listBillableCostsForCustomer(
                          invCustomerId
                        );
                      if (costs.length === 0) {
                        setError(
                          "No unbilled time or billable expenses found for this customer."
                        );
                        return;
                      }
                      const defaultInc =
                        accounts.find((a) => a.account.account_type === "Revenue")
                          ?.account.id ?? "";
                      setInvLines((prev) => [
                        ...prev.filter(
                          (l) => l.description.trim() !== "" || l.rateStr !== "0.00"
                        ),
                        ...costs.map((c) => ({
                          itemId: "",
                          itemName: c.source_type,
                          description: `${c.tx_date} · ${c.vendor_or_worker}: ${c.description || c.doc_number}`,
                          qtyStr: "1",
                          rateStr: (c.amount_cents / 100).toFixed(2),
                          incomeAccountId: defaultInc,
                          className: "",
                          isTaxable: false,
                        })),
                      ]);
                    }}
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-sky-500/15 hover:bg-sky-500/25 border border-sky-500/30 text-xs font-medium text-sky-300 cursor-pointer"
                  >
                    Add Time &amp; Costs
                  </button>
                </div>
              </div>
            </div>

            {/* Bottom Two-Column Paper Footer + Ruled Totals Box */}
            <div className="grid grid-cols-1 lg:grid-cols-12 gap-5 items-start">
              <div className="lg:col-span-7 space-y-2.5">
                <div>
                  <label className="block text-[10px] font-bold uppercase tracking-wider text-slate-400 mb-1">
                    Customer Message (Printed on Invoice)
                  </label>
                  <input
                    type="text"
                    value={invMessage}
                    onChange={(e) => setInvMessage(e.target.value)}
                    placeholder="Thank you for your business!"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200"
                  />
                </div>
                <div>
                  <label className="block text-[10px] font-bold uppercase tracking-wider text-slate-400 mb-1">
                    Internal Memo / Project Reference
                  </label>
                  <input
                    type="text"
                    value={invMemo}
                    onChange={(e) => setInvMemo(e.target.value)}
                    placeholder="Internal Invoice Memo / Project Reference..."
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200"
                  />
                </div>
              </div>

              <div className="lg:col-span-5 qb-invoice-box rounded-lg p-3.5 space-y-2 text-xs">
                <div className="flex items-center justify-between text-slate-300">
                  <span>Subtotal</span>
                  <span className="font-mono tabular-nums">
                    {formatCents(invoiceTotals.subtotalCents)}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2 text-slate-300">
                  <span className="flex items-center gap-2">
                    <span>Tax Rate (%)</span>
                    <input
                      type="text"
                      value={invTaxRatePct}
                      onChange={(e) => setInvTaxRatePct(e.target.value)}
                      className="w-16 px-2 py-0.5 rounded bg-slate-950 border border-slate-800 text-right font-mono text-xs text-slate-200"
                    />
                  </span>
                  <span className="font-mono tabular-nums">
                    {formatCents(invoiceTotals.taxCents)}
                  </span>
                </div>
                <div className="pt-2 border-t-2 border-slate-700 flex items-center justify-between">
                  <span className="font-bold uppercase tracking-wider text-slate-200">
                    Balance Due
                  </span>
                  <span className="font-mono text-base font-extrabold text-emerald-400 tabular-nums">
                    {formatCents(invoiceTotals.totalCents)}
                  </span>
                </div>
              </div>
            </div>

            {/* Action Bar: Clear | Save & Close | Save & New */}
            <div className="pt-3 border-t border-slate-800 flex flex-wrap items-center justify-between gap-3">
              <button
                type="button"
                onClick={() => resetInvoiceForm()}
                className="px-3.5 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-300 cursor-pointer"
              >
                Clear Form
              </button>
              <div className="flex flex-wrap items-center gap-2.5">
                <button
                  type="button"
                  onClick={() => void submitInvoice("CLOSE")}
                  className="px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-100 cursor-pointer"
                  title="Ctrl+Shift+Enter"
                >
                  Save &amp; Close
                </button>
                <button
                  type="submit"
                  className="px-5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-xs font-bold text-slate-950 shadow cursor-pointer"
                  title="Ctrl+Enter"
                >
                  Save &amp; New ({invNumber || nextInvNum})
                </button>
              </div>
            </div>
            </div>
          </form>

          {/* Invoice Register Table */}
          <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
            <div className="px-5 py-3.5 bg-slate-950 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
              <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                All Customer Invoices ({filteredAllInvoices.length})
              </span>
              <div className="relative w-72">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={invoiceSearch}
                  onChange={(e) => setInvoiceSearch(e.target.value)}
                  placeholder="Search invoice #, customer, memo, item..."
                  className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-900 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                />
                {invoiceSearch && (
                  <button
                    type="button"
                    onClick={() => setInvoiceSearch("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                  >
                    <X className="w-3 h-3" />
                  </button>
                )}
              </div>
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-xs text-left">
                <thead className="bg-slate-950/60 text-slate-400 uppercase text-[10px] border-b border-slate-800">
                  <tr>
                    <th className="py-2.5 px-4">Invoice #</th>
                    <th className="py-2.5 px-4">Customer:Job</th>
                    <th className="py-2.5 px-4">Date</th>
                    <th className="py-2.5 px-4">Due Date</th>
                    <th className="py-2.5 px-4">Status</th>
                    <th className="py-2.5 px-4 text-right">Total</th>
                    <th className="py-2.5 px-4 text-right">Paid</th>
                    <th className="py-2.5 px-4 text-right">Balance Due</th>
                    <th className="py-2.5 px-4 text-right">Actions</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {filteredAllInvoices.map((inv) => (
                    <tr key={inv.id} className="hover:bg-slate-800/40">
                      <td className="py-2.5 px-4 font-mono font-bold text-emerald-400">
                        {inv.invoice_number}
                      </td>
                      <td className="py-2.5 px-4 font-medium text-white">
                        {inv.customer_name}
                      </td>
                      <td className="py-2.5 px-4 font-mono text-slate-300">
                        {inv.invoice_date}
                      </td>
                      <td className="py-2.5 px-4 font-mono text-slate-300">
                        {inv.due_date}
                      </td>
                      <td className="py-2.5 px-4">
                        <InvoiceStatusBadge status={inv.status} />
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono text-slate-200">
                        {formatCents(inv.total_cents)}
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono text-emerald-400">
                        {formatCents(inv.amount_paid_cents)}
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono font-bold text-amber-400">
                        {formatCents(inv.balance_due_cents)}
                      </td>
                      <td className="py-2.5 px-4 text-right space-x-1.5 whitespace-nowrap">
                        <button
                          type="button"
                          onClick={() =>
                            setAttachmentTarget({
                              entityType: "INVOICE",
                              entityId: inv.id,
                            })
                          }
                          className="inline-flex items-center gap-1 px-2 py-1 rounded bg-slate-800 text-slate-200 hover:bg-slate-700 text-[11px] font-medium cursor-pointer"
                          title="Manage Invoice Attachments"
                        >
                          <Paperclip className="w-3 h-3 text-amber-400" />
                          Attach
                        </button>
                        <button
                          type="button"
                          onClick={() => handlePrintInvoice(inv)}
                          className="inline-flex items-center gap-1 px-2 py-1 rounded bg-slate-800 text-slate-200 hover:bg-slate-700 text-[11px] font-medium cursor-pointer"
                        >
                          <Printer className="w-3 h-3 text-sky-400" />
                          Print
                        </button>
                        {inv.balance_due_cents > 0 && (
                          <button
                            onClick={() => {
                              setPmtCustomerId(inv.customer_id);
                              setSubTab("PAYMENTS");
                            }}
                            className="px-2 py-1 rounded bg-emerald-500/15 text-emerald-300 hover:bg-emerald-500/25 text-[11px] font-semibold cursor-pointer"
                          >
                            Receive Pmt
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
        );
      })()}

      {/* TAB 3: RECEIVE PAYMENTS */}
      {subTab === "PAYMENTS" && (
        <div className="space-y-6">
          <form
            onSubmit={handleReceivePayment}
            className="bg-slate-900/90 border border-slate-800 rounded-xl p-6 space-y-5"
          >
            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-4">
              <div>
                <h2 className="text-base font-bold text-white">
                  Receive Customer Payment (QuickBooks Workflow)
                </h2>
                <p className="text-xs text-slate-400">
                  Defaults to depositing into 1200 · Undeposited Funds so
                  multiple checks can be grouped in Make Deposits
                </p>
              </div>
              <CreditCard className="w-6 h-6 text-emerald-400" />
            </div>

            <div className="grid grid-cols-1 md:grid-cols-5 gap-4">
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Received From (Customer:Job)
                </label>
                <ThemedSelect
                  value={pmtCustomerId}
                  onChange={(val) => setPmtCustomerId(val)}
                  options={customers.map((c) => ({
                    value: c.id,
                    label: c.name,
                    sublabel: `Open: ${formatCents(
                      customerOpenBalances[c.id] ?? 0
                    )}`,
                  }))}
                />
              </div>

              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Payment Date
                </label>
                <input
                  type="date"
                  value={pmtDate}
                  onChange={(e) => setPmtDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>

              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Payment Method
                </label>
                <ThemedSelect
                  value={pmtMethod}
                  onChange={(val) => setPmtMethod(val)}
                  options={[
                    { value: "CHECK", label: "Check" },
                    { value: "ACH", label: "ACH / EFT" },
                    { value: "WIRE", label: "Wire Transfer" },
                    { value: "CREDIT_CARD", label: "Credit Card" },
                    { value: "CASH", label: "Cash" },
                  ]}
                />
              </div>

              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Check / Ref #
                </label>
                <input
                  type="text"
                  value={pmtRef}
                  onChange={(e) => setPmtRef(e.target.value)}
                  placeholder="e.g. CHK-4098"
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-100"
                />
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Deposit To Account (1200 · Undeposited Funds or Bank)
                </label>
                <AccountSelect
                  value={pmtDepositToId}
                  onChange={(val) => setPmtDepositToId(val)}
                  accounts={accounts.filter(
                    (a) =>
                      a.account.account_subtype === "Bank" ||
                      a.account.code === "1200" ||
                      a.account.name.toLowerCase().includes("undeposited")
                  )}
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Payment Memo
                </label>
                <input
                  type="text"
                  value={pmtMemo}
                  onChange={(e) => setPmtMemo(e.target.value)}
                  placeholder="Optional payment memo..."
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
            </div>

            {/* Open Invoices Table for Allocation */}
            <div className="rounded-xl border border-slate-800 overflow-hidden">
              <div className="px-4 py-2.5 bg-slate-950 border-b border-slate-800 text-xs font-bold uppercase tracking-wider text-slate-300">
                Open Invoices for Selected Customer (
                {openInvoicesForPaymentCustomer.length})
              </div>
              <table className="w-full text-xs text-left">
                <thead className="bg-slate-950/50 text-slate-400 uppercase text-[10px] border-b border-slate-800">
                  <tr>
                    <th className="py-2 px-4">Invoice #</th>
                    <th className="py-2 px-4">Invoice Date</th>
                    <th className="py-2 px-4">Due Date</th>
                    <th className="py-2 px-4 text-right">Original Amount</th>
                    <th className="py-2 px-4 text-right">Open Balance</th>
                    <th className="py-2 px-4 w-40 text-right">
                      Payment Applied ($)
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {openInvoicesForPaymentCustomer.length === 0 ? (
                    <tr>
                      <td
                        colSpan={6}
                        className="py-5 text-center text-slate-500"
                      >
                        This customer has no unpaid open invoices.
                      </td>
                    </tr>
                  ) : (
                    openInvoicesForPaymentCustomer.map((inv) => (
                      <tr key={inv.id} className="hover:bg-slate-800/30">
                        <td className="py-2 px-4 font-mono font-bold text-emerald-400">
                          {inv.invoice_number}
                        </td>
                        <td className="py-2 px-4 font-mono text-slate-300">
                          {inv.invoice_date}
                        </td>
                        <td className="py-2 px-4 font-mono text-slate-300">
                          {inv.due_date}
                        </td>
                        <td className="py-2 px-4 text-right font-mono text-slate-300">
                          {formatCents(inv.total_cents)}
                        </td>
                        <td className="py-2 px-4 text-right font-mono font-bold text-amber-400">
                          {formatCents(inv.balance_due_cents)}
                        </td>
                        <td className="py-2 px-4">
                          <input
                            type="text"
                            value={pmtAllocations[inv.id] ?? "0.00"}
                            onChange={(e) =>
                              setPmtAllocations((prev) => ({
                                ...prev,
                                [inv.id]: e.target.value,
                              }))
                            }
                            className="w-full px-2.5 py-1 rounded bg-slate-950 border border-slate-700 text-right font-mono text-xs text-emerald-400"
                          />
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>

            <div className="flex justify-end">
              <button
                type="submit"
                disabled={openInvoicesForPaymentCustomer.length === 0}
                className="px-5 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-40 text-xs font-bold text-slate-950 shadow cursor-pointer"
              >
                Save &amp; Apply Customer Payment
              </button>
            </div>
          </form>
        </div>
      )}

      {/* TAB 4: MAKE DEPOSITS (UNDEPOSITED FUNDS BATCHING) */}
      {subTab === "DEPOSITS" && (
        <div className="space-y-6">
          <form
            onSubmit={handleMakeDeposit}
            className="bg-slate-900/90 border border-slate-800 rounded-xl p-6 space-y-5"
          >
            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-4">
              <div>
                <h2 className="text-base font-bold text-white">
                  Make Deposits — Payments to Deposit (1200 · Undeposited Funds)
                </h2>
                <p className="text-xs text-slate-400">
                  Group customer checks and payments sitting in Undeposited
                  Funds into a single combined bank deposit slip
                </p>
              </div>
              {undepositedFundsAccount && (
                <button
                  type="button"
                  onClick={() =>
                    onOpenRegister(undepositedFundsAccount.account.id)
                  }
                  className="text-xs font-mono text-emerald-400 hover:underline"
                >
                  Open 1200 · Undeposited Funds Register →
                </button>
              )}
            </div>

            <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Deposit To Bank Account
                </label>
                <AccountSelect
                  value={depBankAccountId}
                  onChange={(val) => setDepBankAccountId(val)}
                  accounts={accounts.filter(
                    (a) => a.account.account_subtype === "Bank"
                  )}
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Deposit Date
                </label>
                <input
                  type="date"
                  value={depDate}
                  onChange={(e) => setDepDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Bank / Merchant Fee ($)
                </label>
                <input
                  type="text"
                  value={depFeeStr}
                  onChange={(e) => setDepFeeStr(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                />
              </div>
            </div>

            <div className="rounded-xl border border-slate-800 overflow-hidden">
              <div className="px-4 py-2.5 bg-slate-950 border-b border-slate-800 text-xs font-bold uppercase tracking-wider text-slate-300">
                Payments Currently Sitting in 1200 · Undeposited Funds (
                {undepositedPayments.length})
              </div>
              <table className="w-full text-xs text-left">
                <thead className="bg-slate-950/50 text-slate-400 uppercase text-[10px] border-b border-slate-800">
                  <tr>
                    <th className="py-2 px-4 w-10">✓</th>
                    <th className="py-2 px-4">Payment #</th>
                    <th className="py-2 px-4">Date</th>
                    <th className="py-2 px-4">Customer</th>
                    <th className="py-2 px-4">Method / Ref</th>
                    <th className="py-2 px-4 text-right">Amount</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {undepositedPayments.length === 0 ? (
                    <tr>
                      <td
                        colSpan={6}
                        className="py-5 text-center text-slate-500"
                      >
                        All customer payments have been deposited!
                      </td>
                    </tr>
                  ) : (
                    undepositedPayments.map((p) => {
                      const checked = depSelectedPaymentIds.includes(p.id);
                      return (
                        <tr key={p.id} className="hover:bg-slate-800/30">
                          <td className="py-2 px-4">
                            <input
                              type="checkbox"
                              checked={checked}
                              onChange={(e) =>
                                setDepSelectedPaymentIds((prev) =>
                                  e.target.checked
                                    ? [...prev, p.id]
                                    : prev.filter((id) => id !== p.id)
                                )
                              }
                            />
                          </td>
                          <td className="py-2 px-4 font-mono font-bold text-emerald-400">
                            {p.payment_number}
                          </td>
                          <td className="py-2 px-4 font-mono text-slate-300">
                            {p.payment_date}
                          </td>
                          <td className="py-2 px-4 font-medium text-white">
                            {p.customer_name}
                          </td>
                          <td className="py-2 px-4 text-slate-300">
                            {p.payment_method} · {p.reference_number}
                          </td>
                          <td className="py-2 px-4 text-right font-mono font-bold text-amber-400">
                            {formatCents(p.total_amount_cents)}
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>

            <div className="flex justify-end">
              <button
                type="submit"
                disabled={depSelectedPaymentIds.length === 0}
                className="px-5 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-40 text-xs font-bold text-slate-950 shadow cursor-pointer"
              >
                Record Batch Bank Deposit ({depSelectedPaymentIds.length}{" "}
                Payments)
              </button>
            </div>
          </form>

          {/* Historical Bank Deposits */}
          <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
            <div className="px-5 py-3 bg-slate-950 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
              <span className="text-xs font-bold uppercase tracking-wider text-slate-300">
                Recorded Bank Deposits ({filteredDeposits.length})
              </span>
              <div className="relative w-72">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={depositSearch}
                  onChange={(e) => setDepositSearch(e.target.value)}
                  placeholder="Search deposit #, bank account, memo..."
                  className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-900 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                />
                {depositSearch && (
                  <button
                    type="button"
                    onClick={() => setDepositSearch("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                  >
                    <X className="w-3 h-3" />
                  </button>
                )}
              </div>
            </div>
            <table className="w-full text-xs text-left">
              <thead className="bg-slate-950/60 text-slate-400 uppercase text-[10px] border-b border-slate-800">
                <tr>
                  <th className="py-2 px-4">Deposit #</th>
                  <th className="py-2 px-4">Date</th>
                  <th className="py-2 px-4">Bank Account</th>
                  <th className="py-2 px-4">Memo</th>
                  <th className="py-2 px-4 text-right">Gross</th>
                  <th className="py-2 px-4 text-right">Fee</th>
                  <th className="py-2 px-4 text-right">Net Deposited</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {filteredDeposits.map((d) => (
                  <tr key={d.id} className="hover:bg-slate-800/40">
                    <td className="py-2 px-4 font-mono font-bold text-emerald-400">
                      {d.deposit_number}
                    </td>
                    <td className="py-2 px-4 font-mono text-slate-300">
                      {d.deposit_date}
                    </td>
                    <td className="py-2 px-4 text-slate-200">
                      {d.bank_account_name}
                    </td>
                    <td className="py-2 px-4 text-slate-400">{d.memo}</td>
                    <td className="py-2 px-4 text-right font-mono text-slate-300">
                      {formatCents(d.gross_deposit_cents)}
                    </td>
                    <td className="py-2 px-4 text-right font-mono text-rose-400">
                      {formatCents(d.fee_cents, true)}
                    </td>
                    <td className="py-2 px-4 text-right font-mono font-bold text-emerald-400">
                      {formatCents(d.net_deposit_cents)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* TAB: ESTIMATES (NON-POSTING QUOTES -> 1-CLICK INVOICE CONVERSION) */}
      {subTab === "ESTIMATES" && (
        <div className="space-y-6">
          <form
            onSubmit={handleCreateEstimate}
            className="bg-slate-900/90 border border-slate-800 rounded-xl p-6 space-y-4"
          >
            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-3">
              <div>
                <h2 className="text-base font-bold text-white">
                  Create Estimate / Proposal (Non-Posting Quote)
                </h2>
                <p className="text-xs text-slate-400">
                  Quotes do not affect the General Ledger until converted into an
                  Invoice with one click
                </p>
              </div>
              <span className="px-2.5 py-1 rounded bg-indigo-500/15 border border-indigo-500/30 text-indigo-300 text-xs font-mono font-semibold">
                NON-POSTING QUOTE
              </span>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Customer:Job
                </label>
                <ThemedSelect
                  value={estCustomerId}
                  onChange={setEstCustomerId}
                  options={customers.map((c) => ({
                    value: c.id,
                    label: c.name,
                  }))}
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Estimate Date
                </label>
                <input
                  type="date"
                  value={estDate}
                  onChange={(e) => setEstDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Expiration Date
                </label>
                <input
                  type="date"
                  value={estExpDate}
                  onChange={(e) => setEstExpDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-6 gap-3">
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Item / Service
                </label>
                <ThemedSelect
                  value={estItemId}
                  onChange={(val) => {
                    setEstItemId(val);
                    const found = items.find((i) => i.id === val);
                    if (found) {
                      setEstDesc(found.description);
                      setEstRateStr((found.sales_price_cents / 100).toFixed(2));
                    }
                  }}
                  options={items.map((it) => ({
                    value: it.id,
                    label: it.name,
                  }))}
                />
              </div>
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Proposal Line Description
                </label>
                <input
                  type="text"
                  value={estDesc}
                  onChange={(e) => setEstDesc(e.target.value)}
                  placeholder="Scope of work or deliverables..."
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">Qty</label>
                <input
                  type="number"
                  step="0.25"
                  value={estQtyStr}
                  onChange={(e) => setEstQtyStr(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Rate ($)
                </label>
                <input
                  type="text"
                  value={estRateStr}
                  onChange={(e) => setEstRateStr(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="w-56">
                <ThemedSelect
                  value={estClassName}
                  onChange={setEstClassName}
                  options={[
                    { value: "", label: "No Class" },
                    ...classes.map((c) => ({ value: c.name, label: c.name })),
                  ]}
                />
              </div>
              <input
                type="text"
                value={estMemo}
                onChange={(e) => setEstMemo(e.target.value)}
                placeholder="Estimate Memo / Proposal Title..."
                className="flex-1 px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
              <button
                type="submit"
                className="px-5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-xs font-bold text-slate-950 cursor-pointer"
              >
                Save Estimate
              </button>
            </div>
          </form>

          <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
            <div className="px-5 py-3 bg-slate-950 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
              <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Customer Estimates &amp; Quotes ({filteredEstimates.length})
              </span>
              <div className="relative w-72">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={estimateSearch}
                  onChange={(e) => setEstimateSearch(e.target.value)}
                  placeholder="Search estimate #, customer, memo..."
                  className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-900 border border-slate-800 text-xs text-slate-200"
                />
              </div>
            </div>
            <table className="w-full text-xs text-left">
              <thead className="bg-slate-950/60 text-slate-400 uppercase text-[10px] border-b border-slate-800">
                <tr>
                  <th className="py-2.5 px-4">Estimate #</th>
                  <th className="py-2.5 px-4">Customer:Job</th>
                  <th className="py-2.5 px-4">Date</th>
                  <th className="py-2.5 px-4">Expires</th>
                  <th className="py-2.5 px-4">Memo / Scope</th>
                  <th className="py-2.5 px-4">Status</th>
                  <th className="py-2.5 px-4 text-right">Quoted Total</th>
                  <th className="py-2.5 px-4 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {filteredEstimates.map((est) => (
                  <tr key={est.id} className="hover:bg-slate-800/40">
                    <td className="py-2.5 px-4 font-mono font-bold text-indigo-400">
                      {est.estimate_number}
                    </td>
                    <td className="py-2.5 px-4 font-medium text-white">
                      {est.customer_name}
                    </td>
                    <td className="py-2.5 px-4 font-mono text-slate-300">
                      {est.estimate_date}
                    </td>
                    <td className="py-2.5 px-4 font-mono text-slate-400">
                      {est.expiration_date}
                    </td>
                    <td className="py-2.5 px-4 text-slate-300">{est.memo}</td>
                    <td className="py-2.5 px-4">
                      <span
                        className={`px-2 py-0.5 rounded text-[10px] font-mono uppercase ${
                          est.status === "CONVERTED"
                            ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                            : "bg-indigo-500/15 text-indigo-300 border border-indigo-500/30"
                        }`}
                      >
                        {est.status}
                        {est.converted_invoice_number
                          ? ` → ${est.converted_invoice_number}`
                          : ""}
                      </span>
                    </td>
                    <td className="py-2.5 px-4 text-right font-mono font-bold text-slate-100">
                      {formatCents(est.total_cents)}
                    </td>
                    <td className="py-2.5 px-4 text-right space-x-1.5 whitespace-nowrap">
                      <button
                        type="button"
                        onClick={() =>
                          setPrintDoc({
                            kind: "VOUCHER",
                            docTypeTitle: "ESTIMATE",
                            docNumber: est.estimate_number,
                            docDate: est.estimate_date,
                            dueOrExpDate: est.expiration_date,
                            dueOrExpLabel: "EXPIRATION DATE",
                            termsOrMethod: "Proposal / Quote",
                            termsOrMethodLabel: "QUOTE TYPE",
                            partyLabel: "PREPARED FOR",
                            partyName: est.customer_name,
                            statusBadge: est.status,
                            memo: est.memo,
                            customerMessage: est.customer_message,
                            subtotalCents: est.subtotal_cents,
                            taxCents: est.tax_cents,
                            totalCents: est.total_cents,
                            lines: est.lines.map((l) => ({
                              item: l.item_name,
                              description: l.description,
                              qty: (l.quantity_hundredths / 100).toFixed(2),
                              rateCents: l.unit_price_cents,
                              amountCents: l.amount_cents,
                            })),
                          })
                        }
                        className="inline-flex items-center gap-1 px-2 py-1 rounded bg-slate-800 text-slate-200 hover:bg-slate-700 text-[11px] cursor-pointer"
                      >
                        <Printer className="w-3 h-3 text-sky-400" />
                        Print
                      </button>
                      {est.status !== "CONVERTED" && (
                        <>
                          <button
                            type="button"
                            onClick={() =>
                              handleConvertEstimateProgress(est.id, 25)
                            }
                            className="inline-flex items-center gap-1 px-2 py-1 rounded bg-amber-500/20 hover:bg-amber-500/30 text-amber-300 border border-amber-500/30 font-semibold text-[11px] cursor-pointer"
                            title="Progress Invoice 25% of this Estimate"
                          >
                            Bill 25%
                          </button>
                          <button
                            type="button"
                            onClick={() =>
                              handleConvertEstimateProgress(est.id, 50)
                            }
                            className="inline-flex items-center gap-1 px-2 py-1 rounded bg-sky-500/20 hover:bg-sky-500/30 text-sky-300 border border-sky-500/30 font-semibold text-[11px] cursor-pointer"
                            title="Progress Invoice 50% of this Estimate"
                          >
                            Bill 50%
                          </button>
                          <button
                            type="button"
                            onClick={() => handleConvertEstimate(est.id)}
                            className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-[11px] cursor-pointer"
                          >
                            <FileCheck2 className="w-3 h-3" />
                            Convert 100%
                          </button>
                        </>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* TAB: SALES ORDERS & BACKORDERS */}
      {subTab === "SALES_ORDERS" && (
        <div className="space-y-6">
          <form
            onSubmit={handleCreateSalesOrder}
            className="bg-slate-900/90 border border-slate-800 rounded-xl p-6 space-y-4"
          >
            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-3">
              <div>
                <h2 className="text-base font-bold text-white">
                  Create Sales Order (Inventory Commitment &amp; Backorder Tracking)
                </h2>
                <p className="text-xs text-slate-400">
                  Tracks customer product orders before fulfillment. Fulfill
                  partially (50% backorder) or 100% directly into an Invoice.
                </p>
              </div>
              <span className="px-2.5 py-1 rounded bg-sky-500/15 border border-sky-500/30 text-sky-300 text-xs font-mono font-semibold">
                NON-POSTING COMMITMENT → INVOICE
              </span>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Customer:Job
                </label>
                <ThemedSelect
                  value={soCustomerId}
                  onChange={setSoCustomerId}
                  options={customers.map((c) => ({
                    value: c.id,
                    label: c.name,
                  }))}
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Order Date
                </label>
                <input
                  type="date"
                  value={soDate}
                  onChange={(e) => setSoDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Expected Ship Date
                </label>
                <input
                  type="date"
                  value={soShipDate}
                  onChange={(e) => setSoShipDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-6 gap-3">
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Item / SKU
                </label>
                <ThemedSelect
                  value={soItemId}
                  onChange={(val) => {
                    setSoItemId(val);
                    const found = items.find((i) => i.id === val);
                    if (found) {
                      setSoDesc(found.description);
                      setSoRateStr((found.sales_price_cents / 100).toFixed(2));
                    }
                  }}
                  options={items.map((it) => ({
                    value: it.id,
                    label: it.name,
                  }))}
                />
              </div>
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Line Description
                </label>
                <input
                  type="text"
                  value={soDesc}
                  onChange={(e) => setSoDesc(e.target.value)}
                  placeholder="Committed product or assembly..."
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">Qty</label>
                <input
                  type="number"
                  step="1"
                  value={soQtyStr}
                  onChange={(e) => setSoQtyStr(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Unit Price ($)
                </label>
                <input
                  type="text"
                  value={soRateStr}
                  onChange={(e) => setSoRateStr(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="w-56">
                <ThemedSelect
                  value={soClassName}
                  onChange={setSoClassName}
                  options={[
                    { value: "", label: "No Class" },
                    ...classes.map((c) => ({ value: c.name, label: c.name })),
                  ]}
                />
              </div>
              <input
                type="text"
                value={soMemo}
                onChange={(e) => setSoMemo(e.target.value)}
                placeholder="Customer P.O. # or Shipping Instructions..."
                className="flex-1 px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
              <button
                type="submit"
                className="px-5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-xs font-bold text-slate-950 cursor-pointer"
              >
                Save Sales Order
              </button>
            </div>
          </form>

          <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
            <div className="px-5 py-3 bg-slate-950 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
              <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Sales Orders &amp; Backorders ({filteredSalesOrders.length})
              </span>
              <div className="relative w-72">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={salesOrderSearch}
                  onChange={(e) => setSalesOrderSearch(e.target.value)}
                  placeholder="Search SO #, customer, status, memo..."
                  className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-900 border border-slate-800 text-xs text-slate-200"
                />
              </div>
            </div>
            <table className="w-full text-xs text-left">
              <thead className="bg-slate-950/60 text-slate-400 uppercase text-[10px] border-b border-slate-800">
                <tr>
                  <th className="py-2.5 px-4">S.O. #</th>
                  <th className="py-2.5 px-4">Customer:Job</th>
                  <th className="py-2.5 px-4">Order Date</th>
                  <th className="py-2.5 px-4">Ship Date</th>
                  <th className="py-2.5 px-4">Fulfillment Progress</th>
                  <th className="py-2.5 px-4">Status</th>
                  <th className="py-2.5 px-4 text-right">Order Total</th>
                  <th className="py-2.5 px-4 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {filteredSalesOrders.map((so) => {
                  const totalQty = so.lines.reduce(
                    (s, l) => s + l.quantity_ordered_hundredths,
                    0
                  );
                  const fulfilledQty = so.lines.reduce(
                    (s, l) => s + l.quantity_fulfilled_hundredths,
                    0
                  );
                  return (
                    <tr key={so.id} className="hover:bg-slate-800/40">
                      <td className="py-2.5 px-4 font-mono font-bold text-sky-400">
                        {so.so_number}
                      </td>
                      <td className="py-2.5 px-4 font-medium text-white">
                        {so.customer_name}
                      </td>
                      <td className="py-2.5 px-4 font-mono text-slate-300">
                        {so.so_date}
                      </td>
                      <td className="py-2.5 px-4 font-mono text-slate-400">
                        {so.ship_date}
                      </td>
                      <td className="py-2.5 px-4 font-mono text-slate-200">
                        {(fulfilledQty / 100).toFixed(0)} /{" "}
                        {(totalQty / 100).toFixed(0)} units
                      </td>
                      <td className="py-2.5 px-4">
                        <span
                          className={`px-2 py-0.5 rounded text-[10px] font-mono uppercase ${
                            so.status === "FULFILLED"
                              ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                              : so.status === "PARTIAL"
                              ? "bg-amber-500/15 text-amber-300 border border-amber-500/30"
                              : "bg-sky-500/15 text-sky-300 border border-sky-500/30"
                          }`}
                        >
                          {so.status}
                        </span>
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono font-bold text-slate-100">
                        {formatCents(so.total_cents)}
                      </td>
                      <td className="py-2.5 px-4 text-right space-x-1.5 whitespace-nowrap">
                        {so.status !== "FULFILLED" && (
                          <>
                            <button
                              type="button"
                              onClick={() => handleFulfillSalesOrder(so, 0.5)}
                              className="inline-flex items-center gap-1 px-2 py-1 rounded bg-amber-500/20 hover:bg-amber-500/30 text-amber-300 border border-amber-500/30 font-semibold text-[11px] cursor-pointer"
                            >
                              Fulfill 50%
                            </button>
                            <button
                              type="button"
                              onClick={() => handleFulfillSalesOrder(so, 1.0)}
                              className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-[11px] cursor-pointer"
                            >
                              Fulfill Remaining → Invoice
                            </button>
                          </>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* TAB: SALES RECEIPTS (POINT OF SALE IMMEDIATE RECEIPT) */}
      {subTab === "SALES_RECEIPTS" && (
        <div className="space-y-6">
          <form
            onSubmit={handleCreateSalesReceipt}
            className="bg-slate-900/90 border border-slate-800 rounded-xl p-6 space-y-4"
          >
            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-3">
              <div>
                <h2 className="text-base font-bold text-white">
                  Enter Sales Receipt (Immediate Point-of-Sale Payment)
                </h2>
                <p className="text-xs text-slate-400">
                  Records revenue and deposits payment directly into 1200 ·
                  Undeposited Funds without routing through A/R
                </p>
              </div>
              <span className="px-2.5 py-1 rounded bg-emerald-500/15 border border-emerald-500/30 text-emerald-300 text-xs font-mono font-semibold">
                DEBITS 1200 · UNDEPOSITED FUNDS
              </span>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Customer:Job
                </label>
                <ThemedSelect
                  value={srCustomerId}
                  onChange={setSrCustomerId}
                  options={customers.map((c) => ({
                    value: c.id,
                    label: c.name,
                  }))}
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Sale Date
                </label>
                <input
                  type="date"
                  value={srDate}
                  onChange={(e) => setSrDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Payment Method
                </label>
                <ThemedSelect
                  value={srMethod}
                  onChange={setSrMethod}
                  options={[
                    { value: "CREDIT_CARD", label: "Credit Card / Stripe" },
                    { value: "CHECK", label: "Check" },
                    { value: "ACH", label: "ACH / Wire" },
                    { value: "CASH", label: "Cash" },
                  ]}
                />
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-6 gap-3">
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Item / Service
                </label>
                <ThemedSelect
                  value={srItemId}
                  onChange={(val) => {
                    setSrItemId(val);
                    const found = items.find((i) => i.id === val);
                    if (found) {
                      setSrDesc(found.description);
                      setSrRateStr((found.sales_price_cents / 100).toFixed(2));
                    }
                  }}
                  options={items.map((it) => ({
                    value: it.id,
                    label: it.name,
                  }))}
                />
              </div>
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Description
                </label>
                <input
                  type="text"
                  value={srDesc}
                  onChange={(e) => setSrDesc(e.target.value)}
                  placeholder="Point-of-sale service or product..."
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">Qty</label>
                <input
                  type="number"
                  step="0.25"
                  value={srQtyStr}
                  onChange={(e) => setSrQtyStr(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Rate ($)
                </label>
                <input
                  type="text"
                  value={srRateStr}
                  onChange={(e) => setSrRateStr(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3">
              <input
                type="text"
                value={srRef}
                onChange={(e) => setSrRef(e.target.value)}
                placeholder="Check / Auth Ref #..."
                className="w-44 px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-100"
              />
              <div className="w-48">
                <ThemedSelect
                  value={srClassName}
                  onChange={setSrClassName}
                  options={[
                    { value: "", label: "No Class" },
                    ...classes.map((c) => ({ value: c.name, label: c.name })),
                  ]}
                />
              </div>
              <input
                type="text"
                value={srMemo}
                onChange={(e) => setSrMemo(e.target.value)}
                placeholder="Sales Receipt Memo..."
                className="flex-1 px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
              <button
                type="submit"
                className="px-5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-xs font-bold text-slate-950 cursor-pointer"
              >
                Save Sales Receipt
              </button>
            </div>
          </form>

          <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
            <div className="px-5 py-3 bg-slate-950 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
              <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Sales Receipts ({filteredSalesReceipts.length})
              </span>
              <div className="relative w-72">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={receiptSearch}
                  onChange={(e) => setReceiptSearch(e.target.value)}
                  placeholder="Search receipt #, customer, method, memo..."
                  className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-900 border border-slate-800 text-xs text-slate-200"
                />
              </div>
            </div>
            <table className="w-full text-xs text-left">
              <thead className="bg-slate-950/60 text-slate-400 uppercase text-[10px] border-b border-slate-800">
                <tr>
                  <th className="py-2.5 px-4">Receipt #</th>
                  <th className="py-2.5 px-4">Date</th>
                  <th className="py-2.5 px-4">Customer</th>
                  <th className="py-2.5 px-4">Method / Ref</th>
                  <th className="py-2.5 px-4">Deposited To</th>
                  <th className="py-2.5 px-4">Memo</th>
                  <th className="py-2.5 px-4 text-right">Total</th>
                  <th className="py-2.5 px-4 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {filteredSalesReceipts.map((sr) => (
                  <tr key={sr.id} className="hover:bg-slate-800/40">
                    <td className="py-2.5 px-4 font-mono font-bold text-emerald-400">
                      {sr.receipt_number}
                    </td>
                    <td className="py-2.5 px-4 font-mono text-slate-300">
                      {sr.receipt_date}
                    </td>
                    <td className="py-2.5 px-4 font-medium text-white">
                      {sr.customer_name}
                    </td>
                    <td className="py-2.5 px-4 text-slate-300">
                      {sr.payment_method} · {sr.reference_number}
                    </td>
                    <td className="py-2.5 px-4 text-slate-400">
                      {sr.deposit_to_account_name}
                    </td>
                    <td className="py-2.5 px-4 text-slate-300">{sr.memo}</td>
                    <td className="py-2.5 px-4 text-right font-mono font-bold text-emerald-400">
                      {formatCents(sr.total_cents)}
                    </td>
                    <td className="py-2.5 px-4 text-right space-x-1.5">
                      <button
                        type="button"
                        onClick={() =>
                          setPrintDoc({
                            kind: "VOUCHER",
                            docTypeTitle: "SALES RECEIPT",
                            docNumber: sr.receipt_number,
                            docDate: sr.receipt_date,
                            dueOrExpDate: sr.receipt_date,
                            dueOrExpLabel: "PAID DATE",
                            termsOrMethod: `${sr.payment_method} (${sr.reference_number})`,
                            termsOrMethodLabel: "PAYMENT METHOD",
                            partyLabel: "SOLD TO",
                            partyName: sr.customer_name,
                            statusBadge: "PAID IN FULL",
                            memo: sr.memo,
                            subtotalCents: sr.subtotal_cents,
                            taxCents: sr.tax_cents,
                            totalCents: sr.total_cents,
                            paidOrAppliedCents: sr.total_cents,
                            balanceDueCents: 0,
                            lines: sr.lines.map((l) => ({
                              item: l.item_name,
                              description: l.description,
                              qty: (l.quantity_hundredths / 100).toFixed(2),
                              rateCents: l.unit_price_cents,
                              amountCents: l.amount_cents,
                            })),
                          })
                        }
                        className="inline-flex items-center gap-1 px-2 py-1 rounded bg-slate-800 text-slate-200 hover:bg-slate-700 text-[11px] cursor-pointer"
                      >
                        <Printer className="w-3 h-3 text-sky-400" />
                        Print
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          onInspectJournalEntry(sr.journal_entry_id)
                        }
                        className="px-2 py-1 rounded bg-slate-800 text-sky-400 hover:bg-slate-700 text-[11px] cursor-pointer"
                      >
                        GL
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* TAB: CREDIT MEMOS (CUSTOMER REFUNDS / CREDITS AGAINST OPEN INVOICES) */}
      {subTab === "CREDIT_MEMOS" && (
        <div className="space-y-6">
          <form
            onSubmit={handleCreateCreditMemo}
            className="bg-slate-900/90 border border-slate-800 rounded-xl p-6 space-y-4"
          >
            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-3">
              <div>
                <h2 className="text-base font-bold text-white">
                  Create Credit Memo / Refund Credit
                </h2>
                <p className="text-xs text-slate-400">
                  Debits Revenue and Credits 1100 · Accounts Receivable; can be
                  applied directly to reduce an open Customer Invoice
                </p>
              </div>
              <span className="px-2.5 py-1 rounded bg-amber-500/15 border border-amber-500/30 text-amber-300 text-xs font-mono font-semibold">
                CREDITS 1100 · A/R
              </span>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Customer:Job
                </label>
                <ThemedSelect
                  value={cmCustomerId}
                  onChange={setCmCustomerId}
                  options={customers.map((c) => ({
                    value: c.id,
                    label: c.name,
                  }))}
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Credit Date
                </label>
                <input
                  type="date"
                  value={cmDate}
                  onChange={(e) => setCmDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Apply Immediately to Invoice (Optional)
                </label>
                <ThemedSelect
                  value={cmApplyInvoiceId}
                  onChange={setCmApplyInvoiceId}
                  options={[
                    { value: "", label: "Keep as Open Credit" },
                    ...invoices
                      .filter(
                        (i) =>
                          i.customer_id === cmCustomerId &&
                          i.balance_due_cents > 0
                      )
                      .map((i) => ({
                        value: i.id,
                        label: `${i.invoice_number} (Bal: ${formatCents(
                          i.balance_due_cents
                        )})`,
                      })),
                  ]}
                />
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Item / Service
                </label>
                <ThemedSelect
                  value={cmItemId}
                  onChange={setCmItemId}
                  options={items.map((it) => ({
                    value: it.id,
                    label: it.name,
                  }))}
                />
              </div>
              <div className="md:col-span-2">
                <label className="block text-xs text-slate-400 mb-1">
                  Reason / Credit Line Description
                </label>
                <input
                  type="text"
                  value={cmDesc}
                  onChange={(e) => setCmDesc(e.target.value)}
                  placeholder="SLA credit, return, or billing adjustment..."
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Credit Amount ($)
                </label>
                <input
                  type="text"
                  value={cmAmountStr}
                  onChange={(e) => setCmAmountStr(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-right text-amber-300"
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="w-48">
                <ThemedSelect
                  value={cmClassName}
                  onChange={setCmClassName}
                  options={[
                    { value: "", label: "No Class" },
                    ...classes.map((c) => ({ value: c.name, label: c.name })),
                  ]}
                />
              </div>
              <input
                type="text"
                value={cmMemo}
                onChange={(e) => setCmMemo(e.target.value)}
                placeholder="Credit Memo internal note..."
                className="flex-1 px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
              <button
                type="submit"
                className="px-5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-xs font-bold text-slate-950 cursor-pointer"
              >
                Save Credit Memo
              </button>
            </div>
          </form>

          <div className="bg-slate-900/90 border border-slate-800 rounded-xl overflow-hidden">
            <div className="px-5 py-3 bg-slate-950 border-b border-slate-800 flex flex-wrap items-center justify-between gap-3">
              <span className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Customer Credit Memos ({filteredCreditMemos.length})
              </span>
              <div className="relative w-72">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={creditMemoSearch}
                  onChange={(e) => setCreditMemoSearch(e.target.value)}
                  placeholder="Search credit memo #, customer, memo..."
                  className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-900 border border-slate-800 text-xs text-slate-200"
                />
              </div>
            </div>
            <table className="w-full text-xs text-left">
              <thead className="bg-slate-950/60 text-slate-400 uppercase text-[10px] border-b border-slate-800">
                <tr>
                  <th className="py-2.5 px-4">Credit #</th>
                  <th className="py-2.5 px-4">Date</th>
                  <th className="py-2.5 px-4">Customer</th>
                  <th className="py-2.5 px-4">Memo</th>
                  <th className="py-2.5 px-4">Status</th>
                  <th className="py-2.5 px-4 text-right">Total Credit</th>
                  <th className="py-2.5 px-4 text-right">Remaining</th>
                  <th className="py-2.5 px-4 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {filteredCreditMemos.map((cm) => {
                  const openCustInv = invoices.find(
                    (i) =>
                      i.customer_id === cm.customer_id &&
                      i.balance_due_cents > 0
                  );
                  return (
                    <tr key={cm.id} className="hover:bg-slate-800/40">
                      <td className="py-2.5 px-4 font-mono font-bold text-amber-400">
                        {cm.credit_memo_number}
                      </td>
                      <td className="py-2.5 px-4 font-mono text-slate-300">
                        {cm.credit_date}
                      </td>
                      <td className="py-2.5 px-4 font-medium text-white">
                        {cm.customer_name}
                      </td>
                      <td className="py-2.5 px-4 text-slate-300">{cm.memo}</td>
                      <td className="py-2.5 px-4">
                        <span
                          className={`px-2 py-0.5 rounded text-[10px] font-mono uppercase ${
                            cm.status === "APPLIED"
                              ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                              : "bg-amber-500/15 text-amber-300 border border-amber-500/30"
                          }`}
                        >
                          {cm.status}
                          {cm.applied_invoice_number
                            ? ` → ${cm.applied_invoice_number}`
                            : ""}
                        </span>
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono text-slate-200">
                        {formatCents(cm.total_cents)}
                      </td>
                      <td className="py-2.5 px-4 text-right font-mono font-bold text-amber-300">
                        {formatCents(cm.remaining_credit_cents)}
                      </td>
                      <td className="py-2.5 px-4 text-right space-x-1.5 whitespace-nowrap">
                        <button
                          type="button"
                          onClick={() =>
                            setPrintDoc({
                              kind: "VOUCHER",
                              docTypeTitle: "CREDIT MEMO",
                              docNumber: cm.credit_memo_number,
                              docDate: cm.credit_date,
                              partyLabel: "CREDIT TO",
                              partyName: cm.customer_name,
                              statusBadge: cm.status,
                              memo: cm.memo,
                              subtotalCents: cm.subtotal_cents,
                              taxCents: cm.tax_cents,
                              totalCents: cm.total_cents,
                              balanceDueCents: cm.remaining_credit_cents,
                              lines: cm.lines.map((l) => ({
                                item: l.item_name,
                                description: l.description,
                                qty: (l.quantity_hundredths / 100).toFixed(2),
                                rateCents: l.unit_price_cents,
                                amountCents: l.amount_cents,
                              })),
                            })
                          }
                          className="inline-flex items-center gap-1 px-2 py-1 rounded bg-slate-800 text-slate-200 hover:bg-slate-700 text-[11px] cursor-pointer"
                        >
                          <Printer className="w-3 h-3 text-sky-400" />
                          Print
                        </button>
                        {cm.remaining_credit_cents > 0 && openCustInv && (
                          <button
                            type="button"
                            onClick={() =>
                              handleApplyCreditMemo(cm.id, openCustInv.id)
                            }
                            className="px-2.5 py-1 rounded bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-[11px] cursor-pointer"
                          >
                            Apply to {openCustInv.invoice_number}
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </div>
      )}

      <PrintableDocumentModal
        companyName="Ledger Desktop Company"
        doc={printDoc}
        onClose={() => setPrintDoc(null)}
      />

      <CheckPrintAndFormsModal
        isOpen={!!attachmentTarget}
        onClose={() => setAttachmentTarget(null)}
        initialTab="ATTACHMENTS"
        entityType={attachmentTarget?.entityType}
        entityId={attachmentTarget?.entityId}
      />

      {/* MODAL: NEW CUSTOMER / JOB */}
      {showNewCustomerModal && (
        <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
          <form
            onSubmit={handleSaveNewCustomer}
            className="w-full max-w-md bg-slate-900 border border-slate-700 rounded-2xl p-6 space-y-4"
          >
            <h3 className="text-sm font-bold text-white">
              Add Customer or Sub-Job (Customer:Job)
            </h3>
            <div>
              <label className="block text-xs text-slate-400 mb-1">
                Customer or Job Name
              </label>
              <input
                type="text"
                required
                value={newCustName}
                onChange={(e) => setNewCustName(e.target.value)}
                placeholder="e.g. Stark Industries or Phase 2 Rollout"
                className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-white"
              />
            </div>
            <div>
              <label className="block text-xs text-slate-400 mb-1">
                Parent Customer (Optional — makes this a Sub-Job)
              </label>
              <ThemedSelect
                value={newCustParentId}
                onChange={(val) => setNewCustParentId(val)}
                options={[
                  { value: "", label: "Top-Level Customer (No Parent)" },
                  ...customers
                    .filter((c) => !c.parent_id)
                    .map((c) => ({ value: c.id, label: c.name })),
                ]}
              />
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Payment Terms
                </label>
                <ThemedSelect
                  value={newCustTerms}
                  onChange={(val) => setNewCustTerms(val)}
                  options={[
                    { value: "Due on Receipt", label: "Due on Receipt" },
                    { value: "Net 15", label: "Net 15" },
                    { value: "Net 30", label: "Net 30" },
                    { value: "Net 60", label: "Net 60" },
                  ]}
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Credit Limit ($)
                </label>
                <input
                  type="text"
                  value={newCustCreditLimit}
                  onChange={(e) => setNewCustCreditLimit(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-white"
                />
              </div>
            </div>
            <div className="flex justify-end gap-2 pt-2">
              <button
                type="button"
                onClick={() => setShowNewCustomerModal(false)}
                className="px-3 py-1.5 rounded-lg bg-slate-800 text-xs text-slate-300"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="px-4 py-1.5 rounded-lg bg-emerald-500 text-xs font-bold text-slate-950"
              >
                Save Customer
              </button>
            </div>
          </form>
        </div>
      )}

      {/* MODAL: NEW ITEM / SERVICE */}
      {showNewItemModal && (
        <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
          <form
            onSubmit={handleSaveNewItem}
            className="w-full max-w-md bg-slate-900 border border-slate-700 rounded-2xl p-6 space-y-4"
          >
            <h3 className="text-sm font-bold text-white">
              Add Item / Service to Catalog
            </h3>
            <div>
              <label className="block text-xs text-slate-400 mb-1">
                Item Name
              </label>
              <input
                type="text"
                required
                value={newItemName}
                onChange={(e) => setNewItemName(e.target.value)}
                placeholder="e.g. Cloud Security Audit"
                className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-white"
              />
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Item Type
                </label>
                <ThemedSelect
                  value={newItemType}
                  onChange={(val) => setNewItemType(val)}
                  options={[
                    { value: "SERVICE", label: "Service" },
                    { value: "NON_INVENTORY", label: "Non-Inventory Part" },
                    { value: "INVENTORY", label: "Inventory Part" },
                    { value: "OTHER_CHARGE", label: "Other Charge" },
                  ]}
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">
                  Default Rate / Price ($)
                </label>
                <input
                  type="text"
                  value={newItemPrice}
                  onChange={(e) => setNewItemPrice(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-white"
                />
              </div>
            </div>
            <div>
              <label className="block text-xs text-slate-400 mb-1">
                Default Invoice Description
              </label>
              <input
                type="text"
                value={newItemDesc}
                onChange={(e) => setNewItemDesc(e.target.value)}
                className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-white"
              />
            </div>
            <label className="flex items-center gap-2 text-xs text-slate-300">
              <input
                type="checkbox"
                checked={newItemTaxable}
                onChange={(e) => setNewItemTaxable(e.target.checked)}
              />
              Subject to Sales Tax by default
            </label>
            <div className="flex justify-end gap-2 pt-2">
              <button
                type="button"
                onClick={() => setShowNewItemModal(false)}
                className="px-3 py-1.5 rounded-lg bg-slate-800 text-xs text-slate-300"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="px-4 py-1.5 rounded-lg bg-emerald-500 text-xs font-bold text-slate-950"
              >
                Save Item
              </button>
            </div>
          </form>
        </div>
      )}

      {subTab === "REFUNDS" && (
        <CustomerRefundsPanel
          customers={customers}
          accounts={accounts}
          creditMemos={creditMemos}
          onRefreshLedger={onRefreshLedger}
          onInspectJournalEntry={onInspectJournalEntry}
        />
      )}
    </div>
  );
};

const InvoiceStatusBadge: React.FC<{ status: Invoice["status"] }> = ({
  status,
}) => {
  const styles =
    status === "Paid"
      ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
      : status === "Partial"
      ? "bg-sky-500/15 text-sky-300 border-sky-500/30"
      : status === "Open"
      ? "bg-amber-500/15 text-amber-300 border-amber-500/30"
      : "bg-slate-800 text-slate-400 border-slate-700";
  return (
    <span
      className={`px-2 py-0.5 rounded border text-[10px] font-mono uppercase ${styles}`}
    >
      {status}
    </span>
  );
};
