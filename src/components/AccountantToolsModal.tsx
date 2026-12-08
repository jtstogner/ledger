import React, { useEffect, useState } from "react";
import {
  Car,
  CheckCircle2,
  FileSpreadsheet,
  KeyRound,
  Layers,
  Package,
  ShieldCheck,
  Users,
  X,
} from "lucide-react";
import {
  ClosingAndCopyPanel,
  LotsAndDropShipPanel,
  MileagePanel,
  PayrollTaxAndFxPanel,
} from "./EnterpriseParityPanels";
import {
  AccountWithBalance,
  AppUserProfile,
  DbIntegrityReport,
  JournalEntry,
  UnitOfMeasureSet,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

export type AccountantToolTab =
  | "RECLASSIFY"
  | "CLOSING_COPY"
  | "MILEAGE"
  | "LOTS_DROPSHIP"
  | "PAYROLL_FX"
  | "UOM"
  | "USERS"
  | "INTEGRITY";

interface Props {
  isOpen: boolean;
  onClose: () => void;
  initialTab?: AccountantToolTab;
  accounts: AccountWithBalance[];
  entries: JournalEntry[];
  onRefreshLedger: () => Promise<void>;
}

export const AccountantToolsModal: React.FC<Props> = ({
  isOpen,
  onClose,
  initialTab,
  accounts,
  entries,
  onRefreshLedger,
}) => {
  const [tab, setTab] = useState<AccountantToolTab>(initialTab ?? "RECLASSIFY");
  const [selectedLineIds, setSelectedLineIds] = useState<string[]>([]);
  const [targetAccountId, setTargetAccountId] = useState(
    accounts[0]?.account.id ?? ""
  );
  const [reason, setReason] = useState("Accountant reclassification");

  const [uoms, setUoms] = useState<UnitOfMeasureSet[]>([]);
  const [uomName, setUomName] = useState("");
  const [baseUnit, setBaseUnit] = useState("Each");
  const [relatedUnit, setRelatedUnit] = useState("Case");
  const [convFactor, setConvFactor] = useState("24");

  const [users, setUsers] = useState<AppUserProfile[]>([]);
  const [newUsername, setNewUsername] = useState("");
  const [newRole, setNewRole] = useState("BOOKKEEPER");

  const [integrity, setIntegrity] = useState<DbIntegrityReport | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    if (initialTab) {
      setTab(initialTab);
    }
    if (!targetAccountId && accounts.length > 0) {
      setTargetAccountId(accounts[0].account.id);
    }
    ledgerApi.listUomSets().then(setUoms);
    ledgerApi.listAppUsers().then(setUsers);
    ledgerApi.verifyDatabaseIntegrity().then(setIntegrity);
  }, [isOpen, initialTab, accounts]);

  if (!isOpen) return null;

  const recentLines = entries.slice(0, 25).flatMap((je) =>
    je.lines.map((l) => ({
      ...l,
      entry_number: je.entry_number,
      entry_date: je.entry_date,
    }))
  );

  const handleBatchReclassify = async () => {
    if (selectedLineIds.length === 0 || !targetAccountId) return;
    const count = await ledgerApi.batchReclassifyJournalLines({
      line_ids: selectedLineIds,
      new_account_id: targetAccountId,
      reason,
    });
    setSelectedLineIds([]);
    setStatusMsg(`Reclassified ${count} journal line(s).`);
    await onRefreshLedger();
  };

  const handleAddUom = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!uomName.trim()) return;
    await ledgerApi.createUomSet({
      name: uomName,
      base_unit: baseUnit,
      related_unit: relatedUnit,
      conversion_factor: Math.max(1, parseInt(convFactor, 10) || 1),
    });
    setUomName("");
    setUoms(await ledgerApi.listUomSets());
    setStatusMsg("Unit of Measure set saved.");
  };

  const handleAddUser = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newUsername.trim()) return;
    await ledgerApi.createAppUser(newUsername, newRole);
    setNewUsername("");
    setUsers(await ledgerApi.listAppUsers());
    setStatusMsg("User profile added.");
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-4xl rounded-2xl bg-slate-900 border border-slate-700 shadow-2xl overflow-hidden flex flex-col max-h-[90vh]">
        <div className="px-5 py-3.5 border-b border-slate-800 flex items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-1.5">
            {(
              [
                { id: "RECLASSIFY", label: "Batch Reclassify", icon: Layers },
                { id: "CLOSING_COPY", label: "Closing & Copy", icon: KeyRound },
                { id: "MILEAGE", label: "Mileage", icon: Car },
                { id: "LOTS_DROPSHIP", label: "Lots & Drop-Ship", icon: Package },
                { id: "PAYROLL_FX", label: "941 / W-2 & FX", icon: FileSpreadsheet },
                { id: "UOM", label: "Units of Measure", icon: Package },
                { id: "USERS", label: "User Profiles", icon: Users },
                {
                  id: "INTEGRITY",
                  label: "DB Integrity & Verify",
                  icon: ShieldCheck,
                },
              ] as const
            ).map((t) => {
              const Icon = t.icon;
              return (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => setTab(t.id)}
                  className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
                    tab === t.id
                      ? "bg-emerald-500 text-slate-950"
                      : "bg-slate-800 text-slate-300 hover:bg-slate-700"
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  {t.label}
                </button>
              );
            })}
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg text-slate-400 hover:text-slate-100 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 overflow-y-auto space-y-4 text-xs">
          {statusMsg && (
            <div className="px-4 py-2 rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-emerald-300">
              {statusMsg}
            </div>
          )}

          {tab === "RECLASSIFY" && (
            <div className="space-y-3">
              <div className="flex flex-wrap items-center gap-3 p-3 rounded-xl bg-slate-950 border border-slate-800">
                <select
                  value={targetAccountId}
                  onChange={(e) => setTargetAccountId(e.target.value)}
                  className="px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-slate-100"
                >
                  {accounts.map((a) => (
                    <option key={a.account.id} value={a.account.id}>
                      {a.account.code} · {a.account.name}
                    </option>
                  ))}
                </select>
                <input
                  type="text"
                  value={reason}
                  onChange={(e) => setReason(e.target.value)}
                  placeholder="Reclassification reason"
                  className="flex-1 px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-slate-100"
                />
                <button
                  type="button"
                  onClick={handleBatchReclassify}
                  disabled={selectedLineIds.length === 0}
                  className="px-4 py-1.5 rounded-lg bg-emerald-500 text-slate-950 font-bold disabled:opacity-40 cursor-pointer"
                >
                  Reclassify ({selectedLineIds.length})
                </button>
              </div>
              <div className="max-h-96 overflow-y-auto rounded-xl border border-slate-800">
                <table className="w-full">
                  <thead className="bg-slate-950 text-slate-400 sticky top-0">
                    <tr>
                      <th className="px-3 py-2 text-left">Sel</th>
                      <th className="px-3 py-2 text-left">Date / JE</th>
                      <th className="px-3 py-2 text-left">Current Account</th>
                      <th className="px-3 py-2 text-left">Description</th>
                      <th className="px-3 py-2 text-right">Debit</th>
                      <th className="px-3 py-2 text-right">Credit</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/70">
                    {recentLines.map((l) => (
                      <tr key={l.id}>
                        <td className="px-3 py-2">
                          <input
                            type="checkbox"
                            checked={selectedLineIds.includes(l.id)}
                            onChange={(e) =>
                              setSelectedLineIds((prev) =>
                                e.target.checked
                                  ? [...prev, l.id]
                                  : prev.filter((x) => x !== l.id)
                              )
                            }
                          />
                        </td>
                        <td className="px-3 py-2 font-mono text-slate-400">
                          {l.entry_date} · {l.entry_number}
                        </td>
                        <td className="px-3 py-2 text-emerald-300">
                          {l.account_code} {l.account_name}
                        </td>
                        <td className="px-3 py-2 text-slate-300">
                          {l.description || "—"}
                        </td>
                        <td className="px-3 py-2 text-right font-mono">
                          {l.debit_cents ? formatCents(l.debit_cents) : "—"}
                        </td>
                        <td className="px-3 py-2 text-right font-mono">
                          {l.credit_cents ? formatCents(l.credit_cents) : "—"}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          )}

          {tab === "UOM" && (
            <div className="space-y-3">
              <form
                onSubmit={handleAddUom}
                className="grid grid-cols-5 gap-2 p-3 rounded-xl bg-slate-950 border border-slate-800"
              >
                <input
                  type="text"
                  required
                  value={uomName}
                  onChange={(e) => setUomName(e.target.value)}
                  placeholder="Set Name (e.g. Case of 24)"
                  className="col-span-2 px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-slate-100"
                />
                <input
                  type="text"
                  value={baseUnit}
                  onChange={(e) => setBaseUnit(e.target.value)}
                  placeholder="Base (Each)"
                  className="px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-slate-100"
                />
                <input
                  type="number"
                  min="1"
                  value={convFactor}
                  onChange={(e) => setConvFactor(e.target.value)}
                  placeholder="Factor"
                  className="px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-slate-100"
                />
                <button
                  type="submit"
                  className="px-3 py-1.5 rounded-lg bg-emerald-500 text-slate-950 font-bold cursor-pointer"
                >
                  Add U/M
                </button>
              </form>
              <div className="divide-y divide-slate-800 rounded-xl border border-slate-800">
                {uoms.map((u) => (
                  <div
                    key={u.id}
                    className="px-4 py-2.5 flex items-center justify-between"
                  >
                    <span className="font-semibold text-slate-100">
                      {u.name}
                    </span>
                    <span className="font-mono text-emerald-300">
                      1 {u.related_unit} = {u.conversion_factor} {u.base_unit}
                    </span>
                  </div>
                ))}
                {uoms.length === 0 && (
                  <div className="p-6 text-center text-slate-500">
                    No Units of Measure defined yet.
                  </div>
                )}
              </div>
            </div>
          )}

          {tab === "USERS" && (
            <div className="space-y-3">
              <form
                onSubmit={handleAddUser}
                className="flex gap-2 p-3 rounded-xl bg-slate-950 border border-slate-800"
              >
                <input
                  type="text"
                  required
                  value={newUsername}
                  onChange={(e) => setNewUsername(e.target.value)}
                  placeholder="Username (e.g., jane_cpa)"
                  className="flex-1 px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-slate-100"
                />
                <select
                  value={newRole}
                  onChange={(e) => setNewRole(e.target.value)}
                  className="px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-slate-100"
                >
                  <option value="ADMIN">Admin</option>
                  <option value="BOOKKEEPER">Bookkeeper</option>
                  <option value="ACCOUNTANT">Accountant / CPA</option>
                  <option value="VIEW_ONLY">View Only</option>
                </select>
                <button
                  type="submit"
                  className="px-4 py-1.5 rounded-lg bg-emerald-500 text-slate-950 font-bold cursor-pointer"
                >
                  Add User
                </button>
              </form>
              <div className="divide-y divide-slate-800 rounded-xl border border-slate-800">
                {users.map((u) => (
                  <div
                    key={u.id}
                    className="px-4 py-2.5 flex items-center justify-between"
                  >
                    <span className="font-semibold text-slate-100">
                      {u.username}
                    </span>
                    <span className="px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300 font-mono">
                      {u.role}
                    </span>
                  </div>
                ))}
                {users.length === 0 && (
                  <div className="p-6 text-center text-slate-500">
                    No local user profiles configured yet.
                  </div>
                )}
              </div>
            </div>
          )}

          {tab === "CLOSING_COPY" && (
            <ClosingAndCopyPanel
              entries={entries}
              onRefreshLedger={onRefreshLedger}
              onStatus={setStatusMsg}
            />
          )}

          {tab === "MILEAGE" && <MileagePanel onStatus={setStatusMsg} />}

          {tab === "LOTS_DROPSHIP" && (
            <LotsAndDropShipPanel onStatus={setStatusMsg} />
          )}

          {tab === "PAYROLL_FX" && (
            <PayrollTaxAndFxPanel
              accounts={accounts}
              onRefreshLedger={onRefreshLedger}
              onStatus={setStatusMsg}
            />
          )}

          {tab === "INTEGRITY" && integrity && (
            <div className="p-5 rounded-xl bg-slate-950 border border-slate-800 space-y-3">
              <div className="flex items-center gap-2 text-emerald-400 font-bold text-sm">
                <CheckCircle2 className="w-5 h-5" />
                SQLite Integrity Check: {integrity.status.toUpperCase()}
              </div>
              <div className="grid grid-cols-3 gap-4 pt-2">
                <div>
                  <div className="text-slate-400">Accounts</div>
                  <div className="text-lg font-mono font-bold text-slate-100">
                    {integrity.account_count}
                  </div>
                </div>
                <div>
                  <div className="text-slate-400">Journal Entries</div>
                  <div className="text-lg font-mono font-bold text-slate-100">
                    {integrity.journal_entry_count}
                  </div>
                </div>
                <div>
                  <div className="text-slate-400">Last Verified</div>
                  <div className="text-xs font-mono text-slate-300">
                    {integrity.checked_at.slice(0, 19).replace("T", " ")}
                  </div>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};

