import React, { useEffect, useState } from "react";
import { RotateCcw } from "lucide-react";
import {
  AccountWithBalance,
  CreditMemo,
  Customer,
  CustomerRefund,
  formatCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

interface Props {
  customers: Customer[];
  accounts: AccountWithBalance[];
  creditMemos: CreditMemo[];
  onRefreshLedger: () => Promise<void>;
  onInspectJournalEntry: (entryId: string) => void;
}

export const CustomerRefundsPanel: React.FC<Props> = ({
  customers,
  accounts,
  creditMemos,
  onRefreshLedger,
  onInspectJournalEntry,
}) => {
  const [refunds, setRefunds] = useState<CustomerRefund[]>([]);
  const [customerId, setCustomerId] = useState(customers[0]?.id ?? "");
  const [paymentAccountId, setPaymentAccountId] = useState(
    accounts.find((a) => a.account.account_subtype === "Bank")?.account.id ??
      accounts[0]?.account.id ??
      ""
  );
  const [creditMemoId, setCreditMemoId] = useState("");
  const [refundDate, setRefundDate] = useState(todayIsoDate());
  const [paymentMethod, setPaymentMethod] = useState("Check");
  const [amountDollars, setAmountDollars] = useState("0.00");
  const [memo, setMemo] = useState("");
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const load = async () => {
    setRefunds(await ledgerApi.listCustomerRefunds());
  };

  useEffect(() => {
    load();
  }, []);

  useEffect(() => {
    if (!customerId && customers.length > 0) setCustomerId(customers[0].id);
  }, [customers]);

  const handleIssueRefund = async (e: React.FormEvent) => {
    e.preventDefault();
    const amountCents = Math.round((parseFloat(amountDollars) || 0) * 100);
    if (!customerId || !paymentAccountId || amountCents <= 0) {
      setStatusMsg("Select customer, bank account, and a positive amount.");
      return;
    }
    try {
      await ledgerApi.createCustomerRefund({
        refund_number: null,
        customer_id: customerId,
        refund_date: refundDate,
        payment_account_id: paymentAccountId,
        payment_method: paymentMethod,
        credit_memo_id: creditMemoId || null,
        memo,
        amount_cents: amountCents,
      });
      setAmountDollars("0.00");
      setMemo("");
      setCreditMemoId("");
      setStatusMsg("Customer refund issued and posted to A/R & Bank.");
      await load();
      await onRefreshLedger();
    } catch (err) {
      setStatusMsg(String(err));
    }
  };

  return (
    <div className="space-y-4">
      {statusMsg && (
        <div className="px-4 py-2 rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-xs text-emerald-300 flex justify-between">
          <span>{statusMsg}</span>
          <button
            type="button"
            onClick={() => setStatusMsg(null)}
            className="underline cursor-pointer"
          >
            Dismiss
          </button>
        </div>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <form
          onSubmit={handleIssueRefund}
          className="rounded-xl bg-slate-900 border border-slate-800 p-4 space-y-3"
        >
          <div className="flex items-center gap-2 text-sm font-bold text-slate-100">
            <RotateCcw className="w-4 h-4 text-emerald-400" />
            Issue Customer Refund
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Customer
            </label>
            <select
              value={customerId}
              onChange={(e) => setCustomerId(e.target.value)}
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
            >
              {customers.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Apply to Open Credit Memo (Optional)
            </label>
            <select
              value={creditMemoId}
              onChange={(e) => {
                setCreditMemoId(e.target.value);
                const cm = creditMemos.find((m) => m.id === e.target.value);
                if (cm) {
                  setCustomerId(cm.customer_id);
                  setAmountDollars(
                    (cm.remaining_credit_cents / 100).toFixed(2)
                  );
                }
              }}
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
            >
              <option value="">Direct Overpayment Refund</option>
              {creditMemos
                .filter((m) => m.remaining_credit_cents > 0)
                .map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.credit_memo_number} · {m.customer_name} (
                    {formatCents(m.remaining_credit_cents)})
                  </option>
                ))}
            </select>
          </div>
          <div className="grid grid-cols-2 gap-2">
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Refund Date
              </label>
              <input
                type="date"
                value={refundDate}
                onChange={(e) => setRefundDate(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
            </div>
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Amount ($)
              </label>
              <input
                type="number"
                step="0.01"
                min="0"
                value={amountDollars}
                onChange={(e) => setAmountDollars(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-2">
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Refund From Account
              </label>
              <select
                value={paymentAccountId}
                onChange={(e) => setPaymentAccountId(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              >
                {accounts
                  .filter(
                    (a) =>
                      a.account.account_subtype === "Bank" ||
                      a.account.account_subtype === "CreditCard"
                  )
                  .map((a) => (
                    <option key={a.account.id} value={a.account.id}>
                      {a.account.code} · {a.account.name}
                    </option>
                  ))}
              </select>
            </div>
            <div>
              <label className="block text-[11px] text-slate-400 mb-1">
                Method
              </label>
              <select
                value={paymentMethod}
                onChange={(e) => setPaymentMethod(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
              >
                <option value="Check">Check</option>
                <option value="ACH">ACH / EFT</option>
                <option value="Credit Card">Credit Card</option>
              </select>
            </div>
          </div>
          <div>
            <label className="block text-[11px] text-slate-400 mb-1">
              Memo
            </label>
            <input
              type="text"
              value={memo}
              onChange={(e) => setMemo(e.target.value)}
              placeholder="Refund reason"
              className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100"
            />
          </div>
          <button
            type="submit"
            className="w-full py-2 rounded-lg bg-emerald-500 text-slate-950 text-xs font-bold hover:bg-emerald-400 cursor-pointer"
          >
            Issue Refund Check / Receipt
          </button>
        </form>

        <div className="lg:col-span-2 rounded-xl bg-slate-900 border border-slate-800 overflow-hidden">
          <div className="px-5 py-3.5 border-b border-slate-800">
            <h3 className="text-sm font-bold text-slate-100">
              Customer Refunds ({refunds.length})
            </h3>
          </div>
          <table className="w-full text-xs">
            <thead className="bg-slate-950 text-slate-400">
              <tr>
                <th className="text-left px-4 py-2.5">Refund #</th>
                <th className="text-left px-4 py-2.5">Date</th>
                <th className="text-left px-4 py-2.5">Customer</th>
                <th className="text-left px-4 py-2.5">Method</th>
                <th className="text-left px-4 py-2.5">Memo</th>
                <th className="text-right px-4 py-2.5">Amount</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {refunds.map((r) => (
                <tr key={r.id} className="hover:bg-slate-800/40">
                  <td
                    onClick={() => onInspectJournalEntry(r.journal_entry_id)}
                    className="px-4 py-2.5 font-mono text-emerald-300 cursor-pointer hover:underline"
                  >
                    {r.refund_number}
                  </td>
                  <td className="px-4 py-2.5 font-mono text-slate-400">
                    {r.refund_date}
                  </td>
                  <td className="px-4 py-2.5 text-slate-100">
                    {r.customer_name}
                  </td>
                  <td className="px-4 py-2.5 text-slate-300">
                    {r.payment_method}
                  </td>
                  <td className="px-4 py-2.5 text-slate-400">
                    {r.memo || "—"}
                  </td>
                  <td className="px-4 py-2.5 text-right font-mono font-semibold text-rose-300">
                    {formatCents(r.amount_cents)}
                  </td>
                </tr>
              ))}
              {refunds.length === 0 && (
                <tr>
                  <td
                    colSpan={6}
                    className="px-4 py-8 text-center text-slate-500"
                  >
                    No customer refunds issued yet.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};
