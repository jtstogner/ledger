import React, { useEffect, useState } from "react";
import {
  Car,
  Download,
  FileSpreadsheet,
  Globe2,
  KeyRound,
  PackageCheck,
  Printer,
  RotateCcw,
  Upload,
} from "lucide-react";
import {
  AccountWithBalance,
  CatalogItem,
  Customer,
  FxRevaluationPreview,
  InventoryLot,
  JournalEntry,
  MileageLog,
  PayrollTaxFormsPreview,
  SalesOrder,
  Vendor,
  Vendor1099Report,
  formatCents,
  parseDollarsToCents,
  todayIsoDate,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import {
  PrintableDocPayload,
  PrintableDocumentModal,
} from "./PrintableDocumentModal";

interface ClosingProps {
  entries: JournalEntry[];
  onRefreshLedger: () => Promise<void>;
  onStatus: (msg: string) => void;
}

export const ClosingAndCopyPanel: React.FC<ClosingProps> = ({
  entries,
  onRefreshLedger,
  onStatus,
}) => {
  const [hasPw, setHasPw] = useState(false);
  const [pwInput, setPwInput] = useState("");
  const [voidEntryId, setVoidEntryId] = useState(
    entries.find((e) => e.status === "Posted" && !e.reversed_by_id)?.id ?? ""
  );
  const [reversalDate, setReversalDate] = useState(todayIsoDate);
  const [closingPwForVoid, setClosingPwForVoid] = useState("");
  const [exportedJson, setExportedJson] = useState("");
  const [importJson, setImportJson] = useState("");

  useEffect(() => {
    ledgerApi.hasClosingPassword().then(setHasPw);
  }, []);

  const handleSavePw = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await ledgerApi.setClosingPassword(pwInput);
      setHasPw(pwInput.trim().length > 0);
      setPwInput("");
      onStatus(
        pwInput.trim()
          ? "Closing-date password updated."
          : "Closing-date password cleared."
      );
    } catch (err) {
      onStatus(`Error: ${String(err)}`);
    }
  };

  const handleReversingVoid = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!voidEntryId) return;
    try {
      const rev = await ledgerApi.voidEntryWithReversalOnDate(
        voidEntryId,
        reversalDate,
        closingPwForVoid || null
      );
      setClosingPwForVoid("");
      onStatus(`Created reversing void ${rev.entry_number} on ${reversalDate}.`);
      await onRefreshLedger();
    } catch (err) {
      onStatus(`Error: ${String(err)}`);
    }
  };

  const handleExportCopy = async () => {
    try {
      const json = await ledgerApi.exportAccountantsCopyJson();
      setExportedJson(json);
      onStatus("Generated Accountant's Copy JSON package.");
    } catch (err) {
      onStatus(`Error: ${String(err)}`);
    }
  };

  const handleImportAdjustments = async () => {
    if (!importJson.trim()) return;
    try {
      const res = await ledgerApi.importAccountantAdjustmentsJson(importJson);
      setImportJson("");
      onStatus(
        `Imported ${res.imported_count} accountant adjusting entry(ies).`
      );
      await onRefreshLedger();
    } catch (err) {
      onStatus(`Error: ${String(err)}`);
    }
  };

  return (
    <div className="space-y-4">
      <form
        onSubmit={handleSavePw}
        className="p-3 rounded-lg border border-slate-800 bg-slate-950/60 space-y-2"
      >
        <div className="flex items-center justify-between">
          <span className="text-xs font-bold text-slate-200 flex items-center gap-1.5">
            <KeyRound className="w-3.5 h-3.5 text-amber-400" />
            Closing-Date Password / PIN
          </span>
          <span className="text-[11px] text-slate-400">
            Status: {hasPw ? "Protected" : "Not Set"}
          </span>
        </div>
        <div className="flex gap-2">
          <input
            type="password"
            value={pwInput}
            onChange={(e) => setPwInput(e.target.value)}
            placeholder="New closing password (leave blank to clear)..."
            className="flex-1 bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
          />
          <button
            type="submit"
            className="px-3 py-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 text-xs font-semibold text-white"
          >
            Save Password
          </button>
        </div>
      </form>

      <form
        onSubmit={handleReversingVoid}
        className="p-3 rounded-lg border border-slate-800 bg-slate-950/60 space-y-2"
      >
        <div className="text-xs font-bold text-slate-200 flex items-center gap-1.5">
          <RotateCcw className="w-3.5 h-3.5 text-sky-400" />
          Accountant-Style Reversing Void (Preserves Closed Periods)
        </div>
        <div className="grid grid-cols-1 md:grid-cols-4 gap-2">
          <select
            value={voidEntryId}
            onChange={(e) => setVoidEntryId(e.target.value)}
            className="md:col-span-2 bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
          >
            <option value="">Select posted journal entry...</option>
            {entries
              .filter((e) => e.status === "Posted" && !e.reversed_by_id)
              .slice(0, 40)
              .map((e) => (
                <option key={e.id} value={e.id}>
                  {e.entry_number} · {e.entry_date} · {e.memo || "No memo"}
                </option>
              ))}
          </select>
          <input
            type="date"
            value={reversalDate}
            onChange={(e) => setReversalDate(e.target.value)}
            className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
          />
          <input
            type="password"
            value={closingPwForVoid}
            onChange={(e) => setClosingPwForVoid(e.target.value)}
            placeholder="Closing pw (if prior period)"
            className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
          />
        </div>
        <button
          type="submit"
          className="px-3 py-1.5 rounded-lg bg-sky-600 hover:bg-sky-500 text-xs font-semibold text-white"
        >
          Post Reversing Void Entry
        </button>
      </form>

      <div className="p-3 rounded-lg border border-slate-800 bg-slate-950/60 space-y-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-bold text-slate-200">
            Accountant's Copy Export & Adjusting Entries Import
          </span>
          <button
            type="button"
            onClick={handleExportCopy}
            className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold text-white"
          >
            <Download className="w-3.5 h-3.5" /> Export Accountant's Copy
          </button>
        </div>
        {exportedJson && (
          <textarea
            readOnly
            rows={4}
            value={exportedJson}
            className="w-full bg-slate-950 border border-slate-800 rounded-lg p-2 text-[11px] font-mono text-emerald-300"
          />
        )}
        <textarea
          rows={3}
          value={importJson}
          onChange={(e) => setImportJson(e.target.value)}
          placeholder='Paste accountant adjusting entries JSON array ([{"entry_date":"2026-03-31","memo":"AJE","post_immediately":true,"lines":[...]}])'
          className="w-full bg-slate-950 border border-slate-800 rounded-lg p-2 text-[11px] font-mono text-slate-200"
        />
        <button
          type="button"
          onClick={handleImportAdjustments}
          className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-violet-600 hover:bg-violet-500 text-xs font-semibold text-white"
        >
          <Upload className="w-3.5 h-3.5" /> Import Adjusting Journal Entries
        </button>
      </div>
    </div>
  );
};

