import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  ArrowRight,
  ArrowUpRight,
  Building2,
  CheckCircle2,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ClipboardList,
  CreditCard,
  DollarSign,
  FileCheck2,
  FileMinus,
  FilePlus2,
  FileText,
  Landmark,
  Paperclip,
  Plus,
  Printer,
  Receipt,
  Search,
  ShieldCheck,
  Trash2,
  UserPlus,
  X,
} from "lucide-react";
import {
  AccountWithBalance,
  AccountingClass,
  CatalogItem,
  CompanyMetadata,
  Customer,
  DirectDisbursement,
  NewDirectDisbursementLineInput,
  NewVendorBillLineInput,
  PurchaseOrder,
  Vendor,
  Vendor1099Report,
  VendorBill,
  VendorBillPayment,
  VendorCredit,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { amountCentsToCheckWords } from "../lib/qbShortcuts";
import { ledgerApi } from "../lib/api";
import { AccountSelect, ThemedSelect } from "./ThemedSelect";
import {
  PrintableDocPayload,
  PrintableDocumentModal,
} from "./PrintableDocumentModal";
import { ItemReceiptsPanel } from "./ItemReceiptsPanel";
import { CheckPrintAndFormsModal } from "./CheckPrintAndFormsModal";

export type ApSubTab =
  | "CENTER"
  | "PURCHASE_ORDERS"
  | "ITEM_RECEIPTS"
  | "BILLS"
  | "PAY_BILLS"
  | "VENDOR_CREDITS"
  | "CHECKS_CC";

interface Props {
  initialSubTab?: ApSubTab;
  company?: CompanyMetadata | null;
  accounts: AccountWithBalance[];
  onRefreshLedger: () => Promise<void>;
  onInspectJournalEntry: (entryId: string) => void;
  onOpenRegister: (accountId: string) => void;
  onCloseForm?: () => void;
}

export const VendorsApView: React.FC<Props> = ({
  initialSubTab = "CENTER",
  company = null,
  accounts,
  onRefreshLedger,
  onInspectJournalEntry,
  onOpenRegister,
  onCloseForm,
}) => {
  const [subTab, setSubTab] = useState<ApSubTab>(initialSubTab);
  const [vendors, setVendors] = useState<Vendor[]>([]);
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [classes, setClasses] = useState<AccountingClass[]>([]);
  const [items, setItems] = useState<CatalogItem[]>([]);
  const [purchaseOrders, setPurchaseOrders] = useState<PurchaseOrder[]>([]);
  const [bills, setBills] = useState<VendorBill[]>([]);
  const [vendorCredits, setVendorCredits] = useState<VendorCredit[]>([]);
  const [billPayments, setBillPayments] = useState<VendorBillPayment[]>([]);
  const [disbursements, setDisbursements] = useState<DirectDisbursement[]>([]);
  const [report1099, setReport1099] = useState<Vendor1099Report | null>(null);
  const [selectedVendorId, setSelectedVendorId] = useState<string>("");
  const [billStatusFilter, setBillStatusFilter] = useState<string>("ALL");
  const [vendorSearch, setVendorSearch] = useState<string>("");
  const [vendorTxSearch, setVendorTxSearch] = useState<string>("");
  const [poSearch, setPoSearch] = useState<string>("");
  const [billSearch, setBillSearch] = useState<string>("");
  const [vcSearch, setVcSearch] = useState<string>("");
  const [payBillSearch, setPayBillSearch] = useState<string>("");
  const [disbSearch, setDisbSearch] = useState<string>("");
  const [error, setError] = useState<string | null>(null);
  const [banner, setBanner] = useState<string | null>(null);
  const [printableDoc, setPrintableDoc] = useState<PrintableDocPayload | null>(
    null
  );
  const [billHistoryCursor, setBillHistoryCursor] = useState<number>(-1);
  const [poHistoryCursor, setPoHistoryCursor] = useState<number>(-1);
  const [expandedPoId, setExpandedPoId] = useState<string | null>(null);
  const [expandedVendorDocId, setExpandedVendorDocId] = useState<string | null>(
    null
  );

  // Purchase Order Form state
  const [poVendorId, setPoVendorId] = useState("");
  const [poNumber, setPoNumber] = useState("PO-1002");
  const [poDate, setPoDate] = useState(todayIsoDate);
  const [poExpectedDate, setPoExpectedDate] = useState(todayIsoDate);
  const [poMemo, setPoMemo] = useState("");
  const [poLines, setPoLines] = useState<
    {
      itemId: string;
      expenseAccountId: string;
      description: string;
      quantity: string;
      rateStr: string;
      customerId: string;
      className: string;
    }[]
  >([
    {
      itemId: "",
      expenseAccountId: "",
      description: "",
      quantity: "1",
      rateStr: "",
      customerId: "",
      className: "",
    },
  ]);

  // Vendor Credit Form state
  const [vcVendorId, setVcVendorId] = useState("");
  const [vcNumber, setVcNumber] = useState("VC-1002");
  const [vcDate, setVcDate] = useState(todayIsoDate);
  const [vcRefNo, setVcRefNo] = useState("");
  const [vcApAccountId, setVcApAccountId] = useState("");
  const [vcMemo, setVcMemo] = useState("");
  const [vcLines, setVcLines] = useState<
    {
      expenseAccountId: string;
      description: string;
      amountStr: string;
      customerId: string;
      className: string;
    }[]
  >([
    {
      expenseAccountId: "",
      description: "",
      amountStr: "",
      customerId: "",
      className: "",
    },
  ]);
  const [applyCreditTargetBillMap, setApplyCreditTargetBillMap] = useState<
    Record<string, string>
  >({});

  // New Vendor Modal state
  const [showNewVendorModal, setShowNewVendorModal] = useState(false);
  const [newVendorName, setNewVendorName] = useState("");
  const [newVendorCompany, setNewVendorCompany] = useState("");
  const [newVendorEmail, setNewVendorEmail] = useState("");
  const [newVendorPhone, setNewVendorPhone] = useState("");
  const [newVendorAddress, setNewVendorAddress] = useState("");
  const [newVendorTerms, setNewVendorTerms] = useState("Net 30");
  const [newVendorTaxId, setNewVendorTaxId] = useState("");
  const [newVendor1099, setNewVendor1099] = useState(false);
  const [newVendorDefaultExpAcct, setNewVendorDefaultExpAcct] = useState("");

  // Enter Bills Form state
  const [billVendorId, setBillVendorId] = useState("");
  const [billNumber, setBillNumber] = useState("BILL-1003");
  const [billRefNumber, setBillRefNumber] = useState("");
  const [billDate, setBillDate] = useState(todayIsoDate);
  const [billTerms, setBillTerms] = useState("Net 30");
  const [billDueDate, setBillDueDate] = useState(todayIsoDate);
  const [billApAccountId, setBillApAccountId] = useState("");
  const [billMemo, setBillMemo] = useState("");
  const [billLines, setBillLines] = useState<
    {
      expenseAccountId: string;
      description: string;
      amountStr: string;
      customerId: string;
      isBillable: boolean;
      className: string;
    }[]
  >([
    {
      expenseAccountId: "",
      description: "",
      amountStr: "",
      customerId: "",
      isBillable: false,
      className: "",
    },
  ]);

  // Pay Bills Form state
  const [payVendorFilter, setPayVendorFilter] = useState<string>("ALL");
  const [payDate, setPayDate] = useState(todayIsoDate);
  const [payMethod, setPayMethod] = useState("Check");
  const [payRefNumber, setPayRefNumber] = useState("CHK-5002");
  const [payAccountId, setPayAccountId] = useState("");
  const [payMemo, setPayMemo] = useState("");
  const [selectedBillAmounts, setSelectedBillAmounts] = useState<
    Record<string, string>
  >({});

  // Write Checks / Credit Card Charges Form state
  const [disbType, setDisbType] = useState<"CHECK" | "CREDIT_CARD">("CHECK");
  const [disbPaymentAccountId, setDisbPaymentAccountId] = useState("");
  const [disbVendorId, setDisbVendorId] = useState("");
  const [disbPayeeName, setDisbPayeeName] = useState("");
  const [disbDate, setDisbDate] = useState(todayIsoDate);
  const [disbRefNumber, setDisbRefNumber] = useState("CHK-5002");
  const [disbToBePrinted, setDisbToBePrinted] = useState(false);
  const [attachmentTarget, setAttachmentTarget] = useState<{
    entityType: string;
    entityId: string;
  } | null>(null);
  const [disbMemo, setDisbMemo] = useState("");
  const [disbLines, setDisbLines] = useState<
    {
      expenseAccountId: string;
      description: string;
      amountStr: string;
      customerId: string;
      isBillable: boolean;
      className: string;
    }[]
  >([
    {
      expenseAccountId: "",
      description: "",
      amountStr: "",
      customerId: "",
      isBillable: false,
      className: "",
    },
  ]);

  useEffect(() => {
    setSubTab(initialSubTab);
  }, [initialSubTab]);

  // Account filters
  const apAccounts = useMemo(
    () =>
      accounts.filter((a) => a.account.account_subtype === "AccountsPayable"),
    [accounts]
  );

  const paymentAccounts = useMemo(
    () =>
      accounts.filter(
        (a) =>
          a.account.account_subtype === "Bank" ||
          a.account.account_subtype === "CreditCard"
      ),
    [accounts]
  );

  const bankAccounts = useMemo(
    () => accounts.filter((a) => a.account.account_subtype === "Bank"),
    [accounts]
  );

  const creditCardAccounts = useMemo(
    () => accounts.filter((a) => a.account.account_subtype === "CreditCard"),
    [accounts]
  );

  const expenseAndAssetAccounts = useMemo(
    () =>
      accounts.filter(
        (a) =>
          a.account.account_type === "Expense" ||
          a.account.account_type === "Asset"
      ),
    [accounts]
  );

  const loadApData = useCallback(async () => {
    try {
      setError(null);
      const [
        vendorList,
        customerList,
        classList,
        itemList,
        poList,
        billList,
        vcList,
        pmtList,
        disbList,
        nextBill,
        nextChk,
        rep1099,
      ] = await Promise.all([
        ledgerApi.listVendors(),
        ledgerApi.listCustomers(),
        ledgerApi.listClasses(),
        ledgerApi.listItems(),
        ledgerApi.listPurchaseOrders(),
        ledgerApi.listVendorBills(),
        ledgerApi.listVendorCredits(),
        ledgerApi.listVendorBillPayments(),
        ledgerApi.listDirectDisbursements(),
        ledgerApi.nextBillNumber(),
        ledgerApi.nextCheckNumber(),
        ledgerApi.getVendor1099Report(2026),
      ]);

      setVendors(vendorList);
      setCustomers(customerList);
      setClasses(classList);
      setItems(itemList);
      setPurchaseOrders(poList);
      setBills(billList);
      setVendorCredits(vcList);
      setBillPayments(pmtList);
      setDisbursements(disbList);
      setBillNumber(nextBill);
      setPayRefNumber(nextChk);
      setDisbRefNumber(nextChk);
      setReport1099(rep1099);
      setPoNumber(`PO-${1001 + poList.length}`);
      setVcNumber(`VC-${1001 + vcList.length}`);

      if (!selectedVendorId && vendorList.length > 0) {
        setSelectedVendorId(vendorList[0].id);
      }
      if (!poVendorId && vendorList.length > 0) {
        setPoVendorId(vendorList[0].id);
        const defExp =
          vendorList[0].default_expense_account_id ||
          expenseAndAssetAccounts[0]?.account.id ||
          "";
        setPoLines((prev) =>
          prev.map((l, idx) =>
            idx === 0 && !l.expenseAccountId
              ? { ...l, expenseAccountId: defExp }
              : l
          )
        );
      }
      if (!vcVendorId && vendorList.length > 0) {
        setVcVendorId(vendorList[0].id);
        const defExp =
          vendorList[0].default_expense_account_id ||
          expenseAndAssetAccounts[0]?.account.id ||
          "";
        setVcLines((prev) =>
          prev.map((l, idx) =>
            idx === 0 && !l.expenseAccountId
              ? { ...l, expenseAccountId: defExp }
              : l
          )
        );
      }
      if (!vcApAccountId && apAccounts.length > 0) {
        setVcApAccountId(apAccounts[0].account.id);
      }
      if (!billVendorId && vendorList.length > 0) {
        setBillVendorId(vendorList[0].id);
        const defExp =
          vendorList[0].default_expense_account_id ||
          expenseAndAssetAccounts[0]?.account.id ||
          "";
        setBillLines((prev) =>
          prev.map((l, idx) =>
            idx === 0 && !l.expenseAccountId
              ? { ...l, expenseAccountId: defExp }
              : l
          )
        );
      }
      if (!billApAccountId && apAccounts.length > 0) {
        setBillApAccountId(apAccounts[0].account.id);
      }
      if (!payAccountId && bankAccounts.length > 0) {
        setPayAccountId(bankAccounts[0].account.id);
      }
      if (!disbPaymentAccountId && bankAccounts.length > 0) {
        setDisbPaymentAccountId(bankAccounts[0].account.id);
      }
    } catch (e) {
      setError(String(e));
    }
  }, [
    selectedVendorId,
    poVendorId,
    vcVendorId,
    vcApAccountId,
    billVendorId,
    billApAccountId,
    payAccountId,
    disbPaymentAccountId,
    apAccounts,
    bankAccounts,
    expenseAndAssetAccounts,
  ]);

  useEffect(() => {
    void loadApData();
  }, [loadApData]);

  // Helper to compute due date from terms
  const computeDueDate = (dateStr: string, terms: string): string => {
    const d = new Date(`${dateStr}T00:00:00Z`);
    if (Number.isNaN(d.getTime())) return dateStr;
    let days = 30;
    if (terms.includes("15")) days = 15;
    else if (terms.includes("45")) days = 45;
    else if (terms.includes("60")) days = 60;
    else if (terms.toLowerCase().includes("receipt")) days = 0;
    d.setUTCDate(d.getUTCDate() + days);
    return d.toISOString().slice(0, 10);
  };

  // Vendor open balances map
  const vendorOpenBalanceMap = useMemo(() => {
    const map: Record<string, number> = {};
    for (const b of bills) {
      if (b.status === "Open" || b.status === "Partial") {
        map[b.vendor_id] = (map[b.vendor_id] || 0) + b.balance_due_cents;
      }
    }
    return map;
  }, [bills]);

  const totalOpenApCents = useMemo(
    () =>
      bills
        .filter((b) => b.status === "Open" || b.status === "Partial")
        .reduce((acc, b) => acc + b.balance_due_cents, 0),
    [bills]
  );

  const filteredVendors = useMemo(() => {
    const q = vendorSearch.trim().toLowerCase();
    if (!q) return vendors;
    return vendors.filter(
      (v) =>
        v.name.toLowerCase().includes(q) ||
        v.company_name.toLowerCase().includes(q) ||
        v.email.toLowerCase().includes(q) ||
        v.phone.toLowerCase().includes(q) ||
        v.address.toLowerCase().includes(q) ||
        v.tax_id.toLowerCase().includes(q) ||
        v.terms.toLowerCase().includes(q)
    );
  }, [vendors, vendorSearch]);

  const selectedVendor = useMemo(
    () => vendors.find((v) => v.id === selectedVendorId) || null,
    [vendors, selectedVendorId]
  );

  const selectedVendorBills = useMemo(() => {
    const base = bills.filter((b) => b.vendor_id === selectedVendorId);
    const q = vendorTxSearch.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (b) =>
        b.bill_number.toLowerCase().includes(q) ||
        b.ref_no.toLowerCase().includes(q) ||
        b.bill_date.toLowerCase().includes(q) ||
        b.due_date.toLowerCase().includes(q) ||
        b.memo.toLowerCase().includes(q) ||
        b.status.toLowerCase().includes(q) ||
        formatCents(b.total_cents).toLowerCase().includes(q) ||
        b.lines.some((l) => l.description.toLowerCase().includes(q))
    );
  }, [bills, selectedVendorId, vendorTxSearch]);

  const selectedVendorPurchaseOrders = useMemo(() => {
    const base = purchaseOrders.filter((po) => po.vendor_id === selectedVendorId);
    const q = vendorTxSearch.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (po) =>
        po.po_number.toLowerCase().includes(q) ||
        po.po_date.toLowerCase().includes(q) ||
        po.expected_date.toLowerCase().includes(q) ||
        po.memo.toLowerCase().includes(q) ||
        po.status.toLowerCase().includes(q) ||
        formatCents(po.total_cents).toLowerCase().includes(q) ||
        po.lines.some(
          (l) =>
            l.description.toLowerCase().includes(q) ||
            (l.item_name || "").toLowerCase().includes(q)
        )
    );
  }, [purchaseOrders, selectedVendorId, vendorTxSearch]);

  const selectedVendorDisbursements = useMemo(() => {
    const base = disbursements.filter((d) => d.vendor_id === selectedVendorId);
    const q = vendorTxSearch.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (d) =>
        d.doc_number.toLowerCase().includes(q) ||
        d.disbursement_date.toLowerCase().includes(q) ||
        d.memo.toLowerCase().includes(q) ||
        d.payment_account_name.toLowerCase().includes(q) ||
        formatCents(d.total_cents).toLowerCase().includes(q) ||
        d.lines.some((l) => l.description.toLowerCase().includes(q))
    );
  }, [disbursements, selectedVendorId, vendorTxSearch]);

  const selectedVendor1099Row = useMemo(
    () =>
      report1099?.rows.find((r) => r.vendor_id === selectedVendorId) || null,
    [report1099, selectedVendorId]
  );

  // Filtered bills for Bills tab
  const filteredBills = useMemo(() => {
    const byStatus =
      billStatusFilter === "ALL"
        ? bills
        : bills.filter((b) => b.status === billStatusFilter);
    const q = billSearch.trim().toLowerCase();
    if (!q) return byStatus;
    return byStatus.filter(
      (b) =>
        b.bill_number.toLowerCase().includes(q) ||
        b.vendor_name.toLowerCase().includes(q) ||
        b.ref_no.toLowerCase().includes(q) ||
        b.bill_date.toLowerCase().includes(q) ||
        b.due_date.toLowerCase().includes(q) ||
        b.memo.toLowerCase().includes(q) ||
        b.status.toLowerCase().includes(q) ||
        formatCents(b.total_cents).toLowerCase().includes(q) ||
        b.lines.some((l) => l.description.toLowerCase().includes(q))
    );
  }, [bills, billStatusFilter, billSearch]);

  // Open bills for Pay Bills tab
  const openBillsToPay = useMemo(() => {
    const base = bills.filter(
      (b) =>
        (b.status === "Open" || b.status === "Partial") &&
        b.balance_due_cents > 0 &&
        (payVendorFilter === "ALL" || b.vendor_id === payVendorFilter)
    );
    const q = payBillSearch.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (b) =>
        b.bill_number.toLowerCase().includes(q) ||
        b.vendor_name.toLowerCase().includes(q) ||
        b.ref_no.toLowerCase().includes(q) ||
        b.memo.toLowerCase().includes(q) ||
        formatCents(b.balance_due_cents).toLowerCase().includes(q)
    );
  }, [bills, payVendorFilter, payBillSearch]);

  const filteredBillPayments = useMemo(() => {
    const q = payBillSearch.trim().toLowerCase();
    if (!q) return billPayments;
    return billPayments.filter(
      (p) =>
        p.payment_number.toLowerCase().includes(q) ||
        p.payment_date.toLowerCase().includes(q) ||
        p.payment_method.toLowerCase().includes(q) ||
        p.reference_number.toLowerCase().includes(q) ||
        p.payment_account_name.toLowerCase().includes(q) ||
        p.memo.toLowerCase().includes(q) ||
        formatCents(p.total_amount_cents).toLowerCase().includes(q) ||
        p.allocations.some(
          (a) =>
            a.bill_number.toLowerCase().includes(q) ||
            a.vendor_name.toLowerCase().includes(q)
        )
    );
  }, [billPayments, payBillSearch]);

  const filteredDisbursements = useMemo(() => {
    const q = disbSearch.trim().toLowerCase();
    if (!q) return disbursements;
    return disbursements.filter(
      (d) =>
        d.doc_number.toLowerCase().includes(q) ||
        d.payee_name.toLowerCase().includes(q) ||
        d.disbursement_date.toLowerCase().includes(q) ||
        d.payment_account_name.toLowerCase().includes(q) ||
        d.memo.toLowerCase().includes(q) ||
        formatCents(d.total_cents).toLowerCase().includes(q) ||
        d.lines.some(
          (l) =>
            l.description.toLowerCase().includes(q) ||
            l.expense_account_name.toLowerCase().includes(q)
        )
    );
  }, [disbursements, disbSearch]);

  // Enter Bill form total
  const billTotalCents = useMemo(
    () =>
      billLines.reduce(
        (sum, l) => sum + parseDollarsToCents(l.amountStr || "0"),
        0
      ),
    [billLines]
  );

  // Pay Bills total selected
  const totalSelectedToPayCents = useMemo(
    () =>
      Object.values(selectedBillAmounts).reduce(
        (sum, val) => sum + parseDollarsToCents(val || "0"),
        0
      ),
    [selectedBillAmounts]
  );

  // Direct Disbursement total
  const disbTotalCents = useMemo(
    () =>
      disbLines.reduce(
        (sum, l) => sum + parseDollarsToCents(l.amountStr || "0"),
        0
      ),
    [disbLines]
  );

  const handleVendorChangeInBill = (vendorId: string) => {
    setBillVendorId(vendorId);
    const v = vendors.find((x) => x.id === vendorId);
    if (v) {
      setBillTerms(v.terms || "Net 30");
      setBillDueDate(computeDueDate(billDate, v.terms || "Net 30"));
      if (v.default_expense_account_id) {
        setBillLines((prev) =>
          prev.map((line, i) =>
            i === 0
              ? { ...line, expenseAccountId: v.default_expense_account_id! }
              : line
          )
        );
      }
    }
  };

  const handleCreateVendor = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      setError(null);
      const created = await ledgerApi.createVendor({
        name: newVendorName,
        company_name: newVendorCompany || newVendorName,
        email: newVendorEmail,
        phone: newVendorPhone,
        address: newVendorAddress,
        terms: newVendorTerms,
        tax_id: newVendorTaxId,
        is_1099_eligible: newVendor1099,
      });
      setShowNewVendorModal(false);
      setNewVendorName("");
      setNewVendorCompany("");
      setNewVendorEmail("");
      setNewVendorPhone("");
      setNewVendorAddress("");
      setNewVendorTaxId("");
      setNewVendor1099(false);
      setBanner(`Created vendor "${created.name}".`);
      await loadApData();
      setSelectedVendorId(created.id);
    } catch (err) {
      setError(String(err));
    }
  };

  const resetBillForm = () => {
    setBillHistoryCursor(-1);
    setBillDate(todayIsoDate());
    setBillDueDate(todayIsoDate());
    setBillRefNumber("");
    setBillMemo("");
    const selectedV = vendors.find((v) => v.id === billVendorId);
    setBillLines([
      {
        expenseAccountId:
          selectedV?.default_expense_account_id ||
          expenseAndAssetAccounts[0]?.account.id ||
          "",
        description: "",
        amountStr: "",
        customerId: "",
        isBillable: false,
        className: "",
      },
    ]);
  };

  const submitBill = async (afterSave: "NEW" | "CLOSE") => {
    try {
      setError(null);
      const validLines: NewVendorBillLineInput[] = billLines
        .filter((l) => l.expenseAccountId && parseDollarsToCents(l.amountStr) > 0)
        .map((l) => ({
          expense_account_id: l.expenseAccountId,
          item_id: null,
          item_name: null,
          description: l.description,
          amount_cents: parseDollarsToCents(l.amountStr),
          customer_job_id: l.customerId || null,
          is_billable: l.isBillable,
          class_name: l.className || null,
        }));

      if (validLines.length === 0) {
        setError("Please enter at least one expense line with a positive amount.");
        return;
      }

      const created = await ledgerApi.createVendorBill({
        bill_number: billNumber || null,
        vendor_id: billVendorId,
        ref_no: billRefNumber,
        bill_date: billDate,
        due_date: billDueDate,
        terms: billTerms,
        ap_account_id: billApAccountId || null,
        memo: billMemo,
        lines: validLines,
      });

      setBanner(
        `Posted Vendor Bill ${created.bill_number} (${created.vendor_name}) for ${formatCents(created.total_cents)}.`
      );
      resetBillForm();
      await loadApData();
      await onRefreshLedger();
      if (afterSave === "CLOSE") {
        if (onCloseForm) {
          onCloseForm();
        } else {
          setSubTab("CENTER");
        }
      }
    } catch (err) {
      setError(String(err));
    }
  };

  const handleCreateBill = async (e: React.FormEvent) => {
    e.preventDefault();
    await submitBill("NEW");
  };

  const toggleSelectBillForPayment = (bill: VendorBill) => {
    setSelectedBillAmounts((prev) => {
      const next = { ...prev };
      if (next[bill.id] !== undefined) {
        delete next[bill.id];
      } else {
        next[bill.id] = (bill.balance_due_cents / 100).toFixed(2);
      }
      return next;
    });
  };

  const handlePaySelectedBills = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      setError(null);
      const allocations = Object.entries(selectedBillAmounts)
        .map(([billId, amtStr]) => ({
          bill_id: billId,
          applied_cents: parseDollarsToCents(amtStr),
        }))
        .filter((a) => a.applied_cents > 0);

      if (allocations.length === 0) {
        setError("Select at least one open bill and specify an amount to pay.");
        return;
      }

      const payment = await ledgerApi.payVendorBills({
        payment_date: payDate,
        payment_method: payMethod,
        reference_number: payRefNumber,
        payment_account_id: payAccountId,
        memo: payMemo,
        allocations,
      });

      setBanner(
        `Recorded Bill Payment ${payment.payment_number} (${payment.payment_method} ${payment.reference_number}) for ${formatCents(payment.total_amount_cents)}.`
      );
      setSelectedBillAmounts({});
      setPayMemo("");
      await loadApData();
      await onRefreshLedger();
    } catch (err) {
      setError(String(err));
    }
  };

  const resetDisbursementForm = () => {
    setDisbMemo("");
    setDisbPayeeName("");
    setDisbVendorId("");
    setDisbLines([
      {
        expenseAccountId: expenseAndAssetAccounts[0]?.account.id || "",
        description: "",
        amountStr: "",
        customerId: "",
        isBillable: false,
        className: "",
      },
    ]);
  };

  const submitDisbursement = async (afterSave: "NEW" | "CLOSE") => {
    try {
      setError(null);
      const validLines: NewDirectDisbursementLineInput[] = disbLines
        .filter(
          (l) => l.expenseAccountId && parseDollarsToCents(l.amountStr) > 0
        )
        .map((l) => ({
          expense_account_id: l.expenseAccountId,
          description: l.description,
          amount_cents: parseDollarsToCents(l.amountStr),
          customer_job_id: l.customerId || null,
          is_billable: l.isBillable,
          class_name: l.className || null,
        }));

      if (validLines.length === 0) {
        setError(
          "Please add at least one expense split line with an account and positive amount."
        );
        return;
      }

      const created = await ledgerApi.createDirectDisbursement({
        disbursement_type: disbType,
        doc_number: disbRefNumber || null,
        disbursement_date: disbDate,
        payment_account_id: disbPaymentAccountId,
        vendor_id: disbVendorId || null,
        payee_name: disbPayeeName,
        memo: disbMemo,
        lines: validLines,
      });

      if (disbType === "CHECK" && disbToBePrinted) {
        await ledgerApi.queueCheckForPrint({
          source_type: "DISBURSEMENT",
          source_id: created.id,
          bank_account_id: created.payment_account_id,
          payee_name: created.payee_name,
          payment_date: created.disbursement_date,
          amount_cents: created.total_cents,
          memo: created.memo,
        });
      }

      setBanner(
        `Posted ${created.disbursement_type === "CREDIT_CARD" ? "Credit Card Charge" : "Check"} ${created.doc_number} to ${created.payee_name} for ${formatCents(created.total_cents)}${disbType === "CHECK" && disbToBePrinted ? " (queued to print)" : ""}.`
      );
      resetDisbursementForm();
      await loadApData();
      await onRefreshLedger();
      if (afterSave === "CLOSE") {
        if (onCloseForm) {
          onCloseForm();
        } else {
          setSubTab("CENTER");
        }
      }
    } catch (err) {
      setError(String(err));
    }
  };

  const handleCreateDisbursement = async (e: React.FormEvent) => {
    e.preventDefault();
    await submitDisbursement("NEW");
  };

  const poTotalCents = useMemo(
    () =>
      poLines.reduce((sum, l) => {
        const qty = Number(l.quantity) || 0;
        const rateCents = parseDollarsToCents(l.rateStr || "0");
        return sum + Math.round(qty * rateCents);
      }, 0),
    [poLines]
  );

  const vcTotalCents = useMemo(
    () =>
      vcLines.reduce(
        (sum, l) => sum + parseDollarsToCents(l.amountStr || "0"),
        0
      ),
    [vcLines]
  );

  const filteredPurchaseOrders = useMemo(() => {
    const q = poSearch.trim().toLowerCase();
    if (!q) return purchaseOrders;
    return purchaseOrders.filter(
      (po) =>
        po.po_number.toLowerCase().includes(q) ||
        po.vendor_name.toLowerCase().includes(q) ||
        po.po_date.toLowerCase().includes(q) ||
        po.expected_date.toLowerCase().includes(q) ||
        po.status.toLowerCase().includes(q) ||
        po.memo.toLowerCase().includes(q) ||
        formatCents(po.total_cents).toLowerCase().includes(q) ||
        po.lines.some((l) => l.description.toLowerCase().includes(q))
    );
  }, [purchaseOrders, poSearch]);

  const filteredVendorCredits = useMemo(() => {
    const q = vcSearch.trim().toLowerCase();
    if (!q) return vendorCredits;
    return vendorCredits.filter(
      (vc) =>
        vc.credit_number.toLowerCase().includes(q) ||
        vc.vendor_name.toLowerCase().includes(q) ||
        vc.credit_date.toLowerCase().includes(q) ||
        vc.ref_no.toLowerCase().includes(q) ||
        vc.status.toLowerCase().includes(q) ||
        vc.memo.toLowerCase().includes(q) ||
        formatCents(vc.total_cents).toLowerCase().includes(q)
    );
  }, [vendorCredits, vcSearch]);

  const handleCreatePurchaseOrder = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      setError(null);
      const validLines = poLines
        .filter(
          (l) =>
            l.expenseAccountId &&
            (Number(l.quantity) || 0) > 0 &&
            parseDollarsToCents(l.rateStr) > 0
        )
        .map((l) => {
          const item = items.find((i) => i.id === l.itemId);
          const qty = Number(l.quantity) || 1;
          const unitCost = parseDollarsToCents(l.rateStr);
          return {
            item_id: l.itemId || null,
            item_name: item?.name || null,
            expense_account_id: l.expenseAccountId,
            description: l.description || item?.description || "",
            quantity: qty,
            unit_cost_cents: unitCost,
            amount_cents: Math.round(qty * unitCost),
            customer_job_id: l.customerId || null,
            class_name: l.className || null,
          };
        });

      if (validLines.length === 0) {
        setError(
          "Please add at least one purchase order line with an expense/inventory account, quantity, and unit cost."
        );
        return;
      }

      const created = await ledgerApi.createPurchaseOrder({
        po_number: poNumber || null,
        vendor_id: poVendorId,
        po_date: poDate,
        expected_date: poExpectedDate,
        memo: poMemo,
        lines: validLines,
      });

      setBanner(
        `Created Purchase Order ${created.po_number} for ${created.vendor_name} (${formatCents(created.total_cents)}).`
      );
      setPoMemo("");
      await loadApData();
    } catch (err) {
      setError(String(err));
    }
  };

  const handleReceivePoIntoBill = async (po: PurchaseOrder) => {
    try {
      setError(null);
      const bill = await ledgerApi.receivePurchaseOrderIntoBill(po.id);
      setBanner(
        `Received ${po.po_number} into Vendor Bill ${bill.bill_number} (${formatCents(bill.total_cents)}) and posted to A/P.`
      );
      await loadApData();
      await onRefreshLedger();
    } catch (err) {
      setError(String(err));
    }
  };

  const handleReceivePoPartial = async (po: PurchaseOrder, fraction: number) => {
    try {
      setError(null);
      const lineSpecs = po.lines
        .map((l) => {
          const remaining = Math.max(0, l.quantity - (l.quantity_received ?? 0));
          const toReceive =
            fraction >= 1
              ? remaining
              : Math.max(1, Math.round(remaining * fraction));
          return {
            line_number: l.line_number,
            quantity_to_receive: Math.min(remaining, toReceive),
          };
        })
        .filter((s) => s.quantity_to_receive > 0);
      if (lineSpecs.length === 0) {
        setError("All lines on this Purchase Order have already been received.");
        return;
      }
      const bill = await ledgerApi.receivePurchaseOrderPartial({
        po_id: po.id,
        bill_date: po.po_date,
        due_date: po.expected_date || po.po_date,
        ap_account_id: null,
        line_specs: lineSpecs,
      });
      setBanner(
        `Partially received ${po.po_number} (${Math.round(fraction * 100)}% shipment) into Vendor Bill ${bill.bill_number} (${formatCents(bill.total_cents)}).`
      );
      await loadApData();
      await onRefreshLedger();
    } catch (err) {
      setError(String(err));
    }
  };

  const handleCreateVendorCredit = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      setError(null);
      const validLines: NewVendorBillLineInput[] = vcLines
        .filter(
          (l) => l.expenseAccountId && parseDollarsToCents(l.amountStr) > 0
        )
        .map((l) => ({
          expense_account_id: l.expenseAccountId,
          item_id: null,
          item_name: null,
          description: l.description,
          amount_cents: parseDollarsToCents(l.amountStr),
          customer_job_id: l.customerId || null,
          is_billable: false,
          class_name: l.className || null,
        }));

      if (validLines.length === 0) {
        setError(
          "Please enter at least one vendor credit line with an account and positive amount."
        );
        return;
      }

      const created = await ledgerApi.createVendorCredit({
        credit_number: vcNumber || null,
        vendor_id: vcVendorId,
        credit_date: vcDate,
        ref_no: vcRefNo,
        ap_account_id: vcApAccountId || null,
        memo: vcMemo,
        apply_to_bill_id: null,
        lines: validLines,
      });

      setBanner(
        `Posted Vendor Credit ${created.credit_number} (${created.vendor_name}) for ${formatCents(created.total_cents)}.`
      );
      setVcRefNo("");
      setVcMemo("");
      await loadApData();
      await onRefreshLedger();
    } catch (err) {
      setError(String(err));
    }
  };

  const handleApplyVendorCredit = async (vc: VendorCredit) => {
    try {
      setError(null);
      const openVendorBills = bills.filter(
        (b) =>
          b.vendor_id === vc.vendor_id &&
          (b.status === "Open" || b.status === "Partial") &&
          b.balance_due_cents > 0
      );
      const targetBillId =
        applyCreditTargetBillMap[vc.id] || openVendorBills[0]?.id;
      if (!targetBillId) {
        setError(`No open bills found for ${vc.vendor_name} to apply credit.`);
        return;
      }
      const updated = await ledgerApi.applyVendorCreditToBill(
        vc.id,
        targetBillId
      );
      setBanner(
        `Applied Vendor Credit ${vc.credit_number} to Bill ${updated.applied_bill_number || targetBillId}. Remaining credit: ${formatCents(updated.remaining_credit_cents)}.`
      );
      await loadApData();
      await onRefreshLedger();
    } catch (err) {
      setError(String(err));
    }
  };

  const loadPoIntoForm = (po: PurchaseOrder, idx: number) => {
    setPoHistoryCursor(idx);
    setPoVendorId(po.vendor_id);
    setPoNumber(po.po_number);
    setPoDate(po.po_date);
    setPoExpectedDate(po.expected_date);
    setPoMemo(po.memo);
    if (po.lines.length > 0) {
      setPoLines(
        po.lines.map((l) => ({
          itemId: l.item_id || "",
          expenseAccountId:
            l.expense_account_id ||
            expenseAndAssetAccounts[0]?.account.id ||
            "",
          description: l.description,
          quantity: String(l.quantity || 1),
          rateStr: (
            (l.unit_cost_cents || l.amount_cents) / 100
          ).toFixed(2),
          customerId: l.customer_job_id || "",
          className: l.class_name || "",
        }))
      );
    }
  };

  const loadBillIntoForm = (bill: VendorBill, idx: number) => {
    setBillHistoryCursor(idx);
    setBillVendorId(bill.vendor_id);
    setBillNumber(bill.bill_number);
    setBillRefNumber(bill.ref_no);
    setBillDate(bill.bill_date);
    setBillDueDate(bill.due_date);
    setBillTerms(bill.terms);
    setBillApAccountId(bill.ap_account_id);
    setBillMemo(bill.memo);
    setBillLines(
      bill.lines.map((l) => ({
        expenseAccountId: l.expense_account_id,
        description: l.description,
        amountStr: (l.amount_cents / 100).toFixed(2),
        customerId: l.customer_job_id || "",
        isBillable: l.is_billable,
        className: l.class_name || "",
      }))
    );
  };

  const vendorOptions = useMemo(
    () =>
      vendors.map((v) => ({
        value: v.id,
        label: v.name,
        sublabel: `${v.terms}${v.is_1099_eligible ? " · 1099-NEC" : ""}`,
        badge: formatCents(vendorOpenBalanceMap[v.id] || 0),
      })),
    [vendors, vendorOpenBalanceMap]
  );

  const customerOptions = useMemo(
    () => [
      { value: "", label: "— No Customer:Job —" },
      ...customers.map((c) => ({
        value: c.id,
        label: c.name,
        sublabel: c.company_name,
      })),
    ],
    [customers]
  );

  const classOptions = useMemo(
    () => [
      { value: "", label: "— Unclassified —" },
      ...classes.map((c) => ({
        value: c.name,
        label: c.name,
      })),
    ],
    [classes]
  );

  return (
    <div className="space-y-5">
      {/* Top Sub-Navigation & KPI Summary Bar */}
      <div className="flex flex-wrap items-center justify-between gap-4 bg-slate-900/70 border border-slate-800 rounded-xl p-4">
        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={() => setSubTab("CENTER")}
            className={`flex items-center gap-2 px-3 py-2 rounded-lg text-xs font-semibold transition-all ${
              subTab === "CENTER"
                ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 shadow-sm"
                : "text-slate-400 hover:text-slate-200 hover:bg-slate-800"
            }`}
          >
            <Building2 className="w-4 h-4" />
            Vendor Center ({vendors.length})
          </button>

          <button
            onClick={() => setSubTab("PURCHASE_ORDERS")}
            className={`flex items-center gap-2 px-3 py-2 rounded-lg text-xs font-semibold transition-all ${
              subTab === "PURCHASE_ORDERS"
                ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 shadow-sm"
                : "text-slate-400 hover:text-slate-200 hover:bg-slate-800"
            }`}
          >
            <ClipboardList className="w-4 h-4" />
            Purchase Orders ({purchaseOrders.length})
          </button>

          <button
            onClick={() => setSubTab("ITEM_RECEIPTS")}
            className={`flex items-center gap-2 px-3 py-2 rounded-lg text-xs font-semibold transition-all ${
              subTab === "ITEM_RECEIPTS"
                ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 shadow-sm"
                : "text-slate-400 hover:text-slate-200 hover:bg-slate-800"
            }`}
          >
            Item Receipts
          </button>

          <button
            onClick={() => setSubTab("BILLS")}
            className={`flex items-center gap-2 px-3 py-2 rounded-lg text-xs font-semibold transition-all ${
              subTab === "BILLS"
                ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 shadow-sm"
                : "text-slate-400 hover:text-slate-200 hover:bg-slate-800"
            }`}
          >
            <FileText className="w-4 h-4" />
            Enter Bills ({bills.length})
          </button>

          <button
            onClick={() => setSubTab("PAY_BILLS")}
            className={`flex items-center gap-2 px-3 py-2 rounded-lg text-xs font-semibold transition-all ${
              subTab === "PAY_BILLS"
                ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 shadow-sm"
                : "text-slate-400 hover:text-slate-200 hover:bg-slate-800"
            }`}
          >
            <FileCheck2 className="w-4 h-4" />
            Pay Bills (
            {
              bills.filter(
                (b) => b.status === "Open" || b.status === "Partial"
              ).length
            }{" "}
            open)
          </button>

          <button
            onClick={() => setSubTab("VENDOR_CREDITS")}
            className={`flex items-center gap-2 px-3 py-2 rounded-lg text-xs font-semibold transition-all ${
              subTab === "VENDOR_CREDITS"
                ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 shadow-sm"
                : "text-slate-400 hover:text-slate-200 hover:bg-slate-800"
            }`}
          >
            <FileMinus className="w-4 h-4" />
            Vendor Credits ({vendorCredits.length})
          </button>

          <button
            onClick={() => setSubTab("CHECKS_CC")}
            className={`flex items-center gap-2 px-3 py-2 rounded-lg text-xs font-semibold transition-all ${
              subTab === "CHECKS_CC"
                ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 shadow-sm"
                : "text-slate-400 hover:text-slate-200 hover:bg-slate-800"
            }`}
          >
            <CreditCard className="w-4 h-4" />
            Write Checks / CC ({disbursements.length})
          </button>
        </div>

        <div className="flex items-center gap-5">
          <div className="text-right">
            <div className="text-[10px] uppercase tracking-wider text-slate-400">
              Open A/P Balance
            </div>
            <div className="text-sm font-mono font-bold text-amber-400">
              {formatCents(totalOpenApCents)}
            </div>
          </div>
          <div className="h-7 w-px bg-slate-800" />
          <div className="text-right">
            <div className="text-[10px] uppercase tracking-wider text-slate-400">
              1099-NEC Contractors (&ge; $600)
            </div>
            <div className="text-sm font-mono font-bold text-emerald-400">
              {report1099?.reportable_vendor_count ?? 0} Filing Required
            </div>
          </div>
          <button
            onClick={() => setShowNewVendorModal(true)}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 text-xs font-medium border border-slate-700"
          >
            <UserPlus className="w-3.5 h-3.5 text-emerald-400" />
            + New Vendor
          </button>
        </div>
      </div>

      {error && (
        <div className="bg-rose-950/60 border border-rose-500/40 rounded-xl p-3 text-xs text-rose-200 flex items-center justify-between">
          <span>{error}</span>
          <button
            onClick={() => setError(null)}
            className="text-rose-300 hover:text-white font-semibold"
          >
            Dismiss
          </button>
        </div>
      )}

      {banner && (
        <div className="bg-emerald-950/60 border border-emerald-500/40 rounded-xl p-3 text-xs text-emerald-200 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
            <span>{banner}</span>
          </div>
          <button
            onClick={() => setBanner(null)}
            className="text-emerald-300 hover:text-white font-semibold"
          >
            Dismiss
          </button>
        </div>
      )}

      {/* SUB-TAB 1: VENDOR CENTER & 1099 TRACKER */}
      {subTab === "CENTER" && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
          {/* Left Directory */}
          <div className="lg:col-span-4 bg-slate-900/70 border border-slate-800 rounded-xl flex flex-col overflow-hidden">
            <div className="p-3.5 border-b border-slate-800 space-y-2.5">
              <div className="flex items-center justify-between">
                <div>
                  <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                    Vendors Directory ({filteredVendors.length})
                  </h3>
                  <p className="text-[11px] text-slate-400">
                    Select a supplier or 1099 contractor
                  </p>
                </div>
                <button
                  onClick={() => setShowNewVendorModal(true)}
                  className="px-2.5 py-1 rounded bg-emerald-500/20 text-emerald-300 border border-emerald-500/30 text-xs font-medium hover:bg-emerald-500/30"
                >
                  + Vendor
                </button>
              </div>
              <div className="relative">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={vendorSearch}
                  onChange={(e) => setVendorSearch(e.target.value)}
                  placeholder="Search vendor, TIN, email, address..."
                  className="w-full pl-8 pr-6 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                />
                {vendorSearch && (
                  <button
                    type="button"
                    onClick={() => setVendorSearch("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>
            </div>
            <div className="divide-y divide-slate-800/60 max-h-[560px] overflow-y-auto">
              {filteredVendors.map((v) => {
                const openBal = vendorOpenBalanceMap[v.id] || 0;
                const isSelected = v.id === selectedVendorId;
                return (
                  <button
                    key={v.id}
                    onClick={() => setSelectedVendorId(v.id)}
                    className={`w-full text-left p-3.5 transition-colors flex items-center justify-between gap-2 ${
                      isSelected
                        ? "bg-emerald-500/15 border-l-2 border-l-emerald-400"
                        : "hover:bg-slate-800/50"
                    }`}
                  >
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="text-xs font-semibold text-slate-100 truncate">
                          {v.name}
                        </span>
                        {v.is_1099_eligible && (
                          <span className="px-1.5 py-0.5 text-[10px] font-mono font-semibold rounded bg-amber-500/20 text-amber-300 border border-amber-500/30">
                            1099-NEC
                          </span>
                        )}
                      </div>
                      <div className="text-[11px] text-slate-400 truncate mt-0.5">
                        {v.terms} {v.tax_id ? `· TIN ${v.tax_id}` : ""}
                      </div>
                    </div>
                    <div className="text-right shrink-0">
                      <div
                        className={`text-xs font-mono font-semibold ${
                          openBal > 0 ? "text-amber-400" : "text-slate-400"
                        }`}
                      >
                        {formatCents(openBal)}
                      </div>
                      <div className="text-[10px] text-slate-500">Open A/P</div>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Right Vendor Detail & 1099 Summary */}
          <div className="lg:col-span-8 space-y-5">
            {selectedVendor && (
              <div className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-4">
                <div className="flex flex-wrap items-start justify-between gap-4 border-b border-slate-800 pb-4">
                  <div>
                    <div className="flex items-center gap-2.5">
                      <h2 className="text-base font-bold text-slate-100">
                        {selectedVendor.name}
                      </h2>
                      {selectedVendor.is_1099_eligible && (
                        <span className="px-2 py-0.5 text-[11px] font-mono font-semibold rounded-full bg-amber-500/20 text-amber-300 border border-amber-500/40">
                          IRS 1099-NEC Eligible
                        </span>
                      )}
                    </div>
                    <p className="text-xs text-slate-400 mt-1">
                      {selectedVendor.address || "No street address on file"} ·{" "}
                      {selectedVendor.email || "No email"} ·{" "}
                      {selectedVendor.phone || "No phone"}
                    </p>
                  </div>

                  <div className="flex items-center gap-2">
                    <button
                      onClick={() => {
                        handleVendorChangeInBill(selectedVendor.id);
                        setSubTab("BILLS");
                      }}
                      className="px-3 py-1.5 rounded-lg bg-emerald-500 text-slate-950 font-semibold text-xs hover:bg-emerald-400 transition-colors"
                    >
                      + Enter Bill
                    </button>
                    <button
                      onClick={() => {
                        setDisbVendorId(selectedVendor.id);
                        setDisbPayeeName(selectedVendor.name);
                        setSubTab("CHECKS_CC");
                      }}
                      className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700 text-xs font-medium"
                    >
                      Write Check / CC
                    </button>
                  </div>
                </div>

                {/* Vendor KPI Strip */}
                <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
                  <div className="bg-slate-950/60 border border-slate-800/80 rounded-lg p-3">
                    <div className="text-[10px] uppercase text-slate-400">
                      Open Payable Balance
                    </div>
                    <div className="text-sm font-mono font-bold text-amber-400 mt-1">
                      {formatCents(
                        vendorOpenBalanceMap[selectedVendor.id] || 0
                      )}
                    </div>
                  </div>
                  <div className="bg-slate-950/60 border border-slate-800/80 rounded-lg p-3">
                    <div className="text-[10px] uppercase text-slate-400">
                      2026 1099-NEC Paid YTD
                    </div>
                    <div className="text-sm font-mono font-bold text-emerald-400 mt-1">
                      {formatCents(
                        selectedVendor1099Row?.total_1099_payments_cents || 0
                      )}
                    </div>
                  </div>
                  <div className="bg-slate-950/60 border border-slate-800/80 rounded-lg p-3">
                    <div className="text-[10px] uppercase text-slate-400">
                      Payment Terms
                    </div>
                    <div className="text-sm font-semibold text-slate-200 mt-1">
                      {selectedVendor.terms}
                    </div>
                  </div>
                  <div className="bg-slate-950/60 border border-slate-800/80 rounded-lg p-3">
                    <div className="text-[10px] uppercase text-slate-400">
                      Tax ID (EIN / SSN)
                    </div>
                    <div className="text-sm font-mono text-slate-200 mt-1">
                      {selectedVendor.tax_id || "Not Provided"}
                    </div>
                  </div>
                </div>

                {/* Vendor Transactions Table */}
                <div>
                  <div className="flex flex-wrap items-center justify-between gap-2 mb-2">
                    <h4 className="text-xs font-bold uppercase tracking-wider text-slate-300">
                      Purchase Orders, Vendor Bills & Disbursements (
                      {selectedVendorPurchaseOrders.length +
                        selectedVendorBills.length +
                        selectedVendorDisbursements.length}
                      )
                    </h4>
                    <div className="relative w-64">
                      <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                      <input
                        type="text"
                        value={vendorTxSearch}
                        onChange={(e) => setVendorTxSearch(e.target.value)}
                        placeholder="Filter POs, bills & checks..."
                        className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                      />
                      {vendorTxSearch && (
                        <button
                          type="button"
                          onClick={() => setVendorTxSearch("")}
                          className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                        >
                          <X className="w-3 h-3" />
                        </button>
                      )}
                    </div>
                  </div>
                  <div className="overflow-x-auto border border-slate-800 rounded-lg">
                    <table className="w-full text-left border-collapse">
                      <thead>
                        <tr className="bg-slate-950/80 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                          <th className="py-2 px-3">Type</th>
                          <th className="py-2 px-3">Num / Ref</th>
                          <th className="py-2 px-3">Date</th>
                          <th className="py-2 px-3">Due / Expected</th>
                          <th className="py-2 px-3">Status</th>
                          <th className="py-2 px-3 text-right">Total</th>
                          <th className="py-2 px-3 text-right">Open Balance</th>
                          <th className="py-2 px-3 text-right">Actions</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-800/60 text-xs">
                        {selectedVendorPurchaseOrders.map((po) => {
                          const isExpanded = expandedVendorDocId === po.id;
                          return (
                            <React.Fragment key={po.id}>
                              <tr
                                onClick={() =>
                                  setExpandedVendorDocId((prev) =>
                                    prev === po.id ? null : po.id
                                  )
                                }
                                className={`cursor-pointer transition-colors ${
                                  isExpanded
                                    ? "bg-emerald-500/10"
                                    : "hover:bg-slate-800/40"
                                }`}
                              >
                                <td className="py-2 px-3 font-medium text-amber-300 flex items-center gap-1.5">
                                  {isExpanded ? (
                                    <ChevronDown className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                                  ) : (
                                    <ChevronRight className="w-3.5 h-3.5 text-slate-500 shrink-0" />
                                  )}
                                  Purchase Order
                                </td>
                                <td className="py-2 px-3 font-mono text-emerald-400">
                                  {po.po_number}{" "}
                                  <span className="text-[10px] text-slate-500">
                                    ({po.lines.length}{" "}
                                    {po.lines.length === 1 ? "line" : "lines"})
                                  </span>
                                </td>
                                <td className="py-2 px-3 font-mono text-slate-300">
                                  {po.po_date}
                                </td>
                                <td className="py-2 px-3 font-mono text-slate-400">
                                  {po.expected_date}
                                </td>
                                <td className="py-2 px-3">
                                  <span
                                    className={`px-2 py-0.5 rounded text-[10px] font-semibold ${
                                      po.status === "Received"
                                        ? "bg-emerald-500/20 text-emerald-300"
                                        : "bg-amber-500/20 text-amber-300"
                                    }`}
                                  >
                                    {po.status}
                                  </span>
                                </td>
                                <td className="py-2 px-3 text-right font-mono text-slate-200">
                                  {formatCents(po.total_cents)}
                                </td>
                                <td className="py-2 px-3 text-right font-mono text-slate-500">
                                  Non-Posting
                                </td>
                                <td
                                  className="py-2 px-3 text-right"
                                  onClick={(e) => e.stopPropagation()}
                                >
                                  <button
                                    type="button"
                                    onClick={() => {
                                      const idx = purchaseOrders.findIndex(
                                        (x) => x.id === po.id
                                      );
                                      loadPoIntoForm(po, idx >= 0 ? idx : 0);
                                      setExpandedPoId(po.id);
                                      setSubTab("PURCHASE_ORDERS");
                                    }}
                                    className="inline-flex items-center gap-1 text-[11px] text-emerald-400 hover:text-emerald-300"
                                  >
                                    Open PO <ArrowUpRight className="w-3 h-3" />
                                  </button>
                                </td>
                              </tr>
                              {isExpanded && (
                                <tr className="bg-slate-950/90">
                                  <td colSpan={8} className="p-3.5">
                                    <div className="border border-emerald-500/30 rounded-lg bg-slate-900/80 p-3 space-y-2.5">
                                      <div className="flex flex-wrap items-center justify-between gap-2">
                                        <span className="text-[11px] font-bold uppercase tracking-wider text-emerald-300">
                                          Purchase Order {po.po_number} Line Items (
                                          {po.lines.length})
                                        </span>
                                        {po.memo && (
                                          <span className="text-[11px] text-slate-400">
                                            Memo: {po.memo}
                                          </span>
                                        )}
                                      </div>
                                      <table className="w-full text-left border-collapse text-[11px]">
                                        <thead>
                                          <tr className="text-[10px] uppercase text-slate-400 border-b border-slate-800">
                                            <th className="py-1.5 px-2">#</th>
                                            <th className="py-1.5 px-2">Item</th>
                                            <th className="py-1.5 px-2">
                                              Description
                                            </th>
                                            <th className="py-1.5 px-2 text-right">
                                              Qty
                                            </th>
                                            <th className="py-1.5 px-2 text-right">
                                              Unit Cost
                                            </th>
                                            <th className="py-1.5 px-2 text-right">
                                              Amount
                                            </th>
                                          </tr>
                                        </thead>
                                        <tbody className="divide-y divide-slate-800/50">
                                          {po.lines.map((l) => (
                                            <tr key={l.id}>
                                              <td className="py-1.5 px-2 font-mono text-slate-500">
                                                {l.line_number}
                                              </td>
                                              <td className="py-1.5 px-2 font-mono font-semibold text-emerald-300">
                                                {l.item_name || "Item"}
                                              </td>
                                              <td className="py-1.5 px-2 text-slate-300">
                                                {l.description || "—"}
                                              </td>
                                              <td className="py-1.5 px-2 text-right font-mono text-slate-200">
                                                {l.quantity}
                                              </td>
                                              <td className="py-1.5 px-2 text-right font-mono text-slate-300">
                                                {formatCents(l.unit_cost_cents)}
                                              </td>
                                              <td className="py-1.5 px-2 text-right font-mono font-semibold text-slate-100">
                                                {formatCents(l.amount_cents)}
                                              </td>
                                            </tr>
                                          ))}
                                        </tbody>
                                      </table>
                                    </div>
                                  </td>
                                </tr>
                              )}
                            </React.Fragment>
                          );
                        })}
                        {selectedVendorBills.map((b) => (
                          <tr key={b.id} className="hover:bg-slate-800/40">
                            <td className="py-2 px-3 font-medium text-slate-200">
                              Bill
                            </td>
                            <td className="py-2 px-3 font-mono text-emerald-400">
                              {b.bill_number}
                              {b.ref_no
                                ? ` (${b.ref_no})`
                                : ""}
                            </td>
                            <td className="py-2 px-3 font-mono text-slate-300">
                              {b.bill_date}
                            </td>
                            <td className="py-2 px-3 font-mono text-slate-400">
                              {b.due_date}
                            </td>
                            <td className="py-2 px-3">
                              <span
                                className={`px-2 py-0.5 rounded text-[10px] font-semibold ${
                                  b.status === "Paid"
                                    ? "bg-emerald-500/20 text-emerald-300"
                                    : b.status === "Partial"
                                      ? "bg-amber-500/20 text-amber-300"
                                      : "bg-sky-500/20 text-sky-300"
                                }`}
                              >
                                {b.status}
                              </span>
                            </td>
                            <td className="py-2 px-3 text-right font-mono text-slate-200">
                              {formatCents(b.total_cents)}
                            </td>
                            <td className="py-2 px-3 text-right font-mono font-semibold text-amber-400">
                              {formatCents(b.balance_due_cents)}
                            </td>
                            <td className="py-2 px-3 text-right">
                              {b.journal_entry_id && (
                                <button
                                  onClick={() =>
                                    onInspectJournalEntry(b.journal_entry_id!)
                                  }
                                  className="inline-flex items-center gap-1 text-[11px] text-emerald-400 hover:text-emerald-300"
                                >
                                  JE <ArrowUpRight className="w-3 h-3" />
                                </button>
                              )}
                            </td>
                          </tr>
                        ))}
                        {selectedVendorDisbursements.map((d) => (
                          <tr key={d.id} className="hover:bg-slate-800/40">
                            <td className="py-2 px-3 font-medium text-slate-200">
                              {d.disbursement_type === "CREDIT_CARD"
                                ? "CC Charge"
                                : "Check"}
                            </td>
                            <td className="py-2 px-3 font-mono text-sky-400">
                              {d.doc_number}
                            </td>
                            <td className="py-2 px-3 font-mono text-slate-300">
                              {d.disbursement_date}
                            </td>
                            <td className="py-2 px-3 text-slate-500">—</td>
                            <td className="py-2 px-3">
                              <span className="px-2 py-0.5 rounded text-[10px] font-semibold bg-emerald-500/20 text-emerald-300">
                                Paid ({d.payment_account_code})
                              </span>
                            </td>
                            <td className="py-2 px-3 text-right font-mono text-slate-200">
                              {formatCents(d.total_cents)}
                            </td>
                            <td className="py-2 px-3 text-right font-mono text-slate-500">
                              $0.00
                            </td>
                            <td className="py-2 px-3 text-right">
                              <button
                                onClick={() =>
                                  onInspectJournalEntry(d.journal_entry_id)
                                }
                                className="inline-flex items-center gap-1 text-[11px] text-emerald-400 hover:text-emerald-300"
                              >
                                JE <ArrowUpRight className="w-3 h-3" />
                              </button>
                            </td>
                          </tr>
                        ))}
                        {selectedVendorPurchaseOrders.length === 0 &&
                          selectedVendorBills.length === 0 &&
                          selectedVendorDisbursements.length === 0 && (
                            <tr>
                              <td
                                colSpan={8}
                                className="py-6 text-center text-slate-500"
                              >
                                No purchase orders, bills, or disbursements
                                recorded for this vendor yet.
                              </td>
                            </tr>
                          )}
                      </tbody>
                    </table>
                  </div>
                </div>
              </div>
            )}

            {/* IRS 1099-NEC Summary Card */}
            {report1099 && (
              <div className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <ShieldCheck className="w-4 h-4 text-amber-400" />
                    <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                      IRS Form 1099-NEC Contractor Summary ({report1099.start_date}{" "}
                      to {report1099.end_date} · Threshold{" "}
                      {formatCents(report1099.threshold_cents)})
                    </h3>
                  </div>
                  <span className="text-xs font-mono text-slate-400">
                    Total Eligible Paid:{" "}
                    <strong className="text-emerald-400">
                      {formatCents(report1099.total_1099_disbursed_cents)}
                    </strong>
                  </span>
                </div>

                <div className="overflow-x-auto border border-slate-800 rounded-lg">
                  <table className="w-full text-left border-collapse">
                    <thead>
                      <tr className="bg-slate-950/80 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                        <th className="py-2 px-3">Contractor / Vendor</th>
                        <th className="py-2 px-3">Tax ID (TIN)</th>
                        <th className="py-2 px-3 text-right">Bill Payments</th>
                        <th className="py-2 px-3 text-right">Direct Checks</th>
                        <th className="py-2 px-3 text-right">
                          Total 1099 Paid
                        </th>
                        <th className="py-2 px-3 text-right">
                          1099-NEC Status
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60 text-xs">
                      {report1099.rows
                        .filter(
                          (r) =>
                            r.is_1099_eligible || r.total_1099_payments_cents > 0
                        )
                        .map((row) => (
                          <tr key={row.vendor_id} className="hover:bg-slate-800/40">
                            <td className="py-2 px-3 font-medium text-slate-200">
                              {row.vendor_name}
                            </td>
                            <td className="py-2 px-3 font-mono text-slate-400">
                              {row.tax_id || "MISSING W-9"}
                            </td>
                            <td className="py-2 px-3 text-right font-mono text-slate-300">
                              {formatCents(row.bill_payments_cents)}
                            </td>
                            <td className="py-2 px-3 text-right font-mono text-slate-300">
                              {formatCents(row.direct_checks_cents)}
                            </td>
                            <td className="py-2 px-3 text-right font-mono font-bold text-slate-100">
                              {formatCents(row.total_1099_payments_cents)}
                            </td>
                            <td className="py-2 px-3 text-right">
                              {row.meets_threshold ? (
                                <span className="px-2 py-0.5 rounded text-[10px] font-semibold bg-amber-500/20 text-amber-300 border border-amber-500/40">
                                  FILE 1099-NEC (&ge; $600)
                                </span>
                              ) : (
                                <span className="px-2 py-0.5 rounded text-[10px] font-semibold bg-slate-800 text-slate-400">
                                  Below $600 Threshold
                                </span>
                              )}
                            </td>
                          </tr>
                        ))}
                    </tbody>
                  </table>
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* SUB-TAB: PURCHASE ORDERS (NON-POSTING) */}
      {subTab === "PURCHASE_ORDERS" && (
        <div className="space-y-6">
          <form
            onSubmit={handleCreatePurchaseOrder}
            className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-5"
          >
            {/* QuickBooks Classic Paper-Form Top Ribbon for Purchase Orders */}
            <div className="flex flex-wrap items-center justify-between gap-2 bg-slate-950/80 border border-slate-800 rounded-lg px-3 py-2">
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  disabled={purchaseOrders.length === 0}
                  onClick={() => {
                    if (purchaseOrders.length === 0) return;
                    const nextIdx =
                      poHistoryCursor < purchaseOrders.length - 1
                        ? poHistoryCursor + 1
                        : 0;
                    const target = purchaseOrders[nextIdx];
                    loadPoIntoForm(target, nextIdx);
                    setExpandedPoId(target.id);
                  }}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-slate-900 hover:bg-slate-800 border border-slate-700 text-[11px] font-medium text-slate-200 disabled:opacity-40"
                >
                  <ChevronLeft className="w-3.5 h-3.5" /> Previous
                </button>
                <button
                  type="button"
                  disabled={purchaseOrders.length === 0}
                  onClick={() => {
                    if (purchaseOrders.length === 0) return;
                    const prevIdx =
                      poHistoryCursor > 0
                        ? poHistoryCursor - 1
                        : purchaseOrders.length - 1;
                    const target = purchaseOrders[prevIdx];
                    loadPoIntoForm(target, prevIdx);
                    setExpandedPoId(target.id);
                  }}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-slate-900 hover:bg-slate-800 border border-slate-700 text-[11px] font-medium text-slate-200 disabled:opacity-40"
                >
                  Next <ChevronRight className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setPoHistoryCursor(-1);
                    setPoNumber(`PO-${1001 + purchaseOrders.length}`);
                    setPoDate(todayIsoDate());
                    setPoExpectedDate(todayIsoDate());
                    setPoMemo("");
                    setPoLines([
                      {
                        itemId: "",
                        expenseAccountId:
                          expenseAndAssetAccounts[0]?.account.id || "",
                        description: "",
                        quantity: "1",
                        rateStr: "",
                        customerId: "",
                        className: "",
                      },
                    ]);
                  }}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-slate-900 hover:bg-slate-800 border border-slate-700 text-[11px] font-medium text-emerald-300"
                >
                  <FilePlus2 className="w-3.5 h-3.5" /> New Blank
                </button>
              </div>
              <div className="flex items-center gap-2">
                {poHistoryCursor >= 0 && purchaseOrders[poHistoryCursor] && (
                  <span className="text-[11px] font-mono text-amber-300">
                    Viewing Purchase Order:{" "}
                    {purchaseOrders[poHistoryCursor].po_number} (
                    {purchaseOrders[poHistoryCursor].vendor_name})
                  </span>
                )}
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-4">
              <div>
                <h2 className="text-sm font-bold uppercase tracking-wider text-emerald-400 flex items-center gap-2">
                  <ClipboardList className="w-4 h-4" />
                  Create Purchase Order (Non-Posting Until Received Into Bill)
                </h2>
                <p className="text-xs text-slate-400 mt-0.5">
                  Issue formal vendor purchase orders (`PO-XXXX`) and convert
                  them into Vendor Bills (`Enter Bills`) with 1 click upon
                  receipt.
                </p>
              </div>
              <div className="text-right">
                <div className="text-[10px] uppercase tracking-wider text-slate-400">
                  PO Total
                </div>
                <div className="text-xl font-mono font-bold text-emerald-400">
                  {formatCents(poTotalCents)}
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-5 gap-4">
              <div className="md:col-span-2">
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Vendor *
                </label>
                <ThemedSelect
                  value={poVendorId}
                  onChange={setPoVendorId}
                  options={vendorOptions}
                  placeholder="Select Vendor..."
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  P.O. Number
                </label>
                <input
                  type="text"
                  value={poNumber}
                  onChange={(e) => setPoNumber(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-emerald-400"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  P.O. Date *
                </label>
                <input
                  type="date"
                  value={poDate}
                  onChange={(e) => setPoDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-200"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Expected Delivery
                </label>
                <input
                  type="date"
                  value={poExpectedDate}
                  onChange={(e) => setPoExpectedDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-200"
                />
              </div>
            </div>

            <div>
              <label className="block text-[11px] font-medium text-slate-300 mb-1">
                Vendor Message / Shipping Instructions
              </label>
              <input
                type="text"
                value={poMemo}
                onChange={(e) => setPoMemo(e.target.value)}
                placeholder="Ship via UPS Ground / Net 30 upon receipt..."
                className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200"
              />
            </div>

            <div className="border border-slate-800 rounded-xl overflow-visible">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="bg-slate-950/90 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                    <th className="py-2.5 px-3 w-8">#</th>
                    <th className="py-2.5 px-3 w-52">Item (Optional)</th>
                    <th className="py-2.5 px-3 w-60">Expense / Asset Account *</th>
                    <th className="py-2.5 px-3">Description</th>
                    <th className="py-2.5 px-3 w-24 text-right">Qty</th>
                    <th className="py-2.5 px-3 w-32 text-right">Unit Cost ($)</th>
                    <th className="py-2.5 px-3 w-36">Class</th>
                    <th className="py-2.5 px-3 w-10"></th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 text-xs">
                  {poLines.map((line, idx) => (
                    <tr key={idx} className="bg-slate-900/40">
                      <td className="py-2 px-3 font-mono text-slate-500">
                        {idx + 1}
                      </td>
                      <td className="py-2 px-3">
                        <ThemedSelect
                          value={line.itemId}
                          onChange={(val) => {
                            const selectedItem = items.find((i) => i.id === val);
                            setPoLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? {
                                      ...l,
                                      itemId: val,
                                      description:
                                        selectedItem?.description ||
                                        l.description,
                                      rateStr: selectedItem
                                        ? (
                                            (selectedItem.purchase_cost_cents ||
                                              selectedItem.sales_price_cents) /
                                            100
                                          ).toFixed(2)
                                        : l.rateStr,
                                      expenseAccountId:
                                        selectedItem?.expense_account_id ||
                                        selectedItem?.asset_account_id ||
                                        l.expenseAccountId,
                                    }
                                  : l
                              )
                            );
                          }}
                          options={[
                            { value: "", label: "— Custom Line —" },
                            ...items.map((it) => ({
                              value: it.id,
                              label: it.name,
                              sublabel: it.description,
                            })),
                          ]}
                        />
                      </td>
                      <td className="py-2 px-3">
                        <AccountSelect
                          accounts={expenseAndAssetAccounts}
                          value={line.expenseAccountId}
                          onChange={(val) =>
                            setPoLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, expenseAccountId: val } : l
                              )
                            )
                          }
                        />
                      </td>
                      <td className="py-2 px-3">
                        <input
                          type="text"
                          value={line.description}
                          onChange={(e) =>
                            setPoLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, description: e.target.value }
                                  : l
                              )
                            )
                          }
                          placeholder="Item or service description..."
                          className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs text-slate-200"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <input
                          type="number"
                          step="any"
                          value={line.quantity}
                          onChange={(e) =>
                            setPoLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, quantity: e.target.value }
                                  : l
                              )
                            )
                          }
                          className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <input
                          type="text"
                          value={line.rateStr}
                          onChange={(e) =>
                            setPoLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, rateStr: e.target.value }
                                  : l
                              )
                            )
                          }
                          placeholder="0.00"
                          className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <ThemedSelect
                          value={line.className}
                          onChange={(val) =>
                            setPoLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, className: val } : l
                              )
                            )
                          }
                          options={classOptions}
                        />
                      </td>
                      <td className="py-2 px-3 text-center">
                        {poLines.length > 1 && (
                          <button
                            type="button"
                            onClick={() =>
                              setPoLines((prev) =>
                                prev.filter((_, i) => i !== idx)
                              )
                            }
                            className="text-slate-500 hover:text-rose-400"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <div className="p-3 bg-slate-950/50 border-t border-slate-800 flex items-center justify-between">
                <button
                  type="button"
                  onClick={() =>
                    setPoLines((prev) => [
                      ...prev,
                      {
                        itemId: "",
                        expenseAccountId:
                          expenseAndAssetAccounts[0]?.account.id || "",
                        description: "",
                        quantity: "1",
                        rateStr: "",
                        customerId: "",
                        className: "",
                      },
                    ])
                  }
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200"
                >
                  <Plus className="w-3.5 h-3.5 text-emerald-400" />
                  Add PO Line
                </button>
                <button
                  type="submit"
                  className="px-5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs shadow-lg shadow-emerald-500/10"
                >
                  Save Purchase Order ({formatCents(poTotalCents)})
                </button>
              </div>
            </div>
          </form>

          {/* Purchase Orders Register */}
          <div className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Purchase Orders Register ({filteredPurchaseOrders.length})
                </h3>
                <p className="text-[11px] text-slate-400">
                  Click any purchase order row to open and inspect its line
                  items, or receive open POs into Vendor Bills with 1 click
                </p>
              </div>
              <div className="relative w-72">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={poSearch}
                  onChange={(e) => setPoSearch(e.target.value)}
                  placeholder="Search PO #, vendor, item, memo, status..."
                  className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                />
                {poSearch && (
                  <button
                    type="button"
                    onClick={() => setPoSearch("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300"
                  >
                    <X className="w-3 h-3" />
                  </button>
                )}
              </div>
            </div>

            <div className="overflow-x-auto border border-slate-800 rounded-lg">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="bg-slate-950/80 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                    <th className="py-2.5 px-3">P.O. #</th>
                    <th className="py-2.5 px-3">Vendor</th>
                    <th className="py-2.5 px-3">P.O. Date</th>
                    <th className="py-2.5 px-3">Expected</th>
                    <th className="py-2.5 px-3">Items</th>
                    <th className="py-2.5 px-3">Status</th>
                    <th className="py-2.5 px-3">Memo</th>
                    <th className="py-2.5 px-3 text-right">Total</th>
                    <th className="py-2.5 px-3 text-right">Actions</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 text-xs">
                  {filteredPurchaseOrders.map((po, idx) => {
                    const isExpanded = expandedPoId === po.id;
                    return (
                      <React.Fragment key={po.id}>
                        <tr
                          onClick={() => {
                            setExpandedPoId((prev) =>
                              prev === po.id ? null : po.id
                            );
                            loadPoIntoForm(po, idx);
                          }}
                          className={`cursor-pointer transition-colors ${
                            isExpanded
                              ? "bg-emerald-500/15"
                              : "hover:bg-slate-800/60"
                          }`}
                        >
                          <td className="py-2.5 px-3 font-mono font-semibold text-emerald-400">
                            <div className="flex items-center gap-1.5">
                              {isExpanded ? (
                                <ChevronDown className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                              ) : (
                                <ChevronRight className="w-3.5 h-3.5 text-slate-500 shrink-0" />
                              )}
                              <span>{po.po_number}</span>
                            </div>
                          </td>
                          <td className="py-2.5 px-3 font-medium text-slate-100">
                            {po.vendor_name}
                          </td>
                          <td className="py-2.5 px-3 font-mono text-slate-300">
                            {po.po_date}
                          </td>
                          <td className="py-2.5 px-3 font-mono text-slate-400">
                            {po.expected_date}
                          </td>
                          <td className="py-2.5 px-3">
                            <span className="px-2 py-0.5 rounded bg-slate-800 text-slate-300 font-mono text-[10px]">
                              {po.lines.length}{" "}
                              {po.lines.length === 1 ? "line" : "lines"}
                            </span>
                          </td>
                          <td className="py-2.5 px-3">
                            <span
                              className={`px-2 py-0.5 rounded text-[10px] font-semibold ${
                                po.status === "Received"
                                  ? "bg-emerald-500/20 text-emerald-300"
                                  : "bg-amber-500/20 text-amber-300"
                              }`}
                            >
                              {po.status}
                            </span>
                          </td>
                          <td className="py-2.5 px-3 text-slate-400 truncate max-w-[200px]">
                            {po.memo || "—"}
                          </td>
                          <td className="py-2.5 px-3 text-right font-mono font-bold text-slate-200">
                            {formatCents(po.total_cents)}
                          </td>
                          <td
                            className="py-2.5 px-3 text-right space-x-2"
                            onClick={(e) => e.stopPropagation()}
                          >
                            <button
                              type="button"
                              onClick={() => {
                                setExpandedPoId((prev) =>
                                  prev === po.id ? null : po.id
                                );
                                loadPoIntoForm(po, idx);
                              }}
                              className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-emerald-300 text-[11px] font-medium"
                            >
                              {isExpanded ? "Hide Lines" : "View Lines"}
                            </button>
                            <button
                              type="button"
                              onClick={() => {
                                const v = vendors.find(
                                  (x) => x.id === po.vendor_id
                                );
                                setPrintableDoc({
                                  kind: "VOUCHER",
                                  docTypeTitle: "PURCHASE ORDER",
                                  docNumber: po.po_number,
                                  docDate: po.po_date,
                                  dueOrExpDate: po.expected_date,
                                  dueOrExpLabel: "Expected Delivery",
                                  partyLabel: "Vendor",
                                  partyName: po.vendor_name,
                                  partyAddress: v?.address,
                                  statusBadge: po.status,
                                  memo: po.memo,
                                  subtotalCents: po.total_cents,
                                  totalCents: po.total_cents,
                                  lines: po.lines.map((l) => {
                                    const acct = expenseAndAssetAccounts.find(
                                      (a) =>
                                        a.account.id === l.expense_account_id
                                    );
                                    return {
                                      item:
                                        l.item_name ||
                                        (acct
                                          ? `${acct.account.code} · ${acct.account.name}`
                                          : "Item"),
                                      description: l.description,
                                      qty: String(l.quantity),
                                      rateCents: l.unit_cost_cents,
                                      amountCents: l.amount_cents,
                                    };
                                  }),
                                });
                              }}
                              className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px]"
                            >
                              <Printer className="w-3 h-3" /> Print
                            </button>
                            {po.status !== "Received" && (
                              <>
                                <button
                                  type="button"
                                  onClick={() => handleReceivePoPartial(po, 0.5)}
                                  className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-amber-500/20 text-amber-300 hover:bg-amber-500/30 border border-amber-500/30 text-[11px] font-semibold"
                                  title="Receive 50% partial shipment into a Vendor Bill"
                                >
                                  Receive 50%
                                </button>
                                <button
                                  type="button"
                                  onClick={() => handleReceivePoIntoBill(po)}
                                  className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30 border border-emerald-500/30 text-[11px] font-semibold"
                                >
                                  Receive All{" "}
                                  <ArrowRight className="w-3 h-3" />
                                </button>
                              </>
                            )}
                          </td>
                        </tr>

                        {isExpanded && (
                          <tr className="bg-slate-950/90">
                            <td colSpan={9} className="p-4">
                              <div className="border border-emerald-500/30 rounded-xl bg-slate-900/90 p-4 space-y-3 shadow-lg">
                                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-2.5">
                                  <div>
                                    <div className="flex items-center gap-2">
                                      <span className="text-xs font-bold uppercase tracking-wider text-emerald-400">
                                        Purchase Order {po.po_number} — Line
                                        Items ({po.lines.length})
                                      </span>
                                      <span className="px-2 py-0.5 rounded bg-slate-800 text-[10px] font-mono text-slate-300">
                                        Vendor: {po.vendor_name}
                                      </span>
                                    </div>
                                    {po.memo && (
                                      <p className="text-[11px] text-slate-400 mt-0.5">
                                        Memo: {po.memo}
                                      </p>
                                    )}
                                  </div>
                                  <div className="flex items-center gap-2">
                                    <span className="text-xs font-mono text-slate-300">
                                      PO Total:{" "}
                                      <strong className="text-emerald-400">
                                        {formatCents(po.total_cents)}
                                      </strong>
                                    </span>
                                  </div>
                                </div>

                                <div className="overflow-x-auto border border-slate-800 rounded-lg">
                                  <table className="w-full text-left border-collapse text-xs">
                                    <thead>
                                      <tr className="bg-slate-950/80 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                                        <th className="py-2 px-3 w-12">
                                          Line #
                                        </th>
                                        <th className="py-2 px-3">
                                          Item / SKU
                                        </th>
                                        <th className="py-2 px-3">
                                          Expense / Asset Account
                                        </th>
                                        <th className="py-2 px-3">
                                          Description
                                        </th>
                                        <th className="py-2 px-3 text-right">
                                          Ordered
                                        </th>
                                        <th className="py-2 px-3 text-right">
                                          Received
                                        </th>
                                        <th className="py-2 px-3 text-right">
                                          Unit Cost
                                        </th>
                                        <th className="py-2 px-3">Class</th>
                                        <th className="py-2 px-3 text-right">
                                          Amount
                                        </th>
                                      </tr>
                                    </thead>
                                    <tbody className="divide-y divide-slate-800/60">
                                      {po.lines.map((line) => {
                                        const acct =
                                          expenseAndAssetAccounts.find(
                                            (a) =>
                                              a.account.id ===
                                              line.expense_account_id
                                          );
                                        return (
                                          <tr
                                            key={line.id}
                                            className="hover:bg-slate-800/40"
                                          >
                                            <td className="py-2 px-3 font-mono text-slate-500">
                                              {line.line_number}
                                            </td>
                                            <td className="py-2 px-3 font-mono font-semibold text-emerald-300">
                                              {line.item_name || "—"}
                                            </td>
                                            <td className="py-2 px-3 text-slate-300">
                                              {acct
                                                ? `${acct.account.code} · ${acct.account.name}`
                                                : "Inventory Asset"}
                                            </td>
                                            <td className="py-2 px-3 text-slate-200">
                                              {line.description || "—"}
                                            </td>
                                            <td className="py-2 px-3 text-right font-mono text-slate-200">
                                              {line.quantity}
                                            </td>
                                            <td className="py-2 px-3 text-right font-mono text-emerald-400">
                                              {line.quantity_received ?? 0} /{" "}
                                              {line.quantity}
                                            </td>
                                            <td className="py-2 px-3 text-right font-mono text-slate-300">
                                              {formatCents(
                                                line.unit_cost_cents
                                              )}
                                            </td>
                                            <td className="py-2 px-3 text-slate-400">
                                              {line.class_name || "—"}
                                            </td>
                                            <td className="py-2 px-3 text-right font-mono font-bold text-slate-100">
                                              {formatCents(line.amount_cents)}
                                            </td>
                                          </tr>
                                        );
                                      })}
                                    </tbody>
                                  </table>
                                </div>
                              </div>
                            </td>
                          </tr>
                        )}
                      </React.Fragment>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}

      {/* SUB-TAB 2: ENTER BILLS */}
      {subTab === "BILLS" && (
        <div className="space-y-6">
          <form
            onSubmit={handleCreateBill}
            onKeyDown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
                e.preventDefault();
                void submitBill(e.shiftKey ? "CLOSE" : "NEW");
              }
            }}
            className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-5"
          >
            {/* QuickBooks Classic Paper-Form Top Ribbon */}
            <div className="flex flex-wrap items-center justify-between gap-2 bg-slate-950/80 border border-slate-800 rounded-lg px-3 py-2">
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  disabled={bills.length === 0}
                  onClick={() => {
                    if (bills.length === 0) return;
                    const nextIdx =
                      billHistoryCursor < bills.length - 1
                        ? billHistoryCursor + 1
                        : 0;
                    loadBillIntoForm(bills[nextIdx], nextIdx);
                  }}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-slate-900 hover:bg-slate-800 border border-slate-700 text-[11px] font-medium text-slate-200 disabled:opacity-40"
                >
                  <ChevronLeft className="w-3.5 h-3.5" /> Previous
                </button>
                <button
                  type="button"
                  disabled={bills.length === 0}
                  onClick={() => {
                    if (bills.length === 0) return;
                    const prevIdx =
                      billHistoryCursor > 0
                        ? billHistoryCursor - 1
                        : bills.length - 1;
                    loadBillIntoForm(bills[prevIdx], prevIdx);
                  }}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-slate-900 hover:bg-slate-800 border border-slate-700 text-[11px] font-medium text-slate-200 disabled:opacity-40"
                >
                  Next <ChevronRight className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setBillHistoryCursor(-1);
                    setBillDate(todayIsoDate());
                    setBillDueDate(todayIsoDate());
                    setBillRefNumber("");
                    setBillMemo("");
                  }}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-slate-900 hover:bg-slate-800 border border-slate-700 text-[11px] font-medium text-emerald-300"
                >
                  <FilePlus2 className="w-3.5 h-3.5" /> New Blank
                </button>
              </div>
              <div className="flex items-center gap-2">
                {billHistoryCursor >= 0 && bills[billHistoryCursor] && (
                  <span className="text-[11px] font-mono text-amber-300">
                    Viewing Historical Bill:{" "}
                    {bills[billHistoryCursor].bill_number}
                  </span>
                )}
                <button
                  type="button"
                  onClick={() => {
                    const v = vendors.find((x) => x.id === billVendorId);
                    setPrintableDoc({
                      kind: "VOUCHER",
                      docTypeTitle: "VENDOR BILL",
                      docNumber: billNumber,
                      docDate: billDate,
                      dueOrExpDate: billDueDate,
                      dueOrExpLabel: "Due Date",
                      termsOrMethod: billTerms,
                      termsOrMethodLabel: "Terms",
                      partyLabel: "Vendor",
                      partyName: v?.name || "Vendor",
                      partyAddress: v?.address,
                      memo: billMemo,
                      subtotalCents: billTotalCents,
                      totalCents: billTotalCents,
                      lines: billLines.map((l) => {
                        const acct = expenseAndAssetAccounts.find(
                          (a) => a.account.id === l.expenseAccountId
                        );
                        return {
                          item: acct
                            ? `${acct.account.code} · ${acct.account.name}`
                            : "Expense",
                          description: l.description,
                          amountCents: parseDollarsToCents(l.amountStr || "0"),
                        };
                      }),
                    });
                  }}
                  className="flex items-center gap-1.5 px-3 py-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-[11px] font-semibold text-slate-200"
                >
                  <Printer className="w-3.5 h-3.5 text-emerald-400" /> Print
                  Voucher
                </button>
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-4">
              <div>
                <h2 className="text-sm font-bold uppercase tracking-wider text-emerald-400 flex items-center gap-2">
                  <FileText className="w-4 h-4" />
                  Enter Vendor Bill (Accounts Payable)
                </h2>
                <p className="text-xs text-slate-400 mt-0.5">
                  Automatically debits Expense/COGS/Asset accounts and credits
                  2000 Accounts Payable (A/P)
                </p>
              </div>
              <div className="text-right">
                <div className="text-[10px] uppercase tracking-wider text-slate-400">
                  Amount Due
                </div>
                <div className="text-xl font-mono font-bold text-emerald-400">
                  {formatCents(billTotalCents)}
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-6 gap-4">
              <div className="md:col-span-2">
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Vendor *
                </label>
                <ThemedSelect
                  value={billVendorId}
                  onChange={handleVendorChangeInBill}
                  options={vendorOptions}
                  placeholder="Select Vendor..."
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Bill No.
                </label>
                <input
                  type="text"
                  value={billNumber}
                  onChange={(e) => setBillNumber(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-emerald-400"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Vendor Ref. / Invoice #
                </label>
                <input
                  type="text"
                  value={billRefNumber}
                  onChange={(e) => setBillRefNumber(e.target.value)}
                  placeholder="e.g. AWS-2026-11"
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-200"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Bill Date *
                </label>
                <input
                  type="date"
                  value={billDate}
                  onChange={(e) => {
                    setBillDate(e.target.value);
                    setBillDueDate(computeDueDate(e.target.value, billTerms));
                  }}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-200"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Due Date *
                </label>
                <input
                  type="date"
                  value={billDueDate}
                  onChange={(e) => setBillDueDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-200"
                />
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Terms
                </label>
                <ThemedSelect
                  value={billTerms}
                  onChange={(val) => {
                    setBillTerms(val);
                    setBillDueDate(computeDueDate(billDate, val));
                  }}
                  options={[
                    { value: "Due on Receipt", label: "Due on Receipt" },
                    { value: "Net 15", label: "Net 15" },
                    { value: "Net 30", label: "Net 30" },
                    { value: "Net 45", label: "Net 45" },
                    { value: "Net 60", label: "Net 60" },
                  ]}
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  A/P Liability Account
                </label>
                <AccountSelect
                  accounts={apAccounts}
                  value={billApAccountId}
                  onChange={setBillApAccountId}
                  placeholder="2000 · Accounts Payable (A/P)"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Bill Memo
                </label>
                <input
                  type="text"
                  value={billMemo}
                  onChange={(e) => setBillMemo(e.target.value)}
                  placeholder="Memo for vendor bill & general ledger..."
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200"
                />
              </div>
            </div>

            {/* Expense Lines Table */}
            <div className="border border-slate-800 rounded-xl overflow-visible">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="bg-slate-950/90 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                    <th className="py-2.5 px-3 w-8">#</th>
                    <th className="py-2.5 px-3 w-64">Expense / Asset Account</th>
                    <th className="py-2.5 px-3">Description / Memo</th>
                    <th className="py-2.5 px-3 w-36 text-right">Amount ($)</th>
                    <th className="py-2.5 px-3 w-48">Customer:Job</th>
                    <th className="py-2.5 px-3 w-20 text-center">Billable?</th>
                    <th className="py-2.5 px-3 w-36">Class</th>
                    <th className="py-2.5 px-3 w-10"></th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 text-xs">
                  {billLines.map((line, idx) => (
                    <tr key={idx} className="bg-slate-900/40">
                      <td className="py-2 px-3 font-mono text-slate-500">
                        {idx + 1}
                      </td>
                      <td className="py-2 px-3">
                        <AccountSelect
                          accounts={expenseAndAssetAccounts}
                          value={line.expenseAccountId}
                          onChange={(val) =>
                            setBillLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, expenseAccountId: val } : l
                              )
                            )
                          }
                          placeholder="Select Expense Account..."
                        />
                      </td>
                      <td className="py-2 px-3">
                        <input
                          type="text"
                          value={line.description}
                          onChange={(e) =>
                            setBillLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, description: e.target.value }
                                  : l
                              )
                            )
                          }
                          placeholder="Expense description..."
                          className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs text-slate-200"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <input
                          type="text"
                          value={line.amountStr}
                          onChange={(e) =>
                            setBillLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, amountStr: e.target.value }
                                  : l
                              )
                            )
                          }
                          onKeyDown={(e) => {
                            if (
                              idx === billLines.length - 1 &&
                              e.key === "Tab" &&
                              !e.shiftKey &&
                              parseDollarsToCents(line.amountStr) > 0
                            ) {
                              setBillLines((prev) => [
                                ...prev,
                                {
                                  expenseAccountId:
                                    expenseAndAssetAccounts[0]?.account.id || "",
                                  description: "",
                                  amountStr: "",
                                  customerId: "",
                                  isBillable: false,
                                  className: "",
                                },
                              ]);
                            }
                          }}
                          placeholder="0.00"
                          className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <ThemedSelect
                          value={line.customerId}
                          onChange={(val) =>
                            setBillLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, customerId: val } : l
                              )
                            )
                          }
                          options={customerOptions}
                          placeholder="Customer:Job"
                        />
                      </td>
                      <td className="py-2 px-3 text-center">
                        <input
                          type="checkbox"
                          checked={line.isBillable}
                          onChange={(e) =>
                            setBillLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, isBillable: e.target.checked }
                                  : l
                              )
                            )
                          }
                          className="rounded border-slate-700"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <ThemedSelect
                          value={line.className}
                          onChange={(val) =>
                            setBillLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, className: val } : l
                              )
                            )
                          }
                          options={classOptions}
                          placeholder="Class"
                        />
                      </td>
                      <td className="py-2 px-3 text-center">
                        {billLines.length > 1 && (
                          <button
                            type="button"
                            onClick={() =>
                              setBillLines((prev) =>
                                prev.filter((_, i) => i !== idx)
                              )
                            }
                            className="text-slate-500 hover:text-rose-400"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <div className="p-3 bg-slate-950/50 border-t border-slate-800 flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      setBillLines((prev) => [
                        ...prev,
                        {
                          expenseAccountId:
                            expenseAndAssetAccounts[0]?.account.id || "",
                          description: "",
                          amountStr: "",
                          customerId: "",
                          isBillable: false,
                          className: "",
                        },
                      ])
                    }
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 cursor-pointer"
                  >
                    <Plus className="w-3.5 h-3.5 text-emerald-400" />
                    Add Expense Line
                  </button>
                  <button
                    type="button"
                    onClick={resetBillForm}
                    className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-300 cursor-pointer"
                  >
                    Clear
                  </button>
                </div>

                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => void submitBill("CLOSE")}
                    className="px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-100 font-semibold text-xs cursor-pointer"
                    title="Ctrl+Shift+Enter"
                  >
                    Save &amp; Close
                  </button>
                  <button
                    type="submit"
                    className="px-5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs shadow-lg shadow-emerald-500/10 cursor-pointer"
                    title="Ctrl+Enter"
                  >
                    Save &amp; New ({formatCents(billTotalCents)})
                  </button>
                </div>
              </div>
            </div>
          </form>

          {/* Vendor Bills Register */}
          <div className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Vendor Bills Register ({filteredBills.length})
                </h3>
                <p className="text-[11px] text-slate-400">
                  All recorded vendor bills with real-time payment status and GL
                  journal links
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <div className="relative w-64">
                  <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                  <input
                    type="text"
                    value={billSearch}
                    onChange={(e) => setBillSearch(e.target.value)}
                    placeholder="Search bill #, vendor, ref, memo..."
                    className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                  />
                  {billSearch && (
                    <button
                      type="button"
                      onClick={() => setBillSearch("")}
                      className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                    >
                      <X className="w-3 h-3" />
                    </button>
                  )}
                </div>
                {["ALL", "Open", "Partial", "Paid"].map((st) => (
                  <button
                    key={st}
                    onClick={() => setBillStatusFilter(st)}
                    className={`px-2.5 py-1 rounded text-xs font-semibold ${
                      billStatusFilter === st
                        ? "bg-emerald-500 text-slate-950"
                        : "bg-slate-800 text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {st}
                  </button>
                ))}
              </div>
            </div>

            <div className="overflow-x-auto border border-slate-800 rounded-lg">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="bg-slate-950/80 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                    <th className="py-2.5 px-3">Bill #</th>
                    <th className="py-2.5 px-3">Vendor</th>
                    <th className="py-2.5 px-3">Ref #</th>
                    <th className="py-2.5 px-3">Bill Date</th>
                    <th className="py-2.5 px-3">Due Date</th>
                    <th className="py-2.5 px-3">Status</th>
                    <th className="py-2.5 px-3 text-right">Total</th>
                    <th className="py-2.5 px-3 text-right">Paid</th>
                    <th className="py-2.5 px-3 text-right">Balance Due</th>
                    <th className="py-2.5 px-3 text-right">Actions</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 text-xs">
                  {filteredBills.map((b) => (
                    <tr key={b.id} className="hover:bg-slate-800/40">
                      <td className="py-2.5 px-3 font-mono font-semibold text-emerald-400">
                        {b.bill_number}
                      </td>
                      <td className="py-2.5 px-3 font-medium text-slate-100">
                        {b.vendor_name}
                      </td>
                      <td className="py-2.5 px-3 font-mono text-slate-400">
                        {b.ref_no || "—"}
                      </td>
                      <td className="py-2.5 px-3 font-mono text-slate-300">
                        {b.bill_date}
                      </td>
                      <td className="py-2.5 px-3 font-mono text-slate-300">
                        {b.due_date}
                      </td>
                      <td className="py-2.5 px-3">
                        <span
                          className={`px-2 py-0.5 rounded text-[10px] font-semibold ${
                            b.status === "Paid"
                              ? "bg-emerald-500/20 text-emerald-300"
                              : b.status === "Partial"
                                ? "bg-amber-500/20 text-amber-300"
                                : "bg-sky-500/20 text-sky-300"
                          }`}
                        >
                          {b.status}
                        </span>
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono text-slate-200">
                        {formatCents(b.total_cents)}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono text-emerald-400">
                        {formatCents(b.amount_paid_cents)}
                      </td>
                      <td className="py-2.5 px-3 text-right font-mono font-bold text-amber-400">
                        {formatCents(b.balance_due_cents)}
                      </td>
                      <td className="py-2.5 px-3 text-right space-x-2">
                        <button
                          type="button"
                          onClick={() =>
                            setAttachmentTarget({
                              entityType: "VENDOR_BILL",
                              entityId: b.id,
                            })
                          }
                          className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px]"
                          title="Manage Bill Attachments"
                        >
                          <Paperclip className="w-3 h-3" /> Attach
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            const v = vendors.find((x) => x.id === b.vendor_id);
                            setPrintableDoc({
                              kind: "VOUCHER",
                              docTypeTitle: "VENDOR BILL",
                              docNumber: b.bill_number,
                              docDate: b.bill_date,
                              dueOrExpDate: b.due_date,
                              dueOrExpLabel: "Due Date",
                              termsOrMethod: b.terms,
                              termsOrMethodLabel: "Terms",
                              partyLabel: "Vendor",
                              partyName: b.vendor_name,
                              partyAddress: v?.address,
                              statusBadge: b.status,
                              memo: b.memo,
                              subtotalCents: b.total_cents,
                              totalCents: b.total_cents,
                              paidOrAppliedCents: b.amount_paid_cents,
                              balanceDueCents: b.balance_due_cents,
                              lines: b.lines.map((l) => ({
                                item: `${l.expense_account_code} · ${l.expense_account_name}`,
                                description: l.description,
                                amountCents: l.amount_cents,
                              })),
                            });
                          }}
                          className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px]"
                        >
                          <Printer className="w-3 h-3" /> Print
                        </button>
                        {b.balance_due_cents > 0 && (
                          <button
                            onClick={() => {
                              setSelectedBillAmounts({
                                [b.id]: (b.balance_due_cents / 100).toFixed(2),
                              });
                              setSubTab("PAY_BILLS");
                            }}
                            className="px-2 py-0.5 rounded bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30 text-[11px] font-semibold"
                          >
                            Pay Bill
                          </button>
                        )}
                        {b.journal_entry_id && (
                          <button
                            onClick={() =>
                              onInspectJournalEntry(b.journal_entry_id!)
                            }
                            className="inline-flex items-center gap-0.5 text-[11px] text-slate-400 hover:text-emerald-300"
                          >
                            JE <ArrowUpRight className="w-3 h-3" />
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
      )}

      {/* SUB-TAB 3: PAY BILLS */}
      {subTab === "PAY_BILLS" && (
        <div className="space-y-6">
          <form
            onSubmit={handlePaySelectedBills}
            className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-5"
          >
            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-4">
              <div>
                <h2 className="text-sm font-bold uppercase tracking-wider text-emerald-400 flex items-center gap-2">
                  <FileCheck2 className="w-4 h-4" />
                  Pay Bills (Accounts Payable Settlement)
                </h2>
                <p className="text-xs text-slate-400 mt-0.5">
                  Select open bills to pay in full or partially via Check, ACH,
                  or Corporate Credit Card
                </p>
              </div>
              <div className="flex items-center gap-4">
                <div className="w-60">
                  <ThemedSelect
                    value={payVendorFilter}
                    onChange={setPayVendorFilter}
                    options={[
                      { value: "ALL", label: "All Vendors with Open Bills" },
                      ...vendors.map((v) => ({
                        value: v.id,
                        label: v.name,
                      })),
                    ]}
                  />
                </div>
                <div className="text-right">
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    Total Selected to Pay
                  </div>
                  <div className="text-xl font-mono font-bold text-emerald-400">
                    {formatCents(totalSelectedToPayCents)}
                  </div>
                </div>
              </div>
            </div>

            {/* Open Bills Table */}
            <div className="overflow-x-auto border border-slate-800 rounded-xl">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="bg-slate-950/90 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                    <th className="py-2.5 px-3 w-10 text-center">Pay</th>
                    <th className="py-2.5 px-3">Date Due</th>
                    <th className="py-2.5 px-3">Vendor</th>
                    <th className="py-2.5 px-3">Bill # / Ref</th>
                    <th className="py-2.5 px-3">Terms</th>
                    <th className="py-2.5 px-3 text-right">Original Total</th>
                    <th className="py-2.5 px-3 text-right">Amt. Due</th>
                    <th className="py-2.5 px-3 w-40 text-right">
                      Amt. to Pay ($)
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 text-xs">
                  {openBillsToPay.map((b) => {
                    const isChecked = selectedBillAmounts[b.id] !== undefined;
                    return (
                      <tr
                        key={b.id}
                        className={
                          isChecked
                            ? "bg-emerald-500/10"
                            : "hover:bg-slate-800/40"
                        }
                      >
                        <td className="py-2.5 px-3 text-center">
                          <input
                            type="checkbox"
                            checked={isChecked}
                            onChange={() => toggleSelectBillForPayment(b)}
                            className="rounded border-slate-700"
                          />
                        </td>
                        <td className="py-2.5 px-3 font-mono text-slate-200">
                          {b.due_date}
                        </td>
                        <td className="py-2.5 px-3 font-semibold text-slate-100">
                          {b.vendor_name}
                        </td>
                        <td className="py-2.5 px-3 font-mono text-emerald-400">
                          {b.bill_number}
                          {b.ref_no ? ` (${b.ref_no})` : ""}
                        </td>
                        <td className="py-2.5 px-3 text-slate-400">
                          {b.terms}
                        </td>
                        <td className="py-2.5 px-3 text-right font-mono text-slate-300">
                          {formatCents(b.total_cents)}
                        </td>
                        <td className="py-2.5 px-3 text-right font-mono font-bold text-amber-400">
                          {formatCents(b.balance_due_cents)}
                        </td>
                        <td className="py-2.5 px-3">
                          <input
                            type="text"
                            value={selectedBillAmounts[b.id] ?? ""}
                            onChange={(e) =>
                              setSelectedBillAmounts((prev) => ({
                                ...prev,
                                [b.id]: e.target.value,
                              }))
                            }
                            placeholder="0.00"
                            className="w-full px-2.5 py-1 rounded bg-slate-950 border border-slate-700 text-xs font-mono text-right text-emerald-300"
                          />
                        </td>
                      </tr>
                    );
                  })}
                  {openBillsToPay.length === 0 && (
                    <tr>
                      <td
                        colSpan={8}
                        className="py-8 text-center text-slate-500"
                      >
                        All vendor bills are paid in full!
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>

            {/* Payment Method & Bank/CC Account Bar */}
            <div className="grid grid-cols-1 md:grid-cols-5 gap-4 pt-2">
              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Payment Date *
                </label>
                <input
                  type="date"
                  value={payDate}
                  onChange={(e) => setPayDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-200"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Payment Method
                </label>
                <ThemedSelect
                  value={payMethod}
                  onChange={setPayMethod}
                  options={[
                    { value: "Check", label: "Check" },
                    { value: "ACH", label: "ACH / EFT Bank Transfer" },
                    { value: "Wire", label: "Wire Transfer" },
                    { value: "Credit Card", label: "Credit Card" },
                  ]}
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Check / Ref. No.
                </label>
                <input
                  type="text"
                  value={payRefNumber}
                  onChange={(e) => setPayRefNumber(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-emerald-400"
                />
              </div>

              <div className="md:col-span-2">
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Payment Account (Bank or Credit Card) *
                </label>
                <AccountSelect
                  accounts={paymentAccounts}
                  value={payAccountId}
                  onChange={setPayAccountId}
                  placeholder="Select Bank or Credit Card..."
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-4 pt-2 border-t border-slate-800">
              <input
                type="text"
                value={payMemo}
                onChange={(e) => setPayMemo(e.target.value)}
                placeholder="Optional payment stub memo..."
                className="flex-1 min-w-[260px] px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200"
              />
              <button
                type="submit"
                className="px-5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs shadow-lg shadow-emerald-500/10"
              >
                Pay Selected Bills ({formatCents(totalSelectedToPayCents)})
              </button>
            </div>
          </form>

          {/* Bill Payment History */}
          <div className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Bill Payment History ({filteredBillPayments.length})
              </h3>
              <div className="relative w-72">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={payBillSearch}
                  onChange={(e) => setPayBillSearch(e.target.value)}
                  placeholder="Search open bills or payment history..."
                  className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                />
                {payBillSearch && (
                  <button
                    type="button"
                    onClick={() => setPayBillSearch("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                  >
                    <X className="w-3 h-3" />
                  </button>
                )}
              </div>
            </div>
            <div className="overflow-x-auto border border-slate-800 rounded-lg">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="bg-slate-950/80 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                    <th className="py-2 px-3">Payment #</th>
                    <th className="py-2 px-3">Date</th>
                    <th className="py-2 px-3">Method / Ref</th>
                    <th className="py-2 px-3">Paid From Account</th>
                    <th className="py-2 px-3">Bills Applied</th>
                    <th className="py-2 px-3 text-right">Total Paid</th>
                    <th className="py-2 px-3 text-right">GL Audit</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 text-xs">
                  {filteredBillPayments.map((p) => (
                    <tr key={p.id} className="hover:bg-slate-800/40">
                      <td className="py-2 px-3 font-mono font-semibold text-emerald-400">
                        {p.payment_number}
                      </td>
                      <td className="py-2 px-3 font-mono text-slate-300">
                        {p.payment_date}
                      </td>
                      <td className="py-2 px-3 text-slate-200">
                        {p.payment_method}{" "}
                        <span className="font-mono text-slate-400">
                          {p.reference_number}
                        </span>
                      </td>
                      <td className="py-2 px-3 text-slate-300">
                        {p.payment_account_name}
                      </td>
                      <td className="py-2 px-3 text-slate-300">
                        {p.allocations
                          .map(
                            (a) =>
                              `${a.bill_number} (${a.vendor_name}: ${formatCents(a.applied_cents)})`
                          )
                          .join(", ")}
                      </td>
                      <td className="py-2 px-3 text-right font-mono font-bold text-emerald-400">
                        {formatCents(p.total_amount_cents)}
                      </td>
                      <td className="py-2 px-3 text-right space-x-2">
                        <button
                          type="button"
                          onClick={() => {
                            const firstVendorName =
                              p.allocations[0]?.vendor_name || "Vendor";
                            const v = vendors.find(
                              (x) => x.name === firstVendorName
                            );
                            setPrintableDoc({
                              kind: "CHECK",
                              checkNumber:
                                p.reference_number || p.payment_number,
                              checkDate: p.payment_date,
                              bankAccountName: p.payment_account_name,
                              payeeName: firstVendorName,
                              payeeAddress: v?.address,
                              amountCents: p.total_amount_cents,
                              memo:
                                p.memo ||
                                `Payment of ${p.allocations.map((a) => a.bill_number).join(", ")}`,
                              stubLines: p.allocations.map((a) => ({
                                refNumber: a.bill_number,
                                description: `Bill payment for ${a.vendor_name}`,
                                amountCents: a.applied_cents,
                              })),
                            });
                          }}
                          className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px]"
                        >
                          <Printer className="w-3 h-3" /> Print Check
                        </button>
                        <button
                          onClick={() =>
                            onInspectJournalEntry(p.journal_entry_id)
                          }
                          className="inline-flex items-center gap-1 text-[11px] text-emerald-400 hover:text-emerald-300"
                        >
                          JE <ArrowUpRight className="w-3 h-3" />
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}

      {/* SUB-TAB: VENDOR CREDITS */}
      {subTab === "VENDOR_CREDITS" && (
        <div className="space-y-6">
          <form
            onSubmit={handleCreateVendorCredit}
            className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-5"
          >
            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-4">
              <div>
                <h2 className="text-sm font-bold uppercase tracking-wider text-emerald-400 flex items-center gap-2">
                  <FileMinus className="w-4 h-4" />
                  Enter Vendor Credit (`VC-XXXX`)
                </h2>
                <p className="text-xs text-slate-400 mt-0.5">
                  Automatically debits 2000 Accounts Payable (A/P) and credits
                  Expense/COGS/Asset accounts; apply directly to open vendor
                  bills.
                </p>
              </div>
              <div className="text-right">
                <div className="text-[10px] uppercase tracking-wider text-slate-400">
                  Vendor Credit Amount
                </div>
                <div className="text-xl font-mono font-bold text-emerald-400">
                  {formatCents(vcTotalCents)}
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-5 gap-4">
              <div className="md:col-span-2">
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Vendor *
                </label>
                <ThemedSelect
                  value={vcVendorId}
                  onChange={setVcVendorId}
                  options={vendorOptions}
                  placeholder="Select Vendor..."
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Credit No.
                </label>
                <input
                  type="text"
                  value={vcNumber}
                  onChange={(e) => setVcNumber(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-emerald-400"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Credit Date *
                </label>
                <input
                  type="date"
                  value={vcDate}
                  onChange={(e) => setVcDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-200"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Vendor RMA / Ref #
                </label>
                <input
                  type="text"
                  value={vcRefNo}
                  onChange={(e) => setVcRefNo(e.target.value)}
                  placeholder="e.g. RMA-4490"
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-200"
                />
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  A/P Liability Account
                </label>
                <AccountSelect
                  accounts={apAccounts}
                  value={vcApAccountId}
                  onChange={setVcApAccountId}
                />
              </div>
              <div>
                <label className="block text-[11px] font-medium text-slate-300 mb-1">
                  Memo
                </label>
                <input
                  type="text"
                  value={vcMemo}
                  onChange={(e) => setVcMemo(e.target.value)}
                  placeholder="Reason for vendor credit..."
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200"
                />
              </div>
            </div>

            <div className="border border-slate-800 rounded-xl overflow-visible">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="bg-slate-950/90 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                    <th className="py-2.5 px-3 w-8">#</th>
                    <th className="py-2.5 px-3 w-64">Expense / Asset Account</th>
                    <th className="py-2.5 px-3">Description / Memo</th>
                    <th className="py-2.5 px-3 w-36 text-right">Amount ($)</th>
                    <th className="py-2.5 px-3 w-48">Customer:Job</th>
                    <th className="py-2.5 px-3 w-36">Class</th>
                    <th className="py-2.5 px-3 w-10"></th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 text-xs">
                  {vcLines.map((line, idx) => (
                    <tr key={idx} className="bg-slate-900/40">
                      <td className="py-2 px-3 font-mono text-slate-500">
                        {idx + 1}
                      </td>
                      <td className="py-2 px-3">
                        <AccountSelect
                          accounts={expenseAndAssetAccounts}
                          value={line.expenseAccountId}
                          onChange={(val) =>
                            setVcLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, expenseAccountId: val } : l
                              )
                            )
                          }
                        />
                      </td>
                      <td className="py-2 px-3">
                        <input
                          type="text"
                          value={line.description}
                          onChange={(e) =>
                            setVcLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, description: e.target.value }
                                  : l
                              )
                            )
                          }
                          placeholder="Credit line description..."
                          className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs text-slate-200"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <input
                          type="text"
                          value={line.amountStr}
                          onChange={(e) =>
                            setVcLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, amountStr: e.target.value }
                                  : l
                              )
                            )
                          }
                          placeholder="0.00"
                          className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <ThemedSelect
                          value={line.customerId}
                          onChange={(val) =>
                            setVcLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, customerId: val } : l
                              )
                            )
                          }
                          options={customerOptions}
                        />
                      </td>
                      <td className="py-2 px-3">
                        <ThemedSelect
                          value={line.className}
                          onChange={(val) =>
                            setVcLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, className: val } : l
                              )
                            )
                          }
                          options={classOptions}
                        />
                      </td>
                      <td className="py-2 px-3 text-center">
                        {vcLines.length > 1 && (
                          <button
                            type="button"
                            onClick={() =>
                              setVcLines((prev) =>
                                prev.filter((_, i) => i !== idx)
                              )
                            }
                            className="text-slate-500 hover:text-rose-400"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <div className="p-3 bg-slate-950/50 border-t border-slate-800 flex items-center justify-between">
                <button
                  type="button"
                  onClick={() =>
                    setVcLines((prev) => [
                      ...prev,
                      {
                        expenseAccountId:
                          expenseAndAssetAccounts[0]?.account.id || "",
                        description: "",
                        amountStr: "",
                        customerId: "",
                        className: "",
                      },
                    ])
                  }
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200"
                >
                  <Plus className="w-3.5 h-3.5 text-emerald-400" />
                  Add Credit Line
                </button>
                <button
                  type="submit"
                  className="px-5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs shadow-lg shadow-emerald-500/10"
                >
                  Save & Post Vendor Credit ({formatCents(vcTotalCents)})
                </button>
              </div>
            </div>
          </form>

          {/* Vendor Credits Register */}
          <div className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Vendor Credits Register ({filteredVendorCredits.length})
                </h3>
                <p className="text-[11px] text-slate-400">
                  Apply open vendor credits directly against open vendor bills
                </p>
              </div>
              <div className="relative w-72">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={vcSearch}
                  onChange={(e) => setVcSearch(e.target.value)}
                  placeholder="Search VC #, vendor, ref, memo..."
                  className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                />
                {vcSearch && (
                  <button
                    type="button"
                    onClick={() => setVcSearch("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300"
                  >
                    <X className="w-3 h-3" />
                  </button>
                )}
              </div>
            </div>

            <div className="overflow-x-auto border border-slate-800 rounded-lg">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="bg-slate-950/80 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                    <th className="py-2.5 px-3">Credit #</th>
                    <th className="py-2.5 px-3">Vendor</th>
                    <th className="py-2.5 px-3">Date</th>
                    <th className="py-2.5 px-3">Ref #</th>
                    <th className="py-2.5 px-3">Status</th>
                    <th className="py-2.5 px-3 text-right">Total</th>
                    <th className="py-2.5 px-3 text-right">Remaining Credit</th>
                    <th className="py-2.5 px-3 text-right">Apply to Open Bill</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 text-xs">
                  {filteredVendorCredits.map((vc) => {
                    const vendorOpenBills = bills.filter(
                      (b) =>
                        b.vendor_id === vc.vendor_id &&
                        (b.status === "Open" || b.status === "Partial") &&
                        b.balance_due_cents > 0
                    );
                    return (
                      <tr key={vc.id} className="hover:bg-slate-800/40">
                        <td className="py-2.5 px-3 font-mono font-semibold text-emerald-400">
                          {vc.credit_number}
                        </td>
                        <td className="py-2.5 px-3 font-medium text-slate-100">
                          {vc.vendor_name}
                        </td>
                        <td className="py-2.5 px-3 font-mono text-slate-300">
                          {vc.credit_date}
                        </td>
                        <td className="py-2.5 px-3 font-mono text-slate-400">
                          {vc.ref_no || "—"}
                        </td>
                        <td className="py-2.5 px-3">
                          <span
                            className={`px-2 py-0.5 rounded text-[10px] font-semibold ${
                              vc.status === "Applied"
                                ? "bg-emerald-500/20 text-emerald-300"
                                : "bg-amber-500/20 text-amber-300"
                            }`}
                          >
                            {vc.status}
                          </span>
                        </td>
                        <td className="py-2.5 px-3 text-right font-mono text-slate-200">
                          {formatCents(vc.total_cents)}
                        </td>
                        <td className="py-2.5 px-3 text-right font-mono font-bold text-amber-400">
                          {formatCents(vc.remaining_credit_cents)}
                        </td>
                        <td className="py-2.5 px-3 text-right">
                          <div className="inline-flex items-center justify-end gap-2">
                            {vc.remaining_credit_cents > 0 &&
                              vendorOpenBills.length > 0 && (
                                <>
                                  <div className="w-44 text-left">
                                    <ThemedSelect
                                      value={
                                        applyCreditTargetBillMap[vc.id] ||
                                        vendorOpenBills[0].id
                                      }
                                      onChange={(val) =>
                                        setApplyCreditTargetBillMap((prev) => ({
                                          ...prev,
                                          [vc.id]: val,
                                        }))
                                      }
                                      options={vendorOpenBills.map((b) => ({
                                        value: b.id,
                                        label: `${b.bill_number} (${formatCents(b.balance_due_cents)})`,
                                      }))}
                                    />
                                  </div>
                                  <button
                                    type="button"
                                    onClick={() => handleApplyVendorCredit(vc)}
                                    className="px-2.5 py-1 rounded bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30 border border-emerald-500/30 text-[11px] font-semibold"
                                  >
                                    Apply Credit
                                  </button>
                                </>
                              )}
                            {vc.journal_entry_id && (
                              <button
                                type="button"
                                onClick={() =>
                                  onInspectJournalEntry(vc.journal_entry_id!)
                                }
                                className="inline-flex items-center gap-0.5 text-[11px] text-slate-400 hover:text-emerald-300"
                              >
                                JE <ArrowUpRight className="w-3 h-3" />
                              </button>
                            )}
                          </div>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}

      {/* SUB-TAB 4: WRITE CHECKS (PAPER CHECK FACE) & ENTER CREDIT CARD CHARGES */}
      {subTab === "CHECKS_CC" && (() => {
        const selectedDisbAcct = accounts.find(
          (a) => a.account.id === disbPaymentAccountId
        );
        return (
        <div className="space-y-6">
          <form
            onSubmit={handleCreateDisbursement}
            onKeyDown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
                e.preventDefault();
                void submitDisbursement(e.shiftKey ? "CLOSE" : "NEW");
              }
            }}
            className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-5"
          >
            {/* Mode Toggle & Payment Account Bar */}
            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-4">
              <div className="flex items-center gap-2.5">
                <button
                  type="button"
                  onClick={() => {
                    setDisbType("CHECK");
                    if (bankAccounts.length > 0) {
                      setDisbPaymentAccountId(bankAccounts[0].account.id);
                    }
                  }}
                  className={`flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-bold transition-all cursor-pointer ${
                    disbType === "CHECK"
                      ? "bg-emerald-500 text-slate-950"
                      : "bg-slate-800 text-slate-300 hover:bg-slate-700"
                  }`}
                >
                  <Landmark className="w-4 h-4" />
                  Write Checks (Bank Account)
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setDisbType("CREDIT_CARD");
                    if (creditCardAccounts.length > 0) {
                      setDisbPaymentAccountId(creditCardAccounts[0].account.id);
                    }
                  }}
                  className={`flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-bold transition-all cursor-pointer ${
                    disbType === "CREDIT_CARD"
                      ? "bg-emerald-500 text-slate-950"
                      : "bg-slate-800 text-slate-300 hover:bg-slate-700"
                  }`}
                >
                  <CreditCard className="w-4 h-4" />
                  Enter Credit Card Charges
                </button>
              </div>

              <div className="flex flex-wrap items-center gap-4">
                <div className="w-64">
                  <AccountSelect
                    accounts={
                      disbType === "CREDIT_CARD"
                        ? creditCardAccounts
                        : bankAccounts
                    }
                    value={disbPaymentAccountId}
                    onChange={setDisbPaymentAccountId}
                    placeholder={
                      disbType === "CREDIT_CARD"
                        ? "Credit Card Account *"
                        : "Bank Account *"
                    }
                  />
                </div>
                {selectedDisbAcct && (
                  <div className="text-right">
                    <div className="text-[10px] uppercase tracking-wider text-slate-400">
                      Ending Balance
                    </div>
                    <div className="text-sm font-mono font-bold text-sky-400 tabular-nums">
                      {formatCents(selectedDisbAcct.balance_cents)}
                    </div>
                  </div>
                )}
              </div>
            </div>

            {disbType === "CHECK" ? (
              /* AUTHENTIC PAPER CHECK METAPHOR */
              <div className="qb-check-face rounded-xl p-5 space-y-4">
                {/* Check Top Row: Drawer Company & Bank | Check No. & Date */}
                <div className="flex flex-wrap items-start justify-between gap-4">
                  <div>
                    <div className="text-sm font-extrabold tracking-wide uppercase">
                      {company?.name || "Ledger Desktop Company"}
                    </div>
                    <div className="text-[11px] opacity-75">
                      {selectedDisbAcct
                        ? `${selectedDisbAcct.account.code} · ${selectedDisbAcct.account.name}`
                        : "Operating Checking Account"}
                    </div>
                  </div>

                  <div className="flex flex-wrap items-end gap-4">
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-[11px] font-bold tracking-wider uppercase opacity-75">
                          NO.
                        </span>
                        <input
                          type="text"
                          value={disbRefNumber}
                          onChange={(e) => setDisbRefNumber(e.target.value)}
                          className="qb-check-underline w-28 font-mono text-sm font-bold text-right py-0.5"
                        />
                      </div>
                      <label className="mt-1.5 inline-flex items-center gap-1.5 text-[11px] opacity-85 cursor-pointer">
                        <input
                          type="checkbox"
                          checked={disbToBePrinted}
                          onChange={(e) => setDisbToBePrinted(e.target.checked)}
                          className="rounded border-slate-500 text-emerald-500"
                        />
                        To Be Printed (Queue)
                      </label>
                    </div>

                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-[11px] font-bold tracking-wider uppercase opacity-75">
                          DATE
                        </span>
                        <input
                          type="date"
                          value={disbDate}
                          onChange={(e) => setDisbDate(e.target.value)}
                          className="qb-check-underline font-mono text-xs py-0.5"
                        />
                      </div>
                    </div>
                  </div>
                </div>

                {/* Middle Row: PAY TO THE ORDER OF + Vendor Picker + Boxed $ Amount */}
                <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 items-end pt-1">
                  <div className="lg:col-span-9 flex flex-wrap items-end gap-3">
                    <span className="text-[10px] font-bold uppercase tracking-wider leading-tight w-24 shrink-0 opacity-80">
                      Pay to the
                      <br />
                      Order of
                    </span>
                    <div className="w-52 shrink-0">
                      <ThemedSelect
                        value={disbVendorId}
                        onChange={(val) => {
                          setDisbVendorId(val);
                          const v = vendors.find((x) => x.id === val);
                          if (v) {
                            setDisbPayeeName(v.name);
                            if (v.default_expense_account_id) {
                              setDisbLines((prev) =>
                                prev.map((l, i) =>
                                  i === 0
                                    ? {
                                        ...l,
                                        expenseAccountId:
                                          v.default_expense_account_id!,
                                      }
                                    : l
                                )
                              );
                            }
                          }
                        }}
                        options={[
                          { value: "", label: "— Select Vendor —" },
                          ...vendorOptions,
                        ]}
                      />
                    </div>
                    <input
                      type="text"
                      value={disbPayeeName}
                      onChange={(e) => setDisbPayeeName(e.target.value)}
                      placeholder="Payee name printed on check..."
                      className="qb-check-underline flex-1 min-w-[200px] text-sm font-semibold py-1"
                    />
                  </div>

                  <div className="lg:col-span-3 flex items-center justify-end gap-2">
                    <span className="text-base font-bold opacity-80">$</span>
                    <div className="flex-1 min-w-[140px] px-3 py-1.5 rounded bg-white/80 dark:bg-slate-950/80 border border-slate-500/50 text-right font-mono text-base font-extrabold text-emerald-700 dark:text-emerald-400 tabular-nums">
                      {(disbTotalCents / 100).toFixed(2)}
                    </div>
                  </div>
                </div>

                {/* Written Legal Amount Line */}
                <div className="flex items-end gap-3 pt-1">
                  <div className="flex-1 qb-check-underline py-1 text-xs font-semibold italic tracking-wide min-h-[26px]">
                    {amountCentsToCheckWords(disbTotalCents)}
                  </div>
                  <span className="text-[10px] font-bold uppercase tracking-widest opacity-75 shrink-0">
                    DOLLARS
                  </span>
                </div>

                {/* Bottom Row: MEMO Underline + Signature Line aligned just above MICR */}
                <div className="grid grid-cols-1 md:grid-cols-12 gap-6 items-start pt-5">
                  <div className="md:col-span-7 flex items-end gap-2">
                    <span className="text-[10px] font-bold uppercase tracking-wider opacity-75 pb-1 shrink-0">
                      MEMO
                    </span>
                    <input
                      type="text"
                      value={disbMemo}
                      onChange={(e) => setDisbMemo(e.target.value)}
                      placeholder="Memo printed on check stub..."
                      className="qb-check-underline flex-1 text-xs h-7 py-1"
                    />
                  </div>
                  <div className="md:col-span-5 text-center">
                    <div className="border-b border-slate-500/60 h-7 flex items-end justify-center pb-1 text-xs italic opacity-75">
                      {company?.name || "Authorized Signature"}
                    </div>
                    <div className="text-[9px] uppercase tracking-widest opacity-60 mt-1">
                      Authorized Signature
                    </div>
                  </div>
                </div>

                {/* Decorative MICR Line */}
                <div className="mt-1 pt-1.5 border-t border-emerald-500/20 flex items-center justify-between text-[11px] font-mono tracking-[0.22em] opacity-55 select-none">
                  <span>
                    ⑆{String(disbRefNumber || "1001").replace(/[^0-9]/g, "").padStart(6, "0")}⑆{" "}
                    ⑈021000021⑈ 0000104829⑆
                  </span>
                  <span className="tracking-normal font-sans text-[10px]">
                    Press Tab in last Amount to add split line
                  </span>
                </div>
              </div>
            ) : (
              /* CREDIT CARD CHARGE SLIP */
              <div className="qb-invoice-box rounded-xl p-4 space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-4">
                  <div>
                    <div className="text-xs font-bold uppercase tracking-wider text-purple-400">
                      Credit Card Charge / Receipt
                    </div>
                    <div className="text-[11px] text-slate-400">
                      Debits Expense/Asset splits and credits{" "}
                      {selectedDisbAcct?.account.name || "Credit Card Liability"}
                    </div>
                  </div>
                  <div className="text-right">
                    <div className="text-[10px] uppercase tracking-wider text-slate-400">
                      Charge Total
                    </div>
                    <div className="text-xl font-mono font-bold text-emerald-400 tabular-nums">
                      {formatCents(disbTotalCents)}
                    </div>
                  </div>
                </div>

                <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
                  <div>
                    <label className="block text-[11px] font-medium text-slate-300 mb-1">
                      Select Vendor (Optional)
                    </label>
                    <ThemedSelect
                      value={disbVendorId}
                      onChange={(val) => {
                        setDisbVendorId(val);
                        const v = vendors.find((x) => x.id === val);
                        if (v) {
                          setDisbPayeeName(v.name);
                          if (v.default_expense_account_id) {
                            setDisbLines((prev) =>
                              prev.map((l, i) =>
                                i === 0
                                  ? {
                                      ...l,
                                      expenseAccountId:
                                        v.default_expense_account_id!,
                                    }
                                  : l
                              )
                            );
                          }
                        }
                      }}
                      options={[
                        { value: "", label: "— Custom Merchant —" },
                        ...vendorOptions,
                      ]}
                    />
                  </div>
                  <div>
                    <label className="block text-[11px] font-medium text-slate-300 mb-1">
                      Purchased From *
                    </label>
                    <input
                      type="text"
                      value={disbPayeeName}
                      onChange={(e) => setDisbPayeeName(e.target.value)}
                      placeholder="Merchant name..."
                      className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                    />
                  </div>
                  <div>
                    <label className="block text-[11px] font-medium text-slate-300 mb-1">
                      Ref / Receipt #
                    </label>
                    <input
                      type="text"
                      value={disbRefNumber}
                      onChange={(e) => setDisbRefNumber(e.target.value)}
                      className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-emerald-400"
                    />
                  </div>
                  <div>
                    <label className="block text-[11px] font-medium text-slate-300 mb-1">
                      Date *
                    </label>
                    <input
                      type="date"
                      value={disbDate}
                      onChange={(e) => setDisbDate(e.target.value)}
                      className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-200"
                    />
                  </div>
                </div>

                <div>
                  <label className="block text-[11px] font-medium text-slate-300 mb-1">
                    Memo
                  </label>
                  <input
                    type="text"
                    value={disbMemo}
                    onChange={(e) => setDisbMemo(e.target.value)}
                    placeholder="Memo printed on statement..."
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200"
                  />
                </div>
              </div>
            )}

            {/* Expense Split Table */}
            <div className="border border-slate-800 rounded-xl overflow-visible">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="bg-slate-950/90 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                    <th className="py-2.5 px-3 w-8">#</th>
                    <th className="py-2.5 px-3 w-64">Expense / Asset Account</th>
                    <th className="py-2.5 px-3">Memo / Description</th>
                    <th className="py-2.5 px-3 w-36 text-right">Amount ($)</th>
                    <th className="py-2.5 px-3 w-48">Customer:Job</th>
                    <th className="py-2.5 px-3 w-20 text-center">Billable?</th>
                    <th className="py-2.5 px-3 w-36">Class</th>
                    <th className="py-2.5 px-3 w-10"></th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 text-xs">
                  {disbLines.map((line, idx) => (
                    <tr key={idx} className="bg-slate-900/40">
                      <td className="py-2 px-3 font-mono text-slate-500">
                        {idx + 1}
                      </td>
                      <td className="py-2 px-3">
                        <AccountSelect
                          accounts={expenseAndAssetAccounts}
                          value={line.expenseAccountId}
                          onChange={(val) =>
                            setDisbLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, expenseAccountId: val } : l
                              )
                            )
                          }
                        />
                      </td>
                      <td className="py-2 px-3">
                        <input
                          type="text"
                          value={line.description}
                          onChange={(e) =>
                            setDisbLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, description: e.target.value }
                                  : l
                              )
                            )
                          }
                          placeholder="Line description..."
                          className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs text-slate-200"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <input
                          type="text"
                          value={line.amountStr}
                          onChange={(e) =>
                            setDisbLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, amountStr: e.target.value }
                                  : l
                              )
                            )
                          }
                          onKeyDown={(e) => {
                            if (
                              idx === disbLines.length - 1 &&
                              e.key === "Tab" &&
                              !e.shiftKey &&
                              parseDollarsToCents(line.amountStr) > 0
                            ) {
                              setDisbLines((prev) => [
                                ...prev,
                                {
                                  expenseAccountId:
                                    expenseAndAssetAccounts[0]?.account.id || "",
                                  description: "",
                                  amountStr: "",
                                  customerId: "",
                                  isBillable: false,
                                  className: "",
                                },
                              ]);
                            }
                          }}
                          placeholder="0.00"
                          className="w-full px-2.5 py-1.5 rounded bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-100"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <ThemedSelect
                          value={line.customerId}
                          onChange={(val) =>
                            setDisbLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, customerId: val } : l
                              )
                            )
                          }
                          options={customerOptions}
                        />
                      </td>
                      <td className="py-2 px-3 text-center">
                        <input
                          type="checkbox"
                          checked={line.isBillable}
                          onChange={(e) =>
                            setDisbLines((prev) =>
                              prev.map((l, i) =>
                                i === idx
                                  ? { ...l, isBillable: e.target.checked }
                                  : l
                              )
                            )
                          }
                          className="rounded border-slate-700"
                        />
                      </td>
                      <td className="py-2 px-3">
                        <ThemedSelect
                          value={line.className}
                          onChange={(val) =>
                            setDisbLines((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, className: val } : l
                              )
                            )
                          }
                          options={classOptions}
                        />
                      </td>
                      <td className="py-2 px-3 text-center">
                        {disbLines.length > 1 && (
                          <button
                            type="button"
                            onClick={() =>
                              setDisbLines((prev) =>
                                prev.filter((_, i) => i !== idx)
                              )
                            }
                            className="text-slate-500 hover:text-rose-400"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <div className="p-3 bg-slate-950/50 border-t border-slate-800 flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      setDisbLines((prev) => [
                        ...prev,
                        {
                          expenseAccountId:
                            expenseAndAssetAccounts[0]?.account.id || "",
                          description: "",
                          amountStr: "",
                          customerId: "",
                          isBillable: false,
                          className: "",
                        },
                      ])
                    }
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 cursor-pointer"
                  >
                    <Plus className="w-3.5 h-3.5 text-emerald-400" />
                    Add Split Line
                  </button>
                  <button
                    type="button"
                    onClick={resetDisbursementForm}
                    className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-300 cursor-pointer"
                  >
                    Clear
                  </button>
                </div>

                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => void submitDisbursement("CLOSE")}
                    className="px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-100 font-semibold text-xs cursor-pointer"
                    title="Ctrl+Shift+Enter"
                  >
                    Save &amp; Close
                  </button>
                  <button
                    type="submit"
                    className="px-5 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs shadow-lg shadow-emerald-500/10 cursor-pointer"
                    title="Ctrl+Enter"
                  >
                    {disbType === "CREDIT_CARD"
                      ? `Save & New Charge (${formatCents(disbTotalCents)})`
                      : `Save & New Check (${formatCents(disbTotalCents)})`}
                  </button>
                </div>
              </div>
            </div>
          </form>

          {/* Direct Disbursements Register */}
          <div className="bg-slate-900/70 border border-slate-800 rounded-xl p-5 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Checks & Credit Card Charges Register (
                {filteredDisbursements.length})
              </h3>
              <div className="relative w-72">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={disbSearch}
                  onChange={(e) => setDisbSearch(e.target.value)}
                  placeholder="Search check/ref #, payee, account, memo..."
                  className="w-full pl-8 pr-6 py-1 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
                />
                {disbSearch && (
                  <button
                    type="button"
                    onClick={() => setDisbSearch("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                  >
                    <X className="w-3 h-3" />
                  </button>
                )}
              </div>
            </div>
            <div className="overflow-x-auto border border-slate-800 rounded-lg">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="bg-slate-950/80 text-[10px] uppercase tracking-wider text-slate-400 border-b border-slate-800">
                    <th className="py-2 px-3">Type</th>
                    <th className="py-2 px-3">Number</th>
                    <th className="py-2 px-3">Date</th>
                    <th className="py-2 px-3">Payee / Merchant</th>
                    <th className="py-2 px-3">Account</th>
                    <th className="py-2 px-3">Expense Splits</th>
                    <th className="py-2 px-3 text-right">Amount</th>
                    <th className="py-2 px-3 text-right">GL Audit</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 text-xs">
                  {filteredDisbursements.map((d) => (
                    <tr key={d.id} className="hover:bg-slate-800/40">
                      <td className="py-2 px-3">
                        <span
                          className={`px-2 py-0.5 rounded text-[10px] font-semibold ${
                            d.disbursement_type === "CREDIT_CARD"
                              ? "bg-purple-500/20 text-purple-300"
                              : "bg-sky-500/20 text-sky-300"
                          }`}
                        >
                          {d.disbursement_type}
                        </span>
                      </td>
                      <td className="py-2 px-3 font-mono font-semibold text-emerald-400">
                        {d.doc_number}
                      </td>
                      <td className="py-2 px-3 font-mono text-slate-300">
                        {d.disbursement_date}
                      </td>
                      <td className="py-2 px-3 font-medium text-slate-100">
                        {d.payee_name}
                      </td>
                      <td className="py-2 px-3 text-slate-300">
                        <button
                          onClick={() => onOpenRegister(d.payment_account_id)}
                          className="hover:text-emerald-400 underline decoration-dotted"
                        >
                          {d.payment_account_code} · {d.payment_account_name}
                        </button>
                      </td>
                      <td className="py-2 px-3 text-slate-400">
                        {d.lines
                          .map(
                            (l) =>
                              `${l.expense_account_code} ${l.expense_account_name} (${formatCents(l.amount_cents)})`
                          )
                          .join(", ")}
                      </td>
                      <td className="py-2 px-3 text-right font-mono font-bold text-slate-100">
                        {formatCents(d.total_cents)}
                      </td>
                      <td className="py-2 px-3 text-right space-x-2">
                        {d.disbursement_type === "CHECK" && (
                          <button
                            type="button"
                            onClick={() => {
                              const v = vendors.find(
                                (x) => x.id === d.vendor_id
                              );
                              setPrintableDoc({
                                kind: "CHECK",
                                checkNumber: d.doc_number,
                                checkDate: d.disbursement_date,
                                bankAccountName: `${d.payment_account_code} · ${d.payment_account_name}`,
                                payeeName: d.payee_name,
                                payeeAddress: v?.address,
                                amountCents: d.total_cents,
                                memo: d.memo,
                                stubLines: d.lines.map((l) => ({
                                  refNumber: `${l.expense_account_code} · ${l.expense_account_name}`,
                                  description: l.description,
                                  amountCents: l.amount_cents,
                                })),
                              });
                            }}
                            className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px]"
                          >
                            <Printer className="w-3 h-3" /> Print Check
                          </button>
                        )}
                        <button
                          onClick={() =>
                            onInspectJournalEntry(d.journal_entry_id)
                          }
                          className="inline-flex items-center gap-1 text-[11px] text-emerald-400 hover:text-emerald-300"
                        >
                          JE <ArrowUpRight className="w-3 h-3" />
                        </button>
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

      <PrintableDocumentModal
        doc={printableDoc}
        onClose={() => setPrintableDoc(null)}
      />

      <CheckPrintAndFormsModal
        isOpen={!!attachmentTarget}
        onClose={() => setAttachmentTarget(null)}
        initialTab="ATTACHMENTS"
        entityType={attachmentTarget?.entityType}
        entityId={attachmentTarget?.entityId}
      />

      {/* + NEW VENDOR MODAL */}
      {showNewVendorModal && (
        <div className="fixed inset-0 z-50 bg-slate-950/80 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="bg-slate-900 border border-slate-800 rounded-2xl max-w-lg w-full p-6 space-y-4 shadow-2xl">
            <div className="flex items-center justify-between border-b border-slate-800 pb-3">
              <h3 className="text-sm font-bold text-slate-100">
                New Vendor / 1099 Contractor
              </h3>
              <button
                onClick={() => setShowNewVendorModal(false)}
                className="text-xs text-slate-400 hover:text-white"
              >
                Close
              </button>
            </div>

            <form onSubmit={handleCreateVendor} className="space-y-3">
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] text-slate-300 mb-1">
                    Vendor Name *
                  </label>
                  <input
                    type="text"
                    required
                    value={newVendorName}
                    onChange={(e) => setNewVendorName(e.target.value)}
                    placeholder="e.g. Apex Legal LLP"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-[11px] text-slate-300 mb-1">
                    Company Name
                  </label>
                  <input
                    type="text"
                    value={newVendorCompany}
                    onChange={(e) => setNewVendorCompany(e.target.value)}
                    placeholder="Optional legal name"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] text-slate-300 mb-1">
                    Email
                  </label>
                  <input
                    type="email"
                    value={newVendorEmail}
                    onChange={(e) => setNewVendorEmail(e.target.value)}
                    placeholder="ap@vendor.com"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-[11px] text-slate-300 mb-1">
                    Phone
                  </label>
                  <input
                    type="text"
                    value={newVendorPhone}
                    onChange={(e) => setNewVendorPhone(e.target.value)}
                    placeholder="(555) 000-0000"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] text-slate-300 mb-1">
                    Payment Terms
                  </label>
                  <ThemedSelect
                    value={newVendorTerms}
                    onChange={setNewVendorTerms}
                    options={[
                      { value: "Due on Receipt", label: "Due on Receipt" },
                      { value: "Net 15", label: "Net 15" },
                      { value: "Net 30", label: "Net 30" },
                      { value: "Net 45", label: "Net 45" },
                    ]}
                  />
                </div>
                <div>
                  <label className="block text-[11px] text-slate-300 mb-1">
                    Tax ID (EIN / SSN)
                  </label>
                  <input
                    type="text"
                    value={newVendorTaxId}
                    onChange={(e) => setNewVendorTaxId(e.target.value)}
                    placeholder="XX-XXXXXXX"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-slate-100"
                  />
                </div>
              </div>

              <div>
                <label className="block text-[11px] text-slate-300 mb-1">
                  Default Expense Account
                </label>
                <AccountSelect
                  accounts={expenseAndAssetAccounts}
                  value={newVendorDefaultExpAcct}
                  onChange={setNewVendorDefaultExpAcct}
                  placeholder="Optional default expense account..."
                />
              </div>

              <label className="flex items-center gap-2 pt-1 text-xs text-slate-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={newVendor1099}
                  onChange={(e) => setNewVendor1099(e.target.checked)}
                  className="rounded border-slate-700"
                />
                <span>
                  Vendor is eligible for{" "}
                  <strong className="text-amber-300">IRS Form 1099-NEC</strong>{" "}
                  tracking (&ge; $600/yr)
                </span>
              </label>

              <div className="flex justify-end gap-2 pt-3 border-t border-slate-800">
                <button
                  type="button"
                  onClick={() => setShowNewVendorModal(false)}
                  className="px-4 py-2 rounded-lg bg-slate-800 text-xs text-slate-300"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  className="px-4 py-2 rounded-lg bg-emerald-500 text-slate-950 font-bold text-xs"
                >
                  Create Vendor
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {subTab === "ITEM_RECEIPTS" && (
        <ItemReceiptsPanel
          vendors={vendors}
          items={items}
          accounts={accounts}
          purchaseOrders={purchaseOrders}
          onRefreshLedger={onRefreshLedger}
          onInspectJournalEntry={onInspectJournalEntry}
        />
      )}
    </div>
  );
};

