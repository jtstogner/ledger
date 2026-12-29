import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  ArrowRightLeft,
  ChevronLeft,
  ChevronRight,
  Edit3,
  Flame,
  PiggyBank,
  Plus,
  RefreshCw,
  Repeat,
  ShieldCheck,
  Sparkles,
  Trash2,
  TrendingUp,
  Wallet,
  X,
} from "lucide-react";
import {
  AccountWithBalance,
  BudgetEnvelopeSummary,
  EnvelopeBudgetMonthReport,
  FireSimulationInput,
  FireSimulationResult,
  SubscriptionAuditReport,
  formatCents,
  parseDollarsToCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

interface Props {
  accounts: AccountWithBalance[];
}

type SubTab = "ENVELOPES" | "SUBSCRIPTIONS" | "FIRE";

const ENVELOPE_COLORS = [
  "#10b981",
  "#38bdf8",
  "#8b5cf6",
  "#f59e0b",
  "#f43f5e",
  "#14b8a6",
  "#ec4899",
  "#6366f1",
];

function currentMonthYm(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}`;
}

function shiftMonthYm(ym: string, delta: number): string {
  const [yStr, mStr] = ym.split("-");
  const y = parseInt(yStr, 10) || new Date().getFullYear();
  const m = (parseInt(mStr, 10) || 1) - 1;
  const d = new Date(y, m + delta, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

function formatMonthLabel(ym: string): string {
  const [yStr, mStr] = ym.split("-");
  const d = new Date(parseInt(yStr, 10), (parseInt(mStr, 10) || 1) - 1, 1);
  return d.toLocaleDateString("en-US", { month: "long", year: "numeric" });
}

function formatCompactDollars(cents: number): string {
  const abs = Math.abs(cents) / 100;
  const sign = cents < 0 ? "-" : "";
  if (abs >= 1_000_000) return `${sign}$${(abs / 1_000_000).toFixed(2)}M`;
  if (abs >= 1_000) return `${sign}$${(abs / 1_000).toFixed(0)}k`;
  return `${sign}$${abs.toFixed(0)}`;
}

const CADENCE_BADGE: Record<string, string> = {
  WEEKLY: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  MONTHLY: "bg-violet-500/15 text-violet-300 border-violet-500/30",
  QUARTERLY: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  ANNUAL: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
};

export const PersonalEnvelopeFirePanel: React.FC<Props> = ({ accounts }) => {
  const [subTab, setSubTab] = useState<SubTab>("ENVELOPES");
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const expenseAccounts = useMemo(
    () =>
      accounts.filter(
        (a) => a.account.is_active && a.account.account_type === "Expense"
      ),
    [accounts]
  );

  // ── 1. Zero-Based Envelopes State ──────────────────────────────────────────
  const [monthYm, setMonthYm] = useState<string>(currentMonthYm);
  const [envReport, setEnvReport] = useState<EnvelopeBudgetMonthReport | null>(
    null
  );
  const [envLoading, setEnvLoading] = useState(false);
  const [assignedDrafts, setAssignedDrafts] = useState<Record<string, string>>(
    {}
  );

  // Create / Edit Envelope Modal
  const [envModalOpen, setEnvModalOpen] = useState(false);
  const [editingEnvId, setEditingEnvId] = useState<string | null>(null);
  const [envName, setEnvName] = useState("");
  const [envCatId, setEnvCatId] = useState("");
  const [envTargetStr, setEnvTargetStr] = useState("500.00");
  const [envRollover, setEnvRollover] = useState(true);
  const [envColor, setEnvColor] = useState(ENVELOPE_COLORS[0]);

  // Move Money Inline Bar
  const [moveFromId, setMoveFromId] = useState("");
  const [moveToId, setMoveToId] = useState("");
  const [moveAmountStr, setMoveAmountStr] = useState("");
  const [moving, setMoving] = useState(false);

  const loadEnvelopes = useCallback(async (ym: string) => {
    setEnvLoading(true);
    setError(null);
    try {
      const report = await ledgerApi.getEnvelopeBudgetMonth(ym);
      setEnvReport(report);
      const drafts: Record<string, string> = {};
      for (const env of report.envelopes) {
        drafts[env.id] = (env.assigned_cents / 100).toFixed(2);
      }
      setAssignedDrafts(drafts);
      if (report.envelopes.length >= 2) {
        setMoveFromId((prev) =>
          report.envelopes.some((e) => e.id === prev)
            ? prev
            : report.envelopes[0].id
        );
        setMoveToId((prev) =>
          report.envelopes.some((e) => e.id === prev)
            ? prev
            : report.envelopes[1].id
        );
      }
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setEnvLoading(false);
    }
  }, []);

  useEffect(() => {
    if (subTab === "ENVELOPES") {
      void loadEnvelopes(monthYm);
    }
  }, [subTab, monthYm, loadEnvelopes]);

  const openCreateEnvelope = () => {
    setEditingEnvId(null);
    setEnvName("");
    setEnvCatId(expenseAccounts[0]?.account.id ?? "");
    setEnvTargetStr("500.00");
    setEnvRollover(true);
    setEnvColor(
      ENVELOPE_COLORS[
        (envReport?.envelopes.length ?? 0) % ENVELOPE_COLORS.length
      ]
    );
    setEnvModalOpen(true);
  };

  const openEditEnvelope = (env: BudgetEnvelopeSummary) => {
    setEditingEnvId(env.id);
    setEnvName(env.name);
    setEnvCatId(env.category_account_id ?? "");
    setEnvTargetStr((env.monthly_target_cents / 100).toFixed(2));
    setEnvRollover(env.rollover_enabled);
    setEnvColor(env.color || ENVELOPE_COLORS[0]);
    setEnvModalOpen(true);
  };

  const handleSaveEnvelope = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!envName.trim()) {
      setError("Envelope name is required.");
      return;
    }
    setError(null);
    setNotice(null);
    try {
      await ledgerApi.upsertBudgetEnvelope({
        id: editingEnvId,
        name: envName.trim(),
        category_account_id: envCatId || null,
        monthly_target_cents: Math.max(0, parseDollarsToCents(envTargetStr)),
        rollover_enabled: envRollover,
        color: envColor,
        sort_order: editingEnvId
          ? undefined
          : (envReport?.envelopes.length ?? 0) + 1,
      });
      setEnvModalOpen(false);
      setNotice(
        editingEnvId
          ? `Updated envelope "${envName.trim()}".`
          : `Created envelope "${envName.trim()}".`
      );
      await loadEnvelopes(monthYm);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleDeleteEnvelope = async (env: BudgetEnvelopeSummary) => {
    setError(null);
    setNotice(null);
    try {
      await ledgerApi.deleteBudgetEnvelope(env.id);
      setNotice(`Deleted envelope "${env.name}".`);
      await loadEnvelopes(monthYm);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCommitAssigned = async (env: BudgetEnvelopeSummary) => {
    const raw = assignedDrafts[env.id] ?? "";
    const cents = Math.max(0, parseDollarsToCents(raw));
    if (cents === env.assigned_cents) {
      // normalize formatting
      setAssignedDrafts((prev) => ({
        ...prev,
        [env.id]: (env.assigned_cents / 100).toFixed(2),
      }));
      return;
    }
    setError(null);
    try {
      const updated = await ledgerApi.assignEnvelopeFunds(
        env.id,
        monthYm,
        cents
      );
      setEnvReport(updated);
      const drafts: Record<string, string> = {};
      for (const item of updated.envelopes) {
        drafts[item.id] = (item.assigned_cents / 100).toFixed(2);
      }
      setAssignedDrafts(drafts);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
      setAssignedDrafts((prev) => ({
        ...prev,
        [env.id]: (env.assigned_cents / 100).toFixed(2),
      }));
    }
  };

  const handleMoveFunds = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    const cents = parseDollarsToCents(moveAmountStr);
    if (!moveFromId || !moveToId || moveFromId === moveToId) {
      setError("Choose two different envelopes to move money between.");
      return;
    }
    if (cents <= 0) {
      setError("Enter a move amount greater than $0.00.");
      return;
    }
    setMoving(true);
    try {
      const updated = await ledgerApi.moveEnvelopeFunds(
        moveFromId,
        moveToId,
        monthYm,
        cents
      );
      setEnvReport(updated);
      const drafts: Record<string, string> = {};
      for (const item of updated.envelopes) {
        drafts[item.id] = (item.assigned_cents / 100).toFixed(2);
      }
      setAssignedDrafts(drafts);
      setMoveAmountStr("");
      const fromName =
        updated.envelopes.find((x) => x.id === moveFromId)?.name ?? "source";
      const toName =
        updated.envelopes.find((x) => x.id === moveToId)?.name ?? "destination";
      setNotice(
        `Moved ${formatCents(cents)} from "${fromName}" to "${toName}".`
      );
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setMoving(false);
    }
  };

  // ── 2. Subscriptions & Price-Hike Alerts State ─────────────────────────────
  const [lookbackDays, setLookbackDays] = useState<90 | 180 | 365>(180);
  const [subReport, setSubReport] = useState<SubscriptionAuditReport | null>(
    null
  );
  const [subLoading, setSubLoading] = useState(false);

  const loadSubscriptions = useCallback(async (days: number) => {
    setSubLoading(true);
    setError(null);
    try {
      const report = await ledgerApi.detectRecurringSubscriptions(days);
      setSubReport(report);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSubLoading(false);
    }
  }, []);

  useEffect(() => {
    if (subTab === "SUBSCRIPTIONS") {
      void loadSubscriptions(lookbackDays);
    }
  }, [subTab, lookbackDays, loadSubscriptions]);

  // ── 3. Retirement / FIRE Simulator State ───────────────────────────────────
  const [fireInputs, setFireInputs] = useState({
    current_age: "32",
    target_retirement_age: "55",
    current_portfolio: "185000",
    annual_contribution: "36000",
    annual_expenses: "60000",
    expected_annual_return_pct: "7.5",
    inflation_rate_pct: "2.5",
    safe_withdrawal_rate_pct: "4.0",
  });
  const [fireResult, setFireResult] = useState<FireSimulationResult | null>(
    null
  );
  const [fireLoading, setFireLoading] = useState(false);
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);

  useEffect(() => {
    if (subTab !== "FIRE") return;
    let cancelled = false;
    const timer = window.setTimeout(async () => {
      const currentAge = Math.max(
        18,
        Math.min(100, parseInt(fireInputs.current_age, 10) || 30)
      );
      const targetAge = Math.max(
        currentAge,
        Math.min(110, parseInt(fireInputs.target_retirement_age, 10) || 65)
      );
      const payload: FireSimulationInput = {
        current_age: currentAge,
        target_retirement_age: targetAge,
        current_portfolio_cents: Math.max(
          0,
          parseDollarsToCents(fireInputs.current_portfolio)
        ),
        annual_contribution_cents: Math.max(
          0,
          parseDollarsToCents(fireInputs.annual_contribution)
        ),
        annual_expenses_cents: Math.max(
          100,
          parseDollarsToCents(fireInputs.annual_expenses)
        ),
        expected_annual_return_pct:
          parseFloat(fireInputs.expected_annual_return_pct) || 0,
        inflation_rate_pct: parseFloat(fireInputs.inflation_rate_pct) || 0,
        safe_withdrawal_rate_pct: Math.max(
          0.5,
          Math.min(25, parseFloat(fireInputs.safe_withdrawal_rate_pct) || 4)
        ),
      };
      setFireLoading(true);
      setError(null);
      try {
        const res = await ledgerApi.simulateFireProjection(payload);
        if (!cancelled) {
          setFireResult(res);
          setHoverIdx(null);
        }
      } catch (err: unknown) {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
        }
      } finally {
        if (!cancelled) setFireLoading(false);
      }
    }, 180);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [subTab, fireInputs]);

  // SVG Chart Geometry
  const chartMeta = useMemo(() => {
    const rows = fireResult?.projections ?? [];
    if (rows.length === 0) return null;
    const width = 760;
    const height = 280;
    const padL = 68;
    const padR = 24;
    const padT = 22;
    const padB = 38;
    const plotW = width - padL - padR;
    const plotH = height - padT - padB;
    const maxY = Math.max(
      fireResult?.fire_number_cents ?? 0,
      ...rows.map((r) => Math.max(r.ending_balance_cents, r.fire_target_cents)),
      100
    );
    const niceMaxY = maxY * 1.12;
    const xAt = (i: number) =>
      rows.length === 1 ? padL + plotW / 2 : padL + (i / (rows.length - 1)) * plotW;
    const yAt = (cents: number) =>
      padT + plotH - Math.max(0, cents / niceMaxY) * plotH;

    const balanceLine = rows
      .map((r, i) => `${xAt(i).toFixed(1)},${yAt(r.ending_balance_cents).toFixed(1)}`)
      .join(" ");
    const balanceArea = `M ${xAt(0).toFixed(1)},${(padT + plotH).toFixed(1)} ${rows
      .map((r, i) => `L ${xAt(i).toFixed(1)},${yAt(r.ending_balance_cents).toFixed(1)}`)
      .join(" ")} L ${xAt(rows.length - 1).toFixed(1)},${(padT + plotH).toFixed(1)} Z`;
    const targetY = yAt(fireResult?.fire_number_cents ?? 0);

    const yTicks = [0, 0.25, 0.5, 0.75, 1].map((t) => ({
      value: Math.round(niceMaxY * t),
      y: padT + plotH - t * plotH,
    }));

    const xStep = Math.max(1, Math.ceil(rows.length / 8));
    const xTicks = rows
      .map((r, i) => ({ age: r.age, x: xAt(i), i }))
      .filter((_, idx) => idx % xStep === 0 || idx === rows.length - 1);

    return {
      rows,
      width,
      height,
      padL,
      padR,
      padT,
      padB,
      plotW,
      plotH,
      xAt,
      yAt,
      balanceLine,
      balanceArea,
      targetY,
      yTicks,
      xTicks,
    };
  }, [fireResult]);

  const handleSvgMouseMove = (e: React.MouseEvent<SVGSVGElement>) => {
    if (!chartMeta || !svgRef.current) return;
    const rect = svgRef.current.getBoundingClientRect();
    const relX = ((e.clientX - rect.left) / rect.width) * chartMeta.width;
    const clamped = Math.max(
      chartMeta.padL,
      Math.min(chartMeta.padL + chartMeta.plotW, relX)
    );
    const ratio = (clamped - chartMeta.padL) / chartMeta.plotW;
    const idx = Math.round(ratio * (chartMeta.rows.length - 1));
    setHoverIdx(Math.max(0, Math.min(chartMeta.rows.length - 1, idx)));
  };

  const hoveredRow =
    chartMeta && hoverIdx !== null ? chartMeta.rows[hoverIdx] : null;

  return (
    <div className="space-y-5">
      {/* Sub-Navigation Header */}
      <div className="rounded-2xl border border-slate-800 bg-slate-900/75 p-4 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-sm font-bold text-white flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-emerald-400" />
            Envelopes, Subscriptions &amp; FIRE Planning
          </h2>
          <p className="text-[11px] text-slate-400 mt-0.5">
            Zero-based monthly envelopes, recurring price-hike audits &amp; long-term financial independence modeling
          </p>
        </div>

        <div className="inline-flex p-1 rounded-xl bg-slate-950 border border-slate-800 text-xs font-semibold">
          {(
            [
              { id: "ENVELOPES", label: "Zero-Based Envelopes", icon: PiggyBank },
              {
                id: "SUBSCRIPTIONS",
                label: "Subscriptions & Alerts",
                icon: Repeat,
              },
              { id: "FIRE", label: "FIRE Simulator", icon: Flame },
            ] as const
          ).map((tab) => {
            const Icon = tab.icon;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => {
                  setSubTab(tab.id);
                  setError(null);
                  setNotice(null);
                }}
                className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg cursor-pointer transition ${
                  subTab === tab.id
                    ? "bg-emerald-500 text-slate-950 font-bold"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                <Icon className="w-3.5 h-3.5" />
                {tab.label}
              </button>
            );
          })}
        </div>
      </div>

      {error && (
        <div className="px-4 py-2.5 rounded-xl bg-rose-500/15 border border-rose-500/35 text-xs text-rose-300 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <AlertTriangle className="w-4 h-4 shrink-0" />
            <span>{error}</span>
          </div>
          <button
            type="button"
            onClick={() => setError(null)}
            className="text-rose-200 hover:text-white cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {notice && (
        <div className="px-4 py-2.5 rounded-xl bg-emerald-500/15 border border-emerald-500/35 text-xs text-emerald-300 flex items-center justify-between gap-2">
          <span>{notice}</span>
          <button
            type="button"
            onClick={() => setNotice(null)}
            className="text-emerald-200 hover:text-white cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {/* ════════════════════════════════════════════════════════════════════
          SUB-TAB 1: ZERO-BASED ENVELOPES (YNAB-STYLE)
         ════════════════════════════════════════════════════════════════════ */}
      {subTab === "ENVELOPES" && (
        <div className="space-y-4">
          {/* Toolbar: Month picker + Create button */}
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setMonthYm((m) => shiftMonthYm(m, -1))}
                className="p-2 rounded-lg bg-slate-900 border border-slate-800 hover:bg-slate-800 text-slate-300 cursor-pointer"
                title="Previous month"
              >
                <ChevronLeft className="w-4 h-4" />
              </button>
              <input
                type="month"
                value={monthYm}
                onChange={(e) => {
                  if (e.target.value) setMonthYm(e.target.value);
                }}
                className="px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono text-white"
              />
              <span className="text-xs font-semibold text-slate-300 hidden sm:inline">
                {formatMonthLabel(monthYm)}
              </span>
              <button
                type="button"
                onClick={() => setMonthYm((m) => shiftMonthYm(m, 1))}
                className="p-2 rounded-lg bg-slate-900 border border-slate-800 hover:bg-slate-800 text-slate-300 cursor-pointer"
                title="Next month"
              >
                <ChevronRight className="w-4 h-4" />
              </button>
              <button
                type="button"
                onClick={() => void loadEnvelopes(monthYm)}
                className="p-2 rounded-lg bg-slate-900 border border-slate-800 hover:bg-slate-800 text-slate-400 hover:text-white cursor-pointer"
                title="Refresh envelopes"
              >
                <RefreshCw
                  className={`w-3.5 h-3.5 ${envLoading ? "animate-spin" : ""}`}
                />
              </button>
            </div>

            <button
              type="button"
              onClick={openCreateEnvelope}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" />
              New Envelope
            </button>
          </div>

          {/* Summary KPI Row */}
          {(() => {
            const rta = envReport?.ready_to_assign_cents ?? 0;
            const rtaPositive = rta >= 0;
            return (
              <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
                <div className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800">
                  <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                    Inflow
                  </div>
                  <div className="text-lg font-mono font-bold text-slate-100 mt-1">
                    {formatCents(envReport?.inflow_cents ?? 0)}
                  </div>
                </div>
                <div className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800">
                  <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                    Assigned
                  </div>
                  <div className="text-lg font-mono font-bold text-sky-300 mt-1">
                    {formatCents(envReport?.total_assigned_cents ?? 0)}
                  </div>
                </div>
                <div className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800">
                  <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                    Spent
                  </div>
                  <div className="text-lg font-mono font-bold text-amber-300 mt-1">
                    {formatCents(envReport?.total_spent_cents ?? 0)}
                  </div>
                </div>
                <div className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800">
                  <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                    Rollover
                  </div>
                  <div className="text-lg font-mono font-bold text-violet-300 mt-1">
                    {formatCents(envReport?.total_rollover_cents ?? 0)}
                  </div>
                </div>
                <div
                  className={`col-span-2 md:col-span-1 p-3.5 rounded-xl border ${
                    rtaPositive
                      ? "bg-emerald-500/12 border-emerald-500/40"
                      : "bg-rose-500/12 border-rose-500/40"
                  }`}
                >
                  <div
                    className={`text-[10px] font-bold uppercase tracking-wider flex items-center gap-1 ${
                      rtaPositive ? "text-emerald-300" : "text-rose-300"
                    }`}
                  >
                    <Wallet className="w-3 h-3" />
                    {rtaPositive ? "Ready to Assign" : "Over-Assigned"}
                  </div>
                  <div
                    className={`text-lg font-mono font-extrabold mt-1 ${
                      rtaPositive ? "text-emerald-400" : "text-rose-400"
                    }`}
                  >
                    {formatCents(rta)}
                  </div>
                </div>
              </div>
            );
          })()}

          {/* Compact Move Money Bar */}
          {envReport && envReport.envelopes.length >= 2 && (
            <form
              onSubmit={handleMoveFunds}
              className="p-3 rounded-xl bg-slate-900/80 border border-slate-800 flex flex-wrap items-center gap-2.5 text-xs"
            >
              <span className="inline-flex items-center gap-1.5 font-bold text-slate-200 px-1">
                <ArrowRightLeft className="w-3.5 h-3.5 text-sky-400" />
                Move Money
              </span>
              <select
                value={moveFromId}
                onChange={(e) => setMoveFromId(e.target.value)}
                className="px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-100"
              >
                {envReport.envelopes.map((env) => (
                  <option key={env.id} value={env.id}>
                    From: {env.name} ({formatCents(env.available_cents)})
                  </option>
                ))}
              </select>
              <span className="text-slate-500">→</span>
              <select
                value={moveToId}
                onChange={(e) => setMoveToId(e.target.value)}
                className="px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-100"
              >
                {envReport.envelopes.map((env) => (
                  <option key={env.id} value={env.id}>
                    To: {env.name} ({formatCents(env.available_cents)})
                  </option>
                ))}
              </select>
              <input
                type="number"
                step="0.01"
                min="0.01"
                value={moveAmountStr}
                onChange={(e) => setMoveAmountStr(e.target.value)}
                placeholder="Amount ($)"
                className="w-28 px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-emerald-300"
              />
              <button
                type="submit"
                disabled={moving}
                className="px-3.5 py-1.5 rounded-lg bg-sky-500 hover:bg-sky-400 disabled:opacity-50 text-slate-950 font-bold cursor-pointer"
              >
                {moving ? "Moving..." : "Move"}
              </button>
            </form>
          )}

          {/* Envelopes Table */}
          <div className="rounded-2xl border border-slate-800 bg-slate-900/60 overflow-hidden">
            <table className="w-full text-xs text-left">
              <thead className="bg-slate-950/80 border-b border-slate-800 text-[10px] uppercase tracking-wider text-slate-400">
                <tr>
                  <th className="px-4 py-2.5">Envelope / Category</th>
                  <th className="px-3 py-2.5 text-right">Target</th>
                  <th className="px-3 py-2.5 text-right">Rollover</th>
                  <th className="px-3 py-2.5 text-right w-36">Assigned ($)</th>
                  <th className="px-4 py-2.5 w-56">Activity / Spent</th>
                  <th className="px-4 py-2.5 text-right">Available</th>
                  <th className="px-3 py-2.5 text-right w-20">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {(envReport?.envelopes ?? []).length === 0 ? (
                  <tr>
                    <td
                      colSpan={7}
                      className="py-10 text-center text-slate-500"
                    >
                      {envLoading
                        ? "Loading envelopes..."
                        : 'No budget envelopes yet. Click "New Envelope" to give every dollar a job.'}
                    </td>
                  </tr>
                ) : (
                  (envReport?.envelopes ?? []).map((env) => {
                    const funded = env.rollover_cents + env.assigned_cents;
                    const spentPct =
                      funded > 0
                        ? Math.round((env.spent_cents / funded) * 100)
                        : env.spent_cents > 0
                        ? 100
                        : 0;
                    const barWidth = Math.min(100, Math.max(0, spentPct));
                    const barColor =
                      env.available_cents < 0 || spentPct > 100
                        ? "bg-rose-500"
                        : spentPct >= 80
                        ? "bg-amber-400"
                        : "bg-emerald-500";
                    const availClass =
                      env.available_cents > 0
                        ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                        : env.available_cents < 0
                        ? "bg-rose-500/15 text-rose-300 border-rose-500/30"
                        : "bg-slate-800 text-slate-400 border-slate-700";

                    return (
                      <tr key={env.id} className="hover:bg-slate-800/35">
                        <td className="px-4 py-3">
                          <div className="flex items-center gap-2.5">
                            <span
                              className="w-2.5 h-2.5 rounded-full shrink-0"
                              style={{ backgroundColor: env.color || "#10b981" }}
                            />
                            <div className="min-w-0">
                              <div className="flex items-center gap-2">
                                <span className="font-semibold text-white truncate">
                                  {env.name}
                                </span>
                                {env.rollover_enabled && (
                                  <span className="px-1.5 py-0.2 rounded text-[9px] font-mono uppercase bg-violet-500/15 text-violet-300 border border-violet-500/30">
                                    Rollover
                                  </span>
                                )}
                              </div>
                              <div className="text-[10px] text-slate-400 truncate">
                                {env.category_account_name || "Unmapped category"}
                              </div>
                            </div>
                          </div>
                        </td>
                        <td className="px-3 py-3 text-right font-mono text-slate-400">
                          {formatCents(env.monthly_target_cents)}
                        </td>
                        <td className="px-3 py-3 text-right font-mono text-violet-300">
                          {formatCents(env.rollover_cents)}
                        </td>
                        <td className="px-3 py-3 text-right">
                          <input
                            type="number"
                            step="0.01"
                            value={
                              assignedDrafts[env.id] ??
                              (env.assigned_cents / 100).toFixed(2)
                            }
                            onChange={(e) =>
                              setAssignedDrafts((prev) => ({
                                ...prev,
                                [env.id]: e.target.value,
                              }))
                            }
                            onBlur={() => void handleCommitAssigned(env)}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") {
                                (e.currentTarget as HTMLInputElement).blur();
                              }
                            }}
                            className="w-28 px-2 py-1 rounded-lg bg-slate-950 border border-slate-700 focus:border-emerald-500 focus:outline-none text-right font-mono text-sky-300"
                          />
                        </td>
                        <td className="px-4 py-3">
                          <div className="flex items-center justify-between text-[11px] font-mono mb-1">
                            <span className="text-slate-300">
                              {formatCents(env.spent_cents)}
                            </span>
                            <span className="text-slate-500">{spentPct}%</span>
                          </div>
                          <div className="h-1.5 rounded-full bg-slate-950 border border-slate-800 overflow-hidden">
                            <div
                              className={`h-full rounded-full transition-all ${barColor}`}
                              style={{ width: `${barWidth}%` }}
                            />
                          </div>
                        </td>
                        <td className="px-4 py-3 text-right">
                          <span
                            className={`inline-block px-2.5 py-0.5 rounded-full border font-mono font-bold text-[11px] ${availClass}`}
                          >
                            {formatCents(env.available_cents)}
                          </span>
                        </td>
                        <td className="px-3 py-3 text-right whitespace-nowrap">
                          <button
                            type="button"
                            onClick={() => openEditEnvelope(env)}
                            className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 cursor-pointer"
                            title="Edit envelope"
                          >
                            <Edit3 className="w-3.5 h-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleDeleteEnvelope(env)}
                            className="p-1.5 rounded-lg text-slate-400 hover:text-rose-400 hover:bg-rose-500/15 cursor-pointer"
                            title="Delete envelope"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>

          {/* Create / Edit Envelope Modal */}
          {envModalOpen && (
            <div
              className="fixed inset-0 z-50 bg-slate-950/75 backdrop-blur-xs flex items-center justify-center p-4"
              onClick={() => setEnvModalOpen(false)}
            >
              <form
                onSubmit={handleSaveEnvelope}
                onClick={(e) => e.stopPropagation()}
                className="w-full max-w-md rounded-2xl border border-slate-700 bg-slate-900 shadow-2xl p-5 space-y-4 text-xs"
              >
                <div className="flex items-center justify-between">
                  <h3 className="text-sm font-bold text-white">
                    {editingEnvId ? "Edit Budget Envelope" : "New Budget Envelope"}
                  </h3>
                  <button
                    type="button"
                    onClick={() => setEnvModalOpen(false)}
                    className="text-slate-400 hover:text-white cursor-pointer"
                  >
                    <X className="w-4 h-4" />
                  </button>
                </div>

                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Envelope Name
                  </label>
                  <input
                    autoFocus
                    required
                    value={envName}
                    onChange={(e) => setEnvName(e.target.value)}
                    placeholder="e.g. Groceries, Dining Out, Travel..."
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-white"
                  />
                </div>

                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Mapped Expense Account
                  </label>
                  <select
                    value={envCatId}
                    onChange={(e) => setEnvCatId(e.target.value)}
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-white"
                  >
                    <option value="">— Unmapped —</option>
                    {expenseAccounts.map((a) => (
                      <option key={a.account.id} value={a.account.id}>
                        {a.account.code} · {a.account.name}
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label className="block text-[11px] text-slate-400 mb-1">
                    Monthly Target ($)
                  </label>
                  <input
                    type="number"
                    step="0.01"
                    min="0"
                    value={envTargetStr}
                    onChange={(e) => setEnvTargetStr(e.target.value)}
                    className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 font-mono text-emerald-300"
                  />
                </div>

                <label className="flex items-center gap-2.5 cursor-pointer select-none">
                  <input
                    type="checkbox"
                    checked={envRollover}
                    onChange={(e) => setEnvRollover(e.target.checked)}
                    className="rounded border-slate-600 bg-slate-950 text-emerald-500"
                  />
                  <span className="text-slate-200">
                    Roll over unspent balance into next month
                  </span>
                </label>

                <div>
                  <label className="block text-[11px] text-slate-400 mb-1.5">
                    Color Accent
                  </label>
                  <div className="flex items-center gap-2">
                    {ENVELOPE_COLORS.map((c) => (
                      <button
                        key={c}
                        type="button"
                        onClick={() => setEnvColor(c)}
                        className={`w-6 h-6 rounded-full cursor-pointer transition ${
                          envColor === c
                            ? "ring-2 ring-white ring-offset-2 ring-offset-slate-900 scale-110"
                            : "opacity-75 hover:opacity-100"
                        }`}
                        style={{ backgroundColor: c }}
                      />
                    ))}
                  </div>
                </div>

                <div className="flex items-center justify-end gap-2 pt-2">
                  <button
                    type="button"
                    onClick={() => setEnvModalOpen(false)}
                    className="px-3.5 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold cursor-pointer"
                  >
                    Cancel
                  </button>
                  <button
                    type="submit"
                    className="px-4 py-2 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer"
                  >
                    {editingEnvId ? "Save Changes" : "Create Envelope"}
                  </button>
                </div>
              </form>
            </div>
          )}
        </div>
      )}

      {/* ════════════════════════════════════════════════════════════════════
          SUB-TAB 2: SUBSCRIPTIONS & PRICE-HIKE ALERTS
         ════════════════════════════════════════════════════════════════════ */}
      {subTab === "SUBSCRIPTIONS" && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <span className="text-xs font-semibold text-slate-400">
                Lookback window:
              </span>
              {([90, 180, 365] as const).map((days) => (
                <button
                  key={days}
                  type="button"
                  onClick={() => setLookbackDays(days)}
                  className={`px-3 py-1.5 rounded-lg text-xs font-mono font-semibold cursor-pointer transition ${
                    lookbackDays === days
                      ? "bg-emerald-500 text-slate-950"
                      : "bg-slate-900 text-slate-400 border border-slate-800 hover:text-white"
                  }`}
                >
                  {days}d
                </button>
              ))}
              {subReport?.cutoff_date && (
                <span className="text-[11px] font-mono text-slate-500 ml-1">
                  Since {subReport.cutoff_date}
                </span>
              )}
            </div>
            <button
              type="button"
              onClick={() => void loadSubscriptions(lookbackDays)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-xs font-semibold text-slate-200 cursor-pointer"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${subLoading ? "animate-spin" : ""}`}
              />
              Re-Scan Transactions
            </button>
          </div>

          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
            <div className="p-4 rounded-xl bg-slate-900/75 border border-slate-800">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                Active Subscriptions
              </div>
              <div className="text-2xl font-mono font-bold text-white mt-1">
                {subReport?.total_subscriptions ?? 0}
              </div>
            </div>
            <div className="p-4 rounded-xl bg-slate-900/75 border border-slate-800">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                Monthly Equivalent
              </div>
              <div className="text-2xl font-mono font-bold text-sky-300 mt-1">
                {formatCents(subReport?.total_monthly_equivalent_cents ?? 0)}
              </div>
            </div>
            <div className="p-4 rounded-xl bg-slate-900/75 border border-slate-800">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                Annual Total
              </div>
              <div className="text-2xl font-mono font-bold text-violet-300 mt-1">
                {formatCents(subReport?.total_annual_cost_cents ?? 0)}
              </div>
            </div>
            <div
              className={`p-4 rounded-xl border ${
                (subReport?.price_hike_count ?? 0) > 0
                  ? "bg-rose-500/12 border-rose-500/40"
                  : "bg-slate-900/75 border-slate-800"
              }`}
            >
              <div className="text-[10px] font-semibold uppercase tracking-wider text-rose-300 flex items-center gap-1">
                <AlertTriangle className="w-3 h-3" />
                Price Hike Alerts
              </div>
              <div className="text-2xl font-mono font-bold text-rose-400 mt-1">
                {subReport?.price_hike_count ?? 0}
              </div>
              <div className="text-[11px] font-mono text-rose-300/90 mt-0.5">
                +{formatCents(subReport?.total_extra_annual_cost_cents ?? 0)}/yr extra
              </div>
            </div>
          </div>

          <div className="rounded-2xl border border-slate-800 bg-slate-900/60 overflow-hidden">
            <table className="w-full text-xs text-left">
              <thead className="bg-slate-950/80 border-b border-slate-800 text-[10px] uppercase tracking-wider text-slate-400">
                <tr>
                  <th className="px-4 py-2.5">Merchant</th>
                  <th className="px-3 py-2.5">Cadence</th>
                  <th className="px-3 py-2.5 text-center">Charges</th>
                  <th className="px-3 py-2.5 text-right">Prev → Latest</th>
                  <th className="px-3 py-2.5 text-right">Monthly / Annual</th>
                  <th className="px-3 py-2.5">Next Expected</th>
                  <th className="px-4 py-2.5 text-right">Price Status</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {(subReport?.subscriptions ?? []).length === 0 ? (
                  <tr>
                    <td
                      colSpan={7}
                      className="py-10 text-center text-slate-500"
                    >
                      {subLoading
                        ? "Scanning recurring charges..."
                        : `No recurring subscriptions detected in the past ${lookbackDays} days.`}
                    </td>
                  </tr>
                ) : (
                  (subReport?.subscriptions ?? []).map((sub) => {
                    const badgeClass =
                      CADENCE_BADGE[sub.cadence] ??
                      "bg-slate-800 text-slate-300 border-slate-700";
                    return (
                      <tr
                        key={`${sub.merchant_key}-${sub.source_kind}`}
                        className="hover:bg-slate-800/35"
                      >
                        <td className="px-4 py-3">
                          <div className="font-semibold text-white">
                            {sub.merchant_name}
                          </div>
                          <div className="text-[10px] font-mono text-slate-500">
                            {sub.source_kind} · avg {Math.round(sub.avg_interval_days)}d
                          </div>
                        </td>
                        <td className="px-3 py-3">
                          <span
                            className={`px-2 py-0.5 rounded border text-[10px] font-mono font-semibold ${badgeClass}`}
                          >
                            {sub.cadence}
                          </span>
                        </td>
                        <td className="px-3 py-3 text-center font-mono text-slate-300">
                          {sub.occurrence_count}×
                        </td>
                        <td className="px-3 py-3 text-right font-mono whitespace-nowrap">
                          <span className="text-slate-400">
                            {formatCents(sub.previous_amount_cents)}
                          </span>
                          <span className="text-slate-600 mx-1">→</span>
                          <span
                            className={
                              sub.price_hike_detected
                                ? "text-rose-300 font-bold"
                                : "text-white font-semibold"
                            }
                          >
                            {formatCents(sub.latest_amount_cents)}
                          </span>
                        </td>
                        <td className="px-3 py-3 text-right font-mono whitespace-nowrap">
                          <div className="text-slate-200 font-semibold">
                            {formatCents(sub.monthly_equivalent_cents)}/mo
                          </div>
                          <div className="text-[10px] text-slate-400">
                            {formatCents(sub.annual_cost_cents)}/yr
                          </div>
                        </td>
                        <td className="px-3 py-3 font-mono text-slate-300 whitespace-nowrap">
                          {sub.next_expected_date}
                        </td>
                        <td className="px-4 py-3 text-right whitespace-nowrap">
                          {sub.price_hike_detected ? (
                            <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-rose-500/15 border border-rose-500/40 text-rose-300 font-mono font-bold text-[11px]">
                              <AlertTriangle className="w-3 h-3" />+
                              {sub.price_hike_pct.toFixed(1)}% (+
                              {formatCents(sub.extra_annual_cost_cents)}/yr)
                            </span>
                          ) : (
                            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-emerald-500/12 border border-emerald-500/30 text-emerald-300 text-[10px] font-semibold">
                              <ShieldCheck className="w-3 h-3" />
                              Stable
                            </span>
                          )}
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* ════════════════════════════════════════════════════════════════════
          SUB-TAB 3: RETIREMENT / FIRE SIMULATOR
         ════════════════════════════════════════════════════════════════════ */}
      {subTab === "FIRE" && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
          {/* Interactive Controls */}
          <div className="lg:col-span-4 rounded-2xl border border-slate-800 bg-slate-900/75 p-4 space-y-3 text-xs h-fit">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold text-white flex items-center gap-1.5">
                <Flame className="w-4 h-4 text-amber-400" />
                FIRE Assumptions
              </h3>
              {fireLoading && (
                <span className="text-[10px] font-mono text-emerald-400">
                  Calculating...
                </span>
              )}
            </div>

            <div className="grid grid-cols-2 gap-2.5">
              <div>
                <label className="block text-[10px] uppercase tracking-wider text-slate-400 mb-1">
                  Current Age
                </label>
                <input
                  type="number"
                  min={18}
                  max={100}
                  value={fireInputs.current_age}
                  onChange={(e) =>
                    setFireInputs((p) => ({ ...p, current_age: e.target.value }))
                  }
                  className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-white"
                />
              </div>
              <div>
                <label className="block text-[10px] uppercase tracking-wider text-slate-400 mb-1">
                  Target Retire Age
                </label>
                <input
                  type="number"
                  min={18}
                  max={110}
                  value={fireInputs.target_retirement_age}
                  onChange={(e) =>
                    setFireInputs((p) => ({
                      ...p,
                      target_retirement_age: e.target.value,
                    }))
                  }
                  className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-white"
                />
              </div>
            </div>

            <div>
              <label className="block text-[10px] uppercase tracking-wider text-slate-400 mb-1">
                Current Portfolio ($)
              </label>
              <input
                type="number"
                step="1000"
                min={0}
                value={fireInputs.current_portfolio}
                onChange={(e) =>
                  setFireInputs((p) => ({
                    ...p,
                    current_portfolio: e.target.value,
                  }))
                }
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-emerald-300"
              />
            </div>

            <div>
              <label className="block text-[10px] uppercase tracking-wider text-slate-400 mb-1">
                Annual Contribution ($)
              </label>
              <input
                type="number"
                step="500"
                min={0}
                value={fireInputs.annual_contribution}
                onChange={(e) =>
                  setFireInputs((p) => ({
                    ...p,
                    annual_contribution: e.target.value,
                  }))
                }
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-sky-300"
              />
            </div>

            <div>
              <label className="block text-[10px] uppercase tracking-wider text-slate-400 mb-1">
                Annual Retirement Expenses ($)
              </label>
              <input
                type="number"
                step="1000"
                min={1000}
                value={fireInputs.annual_expenses}
                onChange={(e) =>
                  setFireInputs((p) => ({
                    ...p,
                    annual_expenses: e.target.value,
                  }))
                }
                className="w-full px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-amber-300"
              />
            </div>

            <div className="grid grid-cols-3 gap-2">
              <div>
                <label className="block text-[10px] uppercase tracking-wider text-slate-400 mb-1">
                  Return (%)
                </label>
                <input
                  type="number"
                  step="0.1"
                  value={fireInputs.expected_annual_return_pct}
                  onChange={(e) =>
                    setFireInputs((p) => ({
                      ...p,
                      expected_annual_return_pct: e.target.value,
                    }))
                  }
                  className="w-full px-2 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-white"
                />
              </div>
              <div>
                <label className="block text-[10px] uppercase tracking-wider text-slate-400 mb-1">
                  Inflation (%)
                </label>
                <input
                  type="number"
                  step="0.1"
                  value={fireInputs.inflation_rate_pct}
                  onChange={(e) =>
                    setFireInputs((p) => ({
                      ...p,
                      inflation_rate_pct: e.target.value,
                    }))
                  }
                  className="w-full px-2 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-white"
                />
              </div>
              <div>
                <label className="block text-[10px] uppercase tracking-wider text-slate-400 mb-1">
                  SWR (%)
                </label>
                <input
                  type="number"
                  step="0.1"
                  min={0.5}
                  max={25}
                  value={fireInputs.safe_withdrawal_rate_pct}
                  onChange={(e) =>
                    setFireInputs((p) => ({
                      ...p,
                      safe_withdrawal_rate_pct: e.target.value,
                    }))
                  }
                  className="w-full px-2 py-1.5 rounded-lg bg-slate-950 border border-slate-800 font-mono text-white"
                />
              </div>
            </div>

            {fireResult && (
              <div className="p-2.5 rounded-xl bg-slate-950 border border-slate-800 text-[11px] flex items-center justify-between">
                <span className="text-slate-400">Real Return (inflation-adj.)</span>
                <span className="font-mono font-bold text-emerald-400">
                  {fireResult.real_annual_return_pct.toFixed(2)}% / yr
                </span>
              </div>
            )}
          </div>

          {/* Milestones + Interactive Pure-SVG Chart */}
          <div className="lg:col-span-8 space-y-4">
            <div className="grid grid-cols-2 sm:grid-cols-3 gap-3">
              <div className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-sky-300">
                  Lean FIRE (75%)
                </div>
                <div className="text-lg font-mono font-bold text-white mt-1">
                  {formatCents(fireResult?.lean_fire_cents ?? 0)}
                </div>
              </div>
              <div className="p-3.5 rounded-xl bg-emerald-500/12 border border-emerald-500/40">
                <div className="text-[10px] font-bold uppercase tracking-wider text-emerald-300">
                  Standard FIRE (100%)
                </div>
                <div className="text-lg font-mono font-extrabold text-emerald-400 mt-1">
                  {formatCents(fireResult?.fire_number_cents ?? 0)}
                </div>
              </div>
              <div className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-violet-300">
                  Fat FIRE (150%)
                </div>
                <div className="text-lg font-mono font-bold text-white mt-1">
                  {formatCents(fireResult?.fat_fire_cents ?? 0)}
                </div>
              </div>
              <div className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-amber-300">
                  Coast FIRE
                </div>
                <div className="text-lg font-mono font-bold text-amber-200 mt-1">
                  {formatCents(fireResult?.coast_fire_cents ?? 0)}
                </div>
              </div>
              <div className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400 flex items-center gap-1">
                  <TrendingUp className="w-3 h-3 text-emerald-400" />
                  Projected FIRE Age
                </div>
                <div className="text-lg font-mono font-bold text-white mt-1">
                  {fireResult?.projected_fire_age !== null &&
                  fireResult?.projected_fire_age !== undefined
                    ? `Age ${fireResult.projected_fire_age}`
                    : "Beyond horizon"}
                </div>
                {fireResult?.years_to_fire !== null &&
                  fireResult?.years_to_fire !== undefined && (
                    <div className="text-[10px] font-mono text-emerald-400">
                      in {fireResult.years_to_fire} yrs
                    </div>
                  )}
              </div>
              <div className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                  Safe Monthly Withdrawal
                </div>
                <div className="text-lg font-mono font-bold text-emerald-300 mt-1">
                  {formatCents(
                    fireResult?.safe_monthly_withdrawal_at_target_cents ?? 0
                  )}
                </div>
                <div className="text-[10px] text-slate-400">
                  at target age {fireInputs.target_retirement_age}
                </div>
              </div>
            </div>

            {/* Interactive Trajectory Chart */}
            <div className="rounded-2xl border border-slate-800 bg-slate-900/75 p-4 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                <div>
                  <h4 className="font-bold text-white">
                    Portfolio Trajectory vs. FIRE Target (Real Dollars)
                  </h4>
                  <p className="text-[11px] text-slate-400">
                    Hover anywhere along the chart to inspect exact age, balance &amp; % funded
                  </p>
                </div>
                <div className="flex items-center gap-3 text-[11px]">
                  <span className="inline-flex items-center gap-1.5 text-emerald-300">
                    <span className="w-3 h-0.5 bg-emerald-400 inline-block" />
                    Ending Balance
                  </span>
                  <span className="inline-flex items-center gap-1.5 text-amber-300">
                    <span className="w-3 h-0.5 border-t-2 border-dashed border-amber-400 inline-block" />
                    FIRE Target
                  </span>
                </div>
              </div>

              {chartMeta && (
                <div className="relative rounded-xl bg-slate-950 border border-slate-800 p-2">
                  <svg
                    ref={svgRef}
                    viewBox={`0 0 ${chartMeta.width} ${chartMeta.height}`}
                    className="w-full h-64 select-none cursor-crosshair"
                    onMouseMove={handleSvgMouseMove}
                    onMouseLeave={() => setHoverIdx(null)}
                  >
                    <defs>
                      <linearGradient
                        id="fireBalanceGrad"
                        x1="0"
                        y1="0"
                        x2="0"
                        y2="1"
                      >
                        <stop offset="0%" stopColor="#10b981" stopOpacity="0.32" />
                        <stop offset="100%" stopColor="#10b981" stopOpacity="0.02" />
                      </linearGradient>
                    </defs>

                    {/* Horizontal Gridlines & Y Labels */}
                    {chartMeta.yTicks.map((t) => (
                      <g key={t.value}>
                        <line
                          x1={chartMeta.padL}
                          x2={chartMeta.padL + chartMeta.plotW}
                          y1={t.y}
                          y2={t.y}
                          stroke="#1e293b"
                          strokeWidth="1"
                        />
                        <text
                          x={chartMeta.padL - 8}
                          y={t.y + 3}
                          textAnchor="end"
                          fontSize="10"
                          fill="#64748b"
                          fontFamily="monospace"
                        >
                          {formatCompactDollars(t.value)}
                        </text>
                      </g>
                    ))}

                    {/* Area + Balance Curve */}
                    <path d={chartMeta.balanceArea} fill="url(#fireBalanceGrad)" />
                    <polyline
                      fill="none"
                      stroke="#10b981"
                      strokeWidth="2.5"
                      strokeLinejoin="round"
                      points={chartMeta.balanceLine}
                    />

                    {/* FIRE Target Line */}
                    <line
                      x1={chartMeta.padL}
                      x2={chartMeta.padL + chartMeta.plotW}
                      y1={chartMeta.targetY}
                      y2={chartMeta.targetY}
                      stroke="#f59e0b"
                      strokeWidth="2"
                      strokeDasharray="6 4"
                    />

                    {/* X-Axis Age Ticks */}
                    {chartMeta.xTicks.map((t) => (
                      <text
                        key={t.i}
                        x={t.x}
                        y={chartMeta.height - 14}
                        textAnchor="middle"
                        fontSize="10"
                        fill="#94a3b8"
                        fontFamily="monospace"
                      >
                        Age {t.age}
                      </text>
                    ))}

                    {/* Active Hover Crosshair & Dot */}
                    {hoveredRow && hoverIdx !== null && (
                      <g>
                        <line
                          x1={chartMeta.xAt(hoverIdx)}
                          x2={chartMeta.xAt(hoverIdx)}
                          y1={chartMeta.padT}
                          y2={chartMeta.padT + chartMeta.plotH}
                          stroke="#475569"
                          strokeWidth="1"
                          strokeDasharray="3 3"
                        />
                        <circle
                          cx={chartMeta.xAt(hoverIdx)}
                          cy={chartMeta.yAt(hoveredRow.ending_balance_cents)}
                          r="5"
                          fill={hoveredRow.reached_fire ? "#34d399" : "#38bdf8"}
                          stroke="#0f172a"
                          strokeWidth="2"
                        />
                      </g>
                    )}
                  </svg>

                  {/* Interactive Hover Tooltip */}
                  {hoveredRow && hoverIdx !== null && (
                    <div
                      className="pointer-events-none absolute top-3 z-10 w-56 rounded-xl border border-slate-700 bg-slate-900/95 shadow-xl p-3 text-[11px] space-y-1"
                      style={{
                        left:
                          chartMeta.xAt(hoverIdx) > chartMeta.width * 0.62
                            ? undefined
                            : `calc(${(chartMeta.xAt(hoverIdx) / chartMeta.width) * 100}% + 14px)`,
                        right:
                          chartMeta.xAt(hoverIdx) > chartMeta.width * 0.62
                            ? `calc(${100 - (chartMeta.xAt(hoverIdx) / chartMeta.width) * 100}% + 14px)`
                            : undefined,
                      }}
                    >
                      <div className="flex items-center justify-between font-bold text-white border-b border-slate-800 pb-1">
                        <span>
                          Year {hoveredRow.year_index} · Age {hoveredRow.age}
                        </span>
                        {hoveredRow.reached_fire && (
                          <span className="px-1.5 py-0.2 rounded bg-emerald-500/20 text-emerald-300 text-[9px] font-mono">
                            FIRE ✓
                          </span>
                        )}
                      </div>
                      <div className="flex justify-between font-mono">
                        <span className="text-slate-400">Ending Balance</span>
                        <span className="text-emerald-300 font-bold">
                          {formatCents(hoveredRow.ending_balance_cents)}
                        </span>
                      </div>
                      <div className="flex justify-between font-mono">
                        <span className="text-slate-400">FIRE Target</span>
                        <span className="text-amber-300">
                          {formatCents(hoveredRow.fire_target_cents)}
                        </span>
                      </div>
                      <div className="flex justify-between font-mono">
                        <span className="text-slate-400">Funded</span>
                        <span
                          className={
                            hoveredRow.funded_pct >= 100
                              ? "text-emerald-400 font-bold"
                              : "text-sky-300"
                          }
                        >
                          {hoveredRow.funded_pct.toFixed(1)}%
                        </span>
                      </div>
                      <div className="flex justify-between font-mono text-[10px]">
                        <span className="text-slate-500">Growth</span>
                        <span className="text-slate-300">
                          +{formatCents(hoveredRow.investment_growth_cents)}
                        </span>
                      </div>
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
