import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowRight,
  BookOpen,
  CheckCircle2,
  KeyRound,
  Landmark,
  Link2,
  RefreshCw,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import {
  AccountWithBalance,
  BankSyncConnectionSummary,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

interface Props {
  accounts: AccountWithBalance[];
  onSynced: () => Promise<void>;
  onGoToBankFeeds: (ledgerAccountId?: string) => void;
}

type SyncProvider = "SIMPLEFIN" | "PLAID";

export const BankConnectionsPanel: React.FC<Props> = ({
  accounts,
  onSynced,
  onGoToBankFeeds,
}) => {
  const [provider, setProvider] = useState<SyncProvider>("SIMPLEFIN");
  const [connections, setConnections] = useState<BankSyncConnectionSummary[]>(
    []
  );
  const [busy, setBusy] = useState(false);
  const [syncingId, setSyncingId] = useState<string | null>(null);
  const [banner, setBanner] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // SimpleFIN form state
  const [sfLabel, setSfLabel] = useState("My SimpleFIN Bridge");
  const [sfToken, setSfToken] = useState("");

  // Plaid form state
  const [plaidLabel, setPlaidLabel] = useState("Plaid Bank Connection");
  const [plaidEnv, setPlaidEnv] = useState<
    "sandbox" | "development" | "production"
  >("sandbox");
  const [plaidClientId, setPlaidClientId] = useState("");
  const [plaidSecret, setPlaidSecret] = useState("");
  const [plaidPublicToken, setPlaidPublicToken] = useState("");
  const [plaidAccessToken, setPlaidAccessToken] = useState("");

  const ledgerBankAndCardAccounts = useMemo(
    () =>
      accounts.filter(
        (a) =>
          a.account.is_active &&
          (a.account.account_subtype === "Bank" ||
            a.account.account_subtype === "CreditCard")
      ),
    [accounts]
  );

  const loadConnections = useCallback(async () => {
    try {
      const list = await ledgerApi.listBankSyncConnections();
      setConnections(list);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  useEffect(() => {
    void loadConnections();
  }, [loadConnections]);

  const handleConnectSimpleFin = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBanner(null);
    setBusy(true);
    try {
      const created = await ledgerApi.connectSimpleFin({
        label: sfLabel,
        setup_token: sfToken,
      });
      setSfToken("");
      setBanner(
        `Connected "${created.label}" via SimpleFIN Bridge (${created.links.length} remote account(s) discovered). Map them below to a Ledger account and click Sync.`
      );
      await loadConnections();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleConnectPlaid = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBanner(null);
    setBusy(true);
    try {
      const created = await ledgerApi.connectPlaid({
        label: plaidLabel,
        environment: plaidEnv,
        client_id: plaidClientId,
        client_secret: plaidSecret,
        access_token: plaidAccessToken.trim() || null,
        public_token: plaidPublicToken.trim() || null,
      });
      setPlaidSecret("");
      setPlaidPublicToken("");
      setPlaidAccessToken("");
      setBanner(
        `Connected "${created.label}" via Plaid (${created.environment}, ${created.links.length} remote account(s) discovered). Map them below to a Ledger account and click Sync.`
      );
      await loadConnections();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleMapAccount = async (
    linkId: string,
    ledgerAccountId: string
  ) => {
    setError(null);
    try {
      await ledgerApi.mapBankSyncAccount(
        linkId,
        ledgerAccountId.trim() ? ledgerAccountId : null
      );
      await loadConnections();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSyncNow = async (connectionId: string, daysBack: number) => {
    setError(null);
    setBanner(null);
    setSyncingId(connectionId);
    try {
      const res = await ledgerApi.syncBankConnection(connectionId, daysBack);
      setBanner(
        `Synced ${res.provider} (${daysBack}d): discovered ${res.accounts_discovered} account(s), ${res.accounts_linked} linked, fetched ${res.transactions_fetched} transactions (${res.transactions_inserted} new added to Bank Feeds).`
      );
      await loadConnections();
      await onSynced();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
      await loadConnections();
    } finally {
      setSyncingId(null);
    }
  };

  const handleDeleteConnection = async (connectionId: string, label: string) => {
    setError(null);
    try {
      await ledgerApi.deleteBankSyncConnection(connectionId);
      setBanner(`Removed connection "${label}".`);
      await loadConnections();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="space-y-6">
      {/* Provider Chooser Cards */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <button
          type="button"
          onClick={() => setProvider("SIMPLEFIN")}
          className={`p-4 rounded-2xl border text-left transition cursor-pointer ${
            provider === "SIMPLEFIN"
              ? "border-emerald-500/60 bg-emerald-500/10"
              : "border-slate-800 bg-slate-900/60 hover:border-slate-700"
          }`}
        >
          <div className="flex items-center justify-between">
            <span className="text-sm font-bold text-white flex items-center gap-2">
              <Link2 className="w-4 h-4 text-emerald-400" />
              SimpleFIN Bridge
            </span>
            <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-500/20 text-emerald-300">
              US &amp; Canada · ~$15/yr
            </span>
          </div>
          <p className="text-xs text-slate-400 mt-1.5">
            Best for personal or single-business desktop use. Link your banks once on SimpleFIN and paste a single Setup Token — no developer approval required.
          </p>
        </button>

        <button
          type="button"
          onClick={() => setProvider("PLAID")}
          className={`p-4 rounded-2xl border text-left transition cursor-pointer ${
            provider === "PLAID"
              ? "border-sky-500/60 bg-sky-500/10"
              : "border-slate-800 bg-slate-900/60 hover:border-slate-700"
          }`}
        >
          <div className="flex items-center justify-between">
            <span className="text-sm font-bold text-white flex items-center gap-2">
              <KeyRound className="w-4 h-4 text-sky-400" />
              Plaid Open Banking API
            </span>
            <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-sky-500/20 text-sky-300">
              Free Sandbox &amp; Limited Prod
            </span>
          </div>
          <p className="text-xs text-slate-400 mt-1.5">
            Developer API with instant free Sandbox test data, or Limited Production for live banks using your own Plaid Dashboard credentials.
          </p>
        </button>
      </div>

      {/* Status Banners */}
      {error && (
        <div className="p-3.5 rounded-xl bg-rose-950/60 border border-rose-500/40 text-xs text-rose-200 flex items-start gap-2.5">
          <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
          <div>
            <div className="font-bold text-rose-300">Sync Error</div>
            <div className="mt-0.5">{error}</div>
          </div>
        </div>
      )}

      {banner && (
        <div className="p-3.5 rounded-xl bg-emerald-950/50 border border-emerald-500/40 text-xs text-emerald-200 flex flex-wrap items-center justify-between gap-2">
          <span className="flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
            {banner}
          </span>
          <button
            type="button"
            onClick={() => onGoToBankFeeds()}
            className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-emerald-500 text-slate-950 font-bold text-[11px] cursor-pointer"
          >
            Review in Bank Feeds <ArrowRight className="w-3 h-3" />
          </button>
        </div>
      )}

      {/* Connect Form + Step-by-Step Instructions */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
        {/* Form (7 cols) */}
        <div className="lg:col-span-7 rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
          {provider === "SIMPLEFIN" ? (
            <form onSubmit={handleConnectSimpleFin} className="space-y-4">
              <div>
                <h3 className="text-sm font-bold text-white">
                  Connect SimpleFIN Bridge
                </h3>
                <p className="text-[11px] text-slate-400 mt-0.5">
                  Paste your one-time SimpleFIN Setup Token (or an already-claimed Access URL). Ledger claims it locally and stores it in your company SQLite database.
                </p>
              </div>

              <div>
                <label className="block text-[11px] font-semibold text-slate-300 mb-1">
                  Connection Name
                </label>
                <input
                  value={sfLabel}
                  onChange={(e) => setSfLabel(e.target.value)}
                  placeholder="e.g., Personal & Household SimpleFIN"
                  className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
                />
              </div>

              <div>
                <label className="block text-[11px] font-semibold text-slate-300 mb-1">
                  SimpleFIN Setup Token (Base64) or Access URL
                </label>
                <textarea
                  rows={3}
                  value={sfToken}
                  onChange={(e) => setSfToken(e.target.value)}
                  placeholder="Paste the Base64 Setup Token from beta-bridge.simplefin.org..."
                  className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs font-mono text-emerald-300"
                />
              </div>

              <div className="flex items-center justify-between pt-1">
                <span className="text-[11px] text-slate-400 flex items-center gap-1.5">
                  <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
                  Stored locally only — read-only bank access
                </span>
                <button
                  type="submit"
                  disabled={busy || !sfToken.trim()}
                  className="px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-xs font-bold text-slate-950 cursor-pointer"
                >
                  {busy ? "Connecting..." : "Connect SimpleFIN"}
                </button>
              </div>
            </form>
          ) : (
            <form onSubmit={handleConnectPlaid} className="space-y-4">
              <div>
                <h3 className="text-sm font-bold text-white">
                  Connect Plaid Account
                </h3>
                <p className="text-[11px] text-slate-400 mt-0.5">
                  Bring your own Plaid Dashboard API keys. In{" "}
                  <strong className="text-sky-300">Sandbox</strong> mode, leave the token fields blank to auto-provision a live test bank account.
                </p>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] font-semibold text-slate-300 mb-1">
                    Connection Name
                  </label>
                  <input
                    value={plaidLabel}
                    onChange={(e) => setPlaidLabel(e.target.value)}
                    className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-semibold text-slate-300 mb-1">
                    Environment
                  </label>
                  <select
                    value={plaidEnv}
                    onChange={(e) =>
                      setPlaidEnv(
                        e.target.value as
                          | "sandbox"
                          | "development"
                          | "production"
                      )
                    }
                    className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100"
                  >
                    <option value="sandbox">Sandbox (Free Test Banks)</option>
                    <option value="development">Development (Legacy)</option>
                    <option value="production">
                      Production / Limited Production
                    </option>
                  </select>
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] font-semibold text-slate-300 mb-1">
                    Plaid Client ID *
                  </label>
                  <input
                    value={plaidClientId}
                    onChange={(e) => setPlaidClientId(e.target.value)}
                    placeholder="client_id from Dashboard → Keys"
                    className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs font-mono text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-semibold text-slate-300 mb-1">
                    Plaid Secret *
                  </label>
                  <input
                    type="password"
                    value={plaidSecret}
                    onChange={(e) => setPlaidSecret(e.target.value)}
                    placeholder={`${plaidEnv} secret`}
                    className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs font-mono text-slate-100"
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] font-semibold text-slate-300 mb-1">
                    Access Token (Optional)
                  </label>
                  <input
                    type="password"
                    value={plaidAccessToken}
                    onChange={(e) => setPlaidAccessToken(e.target.value)}
                    placeholder="access-production-... (if you have one)"
                    className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs font-mono text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-semibold text-slate-300 mb-1">
                    Or Public Token from Plaid Link
                  </label>
                  <input
                    value={plaidPublicToken}
                    onChange={(e) => setPlaidPublicToken(e.target.value)}
                    placeholder="public-production-..."
                    className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs font-mono text-slate-100"
                  />
                </div>
              </div>

              <div className="flex items-center justify-between pt-1">
                <span className="text-[11px] text-slate-400 flex items-center gap-1.5">
                  <ShieldCheck className="w-3.5 h-3.5 text-sky-400" />
                  Keys stay local in your company DB
                </span>
                <button
                  type="submit"
                  disabled={
                    busy || !plaidClientId.trim() || !plaidSecret.trim()
                  }
                  className="px-4 py-2 rounded-xl bg-sky-500 hover:bg-sky-400 disabled:opacity-50 text-xs font-bold text-slate-950 cursor-pointer"
                >
                  {busy ? "Connecting..." : "Connect Plaid"}
                </button>
              </div>
            </form>
          )}
        </div>

        {/* How-To Setup Guide (5 cols) */}
        <div className="lg:col-span-5 rounded-2xl border border-slate-800 bg-slate-950/70 p-5 space-y-3">
          <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-slate-200">
            <BookOpen className="w-4 h-4 text-amber-400" />
            {provider === "SIMPLEFIN"
              ? "How to Get a SimpleFIN Setup Token"
              : "How to Get Plaid API Keys & Token"}
          </div>

          {provider === "SIMPLEFIN" ? (
            <ol className="space-y-2 text-xs text-slate-300 list-decimal pl-4">
              <li>
                Create an account at{" "}
                <span className="font-mono text-emerald-300">
                  https://beta-bridge.simplefin.org
                </span>{" "}
                (~\$1.50/mo or \$15/yr; demo/trial available for testing).
              </li>
              <li>
                Connect your bank or credit card institutions inside SimpleFIN Bridge (read-only MX aggregator access).
              </li>
              <li>
                Click <strong>Apps → New Connection</strong>, name it{" "}
                <em>Ledger</em>, and copy the one-time{" "}
                <strong>Setup Token</strong>.
              </li>
              <li>
                Paste the Setup Token into the form on the left and click{" "}
                <strong>Connect SimpleFIN</strong>. Note: a Setup Token can only be claimed once — Ledger automatically converts it into an encrypted-in-URL Access URL.
              </li>
              <li>
                Map each discovered bank/card account to your Ledger account below, then click <strong>Sync 30d</strong>!
              </li>
            </ol>
          ) : (
            <ol className="space-y-2 text-xs text-slate-300 list-decimal pl-4">
              <li>
                Sign up for a free developer account at{" "}
                <span className="font-mono text-sky-300">
                  https://dashboard.plaid.com/signup
                </span>
                .
              </li>
              <li>
                Go to <strong>Team Settings → Keys</strong> and copy your{" "}
                <code className="text-sky-300">client_id</code> and{" "}
                <code className="text-sky-300">Sandbox</code> (or{" "}
                <code className="text-sky-300">Production</code>) secret.
              </li>
              <li>
                <strong>Testing for free (Sandbox):</strong> Select{" "}
                <em>Sandbox</em>, enter your <code>client_id</code> +{" "}
                <code>secret</code>, leave the token fields blank, and click{" "}
                <strong>Connect Plaid</strong> — Ledger will auto-provision a First Platypus Bank test feed!
              </li>
              <li>
                <strong>Live banks (Limited Production):</strong> Request free Limited Production access in the Plaid Dashboard, generate an <code>access_token</code> (or <code>public_token</code>) via Plaid Quickstart / Link, and paste it on the left.
              </li>
            </ol>
          )}
        </div>
      </div>

      {/* Connected Institutions & Account Mapping */}
      <div className="rounded-2xl border border-slate-800 bg-slate-900/60 overflow-hidden">
        <div className="px-5 py-3.5 border-b border-slate-800 flex items-center justify-between">
          <div>
            <h3 className="text-sm font-bold text-white flex items-center gap-2">
              <Landmark className="w-4 h-4 text-emerald-400" />
              Connected Institutions ({connections.length})
            </h3>
            <p className="text-[11px] text-slate-400">
              Map each synced remote account to a Ledger Bank or Credit Card account, then click Sync to pull transactions into Bank Feeds.
            </p>
          </div>
          <button
            type="button"
            onClick={() => void loadConnections()}
            className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs text-slate-200 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" /> Refresh
          </button>
        </div>

        {connections.length === 0 ? (
          <div className="p-8 text-center text-xs text-slate-500">
            No SimpleFIN or Plaid connections configured yet. Use the form above to connect your first bank feed.
          </div>
        ) : (
          <div className="divide-y divide-slate-800">
            {connections.map((conn) => (
              <div key={conn.id} className="p-5 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="space-y-0.5">
                    <div className="flex items-center gap-2">
                      <span
                        className={`px-2 py-0.5 rounded text-[10px] font-bold ${
                          conn.provider === "SIMPLEFIN"
                            ? "bg-emerald-500/20 text-emerald-300"
                            : "bg-sky-500/20 text-sky-300"
                        }`}
                      >
                        {conn.provider}
                      </span>
                      <span className="px-2 py-0.5 rounded bg-slate-800 text-slate-300 text-[10px] font-mono">
                        {conn.environment}
                      </span>
                      <span className="text-sm font-bold text-white">
                        {conn.label}
                      </span>
                    </div>
                    <div className="text-[11px] text-slate-400 flex flex-wrap items-center gap-3">
                      <span className="font-mono">
                        Key: {conn.masked_credential}
                      </span>
                      <span>
                        Last sync:{" "}
                        {conn.last_synced_at
                          ? conn.last_synced_at.slice(0, 19).replace("T", " ")
                          : "Never"}
                      </span>
                    </div>
                    {conn.last_error && (
                      <div className="text-[11px] text-rose-400">
                        Last error: {conn.last_error}
                      </div>
                    )}
                  </div>

                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      disabled={syncingId === conn.id}
                      onClick={() => void handleSyncNow(conn.id, 30)}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-xs font-bold text-slate-950 cursor-pointer"
                    >
                      <RefreshCw
                        className={`w-3.5 h-3.5 ${
                          syncingId === conn.id ? "animate-spin" : ""
                        }`}
                      />
                      Sync 30d
                    </button>
                    <button
                      type="button"
                      disabled={syncingId === conn.id}
                      onClick={() => void handleSyncNow(conn.id, 90)}
                      className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 disabled:opacity-50 text-xs font-semibold text-slate-200 cursor-pointer"
                    >
                      Sync 90d
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        void handleDeleteConnection(conn.id, conn.label)
                      }
                      className="p-1.5 rounded-lg bg-slate-800 hover:bg-rose-500/20 text-slate-400 hover:text-rose-300 cursor-pointer"
                      title="Delete Connection"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>

                {conn.links.length > 0 && (
                  <div className="border border-slate-800 rounded-xl overflow-hidden">
                    <table className="w-full text-xs text-left">
                      <thead className="bg-slate-950 text-slate-400 text-[10px] uppercase">
                        <tr>
                          <th className="py-2 px-3">Institution</th>
                          <th className="py-2 px-3">Remote Account</th>
                          <th className="py-2 px-3 text-right">Remote Bal</th>
                          <th className="py-2 px-3">Mapped Ledger Account</th>
                          <th className="py-2 px-3 text-right">Feed</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-800/70">
                        {conn.links.map((l) => (
                          <tr key={l.id}>
                            <td className="py-2 px-3 text-slate-300">
                              {l.remote_institution}
                            </td>
                            <td className="py-2 px-3 font-semibold text-white">
                              {l.remote_account_name}{" "}
                              {l.remote_mask && (
                                <span className="font-mono text-slate-400 text-[11px]">
                                  ••{l.remote_mask}
                                </span>
                              )}
                            </td>
                            <td className="py-2 px-3 text-right font-mono text-sky-300">
                              {formatCents(l.remote_balance_cents)}
                            </td>
                            <td className="py-2 px-3">
                              <select
                                value={l.ledger_account_id ?? ""}
                                onChange={(e) =>
                                  void handleMapAccount(l.id, e.target.value)
                                }
                                className="w-full max-w-xs px-2.5 py-1 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100"
                              >
                                <option value="">
                                  -- Select Ledger Account to Sync Into --
                                </option>
                                {ledgerBankAndCardAccounts.map((a) => (
                                  <option
                                    key={a.account.id}
                                    value={a.account.id}
                                  >
                                    {a.account.code} · {a.account.name} (
                                    {a.account.account_subtype})
                                  </option>
                                ))}
                              </select>
                            </td>
                            <td className="py-2 px-3 text-right">
                              {l.ledger_account_id && (
                                <button
                                  type="button"
                                  onClick={() =>
                                    onGoToBankFeeds(l.ledger_account_id!)
                                  }
                                  className="text-[11px] font-semibold text-emerald-400 hover:underline cursor-pointer"
                                >
                                  Open Feed →
                                </button>
                              )}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
