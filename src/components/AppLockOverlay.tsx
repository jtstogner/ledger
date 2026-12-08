import React, { useState } from "react";
import { Lock, ShieldCheck } from "lucide-react";
import { ledgerApi } from "../lib/api";

interface Props {
  isLocked: boolean;
  companyName: string;
  onUnlocked: () => void;
}

export const AppLockOverlay: React.FC<Props> = ({
  isLocked,
  companyName,
  onUnlocked,
}) => {
  const [pin, setPin] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [checking, setChecking] = useState(false);

  if (!isLocked) return null;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setChecking(true);
    setError(null);
    try {
      const ok = await ledgerApi.verifyAppLockPin(pin);
      if (ok) {
        setPin("");
        onUnlocked();
      } else {
        setError("Incorrect PIN / password. Please try again.");
      }
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="fixed inset-0 z-[100] bg-slate-950/95 backdrop-blur-md flex items-center justify-center p-4">
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-sm rounded-2xl border border-slate-800 bg-slate-900 p-6 shadow-2xl space-y-4 text-center"
      >
        <div className="mx-auto w-12 h-12 rounded-2xl bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center">
          <Lock className="w-6 h-6 text-emerald-400" />
        </div>
        <div>
          <h2 className="text-base font-bold text-white">Ledger Locked</h2>
          <p className="text-xs text-slate-400 mt-1">
            Enter your App Lock PIN or password to access{" "}
            <strong className="text-slate-200">{companyName}</strong>.
          </p>
        </div>

        <input
          type="password"
          autoFocus
          value={pin}
          onChange={(e) => setPin(e.target.value)}
          placeholder="Enter PIN or password..."
          className="w-full px-3.5 py-2.5 rounded-xl bg-slate-950 border border-slate-700 text-sm text-center font-mono text-white tracking-widest"
        />

        {error && (
          <div className="text-xs text-rose-400 font-medium">{error}</div>
        )}

        <button
          type="submit"
          disabled={checking || !pin.trim()}
          className="w-full py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-xs font-bold text-slate-950 inline-flex items-center justify-center gap-1.5 cursor-pointer"
        >
          <ShieldCheck className="w-4 h-4" />
          {checking ? "Verifying..." : "Unlock Company File"}
        </button>
      </form>
    </div>
  );
};
