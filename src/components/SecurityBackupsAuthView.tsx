import React, { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  ArchiveRestore,
  CheckCircle2,
  CloudUpload,
  Eye,
  EyeOff,
  FolderOpen,
  HardDrive,
  History,
  KeyRound,
  Loader2,
  Lock,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  Server,
  Shield,
  ShieldAlert,
  ShieldCheck,
  ShieldOff,
  Trash2,
  Unlock,
  UserCheck,
  UserPlus,
  Users,
  X,
} from "lucide-react";
import { ledgerApi } from "../lib/api";
import type {
  ActiveUserSession,
  AppUserProfile,
  AttributedAuditLogEntry,
  OffsiteBackupRunRecord,
  OffsiteBackupTargetSummary,
  SecurityVaultStatus,
} from "../types/ledger";

type SecuritySubTab = "vault" | "backups" | "auth";
type BackupTargetType = "LOCAL_NAS" | "WEBDAV" | "S3_COMPAT";

interface Notice {
  kind: "success" | "error" | "info";
  message: string;
}

interface SecurityBackupsAuthViewProps {
  onAuthChanged?: (user: ActiveUserSession | null) => void;
  onVaultStatusChanged?: (status: SecurityVaultStatus) => void;
  onDataChanged?: () => Promise<void>;
}

const ROLE_OPTIONS = [
  { value: "ADMIN", label: "Admin" },
  { value: "BOOKKEEPER", label: "Bookkeeper" },
  { value: "ACCOUNTANT", label: "Accountant / CPA" },
  { value: "VIEW_ONLY", label: "View Only" },
] as const;

const SCHEDULE_OPTIONS = [
  { value: "HOURLY", label: "Hourly" },
  { value: "DAILY", label: "Daily" },
  { value: "WEEKLY", label: "Weekly" },
  { value: "MANUAL", label: "Manual Only" },
] as const;

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function formatTimestamp(iso: string | null | undefined): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString();
}

function roleBadgeClasses(role: string | null | undefined): string {
  switch ((role ?? "").toUpperCase()) {
    case "ADMIN":
      return "border-emerald-500/40 bg-emerald-500/15 text-emerald-300";
    case "ACCOUNTANT":
      return "border-sky-500/40 bg-sky-500/15 text-sky-300";
    case "BOOKKEEPER":
      return "border-amber-500/40 bg-amber-500/15 text-amber-300";
    case "VIEW_ONLY":
      return "border-slate-600 bg-slate-800 text-slate-300";
    default:
      return "border-slate-700 bg-slate-800/80 text-slate-300";
  }
}

function targetTypeLabel(targetType: string): string {
  switch (targetType.toUpperCase()) {
    case "LOCAL_NAS":
      return "Local / NAS";
    case "WEBDAV":
      return "WebDAV";
    case "S3_COMPAT":
      return "S3-Compatible";
    default:
      return targetType;
  }
}

export const SecurityBackupsAuthView: React.FC<
  SecurityBackupsAuthViewProps
