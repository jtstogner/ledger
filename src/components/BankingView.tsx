import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  ArrowLeftRight,
  Check,
  CheckCircle2,
  CheckSquare,
  ChevronDown,
  ChevronUp,
  Download,
  FileCode2,
  History,
  Landmark,
  Link2,
  Plus,
  Receipt,
  RefreshCw,
  Scale,
  Search,
  Sparkles,
  Square,
  Trash2,
  Upload,
  Wand2,
  X,
  XCircle,
} from "lucide-react";
import {
  AccountWithBalance,
  AccountingClass,
  BankFeedItem,
  BankFeedRule,
  BankReconciliationRecord,
  FundsTransferRecord,
  ReceiptBankFeedMatch,
  ReconciliationWorkspace,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { AccountSelect, ThemedSelect } from "./ThemedSelect";
import { BankConnectionsPanel } from "./BankConnectionsPanel";

export type BankingSubTab =
  | "RECONCILE"
  | "BANK_FEEDS"
  | "LIVE_SYNC"
  | "RULES"
  | "TRANSFERS";

interface Props {
  accounts: AccountWithBalance[];
  initialSubTab?: BankingSubTab;
  onDataChanged: () => Promise<void>;
  onOpenRegisterAccount?: (accountId: string) => void;
}

export const BankingView: React.FC<Props> = ({
  accounts,
  initialSubTab = "RECONCILE",
  onDataChanged,
  onOpenRegisterAccount,
}) => {
  const [subTab, setSubTab] = useState<BankingSubTab>(initialSubTab);

  useEffect(() => {
    setSubTab(initialSubTab);
  }, [initialSubTab]);

  const bankAndCardAccounts = useMemo(
    () =>
      accounts.filter(
        (a) =>
          a.account.is_active &&
          (a.account.account_subtype === "Bank" ||
            a.account.account_subtype === "CreditCard")
      ),
    [accounts]
  );

  const defaultBankId = useMemo(() => {
    const op = bankAndCardAccounts.find((a) => a.account.code === "1000");
    return op?.account.id || bankAndCardAccounts[0]?.account.id || "";
  }, [bankAndCardAccounts]);

  const [selectedAccountId, setSelectedAccountId] =
    useState<string>(defaultBankId);

  useEffect(() => {
    if (!selectedAccountId && defaultBankId) {
      setSelectedAccountId(defaultBankId);
    }
  }, [defaultBankId, selectedAccountId]);

  const [classes, setClasses] = useState<AccountingClass[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [banner, setBanner] = useState<string | null>(null);

  // --- Reconcile State ---
  const [statementDate, setStatementDate] = useState<string>(todayIsoDate);
  const [statementEndingInput, setStatementEndingInput] =
    useState<string>("43175.00");
  const [workspace, setWorkspace] = useState<ReconciliationWorkspace | null>(
    null
  );
  const [clearedSet, setClearedSet] = useState<Set<string>>(new Set());
  const [serviceChargeInput, setServiceChargeInput] = useState<string>("0.00");
  const [serviceChargeAccountId, setServiceChargeAccountId] =
    useState<string>("");
  const [interestEarnedInput, setInterestEarnedInput] =
    useState<string>("0.00");
  const [interestEarnedAccountId, setInterestEarnedAccountId] =
    useState<string>("");
  const [reconciliations, setReconciliations] = useState<
    BankReconciliationRecord[]
  >([]);

  // --- Bank Feeds State ---
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [feedItems, setFeedItems] = useState<BankFeedItem[]>([]);
  const [feedFilter, setFeedFilter] = useState<
    "FOR_REVIEW" | "MATCHED" | "ADDED" | "EXCLUDED" | "ALL"
  >("FOR_REVIEW");
  const [rowAccountOverrides, setRowAccountOverrides] = useState<
    Record<string, string>
  >({});
  const [rowPayeeOverrides, setRowPayeeOverrides] = useState<
    Record<string, string>
  >({});

  // --- Receipt Auto-Match State ---
  const [receiptMatches, setReceiptMatches] = useState<ReceiptBankFeedMatch[]>(
    []
  );
  const [receiptMatchesOpen, setReceiptMatchesOpen] = useState<boolean>(false);
  const [receiptMatchesLoading, setReceiptMatchesLoading] =
    useState<boolean>(false);
  const [linkingMatchKey, setLinkingMatchKey] = useState<string | null>(null);

  // --- Rules State ---
  const [rules, setRules] = useState<BankFeedRule[]>([]);
  const [newRuleName, setNewRuleName] = useState<string>("");
  const [newRuleMatchText, setNewRuleMatchText] = useState<string>("");
  const [newRuleDirection, setNewRuleDirection] = useState<string>("OUTFLOW");
  const [newRulePayee, setNewRulePayee] = useState<string>("");
  const [newRuleTargetAccountId, setNewRuleTargetAccountId] =
    useState<string>("");
  const [newRuleClassName, setNewRuleClassName] = useState<string>("");
  const [newRulePriority, setNewRulePriority] = useState<string>("25");

  // --- Funds Transfer State ---
  const [transfers, setTransfers] = useState<FundsTransferRecord[]>([]);
  const [transferDate, setTransferDate] = useState<string>(todayIsoDate);
  const [transferFromId, setTransferFromId] = useState<string>("");
  const [transferToId, setTransferToId] = useState<string>("");
  const [transferAmountInput, setTransferAmountInput] =
    useState<string>("2500.00");
  const [transferMemo, setTransferMemo] = useState<string>(
    "Transfer operating funds to reserve savings"
  );

  // --- Universal Search State ---
  const [reconSearch, setReconSearch] = useState("");
  const [feedSearch, setFeedSearch] = useState("");
  const [ruleSearch, setRuleSearch] = useState("");
  const [transferSearch, setTransferSearch] = useState("");

  // Initialize default expense/income/transfer accounts
  useEffect(() => {
    const bankFee = accounts.find((a) => a.account.code === "6300");
    if (bankFee && !serviceChargeAccountId) {
      setServiceChargeAccountId(bankFee.account.id);
    }
    const otherInc =
      accounts.find((a) => a.account.code === "4900") ||
      accounts.find((a) => a.account.account_type === "Revenue");
    if (otherInc && !interestEarnedAccountId) {
      setInterestEarnedAccountId(otherInc.account.id);
    }
    const sw = accounts.find((a) => a.account.code === "6700");
    if (sw && !newRuleTargetAccountId) {
      setNewRuleTargetAccountId(sw.account.id);
    }
    const checking = accounts.find((a) => a.account.code === "1000");
    const savings = accounts.find((a) => a.account.code === "1050");
    if (checking && !transferFromId) {
      setTransferFromId(checking.account.id);
    }
    if (savings && !transferToId) {
      setTransferToId(savings.account.id);
    }
  }, [
    accounts,
    interestEarnedAccountId,
    newRuleTargetAccountId,
    serviceChargeAccountId,
    transferFromId,
    transferToId,
  ]);

  const loadWorkspaceAndData = async (accId: string, stmtDate: string) => {
    if (!accId) return;
    setLoading(true);
    setError(null);
    try {
      const [ws, fItems, rList, recHist, trfList, clsList] = await Promise.all([
        ledgerApi.getReconciliationWorkspace(accId, stmtDate),
        ledgerApi.listBankFeedItems(accId),
        ledgerApi.listBankFeedRules(),
        ledgerApi.listReconciliations(),
        ledgerApi.listFundsTransfers(),
        ledgerApi.listClasses(),
      ]);
      setWorkspace(ws);
      const initialCleared = new Set<string>();
      for (const l of [...ws.outflows, ...ws.inflows]) {
        if (l.cleared_status === "CLEARED") {
          initialCleared.add(l.line_id);
        }
      }
      setClearedSet(initialCleared);
      setStatementEndingInput((ws.cleared_balance_cents / 100).toFixed(2));
      setFeedItems(fItems);
      setRules(rList);
      setReconciliations(recHist);
      setTransfers(trfList);
      setClasses(clsList);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (selectedAccountId) {
      loadWorkspaceAndData(selectedAccountId, statementDate);
    }
  }, [selectedAccountId, statementDate]);

  const loadReceiptMatches = async () => {
    setReceiptMatchesLoading(true);
    try {
      const matches = await ledgerApi.findReceiptBankFeedMatches(5, 100);
      setReceiptMatches(matches);
      if (matches.length > 0) {
        setReceiptMatchesOpen(true);
      }
    } catch {
      // keep existing state if command fails
    } finally {
      setReceiptMatchesLoading(false);
    }
  };

  useEffect(() => {
    if (subTab === "BANK_FEEDS") {
      void loadReceiptMatches();
    }
  }, [subTab]);

  const handleLinkReceiptMatch = async (match: ReceiptBankFeedMatch) => {
    const key = `${match.attachment_id}::${match.bank_feed_item_id}`;
    setLinkingMatchKey(key);
    setError(null);
    setBanner(null);
    try {
      const result = await ledgerApi.confirmReceiptBankMatch(
        match.attachment_id,
        match.bank_feed_item_id
      );
      setBanner(
        `Linked receipt "${match.attachment_file_name}" to "${match.bank_payee_name}" (${formatCents(match.bank_amount_cents)}, ${Math.round(result.confidence * 100)}% confidence).`
      );
      await loadReceiptMatches();
      await onDataChanged();
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLinkingMatchKey(null);
    }
  };

  // --- Live Reconciliation Math ---
  const reconSummary = useMemo(() => {
    if (!workspace) {
      return {
        beginningCents: 0,
        clearedInflowsCount: 0,
        clearedInflowsCents: 0,
        clearedOutflowsCount: 0,
        clearedOutflowsCents: 0,
        serviceChargeCents: 0,
        interestEarnedCents: 0,
        clearedBalanceCents: 0,
        statementEndingCents: 0,
        differenceCents: 0,
      };
    }
    let clearedInflowsCount = 0;
    let clearedInflowsCents = 0;
    for (const inf of workspace.inflows) {
      if (clearedSet.has(inf.line_id)) {
        clearedInflowsCount++;
        clearedInflowsCents += inf.amount_cents;
      }
    }
    let clearedOutflowsCount = 0;
    let clearedOutflowsCents = 0;
    for (const outf of workspace.outflows) {
      if (clearedSet.has(outf.line_id)) {
        clearedOutflowsCount++;
        clearedOutflowsCents += outf.amount_cents;
      }
    }

    const serviceChargeCents = Math.max(
      0,
      parseDollarsToCents(serviceChargeInput)
    );
    const interestEarnedCents = Math.max(
      0,
      parseDollarsToCents(interestEarnedInput)
    );
    const isCard = workspace.account_subtype === "CreditCard";

    const clearedBalanceCents = !isCard
      ? workspace.beginning_balance_cents +
        clearedInflowsCents +
        interestEarnedCents -
        clearedOutflowsCents -
        serviceChargeCents
      : workspace.beginning_balance_cents +
        clearedOutflowsCents +
        serviceChargeCents -
        clearedInflowsCents -
        interestEarnedCents;

    const statementEndingCents = parseDollarsToCents(statementEndingInput);
    const differenceCents = clearedBalanceCents - statementEndingCents;

    return {
      beginningCents: workspace.beginning_balance_cents,
      clearedInflowsCount,
      clearedInflowsCents,
      clearedOutflowsCount,
      clearedOutflowsCents,
      serviceChargeCents,
      interestEarnedCents,
      clearedBalanceCents,
      statementEndingCents,
      differenceCents,
    };
  }, [
    workspace,
    clearedSet,
    serviceChargeInput,
    interestEarnedInput,
    statementEndingInput,
  ]);

  const toggleLineCleared = async (lineId: string) => {
    const next = new Set(clearedSet);
    let targetStatus = "CLEARED";
    if (next.has(lineId)) {
      next.delete(lineId);
      targetStatus = "UNCLEARED";
    } else {
      next.add(lineId);
    }
    setClearedSet(next);
    try {
      await ledgerApi.setLineClearedStatus(lineId, targetStatus);
    } catch (e: unknown) {
      setError(String(e));
    }
  };

  const handleMarkAll = async (markCleared: boolean) => {
    if (!workspace) return;
    const allIds = [...workspace.outflows, ...workspace.inflows].map(
      (l) => l.line_id
    );
    const next = markCleared ? new Set(allIds) : new Set<string>();
    setClearedSet(next);
    const targetStatus = markCleared ? "CLEARED" : "UNCLEARED";
    try {
      await Promise.all(
        allIds.map((id) => ledgerApi.setLineClearedStatus(id, targetStatus))
      );
    } catch (e: unknown) {
      setError(String(e));
    }
  };

  const handleFinishReconciliation = async () => {
    if (!workspace) return;
    setLoading(true);
    setError(null);
    setBanner(null);
    try {
      const rec = await ledgerApi.finishReconciliation({
        account_id: workspace.account_id,
        statement_date: statementDate,
        statement_ending_balance_cents: reconSummary.statementEndingCents,
        cleared_line_ids: Array.from(clearedSet),
        service_charge_cents: reconSummary.serviceChargeCents,
        service_charge_date: statementDate,
        service_charge_account_id:
          reconSummary.serviceChargeCents > 0 ? serviceChargeAccountId : null,
        interest_earned_cents: reconSummary.interestEarnedCents,
        interest_earned_date: statementDate,
        interest_earned_account_id:
          reconSummary.interestEarnedCents > 0 ? interestEarnedAccountId : null,
      });
      setServiceChargeInput("0.00");
      setInterestEarnedInput("0.00");
      setBanner(
        `Reconciliation completed for ${rec.account_code} · ${rec.account_name} as of ${rec.statement_date} — Ending Balance ${formatCents(rec.ending_balance_cents)} (${rec.cleared_inflows_count} deposits, ${rec.cleared_outflows_count} checks/payments locked as ✓ Reconciled).`
      );
      await onDataChanged();
      await loadWorkspaceAndData(selectedAccountId, statementDate);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleUploadBankFeedFile = async (
    e: React.ChangeEvent<HTMLInputElement>
  ) => {
    const file = e.target.files?.[0];
    if (!file || !selectedAccountId) return;
    setLoading(true);
    setError(null);
    setBanner(null);
    try {
      const text = await file.text();
      const updated = await ledgerApi.importBankFeed({
        bank_account_id: selectedAccountId,
        file_name: file.name,
        content: text,
      });
      setFeedItems(updated);
      setBanner(
        `Imported bank statement '${file.name}' (${updated.length} feed items staged).`
      );
    } catch (err: unknown) {
      setError(String(err));
    } finally {
      setLoading(false);
      e.target.value = "";
    }
  };

  const handleLoadSampleFeed = async () => {
    if (!selectedAccountId) return;
    setLoading(true);
    setError(null);
    setBanner(null);
    try {
      const updated = await ledgerApi.importBankFeed({
        bank_account_id: selectedAccountId,
        file_name: "chase_operating_nov2026.qbo",
        content: "SAMPLE_STATEMENT",
      });
      setFeedItems(updated);
      setBanner(
        `Loaded Web Connect (.QBO) bank statement (${updated.length} items analyzed for Auto-Match & Categorization Rules).`
      );
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleAcceptFeedItem = async (
    item: BankFeedItem,
    action: "MATCH_EXISTING" | "ADD_NEW" | "EXCLUDE"
  ) => {
    setLoading(true);
    setError(null);
    setBanner(null);
    try {
      const targetAccId =
        rowAccountOverrides[item.id] ?? item.suggested_account_id ?? null;
      const payeeOverride =
        rowPayeeOverrides[item.id] ?? item.suggested_payee ?? item.payee_name;

      const updated = await ledgerApi.acceptBankFeedItem({
        feed_item_id: item.id,
        action,
        target_account_id: targetAccId,
        payee_name: payeeOverride,
        memo: item.memo,
        class_name: item.suggested_class_name,
        matched_journal_entry_id: item.matched_journal_entry_id,
      });

      setBanner(
        action === "MATCH_EXISTING"
          ? `Matched bank feed item '${item.payee_name}' (${formatCents(item.amount_cents)}) to ${updated.matched_entry_number} and marked Cleared (*).`
          : action === "ADD_NEW"
          ? `Posted '${payeeOverride}' (${formatCents(item.amount_cents)}) to General Ledger and marked Cleared (*).`
          : `Excluded bank feed item '${item.payee_name}'.`
      );
      await onDataChanged();
      await loadWorkspaceAndData(selectedAccountId, statementDate);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleCreateRule = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setError(null);
    setBanner(null);
    try {
      const created = await ledgerApi.createBankFeedRule({
        rule_name: newRuleName,
        match_text: newRuleMatchText,
        direction: newRuleDirection,
        assign_payee: newRulePayee,
        target_account_id: newRuleTargetAccountId,
        class_name: newRuleClassName || null,
        auto_clear: true,
        priority: parseInt(newRulePriority, 10) || 25,
      });
      setNewRuleName("");
      setNewRuleMatchText("");
      setNewRulePayee("");
      setBanner(
        `Created categorization rule '${created.rule_name}' (matches '${created.match_text}' → ${created.target_account_code} · ${created.target_account_name}).`
      );
      await loadWorkspaceAndData(selectedAccountId, statementDate);
    } catch (err: unknown) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleDeleteRule = async (ruleId: string) => {
    setLoading(true);
    setError(null);
    try {
      await ledgerApi.deleteBankFeedRule(ruleId);
      await loadWorkspaceAndData(selectedAccountId, statementDate);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleCreateTransfer = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setError(null);
    setBanner(null);
    try {
      const cents = parseDollarsToCents(transferAmountInput);
      const created = await ledgerApi.createFundsTransfer({
        transfer_date: transferDate,
        from_account_id: transferFromId,
        to_account_id: transferToId,
        amount_cents: cents,
        memo: transferMemo,
      });
      setBanner(
        `Posted Funds Transfer ${created.transfer_number}: ${formatCents(created.amount_cents)} from ${created.from_account_code} · ${created.from_account_name} to ${created.to_account_code} · ${created.to_account_name}.`
      );
      await onDataChanged();
      await loadWorkspaceAndData(selectedAccountId, statementDate);
    } catch (err: unknown) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const filteredReconOutflows = useMemo(() => {
    const list = workspace?.outflows ?? [];
    const q = reconSearch.trim().toLowerCase();
    if (!q) return list;
    return list.filter(
      (r) =>
        r.entry_number.toLowerCase().includes(q) ||
        r.entry_date.toLowerCase().includes(q) ||
        r.memo.toLowerCase().includes(q) ||
        r.line_description.toLowerCase().includes(q) ||
        formatCents(r.amount_cents).toLowerCase().includes(q)
    );
  }, [workspace, reconSearch]);

  const filteredReconInflows = useMemo(() => {
    const list = workspace?.inflows ?? [];
    const q = reconSearch.trim().toLowerCase();
    if (!q) return list;
    return list.filter(
      (r) =>
        r.entry_number.toLowerCase().includes(q) ||
        r.entry_date.toLowerCase().includes(q) ||
        r.memo.toLowerCase().includes(q) ||
        r.line_description.toLowerCase().includes(q) ||
        formatCents(r.amount_cents).toLowerCase().includes(q)
    );
  }, [workspace, reconSearch]);

  const filteredFeedItems = useMemo(() => {
    const byStatus =
      feedFilter === "ALL"
        ? feedItems
        : feedItems.filter((i) => i.status === feedFilter);
    const q = feedSearch.trim().toLowerCase();
    if (!q) return byStatus;
    return byStatus.filter(
      (i) =>
        i.payee_name.toLowerCase().includes(q) ||
        i.memo.toLowerCase().includes(q) ||
        i.fit_id.toLowerCase().includes(q) ||
        i.posted_date.toLowerCase().includes(q) ||
        (i.matched_entry_number &&
          i.matched_entry_number.toLowerCase().includes(q)) ||
        (i.suggested_rule_name &&
          i.suggested_rule_name.toLowerCase().includes(q)) ||
        formatCents(i.amount_cents).toLowerCase().includes(q)
    );
  }, [feedItems, feedFilter, feedSearch]);

  const filteredRules = useMemo(() => {
    const q = ruleSearch.trim().toLowerCase();
    if (!q) return rules;
    return rules.filter(
      (r) =>
        r.rule_name.toLowerCase().includes(q) ||
        r.match_text.toLowerCase().includes(q) ||
        (r.assign_payee && r.assign_payee.toLowerCase().includes(q)) ||
        r.target_account_code.toLowerCase().includes(q) ||
        r.target_account_name.toLowerCase().includes(q) ||
        (r.class_name && r.class_name.toLowerCase().includes(q)) ||
        r.direction.toLowerCase().includes(q)
    );
  }, [rules, ruleSearch]);

  const filteredReconciliations = useMemo(() => {
    const q = transferSearch.trim().toLowerCase();
    if (!q) return reconciliations;
    return reconciliations.filter(
      (rec) =>
        rec.statement_date.toLowerCase().includes(q) ||
        rec.account_code.toLowerCase().includes(q) ||
        rec.account_name.toLowerCase().includes(q) ||
        formatCents(rec.ending_balance_cents).toLowerCase().includes(q) ||
        formatCents(rec.beginning_balance_cents).toLowerCase().includes(q)
    );
  }, [reconciliations, transferSearch]);

  const filteredTransfers = useMemo(() => {
    const q = transferSearch.trim().toLowerCase();
    if (!q) return transfers;
    return transfers.filter(
      (t) =>
        t.transfer_number.toLowerCase().includes(q) ||
        t.transfer_date.toLowerCase().includes(q) ||
        t.from_account_code.toLowerCase().includes(q) ||
        t.from_account_name.toLowerCase().includes(q) ||
        t.to_account_code.toLowerCase().includes(q) ||
        t.to_account_name.toLowerCase().includes(q) ||
        t.memo.toLowerCase().includes(q) ||
        formatCents(t.amount_cents).toLowerCase().includes(q)
    );
  }, [transfers, transferSearch]);

  const fromAccountObj = useMemo(
    () => accounts.find((a) => a.account.id === transferFromId),
    [accounts, transferFromId]
  );
  const toAccountObj = useMemo(
    () => accounts.find((a) => a.account.id === transferToId),
    [accounts, transferToId]
  );

  return (
    <div className="flex flex-col h-full bg-slate-950 text-slate-100 overflow-y-auto">
      {/* Header & Sub-Navigation */}
      <div className="px-6 py-4 border-b border-slate-800 bg-slate-900/70 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <Landmark className="w-5 h-5 text-emerald-400" />
            <h1 className="text-lg font-bold text-white tracking-tight">
              Banking Center, Bank Feeds &amp; Split-Pane Reconciliation
            </h1>
            <span className="px-2 py-0.5 rounded text-[10px] font-mono uppercase tracking-wider bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
              Phase 5 · Banking &amp; Reconcile
            </span>
          </div>
          <p className="text-xs text-slate-400 mt-0.5">
            Reconcile Bank &amp; Credit Card statements to $0.00 difference, match .QBO/.OFX Bank Feeds, manage Categorization Rules, and transfer funds
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 bg-slate-950/90 p-1 rounded-xl border border-slate-800">
          <button
            onClick={() => setSubTab("RECONCILE")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "RECONCILE"
                ? "bg-emerald-500 text-slate-950 shadow-sm"
                : "text-slate-300 hover:text-white hover:bg-slate-800/60"
            }`}
          >
            <Scale className="w-3.5 h-3.5" />
            Reconcile Account
          </button>
          <button
            onClick={() => setSubTab("BANK_FEEDS")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "BANK_FEEDS"
                ? "bg-emerald-500 text-slate-950 shadow-sm"
                : "text-slate-300 hover:text-white hover:bg-slate-800/60"
            }`}
          >
            <FileCode2 className="w-3.5 h-3.5" />
            Bank Feeds
            <span className="px-1.5 py-0.2 rounded-full text-[10px] font-mono bg-slate-900/50 text-emerald-300">
              {feedItems.filter((i) => i.status === "FOR_REVIEW").length}
            </span>
          </button>
          <button
            onClick={() => setSubTab("LIVE_SYNC")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "LIVE_SYNC"
                ? "bg-emerald-500 text-slate-950 shadow-sm"
                : "text-slate-300 hover:text-white hover:bg-slate-800/60"
            }`}
          >
            <Link2 className="w-3.5 h-3.5" />
            Live Sync (SimpleFIN / Plaid)
          </button>
          <button
            onClick={() => setSubTab("RULES")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "RULES"
                ? "bg-emerald-500 text-slate-950 shadow-sm"
                : "text-slate-300 hover:text-white hover:bg-slate-800/60"
            }`}
          >
            <Wand2 className="w-3.5 h-3.5" />
            Categorization Rules ({rules.length})
          </button>
          <button
            onClick={() => setSubTab("TRANSFERS")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
              subTab === "TRANSFERS"
                ? "bg-emerald-500 text-slate-950 shadow-sm"
                : "text-slate-300 hover:text-white hover:bg-slate-800/60"
            }`}
          >
            <ArrowLeftRight className="w-3.5 h-3.5" />
            Transfer Funds &amp; History
          </button>
        </div>
      </div>

      <div className="p-6 space-y-5">
        {error && (
          <div className="p-4 rounded-xl bg-rose-950/60 border border-rose-500/40 text-xs text-rose-200 flex items-start gap-2.5">
            <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
            <div>
              <div className="font-bold text-rose-300">Banking Error</div>
              <div className="mt-0.5">{error}</div>
            </div>
          </div>
        )}

        {banner && (
          <div className="p-4 rounded-xl bg-emerald-950/50 border border-emerald-500/40 text-xs text-emerald-200 flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
              <span>{banner}</span>
            </div>
            {onOpenRegisterAccount && selectedAccountId && (
              <button
                onClick={() => onOpenRegisterAccount(selectedAccountId)}
                className="px-2.5 py-1 rounded-lg bg-slate-900 hover:bg-slate-800 text-emerald-300 border border-emerald-500/30 text-[11px] font-medium shrink-0 cursor-pointer"
              >
                Open Check Register →
              </button>
            )}
          </div>
        )}

        {/* ===================================================================
            SUB-TAB 1: SPLIT-PANE BANK & CREDIT CARD RECONCILIATION
            =================================================================== */}
        {subTab === "RECONCILE" && (
          <div className="space-y-5">
            {/* Begin / Configure Statement Header Card */}
            <div className="p-5 rounded-2xl bg-slate-900/70 border border-slate-800 space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-5 gap-4 items-end">
                <div className="md:col-span-2">
                  <label className="block text-[11px] font-semibold uppercase tracking-wider text-slate-400 mb-1.5">
                    Account to Reconcile (Bank / Credit Card)
                  </label>
                  <AccountSelect
                    accounts={bankAndCardAccounts}
                    value={selectedAccountId}
                    onChange={setSelectedAccountId}
                    placeholder="Select Bank or Credit Card account..."
                  />
                </div>

                <div>
                  <label className="block text-[11px] font-semibold uppercase tracking-wider text-slate-400 mb-1.5">
                    Statement Date
                  </label>
                  <input
                    type="date"
                    value={statementDate}
                    onChange={(e) => setStatementDate(e.target.value)}
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white font-mono"
                  />
                </div>

                <div>
                  <label className="block text-[11px] font-semibold uppercase tracking-wider text-slate-400 mb-1.5">
                    Beginning Balance (✓ Prior)
                  </label>
                  <div className="px-3 py-2 rounded-lg bg-slate-950/70 border border-slate-800 text-xs font-mono font-bold text-slate-200 flex items-center justify-between">
                    <span>{formatCents(reconSummary.beginningCents)}</span>
                    <span className="text-[10px] text-emerald-400 font-normal">
                      {workspace?.reconciled_count ?? 0} ✓ items
                    </span>
                  </div>
                </div>

                <div>
                  <div className="flex items-center justify-between mb-1.5">
                    <label className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                      Statement Ending Balance ($)
                    </label>
                    <button
                      type="button"
                      onClick={() =>
                        setStatementEndingInput(
                          (reconSummary.clearedBalanceCents / 100).toFixed(2)
                        )
                      }
                      className="text-[10px] text-emerald-400 hover:text-emerald-300 font-mono underline cursor-pointer"
                      title="Set Statement Ending Balance equal to current Cleared Balance"
                    >
                      Match Cleared
                    </button>
                  </div>
                  <input
                    type="text"
                    value={statementEndingInput}
                    onChange={(e) => setStatementEndingInput(e.target.value)}
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-emerald-500/50 text-xs text-emerald-300 font-mono font-bold text-right"
                  />
                </div>
              </div>

              {/* Optional Statement Service Charge & Interest Earned */}
              <div className="pt-3 border-t border-slate-800/80 grid grid-cols-1 md:grid-cols-4 gap-4 items-end">
                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Bank Service Charge ($)
                  </label>
                  <input
                    type="text"
                    value={serviceChargeInput}
                    onChange={(e) => setServiceChargeInput(e.target.value)}
                    placeholder="0.00"
                    className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-200"
                  />
                </div>
                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Service Charge Expense Account
                  </label>
                  <AccountSelect
                    accounts={accounts.filter(
                      (a) => a.account.account_type === "Expense"
                    )}
                    value={serviceChargeAccountId}
                    onChange={setServiceChargeAccountId}
                    placeholder="Select Expense Account..."
                  />
                </div>
                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Interest Earned ($)
                  </label>
                  <input
                    type="text"
                    value={interestEarnedInput}
                    onChange={(e) => setInterestEarnedInput(e.target.value)}
                    placeholder="0.00"
                    className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-right text-slate-200"
                  />
                </div>
                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Interest Income Account
                  </label>
                  <AccountSelect
                    accounts={accounts.filter(
                      (a) => a.account.account_type === "Revenue"
                    )}
                    value={interestEarnedAccountId}
                    onChange={setInterestEarnedAccountId}
                    placeholder="Select Income Account..."
                  />
                </div>
              </div>
            </div>

            {/* Action Bar: Mark All / Unmark All & Search */}
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="text-xs text-slate-400">
                Check off items (`*`) that appear on your physical bank statement. When{" "}
                <span className="font-mono text-emerald-400 font-semibold">
                  Difference == $0.00
                </span>
                , click <strong className="text-white">Reconcile Now</strong> to lock them as{" "}
                <span className="font-mono text-emerald-400">✓</span>.
              </div>
              <div className="flex items-center gap-2">
                <div className="relative w-64">
                  <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                  <input
                    type="text"
                    value={reconSearch}
                    onChange={(e) => setReconSearch(e.target.value)}
                    placeholder="Search checks, deposits, memo, $..."
                    className="w-full pl-8 pr-7 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
                  />
                  {reconSearch && (
                    <button
                      type="button"
                      onClick={() => setReconSearch("")}
                      className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
                <button
                  type="button"
                  onClick={() => handleMarkAll(true)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs text-slate-200 cursor-pointer"
                >
                  <CheckSquare className="w-3.5 h-3.5 text-emerald-400" />
                  Mark All
                </button>
                <button
                  type="button"
                  onClick={() => handleMarkAll(false)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs text-slate-300 cursor-pointer"
                >
                  <Square className="w-3.5 h-3.5 text-slate-400" />
                  Unmark All
                </button>
              </div>
            </div>

            {/* Split-Pane Reconcile Tables: Left = Checks & Payments, Right = Deposits & Other Credits */}
            <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
              {/* LEFT PANE: Checks, Payments & Service Charges */}
              <div className="rounded-2xl border border-slate-800 bg-slate-900/50 overflow-hidden flex flex-col">
                <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex items-center justify-between">
                  <div>
                    <h3 className="text-xs font-bold uppercase tracking-wider text-rose-300">
                      Checks, Payments &amp; Charges (Outflows)
                    </h3>
                    <p className="text-[11px] text-slate-400">
                      {reconSummary.clearedOutflowsCount} of{" "}
                      {workspace?.outflows.length ?? 0} marked Cleared (*)
                    </p>
                  </div>
                  <div className="text-right">
                    <div className="text-[10px] uppercase text-slate-400">
                      Cleared Outflows
                    </div>
                    <div className="text-sm font-mono font-bold text-rose-300">
                      {formatCents(reconSummary.clearedOutflowsCents)}
                    </div>
                  </div>
                </div>

                <div className="overflow-x-auto max-h-80">
                  <table className="w-full text-xs text-left">
                    <thead className="text-[10px] uppercase text-slate-400 bg-slate-950/60 border-b border-slate-800 sticky top-0">
                      <tr>
                        <th className="py-2 px-3 w-10 text-center">Clr</th>
                        <th className="py-2 px-3">Date</th>
                        <th className="py-2 px-3">Number</th>
                        <th className="py-2 px-3">Payee / Memo</th>
                        <th className="py-2 px-3 text-right">Amount</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {filteredReconOutflows.map((row) => {
                        const isChecked = clearedSet.has(row.line_id);
                        return (
                          <tr
                            key={row.line_id}
                            onClick={() => toggleLineCleared(row.line_id)}
                            className={`cursor-pointer transition ${
                              isChecked
                                ? "bg-emerald-500/10 hover:bg-emerald-500/15"
                                : "hover:bg-slate-800/50"
                            }`}
                          >
                            <td className="py-2 px-3 text-center">
                              <span
                                className={`inline-flex items-center justify-center w-5 h-5 rounded border text-xs font-mono font-bold ${
                                  isChecked
                                    ? "bg-emerald-500 text-slate-950 border-emerald-400"
                                    : "bg-slate-950 border-slate-700 text-transparent"
                                }`}
                              >
                                *
                              </span>
                            </td>
                            <td className="py-2 px-3 font-mono text-slate-300 whitespace-nowrap">
                              {row.entry_date}
                            </td>
                            <td className="py-2 px-3 font-mono text-emerald-400 whitespace-nowrap">
                              {row.entry_number}
                            </td>
                            <td className="py-2 px-3 text-slate-200 truncate max-w-[200px]">
                              {row.line_description || row.memo}
                            </td>
                            <td className="py-2 px-3 text-right font-mono font-semibold text-slate-100 whitespace-nowrap">
                              {formatCents(row.amount_cents)}
                            </td>
                          </tr>
                        );
                      })}
                      {filteredReconOutflows.length === 0 && (
                        <tr>
                          <td
                            colSpan={5}
                            className="py-8 text-center text-slate-500"
                          >
                            No matching unreconciled checks or payments up to{" "}
                            {statementDate}.
                          </td>
                        </tr>
                      )}
                    </tbody>
                  </table>
                </div>
              </div>

              {/* RIGHT PANE: Deposits & Other Credits */}
              <div className="rounded-2xl border border-slate-800 bg-slate-900/50 overflow-hidden flex flex-col">
                <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex items-center justify-between">
                  <div>
                    <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-300">
                      Deposits &amp; Other Credits (Inflows)
                    </h3>
                    <p className="text-[11px] text-slate-400">
                      {reconSummary.clearedInflowsCount} of{" "}
                      {workspace?.inflows.length ?? 0} marked Cleared (*)
                    </p>
                  </div>
                  <div className="text-right">
                    <div className="text-[10px] uppercase text-slate-400">
                      Cleared Deposits
                    </div>
                    <div className="text-sm font-mono font-bold text-emerald-300">
                      {formatCents(reconSummary.clearedInflowsCents)}
                    </div>
                  </div>
                </div>

                <div className="overflow-x-auto max-h-80">
                  <table className="w-full text-xs text-left">
                    <thead className="text-[10px] uppercase text-slate-400 bg-slate-950/60 border-b border-slate-800 sticky top-0">
                      <tr>
                        <th className="py-2 px-3 w-10 text-center">Clr</th>
                        <th className="py-2 px-3">Date</th>
                        <th className="py-2 px-3">Number</th>
                        <th className="py-2 px-3">Description / Memo</th>
                        <th className="py-2 px-3 text-right">Amount</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/60">
                      {filteredReconInflows.map((row) => {
                        const isChecked = clearedSet.has(row.line_id);
                        return (
                          <tr
                            key={row.line_id}
                            onClick={() => toggleLineCleared(row.line_id)}
                            className={`cursor-pointer transition ${
                              isChecked
                                ? "bg-emerald-500/10 hover:bg-emerald-500/15"
                                : "hover:bg-slate-800/50"
                            }`}
                          >
                            <td className="py-2 px-3 text-center">
                              <span
                                className={`inline-flex items-center justify-center w-5 h-5 rounded border text-xs font-mono font-bold ${
                                  isChecked
                                    ? "bg-emerald-500 text-slate-950 border-emerald-400"
                                    : "bg-slate-950 border-slate-700 text-transparent"
                                }`}
                              >
                                *
                              </span>
                            </td>
                            <td className="py-2 px-3 font-mono text-slate-300 whitespace-nowrap">
                              {row.entry_date}
                            </td>
                            <td className="py-2 px-3 font-mono text-emerald-400 whitespace-nowrap">
                              {row.entry_number}
                            </td>
                            <td className="py-2 px-3 text-slate-200 truncate max-w-[200px]">
                              {row.line_description || row.memo}
                            </td>
                            <td className="py-2 px-3 text-right font-mono font-semibold text-slate-100 whitespace-nowrap">
                              {formatCents(row.amount_cents)}
                            </td>
                          </tr>
                        );
                      })}
                      {filteredReconInflows.length === 0 && (
                        <tr>
                          <td
                            colSpan={5}
                            className="py-8 text-center text-slate-500"
                          >
                            No matching unreconciled deposits or credits up to{" "}
                            {statementDate}.
                          </td>
                        </tr>
                      )}
                    </tbody>
                  </table>
                </div>
              </div>
            </div>

            {/* Bottom Summary Bar: Cleared Balance vs Ending Balance -> Difference == $0.00 */}
            <div className="p-5 rounded-2xl bg-slate-900 border border-slate-800 flex flex-wrap items-center justify-between gap-6">
              <div className="grid grid-cols-2 sm:grid-cols-5 gap-6">
                <div>
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    Beginning Balance
                  </div>
                  <div className="text-sm font-mono font-semibold text-slate-200 mt-0.5">
                    {formatCents(reconSummary.beginningCents)}
                  </div>
                </div>
                <div>
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    + Cleared Deposits ({reconSummary.clearedInflowsCount})
                  </div>
                  <div className="text-sm font-mono font-semibold text-emerald-400 mt-0.5">
                    {formatCents(
                      reconSummary.clearedInflowsCents +
                        reconSummary.interestEarnedCents
                    )}
                  </div>
                </div>
                <div>
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    - Cleared Checks ({reconSummary.clearedOutflowsCount})
                  </div>
                  <div className="text-sm font-mono font-semibold text-rose-400 mt-0.5">
                    {formatCents(
                      reconSummary.clearedOutflowsCents +
                        reconSummary.serviceChargeCents
                    )}
                  </div>
                </div>
                <div>
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    = Cleared Balance
                  </div>
                  <div className="text-sm font-mono font-bold text-white mt-0.5">
                    {formatCents(reconSummary.clearedBalanceCents)}
                  </div>
                </div>
                <div>
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    Difference
                  </div>
                  <div
                    className={`text-base font-mono font-extrabold mt-0.5 ${
                      reconSummary.differenceCents === 0
                        ? "text-emerald-400"
                        : "text-rose-400"
                    }`}
                  >
                    {formatCents(reconSummary.differenceCents)}
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-3">
                <button
                  type="button"
                  disabled={loading || reconSummary.differenceCents !== 0}
                  onClick={handleFinishReconciliation}
                  className={`flex items-center gap-2 px-5 py-2.5 rounded-xl text-xs font-bold transition shadow-md ${
                    reconSummary.differenceCents === 0
                      ? "bg-emerald-500 hover:bg-emerald-400 text-slate-950 cursor-pointer"
                      : "bg-slate-800 text-slate-500 border border-slate-700 cursor-not-allowed"
                  }`}
                >
                  <CheckCircle2 className="w-4 h-4" />
                  Reconcile Now (Lock ✓)
                </button>
              </div>
            </div>
          </div>
        )}

        {/* ===================================================================
            SUB-TAB 2: BANK FEEDS & AUTO-MATCH CENTER (.QBO / .OFX / .CSV)
            =================================================================== */}
        {subTab === "BANK_FEEDS" && (
          <div className="space-y-5">
            <div className="p-5 rounded-2xl bg-slate-900/70 border border-slate-800 flex flex-wrap items-center justify-between gap-4">
              <div className="flex flex-wrap items-center gap-4">
                <div className="w-72">
                  <label className="block text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1">
                    Bank / Credit Card Feed Account
                  </label>
                  <AccountSelect
                    accounts={bankAndCardAccounts}
                    value={selectedAccountId}
                    onChange={setSelectedAccountId}
                  />
                </div>

                <div className="flex items-center gap-1.5 pt-4">
                  {(
                    [
                      "FOR_REVIEW",
                      "MATCHED",
                      "ADDED",
                      "EXCLUDED",
                      "ALL",
                    ] as const
                  ).map((st) => (
                    <button
                      key={st}
                      onClick={() => setFeedFilter(st)}
                      className={`px-2.5 py-1 rounded-lg text-[11px] font-mono font-semibold transition cursor-pointer ${
                        feedFilter === st
                          ? "bg-emerald-500 text-slate-950"
                          : "bg-slate-950 text-slate-400 hover:text-white border border-slate-800"
                      }`}
                    >
                      {st.replace("_", " ")} (
                      {st === "ALL"
                        ? feedItems.length
                        : feedItems.filter((i) => i.status === st).length}
                      )
                    </button>
                  ))}
                </div>
              </div>

              <div className="flex items-center gap-2">
                <div className="relative w-64">
                  <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                  <input
                    type="text"
                    value={feedSearch}
                    onChange={(e) => setFeedSearch(e.target.value)}
                    placeholder="Search payee, FITID, memo, rule, $..."
                    className="w-full pl-8 pr-7 py-2 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
                  />
                  {feedSearch && (
                    <button
                      type="button"
                      onClick={() => setFeedSearch("")}
                      className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
                <input
                  ref={fileInputRef}
                  type="file"
                  accept=".qbo,.ofx,.qfx,.csv"
                  onChange={handleUploadBankFeedFile}
                  className="hidden"
                />
                <button
                  type="button"
                  onClick={() => fileInputRef.current?.click()}
                  className="flex items-center gap-1.5 px-3 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold transition cursor-pointer"
                >
                  <Upload className="w-3.5 h-3.5" />
                  Upload Statement (.QBO / .OFX / .CSV)
                </button>
                <button
                  type="button"
                  onClick={handleLoadSampleFeed}
                  className="flex items-center gap-1.5 px-3 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-medium text-sky-300 cursor-pointer"
                >
                  <RefreshCw className="w-3.5 h-3.5" />
                  Refresh Sample Web Connect (.QBO)
                </button>
              </div>
            </div>

            {/* Collapsible Receipt Auto-Match Drawer */}
            <div className="rounded-2xl border border-slate-800 bg-slate-900/65 overflow-hidden">
              <div className="px-4 py-3 flex items-center justify-between gap-3 bg-slate-900/90">
                <button
                  type="button"
                  onClick={() => setReceiptMatchesOpen((o) => !o)}
                  className="flex items-center gap-2.5 text-left cursor-pointer group"
                >
                  <Receipt className="w-4 h-4 text-violet-400" />
                  <span className="text-xs font-bold text-white group-hover:text-violet-200 transition">
                    Receipt Auto-Match
                  </span>
                  <span
                    className={`px-2 py-0.5 rounded-full text-[10px] font-mono font-bold border ${
                      receiptMatches.length > 0
                        ? "bg-violet-500/15 text-violet-300 border-violet-500/35"
                        : "bg-slate-800 text-slate-400 border-slate-700"
                    }`}
                  >
                    {receiptMatches.length} suggested
                  </span>
                  <span className="text-[11px] text-slate-500 hidden sm:inline">
                    Matches uploaded receipts within ±5 days &amp; ±$1.00
                  </span>
                  {receiptMatchesOpen ? (
                    <ChevronUp className="w-4 h-4 text-slate-400" />
                  ) : (
                    <ChevronDown className="w-4 h-4 text-slate-400" />
                  )}
                </button>
                <button
                  type="button"
                  onClick={() => void loadReceiptMatches()}
                  disabled={receiptMatchesLoading}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-slate-950 hover:bg-slate-800 border border-slate-700 text-[11px] font-semibold text-slate-300 disabled:opacity-50 cursor-pointer"
                >
                  <RefreshCw
                    className={`w-3 h-3 ${receiptMatchesLoading ? "animate-spin" : ""}`}
                  />
                  Refresh
                </button>
              </div>

              {receiptMatchesOpen && (
                <div className="border-t border-slate-800">
                  {receiptMatches.length === 0 ? (
                    <div className="px-4 py-6 text-center text-xs text-slate-500">
                      {receiptMatchesLoading
                        ? "Scanning receipts against bank feed items..."
                        : "No high-confidence receipt matches found right now. Upload receipts in the Receipt Vault to auto-match."}
                    </div>
                  ) : (
                    <div className="overflow-x-auto">
                      <table className="w-full text-xs text-left">
                        <thead className="text-[10px] uppercase tracking-wider text-slate-400 bg-slate-950/70 border-b border-slate-800">
                          <tr>
                            <th className="py-2 px-4">Confidence</th>
                            <th className="py-2 px-4">Receipt File &amp; Extracted</th>
                            <th className="py-2 px-4">Bank Feed Item</th>
                            <th className="py-2 px-4 text-right">Date / Amt Delta</th>
                            <th className="py-2 px-4 text-right">Action</th>
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-800/60">
                          {receiptMatches.map((m) => {
                            const key = `${m.attachment_id}::${m.bank_feed_item_id}`;
                            const pct = Math.round(m.confidence * 100);
                            const confClass =
                              pct >= 85
                                ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/35"
                                : pct >= 65
                                ? "bg-amber-500/15 text-amber-300 border-amber-500/35"
                                : "bg-slate-800 text-slate-300 border-slate-700";
                            return (
                              <tr key={key} className="hover:bg-slate-800/35">
                                <td className="py-2.5 px-4 whitespace-nowrap">
                                  <span
                                    className={`inline-flex items-center px-2 py-0.5 rounded-full border font-mono font-bold text-[11px] ${confClass}`}
                                  >
                                    {pct}%
                                  </span>
                                  <div className="text-[10px] text-slate-500 mt-0.5 max-w-[140px] truncate" title={m.match_reason}>
                                    {m.match_reason}
                                  </div>
                                </td>
                                <td className="py-2.5 px-4">
                                  <div className="font-semibold text-white truncate max-w-[220px]" title={m.attachment_file_name}>
                                    {m.attachment_file_name}
                                  </div>
                                  <div className="text-[11px] font-mono text-slate-400">
                                    {m.extracted_date || m.attachment_created_at.slice(0, 10)} ·{" "}
                                    {m.extracted_amount_cents !== null
                                      ? formatCents(m.extracted_amount_cents)
                                      : "No amount"}
                                  </div>
                                </td>
                                <td className="py-2.5 px-4">
                                  <div className="font-semibold text-slate-100 truncate max-w-[220px]">
                                    {m.bank_payee_name}
                                  </div>
                                  <div className="text-[11px] font-mono text-slate-400">
                                    {m.bank_posted_date} ·{" "}
                                    <span className="text-slate-200 font-semibold">
                                      {formatCents(m.bank_amount_cents)}
                                    </span>
                                  </div>
                                </td>
                                <td className="py-2.5 px-4 text-right font-mono text-[11px] text-slate-300 whitespace-nowrap">
                                  <div>
                                    {m.date_diff_days !== null
                                      ? `${m.date_diff_days}d apart`
                                      : "—"}
                                  </div>
                                  <div className="text-slate-400">
                                    {m.amount_diff_cents !== null
                                      ? m.amount_diff_cents === 0
                                        ? "Exact $"
                                        : `Δ ${formatCents(m.amount_diff_cents)}`
                                      : "—"}
                                  </div>
                                </td>
                                <td className="py-2.5 px-4 text-right whitespace-nowrap">
                                  <button
                                    type="button"
                                    disabled={linkingMatchKey === key}
                                    onClick={() => void handleLinkReceiptMatch(m)}
                                    className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-violet-500 hover:bg-violet-400 disabled:opacity-50 text-white font-bold text-[11px] cursor-pointer"
                                  >
                                    <Link2 className="w-3 h-3" />
                                    {linkingMatchKey === key
                                      ? "Linking..."
                                      : "Link Receipt"}
                                  </button>
                                </td>
                              </tr>
                            );
                          })}
                        </tbody>
                      </table>
                    </div>
                  )}
                </div>
              )}
            </div>

            <div className="rounded-2xl border border-slate-800 bg-slate-900/50 overflow-hidden">
              <table className="w-full text-xs text-left">
                <thead className="text-[10px] uppercase tracking-wider text-slate-400 bg-slate-900 border-b border-slate-800">
                  <tr>
                    <th className="py-3 px-4">Date / FITID</th>
                    <th className="py-3 px-4">Downloaded Bank Description</th>
                    <th className="py-3 px-4 text-right">Amount</th>
                    <th className="py-3 px-4">Auto-Match / Rule Suggestion</th>
                    <th className="py-3 px-4 w-72">Target Offset Account</th>
                    <th className="py-3 px-4 text-right">Action</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {filteredFeedItems.map((item) => {
                    const effectiveAccountId =
                      rowAccountOverrides[item.id] ??
                      item.suggested_account_id ??
                      "";
                    return (
                      <tr key={item.id} className="hover:bg-slate-800/40">
                        <td className="py-3 px-4 whitespace-nowrap">
                          <div className="font-mono font-semibold text-slate-200">
                            {item.posted_date}
                          </div>
                          <div className="text-[10px] font-mono text-slate-500">
                            {item.fit_id}
                          </div>
                        </td>
                        <td className="py-3 px-4">
                          <div className="font-semibold text-white">
                            {item.payee_name}
                          </div>
                          <div className="text-[11px] text-slate-400">
                            {item.memo}
                          </div>
                        </td>
                        <td
                          className={`py-3 px-4 text-right font-mono font-bold whitespace-nowrap ${
                            item.amount_cents >= 0
                              ? "text-emerald-400"
                              : "text-rose-300"
                          }`}
                        >
                          {formatCents(item.amount_cents)}
                        </td>
                        <td className="py-3 px-4">
                          {item.matched_entry_number ? (
                            <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-emerald-500/15 border border-emerald-500/30 text-emerald-300 font-mono text-[11px]">
                              <Check className="w-3.5 h-3.5" />
                              AUTO-MATCH: {item.matched_entry_number}
                            </span>
                          ) : item.suggested_rule_name ? (
                            <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-purple-500/15 border border-purple-500/30 text-purple-300 text-[11px]">
                              <Sparkles className="w-3.5 h-3.5" />
                              RULE: {item.suggested_rule_name}
                            </span>
                          ) : (
                            <span className="text-[11px] text-slate-500">
                              Manual Categorization
                            </span>
                          )}
                        </td>
                        <td className="py-3 px-4">
                          {item.status === "FOR_REVIEW" ? (
                            <AccountSelect
                              accounts={accounts.filter(
                                (a) => a.account.id !== item.bank_account_id
                              )}
                              value={effectiveAccountId}
                              onChange={(val) =>
                                setRowAccountOverrides((prev) => ({
                                  ...prev,
                                  [item.id]: val,
                                }))
                              }
                              placeholder="Select Category Account..."
                            />
                          ) : (
                            <span className="font-mono text-slate-400">
                              {item.matched_entry_number || item.status}
                            </span>
                          )}
                        </td>
                        <td className="py-3 px-4 text-right whitespace-nowrap">
                          {item.status === "FOR_REVIEW" ? (
                            <div className="inline-flex items-center gap-1.5">
                              {item.matched_journal_entry_id && (
                                <button
                                  type="button"
                                  onClick={() =>
                                    handleAcceptFeedItem(item, "MATCH_EXISTING")
                                  }
                                  className="px-2.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-[11px] cursor-pointer"
                                >
                                  Match {item.matched_entry_number}
                                </button>
                              )}
                              <button
                                type="button"
                                onClick={() =>
                                  handleAcceptFeedItem(item, "ADD_NEW")
                                }
                                className="px-2.5 py-1.5 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 font-bold text-[11px] cursor-pointer"
                              >
                                Add to Ledger
                              </button>
                              <button
                                type="button"
                                onClick={() =>
                                  handleAcceptFeedItem(item, "EXCLUDE")
                                }
                                className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-400 hover:text-rose-300 cursor-pointer"
                                title="Exclude from Ledger"
                              >
                                <XCircle className="w-3.5 h-3.5" />
                              </button>
                            </div>
                          ) : (
                            <span className="px-2 py-0.5 rounded bg-slate-800 text-emerald-300 font-mono text-[10px]">
                              {item.status}
                            </span>
                          )}
                        </td>
                      </tr>
                    );
                  })}
                  {filteredFeedItems.length === 0 && (
                    <tr>
                      <td
                        colSpan={6}
                        className="py-10 text-center text-slate-500"
                      >
                        No bank feed items in "{feedFilter}" view.
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {/* ===================================================================
            SUB-TAB: LIVE BANK SYNC (SIMPLEFIN BRIDGE & PLAID)
            =================================================================== */}
        {subTab === "LIVE_SYNC" && (
          <BankConnectionsPanel
            accounts={accounts}
            onSynced={async () => {
              await loadWorkspaceAndData(selectedAccountId, statementDate);
              await onDataChanged();
            }}
            onGoToBankFeeds={(ledgerAcctId) => {
              if (ledgerAcctId) {
                setSelectedAccountId(ledgerAcctId);
              }
              setSubTab("BANK_FEEDS");
            }}
          />
        )}

        {/* ===================================================================
            SUB-TAB 3: BANK FEED CATEGORIZATION RULES ENGINE
            =================================================================== */}
        {subTab === "RULES" && (
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
            {/* Create New Rule Form */}
            <form
              onSubmit={handleCreateRule}
              className="p-5 rounded-2xl bg-slate-900/70 border border-slate-800 space-y-4 h-fit"
            >
              <div className="flex items-center gap-2">
                <Wand2 className="w-4 h-4 text-purple-400" />
                <h3 className="text-sm font-bold text-white">
                  New Bank Feed Categorization Rule
                </h3>
              </div>

              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  Rule Name
                </label>
                <input
                  type="text"
                  required
                  value={newRuleName}
                  onChange={(e) => setNewRuleName(e.target.value)}
                  placeholder="e.g. Stripe Payout / SaaS Subscription Rule"
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Description Contains
                  </label>
                  <input
                    type="text"
                    required
                    value={newRuleMatchText}
                    onChange={(e) => setNewRuleMatchText(e.target.value)}
                    placeholder="e.g. STRIPE"
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                  />
                </div>
                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Transaction Direction
                  </label>
                  <ThemedSelect
                    value={newRuleDirection}
                    onChange={setNewRuleDirection}
                    options={[
                      { value: "OUTFLOW", label: "Money Out (Outflow)" },
                      { value: "INFLOW", label: "Money In (Inflow)" },
                      { value: "ANY", label: "Any Direction" },
                    ]}
                  />
                </div>
              </div>

              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  Assign Normalized Payee Name
                </label>
                <input
                  type="text"
                  value={newRulePayee}
                  onChange={(e) => setNewRulePayee(e.target.value)}
                  placeholder="e.g. Stripe Merchant Settlement"
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                />
              </div>

              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  Target GL Account
                </label>
                <AccountSelect
                  accounts={accounts}
                  value={newRuleTargetAccountId}
                  onChange={setNewRuleTargetAccountId}
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Assign Class (Optional)
                  </label>
                  <ThemedSelect
                    value={newRuleClassName}
                    onChange={setNewRuleClassName}
                    options={[
                      { value: "", label: "— No Class —" },
                      ...classes.map((c) => ({
                        value: c.name,
                        label: c.name,
                      })),
                    ]}
                  />
                </div>
                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Priority (Lower = First)
                  </label>
                  <input
                    type="number"
                    value={newRulePriority}
                    onChange={(e) => setNewRulePriority(e.target.value)}
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                  />
                </div>
              </div>

              <button
                type="submit"
                disabled={loading}
                className="w-full flex items-center justify-center gap-1.5 px-4 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold transition cursor-pointer"
              >
                <Plus className="w-4 h-4" />
                Save Categorization Rule
              </button>
            </form>

            {/* Active Rules Table */}
            <div className="lg:col-span-2 rounded-2xl border border-slate-800 bg-slate-900/50 overflow-hidden h-fit">
              <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex items-center justify-between gap-3">
                <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  Active Bank Feed Auto-Categorization Rules ({filteredRules.length})
                </h3>
                <div className="relative w-64">
                  <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                  <input
                    type="text"
                    value={ruleSearch}
                    onChange={(e) => setRuleSearch(e.target.value)}
                    placeholder="Search rule name, pattern, account..."
                    className="w-full pl-8 pr-7 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
                  />
                  {ruleSearch && (
                    <button
                      type="button"
                      onClick={() => setRuleSearch("")}
                      className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              </div>
              <table className="w-full text-xs text-left">
                <thead className="text-[10px] uppercase text-slate-400 bg-slate-950/60 border-b border-slate-800">
                  <tr>
                    <th className="py-2.5 px-4">Priority</th>
                    <th className="py-2.5 px-4">Rule Name</th>
                    <th className="py-2.5 px-4">Contains Pattern</th>
                    <th className="py-2.5 px-4">Target Account</th>
                    <th className="py-2.5 px-4">Class</th>
                    <th className="py-2.5 px-4 text-right">Delete</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {filteredRules.map((r) => (
                    <tr key={r.id} className="hover:bg-slate-800/40">
                      <td className="py-2.5 px-4 font-mono text-slate-400">
                        #{r.priority}
                      </td>
                      <td className="py-2.5 px-4">
                        <div className="font-semibold text-white">
                          {r.rule_name}
                        </div>
                        <div className="text-[10px] text-slate-400">
                          Payee: {r.assign_payee || "Keep original"}
                        </div>
                      </td>
                      <td className="py-2.5 px-4">
                        <span className="px-2 py-0.5 rounded bg-purple-500/15 border border-purple-500/30 text-purple-300 font-mono text-[11px]">
                          "{r.match_text}" ({r.direction})
                        </span>
                      </td>
                      <td className="py-2.5 px-4 font-mono text-emerald-400">
                        {r.target_account_code} · {r.target_account_name}
                      </td>
                      <td className="py-2.5 px-4 text-slate-300">
                        {r.class_name || "—"}
                      </td>
                      <td className="py-2.5 px-4 text-right">
                        <button
                          type="button"
                          onClick={() => handleDeleteRule(r.id)}
                          className="p-1.5 rounded-lg bg-slate-800 hover:bg-rose-950 text-slate-400 hover:text-rose-300 cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {/* ===================================================================
            SUB-TAB 4: TRANSFER FUNDS BETWEEN ACCOUNTS & RECONCILIATION HISTORY
            =================================================================== */}
        {subTab === "TRANSFERS" && (
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
            {/* Transfer Funds Paper-Form */}
            <form
              onSubmit={handleCreateTransfer}
              className="p-5 rounded-2xl bg-slate-900/70 border border-slate-800 space-y-4 h-fit"
            >
              <div className="flex items-center gap-2">
                <ArrowLeftRight className="w-4 h-4 text-emerald-400" />
                <h3 className="text-sm font-bold text-white">
                  Transfer Funds Between Accounts
                </h3>
              </div>

              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  Transfer Date
                </label>
                <input
                  type="date"
                  value={transferDate}
                  onChange={(e) => setTransferDate(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs font-mono text-white"
                />
              </div>

              <div>
                <div className="flex items-center justify-between mb-1">
                  <label className="text-[11px] text-slate-400">
                    Transfer Funds From
                  </label>
                  {fromAccountObj && (
                    <span className="text-[10px] font-mono text-slate-400">
                      Bal: {formatCents(fromAccountObj.balance_cents)}
                    </span>
                  )}
                </div>
                <AccountSelect
                  accounts={accounts}
                  value={transferFromId}
                  onChange={setTransferFromId}
                />
              </div>

              <div>
                <div className="flex items-center justify-between mb-1">
                  <label className="text-[11px] text-slate-400">
                    Transfer Funds To
                  </label>
                  {toAccountObj && (
                    <span className="text-[10px] font-mono text-slate-400">
                      Bal: {formatCents(toAccountObj.balance_cents)}
                    </span>
                  )}
                </div>
                <AccountSelect
                  accounts={accounts}
                  value={transferToId}
                  onChange={setTransferToId}
                />
              </div>

              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  Transfer Amount ($)
                </label>
                <input
                  type="text"
                  required
                  value={transferAmountInput}
                  onChange={(e) => setTransferAmountInput(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-emerald-500/50 text-sm font-mono font-bold text-right text-emerald-300"
                />
              </div>

              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  Memo
                </label>
                <input
                  type="text"
                  value={transferMemo}
                  onChange={(e) => setTransferMemo(e.target.value)}
                  className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white"
                />
              </div>

              <button
                type="submit"
                disabled={loading}
                className="w-full flex items-center justify-center gap-2 px-4 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold transition cursor-pointer"
              >
                <ArrowLeftRight className="w-4 h-4" />
                Save &amp; Post Funds Transfer
              </button>
            </form>

            {/* Right Column: Recent Transfers & Completed Reconciliations */}
            <div className="lg:col-span-2 space-y-6">
              {/* Search bar for Reconciliations & Transfers */}
              <div className="relative">
                <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                <input
                  type="text"
                  value={transferSearch}
                  onChange={(e) => setTransferSearch(e.target.value)}
                  placeholder="Search completed reconciliations or funds transfers by #, date, account, memo, amount..."
                  className="w-full pl-8 pr-7 py-2 rounded-xl bg-slate-900 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500/60"
                />
                {transferSearch && (
                  <button
                    type="button"
                    onClick={() => setTransferSearch("")}
                    className="absolute right-2.5 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300 cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>

              {/* Completed Reconciliations Table */}
              <div className="rounded-2xl border border-slate-800 bg-slate-900/50 overflow-hidden">
                <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex items-center gap-2">
                  <History className="w-4 h-4 text-emerald-400" />
                  <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                    Completed Bank &amp; Credit Card Reconciliations (
                    {filteredReconciliations.length})
                  </h3>
                </div>
                <table className="w-full text-xs text-left">
                  <thead className="text-[10px] uppercase text-slate-400 bg-slate-950/60 border-b border-slate-800">
                    <tr>
                      <th className="py-2.5 px-4">Statement Date</th>
                      <th className="py-2.5 px-4">Account</th>
                      <th className="py-2.5 px-4 text-right">Beginning</th>
                      <th className="py-2.5 px-4 text-right">+ Cleared In</th>
                      <th className="py-2.5 px-4 text-right">- Cleared Out</th>
                      <th className="py-2.5 px-4 text-right">Ending Balance</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {filteredReconciliations.map((rec) => (
                      <tr key={rec.id} className="hover:bg-slate-800/40">
                        <td className="py-2.5 px-4 font-mono text-slate-200">
                          {rec.statement_date}
                        </td>
                        <td className="py-2.5 px-4 font-mono text-emerald-400">
                          {rec.account_code} · {rec.account_name}
                        </td>
                        <td className="py-2.5 px-4 text-right font-mono text-slate-300">
                          {formatCents(rec.beginning_balance_cents)}
                        </td>
                        <td className="py-2.5 px-4 text-right font-mono text-emerald-300">
                          {formatCents(rec.cleared_inflows_cents)} (
                          {rec.cleared_inflows_count})
                        </td>
                        <td className="py-2.5 px-4 text-right font-mono text-rose-300">
                          {formatCents(rec.cleared_outflows_cents)} (
                          {rec.cleared_outflows_count})
                        </td>
                        <td className="py-2.5 px-4 text-right font-mono font-bold text-white">
                          {formatCents(rec.ending_balance_cents)}
                        </td>
                      </tr>
                    ))}
                    {filteredReconciliations.length === 0 && (
                      <tr>
                        <td
                          colSpan={6}
                          className="py-6 text-center text-slate-500"
                        >
                          No completed reconciliations match your filter.
                        </td>
                      </tr>
                    )}
                  </tbody>
                </table>
              </div>

              {/* Recent Funds Transfers Table */}
              <div className="rounded-2xl border border-slate-800 bg-slate-900/50 overflow-hidden">
                <div className="px-4 py-3 bg-slate-900 border-b border-slate-800 flex items-center gap-2">
                  <ArrowLeftRight className="w-4 h-4 text-sky-400" />
                  <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                    Funds Transfer History ({filteredTransfers.length})
                  </h3>
                </div>
                <table className="w-full text-xs text-left">
                  <thead className="text-[10px] uppercase text-slate-400 bg-slate-950/60 border-b border-slate-800">
                    <tr>
                      <th className="py-2.5 px-4">Transfer #</th>
                      <th className="py-2.5 px-4">Date</th>
                      <th className="py-2.5 px-4">From Account</th>
                      <th className="py-2.5 px-4">To Account</th>
                      <th className="py-2.5 px-4">Memo</th>
                      <th className="py-2.5 px-4 text-right">Amount</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {filteredTransfers.map((t) => (
                      <tr key={t.id} className="hover:bg-slate-800/40">
                        <td className="py-2.5 px-4 font-mono font-bold text-emerald-400">
                          {t.transfer_number}
                        </td>
                        <td className="py-2.5 px-4 font-mono text-slate-300">
                          {t.transfer_date}
                        </td>
                        <td className="py-2.5 px-4 font-mono text-slate-200">
                          {t.from_account_code} · {t.from_account_name}
                        </td>
                        <td className="py-2.5 px-4 font-mono text-slate-200">
                          {t.to_account_code} · {t.to_account_name}
                        </td>
                        <td className="py-2.5 px-4 text-slate-400">{t.memo}</td>
                        <td className="py-2.5 px-4 text-right font-mono font-bold text-white">
                          {formatCents(t.amount_cents)}
                        </td>
                      </tr>
                    ))}
                    {filteredTransfers.length === 0 && (
                      <tr>
                        <td
                          colSpan={6}
                          className="py-6 text-center text-slate-500"
                        >
                          No funds transfers match your filter.
                        </td>
                      </tr>
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};