export const MileagePanel: React.FC<{ onStatus: (msg: string) => void }> = ({
  onStatus,
}) => {
  const [logs, setLogs] = useState<MileageLog[]>([]);
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [tripDate, setTripDate] = useState(todayIsoDate);
  const [vehicle, setVehicle] = useState("Company Van #1");
  const [odoStart, setOdoStart] = useState("12400");
  const [odoEnd, setOdoEnd] = useState("12445");
  const [rateCents, setRateCents] = useState("67");
  const [customerId, setCustomerId] = useState("");
  const [isBillable, setIsBillable] = useState(false);
  const [notes, setNotes] = useState("");

  const load = async () => {
    const [m, c] = await Promise.all([
      ledgerApi.listMileageLogs(),
      ledgerApi.listCustomers(),
    ]);
    setLogs(m);
    setCustomers(c);
  };

  useEffect(() => {
    load();
  }, []);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await ledgerApi.createMileageLog({
        trip_date: tripDate,
        vehicle_name: vehicle,
        odometer_start: Number(odoStart) || 0,
        odometer_end: Number(odoEnd) || 0,
        rate_cents_per_mile: Number(rateCents) || 67,
        customer_id: customerId || null,
        is_billable: isBillable,
        notes,
      });
      setNotes("");
      onStatus("Mileage trip logged.");
      await load();
    } catch (err) {
      onStatus(`Error: ${String(err)}`);
    }
  };

  return (
    <div className="space-y-4">
      <form
        onSubmit={handleAdd}
        className="grid grid-cols-2 md:grid-cols-4 gap-2 p-3 rounded-lg border border-slate-800 bg-slate-950/60"
      >
        <input
          type="date"
          value={tripDate}
          onChange={(e) => setTripDate(e.target.value)}
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        />
        <input
          value={vehicle}
          onChange={(e) => setVehicle(e.target.value)}
          placeholder="Vehicle"
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        />
        <input
          type="number"
          value={odoStart}
          onChange={(e) => setOdoStart(e.target.value)}
          placeholder="Odo Start"
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        />
        <input
          type="number"
          value={odoEnd}
          onChange={(e) => setOdoEnd(e.target.value)}
          placeholder="Odo End"
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        />
        <input
          type="number"
          value={rateCents}
          onChange={(e) => setRateCents(e.target.value)}
          placeholder="IRS Rate (cents/mi)"
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        />
        <select
          value={customerId}
          onChange={(e) => setCustomerId(e.target.value)}
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        >
          <option value="">Customer:Job (optional)</option>
          {customers.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
            </option>
          ))}
        </select>
        <input
          value={notes}
          onChange={(e) => setNotes(e.target.value)}
          placeholder="Trip purpose / notes"
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        />
        <div className="flex items-center justify-between gap-2">
          <label className="inline-flex items-center gap-1 text-[11px] text-slate-300">
            <input
              type="checkbox"
              checked={isBillable}
              onChange={(e) => setIsBillable(e.target.checked)}
            />
            Billable
          </label>
          <button
            type="submit"
            className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold text-white"
          >
            <Car className="w-3.5 h-3.5" /> Log Trip
          </button>
        </div>
      </form>

      <div className="border border-slate-800 rounded-lg overflow-hidden">
        <table className="w-full text-xs">
          <thead className="bg-slate-950 text-slate-400 text-[11px] uppercase">
            <tr>
              <th className="py-2 px-3 text-left">Date</th>
              <th className="py-2 px-3 text-left">Vehicle</th>
              <th className="py-2 px-3 text-right">Miles</th>
              <th className="py-2 px-3 text-right">Deduction</th>
              <th className="py-2 px-3 text-left">Customer / Notes</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-800/70">
            {logs.map((l) => (
              <tr key={l.id}>
                <td className="py-1.5 px-3 font-mono">{l.trip_date}</td>
                <td className="py-1.5 px-3">{l.vehicle_name}</td>
                <td className="py-1.5 px-3 text-right font-mono">
                  {(l.total_miles_hundredths / 100).toFixed(2)}
                </td>
                <td className="py-1.5 px-3 text-right font-mono text-emerald-400">
                  {formatCents(l.deductible_cents)}
                </td>
                <td className="py-1.5 px-3 text-slate-400">
                  {l.customer_name ? `${l.customer_name} · ` : ""}
                  {l.notes}
                </td>
              </tr>
            ))}
            {logs.length === 0 && (
              <tr>
                <td colSpan={5} className="py-4 text-center text-slate-500">
                  No mileage logs recorded yet.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
};

export const LotsAndDropShipPanel: React.FC<{
  onStatus: (msg: string) => void;
}> = ({ onStatus }) => {
  const [lots, setLots] = useState<InventoryLot[]>([]);
  const [items, setItems] = useState<CatalogItem[]>([]);
  const [salesOrders, setSalesOrders] = useState<SalesOrder[]>([]);
  const [vendors, setVendors] = useState<Vendor[]>([]);

  const [itemId, setItemId] = useState("");
  const [lotCode, setLotCode] = useState("");
  const [bin, setBin] = useState("AISLE-A1");
  const [qtyStr, setQtyStr] = useState("10");
  const [expDate, setExpDate] = useState("");

  const [soId, setSoId] = useState("");
  const [vendorId, setVendorId] = useState("");
  const [poDate, setPoDate] = useState(todayIsoDate);
  const [expectedDate, setExpectedDate] = useState(todayIsoDate);

  const load = async () => {
    const [l, i, so, v] = await Promise.all([
      ledgerApi.listInventoryLots(null),
      ledgerApi.listItems(),
      ledgerApi.listSalesOrders(),
      ledgerApi.listVendors(),
    ]);
    setLots(l);
    setItems(i);
    setSalesOrders(so);
    setVendors(v);
    if (!itemId && i.length > 0) setItemId(i[0].id);
    if (!soId && so.length > 0) setSoId(so[0].id);
    if (!vendorId && v.length > 0) setVendorId(v[0].id);
  };

  useEffect(() => {
    load();
  }, []);

  const handleAddLot = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!itemId || !lotCode.trim()) return;
    try {
      await ledgerApi.createInventoryLot({
        item_id: itemId,
        lot_or_serial: lotCode,
        warehouse_bin: bin,
        quantity_hundredths: Math.round((Number(qtyStr) || 0) * 100),
        expiration_date: expDate,
        notes: "",
      });
      setLotCode("");
      onStatus("Added inventory lot/serial bin record.");
      await load();
    } catch (err) {
      onStatus(`Error: ${String(err)}`);
    }
  };

  const handleDropShip = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!soId || !vendorId) return;
    try {
      const po = await ledgerApi.createPoFromSalesOrder(
        soId,
        vendorId,
        poDate,
        expectedDate,
        ""
      );
      onStatus(
        `Created Drop-Ship Purchase Order ${po.po_number} (${formatCents(po.total_cents)}).`
      );
    } catch (err) {
      onStatus(`Error: ${String(err)}`);
    }
  };

  return (
    <div className="space-y-4">
      <form
        onSubmit={handleDropShip}
        className="p-3 rounded-lg border border-slate-800 bg-slate-950/60 space-y-2"
      >
        <div className="text-xs font-bold text-slate-200 flex items-center gap-1.5">
          <PackageCheck className="w-3.5 h-3.5 text-emerald-400" />
          Sales Order → Purchase Order (Drop-Ship)
        </div>
        <div className="grid grid-cols-2 md:grid-cols-4 gap-2">
          <select
            value={soId}
            onChange={(e) => setSoId(e.target.value)}
            className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
          >
            <option value="">Select Sales Order...</option>
            {salesOrders.map((s) => (
              <option key={s.id} value={s.id}>
                {s.so_number} · {s.customer_name}
              </option>
            ))}
          </select>
          <select
            value={vendorId}
            onChange={(e) => setVendorId(e.target.value)}
            className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
          >
            <option value="">Select Vendor...</option>
            {vendors.map((v) => (
              <option key={v.id} value={v.id}>
                {v.name}
              </option>
            ))}
          </select>
          <input
            type="date"
            value={poDate}
            onChange={(e) => setPoDate(e.target.value)}
            className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
          />
          <input
            type="date"
            value={expectedDate}
            onChange={(e) => setExpectedDate(e.target.value)}
            className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
          />
        </div>
        <button
          type="submit"
          className="px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold text-white"
        >
          Generate Drop-Ship Purchase Order
        </button>
      </form>

      <form
        onSubmit={handleAddLot}
        className="grid grid-cols-2 md:grid-cols-5 gap-2 p-3 rounded-lg border border-slate-800 bg-slate-950/60"
      >
        <select
          value={itemId}
          onChange={(e) => setItemId(e.target.value)}
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        >
          {items.map((it) => (
            <option key={it.id} value={it.id}>
              {it.name}
            </option>
          ))}
        </select>
        <input
          value={lotCode}
          onChange={(e) => setLotCode(e.target.value)}
          placeholder="Lot / Serial #"
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        />
        <input
          value={bin}
          onChange={(e) => setBin(e.target.value)}
          placeholder="Warehouse Bin"
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        />
        <input
          type="number"
          value={qtyStr}
          onChange={(e) => setQtyStr(e.target.value)}
          placeholder="Qty"
          className="bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        />
        <button
          type="submit"
          className="px-3 py-1.5 rounded-lg bg-sky-600 hover:bg-sky-500 text-xs font-semibold text-white"
        >
          Add Lot / Bin
        </button>
        <input
          type="date"
          value={expDate}
          onChange={(e) => setExpDate(e.target.value)}
          placeholder="Expiration (optional)"
          className="col-span-2 bg-slate-950 border border-slate-800 rounded-lg px-2.5 py-1.5 text-xs text-slate-100"
        />
      </form>

      <div className="border border-slate-800 rounded-lg overflow-hidden">
        <table className="w-full text-xs">
          <thead className="bg-slate-950 text-slate-400 text-[11px] uppercase">
            <tr>
              <th className="py-2 px-3 text-left">Item</th>
              <th className="py-2 px-3 text-left">Lot / Serial</th>
              <th className="py-2 px-3 text-left">Bin</th>
              <th className="py-2 px-3 text-right">Qty</th>
              <th className="py-2 px-3 text-left">Expiration</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-800/70">
            {lots.map((l) => (
              <tr key={l.id}>
                <td className="py-1.5 px-3">{l.item_name}</td>
                <td className="py-1.5 px-3 font-mono text-sky-300">
                  {l.lot_or_serial}
                </td>
                <td className="py-1.5 px-3 font-mono">{l.warehouse_bin}</td>
                <td className="py-1.5 px-3 text-right font-mono">
                  {(l.quantity_hundredths / 100).toFixed(2)}
                </td>
                <td className="py-1.5 px-3 text-slate-400">
                  {l.expiration_date || "—"}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
};

export const PayrollTaxAndFxPanel: React.FC<{
  accounts: AccountWithBalance[];
  onRefreshLedger: () => Promise<void>;
  onStatus: (msg: string) => void;
}> = ({ accounts, onRefreshLedger, onStatus }) => {
  const [year, setYear] = useState(new Date().getFullYear());
  const [quarter, setQuarter] = useState(1);
  const [taxPreview, setTaxPreview] = useState<PayrollTaxFormsPreview | null>(
    null
  );
  const [report1099, setReport1099] = useState<Vendor1099Report | null>(null);
  const [fxPreview, setFxPreview] = useState<FxRevaluationPreview | null>(null);
  const [printTaxDoc, setPrintTaxDoc] = useState<PrintableDocPayload | null>(
    null
  );

  // Interactive FX Revaluation form state
  const [fxCurrency, setFxCurrency] = useState("EUR");
  const [fxDate, setFxDate] = useState(todayIsoDate);
  const [fxForeignAmountStr, setFxForeignAmountStr] = useState("1000.00");
  const [fxOriginalRateStr, setFxOriginalRateStr] = useState("1.0500");
  const [fxCurrentRateStr, setFxCurrentRateStr] = useState("1.0800");
  const [fxAccountId, setFxAccountId] = useState(
    accounts[0]?.account.id ?? ""
  );
  const [gainLossAccountId, setGainLossAccountId] = useState(
    accounts[accounts.length - 1]?.account.id ?? ""
  );
  const [fxMemo, setFxMemo] = useState("");

  useEffect(() => {
    if (!fxAccountId && accounts.length > 0) {
      setFxAccountId(accounts[0].account.id);
    }
    if (!gainLossAccountId && accounts.length > 0) {
      setGainLossAccountId(accounts[accounts.length - 1].account.id);
    }
  }, [accounts, fxAccountId, gainLossAccountId]);

  useEffect(() => {
    ledgerApi
      .getPayrollTaxFormsPreview(year, quarter)
      .then(setTaxPreview)
      .catch(() => {});
    ledgerApi
      .getVendor1099Report(year)
      .then(setReport1099)
      .catch(() => {});
  }, [year, quarter]);

  useEffect(() => {
    ledgerApi
      .getFxRevaluationPreview()
      .then((res) => {
        setFxPreview(res);
        if (res.rates.length > 0) {
          const nonBase =
            res.rates.find((r) => r.currency_code !== res.base_currency) ??
            res.rates[0];
          setFxCurrency(nonBase.currency_code);
          setFxCurrentRateStr((nonBase.rate_to_usd_micros / 1_000_000).toFixed(4));
        }
      })
      .catch(() => {});
  }, []);

  const handlePostFxRevaluation = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const foreignAmountCents = parseDollarsToCents(fxForeignAmountStr || "0");
      const origMicros = Math.round((Number(fxOriginalRateStr) || 0) * 1_000_000);
      const currMicros = Math.round((Number(fxCurrentRateStr) || 0) * 1_000_000);
      const res = await ledgerApi.postFxRevaluation({
        revaluation_date: fxDate,
        currency_code: fxCurrency,
        foreign_amount_cents: foreignAmountCents,
        original_rate_micros: origMicros,
        current_rate_micros: currMicros,
        fx_account_id: fxAccountId,
        gain_loss_account_id: gainLossAccountId,
        memo: fxMemo,
      });
      setFxMemo("");
      onStatus(
        `Posted FX Revaluation ${res.journal_entry.entry_number} (${res.gain_loss_cents >= 0 ? "Gain" : "Loss"} ${formatCents(Math.abs(res.gain_loss_cents))}).`
      );
      await onRefreshLedger();
    } catch (err) {
      onStatus(`Error: ${String(err)}`);
    }
  };

  return (
    <div className="space-y-4">
      <div className="p-3 rounded-lg border border-slate-800 bg-slate-950/60 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="text-xs font-bold text-slate-200 flex items-center gap-1.5">
            <FileSpreadsheet className="w-3.5 h-3.5 text-emerald-400" />
            Payroll &amp; Contractor Tax Forms (Form 941, W-2 &amp; 1099-NEC)
          </span>
          <div className="flex items-center gap-2">
            <input
              type="number"
              value={year}
              onChange={(e) => setYear(Number(e.target.value) || 2026)}
              className="w-20 bg-slate-950 border border-slate-800 rounded px-2 py-1 text-xs font-mono"
            />
            <select
              value={quarter}
              onChange={(e) => setQuarter(Number(e.target.value))}
              className="bg-slate-950 border border-slate-800 rounded px-2 py-1 text-xs"
            >
              <option value={1}>Q1</option>
              <option value={2}>Q2</option>
              <option value={3}>Q3</option>
              <option value={4}>Q4</option>
            </select>
            {taxPreview && (
              <button
                type="button"
                onClick={() =>
                  setPrintTaxDoc({
                    kind: "TAX_941",
                    year: taxPreview.year,
                    quarter: taxPreview.quarter,
                    paycheckCount: taxPreview.form_941.paycheck_count,
                    totalWagesCents: taxPreview.form_941.total_wages_cents,
                    fedTaxWithheldCents:
                      taxPreview.form_941.federal_income_tax_withheld_cents,
                    taxableSsWagesCents:
                      taxPreview.form_941.taxable_ss_wages_cents,
                    ssTaxCents: taxPreview.form_941.ss_tax_cents,
                    taxableMedicareWagesCents:
                      taxPreview.form_941.taxable_medicare_wages_cents,
                    medicareTaxCents: taxPreview.form_941.medicare_tax_cents,
                    totalTaxesCents:
                      taxPreview.form_941.total_taxes_before_adjustments_cents,
                  })
                }
                className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold text-white cursor-pointer"
              >
                <Printer className="w-3 h-3" /> Print Form 941
              </button>
            )}
          </div>
        </div>
        {taxPreview && (
          <div className="grid grid-cols-2 md:grid-cols-4 gap-2 text-xs">
            <div className="p-2 rounded bg-slate-900 border border-slate-800">
              <div className="text-[10px] text-slate-400">941 Wages</div>
              <div className="font-mono font-bold text-slate-100">
                {formatCents(taxPreview.form_941.total_wages_cents)}
              </div>
            </div>
            <div className="p-2 rounded bg-slate-900 border border-slate-800">
              <div className="text-[10px] text-slate-400">Fed Withheld</div>
              <div className="font-mono font-bold text-slate-100">
                {formatCents(
                  taxPreview.form_941.federal_income_tax_withheld_cents
                )}
              </div>
            </div>
            <div className="p-2 rounded bg-slate-900 border border-slate-800">
              <div className="text-[10px] text-slate-400">SS + Medicare</div>
              <div className="font-mono font-bold text-slate-100">
                {formatCents(
                  taxPreview.form_941.ss_tax_cents +
                    taxPreview.form_941.medicare_tax_cents
                )}
              </div>
            </div>
            <div className="p-2 rounded bg-slate-900 border border-slate-800">
              <div className="text-[10px] text-slate-400">941 Total Tax</div>
              <div className="font-mono font-bold text-emerald-400">
                {formatCents(
                  taxPreview.form_941.total_taxes_before_adjustments_cents
                )}
              </div>
            </div>
          </div>
        )}
        {taxPreview && taxPreview.w2_rows.length > 0 && (
          <table className="w-full text-xs border border-slate-800 rounded">
            <thead className="bg-slate-950 text-slate-400 text-[10px] uppercase">
              <tr>
                <th className="py-1.5 px-2 text-left">Employee (W-2)</th>
                <th className="py-1.5 px-2 text-right">Box 1 Wages</th>
                <th className="py-1.5 px-2 text-right">Box 2 Fed</th>
                <th className="py-1.5 px-2 text-right">Box 4 SS</th>
                <th className="py-1.5 px-2 text-right">Box 6 Med</th>
                <th className="py-1.5 px-2 text-right">Print</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/60">
              {taxPreview.w2_rows.map((w) => (
                <tr key={w.employee_id}>
                  <td className="py-1.5 px-2">{w.employee_name}</td>
                  <td className="py-1.5 px-2 text-right font-mono">
                    {formatCents(w.box1_wages_cents)}
                  </td>
                  <td className="py-1.5 px-2 text-right font-mono">
                    {formatCents(w.box2_fed_tax_cents)}
                  </td>
                  <td className="py-1.5 px-2 text-right font-mono">
                    {formatCents(w.box4_ss_tax_cents)}
                  </td>
                  <td className="py-1.5 px-2 text-right font-mono">
                    {formatCents(w.box6_medicare_tax_cents)}
                  </td>
                  <td className="py-1.5 px-2 text-right">
                    <button
                      type="button"
                      onClick={() =>
                        setPrintTaxDoc({
                          kind: "TAX_W2",
                          year,
                          employeeName: w.employee_name,
                          box1WagesCents: w.box1_wages_cents,
                          box2FedTaxCents: w.box2_fed_tax_cents,
                          box3SsWagesCents: w.box3_ss_wages_cents,
                          box4SsTaxCents: w.box4_ss_tax_cents,
                          box5MedicareWagesCents: w.box5_medicare_wages_cents,
                          box6MedicareTaxCents: w.box6_medicare_tax_cents,
                          box17StateTaxCents: w.box17_state_tax_cents,
                        })
                      }
                      className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px] cursor-pointer"
                    >
                      <Printer className="w-3 h-3" /> W-2
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}

        {report1099 && report1099.rows.length > 0 && (
          <table className="w-full text-xs border border-slate-800 rounded">
            <thead className="bg-slate-950 text-slate-400 text-[10px] uppercase">
              <tr>
                <th className="py-1.5 px-2 text-left">1099-NEC Contractor ({year})</th>
                <th className="py-1.5 px-2 text-left">TIN</th>
                <th className="py-1.5 px-2 text-right">Total Paid</th>
                <th className="py-1.5 px-2 text-right">Print</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/60">
              {report1099.rows.map((r) => (
                <tr key={r.vendor_id}>
                  <td className="py-1.5 px-2">
                    {r.vendor_name}
                    {r.meets_threshold && (
                      <span className="ml-1.5 px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-300 text-[9px] font-bold">
                        ≥ $600
                      </span>
                    )}
                  </td>
                  <td className="py-1.5 px-2 font-mono text-slate-400">
                    {r.tax_id || "Pending W-9"}
                  </td>
                  <td className="py-1.5 px-2 text-right font-mono">
                    {formatCents(r.total_1099_payments_cents)}
                  </td>
                  <td className="py-1.5 px-2 text-right">
                    <button
                      type="button"
                      onClick={() =>
                        setPrintTaxDoc({
                          kind: "TAX_1099",
                          taxYear: year,
                          vendorName: r.vendor_name,
                          vendorCompany: r.company_name,
                          vendorTin: r.tax_id,
                          nonemployeeCompCents: r.total_1099_payments_cents,
                        })
                      }
                      className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px] cursor-pointer"
                    >
                      <Printer className="w-3 h-3" /> 1099-NEC
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {fxPreview && (
        <div className="p-3 rounded-lg border border-slate-800 bg-slate-950/60 space-y-3">
          <div className="flex items-center justify-between">
            <span className="text-xs font-bold text-slate-200 flex items-center gap-1.5">
              <Globe2 className="w-3.5 h-3.5 text-sky-400" />
              Multi-Currency FX Revaluation &amp; Gain/Loss Posting (Base:{" "}
              {fxPreview.base_currency})
            </span>
            <span className="text-xs font-mono text-emerald-400">
              Total USD Eq: {formatCents(fxPreview.total_usd_equivalent_cents)}
            </span>
          </div>
          <table className="w-full text-xs border border-slate-800 rounded">
            <thead className="bg-slate-950 text-slate-400 text-[10px] uppercase">
              <tr>
                <th className="py-1.5 px-2 text-left">Currency</th>
                <th className="py-1.5 px-2 text-right">Rate to USD</th>
                <th className="py-1.5 px-2 text-right">Baseline Exposure</th>
                <th className="py-1.5 px-2 text-right">USD Equivalent</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/60">
              {fxPreview.rates.map((r) => (
                <tr key={r.currency_code}>
                  <td className="py-1.5 px-2">
                    {r.currency_code} · {r.currency_name}
                  </td>
                  <td className="py-1.5 px-2 text-right font-mono">
                    {(r.rate_to_usd_micros / 1_000_000).toFixed(4)}
                  </td>
                  <td className="py-1.5 px-2 text-right font-mono">
                    {formatCents(r.foreign_exposure_cents)}
                  </td>
                  <td className="py-1.5 px-2 text-right font-mono text-sky-300">
                    {formatCents(r.usd_equivalent_cents)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>

          <form
            onSubmit={handlePostFxRevaluation}
            className="grid grid-cols-2 md:grid-cols-4 gap-2 pt-2 border-t border-slate-800/80"
          >
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">
                Currency
              </label>
              <input
                value={fxCurrency}
                onChange={(e) => setFxCurrency(e.target.value.toUpperCase())}
                placeholder="EUR / CAD"
                className="w-full bg-slate-950 border border-slate-800 rounded px-2 py-1 text-xs font-mono text-slate-100"
              />
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">
                Revaluation Date
              </label>
              <input
                type="date"
                value={fxDate}
                onChange={(e) => setFxDate(e.target.value)}
                className="w-full bg-slate-950 border border-slate-800 rounded px-2 py-1 text-xs font-mono text-slate-100"
              />
            </div>
            <div>
              <label className="block text-[10px] text-slate-400 mb-0.5">
                Foreign Balance
              </label>
              <input
                value={fxForeignAmountStr}
                onChange={(e) => setFxForeignAmountStr(e.target.value)}
                placeholder="1000.00"
                className="w-full bg-slate-950 border border-slate-800 rounded px-2 py-1 text-xs font-mono text-slate-100"
              />
            </div>
            <div className="grid grid-cols-2 gap-1">
              <div>
                <label className="block text-[10px] text-slate-400 mb-0.5">
                  Orig Rate
                </label>
                <input
                  value={fxOriginalRateStr}
                  onChange={(e) => setFxOriginalRateStr(e.target.value)}
                  className="w-full bg-slate-950 border border-slate-800 rounded px-2 py-1 text-xs font-mono text-slate-100"
                />
              </div>
              <div>
                <label className="block text-[10px] text-slate-400 mb-0.5">
                  Curr Rate
                </label>
                <input
                  value={fxCurrentRateStr}
                  onChange={(e) => setFxCurrentRateStr(e.target.value)}
                  className="w-full bg-slate-950 border border-slate-800 rounded px-2 py-1 text-xs font-mono text-slate-100"
                />
              </div>
            </div>

            <select
              value={fxAccountId}
              onChange={(e) => setFxAccountId(e.target.value)}
              className="bg-slate-950 border border-slate-800 rounded px-2 py-1 text-xs text-slate-100"
            >
              {accounts.map((a) => (
                <option key={a.account.id} value={a.account.id}>
                  FX Acct: {a.account.code} · {a.account.name}
                </option>
              ))}
            </select>
            <select
              value={gainLossAccountId}
              onChange={(e) => setGainLossAccountId(e.target.value)}
              className="bg-slate-950 border border-slate-800 rounded px-2 py-1 text-xs text-slate-100"
            >
              {accounts.map((a) => (
                <option key={a.account.id} value={a.account.id}>
                  Gain/Loss: {a.account.code} · {a.account.name}
                </option>
              ))}
            </select>
            <input
              value={fxMemo}
              onChange={(e) => setFxMemo(e.target.value)}
              placeholder="Memo (optional)"
              className="bg-slate-950 border border-slate-800 rounded px-2 py-1 text-xs text-slate-100"
            />
            <button
              type="submit"
              className="px-3 py-1 rounded bg-sky-600 hover:bg-sky-500 text-xs font-semibold text-white cursor-pointer"
            >
              Post FX Revaluation JE
            </button>
          </form>
        </div>
      )}

      <PrintableDocumentModal
        doc={printTaxDoc}
        onClose={() => setPrintTaxDoc(null)}
      />
    </div>
  );
};