> = ({ onAuthChanged, onVaultStatusChanged, onDataChanged }) => {
  const [activeTab, setActiveTab] = useState<SecuritySubTab>("vault");
  const [loading, setLoading] = useState(true);
  const [notice, setNotice] = useState<Notice | null>(null);

  // ── Sub-tab 1: Vault state ──
  const [vaultStatus, setVaultStatus] = useState<SecurityVaultStatus | null>(
    null
  );
  const [passphraseInput, setPassphraseInput] = useState("");
  const [confirmPassphrase, setConfirmPassphrase] = useState("");
  const [idleTimeoutMinutes, setIdleTimeoutMinutes] = useState(15);
  const [encryptSecretsAtRest, setEncryptSecretsAtRest] = useState(true);
  const [savingVaultConfig, setSavingVaultConfig] = useState(false);

  const [unlockInput, setUnlockInput] = useState("");
  const [unlockingVault, setUnlockingVault] = useState(false);
  const [lockingVault, setLockingVault] = useState(false);

  const [disablePassphraseInput, setDisablePassphraseInput] = useState("");
  const [disablingVault, setDisablingVault] = useState(false);

  const [secretKeyInput, setSecretKeyInput] = useState("demo.api_token");
  const [secretPlaintextInput, setSecretPlaintextInput] = useState("");
  const [secretReadResult, setSecretReadResult] = useState<string | null>(null);
  const [secretReadNotFound, setSecretReadNotFound] = useState(false);
  const [showReadSecret, setShowReadSecret] = useState(false);
  const [busySecretOp, setBusySecretOp] = useState<"store" | "read" | null>(
    null
  );

  // ── Sub-tab 2: Off-Site Backups state ──
  const [targets, setTargets] = useState<OffsiteBackupTargetSummary[]>([]);
  const [runs, setRuns] = useState<OffsiteBackupRunRecord[]>([]);
  const [editingTargetId, setEditingTargetId] = useState<string | null>(null);
  const [targetName, setTargetName] = useState("");
  const [targetType, setTargetType] = useState<BackupTargetType>("LOCAL_NAS");
  const [endpointUrl, setEndpointUrl] = useState("");
  const [bucketOrPath, setBucketOrPath] = useState("");
  const [region, setRegion] = useState("us-east-1");
  const [accessKey, setAccessKey] = useState("");
  const [secretKey, setSecretKey] = useState("");
  const [backupPassphrase, setBackupPassphrase] = useState("");
  const [retentionCount, setRetentionCount] = useState(7);
  const [scheduleFrequency, setScheduleFrequency] = useState("DAILY");
  const [targetEnabled, setTargetEnabled] = useState(true);
  const [savedSecretMask, setSavedSecretMask] = useState<string | null>(null);
  const [savedPassphraseMask, setSavedPassphraseMask] = useState<string | null>(
    null
  );
  const [savingTarget, setSavingTarget] = useState(false);
  const [runningTargetId, setRunningTargetId] = useState<string | null>(null);
  const [deletingTargetId, setDeletingTargetId] = useState<string | null>(null);

  const [restoreFilePath, setRestoreFilePath] = useState("");
  const [restorePassphrase, setRestorePassphrase] = useState("");
  const [restoreConfirmed, setRestoreConfirmed] = useState(false);
  const [restoringBackup, setRestoringBackup] = useState(false);

  // ── Sub-tab 3: RBAC Auth & Audit state ──
  const [activeUser, setActiveUser] = useState<ActiveUserSession | null>(null);
  const [appUsers, setAppUsers] = useState<AppUserProfile[]>([]);
  const [auditLogs, setAuditLogs] = useState<AttributedAuditLogEntry[]>([]);

  const [signInUsername, setSignInUsername] = useState("");
  const [signInPassword, setSignInPassword] = useState("");
  const [signingIn, setSigningIn] = useState(false);
  const [signingOut, setSigningOut] = useState(false);

  const [newUsername, setNewUsername] = useState("");
  const [newUserRole, setNewUserRole] = useState("BOOKKEEPER");
  const [creatingUser, setCreatingUser] = useState(false);

  const [passwordTargetUserId, setPasswordTargetUserId] = useState<
    string | null
  >(null);
  const [newUserPassword, setNewUserPassword] = useState("");
  const [settingPassword, setSettingPassword] = useState(false);

  const showNotice = useCallback(
    (kind: Notice["kind"], message: string) => {
      setNotice({ kind, message });
    },
    []
  );

  const errText = (err: unknown): string =>
    err instanceof Error ? err.message : String(err);

  const loadVaultStatus = useCallback(async () => {
    const status = await ledgerApi.getSecurityVaultStatus();
    setVaultStatus(status);
    setIdleTimeoutMinutes(
      Math.min(60, Math.max(5, status.idle_timeout_minutes || 15))
    );
    setEncryptSecretsAtRest(status.encrypt_secrets_at_rest);
    onVaultStatusChanged?.(status);
  }, [onVaultStatusChanged]);

  const loadBackups = useCallback(async () => {
    const [targetList, runList] = await Promise.all([
      ledgerApi.listOffsiteBackupTargets(),
      ledgerApi.listOffsiteBackupRuns(50),
    ]);
    setTargets(targetList);
    setRuns(runList);
  }, []);

  const loadAuthAndAudit = useCallback(async () => {
    const [session, users, logs] = await Promise.all([
      ledgerApi.getActiveAppUser(),
      ledgerApi.listAppUsers(),
      ledgerApi.listAuditLogWithActors(100),
    ]);
    setActiveUser(session);
    setAppUsers(users);
    setAuditLogs(logs);
    onAuthChanged?.(session);
  }, [onAuthChanged]);

  const refreshAll = useCallback(async () => {
    setLoading(true);
    try {
      await Promise.all([
        loadVaultStatus(),
        loadBackups(),
        loadAuthAndAudit(),
      ]);
    } catch (err) {
      showNotice("error", `Failed to load security data: ${errText(err)}`);
    } finally {
      setLoading(false);
    }
  }, [loadVaultStatus, loadBackups, loadAuthAndAudit, showNotice]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  // ── Vault handlers ──
  const handleConfigureVault = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!passphraseInput.trim()) {
      showNotice("error", "Master passphrase cannot be empty.");
      return;
    }
    if (passphraseInput !== confirmPassphrase) {
      showNotice("error", "Passphrase and confirmation do not match.");
      return;
    }
    setSavingVaultConfig(true);
    try {
      const updated = await ledgerApi.configureMasterPassphrase(
        passphraseInput,
        idleTimeoutMinutes,
        encryptSecretsAtRest
      );
      setVaultStatus(updated);
      setPassphraseInput("");
      setConfirmPassphrase("");
      onVaultStatusChanged?.(updated);
      showNotice(
        "success",
        vaultStatus?.configured
          ? "Master passphrase rotated and vault settings saved."
          : "Master passphrase configured and vault unlocked."
      );
      await loadAuthAndAudit();
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setSavingVaultConfig(false);
    }
  };

  const handleUnlockVault = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!unlockInput.trim()) return;
    setUnlockingVault(true);
    try {
      const ok = await ledgerApi.unlockSecurityVault(unlockInput);
      if (ok) {
        setUnlockInput("");
        await loadVaultStatus();
        showNotice("success", "Security vault unlocked.");
      } else {
        showNotice("error", "Incorrect master passphrase.");
      }
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setUnlockingVault(false);
    }
  };

  const handleLockVault = async () => {
    setLockingVault(true);
    try {
      const updated = await ledgerApi.lockSecurityVault();
      setVaultStatus(updated);
      setSecretReadResult(null);
      setSecretReadNotFound(false);
      onVaultStatusChanged?.(updated);
      showNotice("info", "Security vault locked and key erased from memory.");
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setLockingVault(false);
    }
  };

  const handleDisableVault = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!disablePassphraseInput.trim()) {
      showNotice("error", "Enter your current passphrase to disable the vault.");
      return;
    }
    setDisablingVault(true);
    try {
      const updated = await ledgerApi.disableMasterPassphrase(
        disablePassphraseInput
      );
      setVaultStatus(updated);
      setDisablePassphraseInput("");
      setSecretReadResult(null);
      setSecretReadNotFound(false);
      onVaultStatusChanged?.(updated);
      showNotice("info", "Master passphrase disabled.");
      await loadAuthAndAudit();
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setDisablingVault(false);
    }
  };

  const handleStoreSecret = async () => {
    if (!secretKeyInput.trim()) {
      showNotice("error", "Secret key name is required.");
      return;
    }
    setBusySecretOp("store");
    try {
      await ledgerApi.storeVaultSecret(
        secretKeyInput.trim(),
        secretPlaintextInput
      );
      setSecretPlaintextInput("");
      await loadVaultStatus();
      showNotice(
        "success",
        `Encrypted secret '${secretKeyInput.trim()}' stored in vault.`
      );
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setBusySecretOp(null);
    }
  };

  const handleReadSecret = async () => {
    if (!secretKeyInput.trim()) {
      showNotice("error", "Secret key name is required.");
      return;
    }
    setBusySecretOp("read");
    setSecretReadNotFound(false);
    try {
      const value = await ledgerApi.readVaultSecret(secretKeyInput.trim());
      if (value === null) {
        setSecretReadResult(null);
        setSecretReadNotFound(true);
        showNotice(
          "info",
          `No secret found for key '${secretKeyInput.trim()}'.`
        );
      } else {
        setSecretReadResult(value);
        setShowReadSecret(false);
        showNotice(
          "success",
          `Decrypted '${secretKeyInput.trim()}' successfully.`
        );
      }
    } catch (err) {
      setSecretReadResult(null);
      showNotice("error", errText(err));
    } finally {
      setBusySecretOp(null);
    }
  };

  // ── Off-site backup handlers ──
  const resetTargetForm = () => {
    setEditingTargetId(null);
    setTargetName("");
    setTargetType("LOCAL_NAS");
    setEndpointUrl("");
    setBucketOrPath("");
    setRegion("us-east-1");
    setAccessKey("");
    setSecretKey("");
    setBackupPassphrase("");
    setRetentionCount(7);
    setScheduleFrequency("DAILY");
    setTargetEnabled(true);
    setSavedSecretMask(null);
    setSavedPassphraseMask(null);
  };

  const handleEditTarget = (t: OffsiteBackupTargetSummary) => {
    setEditingTargetId(t.id);
    setTargetName(t.name);
    const normalizedType =
      t.target_type === "WEBDAV" || t.target_type === "S3_COMPAT"
        ? t.target_type
        : "LOCAL_NAS";
    setTargetType(normalizedType);
    setEndpointUrl(t.endpoint_url);
    setBucketOrPath(t.bucket_or_path);
    setRegion(t.region || "us-east-1");
    setAccessKey(t.access_key);
    setSecretKey("");
    setBackupPassphrase("");
    setRetentionCount(t.retention_count || 7);
    setScheduleFrequency(t.schedule_frequency || "DAILY");
    setTargetEnabled(t.enabled);
    setSavedSecretMask(t.has_secret_key ? t.secret_key_masked : null);
    setSavedPassphraseMask(
      t.has_backup_passphrase ? t.backup_passphrase_masked : null
    );
  };

  const handlePickLocalBackupDir = async () => {
    try {
      const picked = await ledgerApi.pickDirectory(
        bucketOrPath || undefined,
        "Select Local or NAS Backup Directory"
      );
      if (picked) {
        setBucketOrPath(picked);
      }
    } catch (err) {
      showNotice("error", `Directory picker failed: ${errText(err)}`);
    }
  };

  const handleSaveTarget = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!targetName.trim()) {
      showNotice("error", "Target name is required.");
      return;
    }
    if (!bucketOrPath.trim() && targetType !== "WEBDAV") {
      showNotice(
        "error",
        targetType === "S3_COMPAT"
          ? "S3 bucket name is required."
          : "Local / NAS directory path is required."
      );
      return;
    }
    if (
      (targetType === "WEBDAV" || targetType === "S3_COMPAT") &&
      !endpointUrl.trim()
    ) {
      showNotice("error", `Endpoint URL is required for ${targetType}.`);
      return;
    }

    setSavingTarget(true);
    try {
      await ledgerApi.upsertOffsiteBackupTarget({
        id: editingTargetId,
        name: targetName.trim(),
        target_type: targetType,
        endpoint_url: endpointUrl.trim() || null,
        bucket_or_path: bucketOrPath.trim(),
        region: region.trim() || null,
        access_key: accessKey.trim() || null,
        secret_key: secretKey.trim() ? secretKey : null,
        backup_passphrase: backupPassphrase.trim() ? backupPassphrase : null,
        retention_count: Math.max(1, Number(retentionCount) || 7),
        schedule_frequency: scheduleFrequency,
        enabled: targetEnabled,
      });
      await Promise.all([loadBackups(), loadAuthAndAudit()]);
      showNotice(
        "success",
        editingTargetId
          ? `Updated backup target '${targetName.trim()}'.`
          : `Created backup target '${targetName.trim()}'.`
      );
      resetTargetForm();
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setSavingTarget(false);
    }
  };

  const handleDeleteTarget = async (target: OffsiteBackupTargetSummary) => {
    setDeletingTargetId(target.id);
    try {
      await ledgerApi.deleteOffsiteBackupTarget(target.id);
      if (editingTargetId === target.id) {
        resetTargetForm();
      }
      await Promise.all([loadBackups(), loadAuthAndAudit()]);
      showNotice("info", `Deleted backup target '${target.name}'.`);
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setDeletingTargetId(null);
    }
  };

  const handleRunBackupNow = async (target: OffsiteBackupTargetSummary) => {
    setRunningTargetId(target.id);
    try {
      const record = await ledgerApi.runOffsiteEncryptedBackup(target.id);
      await loadBackups();
      if (record.status === "SUCCESS") {
        showNotice(
          "success",
          `Backup succeeded: ${record.file_name} (${formatBytes(record.size_bytes)})`
        );
      } else {
        showNotice(
          "error",
          `Backup failed for '${target.name}': ${record.message}`
        );
      }
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setRunningTargetId(null);
    }
  };

  const handleRestoreFromFile = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!restoreFilePath.trim()) {
      showNotice("error", "Path to the .ledger.enc file is required.");
      return;
    }
    if (!restorePassphrase) {
      showNotice("error", "Backup decryption passphrase is required.");
      return;
    }
    if (!restoreConfirmed) {
      showNotice(
        "error",
        "Confirm the restore warning checkbox before importing."
      );
      return;
    }
    setRestoringBackup(true);
    try {
      const result = await ledgerApi.restoreFromOffsiteBackupFile(
        restoreFilePath.trim(),
        restorePassphrase
      );
      setRestorePassphrase("");
      setRestoreConfirmed(false);
      await loadAuthAndAudit();
      if (onDataChanged) {
        await onDataChanged();
      }
      showNotice(
        "success",
        `Restored archive: ${result.imported_accounts} accounts, ${result.imported_customers} customers, ${result.imported_vendors} vendors, ${result.imported_items} items, ${result.imported_journal_entries} journal entries (${result.skipped_duplicates} duplicate(s) skipped).`
      );
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setRestoringBackup(false);
    }
  };

  // ── RBAC Auth handlers ──
  const handleSignIn = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!signInUsername.trim() || !signInPassword) {
      showNotice("error", "Enter both username and password.");
      return;
    }
    setSigningIn(true);
    try {
      const session = await ledgerApi.signInAppUser(
        signInUsername.trim(),
        signInPassword
      );
      setSignInPassword("");
      setActiveUser(session);
      onAuthChanged?.(session);
      await loadAuthAndAudit();
      showNotice(
        "success",
        `Signed in as ${session.username} (${session.role}).`
      );
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setSigningIn(false);
    }
  };

  const handleSignOut = async () => {
    setSigningOut(true);
    try {
      await ledgerApi.signOutAppUser();
      setActiveUser(null);
      onAuthChanged?.(null);
      await loadAuthAndAudit();
      showNotice("info", "Signed out active user session.");
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setSigningOut(false);
    }
  };

  const handleCreateUser = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newUsername.trim()) return;
    setCreatingUser(true);
    try {
      const created = await ledgerApi.createAppUser(
        newUsername.trim(),
        newUserRole
      );
      setNewUsername("");
      await loadAuthAndAudit();
      showNotice(
        "success",
        `Created user '${created.username}' (${created.role}). Set a password to enable sign-in.`
      );
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setCreatingUser(false);
    }
  };

  const handleSetUserPassword = async (e: React.FormEvent, user: AppUserProfile) => {
    e.preventDefault();
    if (!newUserPassword.trim()) {
      showNotice("error", "Password cannot be empty.");
      return;
    }
    setSettingPassword(true);
    try {
      await ledgerApi.setAppUserPassword(user.id, newUserPassword);
      setPasswordTargetUserId(null);
      setNewUserPassword("");
      showNotice("success", `Password updated for '${user.username}'.`);
      await loadAuthAndAudit();
    } catch (err) {
      showNotice("error", errText(err));
    } finally {
      setSettingPassword(false);
    }
  };

  const vaultBadge = vaultStatus?.configured
    ? vaultStatus.unlocked
      ? {
          label: "Unlocked",
          classes:
            "border-emerald-500/40 bg-emerald-500/15 text-emerald-300",
          Icon: ShieldCheck,
        }
      : {
          label: "Locked",
          classes: "border-amber-500/40 bg-amber-500/15 text-amber-300",
          Icon: Lock,
        }
    : {
        label: "Not Configured",
        classes: "border-slate-700 bg-slate-800 text-slate-300",
        Icon: ShieldAlert,
      };

  const VaultBadgeIcon = vaultBadge.Icon;

  return (
    <div className="space-y-5 text-slate-100">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-slate-800 bg-slate-900/90 px-5 py-4">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-emerald-500/30 bg-emerald-500/15 text-emerald-400">
            <Shield className="h-5 w-5" />
          </div>
          <div>
            <h1 className="text-base font-bold text-white">
              Security, Off-Site Backups & RBAC Auth
            </h1>
            <p className="text-xs text-slate-400">
              AES-256 encrypted secret vault, zero-trust off-site backups, and
              attributed user audit logs.
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          {activeUser && (
            <div className="inline-flex items-center gap-2 rounded-full border border-slate-700 bg-slate-950 px-3 py-1 text-xs">
              <UserCheck className="h-3.5 w-3.5 text-emerald-400" />
              <span className="font-semibold text-slate-200">
                {activeUser.username}
              </span>
              <span
                className={`rounded-full border px-1.5 py-0.5 text-[10px] font-semibold ${roleBadgeClasses(
                  activeUser.role
                )}`}
              >
                {activeUser.role}
              </span>
            </div>
          )}
          <button
            type="button"
            onClick={() => void refreshAll()}
            disabled={loading}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-800 disabled:opacity-50 cursor-pointer"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`}
            />
            Refresh
          </button>
        </div>
      </div>

      {/* Sub-Tab Bar */}
      <div className="inline-flex flex-wrap gap-1.5 rounded-xl border border-slate-800 bg-slate-900 p-1">
        {(
          [
            {
              id: "vault" as SecuritySubTab,
              label: "Passphrase & At-Rest Vault",
              Icon: KeyRound,
            },
            {
              id: "backups" as SecuritySubTab,
              label: "Off-Site Encrypted Backups",
              Icon: CloudUpload,
            },
            {
              id: "auth" as SecuritySubTab,
              label: "RBAC Sign-In & Audit Attribution",
              Icon: Users,
            },
          ] as const
        ).map(({ id, label, Icon }) => {
          const isActive = activeTab === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => {
                setActiveTab(id);
                setNotice(null);
              }}
              className={`inline-flex items-center gap-2 rounded-lg px-3.5 py-2 text-xs font-semibold transition cursor-pointer ${
                isActive
                  ? "bg-emerald-500 text-slate-950 shadow-sm"
                  : "text-slate-300 hover:bg-slate-800 hover:text-white"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {label}
            </button>
          );
        })}
      </div>

      {/* Notice / Toast Banner */}
      {notice && (
        <div
          className={`flex items-start justify-between gap-3 rounded-xl border px-4 py-3 text-xs ${
            notice.kind === "success"
              ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-200"
              : notice.kind === "error"
              ? "border-rose-500/35 bg-rose-500/10 text-rose-200"
              : "border-sky-500/35 bg-sky-500/10 text-sky-200"
          }`}
        >
          <div className="flex items-start gap-2">
            {notice.kind === "success" ? (
              <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-400" />
            ) : notice.kind === "error" ? (
              <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-rose-400" />
            ) : (
              <Shield className="mt-0.5 h-4 w-4 shrink-0 text-sky-400" />
            )}
            <span>{notice.message}</span>
          </div>
          <button
            type="button"
            onClick={() => setNotice(null)}
            className="text-slate-400 hover:text-white cursor-pointer"
            aria-label="Dismiss message"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* ────────────────────── TAB 1: PASSPHRASE & VAULT ────────────────────── */}
      {activeTab === "vault" && (
        <div className="space-y-4">
          {/* Live Status Banner */}
          <div className="grid grid-cols-1 gap-3 rounded-2xl border border-slate-800 bg-slate-900 p-4 md:grid-cols-4">
            <div className="flex items-center gap-3">
              <div
                className={`flex h-10 w-10 items-center justify-center rounded-xl border ${vaultBadge.classes}`}
              >
                <VaultBadgeIcon className="h-5 w-5" />
              </div>
              <div>
                <div className="text-[11px] uppercase tracking-wider text-slate-400">
                  Vault Status
                </div>
                <div className="text-sm font-bold text-white">
                  {vaultBadge.label}
                </div>
              </div>
            </div>

            <div className="rounded-xl border border-slate-800 bg-slate-950/70 px-3.5 py-2.5">
              <div className="text-[11px] uppercase tracking-wider text-slate-400">
                Encrypted Secrets
              </div>
              <div className="mt-0.5 text-lg font-bold font-mono text-white">
                {vaultStatus?.encrypted_secret_count ?? 0}
              </div>
            </div>

            <div className="rounded-xl border border-slate-800 bg-slate-950/70 px-3.5 py-2.5">
              <div className="text-[11px] uppercase tracking-wider text-slate-400">
                Idle Auto-Lock
              </div>
              <div className="mt-0.5 text-lg font-bold font-mono text-white">
                {vaultStatus?.idle_timeout_minutes ?? 15} min
              </div>
            </div>

            <div className="flex items-center justify-between rounded-xl border border-slate-800 bg-slate-950/70 px-3.5 py-2.5">
              <div>
                <div className="text-[11px] uppercase tracking-wider text-slate-400">
                  At-Rest Encryption
                </div>
                <div className="mt-0.5 text-sm font-semibold text-slate-200">
                  {vaultStatus?.encrypt_secrets_at_rest
                    ? "Enabled"
                    : "Disabled"}
                </div>
              </div>
              {vaultStatus?.configured && vaultStatus.unlocked && (
                <button
                  type="button"
                  onClick={() => void handleLockVault()}
                  disabled={lockingVault}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/15 px-3 py-1.5 text-xs font-semibold text-amber-200 hover:bg-amber-500/25 disabled:opacity-50 cursor-pointer"
                >
                  {lockingVault ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Lock className="h-3.5 w-3.5" />
                  )}
                  Lock Now
                </button>
              )}
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            {/* Configure / Rotate Master Passphrase */}
            <form
              onSubmit={(e) => void handleConfigureVault(e)}
              className="space-y-4 rounded-2xl border border-slate-800 bg-slate-900 p-5"
            >
              <div>
                <h2 className="text-sm font-bold text-white">
                  {vaultStatus?.configured
                    ? "Rotate Master Passphrase & Vault Settings"
                    : "Configure Master Passphrase"}
                </h2>
                <p className="mt-1 text-xs text-slate-400">
                  Derives an AES-256 vault key with PBKDF2-HMAC-SHA256
                  (120,000 iterations).
                  {vaultStatus?.configured &&
                    !vaultStatus.unlocked &&
                    (vaultStatus.encrypted_secret_count ?? 0) > 0 && (
                      <span className="ml-1 text-amber-300">
                        Unlock the vault first so existing secrets can be
                        re-encrypted.
                      </span>
                    )}
                </p>
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label className="space-y-1 text-xs">
                  <span className="font-medium text-slate-300">
                    New Master Passphrase
                  </span>
                  <input
                    type="password"
                    value={passphraseInput}
                    onChange={(e) => setPassphraseInput(e.target.value)}
                    placeholder="Enter strong passphrase..."
                    className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                  />
                </label>
                <label className="space-y-1 text-xs">
                  <span className="font-medium text-slate-300">
                    Confirm Passphrase
                  </span>
                  <input
                    type="password"
                    value={confirmPassphrase}
                    onChange={(e) => setConfirmPassphrase(e.target.value)}
                    placeholder="Re-enter passphrase..."
                    className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                  />
                </label>
              </div>

              <div className="space-y-1.5">
                <div className="flex items-center justify-between text-xs">
                  <span className="font-medium text-slate-300">
                    Idle Auto-Lock Timeout
                  </span>
                  <span className="font-mono font-semibold text-emerald-300">
                    {idleTimeoutMinutes} min
                  </span>
                </div>
                <input
                  type="range"
                  min={5}
                  max={60}
                  step={1}
                  value={idleTimeoutMinutes}
                  onChange={(e) =>
                    setIdleTimeoutMinutes(Number(e.target.value))
                  }
                  className="w-full accent-emerald-500 cursor-pointer"
                />
                <div className="flex justify-between text-[10px] text-slate-500">
                  <span>5 min</span>
                  <span>30 min</span>
                  <span>60 min</span>
                </div>
              </div>

              <label className="flex items-start gap-2.5 rounded-xl border border-slate-800 bg-slate-950/60 p-3 text-xs cursor-pointer">
                <input
                  type="checkbox"
                  checked={encryptSecretsAtRest}
                  onChange={(e) => setEncryptSecretsAtRest(e.target.checked)}
                  className="mt-0.5 accent-emerald-500"
                />
                <span>
                  <span className="block font-semibold text-slate-200">
                    Encrypt Secrets at Rest
                  </span>
                  <span className="text-[11px] text-slate-400">
                    Store sensitive credentials and API tokens encrypted under
                    the unlocked vault key.
                  </span>
                </span>
              </label>

              <button
                type="submit"
                disabled={savingVaultConfig}
                className="inline-flex items-center gap-2 rounded-xl bg-emerald-500 px-4 py-2 text-xs font-bold text-slate-950 hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
              >
                {savingVaultConfig ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <KeyRound className="h-3.5 w-3.5" />
                )}
                {vaultStatus?.configured
                  ? "Rotate Passphrase & Save"
                  : "Enable Passphrase Vault"}
              </button>
            </form>

            {/* Unlock / Lock / Disable Controls */}
            <div className="space-y-4">
              <form
                onSubmit={(e) => void handleUnlockVault(e)}
                className="space-y-3 rounded-2xl border border-slate-800 bg-slate-900 p-5"
              >
                <div className="flex items-center justify-between">
                  <h2 className="text-sm font-bold text-white">
                    Unlock / Lock Vault Session
                  </h2>
                  {vaultStatus?.configured && vaultStatus.unlocked && (
                    <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2 py-0.5 text-[10px] font-semibold text-emerald-300">
                      <Unlock className="h-3 w-3" /> Active
                    </span>
                  )}
                </div>
                <p className="text-xs text-slate-400">
                  Unlocking loads the derived key into memory only. Locking
                  immediately zeroizes it.
                </p>
                <div className="flex gap-2">
                  <input
                    type="password"
                    value={unlockInput}
                    onChange={(e) => setUnlockInput(e.target.value)}
                    disabled={!vaultStatus?.configured}
                    placeholder={
                      vaultStatus?.configured
                        ? "Enter master passphrase..."
                        : "Configure a passphrase first"
                    }
                    className="flex-1 rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-white disabled:opacity-50 focus:border-emerald-500/70 focus:outline-none"
                  />
                  <button
                    type="submit"
                    disabled={
                      unlockingVault ||
                      !vaultStatus?.configured ||
                      !unlockInput.trim()
                    }
                    className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-3.5 py-2 text-xs font-bold text-slate-950 hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
                  >
                    {unlockingVault ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Unlock className="h-3.5 w-3.5" />
                    )}
                    Unlock
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleLockVault()}
                    disabled={lockingVault || !vaultStatus?.unlocked}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs font-semibold text-slate-200 hover:bg-slate-800 disabled:opacity-50 cursor-pointer"
                  >
                    <Lock className="h-3.5 w-3.5" />
                    Lock
                  </button>
                </div>
              </form>

              <form
                onSubmit={(e) => void handleDisableVault(e)}
                className="space-y-3 rounded-2xl border border-rose-500/25 bg-slate-900 p-5"
              >
                <div className="flex items-center gap-2">
                  <ShieldOff className="h-4 w-4 text-rose-400" />
                  <h2 className="text-sm font-bold text-white">
                    Disable Master Passphrase
                  </h2>
                </div>
                <p className="text-xs text-slate-400">
                  Requires your current master passphrase. Removes the vault
                  lock configuration from this company file.
                </p>
                <div className="flex gap-2">
                  <input
                    type="password"
                    value={disablePassphraseInput}
                    onChange={(e) => setDisablePassphraseInput(e.target.value)}
                    disabled={!vaultStatus?.configured}
                    placeholder="Current master passphrase..."
                    className="flex-1 rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-white disabled:opacity-50 focus:border-rose-500/70 focus:outline-none"
                  />
                  <button
                    type="submit"
                    disabled={
                      disablingVault ||
                      !vaultStatus?.configured ||
                      !disablePassphraseInput.trim()
                    }
                    className="inline-flex items-center gap-1.5 rounded-lg border border-rose-500/40 bg-rose-500/15 px-3.5 py-2 text-xs font-semibold text-rose-200 hover:bg-rose-500/25 disabled:opacity-50 cursor-pointer"
                  >
                    {disablingVault && (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    )}
                    Disable
                  </button>
                </div>
              </form>
            </div>
          </div>

          {/* Quick Secret Vault Inspector / Tester */}
          <div className="space-y-3 rounded-2xl border border-slate-800 bg-slate-900 p-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-sm font-bold text-white">
                  Secret Vault Inspector & Round-Trip Tester
                </h2>
                <p className="text-xs text-slate-400">
                  Store and read back a named secret to verify at-rest AES-256
                  encryption while the vault is unlocked.
                </p>
              </div>
              {!vaultStatus?.unlocked && (
                <span className="inline-flex items-center gap-1.5 rounded-full border border-amber-500/35 bg-amber-500/10 px-2.5 py-1 text-[11px] font-medium text-amber-300">
                  <Lock className="h-3 w-3" />
                  Unlock vault to encrypt or decrypt secrets
                </span>
              )}
            </div>

            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
              <label className="space-y-1 text-xs">
                <span className="font-medium text-slate-300">Secret Key</span>
                <input
                  type="text"
                  value={secretKeyInput}
                  onChange={(e) => setSecretKeyInput(e.target.value)}
                  placeholder="e.g., demo.api_token"
                  className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                />
              </label>
              <label className="space-y-1 text-xs">
                <span className="font-medium text-slate-300">
                  Plaintext Value (for Store)
                </span>
                <input
                  type="password"
                  value={secretPlaintextInput}
                  onChange={(e) => setSecretPlaintextInput(e.target.value)}
                  placeholder="Enter secret value to encrypt..."
                  className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                />
              </label>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => void handleStoreSecret()}
                disabled={busySecretOp !== null || !secretKeyInput.trim()}
                className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-3.5 py-2 text-xs font-bold text-slate-950 hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
              >
                {busySecretOp === "store" ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Lock className="h-3.5 w-3.5" />
                )}
                Store Encrypted Secret
              </button>
              <button
                type="button"
                onClick={() => void handleReadSecret()}
                disabled={busySecretOp !== null || !secretKeyInput.trim()}
                className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-950 px-3.5 py-2 text-xs font-semibold text-slate-200 hover:bg-slate-800 disabled:opacity-50 cursor-pointer"
              >
                {busySecretOp === "read" ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Unlock className="h-3.5 w-3.5" />
                )}
                Read & Decrypt Secret
              </button>
            </div>

            {(secretReadResult !== null || secretReadNotFound) && (
              <div className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-950 px-3.5 py-2.5 text-xs">
                <div className="min-w-0">
                  <div className="text-[10px] uppercase tracking-wider text-slate-400">
                    Decrypted Value ({secretKeyInput.trim()})
                  </div>
                  {secretReadNotFound ? (
                    <div className="mt-0.5 text-slate-400">
                      No secret stored under this key.
                    </div>
                  ) : (
                    <div className="mt-0.5 break-all font-mono text-emerald-300">
                      {showReadSecret
                        ? secretReadResult
                        : "•".repeat(Math.min(24, secretReadResult?.length ?? 8))}
                    </div>
                  )}
                </div>
                {secretReadResult !== null && (
                  <button
                    type="button"
                    onClick={() => setShowReadSecret((v) => !v)}
                    className="inline-flex items-center gap-1 rounded-lg border border-slate-700 px-2.5 py-1 text-[11px] text-slate-300 hover:bg-slate-800 cursor-pointer"
                  >
                    {showReadSecret ? (
                      <>
                        <EyeOff className="h-3.5 w-3.5" /> Hide
                      </>
                    ) : (
                      <>
                        <Eye className="h-3.5 w-3.5" /> Reveal
                      </>
                    )}
                  </button>
                )}
              </div>
            )}
          </div>
        </div>
      )}

      {/* ────────────────────── TAB 2: OFF-SITE BACKUPS ────────────────────── */}
      {activeTab === "backups" && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
            {/* Target Form */}
            <form
              onSubmit={(e) => void handleSaveTarget(e)}
              className="space-y-3.5 rounded-2xl border border-slate-800 bg-slate-900 p-5 xl:col-span-5"
            >
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-bold text-white">
                  {editingTargetId
                    ? "Edit Backup Target"
                    : "Add Off-Site Backup Target"}
                </h2>
                {editingTargetId && (
                  <button
                    type="button"
                    onClick={resetTargetForm}
                    className="text-xs text-slate-400 hover:text-white cursor-pointer"
                  >
                    Cancel Edit
                  </button>
                )}
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label className="space-y-1 text-xs sm:col-span-2">
                  <span className="font-medium text-slate-300">
                    Target Name
                  </span>
                  <input
                    type="text"
                    value={targetName}
                    onChange={(e) => setTargetName(e.target.value)}
                    placeholder="e.g., Office Synology NAS or Backblaze B2"
                    className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                  />
                </label>

                <label className="space-y-1 text-xs sm:col-span-2">
                  <span className="font-medium text-slate-300">
                    Storage Provider
                  </span>
                  <div className="grid grid-cols-3 gap-1.5">
                    {(
                      [
                        { id: "LOCAL_NAS", label: "Local / NAS", Icon: HardDrive },
                        { id: "WEBDAV", label: "WebDAV", Icon: Server },
                        { id: "S3_COMPAT", label: "S3 / B2 / R2", Icon: CloudUpload },
                      ] as const
                    ).map(({ id, label, Icon }) => (
                      <button
                        key={id}
                        type="button"
                        onClick={() => setTargetType(id)}
                        className={`inline-flex items-center justify-center gap-1.5 rounded-lg border px-2 py-2 text-[11px] font-semibold cursor-pointer ${
                          targetType === id
                            ? "border-emerald-500/50 bg-emerald-500/15 text-emerald-300"
                            : "border-slate-700 bg-slate-950 text-slate-300 hover:bg-slate-800"
                        }`}
                      >
                        <Icon className="h-3.5 w-3.5" />
                        {label}
                      </button>
                    ))}
                  </div>
                </label>

                {(targetType === "WEBDAV" || targetType === "S3_COMPAT") && (
                  <label className="space-y-1 text-xs sm:col-span-2">
                    <span className="font-medium text-slate-300">
                      {targetType === "WEBDAV"
                        ? "WebDAV Endpoint URL"
                        : "S3-Compatible Endpoint URL"}
                    </span>
                    <input
                      type="text"
                      value={endpointUrl}
                      onChange={(e) => setEndpointUrl(e.target.value)}
                      placeholder={
                        targetType === "WEBDAV"
                          ? "https://cloud.example.com/remote.php/dav/files/user"
                          : "https://s3.us-west-004.backblazeb2.com"
                      }
                      className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                    />
                  </label>
                )}

                <label className="space-y-1 text-xs sm:col-span-2">
                  <span className="font-medium text-slate-300">
                    {targetType === "LOCAL_NAS"
                      ? "Local / NAS Directory Path"
                      : targetType === "WEBDAV"
                      ? "Remote Subdirectory (optional)"
                      : "Bucket Name"}
                  </span>
                  <div className="flex gap-2">
                    <input
                      type="text"
                      value={bucketOrPath}
                      onChange={(e) => setBucketOrPath(e.target.value)}
                      placeholder={
                        targetType === "LOCAL_NAS"
                          ? "/mnt/nas/ledger-backups"
                          : targetType === "WEBDAV"
                          ? "backups/ledger"
                          : "my-company-ledger-backups"
                      }
                      className="flex-1 rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                    />
                    {targetType === "LOCAL_NAS" && (
                      <button
                        type="button"
                        onClick={() => void handlePickLocalBackupDir()}
                        className="inline-flex items-center gap-1 rounded-lg border border-slate-700 bg-slate-950 px-2.5 py-2 text-xs text-slate-200 hover:bg-slate-800 cursor-pointer"
                        title="Browse directory"
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>
                </label>

                {targetType === "S3_COMPAT" && (
                  <label className="space-y-1 text-xs">
                    <span className="font-medium text-slate-300">Region</span>
                    <input
                      type="text"
                      value={region}
                      onChange={(e) => setRegion(e.target.value)}
                      placeholder="us-east-1"
                      className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                    />
                  </label>
                )}

                {(targetType === "WEBDAV" || targetType === "S3_COMPAT") && (
                  <>
                    <label
                      className={`space-y-1 text-xs ${
                        targetType === "WEBDAV" ? "sm:col-span-2" : ""
                      }`}
                    >
                      <span className="font-medium text-slate-300">
                        {targetType === "WEBDAV"
                          ? "Basic Auth Username"
                          : "Access Key ID"}
                      </span>
                      <input
                        type="text"
                        value={accessKey}
                        onChange={(e) => setAccessKey(e.target.value)}
                        placeholder={
                          targetType === "WEBDAV" ? "username" : "AKIA..."
                        }
                        className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                      />
                    </label>
                    <label className="space-y-1 text-xs sm:col-span-2">
                      <span className="flex items-center justify-between font-medium text-slate-300">
                        <span>
                          {targetType === "WEBDAV"
                            ? "Basic Auth Password"
                            : "Secret Access Key"}
                        </span>
                        {savedSecretMask && (
                          <span className="font-mono text-[10px] text-emerald-300">
                            Saved: {savedSecretMask}
                          </span>
                        )}
                      </span>
                      <input
                        type="password"
                        value={secretKey}
                        onChange={(e) => setSecretKey(e.target.value)}
                        placeholder={
                          savedSecretMask
                            ? "Leave blank to keep existing"
                            : "Enter secret..."
                        }
                        className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                      />
                    </label>
                  </>
                )}

                <label className="space-y-1 text-xs sm:col-span-2">
                  <span className="flex items-center justify-between font-medium text-slate-300">
                    <span>Backup Encryption Passphrase</span>
                    {savedPassphraseMask && (
                      <span className="font-mono text-[10px] text-emerald-300">
                        Saved: {savedPassphraseMask}
                      </span>
                    )}
                  </span>
                  <input
                    type="password"
                    value={backupPassphrase}
                    onChange={(e) => setBackupPassphrase(e.target.value)}
                    placeholder={
                      savedPassphraseMask
                        ? "Leave blank to keep existing"
                        : "Passphrase used to encrypt .ledger.enc"
                    }
                    className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                  />
                </label>

                <label className="space-y-1 text-xs">
                  <span className="font-medium text-slate-300">
                    Retention Count
                  </span>
                  <input
                    type="number"
                    min={1}
                    max={365}
                    value={retentionCount}
                    onChange={(e) => setRetentionCount(Number(e.target.value))}
                    className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                  />
                </label>

                <label className="space-y-1 text-xs">
                  <span className="font-medium text-slate-300">
                    Schedule Frequency
                  </span>
                  <select
                    value={scheduleFrequency}
                    onChange={(e) => setScheduleFrequency(e.target.value)}
                    className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                  >
                    {SCHEDULE_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {opt.label}
                      </option>
                    ))}
                  </select>
                </label>
              </div>

              <label className="flex items-center gap-2 text-xs text-slate-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={targetEnabled}
                  onChange={(e) => setTargetEnabled(e.target.checked)}
                  className="accent-emerald-500"
                />
                Target enabled for scheduled & manual backups
              </label>

              <button
                type="submit"
                disabled={savingTarget}
                className="w-full inline-flex items-center justify-center gap-1.5 rounded-xl bg-emerald-500 px-4 py-2 text-xs font-bold text-slate-950 hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
              >
                {savingTarget ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Plus className="h-3.5 w-3.5" />
                )}
                {editingTargetId ? "Save Target Changes" : "Create Backup Target"}
              </button>
            </form>

            {/* Saved Targets & Restore */}
            <div className="space-y-4 xl:col-span-7">
              <div className="rounded-2xl border border-slate-800 bg-slate-900 p-5">
                <div className="mb-3 flex items-center justify-between">
                  <h2 className="text-sm font-bold text-white">
                    Configured Backup Targets ({targets.length})
                  </h2>
                </div>

                {targets.length === 0 ? (
                  <div className="rounded-xl border border-dashed border-slate-700 bg-slate-950/50 px-4 py-8 text-center text-xs text-slate-400">
                    No off-site backup targets configured yet. Add a Local/NAS,
                    WebDAV, or S3-compatible target on the left.
                  </div>
                ) : (
                  <div className="space-y-2.5">
                    {targets.map((t) => (
                      <div
                        key={t.id}
                        className="rounded-xl border border-slate-800 bg-slate-950/70 p-3.5"
                      >
                        <div className="flex flex-wrap items-start justify-between gap-2">
                          <div className="min-w-0 space-y-1">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="text-xs font-bold text-white">
                                {t.name}
                              </span>
                              <span className="rounded-full border border-sky-500/30 bg-sky-500/10 px-2 py-0.5 text-[10px] font-semibold text-sky-300">
                                {targetTypeLabel(t.target_type)}
                              </span>
                              <span
                                className={`rounded-full border px-2 py-0.5 text-[10px] font-semibold ${
                                  t.enabled
                                    ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-300"
                                    : "border-slate-700 bg-slate-800 text-slate-400"
                                }`}
                              >
                                {t.enabled ? "Enabled" : "Disabled"}
                              </span>
                              {t.last_status && (
                                <span
                                  className={`rounded-full border px-2 py-0.5 text-[10px] font-semibold ${
                                    t.last_status === "SUCCESS"
                                      ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-300"
                                      : "border-rose-500/30 bg-rose-500/10 text-rose-300"
                                  }`}
                                >
                                  Last: {t.last_status}
                                </span>
                              )}
                            </div>

                            <div className="truncate font-mono text-[11px] text-slate-400">
                              {t.endpoint_url ? `${t.endpoint_url} / ` : ""}
                              {t.bucket_or_path || "/"}
                              {t.target_type === "S3_COMPAT" && t.region
                                ? ` (${t.region})`
                                : ""}
                            </div>

                            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[10px] text-slate-400">
                              <span>
                                Schedule:{" "}
                                <strong className="text-slate-200">
                                  {t.schedule_frequency}
                                </strong>
                              </span>
                              <span>
                                Keep:{" "}
                                <strong className="text-slate-200">
                                  {t.retention_count}
                                </strong>
                              </span>
                              {t.has_backup_passphrase && (
                                <span className="font-mono text-emerald-300">
                                  Passphrase: {t.backup_passphrase_masked}
                                </span>
                              )}
                              {t.has_secret_key && (
                                <span className="font-mono text-sky-300">
                                  Secret: {t.secret_key_masked}
                                </span>
                              )}
                              <span>
                                Last run: {formatTimestamp(t.last_backup_at)}
                              </span>
                            </div>
                          </div>

                          <div className="flex items-center gap-1.5">
                            <button
                              type="button"
                              onClick={() => void handleRunBackupNow(t)}
                              disabled={runningTargetId === t.id}
                              className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-3 py-1.5 text-[11px] font-bold text-slate-950 hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
                            >
                              {runningTargetId === t.id ? (
                                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                              ) : (
                                <Play className="h-3.5 w-3.5" />
                              )}
                              Run Encrypted Backup Now
                            </button>
                            <button
                              type="button"
                              onClick={() => handleEditTarget(t)}
                              className="rounded-lg border border-slate-700 bg-slate-900 p-1.5 text-slate-300 hover:bg-slate-800 hover:text-white cursor-pointer"
                              title="Edit target"
                            >
                              <Pencil className="h-3.5 w-3.5" />
                            </button>
                            <button
                              type="button"
                              onClick={() => void handleDeleteTarget(t)}
                              disabled={deletingTargetId === t.id}
                              className="rounded-lg border border-rose-500/30 bg-rose-500/10 p-1.5 text-rose-300 hover:bg-rose-500/20 disabled:opacity-50 cursor-pointer"
                              title="Delete target"
                            >
                              {deletingTargetId === t.id ? (
                                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                              ) : (
                                <Trash2 className="h-3.5 w-3.5" />
                              )}
                            </button>
                          </div>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Restore from .ledger.enc */}
              <form
                onSubmit={(e) => void handleRestoreFromFile(e)}
                className="space-y-3 rounded-2xl border border-amber-500/25 bg-slate-900 p-5"
              >
                <div className="flex items-center gap-2">
                  <ArchiveRestore className="h-4 w-4 text-amber-400" />
                  <h2 className="text-sm font-bold text-white">
                    Restore from <code>.ledger.enc</code> File
                  </h2>
                </div>
                <div className="flex items-start gap-2 rounded-xl border border-amber-500/30 bg-amber-500/10 p-3 text-[11px] text-amber-200">
                  <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
                  <span>
                    Decrypting and restoring an archive imports accounts,
                    customers, vendors, items, and journal entries into the
                    active company file. Verify you selected the right file
                    before proceeding.
                  </span>
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <label className="space-y-1 text-xs">
                    <span className="font-medium text-slate-300">
                      Backup File Path (<code>.ledger.enc</code>)
                    </span>
                    <input
                      type="text"
                      value={restoreFilePath}
                      onChange={(e) => setRestoreFilePath(e.target.value)}
                      placeholder="/mnt/nas/ledger-backups/backup.ledger.enc"
                      className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-amber-500/70 focus:outline-none"
                    />
                  </label>
                  <label className="space-y-1 text-xs">
                    <span className="font-medium text-slate-300">
                      Backup Passphrase
                    </span>
                    <input
                      type="password"
                      value={restorePassphrase}
                      onChange={(e) => setRestorePassphrase(e.target.value)}
                      placeholder="Decryption passphrase..."
                      className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-white focus:border-amber-500/70 focus:outline-none"
                    />
                  </label>
                </div>

                <label className="flex items-center gap-2 text-xs text-slate-200 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={restoreConfirmed}
                    onChange={(e) => setRestoreConfirmed(e.target.checked)}
                    className="accent-amber-500"
                  />
                  I understand this imports decrypted archive records into the
                  currently open company file.
                </label>

                <button
                  type="submit"
                  disabled={
                    restoringBackup ||
                    !restoreConfirmed ||
                    !restoreFilePath.trim() ||
                    !restorePassphrase
                  }
                  className="inline-flex items-center gap-1.5 rounded-xl border border-amber-500/40 bg-amber-500/15 px-4 py-2 text-xs font-bold text-amber-200 hover:bg-amber-500/25 disabled:opacity-50 cursor-pointer"
                >
                  {restoringBackup ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <ArchiveRestore className="h-3.5 w-3.5" />
                  )}
                  Decrypt & Restore Archive
                </button>
              </form>
            </div>
          </div>

          {/* Backup Run History Table */}
          <div className="rounded-2xl border border-slate-800 bg-slate-900 p-5">
            <div className="mb-3 flex items-center gap-2">
              <History className="h-4 w-4 text-slate-400" />
              <h2 className="text-sm font-bold text-white">
                Backup Run History ({runs.length})
              </h2>
            </div>

            {runs.length === 0 ? (
              <div className="rounded-xl border border-dashed border-slate-700 bg-slate-950/50 px-4 py-6 text-center text-xs text-slate-400">
                No encrypted backup runs recorded yet.
              </div>
            ) : (
              <div className="overflow-x-auto rounded-xl border border-slate-800">
                <table className="w-full text-left text-xs">
                  <thead className="bg-slate-950 text-[10px] uppercase tracking-wider text-slate-400">
                    <tr>
                      <th className="px-3 py-2.5">Timestamp</th>
                      <th className="px-3 py-2.5">Target</th>
                      <th className="px-3 py-2.5">File Name</th>
                      <th className="px-3 py-2.5 text-right">Size</th>
                      <th className="px-3 py-2.5">SHA-256</th>
                      <th className="px-3 py-2.5">Status</th>
                      <th className="px-3 py-2.5">Message</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/80">
                    {runs.map((run) => (
                      <tr key={run.id} className="hover:bg-slate-800/40">
                        <td className="whitespace-nowrap px-3 py-2 font-mono text-[11px] text-slate-300">
                          {formatTimestamp(run.created_at)}
                        </td>
                        <td className="px-3 py-2 font-medium text-white">
                          {run.target_name}
                        </td>
                        <td className="px-3 py-2 font-mono text-[11px] text-slate-300">
                          {run.file_name}
                        </td>
                        <td className="whitespace-nowrap px-3 py-2 text-right font-mono text-[11px] text-slate-300">
                          {formatBytes(run.size_bytes)}
                        </td>
                        <td
                          className="whitespace-nowrap px-3 py-2 font-mono text-[11px] text-slate-400"
                          title={run.sha256}
                        >
                          {run.sha256 ? `${run.sha256.slice(0, 12)}…` : "—"}
                        </td>
                        <td className="whitespace-nowrap px-3 py-2">
                          <span
                            className={`rounded-full border px-2 py-0.5 text-[10px] font-semibold ${
                              run.status === "SUCCESS"
                                ? "border-emerald-500/35 bg-emerald-500/15 text-emerald-300"
                                : "border-rose-500/35 bg-rose-500/15 text-rose-300"
                            }`}
                          >
                            {run.status}
                          </span>
                        </td>
                        <td className="max-w-md truncate px-3 py-2 text-[11px] text-slate-300">
                          {run.message}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </div>
      )}

      {/* ────────────────────── TAB 3: RBAC AUTH & AUDIT ────────────────────── */}
      {activeTab === "auth" && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            {/* Active Signed-In User Card */}
            <div className="flex flex-col justify-between gap-4 rounded-2xl border border-slate-800 bg-slate-900 p-5">
              <div className="space-y-3">
                <div className="flex items-center justify-between">
                  <h2 className="text-sm font-bold text-white">
                    Active Signed-In User
                  </h2>
                  {activeUser ? (
                    <span
                      className={`rounded-full border px-2.5 py-0.5 text-[11px] font-semibold ${roleBadgeClasses(
                        activeUser.role
                      )}`}
                    >
                      {activeUser.role}
                    </span>
                  ) : (
                    <span className="rounded-full border border-slate-700 bg-slate-800 px-2.5 py-0.5 text-[11px] font-semibold text-slate-400">
                      Unauthenticated
                    </span>
                  )}
                </div>

                {activeUser ? (
                  <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-2">
                    <div className="flex items-center gap-3">
                      <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-emerald-500/30 bg-emerald-500/15 text-emerald-400">
                        <UserCheck className="h-5 w-5" />
                      </div>
                      <div>
                        <div className="text-sm font-bold text-white">
                          {activeUser.display_name || activeUser.username}
                        </div>
                        <div className="font-mono text-xs text-slate-400">
                          @{activeUser.username}
                        </div>
                      </div>
                    </div>
                    <div className="text-[11px] text-slate-400">
                      Signed in:{" "}
                      <span className="font-mono text-slate-200">
                        {formatTimestamp(activeUser.signed_in_at)}
                      </span>
                    </div>
                  </div>
                ) : (
                  <div className="rounded-xl border border-dashed border-slate-700 bg-slate-950/50 p-4 text-xs text-slate-400">
                    No user session is active. Sign in below to attribute future
                    audit log entries to your username and role.
                  </div>
                )}
              </div>

              {activeUser && (
                <button
                  type="button"
                  onClick={() => void handleSignOut()}
                  disabled={signingOut}
                  className="self-start inline-flex items-center gap-1.5 rounded-lg border border-rose-500/35 bg-rose-500/15 px-3.5 py-2 text-xs font-semibold text-rose-200 hover:bg-rose-500/25 disabled:opacity-50 cursor-pointer"
                >
                  {signingOut ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <ShieldOff className="h-3.5 w-3.5" />
                  )}
                  Sign Out
                </button>
              )}
            </div>

            {/* Sign In / Switch User Form */}
            <form
              onSubmit={(e) => void handleSignIn(e)}
              className="space-y-3.5 rounded-2xl border border-slate-800 bg-slate-900 p-5"
            >
              <div>
                <h2 className="text-sm font-bold text-white">
                  Sign In / Switch User
                </h2>
                <p className="mt-1 text-xs text-slate-400">
                  Authenticate with a user account that has a password set below.
                </p>
              </div>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label className="space-y-1 text-xs">
                  <span className="font-medium text-slate-300">Username</span>
                  <input
                    type="text"
                    value={signInUsername}
                    onChange={(e) => setSignInUsername(e.target.value)}
                    placeholder="e.g., jane_cpa"
                    className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                  />
                </label>
                <label className="space-y-1 text-xs">
                  <span className="font-medium text-slate-300">Password</span>
                  <input
                    type="password"
                    value={signInPassword}
                    onChange={(e) => setSignInPassword(e.target.value)}
                    placeholder="Enter user password..."
                    className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                  />
                </label>
              </div>
              <button
                type="submit"
                disabled={signingIn || !signInUsername.trim() || !signInPassword}
                className="inline-flex items-center gap-1.5 rounded-xl bg-emerald-500 px-4 py-2 text-xs font-bold text-slate-950 hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
              >
                {signingIn ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <UserCheck className="h-3.5 w-3.5" />
                )}
                {activeUser ? "Switch User" : "Sign In"}
              </button>
            </form>
          </div>

          {/* App Users & Inline Password Setup */}
          <div className="space-y-3 rounded-2xl border border-slate-800 bg-slate-900 p-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <Users className="h-4 w-4 text-slate-400" />
                <h2 className="text-sm font-bold text-white">
                  App Users ({appUsers.length})
                </h2>
              </div>
            </div>

            {/* Create User Shortcut */}
            <form
              onSubmit={(e) => void handleCreateUser(e)}
              className="flex flex-wrap items-center gap-2 rounded-xl border border-slate-800 bg-slate-950/60 p-3"
            >
              <input
                type="text"
                value={newUsername}
                onChange={(e) => setNewUsername(e.target.value)}
                placeholder="New username (e.g., alex_bookkeeper)"
                className="min-w-[200px] flex-1 rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs text-white focus:border-emerald-500/70 focus:outline-none"
              />
              <select
                value={newUserRole}
                onChange={(e) => setNewUserRole(e.target.value)}
                className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs text-white focus:border-emerald-500/70 focus:outline-none"
              >
                {ROLE_OPTIONS.map((r) => (
                  <option key={r.value} value={r.value}>
                    {r.label}
                  </option>
                ))}
              </select>
              <button
                type="submit"
                disabled={creatingUser || !newUsername.trim()}
                className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-3.5 py-1.5 text-xs font-bold text-slate-950 hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
              >
                {creatingUser ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <UserPlus className="h-3.5 w-3.5" />
                )}
                Create User
              </button>
            </form>

            {appUsers.length === 0 ? (
              <div className="rounded-xl border border-dashed border-slate-700 bg-slate-950/50 px-4 py-6 text-center text-xs text-slate-400">
                No app users found. Create your first user above.
              </div>
            ) : (
              <div className="divide-y divide-slate-800 rounded-xl border border-slate-800">
                {appUsers.map((u) => {
                  const isCurrent = activeUser?.user_id === u.id;
                  const isSetting = passwordTargetUserId === u.id;
                  return (
                    <div
                      key={u.id}
                      className="flex flex-col gap-2 px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
                    >
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-xs font-semibold text-white">
                          {u.username}
                        </span>
                        <span
                          className={`rounded-full border px-2 py-0.5 text-[10px] font-semibold ${roleBadgeClasses(
                            u.role
                          )}`}
                        >
                          {u.role}
                        </span>
                        {isCurrent && (
                          <span className="rounded-full border border-emerald-500/35 bg-emerald-500/10 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                            Signed In
                          </span>
                        )}
                        <span className="text-[11px] text-slate-500">
                          Added {formatTimestamp(u.created_at)}
                        </span>
                      </div>

                      {isSetting ? (
                        <form
                          onSubmit={(e) => void handleSetUserPassword(e, u)}
                          className="flex items-center gap-1.5"
                        >
                          <input
                            type="password"
                            autoFocus
                            value={newUserPassword}
                            onChange={(e) => setNewUserPassword(e.target.value)}
                            placeholder="New password..."
                            className="w-40 rounded-lg border border-slate-700 bg-slate-950 px-2.5 py-1 text-xs text-white focus:border-emerald-500/70 focus:outline-none"
                          />
                          <button
                            type="submit"
                            disabled={settingPassword || !newUserPassword.trim()}
                            className="rounded-lg bg-emerald-500 px-2.5 py-1 text-[11px] font-bold text-slate-950 hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
                          >
                            {settingPassword ? "Saving..." : "Save"}
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              setPasswordTargetUserId(null);
                              setNewUserPassword("");
                            }}
                            className="rounded-lg border border-slate-700 px-2 py-1 text-[11px] text-slate-300 hover:bg-slate-800 cursor-pointer"
                          >
                            Cancel
                          </button>
                        </form>
                      ) : (
                        <div className="flex items-center gap-2">
                          <button
                            type="button"
                            onClick={() => setSignInUsername(u.username)}
                            className="rounded-lg border border-slate-700 bg-slate-950 px-2.5 py-1 text-[11px] font-medium text-slate-300 hover:bg-slate-800 cursor-pointer"
                          >
                            Use for Sign-In
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              setPasswordTargetUserId(u.id);
                              setNewUserPassword("");
                            }}
                            className="inline-flex items-center gap-1 rounded-lg border border-sky-500/35 bg-sky-500/10 px-2.5 py-1 text-[11px] font-semibold text-sky-300 hover:bg-sky-500/20 cursor-pointer"
                          >
                            <KeyRound className="h-3 w-3" />
                            Set Password
                          </button>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          {/* Attributed Audit Trail Table */}
          <div className="rounded-2xl border border-slate-800 bg-slate-900 p-5">
            <div className="mb-3 flex items-center gap-2">
              <History className="h-4 w-4 text-slate-400" />
              <h2 className="text-sm font-bold text-white">
                Attributed Audit Trail ({auditLogs.length})
              </h2>
            </div>

            {auditLogs.length === 0 ? (
              <div className="rounded-xl border border-dashed border-slate-700 bg-slate-950/50 px-4 py-6 text-center text-xs text-slate-400">
                No audit entries recorded yet.
              </div>
            ) : (
              <div className="overflow-x-auto rounded-xl border border-slate-800">
                <table className="w-full text-left text-xs">
                  <thead className="bg-slate-950 text-[10px] uppercase tracking-wider text-slate-400">
                    <tr>
                      <th className="px-3 py-2.5">Timestamp</th>
                      <th className="px-3 py-2.5">Event Type</th>
                      <th className="px-3 py-2.5">Entity</th>
                      <th className="px-3 py-2.5">Summary</th>
                      <th className="px-3 py-2.5">Actor</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/80">
                    {auditLogs.map((entry) => (
                      <tr key={entry.id} className="hover:bg-slate-800/40">
                        <td className="whitespace-nowrap px-3 py-2 font-mono text-[11px] text-slate-300">
                          {formatTimestamp(entry.created_at)}
                        </td>
                        <td className="whitespace-nowrap px-3 py-2 font-mono text-[11px] text-sky-300">
                          {entry.event_type}
                        </td>
                        <td className="whitespace-nowrap px-3 py-2 text-[11px] text-slate-300">
                          {entry.entity_type}
                        </td>
                        <td className="max-w-lg px-3 py-2 text-[11px] text-slate-200">
                          {entry.summary}
                        </td>
                        <td className="whitespace-nowrap px-3 py-2">
                          {entry.actor_username ? (
                            <span
                              className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[10px] font-semibold ${roleBadgeClasses(
                                entry.actor_role
                              )}`}
                            >
                              {entry.actor_username} ({entry.actor_role || "USER"})
                            </span>
                          ) : (
                            <span className="rounded-full border border-slate-700 bg-slate-800/80 px-2 py-0.5 text-[10px] text-slate-400">
                              system (unattributed)
                            </span>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
};
