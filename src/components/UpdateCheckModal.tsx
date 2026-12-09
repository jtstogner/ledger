import React, { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  ExternalLink,
  RefreshCw,
  RotateCw,
  ShieldCheck,
  SkipForward,
  Sparkles,
  WifiOff,
  X,
} from "lucide-react";
import {
  AppUpdateStatus,
  UpdateInstallProgress,
  UpdateInstallResult,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

interface Props {
  isOpen: boolean;
  status: AppUpdateStatus | null;
  checking: boolean;
  onCheckNow: () => Promise<void>;
  onSkipVersion: (version: string) => void;
  onClose: () => void;
}

const BUNDLE_TYPE_LABELS: Record<string, string> = {
  deb: ".deb",
  rpm: ".rpm",
  appimage: "AppImage",
  msi: ".msi",
  nsis: "NSIS setup",
  dmg: ".dmg",
};

function formatBytesMb(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const UpdateCheckModal: React.FC<Props> = ({
  isOpen,
  status,
  checking,
  onCheckNow,
  onSkipVersion,
  onClose,
}) => {
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<UpdateInstallProgress | null>(null);
  const [installResult, setInstallResult] =
    useState<UpdateInstallResult | null>(null);
  const [installError, setInstallError] = useState<string | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    let active = true;
    let unlisten: (() => void) | undefined;

    listen<UpdateInstallProgress>("update-install-progress", (event) => {
      if (active) {
        setProgress(event.payload);
      }
    })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch(() => {
        // Running outside Tauri desktop shell (browser preview)
      });

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen) {
      setProgress(null);
      setInstallResult(null);
      setInstallError(null);
      setInstalling(false);
    }
  }, [isOpen]);

  if (!isOpen) return null;

  const openUrl = (url: string) => {
    void ledgerApi.openExternalUrl(url).catch(() => {
      window.open(url, "_blank", "noopener,noreferrer");
    });
  };

  const handleClose = () => {
    if (!installing) {
      onClose();
    }
  };

  const handleAutoInstall = async () => {
    if (!status) return;
    setInstalling(true);
    setInstallError(null);
    setInstallResult(null);
    setProgress({
      phase: "downloading",
      message: `Preparing update v${status.latest_version}...`,
      downloaded_bytes: 0,
      total_bytes: null,
      percent: null,
    });
    try {
      const result = await ledgerApi.downloadAndInstallUpdate(status);
      setInstallResult(result);
      if (result.should_exit_now) {
        window.setTimeout(() => {
          void ledgerApi.exitAppForUpdate();
        }, 900);
      }
    } catch (err) {
      setInstallError(err instanceof Error ? err.message : String(err));
    } finally {
      setInstalling(false);
    }
  };

  const handleRelaunch = async () => {
    try {
      await ledgerApi.relaunchApp();
    } catch (err) {
      setInstallError(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-950/80 backdrop-blur-xs flex items-center justify-center p-4"
      onClick={handleClose}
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
            disabled={installing}
            onClick={handleClose}
            className="text-slate-400 hover:text-white cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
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
                    Ledger v{status.latest_version} is available
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {status.asset_name && (
                      <span className="px-2 py-0.5 rounded bg-slate-950/90 border border-slate-800 text-[11px] font-mono text-slate-200">
                        {status.asset_name}
                      </span>
                    )}
                    {status.installed_bundle_type &&
                      status.installed_bundle_type !== "auto" && (
                        <span className="px-2 py-0.5 rounded bg-emerald-500/15 border border-emerald-500/30 text-[10px] font-medium text-emerald-300">
                          Installed format:{" "}
                          {BUNDLE_TYPE_LABELS[status.installed_bundle_type] ??
                            status.installed_bundle_type}
                        </span>
                      )}
                    {status.cert_asset_name && (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-sky-500/15 border border-sky-500/30 text-[10px] font-medium text-sky-300">
                        <ShieldCheck className="w-3 h-3" />
                        Publisher certificate included — automatically installed if changed
                      </span>
                    )}
                  </div>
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

              {(installing || progress) && !installResult && !installError && (
                <div className="p-3 rounded-xl bg-slate-950 border border-slate-800 space-y-2">
                  <div className="flex items-center justify-between text-[11px]">
                    <span className="font-semibold text-sky-300 flex items-center gap-1.5">
                      <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                      {progress?.message || "Downloading update..."}
                    </span>
                    {progress && progress.phase === "downloading" && (
                      <span className="font-mono text-slate-400">
                        {formatBytesMb(progress.downloaded_bytes)}
                        {progress.total_bytes
                          ? ` / ${formatBytesMb(progress.total_bytes)}`
                          : ""}
                        {progress.percent !== null ? ` (${progress.percent}%)` : ""}
                      </span>
                    )}
                  </div>
                  <div className="h-2 w-full rounded-full bg-slate-800 overflow-hidden">
                    <div
                      className={`h-full rounded-full transition-all duration-200 ${
                        progress?.percent !== null && progress?.percent !== undefined
                          ? "bg-emerald-500"
                          : "bg-sky-500 animate-pulse w-2/3"
                      }`}
                      style={
                        progress?.percent !== null && progress?.percent !== undefined
                          ? { width: `${progress.percent}%` }
                          : undefined
                      }
                    />
                  </div>
                </div>
              )}

              {installError && (
                <div className="p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-300 flex items-start gap-2">
                  <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" />
                  <div className="space-y-0.5">
                    <div className="font-semibold">Update could not complete</div>
                    <div className="text-[11px] opacity-90">{installError}</div>
                  </div>
                </div>
              )}

              {installResult && (
                <div className="p-3.5 rounded-xl bg-emerald-500/15 border border-emerald-500/40 text-emerald-200 space-y-2">
                  <div className="flex items-start gap-2">
                    <CheckCircle2 className="w-4 h-4 shrink-0 mt-0.5 text-emerald-400" />
                    <div className="space-y-1">
                      <div className="font-semibold">{installResult.message}</div>
                      {installResult.cert_updated && installResult.cert_thumbprint && (
                        <div className="text-[10px] font-mono text-emerald-300/90">
                          Trusted certificate updated: {installResult.cert_thumbprint}
                        </div>
                      )}
                    </div>
                  </div>
                  {installResult.relaunch_recommended && (
                    <div className="pt-1">
                      <button
                        type="button"
                        onClick={() => void handleRelaunch()}
                        className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer"
                      >
                        <RotateCw className="w-3.5 h-3.5" />
                        Restart Ledger Now
                      </button>
                    </div>
                  )}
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
                disabled={checking || installing}
                onClick={() => void onCheckNow()}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold cursor-pointer disabled:opacity-50"
              >
                <RefreshCw
                  className={`w-3.5 h-3.5 ${checking ? "animate-spin" : ""}`}
                />
                {checking ? "Checking..." : "Check Again"}
              </button>
              {status?.update_available && !installing && (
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
                  disabled={installing}
                  onClick={() => openUrl(status.release_url)}
                  className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-sky-300 font-semibold cursor-pointer disabled:opacity-50"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  Release Page
                </button>
              )}
              {status?.update_available && (
                <button
                  type="button"
                  disabled={installing}
                  onClick={() => openUrl(status.download_url || status.release_url)}
                  className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold cursor-pointer disabled:opacity-50"
                >
                  <Download className="w-3.5 h-3.5" />
                  Download in Browser
                </button>
              )}
              {status?.update_available && status.can_auto_install && !installResult?.relaunch_recommended && (
                <button
                  type="button"
                  disabled={installing || Boolean(installResult?.should_exit_now)}
                  onClick={() => void handleAutoInstall()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold cursor-pointer disabled:opacity-50"
                >
                  <Download className="w-3.5 h-3.5" />
                  {installing ? "Installing..." : "Download & Install Update"}
                </button>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
