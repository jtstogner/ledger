import React from "react";
import {
  CheckCircle2,
  Download,
  ExternalLink,
  RefreshCw,
  SkipForward,
  Sparkles,
  WifiOff,
  X,
} from "lucide-react";
import { AppUpdateStatus } from "../types/ledger";
import { ledgerApi } from "../lib/api";

interface Props {
  isOpen: boolean;
  status: AppUpdateStatus | null;
  checking: boolean;
  onCheckNow: () => Promise<void>;
  onSkipVersion: (version: string) => void;
  onClose: () => void;
}

export const UpdateCheckModal: React.FC<Props> = ({
  isOpen,
  status,
  checking,
  onCheckNow,
  onSkipVersion,
  onClose,
}) => {
  if (!isOpen) return null;

  const openUrl = (url: string) => {
    void ledgerApi.openExternalUrl(url).catch(() => {
      window.open(url, "_blank", "noopener,noreferrer");
    });
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-950/80 backdrop-blur-xs flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-lg rounded-2xl border border-slate-800 bg-slate-900 shadow-2xl overflow-hidden text-xs text-slate-200"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-5 py-3.5 bg-slate-950 border-b border-slate-800 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-emerald-400" />
            <h3 className="text-sm font-bold text-white">
              Ledger Software Updates (GitHub)
            </h3>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="text-slate-400 hover:text-white cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4">
          {checking && !status && (
            <div className="py-8 flex flex-col items-center gap-2 text-slate-400">
              <RefreshCw className="w-5 h-5 animate-spin text-emerald-400" />
              <span>Checking GitHub Releases (`jtstogner/ledger`)...</span>
            </div>
          )}

          {status && (
            <>
              <div className="grid grid-cols-2 gap-3">
                <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
                  <div className="text-[10px] uppercase text-slate-400">
                    Installed Version
                  </div>
                  <div className="text-base font-mono font-bold text-white mt-0.5">
                    v{status.current_version}
                  </div>
                </div>
                <div className="p-3 rounded-xl bg-slate-950 border border-slate-800">
                  <div className="text-[10px] uppercase text-slate-400">
                    Latest on GitHub
                  </div>
                  <div
                    className={`text-base font-mono font-bold mt-0.5 ${
                      status.update_available
                        ? "text-emerald-400"
                        : "text-slate-200"
                    }`}
                  >
                    v{status.latest_version}
                  </div>
                </div>
              </div>

              {status.checked_offline ? (
                <div className="p-3 rounded-xl bg-amber-500/10 border border-amber-500/30 text-amber-300 flex items-start gap-2">
                  <WifiOff className="w-4 h-4 shrink-0 mt-0.5" />
                  <div>
                    <div className="font-semibold">
                      Could not reach GitHub Releases
                    </div>
                    <div className="text-[11px] opacity-90 mt-0.5">
                      {status.error_message ||
                        "Verify internet connectivity or check releases directly on GitHub."}
                    </div>
                  </div>
                </div>
              ) : status.update_available ? (
                <div className="p-3.5 rounded-xl bg-emerald-500/10 border border-emerald-500/30 space-y-2">
                  <div className="font-bold text-emerald-300 flex items-center gap-1.5">
                    <Download className="w-4 h-4" />
                    Ledger v{status.latest_version} is ready to download
                  </div>
                  {status.asset_name && (
                    <div className="text-[11px] font-mono text-slate-300">
                      Matched installer: {status.asset_name}
                    </div>
                  )}
                  {status.published_at && (
                    <div className="text-[10px] text-slate-400">
                      Published: {status.published_at.slice(0, 10)}
                    </div>
                  )}
                </div>
              ) : (
                <div className="p-3.5 rounded-xl bg-slate-950 border border-emerald-500/30 text-emerald-300 flex items-center gap-2">
                  <CheckCircle2 className="w-4 h-4 shrink-0" />
                  <span>
                    You are running the latest available version (v
                    {status.current_version}).
                  </span>
                </div>
              )}

              {status.release_notes && (
                <div>
                  <div className="text-[10px] uppercase font-bold text-slate-400 mb-1">
                    Release Notes
                  </div>
                  <pre className="p-3 rounded-xl bg-slate-950 border border-slate-800 text-[11px] text-slate-300 whitespace-pre-wrap max-h-40 overflow-y-auto font-sans">
                    {status.release_notes}
                  </pre>
                </div>
              )}
            </>
          )}

          <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-slate-800">
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={checking}
                onClick={() => void onCheckNow()}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold cursor-pointer disabled:opacity-50"
              >
                <RefreshCw
                  className={`w-3.5 h-3.5 ${checking ? "animate-spin" : ""}`}
                />
                {checking ? "Checking..." : "Check Again"}
              </button>
              {status?.update_available && (
                <button
                  type="button"
                  onClick={() => {
                    onSkipVersion(status.latest_version);
                    onClose();
                  }}
                  className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-400 hover:text-slate-200 cursor-pointer"
                >
                  <SkipForward className="w-3.5 h-3.5" />
                  Skip v{status.latest_version}
                </button>
              )}
            </div>

            <div className="flex items-center gap-2">
              {status && (
                <button
                  type="button"
                  onClick={() => openUrl(status.release_url)}
                  className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-sky-300 font-semibold cursor-pointer"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  Release Page
                </button>
              )}
              {status?.update_available && (
                <button
                  type="button"
                  onClick={() => openUrl(status.download_url || status.release_url)}
                  className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer"
                >
                  <Download className="w-3.5 h-3.5" />
                  Download Installer
                </button>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
