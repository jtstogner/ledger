import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  AlertOctagon,
  AlertTriangle,
  Archive,
  BookMarked,
  Bot,
  Calculator,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  Code2,
  Cpu,
  Edit3,
  Eye,
  EyeOff,
  FileSearch,
  FileText,
  Globe,
  HardDrive,
  Info,
  KeyRound,
  Layers,
  Loader2,
  Lock,
  MessageSquare,
  Paperclip,
  Plus,
  RefreshCw,
  Search,
  Send,
  Settings,
  Shield,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Square,
  Trash2,
  TrendingUp,
  Upload,
  User,
  Wallet,
  WifiOff,
  Wrench,
  X,
  XCircle,
  Zap,
} from "lucide-react";
import {
  AccountWithBalance,
  AgentChatAttachment,
  AgentCustomPrompt,
  AgentMessageRecord,
  AgentProposal,
  AgentSessionSummary,
  LlmChatChunkEvent,
  LlmConnectionTestResult,
  LlmModelOption,
  LlmProviderConfigSummary,
  LlmProviderVaultEntry,
  MonthEndAuditFinding,
  MonthEndAuditReport,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";
import { ChatMessageRenderer, hasRichContent } from "./ChatMessageRenderer";

export interface AiAgentCopilotViewProps {
  accounts: AccountWithBalance[];
  onDataChanged: () => Promise<void>;
}

type SubTab = "chat" | "proposals" | "audit" | "prompts" | "settings";
type ProposalFilter = "PENDING" | "APPROVED" | "REJECTED" | "ALL";
type SeverityFilter = "ALL" | "HIGH" | "MEDIUM" | "LOW";

type PersonaId =
  | "BOOKKEEPER"
  | "CFO_ANALYST"
  | "CPA_REVIEWER"
  | "PERSONAL_COACH";

type ProviderId =
  | "gemini"
  | "openai"
  | "anthropic"
  | "bedrock"
  | "xai"
  | "openrouter"
  | "groq"
  | "mistral"
  | "deepseek"
  | "together"
  | "fireworks"
  | "cohere"
  | "cerebras"
  | "huggingface"
  | "ollama"
  | "lmstudio"
  | "llamacpp"
  | "openai_compatible";

type ProviderCategoryFilter = "all" | "cloud" | "local";

interface PersonaMeta {
  id: PersonaId;
  label: string;
  shortLabel: string;
  description: string;
  badgeClass: string;
  icon: React.FC<{ className?: string }>;
}

const PERSONAS: PersonaMeta[] = [
  {
    id: "BOOKKEEPER",
    label: "Bookkeeper",
    shortLabel: "Bookkeeper",
    description: "Categorizes transactions, drafts JEs, bills & invoices",
    badgeClass:
      "bg-emerald-500/15 text-emerald-400 border border-emerald-500/30",
    icon: Calculator,
  },
  {
    id: "CFO_ANALYST",
    label: "CFO Analyst",
    shortLabel: "CFO",
    description: "Cash runway, margin analysis, forecasting & KPIs",
    badgeClass: "bg-sky-500/15 text-sky-400 border border-sky-500/30",
    icon: TrendingUp,
  },
  {
    id: "CPA_REVIEWER",
    label: "CPA Reviewer",
    shortLabel: "CPA",
    description: "Month-end close, GAAP review, tax & audit controls",
    badgeClass: "bg-violet-500/15 text-violet-400 border border-violet-500/30",
    icon: ShieldCheck,
  },
  {
    id: "PERSONAL_COACH",
    label: "Personal Coach",
    shortLabel: "Coach",
    description: "Personal budgets, savings rate, debt payoff & habits",
    badgeClass: "bg-amber-500/15 text-amber-400 border border-amber-500/30",
    icon: Wallet,
  },
];

function getPersonaMeta(persona: string): PersonaMeta {
  const norm = persona.toUpperCase();
  return (
    PERSONAS.find((p) => p.id === norm) ?? {
      id: "BOOKKEEPER",
      label: persona || "Bookkeeper",
      shortLabel: persona || "Bookkeeper",
      description: "",
      badgeClass: "bg-slate-800 text-slate-300 border border-slate-700",
      icon: Bot,
    }
  );
}

interface ProviderMeta {
  id: ProviderId;
  name: string;
  subtitle: string;
  category: "cloud" | "local";
  defaultBaseUrl: string;
  baseUrlPlaceholder: string;
  requiresKey: boolean;
  isLocal: boolean;
  accentClass: string;
}

const PROVIDERS: ProviderMeta[] = [
  // Cloud APIs (13)
  {
    id: "gemini",
    name: "Google Gemini",
    subtitle: "Native Gemini API · Multimodal & vision",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://generativelanguage.googleapis.com",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-sky-500/60 bg-sky-500/10",
  },
  {
    id: "openai",
    name: "OpenAI",
    subtitle: "Official OpenAI API · GPT & reasoning",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://api.openai.com/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-emerald-500/60 bg-emerald-500/10",
  },
  {
    id: "anthropic",
    name: "Anthropic Claude",
    subtitle: "Native Messages API · Deep analysis",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://api.anthropic.com/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-amber-500/60 bg-amber-500/10",
  },
  {
    id: "bedrock",
    name: "Amazon Bedrock",
    subtitle: "AWS Cloud · Claude, Nova, Llama & Titan via Bedrock API Key",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder:
      "Region or URL (blank = us-east-1, e.g. us-west-2 or bedrock-mantle URL)",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-orange-500/60 bg-orange-500/10",
  },
  {
    id: "xai",
    name: "xAI (Grok)",
    subtitle: "Official xAI API · Grok models",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://api.x.ai/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-sky-500/60 bg-sky-500/10",
  },
  {
    id: "openrouter",
    name: "OpenRouter",
    subtitle: "Unified gateway · 100+ cloud models",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://openrouter.ai/api/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-violet-500/60 bg-violet-500/10",
  },
  {
    id: "groq",
    name: "Groq",
    subtitle: "LPU ultra-low-latency inference",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://api.groq.com/openai/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-amber-500/60 bg-amber-500/10",
  },
  {
    id: "mistral",
    name: "Mistral AI",
    subtitle: "Official Mistral API · EU-hosted",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://api.mistral.ai/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-amber-500/60 bg-amber-500/10",
  },
  {
    id: "deepseek",
    name: "DeepSeek",
    subtitle: "Reasoning & coding cloud API",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://api.deepseek.com/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-sky-500/60 bg-sky-500/10",
  },
  {
    id: "together",
    name: "Together AI",
    subtitle: "Serverless open-weight models",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://api.together.xyz/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-emerald-500/60 bg-emerald-500/10",
  },
  {
    id: "fireworks",
    name: "Fireworks AI",
    subtitle: "Fast serverless model hosting",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://api.fireworks.ai/inference/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-rose-500/60 bg-rose-500/10",
  },
  {
    id: "cohere",
    name: "Cohere",
    subtitle: "Enterprise Command API",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://api.cohere.com/compatibility/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-emerald-500/60 bg-emerald-500/10",
  },
  {
    id: "cerebras",
    name: "Cerebras",
    subtitle: "Wafer-scale high-speed inference",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://api.cerebras.ai/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-violet-500/60 bg-violet-500/10",
  },
  {
    id: "huggingface",
    name: "Hugging Face",
    subtitle: "HF Inference Providers router",
    category: "cloud",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "Blank = https://router.huggingface.co/v1",
    requiresKey: true,
    isLocal: false,
    accentClass: "border-amber-500/60 bg-amber-500/10",
  },
  // Local & Custom (4)
  {
    id: "ollama",
    name: "Ollama (Local)",
    subtitle: "Air-gapped · Native /api/tags & /api/chat",
    category: "local",
    defaultBaseUrl: "http://localhost:11434",
    baseUrlPlaceholder: "http://localhost:11434",
    requiresKey: false,
    isLocal: true,
    accentClass: "border-violet-500/60 bg-violet-500/10",
  },
  {
    id: "lmstudio",
    name: "LM Studio (Local)",
    subtitle: "Air-gapped desktop OpenAI server",
    category: "local",
    defaultBaseUrl: "http://localhost:1234/v1",
    baseUrlPlaceholder: "http://localhost:1234/v1",
    requiresKey: false,
    isLocal: true,
    accentClass: "border-violet-500/60 bg-violet-500/10",
  },
  {
    id: "llamacpp",
    name: "llama.cpp / LocalAI",
    subtitle: "Self-hosted GGUF / LocalAI server",
    category: "local",
    defaultBaseUrl: "http://localhost:8080/v1",
    baseUrlPlaceholder: "http://localhost:8080/v1",
    requiresKey: false,
    isLocal: true,
    accentClass: "border-violet-500/60 bg-violet-500/10",
  },
  {
    id: "openai_compatible",
    name: "OpenAI-Compatible (Custom)",
    subtitle: "Azure OpenAI, vLLM, LiteLLM, etc.",
    category: "local",
    defaultBaseUrl: "",
    baseUrlPlaceholder: "https://your-host/v1 (Azure, vLLM, LiteLLM...)",
    requiresKey: false,
    isLocal: false,
    accentClass: "border-slate-500/60 bg-slate-800/80",
  },
];

const BUILT_IN_PROMPTS: Array<{
  title: string;
  persona: PersonaId;
  prompt: string;
}> = [
  {
    title: "Chart revenue vs expenses",
    persona: "CFO_ANALYST",
    prompt:
      "Show me an inline bar chart comparing revenue, expenses, and net income, plus a concise Markdown summary table.",
  },
  {
    title: "Summarize Q4 P&L & cash flow",
    persona: "CFO_ANALYST",
    prompt:
      "Summarize Q4 P&L & cash flow, highlighting revenue trends, gross margin, top expenses, and net cash movement.",
  },
  {
    title: "Who owes us past 60 days?",
    persona: "BOOKKEEPER",
    prompt:
      "Who owes us past 60 days? List overdue customers, invoice totals, and suggest follow-up priorities.",
  },
  {
    title: "Audit books for month-end issues",
    persona: "CPA_REVIEWER",
    prompt:
      "Audit books for month-end issues including trial balance discrepancies, uncategorized items, anomalies, and draft adjusting entries.",
  },
  {
    title: "Propose adjusting journal entry",
    persona: "BOOKKEEPER",
    prompt:
      "Review current account balances and propose any needed month-end adjusting journal entries for approval.",
  },
];

function todayIso(): string {
  return new Date().toISOString().slice(0, 10);
}

function formatShortTime(iso: string): string {
  if (!iso) return "";
  try {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso.slice(0, 16);
    return d.toLocaleString(undefined, {
      month: "short",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return iso.slice(0, 16);
  }
}

function parseToolsFromJson(raw: string | null): string[] {
  if (!raw) return [];
  try {
    const parsed = JSON.parse(raw);
    if (Array.isArray(parsed)) {
      return parsed
        .map((item) => {
          if (typeof item === "string") return item;
          if (item && typeof item === "object") {
            const obj = item as Record<string, unknown>;
            if (typeof obj.name === "string") return obj.name;
            if (typeof obj.tool === "string") return obj.tool;
          }
          return null;
        })
        .filter((v): v is string => Boolean(v));
    }
    return [];
  } catch {
    return [];
  }
}

function safeParseJson(raw: string): Record<string, unknown> | null {
  try {
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === "object" && !Array.isArray(parsed)
      ? (parsed as Record<string, unknown>)
      : null;
  } catch {
    return null;
  }
}

function prettyJson(raw: string): string {
  try {
    return JSON.stringify(JSON.parse(raw), null, 2);
  } catch {
    return raw;
  }
}

function toCents(val: unknown): number {
  if (typeof val === "number" && Number.isFinite(val)) return Math.round(val);
  if (typeof val === "string") {
    const num = Number(val.replace(/[$,\s]/g, ""));
    if (Number.isFinite(num)) return Math.round(num);
  }
  return 0;
}

function getProposalTypeMeta(proposalType: string): {
  label: string;
  badgeClass: string;
} {
  switch (proposalType) {
    case "CREATE_JOURNAL_ENTRY":
      return {
        label: "Journal Entry",
        badgeClass: "bg-sky-500/15 text-sky-400 border border-sky-500/30",
      };
    case "CREATE_INVOICE":
      return {
        label: "Invoice",
        badgeClass:
          "bg-emerald-500/15 text-emerald-400 border border-emerald-500/30",
      };
    case "CREATE_VENDOR_BILL":
      return {
        label: "Vendor Bill",
        badgeClass: "bg-amber-500/15 text-amber-400 border border-amber-500/30",
      };
    case "CATEGORIZE_BANK_FEED":
      return {
        label: "Bank Feed",
        badgeClass:
          "bg-violet-500/15 text-violet-400 border border-violet-500/30",
      };
    case "CREATE_BANK_RULE":
      return {
        label: "Bank Rule",
        badgeClass:
          "bg-slate-700/80 text-slate-200 border border-slate-600/60",
      };
    default:
      return {
        label: proposalType.replace(/_/g, " "),
        badgeClass: "bg-slate-800 text-slate-300 border border-slate-700",
      };
  }
}

function getStatusBadgeClass(status: string): string {
  switch (status.toUpperCase()) {
    case "APPROVED":
      return "bg-emerald-500/15 text-emerald-400 border border-emerald-500/30";
    case "REJECTED":
      return "bg-rose-500/15 text-rose-400 border border-rose-500/30";
    case "PENDING":
    default:
      return "bg-amber-500/15 text-amber-400 border border-amber-500/30";
  }
}

function getConfidenceBadgeClass(confidence: number): string {
  const pct = confidence <= 1 ? confidence * 100 : confidence;
  if (pct >= 85) return "text-emerald-400 bg-emerald-500/10 border-emerald-500/30";
  if (pct >= 65) return "text-amber-400 bg-amber-500/10 border-amber-500/30";
  return "text-rose-400 bg-rose-500/10 border-rose-500/30";
}

function formatConfidencePct(confidence: number): string {
  const pct = confidence <= 1 ? confidence * 100 : confidence;
  return `${Math.round(pct)}%`;
}

function readFileAsBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const result = reader.result;
      if (typeof result !== "string") {
        reject(new Error("Failed to read file as base64"));
        return;
      }
      const commaIdx = result.indexOf(",");
      resolve(commaIdx >= 0 ? result.slice(commaIdx + 1) : result);
    };
    reader.onerror = () => reject(reader.error ?? new Error("File read error"));
    reader.readAsDataURL(file);
  });
}

interface ProposalPayloadPreviewProps {
  proposal: AgentProposal;
  accountLookup: Map<string, string>;
  compact?: boolean;
}

const ProposalPayloadPreview: React.FC<ProposalPayloadPreviewProps> = ({
  proposal,
  accountLookup,
  compact = false,
}) => {
  const [showRaw, setShowRaw] = useState(false);
  const parsed = useMemo(
    () => safeParseJson(proposal.payload_json),
    [proposal.payload_json]
  );

  const resolveAccountLabel = (idVal: unknown, codeVal: unknown): string => {
    if (typeof idVal === "string" && accountLookup.has(idVal)) {
      return accountLookup.get(idVal) ?? idVal;
    }
    if (typeof codeVal === "string" && accountLookup.has(`code:${codeVal}`)) {
      return accountLookup.get(`code:${codeVal}`) ?? codeVal;
    }
    if (typeof codeVal === "string" && codeVal.trim()) return codeVal;
    if (typeof idVal === "string" && idVal.trim()) return idVal;
    return "Unspecified Account";
  };

  const renderStructured = () => {
    if (!parsed) return null;

    if (
      proposal.proposal_type === "CREATE_JOURNAL_ENTRY" &&
      Array.isArray(parsed.lines)
    ) {
      const lines = parsed.lines as Array<Record<string, unknown>>;
      const totalDr = lines.reduce((s, l) => s + toCents(l.debit_cents), 0);
      const totalCr = lines.reduce((s, l) => s + toCents(l.credit_cents), 0);
      const balanced = totalDr === totalCr && totalDr > 0;

      return (
        <div className="space-y-2">
          <div className="flex flex-wrap items-center gap-3 text-[11px] text-slate-400">
            {typeof parsed.entry_date === "string" && (
              <span>
                Date:{" "}
                <strong className="font-mono text-slate-200">
                  {parsed.entry_date}
                </strong>
              </span>
            )}
            {typeof parsed.memo === "string" && parsed.memo && (
              <span className="truncate">
                Memo: <strong className="text-slate-200">{parsed.memo}</strong>
              </span>
            )}
            <span
              className={`ml-auto inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-medium border ${
                balanced
                  ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                  : "bg-rose-500/15 text-rose-400 border-rose-500/30"
              }`}
            >
              {balanced ? (
                <CheckCircle2 className="h-3 w-3" />
              ) : (
                <AlertTriangle className="h-3 w-3" />
              )}
              {balanced ? "Balanced" : "Unbalanced"}
            </span>
          </div>
          <div className="overflow-x-auto rounded border border-slate-800 bg-slate-950">
            <table className="w-full text-left text-[11px]">
              <thead className="border-b border-slate-800 bg-slate-900/70 text-slate-400">
                <tr>
                  <th className="px-2.5 py-1.5 font-medium">Account</th>
                  {!compact && (
                    <th className="px-2.5 py-1.5 font-medium">Description</th>
                  )}
                  <th className="px-2.5 py-1.5 text-right font-medium">Debit</th>
                  <th className="px-2.5 py-1.5 text-right font-medium">
                    Credit
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {lines.map((line, i) => {
                  const dr = toCents(line.debit_cents);
                  const cr = toCents(line.credit_cents);
                  return (
                    <tr key={i} className="text-slate-200">
                      <td className="px-2.5 py-1.5 font-medium">
                        {resolveAccountLabel(line.account_id, line.account_code)}
                      </td>
                      {!compact && (
                        <td className="px-2.5 py-1.5 text-slate-400">
                          {typeof line.description === "string"
                            ? line.description
                            : "—"}
                        </td>
                      )}
                      <td className="px-2.5 py-1.5 text-right font-mono text-emerald-300">
                        {dr > 0 ? formatCents(dr) : "—"}
                      </td>
                      <td className="px-2.5 py-1.5 text-right font-mono text-sky-300">
                        {cr > 0 ? formatCents(cr) : "—"}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
              <tfoot className="border-t border-slate-800 bg-slate-900/50 font-mono text-[11px] font-semibold">
                <tr>
                  <td
                    colSpan={compact ? 1 : 2}
                    className="px-2.5 py-1.5 text-slate-400"
                  >
                    Totals
                  </td>
                  <td className="px-2.5 py-1.5 text-right text-emerald-400">
                    {formatCents(totalDr)}
                  </td>
                  <td className="px-2.5 py-1.5 text-right text-sky-400">
                    {formatCents(totalCr)}
                  </td>
                </tr>
              </tfoot>
            </table>
          </div>
        </div>
      );
    }

    if (
      (proposal.proposal_type === "CREATE_VENDOR_BILL" ||
        proposal.proposal_type === "CREATE_INVOICE") &&
      Array.isArray(parsed.lines)
    ) {
      const lines = parsed.lines as Array<Record<string, unknown>>;
      const isBill = proposal.proposal_type === "CREATE_VENDOR_BILL";
      const total = lines.reduce((s, l) => s + toCents(l.amount_cents), 0);
      return (
        <div className="space-y-2">
          <div className="flex flex-wrap gap-3 text-[11px] text-slate-400">
            <span>
              {isBill ? "Vendor" : "Customer"}:{" "}
              <strong className="text-slate-200">
                {String(
                  (isBill ? parsed.vendor_name : parsed.customer_name) ?? "—"
                )}
              </strong>
            </span>
            {typeof (isBill ? parsed.bill_date : parsed.invoice_date) ===
              "string" && (
              <span>
                Date:{" "}
                <strong className="font-mono text-slate-200">
                  {String(isBill ? parsed.bill_date : parsed.invoice_date)}
                </strong>
              </span>
            )}
            {typeof parsed.due_date === "string" && (
              <span>
                Due:{" "}
                <strong className="font-mono text-slate-200">
                  {parsed.due_date}
                </strong>
              </span>
            )}
            {typeof parsed.ref_no === "string" && parsed.ref_no && (
              <span>
                Ref:{" "}
                <strong className="font-mono text-slate-200">
                  {parsed.ref_no}
                </strong>
              </span>
            )}
          </div>
          <div className="overflow-x-auto rounded border border-slate-800 bg-slate-950">
            <table className="w-full text-left text-[11px]">
              <thead className="border-b border-slate-800 bg-slate-900/70 text-slate-400">
                <tr>
                  <th className="px-2.5 py-1.5 font-medium">Description</th>
                  <th className="px-2.5 py-1.5 font-medium">Account</th>
                  <th className="px-2.5 py-1.5 text-right font-medium">
                    Amount
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {lines.map((line, i) => (
                  <tr key={i} className="text-slate-200">
                    <td className="px-2.5 py-1.5">
                      {String(line.description ?? line.item_name ?? "Line item")}
                    </td>
                    <td className="px-2.5 py-1.5 text-slate-400">
                      {resolveAccountLabel(
                        isBill
                          ? line.expense_account_id ?? line.account_id
                          : line.income_account_id ?? line.account_id,
                        line.account_code
                      )}
                    </td>
                    <td className="px-2.5 py-1.5 text-right font-mono text-amber-300">
                      {formatCents(toCents(line.amount_cents))}
                    </td>
                  </tr>
                ))}
              </tbody>
              <tfoot className="border-t border-slate-800 bg-slate-900/50 font-mono text-[11px] font-semibold">
                <tr>
                  <td colSpan={2} className="px-2.5 py-1.5 text-slate-400">
                    Total
                  </td>
                  <td className="px-2.5 py-1.5 text-right text-amber-400">
                    {formatCents(total)}
                  </td>
                </tr>
              </tfoot>
            </table>
          </div>
        </div>
      );
    }

    if (proposal.proposal_type === "CATEGORIZE_BANK_FEED") {
      return (
        <div className="grid grid-cols-2 gap-2 rounded border border-slate-800 bg-slate-950 p-2.5 text-[11px] sm:grid-cols-4">
          <div>
            <div className="text-slate-500">Action</div>
            <div className="font-medium text-violet-300">
              {String(parsed.action ?? "ADD_NEW")}
            </div>
          </div>
          <div>
            <div className="text-slate-500">Payee</div>
            <div className="truncate font-medium text-slate-200">
              {String(parsed.payee_name ?? "—")}
            </div>
          </div>
          <div className="col-span-2">
            <div className="text-slate-500">Target Account</div>
            <div className="truncate font-medium text-emerald-300">
              {resolveAccountLabel(
                parsed.target_account_id,
                parsed.target_account_code
              )}
            </div>
          </div>
          {typeof parsed.memo === "string" && parsed.memo && (
            <div className="col-span-2 sm:col-span-4">
              <div className="text-slate-500">Memo</div>
              <div className="text-slate-300">{parsed.memo}</div>
            </div>
          )}
        </div>
      );
    }

    return null;
  };

  const structured = renderStructured();

  return (
    <div className="space-y-1.5">
      {structured}
      {(!structured || showRaw) && (
        <pre className="max-h-56 overflow-auto rounded border border-slate-800 bg-slate-950 p-2.5 font-mono text-[11px] leading-relaxed text-slate-300">
          {prettyJson(proposal.payload_json)}
        </pre>
      )}
      {structured && (
        <button
          type="button"
          onClick={() => setShowRaw((v) => !v)}
          className="inline-flex items-center gap-1 text-[11px] text-slate-400 transition hover:text-slate-200"
        >
          <Code2 className="h-3 w-3" />
          {showRaw ? "Hide raw JSON" : "View raw JSON"}
          {showRaw ? (
            <ChevronDown className="h-3 w-3" />
          ) : (
            <ChevronRight className="h-3 w-3" />
          )}
        </button>
      )}
    </div>
  );
};

export const AiAgentCopilotView: React.FC<AiAgentCopilotViewProps> = ({
  accounts,
  onDataChanged,
}) => {
  const [activeTab, setActiveTab] = useState<SubTab>("chat");
  const [globalError, setGlobalError] = useState<string | null>(null);
  const [globalNotice, setGlobalNotice] = useState<string | null>(null);

  // Account lookup map for human-readable JE/bill line previews
  const accountLookup = useMemo(() => {
    const map = new Map<string, string>();
    for (const row of accounts) {
      const label = `${row.account.code} · ${row.account.name}`;
      map.set(row.account.id, label);
      map.set(`code:${row.account.code}`, label);
    }
    return map;
  }, [accounts]);

  // ── Shared config state ──
  const [savedConfig, setSavedConfig] =
    useState<LlmProviderConfigSummary | null>(null);
  const [vaultEntries, setVaultEntries] = useState<LlmProviderVaultEntry[]>([]);
  const [deletingVaultKey, setDeletingVaultKey] = useState(false);
  const [provider, setProvider] = useState<ProviderId>("gemini");
  const [baseUrl, setBaseUrl] = useState("");
  const [model, setModel] = useState("");
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [showApiKey, setShowApiKey] = useState(false);
  const [temperature, setTemperature] = useState(0.2);
  const [redactPii, setRedactPii] = useState(true);
  const [localOnlyLock, setLocalOnlyLock] = useState(false);
  const [offlineMode, setOfflineMode] = useState(false);
  const [defaultPersona, setDefaultPersona] = useState<PersonaId>("BOOKKEEPER");
  const [savingConfig, setSavingConfig] = useState(false);
  const [testingConn, setTestingConn] = useState(false);
  const [connTestResult, setConnTestResult] =
    useState<LlmConnectionTestResult | null>(null);

  // ── Live model discovery state ──
  const [providerCategory, setProviderCategory] =
    useState<ProviderCategoryFilter>("all");
  const [discoveredModels, setDiscoveredModels] = useState<LlmModelOption[]>(
    []
  );
  const [loadingModels, setLoadingModels] = useState(false);
  const [modelsError, setModelsError] = useState<string | null>(null);
  const [modelsEndpoint, setModelsEndpoint] = useState("");
  const [modelFilter, setModelFilter] = useState("");
  const [useCustomModel, setUseCustomModel] = useState(false);
  const modelsReqIdRef = useRef(0);
  const latestFormRef = useRef({
    provider: "gemini" as ProviderId,
    baseUrl: "",
    apiKeyInput: "",
    localOnlyLock: false,
    offlineMode: false,
  });
  latestFormRef.current = {
    provider,
    baseUrl,
    apiKeyInput,
    localOnlyLock,
    offlineMode,
  };

  // ── Chat Copilot state ──
  const [sessions, setSessions] = useState<AgentSessionSummary[]>([]);
  const [activeSessionId, setActiveSessionId] = useState<string | null>(null);
  const [persona, setPersona] = useState<PersonaId>("BOOKKEEPER");
  const [messages, setMessages] = useState<AgentMessageRecord[]>([]);
  const [chatInput, setChatInput] = useState("");
  const [includeLiveContext, setIncludeLiveContext] = useState(true);
  const [enableToolLoop, setEnableToolLoop] = useState(true);
  const [sendingChat, setSendingChat] = useState(false);
  const [streamingText, setStreamingText] = useState("");
  const [activeToolStep, setActiveToolStep] = useState<string | null>(null);
  const [cancellingStream, setCancellingStream] = useState(false);
  const [attachments, setAttachments] = useState<AgentChatAttachment[]>([]);
  const [isDraggingFiles, setIsDraggingFiles] = useState(false);
  const [chatWaitSeconds, setChatWaitSeconds] = useState(0);
  const [loadingMessages, setLoadingMessages] = useState(false);
  const [turnMeta, setTurnMeta] = useState<
    Record<
      string,
      {
        toolsUsed: string[];
        usedOfflineFallback: boolean;
        proposals: AgentProposal[];
      }
    >
  >({});
  const chatEndRef = useRef<HTMLDivElement | null>(null);
  const activeRequestIdRef = useRef<string | null>(null);
  const attachInputRef = useRef<HTMLInputElement | null>(null);

  // ── Proposals Queue state ──
  const [proposals, setProposals] = useState<AgentProposal[]>([]);
  const [proposalFilter, setProposalFilter] =
    useState<ProposalFilter>("PENDING");
  const [loadingProposals, setLoadingProposals] = useState(false);
  const [busyProposalId, setBusyProposalId] = useState<string | null>(null);
  const [rejectingId, setRejectingId] = useState<string | null>(null);
  const [rejectReason, setRejectReason] = useState("");
  const [categorizingFeed, setCategorizingFeed] = useState(false);
  const [extractingReceipt, setExtractingReceipt] = useState(false);
  const receiptInputRef = useRef<HTMLInputElement | null>(null);

  // ── Anomaly Audit state ──
  const [auditAsOfDate, setAuditAsOfDate] = useState(todayIso());
  const [runningAudit, setRunningAudit] = useState(false);
  const [auditReport, setAuditReport] = useState<MonthEndAuditReport | null>(
    null
  );
  const [severityFilter, setSeverityFilter] = useState<SeverityFilter>("ALL");

  // ── Prompt Library state ──
  const [prompts, setPrompts] = useState<AgentCustomPrompt[]>([]);
  const [editingPromptId, setEditingPromptId] = useState<string | null>(null);
  const [promptTitle, setPromptTitle] = useState("");
  const [promptPersona, setPromptPersona] = useState<PersonaId>("BOOKKEEPER");
  const [promptText, setPromptText] = useState("");
  const [savingPrompt, setSavingPrompt] = useState(false);
  const [promptFilterPersona, setPromptFilterPersona] = useState<string>("ALL");

  const flashNotice = useCallback((msg: string) => {
    setGlobalNotice(msg);
    setGlobalError(null);
  }, []);

  const applyConfigToForm = useCallback((cfg: LlmProviderConfigSummary) => {
    setSavedConfig(cfg);
    const p = PROVIDERS.some((x) => x.id === cfg.provider)
      ? (cfg.provider as ProviderId)
      : "gemini";
    setProvider(p);
    setBaseUrl(cfg.base_url);
    setModel(cfg.model);
    setApiKeyInput("");
    setTemperature(cfg.temperature);
    setRedactPii(cfg.privacy_redact_pii);
    setLocalOnlyLock(cfg.local_only_lock);
    setOfflineMode(cfg.offline_mode);
    const dp = PERSONAS.some((x) => x.id === cfg.default_persona)
      ? (cfg.default_persona as PersonaId)
      : "BOOKKEEPER";
    setDefaultPersona(dp);
    setPersona(dp);
  }, []);

  const loadVault = useCallback(async () => {
    try {
      const entries = await ledgerApi.listLlmProviderVault();
      setVaultEntries(entries);
    } catch {
      // ignore vault load errors silently if backend is older
    }
  }, []);

  const loadConfig = useCallback(async () => {
    try {
      const cfg = await ledgerApi.getLlmProviderConfig();
      applyConfigToForm(cfg);
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    }
  }, [applyConfigToForm]);

  const loadSessions = useCallback(async () => {
    try {
      const list = await ledgerApi.listAgentSessions();
      setSessions(list);
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  const loadSessionMessages = useCallback(async (sessionId: string) => {
    setLoadingMessages(true);
    try {
      const msgs = await ledgerApi.getAgentSessionMessages(sessionId);
      setMessages(msgs);
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoadingMessages(false);
    }
  }, []);

  const loadProposals = useCallback(
    async (filter: ProposalFilter = proposalFilter) => {
      setLoadingProposals(true);
      try {
        const rows = await ledgerApi.listAgentProposals(
          filter === "ALL" ? null : filter
        );
        setProposals(rows);
      } catch (e: unknown) {
        setGlobalError(e instanceof Error ? e.message : String(e));
      } finally {
        setLoadingProposals(false);
      }
    },
    [proposalFilter]
  );

  const loadPrompts = useCallback(async () => {
    try {
      const rows = await ledgerApi.listAgentPrompts();
      setPrompts(rows);
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  // Pending count badge across tabs
  const [pendingCount, setPendingCount] = useState(0);
  const refreshPendingCount = useCallback(async () => {
    try {
      const pending = await ledgerApi.listAgentProposals("PENDING");
      setPendingCount(pending.length);
    } catch {
      // ignore badge fetch errors
    }
  }, []);

  useEffect(() => {
    void Promise.all([
      loadConfig(),
      loadVault(),
      loadSessions(),
      loadPrompts(),
      loadProposals("PENDING"),
      refreshPendingCount(),
    ]);
  }, [
    loadConfig,
    loadVault,
    loadSessions,
    loadPrompts,
    loadProposals,
    refreshPendingCount,
  ]);

  useEffect(() => {
    if (activeTab === "proposals") {
      void loadProposals(proposalFilter);
    }
  }, [activeTab, proposalFilter, loadProposals]);

  useEffect(() => {
    chatEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages, sendingChat, streamingText, activeToolStep]);

  useEffect(() => {
    if (!sendingChat) {
      setChatWaitSeconds(0);
      return;
    }
    setChatWaitSeconds(0);
    const id = window.setInterval(() => {
      setChatWaitSeconds((s) => s + 1);
    }, 1000);
    return () => window.clearInterval(id);
  }, [sendingChat]);

  const handleSelectSession = async (session: AgentSessionSummary) => {
    setActiveSessionId(session.id);
    if (PERSONAS.some((p) => p.id === session.persona)) {
      setPersona(session.persona as PersonaId);
    }
    setGlobalError(null);
    await loadSessionMessages(session.id);
  };

  const handleNewChat = () => {
    setActiveSessionId(null);
    setMessages([]);
    setTurnMeta({});
    setPersona(defaultPersona);
    setGlobalError(null);
  };

  const handleFilesAdded = useCallback(
    async (fileList: FileList | File[]) => {
      const files = Array.from(fileList);
      if (files.length === 0) return;
      const MAX_TEXT_BYTES = 24 * 1024;
      const added: AgentChatAttachment[] = [];
      let truncatedCount = 0;

      for (const file of files) {
        const lower = file.name.toLowerCase();
        const isImage =
          file.type.startsWith("image/") ||
          /\.(png|jpe?g|webp|gif)$/i.test(lower);
        const isPdf =
          file.type === "application/pdf" || lower.endsWith(".pdf");
        const isText =
          file.type.startsWith("text/") ||
          /\.(csv|txt|json|md|markdown)$/i.test(lower);

        try {
          if (isImage || isPdf) {
            const base64Data = await readFileAsBase64(file);
            added.push({
              file_name: file.name,
              mime_type:
                file.type || (isPdf ? "application/pdf" : "image/png"),
              base64_data: base64Data,
              text_content: null,
            });
          } else if (isText) {
            const rawText = await file.text();
            let textContent = rawText;
            if (rawText.length > MAX_TEXT_BYTES) {
              textContent = `${rawText.slice(
                0,
                MAX_TEXT_BYTES
              )}\n\n[Truncated to 24 KB for prompt size]`;
              truncatedCount += 1;
            }
            added.push({
              file_name: file.name,
              mime_type: file.type || "text/plain",
              text_content: textContent,
              base64_data: null,
            });
          } else {
            // Best-effort text fallback for unknown small files
            setGlobalError(
              `Unsupported attachment type for "${file.name}". Supported: PDF, CSV, TXT, JSON, MD, PNG, JPG, WEBP.`
            );
          }
        } catch (e: unknown) {
          setGlobalError(
            `Failed to read "${file.name}": ${
              e instanceof Error ? e.message : String(e)
            }`
          );
        }
      }

      if (added.length > 0) {
        setAttachments((prev) => [...prev, ...added]);
        if (truncatedCount > 0) {
          flashNotice(
            `Attached ${added.length} file${
              added.length === 1 ? "" : "s"
            } (${truncatedCount} text file truncated to 24 KB).`
          );
        }
      }
    },
    [flashNotice]
  );

  const handleRemoveAttachment = (idx: number) => {
    setAttachments((prev) => prev.filter((_, i) => i !== idx));
  };

  const handleStopStream = async () => {
    const reqId = activeRequestIdRef.current;
    if (!reqId || cancellingStream) return;
    setCancellingStream(true);
    try {
      await ledgerApi.cancelAgentChatStream(reqId);
    } catch {
      // ignore cancel errors if stream already finished
    }
  };

  const handleSendChat = async (overrideText?: string) => {
    const text = (overrideText ?? chatInput).trim();
    if (!text || sendingChat) return;
    setGlobalError(null);
    setSendingChat(true);
    setStreamingText("");
    setActiveToolStep(null);
    setCancellingStream(false);
    const pendingAttachments = attachments;
    if (!overrideText) {
      setChatInput("");
      setAttachments([]);
    }

    const requestId = `chat-${Date.now()}-${Math.random()
      .toString(36)
      .slice(2, 8)}`;
    activeRequestIdRef.current = requestId;

    // Optimistic user bubble
    const tempId = `temp-user-${Date.now()}`;
    const displayText =
      pendingAttachments.length > 0
        ? `${text}\n\n[Attached: ${pendingAttachments
            .map((a) => a.file_name)
            .join(", ")}]`
        : text;
    const optimisticMsg: AgentMessageRecord = {
      id: tempId,
      session_id: activeSessionId ?? "new",
      role: "user",
      content: displayText,
      tool_calls_json: null,
      created_at: new Date().toISOString(),
    };
    setMessages((prev) => [...prev, optimisticMsg]);

    let unlisten: (() => void) | null = null;
    try {
      try {
        unlisten = await listen<LlmChatChunkEvent>("llm-chat-chunk", (event) => {
          const payload = event.payload;
          if (!payload || payload.request_id !== requestId) return;
          if (payload.tool_step) {
            setActiveToolStep(payload.tool_step);
          }
          if (payload.delta) {
            setStreamingText((prev) => prev + payload.delta);
          }
          if (payload.done) {
            setActiveToolStep(null);
          }
        });
      } catch {
        // Fallback silently if event listener is unavailable in browser preview
      }

      const resp = await ledgerApi.runAgentChatTurnStream(
        {
          session_id: activeSessionId,
          persona,
          message: text,
          include_live_context: includeLiveContext,
          enable_tool_loop: enableToolLoop,
          attachments:
            pendingAttachments.length > 0 ? pendingAttachments : null,
        },
        requestId
      );
      setActiveSessionId(resp.session_id);
      setTurnMeta((prev) => ({
        ...prev,
        [resp.assistant_message.id]: {
          toolsUsed: resp.tools_used,
          usedOfflineFallback: resp.used_offline_fallback,
          proposals: resp.proposals_created,
        },
      }));
      const fullMsgs = await ledgerApi.getAgentSessionMessages(resp.session_id);
      setMessages(fullMsgs);
      await loadSessions();
      if (resp.proposals_created.length > 0) {
        await refreshPendingCount();
        flashNotice(
          `Agent drafted ${resp.proposals_created.length} proposal${
            resp.proposals_created.length === 1 ? "" : "s"
          } for your approval.`
        );
      }
    } catch (e: unknown) {
      setMessages((prev) => prev.filter((m) => m.id !== tempId));
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      if (unlisten) unlisten();
      activeRequestIdRef.current = null;
      setStreamingText("");
      setActiveToolStep(null);
      setCancellingStream(false);
      setSendingChat(false);
    }
  };

  const handleApproveProposal = async (proposalId: string) => {
    setBusyProposalId(proposalId);
    setGlobalError(null);
    try {
      const updated = await ledgerApi.approveAgentProposal(proposalId);
      // Sync inline preview status in chat if present
      setTurnMeta((prev) => {
        const next: typeof prev = {};
        for (const [k, v] of Object.entries(prev)) {
          next[k] = {
            ...v,
            proposals: v.proposals.map((p) =>
              p.id === proposalId ? updated : p
            ),
          };
        }
        return next;
      });
      await Promise.all([
        loadProposals(proposalFilter),
        refreshPendingCount(),
        onDataChanged(),
      ]);
      flashNotice(`Approved & posted: ${updated.title}`);
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyProposalId(null);
    }
  };

  const handleRejectProposal = async (proposalId: string, reason?: string) => {
    setBusyProposalId(proposalId);
    setGlobalError(null);
    try {
      const updated = await ledgerApi.rejectAgentProposal(
        proposalId,
        reason?.trim() ? reason.trim() : null
      );
      setRejectingId(null);
      setRejectReason("");
      setTurnMeta((prev) => {
        const next: typeof prev = {};
        for (const [k, v] of Object.entries(prev)) {
          next[k] = {
            ...v,
            proposals: v.proposals.map((p) =>
              p.id === proposalId ? updated : p
            ),
          };
        }
        return next;
      });
      await Promise.all([loadProposals(proposalFilter), refreshPendingCount()]);
      flashNotice(`Rejected proposal: ${updated.title}`);
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyProposalId(null);
    }
  };

  const handleAutoCategorizeBankFeed = async () => {
    setCategorizingFeed(true);
    setGlobalError(null);
    try {
      const created = await ledgerApi.categorizeBankFeedWithAgent(25);
      await Promise.all([loadProposals(proposalFilter), refreshPendingCount()]);
      flashNotice(
        created.length > 0
          ? `Drafted ${created.length} bank feed categorization proposal${
              created.length === 1 ? "" : "s"
            } for review.`
          : "No uncategorized bank feed items found to propose."
      );
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      setCategorizingFeed(false);
    }
  };

  const handleReceiptFileSelected = async (
    event: React.ChangeEvent<HTMLInputElement>
  ) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    setExtractingReceipt(true);
    setGlobalError(null);
    try {
      const base64Data = await readFileAsBase64(file);
      const mimeType = file.type || "image/png";
      const created = await ledgerApi.extractReceiptWithVisionLlm(
        file.name,
        mimeType,
        base64Data
      );
      setProposalFilter("PENDING");
      await Promise.all([loadProposals("PENDING"), refreshPendingCount()]);
      flashNotice(
        `Extracted receipt "${file.name}" into draft vendor bill proposal: ${created.title}`
      );
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      setExtractingReceipt(false);
    }
  };

  const handleRunAudit = async () => {
    setRunningAudit(true);
    setGlobalError(null);
    try {
      const report = await ledgerApi.runMonthEndAnomalyAudit(auditAsOfDate);
      setAuditReport(report);
      setSeverityFilter("ALL");
      flashNotice(
        `Month-end audit complete as of ${report.as_of_date} — Health Score ${report.health_score}/100.`
      );
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      setRunningAudit(false);
    }
  };

  const handleSavePrompt = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!promptTitle.trim() || !promptText.trim()) return;
    setSavingPrompt(true);
    setGlobalError(null);
    try {
      await ledgerApi.saveAgentPrompt({
        id: editingPromptId,
        title: promptTitle.trim(),
        persona: promptPersona,
        prompt_text: promptText.trim(),
      });
      const wasEdit = Boolean(editingPromptId);
      setEditingPromptId(null);
      setPromptTitle("");
      setPromptText("");
      await loadPrompts();
      flashNotice(wasEdit ? "Updated custom prompt." : "Saved new custom prompt.");
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      setSavingPrompt(false);
    }
  };

  const handleEditPrompt = (p: AgentCustomPrompt) => {
    setEditingPromptId(p.id);
    setPromptTitle(p.title);
    setPromptPersona(
      PERSONAS.some((x) => x.id === p.persona)
        ? (p.persona as PersonaId)
        : "BOOKKEEPER"
    );
    setPromptText(p.prompt_text);
  };

  const handleDeletePrompt = async (promptId: string) => {
    setGlobalError(null);
    try {
      await ledgerApi.deleteAgentPrompt(promptId);
      if (editingPromptId === promptId) {
        setEditingPromptId(null);
        setPromptTitle("");
        setPromptText("");
      }
      await loadPrompts();
      flashNotice("Deleted custom prompt.");
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleUsePromptInChat = (prompt: {
    persona: string;
    prompt_text: string;
  }) => {
    if (PERSONAS.some((x) => x.id === prompt.persona)) {
      setPersona(prompt.persona as PersonaId);
    }
    setChatInput(prompt.prompt_text);
    setActiveTab("chat");
  };

  const fetchProviderModels = useCallback(
    async (overrides?: {
      provider?: ProviderId;
      baseUrl?: string;
      apiKey?: string;
      localOnlyLock?: boolean;
      offlineMode?: boolean;
    }) => {
      const reqId = ++modelsReqIdRef.current;
      const cur = latestFormRef.current;
      const p = overrides?.provider ?? cur.provider;
      const bu = overrides?.baseUrl ?? cur.baseUrl;
      const key = overrides?.apiKey ?? cur.apiKeyInput;
      const lock = overrides?.localOnlyLock ?? cur.localOnlyLock;
      const off = overrides?.offlineMode ?? cur.offlineMode;

      setLoadingModels(true);
      setModelsError(null);
      try {
        const res = await ledgerApi.listLlmProviderModels({
          provider: p,
          base_url: bu.trim(),
          api_key: key.trim().length > 0 ? key.trim() : null,
          local_only_lock: lock,
          offline_mode: off,
        });
        if (reqId !== modelsReqIdRef.current) return;
        setDiscoveredModels(res.models);
        setModelsError(res.error);
        setModelsEndpoint(res.endpoint);
        if (res.models.length > 0) {
          setModel((curr) => (curr.trim() ? curr : res.models[0].id));
        }
      } catch (e: unknown) {
        if (reqId !== modelsReqIdRef.current) return;
        setDiscoveredModels([]);
        setModelsEndpoint("");
        setModelsError(e instanceof Error ? e.message : String(e));
      } finally {
        if (reqId === modelsReqIdRef.current) {
          setLoadingModels(false);
        }
      }
    },
    []
  );

  const hasSavedConfig = Boolean(savedConfig);
  useEffect(() => {
    if (activeTab === "settings" && hasSavedConfig) {
      void fetchProviderModels();
    }
  }, [
    activeTab,
    hasSavedConfig,
    provider,
    offlineMode,
    localOnlyLock,
    fetchProviderModels,
  ]);

  const handleSelectProvider = (nextProvider: ProviderId) => {
    const meta = PROVIDERS.find((p) => p.id === nextProvider);
    const vaultEntry = vaultEntries.find((v) => v.provider === nextProvider);
    setProvider(nextProvider);
    setApiKeyInput("");
    setConnTestResult(null);
    setDiscoveredModels([]);
    setModelsError(null);
    setModelsEndpoint("");
    setModelFilter("");
    setUseCustomModel(false);
    if (vaultEntry) {
      setModel(vaultEntry.model);
      setBaseUrl(vaultEntry.base_url || (meta?.defaultBaseUrl ?? ""));
    } else if (savedConfig?.provider === nextProvider) {
      setModel(savedConfig.model);
      setBaseUrl(savedConfig.base_url);
    } else {
      setModel("");
      setBaseUrl(meta?.defaultBaseUrl ?? "");
    }
  };

  const handleDeleteVaultKey = async () => {
    setDeletingVaultKey(true);
    setGlobalError(null);
    try {
      const updatedVault = await ledgerApi.deleteLlmProviderVaultKey(provider);
      setVaultEntries(updatedVault);
      setApiKeyInput("");
      if (savedConfig?.provider === provider) {
        const refreshed = await ledgerApi.getLlmProviderConfig();
        setSavedConfig(refreshed);
      }
      flashNotice(`Cleared saved API key for ${activeProviderMeta.name}.`);
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      setDeletingVaultKey(false);
    }
  };

  const handleSaveConfig = async () => {
    setSavingConfig(true);
    setGlobalError(null);
    try {
      const updated = await ledgerApi.saveLlmProviderConfig({
        provider,
        base_url: baseUrl.trim(),
        model: model.trim(),
        api_key: apiKeyInput.trim().length > 0 ? apiKeyInput.trim() : null,
        temperature,
        privacy_redact_pii: redactPii,
        local_only_lock: localOnlyLock,
        offline_mode: offlineMode,
        default_persona: defaultPersona,
      });
      applyConfigToForm(updated);
      await loadVault();
      flashNotice(
        `Saved ${updated.provider} configuration (${
          updated.model || "no model selected"
        }).`
      );
      void fetchProviderModels({
        provider: PROVIDERS.some((x) => x.id === updated.provider)
          ? (updated.provider as ProviderId)
          : "gemini",
        baseUrl: updated.base_url,
        apiKey: "",
        localOnlyLock: updated.local_only_lock,
        offlineMode: updated.offline_mode,
      });
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      setSavingConfig(false);
    }
  };

  const handleTestConnection = async () => {
    setTestingConn(true);
    setGlobalError(null);
    setConnTestResult(null);
    try {
      const result = await ledgerApi.testLlmProviderConnection();
      setConnTestResult(result);
    } catch (e: unknown) {
      setGlobalError(e instanceof Error ? e.message : String(e));
    } finally {
      setTestingConn(false);
    }
  };

  const configDirty = useMemo(() => {
    if (!savedConfig) return false;
    return (
      savedConfig.provider !== provider ||
      savedConfig.base_url !== baseUrl ||
      savedConfig.model !== model ||
      apiKeyInput.trim().length > 0 ||
      Math.abs(savedConfig.temperature - temperature) > 0.001 ||
      savedConfig.privacy_redact_pii !== redactPii ||
      savedConfig.local_only_lock !== localOnlyLock ||
      savedConfig.offline_mode !== offlineMode ||
      savedConfig.default_persona !== defaultPersona
    );
  }, [
    savedConfig,
    provider,
    baseUrl,
    model,
    apiKeyInput,
    temperature,
    redactPii,
    localOnlyLock,
    offlineMode,
    defaultPersona,
  ]);

  const activeProviderMeta = useMemo(
    () => PROVIDERS.find((p) => p.id === provider) ?? PROVIDERS[0],
    [provider]
  );

  const cloudProviderCount = useMemo(
    () => PROVIDERS.filter((p) => p.category === "cloud").length,
    []
  );
  const localProviderCount = useMemo(
    () => PROVIDERS.filter((p) => p.category === "local").length,
    []
  );
  const visibleProviders = useMemo(() => {
    if (providerCategory === "all") return PROVIDERS;
    return PROVIDERS.filter((p) => p.category === providerCategory);
  }, [providerCategory]);

  const activeVaultEntry = useMemo(
    () => vaultEntries.find((v) => v.provider === provider) ?? null,
    [vaultEntries, provider]
  );

  const hasSavedKeyForActiveProvider = Boolean(
    activeVaultEntry?.has_api_key ||
      (savedConfig?.has_api_key && savedConfig.provider === provider)
  );

  const maskedKeyForActiveProvider = activeVaultEntry?.has_api_key
    ? activeVaultEntry.api_key_masked
    : savedConfig?.provider === provider
    ? savedConfig.api_key_masked
    : "";

  const filteredDiscoveredModels = useMemo(() => {
    const q = modelFilter.trim().toLowerCase();
    if (!q) return discoveredModels;
    return discoveredModels.filter(
      (m) =>
        m.id.toLowerCase().includes(q) ||
        m.display_name.toLowerCase().includes(q) ||
        m.detail.toLowerCase().includes(q)
    );
  }, [discoveredModels, modelFilter]);

  const modelPresentInFiltered = useMemo(
    () => filteredDiscoveredModels.some((m) => m.id === model),
    [filteredDiscoveredModels, model]
  );

  const filteredAuditFindings = useMemo<MonthEndAuditFinding[]>(() => {
    if (!auditReport) return [];
    if (severityFilter === "ALL") return auditReport.findings;
    return auditReport.findings.filter(
      (f) => f.severity.toUpperCase() === severityFilter
    );
  }, [auditReport, severityFilter]);

  const auditCounts = useMemo(() => {
    const counts = { HIGH: 0, MEDIUM: 0, LOW: 0 };
    if (!auditReport) return counts;
    for (const f of auditReport.findings) {
      const s = f.severity.toUpperCase();
      if (s === "HIGH") counts.HIGH += 1;
      else if (s === "MEDIUM") counts.MEDIUM += 1;
      else counts.LOW += 1;
    }
    return counts;
  }, [auditReport]);

  const filteredPrompts = useMemo(() => {
    if (promptFilterPersona === "ALL") return prompts;
    return prompts.filter((p) => p.persona === promptFilterPersona);
  }, [prompts, promptFilterPersona]);

  const tabs: Array<{
    id: SubTab;
    label: string;
    icon: React.FC<{ className?: string }>;
    badge?: number;
  }> = [
    { id: "chat", label: "Chat Copilot", icon: MessageSquare },
    {
      id: "proposals",
      label: "Proposals Queue",
      icon: Layers,
      badge: pendingCount > 0 ? pendingCount : undefined,
    },
    { id: "audit", label: "Month-End Audit", icon: FileSearch },
    { id: "prompts", label: "Prompt Library", icon: BookMarked },
    { id: "settings", label: "Providers & Privacy", icon: Settings },
  ];

  const activePersonaMeta = getPersonaMeta(persona);
  const activeSavedProviderLabel =
    PROVIDERS.find((p) => p.id === savedConfig?.provider)?.name ??
    savedConfig?.provider ??
    activeProviderMeta.name;

  return (
    <div className="flex h-full min-h-0 flex-col bg-slate-950 text-slate-100">
      {/* Header */}
      <div className="shrink-0 border-b border-slate-800 bg-slate-900/90 px-4 py-2.5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-sky-500/30 bg-sky-500/15 text-sky-400">
              <Sparkles className="h-4 w-4" />
            </div>
            <div>
              <h1 className="text-sm font-semibold leading-tight text-slate-100">
                AI Accounting Agents &amp; Copilot
              </h1>
              <p className="text-[11px] text-slate-400">
                Human-in-the-loop bookkeeping, CFO analytics, vision receipt
                extraction &amp; anomaly audits
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
            {savedConfig && (
              <>
                <span className="inline-flex items-center gap-1 rounded border border-slate-700 bg-slate-950 px-2 py-1 font-mono text-slate-300">
                  <Cpu className="h-3 w-3 text-sky-400" />
                  {savedConfig.provider} ·{" "}
                  {savedConfig.model || "No model selected"}
                </span>
                {savedConfig.offline_mode && (
                  <span className="inline-flex items-center gap-1 rounded border border-amber-500/30 bg-amber-500/15 px-2 py-1 font-medium text-amber-400">
                    <WifiOff className="h-3 w-3" />
                    Offline Mode
                  </span>
                )}
                {savedConfig.local_only_lock && (
                  <span className="inline-flex items-center gap-1 rounded border border-violet-500/30 bg-violet-500/15 px-2 py-1 font-medium text-violet-400">
                    <Lock className="h-3 w-3" />
                    Local-Only
                  </span>
                )}
                {savedConfig.privacy_redact_pii && !savedConfig.local_only_lock && (
                  <span className="inline-flex items-center gap-1 rounded border border-emerald-500/30 bg-emerald-500/15 px-2 py-1 font-medium text-emerald-400">
                    <Shield className="h-3 w-3" />
                    PII Redacted
                  </span>
                )}
              </>
            )}
          </div>
        </div>

        {/* Sub-tab bar */}
        <div className="mt-2.5 flex items-center gap-1 overflow-x-auto">
          {tabs.map((tab) => {
            const Icon = tab.icon;
            const active = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => setActiveTab(tab.id)}
                className={`inline-flex shrink-0 items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-xs font-medium transition ${
                  active
                    ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                    : "border-transparent bg-transparent text-slate-400 hover:border-slate-800 hover:bg-slate-800/60 hover:text-slate-200"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                <span>{tab.label}</span>
                {tab.badge !== undefined && (
                  <span className="ml-0.5 rounded-full bg-amber-500/20 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-amber-300">
                    {tab.badge}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </div>

      {/* Feedback banners */}
      {(globalError || globalNotice) && (
        <div className="shrink-0 space-y-1 px-4 pt-2">
          {globalError && (
            <div className="flex items-start gap-2 rounded-md border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-300">
              <AlertOctagon className="mt-0.5 h-3.5 w-3.5 shrink-0 text-rose-400" />
              <span className="flex-1">{globalError}</span>
              <button
                type="button"
                onClick={() => setGlobalError(null)}
                className="text-rose-400 hover:text-rose-200"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          )}
          {globalNotice && (
            <div className="flex items-start gap-2 rounded-md border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-xs text-emerald-300">
              <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-400" />
              <span className="flex-1">{globalNotice}</span>
              <button
                type="button"
                onClick={() => setGlobalNotice(null)}
                className="text-emerald-400 hover:text-emerald-200"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          )}
        </div>
      )}

      {/* Main Content */}
      <div className="min-h-0 flex-1 overflow-hidden">
        {/* ═══ TAB 1: CHAT COPILOT ═══ */}
        {activeTab === "chat" && (
          <div className="flex h-full min-h-0">
            {/* Left Sidebar: Sessions & Persona Selector */}
            <aside className="flex w-64 shrink-0 flex-col border-r border-slate-800 bg-slate-900/60">
              <div className="border-b border-slate-800 p-2.5">
                <button
                  type="button"
                  onClick={handleNewChat}
                  className="flex w-full items-center justify-center gap-1.5 rounded-md border border-sky-500/40 bg-sky-500/15 px-3 py-1.5 text-xs font-medium text-sky-300 transition hover:bg-sky-500/25"
                >
                  <Plus className="h-3.5 w-3.5" />
                  New Chat
                </button>
              </div>

              {/* Persona Selector */}
              <div className="border-b border-slate-800 p-2.5">
                <div className="mb-1.5 flex items-center justify-between">
                  <span className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                    Specialist Persona
                  </span>
                </div>
                <div className="grid grid-cols-2 gap-1">
                  {PERSONAS.map((p) => {
                    const PIcon = p.icon;
                    const selected = persona === p.id;
                    return (
                      <button
                        key={p.id}
                        type="button"
                        onClick={() => setPersona(p.id)}
                        title={p.description}
                        className={`flex items-center gap-1.5 rounded border px-2 py-1.5 text-[11px] font-medium transition ${
                          selected
                            ? p.badgeClass
                            : "border-slate-800 bg-slate-950/60 text-slate-400 hover:border-slate-700 hover:text-slate-200"
                        }`}
                      >
                        <PIcon className="h-3 w-3 shrink-0" />
                        <span className="truncate">{p.shortLabel}</span>
                      </button>
                    );
                  })}
                </div>
                <p className="mt-1.5 text-[10px] leading-snug text-slate-500">
                  {activePersonaMeta.description}
                </p>
              </div>

              {/* Sessions list */}
              <div className="min-h-0 flex-1 overflow-y-auto p-2">
                <div className="mb-1.5 flex items-center justify-between px-1">
                  <span className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                    Sessions ({sessions.length})
                  </span>
                  <button
                    type="button"
                    onClick={() => void loadSessions()}
                    className="text-slate-500 hover:text-slate-300"
                    title="Refresh sessions"
                  >
                    <RefreshCw className="h-3 w-3" />
                  </button>
                </div>
                {sessions.length === 0 ? (
                  <div className="rounded border border-dashed border-slate-800 px-2.5 py-4 text-center text-[11px] text-slate-500">
                    No prior conversations yet.
                  </div>
                ) : (
                  <div className="space-y-1">
                    {sessions.map((s) => {
                      const active = s.id === activeSessionId;
                      const pm = getPersonaMeta(s.persona);
                      return (
                        <button
                          key={s.id}
                          type="button"
                          onClick={() => void handleSelectSession(s)}
                          className={`w-full rounded-md border px-2.5 py-2 text-left transition ${
                            active
                              ? "border-sky-500/40 bg-sky-500/10"
                              : "border-transparent bg-slate-950/40 hover:border-slate-800 hover:bg-slate-800/50"
                          }`}
                        >
                          <div className="truncate text-xs font-medium text-slate-200">
                            {s.title || "Untitled session"}
                          </div>
                          <div className="mt-1 flex items-center justify-between gap-1 text-[10px] text-slate-500">
                            <span
                              className={`rounded px-1.5 py-0.2 font-medium ${pm.badgeClass}`}
                            >
                              {pm.shortLabel}
                            </span>
                            <span>{s.message_count} msgs</span>
                          </div>
                          <div className="mt-0.5 text-[10px] text-slate-500">
                            {formatShortTime(s.updated_at)}
                          </div>
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>
            </aside>

            {/* Right Main Chat Stream */}
            <section className="flex min-w-0 flex-1 flex-col bg-slate-950">
              {/* Chat top bar */}
              <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-slate-800 bg-slate-900/40 px-4 py-2">
                <div className="flex items-center gap-2">
                  <span
                    className={`inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] font-medium ${activePersonaMeta.badgeClass}`}
                  >
                    <activePersonaMeta.icon className="h-3 w-3" />
                    {activePersonaMeta.label}
                  </span>
                  <span className="truncate text-xs text-slate-400">
                    {activeSessionId
                      ? sessions.find((s) => s.id === activeSessionId)?.title ??
                        "Active Conversation"
                      : "New conversation"}
                  </span>
                </div>

                <div className="flex flex-wrap items-center gap-4">
                  <label className="inline-flex cursor-pointer select-none items-center gap-1.5 text-[11px] text-slate-300">
                    <input
                      type="checkbox"
                      checked={includeLiveContext}
                      onChange={(e) => setIncludeLiveContext(e.target.checked)}
                      className="h-3.5 w-3.5 rounded border-slate-700 bg-slate-900 text-emerald-500 focus:ring-emerald-500/40"
                    />
                    <span>Include live financial context</span>
                  </label>
                  <label className="inline-flex cursor-pointer select-none items-center gap-1.5 text-[11px] text-slate-300">
                    <input
                      type="checkbox"
                      checked={enableToolLoop}
                      onChange={(e) => setEnableToolLoop(e.target.checked)}
                      className="h-3.5 w-3.5 rounded border-slate-700 bg-slate-900 text-sky-500 focus:ring-sky-500/40"
                    />
                    <span>Autonomous tool loop (up to 4 steps)</span>
                  </label>
                </div>
              </div>

              {/* Message stream */}
              <div className="min-h-0 flex-1 overflow-y-auto px-4 py-4">
                {loadingMessages ? (
                  <div className="flex h-40 items-center justify-center gap-2 text-xs text-slate-400">
                    <Loader2 className="h-4 w-4 animate-spin text-sky-400" />
                    Loading conversation...
                  </div>
                ) : messages.length === 0 ? (
                  <div className="mx-auto max-w-2xl py-6">
                    <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-5 text-center">
                      <div className="mx-auto mb-2.5 flex h-10 w-10 items-center justify-center rounded-full border border-sky-500/30 bg-sky-500/15 text-sky-400">
                        <Bot className="h-5 w-5" />
                      </div>
                      <h2 className="text-sm font-semibold text-slate-100">
                        Ask your {activePersonaMeta.label} Agent
                      </h2>
                      <p className="mt-1 text-xs text-slate-400">
                        Read-only ledger queries run automatically. Any write
                        actions (journal entries, bills, invoices, bank
                        categorizations) are staged safely in the Proposals
                        Queue for human approval.
                      </p>

                      {/* Starter prompts */}
                      <div className="mt-4 grid gap-2 text-left sm:grid-cols-2">
                        {BUILT_IN_PROMPTS.map((bp, idx) => {
                          const pm = getPersonaMeta(bp.persona);
                          return (
                            <button
                              key={idx}
                              type="button"
                              onClick={() => {
                                setPersona(bp.persona);
                                void handleSendChat(bp.prompt);
                              }}
                              className="group rounded-md border border-slate-800 bg-slate-950/70 p-2.5 transition hover:border-sky-500/40 hover:bg-slate-900"
                            >
                              <div className="flex items-center justify-between gap-2">
                                <span className="text-xs font-medium text-slate-200 group-hover:text-sky-300">
                                  {bp.title}
                                </span>
                                <span
                                  className={`shrink-0 rounded px-1.5 py-0.5 text-[9px] font-medium ${pm.badgeClass}`}
                                >
                                  {pm.shortLabel}
                                </span>
                              </div>
                              <p className="mt-1 line-clamp-2 text-[11px] text-slate-500">
                                {bp.prompt}
                              </p>
                            </button>
                          );
                        })}
                      </div>

                      {/* Saved custom prompts preview */}
                      {prompts.length > 0 && (
                        <div className="mt-4 border-t border-slate-800 pt-3 text-left">
                          <div className="mb-2 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                            Your Saved Prompts
                          </div>
                          <div className="flex flex-wrap gap-1.5">
                            {prompts.slice(0, 6).map((cp) => (
                              <button
                                key={cp.id}
                                type="button"
                                onClick={() => {
                                  if (PERSONAS.some((x) => x.id === cp.persona)) {
                                    setPersona(cp.persona as PersonaId);
                                  }
                                  void handleSendChat(cp.prompt_text);
                                }}
                                className="inline-flex items-center gap-1 rounded-full border border-slate-700 bg-slate-950 px-2.5 py-1 text-[11px] text-slate-300 transition hover:border-emerald-500/40 hover:text-emerald-300"
                              >
                                <BookMarked className="h-3 w-3 text-emerald-400" />
                                {cp.title}
                              </button>
                            ))}
                          </div>
                        </div>
                      )}
                    </div>
                  </div>
                ) : (
                  <div className="mx-auto max-w-3xl space-y-3">
                    {messages.map((msg) => {
                      const isUser = msg.role.toLowerCase() === "user";
                      const meta = turnMeta[msg.id];
                      const parsedTools =
                        meta?.toolsUsed ??
                        parseToolsFromJson(msg.tool_calls_json);
                      const usedOffline = meta?.usedOfflineFallback ?? false;
                      const inlineProposals = meta?.proposals ?? [];
                      const isRich = !isUser && hasRichContent(msg.content);

                      return (
                        <div
                          key={msg.id}
                          className={`flex gap-2.5 ${
                            isUser ? "justify-end" : "justify-start"
                          }`}
                        >
                          {!isUser && (
                            <div className="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-sky-500/30 bg-sky-500/15 text-sky-400">
                              <Bot className="h-4 w-4" />
                            </div>
                          )}

                          <div
                            className={`space-y-2 ${
                              isRich
                                ? "w-full max-w-[96%]"
                                : "max-w-[85%]"
                            } ${isUser ? "items-end" : "items-start"}`}
                          >
                            <div
                              className={`rounded-lg border px-3 py-2 text-xs leading-relaxed ${
                                isUser
                                  ? "border-sky-500/40 bg-sky-500/15 text-slate-100"
                                  : "border-slate-800 bg-slate-900 text-slate-200"
                              }`}
                            >
                              <ChatMessageRenderer
                                content={msg.content}
                                isUser={isUser}
                              />
                            </div>

                            {/* Tool badges & offline fallback indicator */}
                            {!isUser &&
                              (parsedTools.length > 0 || usedOffline) && (
                                <div className="flex flex-wrap items-center gap-1.5">
                                  {usedOffline && (
                                    <span className="inline-flex items-center gap-1 rounded border border-amber-500/30 bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-medium text-amber-300">
                                      <WifiOff className="h-2.5 w-2.5" />
                                      Offline Fallback
                                    </span>
                                  )}
                                  {parsedTools.map((tool, tIdx) => (
                                    <span
                                      key={tIdx}
                                      className="inline-flex items-center gap-1 rounded border border-slate-700 bg-slate-900 px-1.5 py-0.5 font-mono text-[10px] text-slate-300"
                                    >
                                      <Wrench className="h-2.5 w-2.5 text-sky-400" />
                                      {tool}
                                    </span>
                                  ))}
                                </div>
                              )}

                            {/* Inline Proposal Preview Cards */}
                            {!isUser && inlineProposals.length > 0 && (
                              <div className="space-y-2 pt-1">
                                {inlineProposals.map((prop) => {
                                  const tMeta = getProposalTypeMeta(
                                    prop.proposal_type
                                  );
                                  const isBusy = busyProposalId === prop.id;
                                  return (
                                    <div
                                      key={prop.id}
                                      className="rounded-lg border border-slate-700 bg-slate-900/90 p-3 shadow-sm"
                                    >
                                      <div className="flex flex-wrap items-start justify-between gap-2">
                                        <div className="space-y-1">
                                          <div className="flex flex-wrap items-center gap-1.5">
                                            <span
                                              className={`rounded px-1.5 py-0.5 text-[10px] font-medium ${tMeta.badgeClass}`}
                                            >
                                              {tMeta.label}
                                            </span>
                                            <span
                                              className={`rounded px-1.5 py-0.5 text-[10px] font-medium ${getStatusBadgeClass(
                                                prop.status
                                              )}`}
                                            >
                                              {prop.status}
                                            </span>
                                            <span
                                              className={`rounded border px-1.5 py-0.5 font-mono text-[10px] ${getConfidenceBadgeClass(
                                                prop.confidence
                                              )}`}
                                            >
                                              {formatConfidencePct(
                                                prop.confidence
                                              )}{" "}
                                              conf
                                            </span>
                                          </div>
                                          <div className="text-xs font-semibold text-slate-100">
                                            {prop.title}
                                          </div>
                                          <p className="text-[11px] text-slate-400">
                                            {prop.summary}
                                          </p>
                                        </div>

                                        {prop.status === "PENDING" && (
                                          <div className="flex shrink-0 items-center gap-1.5">
                                            <button
                                              type="button"
                                              disabled={isBusy}
                                              onClick={() =>
                                                void handleApproveProposal(
                                                  prop.id
                                                )
                                              }
                                              className="inline-flex items-center gap-1 rounded border border-emerald-500/40 bg-emerald-500/20 px-2 py-1 text-[11px] font-medium text-emerald-300 transition hover:bg-emerald-500/30 disabled:opacity-50"
                                            >
                                              {isBusy ? (
                                                <Loader2 className="h-3 w-3 animate-spin" />
                                              ) : (
                                                <Check className="h-3 w-3" />
                                              )}
                                              Approve &amp; Post
                                            </button>
                                            <button
                                              type="button"
                                              disabled={isBusy}
                                              onClick={() =>
                                                void handleRejectProposal(
                                                  prop.id
                                                )
                                              }
                                              className="inline-flex items-center gap-1 rounded border border-rose-500/40 bg-rose-500/15 px-2 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-500/25 disabled:opacity-50"
                                            >
                                              <XCircle className="h-3 w-3" />
                                              Reject
                                            </button>
                                          </div>
                                        )}
                                      </div>

                                      <div className="mt-2.5">
                                        <ProposalPayloadPreview
                                          proposal={prop}
                                          accountLookup={accountLookup}
                                          compact
                                        />
                                      </div>
                                    </div>
                                  );
                                })}
                              </div>
                            )}

                            <div
                              className={`text-[10px] text-slate-500 ${
                                isUser ? "text-right" : "text-left"
                              }`}
                            >
                              {formatShortTime(msg.created_at)}
                            </div>
                          </div>

                          {isUser && (
                            <div className="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-slate-700 bg-slate-800 text-slate-300">
                              <User className="h-4 w-4" />
                            </div>
                          )}
                        </div>
                      );
                    })}

                    {sendingChat && (
                      <div className="flex items-start gap-2.5">
                        <div className="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-sky-500/40 bg-sky-500/15 text-sky-400">
                          <Loader2 className="h-4 w-4 animate-spin" />
                        </div>
                        <div
                          className={`rounded-lg border border-sky-500/30 bg-slate-900/95 px-3.5 py-2.5 shadow-sm ${
                            streamingText && hasRichContent(streamingText)
                              ? "w-full max-w-[96%]"
                              : "min-w-[280px] max-w-[85%]"
                          }`}
                        >
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="flex items-center gap-2 text-xs font-medium text-slate-100">
                              <span>
                                {savedConfig?.offline_mode
                                  ? "Running offline accounting analysis..."
                                  : streamingText
                                  ? `Streaming from ${activeSavedProviderLabel} (${
                                      savedConfig?.model || "no model"
                                    })...`
                                  : `Waiting on ${activeSavedProviderLabel} (${
                                      savedConfig?.model || "no model"
                                    })...`}
                              </span>
                              <span
                                className="inline-flex items-center gap-0.5"
                                aria-hidden="true"
                              >
                                <span
                                  className="h-1.5 w-1.5 animate-bounce rounded-full bg-sky-400"
                                  style={{ animationDelay: "0ms" }}
                                />
                                <span
                                  className="h-1.5 w-1.5 animate-bounce rounded-full bg-sky-400"
                                  style={{ animationDelay: "150ms" }}
                                />
                                <span
                                  className="h-1.5 w-1.5 animate-bounce rounded-full bg-sky-400"
                                  style={{ animationDelay: "300ms" }}
                                />
                              </span>
                            </div>
                            <span className="rounded border border-slate-700 bg-slate-950 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-sky-300 tabular-nums">
                              {chatWaitSeconds}s
                            </span>
                          </div>

                          {activeToolStep && (
                            <div className="mt-2 inline-flex items-center gap-1.5 rounded border border-violet-500/40 bg-violet-500/15 px-2 py-0.5 font-mono text-[10px] text-violet-300">
                              <Wrench className="h-3 w-3 animate-pulse" />
                              Running read-only tool: {activeToolStep}...
                            </div>
                          )}

                          {streamingText ? (
                            <div className="mt-2 border-t border-slate-800/80 pt-2 text-xs leading-relaxed text-slate-200">
                              <ChatMessageRenderer content={streamingText} />
                            </div>
                          ) : (
                            <p className="mt-1 text-[11px] text-slate-400">
                              {cancellingStream
                                ? "Stopping stream and saving partial response..."
                                : savedConfig?.offline_mode
                                ? "Evaluating live ledger metrics locally without network calls."
                                : chatWaitSeconds >= 8
                                ? "Still waiting on provider response — you can keep browsing Ledger while it finishes."
                                : "Gathering live ledger context & querying model..."}
                            </p>
                          )}
                        </div>
                      </div>
                    )}
                    <div ref={chatEndRef} />
                  </div>
                )}
              </div>

              {/* Composer */}
              <div
                onDragOver={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  if (!isDraggingFiles) setIsDraggingFiles(true);
                }}
                onDragLeave={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  setIsDraggingFiles(false);
                }}
                onDrop={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  setIsDraggingFiles(false);
                  if (e.dataTransfer?.files?.length) {
                    void handleFilesAdded(e.dataTransfer.files);
                  }
                }}
                className={`shrink-0 border-t px-4 py-2.5 transition ${
                  isDraggingFiles
                    ? "border-dashed border-sky-400 bg-sky-500/10"
                    : "border-slate-800 bg-slate-900/70"
                }`}
              >
                {/* Quick prompt chips strip */}
                <div className="mb-2 flex items-center gap-1.5 overflow-x-auto pb-0.5">
                  {BUILT_IN_PROMPTS.slice(0, 3).map((bp, i) => (
                    <button
                      key={`bi-${i}`}
                      type="button"
                      onClick={() => setChatInput(bp.prompt)}
                      className="shrink-0 rounded-full border border-slate-800 bg-slate-950 px-2.5 py-0.5 text-[11px] text-slate-400 transition hover:border-sky-500/40 hover:text-sky-300"
                    >
                      {bp.title}
                    </button>
                  ))}
                  {prompts.slice(0, 4).map((cp) => (
                    <button
                      key={cp.id}
                      type="button"
                      onClick={() => handleUsePromptInChat(cp)}
                      className="inline-flex shrink-0 items-center gap-1 rounded-full border border-slate-800 bg-slate-950 px-2.5 py-0.5 text-[11px] text-emerald-400/90 transition hover:border-emerald-500/40 hover:text-emerald-300"
                    >
                      <BookMarked className="h-2.5 w-2.5" />
                      {cp.title}
                    </button>
                  ))}
                </div>

                {/* Removable attachment pills */}
                {attachments.length > 0 && (
                  <div className="mb-2 flex flex-wrap items-center gap-1.5">
                    {attachments.map((att, idx) => {
                      const ext =
                        att.file_name.split(".").pop()?.toUpperCase() ||
                        (att.base64_data ? "FILE" : "TEXT");
                      return (
                        <span
                          key={`${att.file_name}-${idx}`}
                          className="inline-flex items-center gap-1.5 rounded-md border border-slate-700 bg-slate-950 px-2 py-1 text-[11px] text-slate-200"
                        >
                          <Paperclip className="h-3 w-3 text-sky-400" />
                          <span className="max-w-[180px] truncate font-medium">
                            {att.file_name}
                          </span>
                          <span className="rounded bg-slate-800 px-1 py-0.5 font-mono text-[9px] text-slate-400">
                            {ext}
                          </span>
                          <button
                            type="button"
                            onClick={() => handleRemoveAttachment(idx)}
                            className="text-slate-400 hover:text-rose-400"
                            title="Remove attachment"
                          >
                            <X className="h-3 w-3" />
                          </button>
                        </span>
                      );
                    })}
                  </div>
                )}

                <input
                  ref={attachInputRef}
                  type="file"
                  multiple
                  accept=".pdf,.csv,.txt,.json,.md,.png,.jpg,.jpeg,.webp"
                  className="hidden"
                  onChange={(e) => {
                    if (e.target.files?.length) {
                      void handleFilesAdded(e.target.files);
                    }
                    e.target.value = "";
                  }}
                />

                <div className="flex items-end gap-2">
                  <button
                    type="button"
                    onClick={() => attachInputRef.current?.click()}
                    className="inline-flex h-[42px] shrink-0 items-center justify-center gap-1 rounded-md border border-slate-700 bg-slate-950 px-2.5 text-xs font-medium text-slate-300 transition hover:border-sky-500/40 hover:text-sky-300"
                    title="Attach PDF, CSV, TXT, JSON, MD, or image files (or drag & drop here)"
                  >
                    <Paperclip className="h-3.5 w-3.5" />
                    <span className="hidden sm:inline">Attach</span>
                  </button>
                  <textarea
                    rows={2}
                    value={chatInput}
                    onChange={(e) => setChatInput(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" && !e.shiftKey) {
                        e.preventDefault();
                        void handleSendChat();
                      }
                    }}
                    placeholder={
                      isDraggingFiles
                        ? "Drop files here to attach (PDF, CSV, TXT, JSON, MD, images)..."
                        : `Ask ${activePersonaMeta.label} to analyze reports, draft JEs, or drop files... (Enter to send, Shift+Enter for newline)`
                    }
                    className="min-h-[42px] flex-1 resize-none rounded-md border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none"
                  />
                  {sendingChat && (
                    <button
                      type="button"
                      disabled={cancellingStream}
                      onClick={() => void handleStopStream()}
                      className="inline-flex h-[42px] shrink-0 items-center gap-1.5 rounded-md border border-rose-500/50 bg-rose-500/20 px-3 text-xs font-semibold text-rose-300 transition hover:bg-rose-500/30 disabled:opacity-50"
                      title="Cancel streaming response"
                    >
                      <Square className="h-3 w-3 fill-current" />
                      <span>{cancellingStream ? "Stopping..." : "Stop"}</span>
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={sendingChat || !chatInput.trim()}
                    onClick={() => void handleSendChat()}
                    className="inline-flex h-[42px] shrink-0 items-center gap-1.5 rounded-md border border-sky-500/50 bg-sky-500 px-3.5 text-xs font-semibold text-slate-950 transition hover:bg-sky-400 disabled:cursor-not-allowed disabled:opacity-40"
                  >
                    {sendingChat ? (
                      <>
                        <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        <span>Waiting ({chatWaitSeconds}s)</span>
                      </>
                    ) : (
                      <>
                        <Send className="h-3.5 w-3.5" />
                        <span>Send</span>
                      </>
                    )}
                  </button>
                </div>
              </div>
            </section>
          </div>
        )}

        {/* ═══ TAB 2: PROPOSALS QUEUE ═══ */}
        {activeTab === "proposals" && (
          <div className="flex h-full min-h-0 flex-col">
            {/* Toolbar */}
            <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-slate-800 bg-slate-900/50 px-4 py-2.5">
              <div className="flex items-center gap-1">
                {(
                  ["PENDING", "APPROVED", "REJECTED", "ALL"] as ProposalFilter[]
                ).map((f) => {
                  const active = proposalFilter === f;
                  return (
                    <button
                      key={f}
                      type="button"
                      onClick={() => setProposalFilter(f)}
                      className={`rounded-md border px-2.5 py-1 text-xs font-medium transition ${
                        active
                          ? "border-amber-500/50 bg-amber-500/15 text-amber-300"
                          : "border-slate-800 bg-slate-950 text-slate-400 hover:border-slate-700 hover:text-slate-200"
                      }`}
                    >
                      {f}
                      {f === "PENDING" && pendingCount > 0
                        ? ` (${pendingCount})`
                        : ""}
                    </button>
                  );
                })}
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  disabled={categorizingFeed}
                  onClick={() => void handleAutoCategorizeBankFeed()}
                  className="inline-flex items-center gap-1.5 rounded-md border border-violet-500/40 bg-violet-500/15 px-2.5 py-1.5 text-xs font-medium text-violet-300 transition hover:bg-violet-500/25 disabled:opacity-50"
                >
                  {categorizingFeed ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Zap className="h-3.5 w-3.5" />
                  )}
                  Auto-Categorize Bank Feed
                </button>

                <input
                  ref={receiptInputRef}
                  type="file"
                  accept="image/*,application/pdf"
                  className="hidden"
                  onChange={(e) => void handleReceiptFileSelected(e)}
                />
                <button
                  type="button"
                  disabled={extractingReceipt}
                  onClick={() => receiptInputRef.current?.click()}
                  className="inline-flex items-center gap-1.5 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1.5 text-xs font-medium text-emerald-300 transition hover:bg-emerald-500/25 disabled:opacity-50"
                >
                  {extractingReceipt ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Upload className="h-3.5 w-3.5" />
                  )}
                  Upload Receipt for Vision AI
                </button>

                <button
                  type="button"
                  onClick={() => void loadProposals(proposalFilter)}
                  className="inline-flex items-center gap-1 rounded-md border border-slate-700 bg-slate-900 px-2 py-1.5 text-xs text-slate-300 hover:bg-slate-800"
                  title="Refresh queue"
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>

            {/* List */}
            <div className="min-h-0 flex-1 overflow-y-auto p-4">
              {loadingProposals ? (
                <div className="flex h-40 items-center justify-center gap-2 text-xs text-slate-400">
                  <Loader2 className="h-4 w-4 animate-spin text-sky-400" />
                  Loading proposals...
                </div>
              ) : proposals.length === 0 ? (
                <div className="mx-auto max-w-md rounded-lg border border-dashed border-slate-800 bg-slate-900/40 p-8 text-center">
                  <Archive className="mx-auto mb-2 h-8 w-8 text-slate-600" />
                  <h3 className="text-sm font-medium text-slate-200">
                    No {proposalFilter === "ALL" ? "" : proposalFilter.toLowerCase()}{" "}
                    proposals
                  </h3>
                  <p className="mt-1 text-xs text-slate-500">
                    Ask the Chat Copilot to draft entries, run Auto-Categorize
                    Bank Feed, or upload a receipt image to extract a draft
                    vendor bill.
                  </p>
                </div>
              ) : (
                <div className="mx-auto max-w-5xl space-y-3">
                  {proposals.map((prop) => {
                    const tMeta = getProposalTypeMeta(prop.proposal_type);
                    const isBusy = busyProposalId === prop.id;
                    const isRejecting = rejectingId === prop.id;

                    return (
                      <article
                        key={prop.id}
                        className="rounded-lg border border-slate-800 bg-slate-900/80 p-3.5 transition hover:border-slate-700"
                      >
                        <div className="flex flex-wrap items-start justify-between gap-3">
                          <div className="min-w-0 flex-1 space-y-1">
                            <div className="flex flex-wrap items-center gap-1.5">
                              <span
                                className={`rounded px-2 py-0.5 text-[10px] font-semibold ${tMeta.badgeClass}`}
                              >
                                {tMeta.label}
                              </span>
                              <span
                                className={`rounded px-2 py-0.5 text-[10px] font-semibold ${getStatusBadgeClass(
                                  prop.status
                                )}`}
                              >
                                {prop.status}
                              </span>
                              <span
                                className={`inline-flex items-center gap-1 rounded border px-1.5 py-0.5 font-mono text-[10px] font-medium ${getConfidenceBadgeClass(
                                  prop.confidence
                                )}`}
                              >
                                <Activity className="h-2.5 w-2.5" />
                                {formatConfidencePct(prop.confidence)} confidence
                              </span>
                              <span className="inline-flex items-center gap-1 text-[10px] text-slate-500">
                                <Clock className="h-2.5 w-2.5" />
                                {formatShortTime(prop.created_at)}
                              </span>
                            </div>

                            <h3 className="text-sm font-semibold text-slate-100">
                              {prop.title}
                            </h3>
                            <p className="text-xs text-slate-400">
                              {prop.summary}
                            </p>
                          </div>

                          {prop.status === "PENDING" && (
                            <div className="flex shrink-0 items-center gap-2">
                              <button
                                type="button"
                                disabled={isBusy}
                                onClick={() =>
                                  void handleApproveProposal(prop.id)
                                }
                                className="inline-flex items-center gap-1.5 rounded-md border border-emerald-500/40 bg-emerald-500/20 px-3 py-1.5 text-xs font-semibold text-emerald-300 transition hover:bg-emerald-500/30 disabled:opacity-50"
                              >
                                {isBusy ? (
                                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                                ) : (
                                  <CheckCircle2 className="h-3.5 w-3.5" />
                                )}
                                Approve &amp; Post
                              </button>
                              <button
                                type="button"
                                disabled={isBusy}
                                onClick={() => {
                                  setRejectingId(isRejecting ? null : prop.id);
                                  setRejectReason("");
                                }}
                                className="inline-flex items-center gap-1.5 rounded-md border border-rose-500/40 bg-rose-500/15 px-3 py-1.5 text-xs font-medium text-rose-300 transition hover:bg-rose-500/25 disabled:opacity-50"
                              >
                                <XCircle className="h-3.5 w-3.5" />
                                Reject
                              </button>
                            </div>
                          )}
                        </div>

                        {/* Optional reject reason inline drawer */}
                        {isRejecting && (
                          <div className="mt-3 flex flex-wrap items-center gap-2 rounded-md border border-rose-500/30 bg-rose-500/10 p-2.5">
                            <input
                              type="text"
                              value={rejectReason}
                              onChange={(e) => setRejectReason(e.target.value)}
                              placeholder="Optional rejection reason (stored in audit trail)..."
                              className="min-w-[220px] flex-1 rounded border border-slate-700 bg-slate-950 px-2.5 py-1.5 text-xs text-slate-100 placeholder-slate-500 focus:border-rose-500 focus:outline-none"
                            />
                            <button
                              type="button"
                              disabled={isBusy}
                              onClick={() =>
                                void handleRejectProposal(prop.id, rejectReason)
                              }
                              className="rounded border border-rose-500/50 bg-rose-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-rose-400 disabled:opacity-50"
                            >
                              Confirm Reject
                            </button>
                            <button
                              type="button"
                              onClick={() => setRejectingId(null)}
                              className="rounded border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-xs text-slate-300 hover:bg-slate-800"
                            >
                              Cancel
                            </button>
                          </div>
                        )}

                        <div className="mt-3">
                          <ProposalPayloadPreview
                            proposal={prop}
                            accountLookup={accountLookup}
                          />
                        </div>

                        {(prop.review_note || prop.reviewed_at) && (
                          <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 border-t border-slate-800 pt-2 text-[11px] text-slate-400">
                            <span>
                              {prop.review_note
                                ? `Note: ${prop.review_note}`
                                : ""}
                            </span>
                            {prop.reviewed_at && (
                              <span className="text-slate-500">
                                Reviewed {formatShortTime(prop.reviewed_at)}
                              </span>
                            )}
                          </div>
                        )}
                      </article>
                    );
                  })}
                </div>
              )}
            </div>
          </div>
        )}

        {/* ═══ TAB 3: MONTH-END ANOMALY AUDIT ═══ */}
        {activeTab === "audit" && (
          <div className="flex h-full min-h-0 flex-col">
            <div className="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-slate-800 bg-slate-900/50 px-4 py-2.5">
              <div className="flex flex-wrap items-center gap-2.5">
                <label className="text-xs font-medium text-slate-300">
                  As-of Date
                </label>
                <input
                  type="date"
                  value={auditAsOfDate}
                  onChange={(e) => setAuditAsOfDate(e.target.value)}
                  className="rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
                />
                <button
                  type="button"
                  disabled={runningAudit}
                  onClick={() => void handleRunAudit()}
                  className="inline-flex items-center gap-1.5 rounded-md border border-sky-500/50 bg-sky-500 px-3 py-1.5 text-xs font-semibold text-slate-950 transition hover:bg-sky-400 disabled:opacity-50"
                >
                  {runningAudit ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <FileSearch className="h-3.5 w-3.5" />
                  )}
                  Run Anomaly Audit
                </button>
              </div>

              {auditReport && (
                <div className="flex items-center gap-1">
                  {(["ALL", "HIGH", "MEDIUM", "LOW"] as SeverityFilter[]).map(
                    (sev) => {
                      const active = severityFilter === sev;
                      const count =
                        sev === "ALL"
                          ? auditReport.findings.length
                          : auditCounts[sev];
                      return (
                        <button
                          key={sev}
                          type="button"
                          onClick={() => setSeverityFilter(sev)}
                          className={`rounded border px-2 py-1 text-[11px] font-medium transition ${
                            active
                              ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                              : "border-slate-800 bg-slate-950 text-slate-400 hover:text-slate-200"
                          }`}
                        >
                          {sev} ({count})
                        </button>
                      );
                    }
                  )}
                </div>
              )}
            </div>

            <div className="min-h-0 flex-1 overflow-y-auto p-4">
              {!auditReport ? (
                <div className="mx-auto max-w-lg rounded-lg border border-dashed border-slate-800 bg-slate-900/40 p-10 text-center">
                  <ShieldCheck className="mx-auto mb-2.5 h-9 w-9 text-slate-600" />
                  <h3 className="text-sm font-semibold text-slate-200">
                    Run a Month-End Anomaly Audit
                  </h3>
                  <p className="mt-1 text-xs text-slate-400">
                    Inspects trial balance integrity, aged AR/AP, negative
                    balances, uncategorized bank feed items, duplicate charges,
                    and posting outliers as of your chosen closing date.
                  </p>
                </div>
              ) : (
                <div className="mx-auto max-w-5xl space-y-4">
                  {/* Health score & Summary banner */}
                  <div className="flex flex-wrap items-center gap-4 rounded-lg border border-slate-800 bg-slate-900 p-4">
                    <div
                      className={`flex h-20 w-20 shrink-0 flex-col items-center justify-center rounded-full border-4 ${
                        auditReport.health_score >= 85
                          ? "border-emerald-500/60 bg-emerald-500/10 text-emerald-400"
                          : auditReport.health_score >= 60
                          ? "border-amber-500/60 bg-amber-500/10 text-amber-400"
                          : "border-rose-500/60 bg-rose-500/10 text-rose-400"
                      }`}
                    >
                      <span className="font-mono text-2xl font-bold leading-none">
                        {auditReport.health_score}
                      </span>
                      <span className="mt-0.5 text-[9px] font-semibold uppercase tracking-wider text-slate-400">
                        Health
                      </span>
                    </div>

                    <div className="min-w-0 flex-1 space-y-1.5">
                      <div className="flex flex-wrap items-center gap-2">
                        <h3 className="text-sm font-semibold text-slate-100">
                          Books Health Score: {auditReport.health_score} / 100
                        </h3>
                        <span className="rounded border border-slate-700 bg-slate-950 px-2 py-0.5 font-mono text-[10px] text-slate-400">
                          As of {auditReport.as_of_date}
                        </span>
                      </div>
                      <p className="text-xs leading-relaxed text-slate-300">
                        {auditReport.summary}
                      </p>
                      <div className="flex flex-wrap items-center gap-3 pt-1 text-[11px]">
                        <span className="inline-flex items-center gap-1 font-medium text-rose-400">
                          <ShieldAlert className="h-3.5 w-3.5" />
                          {auditCounts.HIGH} High
                        </span>
                        <span className="inline-flex items-center gap-1 font-medium text-amber-400">
                          <AlertTriangle className="h-3.5 w-3.5" />
                          {auditCounts.MEDIUM} Medium
                        </span>
                        <span className="inline-flex items-center gap-1 font-medium text-sky-400">
                          <Info className="h-3.5 w-3.5" />
                          {auditCounts.LOW} Low
                        </span>
                      </div>
                    </div>
                  </div>

                  {/* Findings list */}
                  {filteredAuditFindings.length === 0 ? (
                    <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-6 text-center text-xs text-emerald-300">
                      <CheckCircle2 className="mx-auto mb-1.5 h-6 w-6 text-emerald-400" />
                      No findings matching this severity filter.
                    </div>
                  ) : (
                    <div className="space-y-2.5">
                      {filteredAuditFindings.map((finding, idx) => {
                        const sev = finding.severity.toUpperCase();
                        const style =
                          sev === "HIGH"
                            ? {
                                border: "border-rose-500/40",
                                badge:
                                  "bg-rose-500/15 text-rose-300 border border-rose-500/40",
                                icon: ShieldAlert,
                                iconColor: "text-rose-400",
                              }
                            : sev === "MEDIUM"
                            ? {
                                border: "border-amber-500/40",
                                badge:
                                  "bg-amber-500/15 text-amber-300 border border-amber-500/40",
                                icon: AlertTriangle,
                                iconColor: "text-amber-400",
                              }
                            : {
                                border: "border-sky-500/35",
                                badge:
                                  "bg-sky-500/15 text-sky-300 border border-sky-500/35",
                                icon: Info,
                                iconColor: "text-sky-400",
                              };
                        const FIcon = style.icon;
                        return (
                          <div
                            key={idx}
                            className={`rounded-lg border ${style.border} bg-slate-900/90 p-3.5`}
                          >
                            <div className="flex items-start gap-2.5">
                              <FIcon
                                className={`mt-0.5 h-4 w-4 shrink-0 ${style.iconColor}`}
                              />
                              <div className="min-w-0 flex-1 space-y-1.5">
                                <div className="flex flex-wrap items-center gap-1.5">
                                  <span
                                    className={`rounded px-1.5 py-0.5 text-[10px] font-bold ${style.badge}`}
                                  >
                                    {sev}
                                  </span>
                                  <span className="rounded border border-slate-700 bg-slate-950 px-1.5 py-0.5 font-mono text-[10px] text-slate-400">
                                    {finding.category}
                                  </span>
                                  <h4 className="text-xs font-semibold text-slate-100">
                                    {finding.title}
                                  </h4>
                                </div>
                                <p className="text-xs leading-relaxed text-slate-300">
                                  {finding.detail}
                                </p>
                                <div className="flex items-start gap-1.5 rounded border border-slate-800 bg-slate-950/90 px-2.5 py-1.5 text-[11px] text-emerald-300">
                                  <Sparkles className="mt-0.5 h-3 w-3 shrink-0 text-emerald-400" />
                                  <div>
                                    <span className="font-semibold text-emerald-400">
                                      Suggested action:{" "}
                                    </span>
                                    <span className="text-slate-200">
                                      {finding.suggested_action}
                                    </span>
                                  </div>
                                </div>
                              </div>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
        )}

        {/* ═══ TAB 4: PROMPT LIBRARY ═══ */}
        {activeTab === "prompts" && (
          <div className="grid h-full min-h-0 grid-cols-1 gap-0 lg:grid-cols-[360px_1fr]">
            {/* CRUD Form */}
            <div className="overflow-y-auto border-b border-slate-800 bg-slate-900/50 p-4 lg:border-b-0 lg:border-r">
              <div className="mb-3 flex items-center justify-between">
                <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-300">
                  {editingPromptId ? "Edit Custom Prompt" : "New Custom Prompt"}
                </h2>
                {editingPromptId && (
                  <button
                    type="button"
                    onClick={() => {
                      setEditingPromptId(null);
                      setPromptTitle("");
                      setPromptText("");
                    }}
                    className="text-[11px] text-slate-400 hover:text-slate-200"
                  >
                    Cancel edit
                  </button>
                )}
              </div>

              <form onSubmit={(e) => void handleSavePrompt(e)} className="space-y-3">
                <div>
                  <label className="mb-1 block text-[11px] font-medium text-slate-400">
                    Title
                  </label>
                  <input
                    type="text"
                    required
                    value={promptTitle}
                    onChange={(e) => setPromptTitle(e.target.value)}
                    placeholder="e.g., Monthly Cash Runway Memo"
                    className="w-full rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1.5 text-xs text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none"
                  />
                </div>

                <div>
                  <label className="mb-1 block text-[11px] font-medium text-slate-400">
                    Persona
                  </label>
                  <select
                    value={promptPersona}
                    onChange={(e) =>
                      setPromptPersona(e.target.value as PersonaId)
                    }
                    className="w-full rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1.5 text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
                  >
                    {PERSONAS.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.label} ({p.id})
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label className="mb-1 block text-[11px] font-medium text-slate-400">
                    Prompt Text
                  </label>
                  <textarea
                    required
                    rows={7}
                    value={promptText}
                    onChange={(e) => setPromptText(e.target.value)}
                    placeholder="Write reusable instructions for the accounting agent..."
                    className="w-full resize-y rounded-md border border-slate-700 bg-slate-950 px-2.5 py-2 text-xs leading-relaxed text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none"
                  />
                </div>

                <button
                  type="submit"
                  disabled={
                    savingPrompt || !promptTitle.trim() || !promptText.trim()
                  }
                  className="inline-flex w-full items-center justify-center gap-1.5 rounded-md border border-emerald-500/50 bg-emerald-500 px-3 py-2 text-xs font-semibold text-slate-950 transition hover:bg-emerald-400 disabled:opacity-40"
                >
                  {savingPrompt ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <BookMarked className="h-3.5 w-3.5" />
                  )}
                  {editingPromptId ? "Update Prompt" : "Save Prompt"}
                </button>
              </form>
            </div>

            {/* Saved Prompts List */}
            <div className="flex min-h-0 flex-col">
              <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-slate-800 bg-slate-900/30 px-4 py-2">
                <span className="text-xs font-medium text-slate-300">
                  Saved Prompts ({filteredPrompts.length})
                </span>
                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    onClick={() => setPromptFilterPersona("ALL")}
                    className={`rounded border px-2 py-0.5 text-[11px] ${
                      promptFilterPersona === "ALL"
                        ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                        : "border-slate-800 bg-slate-950 text-slate-400"
                    }`}
                  >
                    All
                  </button>
                  {PERSONAS.map((p) => (
                    <button
                      key={p.id}
                      type="button"
                      onClick={() => setPromptFilterPersona(p.id)}
                      className={`rounded border px-2 py-0.5 text-[11px] ${
                        promptFilterPersona === p.id
                          ? p.badgeClass
                          : "border-slate-800 bg-slate-950 text-slate-400"
                      }`}
                    >
                      {p.shortLabel}
                    </button>
                  ))}
                </div>
              </div>

              <div className="min-h-0 flex-1 overflow-y-auto p-4">
                {filteredPrompts.length === 0 ? (
                  <div className="rounded-lg border border-dashed border-slate-800 bg-slate-900/40 p-8 text-center text-xs text-slate-500">
                    <FileText className="mx-auto mb-2 h-7 w-7 text-slate-600" />
                    No custom prompts saved yet. Create one using the form on
                    the left.
                  </div>
                ) : (
                  <div className="grid gap-3 md:grid-cols-2">
                    {filteredPrompts.map((cp) => {
                      const pm = getPersonaMeta(cp.persona);
                      return (
                        <div
                          key={cp.id}
                          className="flex flex-col justify-between rounded-lg border border-slate-800 bg-slate-900/80 p-3.5"
                        >
                          <div className="space-y-1.5">
                            <div className="flex items-start justify-between gap-2">
                              <h3 className="text-xs font-semibold text-slate-100">
                                {cp.title}
                              </h3>
                              <span
                                className={`shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium ${pm.badgeClass}`}
                              >
                                {pm.shortLabel}
                              </span>
                            </div>
                            <p className="line-clamp-4 whitespace-pre-wrap text-[11px] leading-relaxed text-slate-400">
                              {cp.prompt_text}
                            </p>
                          </div>

                          <div className="mt-3 flex items-center justify-between gap-2 border-t border-slate-800 pt-2.5">
                            <button
                              type="button"
                              onClick={() => handleUsePromptInChat(cp)}
                              className="inline-flex items-center gap-1 rounded border border-sky-500/40 bg-sky-500/15 px-2.5 py-1 text-[11px] font-medium text-sky-300 transition hover:bg-sky-500/25"
                            >
                              <MessageSquare className="h-3 w-3" />
                              Use in Chat
                            </button>
                            <div className="flex items-center gap-1.5">
                              <button
                                type="button"
                                onClick={() => handleEditPrompt(cp)}
                                className="rounded border border-slate-700 bg-slate-950 p-1 text-slate-400 hover:text-slate-100"
                                title="Edit prompt"
                              >
                                <Edit3 className="h-3.5 w-3.5" />
                              </button>
                              <button
                                type="button"
                                onClick={() => void handleDeletePrompt(cp.id)}
                                className="rounded border border-slate-700 bg-slate-950 p-1 text-slate-400 hover:border-rose-500/40 hover:text-rose-400"
                                title="Delete prompt"
                              >
                                <Trash2 className="h-3.5 w-3.5" />
                              </button>
                            </div>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>
          </div>
        )}

        {/* ═══ TAB 5: PROVIDERS & PRIVACY SETTINGS ═══ */}
        {activeTab === "settings" && (
          <div className="h-full overflow-y-auto p-4">
            <div className="mx-auto max-w-5xl space-y-4">
              {/* Provider selector cards */}
              <section className="rounded-lg border border-slate-800 bg-slate-900/70 p-4">
                <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h2 className="text-sm font-semibold text-slate-100">
                      LLM Provider
                    </h2>
                    <p className="text-[11px] text-slate-400">
                      Choose from {PROVIDERS.length} cloud APIs, local air-gapped
                      servers, or any custom OpenAI-compatible gateway.
                    </p>
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    {localOnlyLock && (
                      <span className="inline-flex items-center gap-1 rounded border border-violet-500/40 bg-violet-500/15 px-2 py-0.5 text-[10px] font-medium text-violet-300">
                        <Lock className="h-2.5 w-2.5" />
                        Local-Only Lock active
                      </span>
                    )}
                    {configDirty && (
                      <span className="rounded border border-amber-500/40 bg-amber-500/15 px-2 py-0.5 text-[10px] font-medium text-amber-300">
                        Unsaved changes
                      </span>
                    )}
                  </div>
                </div>

                {/* Category Filter Bar */}
                <div className="mb-3 flex flex-wrap items-center gap-1.5">
                  {(
                    [
                      { id: "all", label: `All (${PROVIDERS.length})` },
                      {
                        id: "cloud",
                        label: `Cloud APIs (${cloudProviderCount})`,
                      },
                      {
                        id: "local",
                        label: `Local & Custom (${localProviderCount})`,
                      },
                    ] as Array<{ id: ProviderCategoryFilter; label: string }>
                  ).map((cat) => {
                    const active = providerCategory === cat.id;
                    return (
                      <button
                        key={cat.id}
                        type="button"
                        onClick={() => setProviderCategory(cat.id)}
                        className={`rounded-md border px-2.5 py-1 text-[11px] font-medium transition ${
                          active
                            ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                            : "border-slate-800 bg-slate-950 text-slate-400 hover:border-slate-700 hover:text-slate-200"
                        }`}
                      >
                        {cat.label}
                      </button>
                    );
                  })}
                </div>

                <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                  {visibleProviders.map((p) => {
                    const selected = provider === p.id;
                    const blockedByLock = localOnlyLock && !p.isLocal && p.category === "cloud";
                    const hasVaultKey = vaultEntries.some(
                      (v) => v.provider === p.id && v.has_api_key
                    );
                    return (
                      <button
                        key={p.id}
                        type="button"
                        onClick={() => handleSelectProvider(p.id)}
                        className={`rounded-lg border p-2.5 text-left transition ${
                          selected
                            ? p.accentClass
                            : blockedByLock
                            ? "border-slate-800/80 bg-slate-950/40 opacity-60 hover:border-slate-700 hover:opacity-90"
                            : "border-slate-800 bg-slate-950/70 hover:border-slate-700"
                        }`}
                      >
                        <div className="flex items-center justify-between gap-1.5">
                          <span className="inline-flex min-w-0 items-center gap-1.5 text-xs font-semibold text-slate-100">
                            {p.isLocal ? (
                              <HardDrive className="h-3.5 w-3.5 shrink-0 text-violet-400" />
                            ) : (
                              <Globe className="h-3.5 w-3.5 shrink-0 text-sky-400" />
                            )}
                            <span className="truncate">{p.name}</span>
                          </span>
                          <div className="flex shrink-0 items-center gap-1">
                            {hasVaultKey && (
                              <span
                                className="inline-flex items-center gap-1 rounded border border-emerald-500/40 bg-emerald-500/15 px-1 py-0.5 text-[9px] font-semibold text-emerald-300"
                                title="API key saved in vault"
                              >
                                <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" />
                                Key Saved
                              </span>
                            )}
                            {localOnlyLock && p.isLocal && (
                              <span className="rounded border border-emerald-500/40 bg-emerald-500/15 px-1 py-0.5 text-[9px] font-semibold text-emerald-300">
                                Local OK
                              </span>
                            )}
                            {blockedByLock && (
                              <span className="rounded border border-rose-500/30 bg-rose-500/10 px-1 py-0.5 text-[9px] font-medium text-rose-300">
                                Blocked
                              </span>
                            )}
                            {selected && (
                              <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
                            )}
                          </div>
                        </div>
                        <p className="mt-1 truncate text-[10px] text-slate-400">
                          {p.subtitle}
                        </p>
                      </button>
                    );
                  })}
                </div>

                {/* Endpoint, Model & API Key */}
                <div className="mt-4 grid gap-3 sm:grid-cols-2">
                  <div>
                    <div className="mb-1 flex flex-wrap items-center justify-between gap-1.5">
                      <div className="flex items-center gap-1.5">
                        <label className="text-[11px] font-medium text-slate-300">
                          Model
                        </label>
                        {discoveredModels.length > 0 && (
                          <span className="rounded border border-emerald-500/30 bg-emerald-500/10 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
                            {discoveredModels.length} model
                            {discoveredModels.length === 1 ? "" : "s"} from{" "}
                            {activeProviderMeta.name}
                          </span>
                        )}
                      </div>
                      <div className="flex items-center gap-2">
                        {discoveredModels.length > 0 && (
                          <button
                            type="button"
                            onClick={() => setUseCustomModel((v) => !v)}
                            className="text-[10px] font-medium text-sky-400 transition hover:text-sky-300"
                          >
                            {useCustomModel
                              ? "Pick from live list"
                              : "Custom model ID"}
                          </button>
                        )}
                        <button
                          type="button"
                          disabled={loadingModels}
                          onClick={() => void fetchProviderModels()}
                          className="inline-flex items-center gap-1 rounded border border-slate-700 bg-slate-950 px-2 py-0.5 text-[10px] font-medium text-slate-300 transition hover:border-sky-500/40 hover:text-sky-300 disabled:opacity-50"
                        >
                          <RefreshCw
                            className={`h-2.5 w-2.5 ${
                              loadingModels ? "animate-spin text-sky-400" : ""
                            }`}
                          />
                          Refresh Models
                        </button>
                      </div>
                    </div>

                    {discoveredModels.length > 0 && !useCustomModel ? (
                      <div className="space-y-1.5">
                        {discoveredModels.length > 10 && (
                          <div className="relative">
                            <Search className="pointer-events-none absolute left-2 top-1/2 h-3 w-3 -translate-y-1/2 text-slate-500" />
                            <input
                              type="text"
                              value={modelFilter}
                              onChange={(e) => setModelFilter(e.target.value)}
                              placeholder="Filter models..."
                              className="w-full rounded-md border border-slate-800 bg-slate-950 py-1 pl-6 pr-2 text-[11px] text-slate-200 placeholder-slate-500 focus:border-sky-500 focus:outline-none"
                            />
                          </div>
                        )}
                        <select
                          value={model}
                          onChange={(e) => setModel(e.target.value)}
                          className="w-full rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
                        >
                          {model.trim() && !modelPresentInFiltered && (
                            <option value={model}>{model} (saved)</option>
                          )}
                          {filteredDiscoveredModels.map((m) => {
                            const label = `${m.display_name}${
                              m.display_name !== m.id ? ` (${m.id})` : ""
                            }${m.detail ? ` · ${m.detail}` : ""}`;
                            return (
                              <option key={m.id} value={m.id}>
                                {label}
                              </option>
                            );
                          })}
                        </select>
                      </div>
                    ) : (
                      <input
                        type="text"
                        value={model}
                        onChange={(e) => setModel(e.target.value)}
                        placeholder="Fetch models above or type a custom model ID..."
                        className="w-full rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1.5 font-mono text-xs text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none"
                      />
                    )}

                    {/* Inline live discovery status */}
                    <div className="mt-1.5 space-y-1">
                      {loadingModels && (
                        <div className="flex items-center gap-1.5 text-[10px] text-sky-400">
                          <Loader2 className="h-3 w-3 animate-spin" />
                          Fetching available models from{" "}
                          {activeProviderMeta.name}...
                        </div>
                      )}
                      {!loadingModels && modelsError && (
                        <div className="rounded border border-amber-500/30 bg-amber-500/10 px-2 py-1.5 text-[10px] text-amber-300">
                          <div className="flex items-start gap-1.5">
                            <AlertTriangle className="mt-0.5 h-3 w-3 shrink-0 text-amber-400" />
                            <span className="flex-1">{modelsError}</span>
                          </div>
                          {offlineMode && (
                            <button
                              type="button"
                              onClick={() => setOfflineMode(false)}
                              className="mt-1.5 inline-flex items-center gap-1 rounded border border-amber-500/40 bg-amber-500/20 px-2 py-0.5 text-[10px] font-medium text-amber-200 transition hover:bg-amber-500/30"
                            >
                              Disable Offline Mode &amp; Fetch Models
                            </button>
                          )}
                        </div>
                      )}
                      {modelsEndpoint && (
                        <div className="truncate font-mono text-[10px] text-slate-500">
                          Source: {modelsEndpoint}
                        </div>
                      )}
                    </div>
                  </div>

                  <div>
                    <label className="mb-1 block text-[11px] font-medium text-slate-300">
                      Base URL
                    </label>
                    <input
                      type="text"
                      value={baseUrl}
                      onChange={(e) => setBaseUrl(e.target.value)}
                      onBlur={() => void fetchProviderModels()}
                      placeholder={activeProviderMeta.baseUrlPlaceholder}
                      className="w-full rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1.5 font-mono text-xs text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none"
                    />
                    <p className="mt-1 text-[10px] text-slate-500">
                      {provider === "openai_compatible"
                        ? "Required for Azure OpenAI, vLLM, LiteLLM, or other OpenAI-compatible gateways."
                        : provider === "bedrock"
                        ? "Enter an AWS region (e.g. us-west-2), a Bedrock Runtime/Mantle URL, or leave blank for us-east-1."
                        : activeProviderMeta.isLocal
                        ? `Default local server: ${activeProviderMeta.defaultBaseUrl}`
                        : `Leave blank to use ${activeProviderMeta.name}'s official API endpoint.`}
                    </p>
                  </div>

                  <div className="sm:col-span-2">
                    <div className="mb-1 flex items-center justify-between">
                      <label className="inline-flex items-center gap-1.5 text-[11px] font-medium text-slate-300">
                        <KeyRound className="h-3 w-3 text-amber-400" />
                        API Key
                        {provider === "bedrock" && (
                          <span className="text-[10px] font-normal text-slate-500">
                            (Amazon Bedrock API Key / Bearer token)
                          </span>
                        )}
                        {!activeProviderMeta.requiresKey && (
                          <span className="text-[10px] font-normal text-slate-500">
                            (not required for local servers)
                          </span>
                        )}
                      </label>
                      {hasSavedKeyForActiveProvider && (
                        <div className="flex items-center gap-2">
                          <span className="font-mono text-[10px] text-emerald-400">
                            Saved: {maskedKeyForActiveProvider || "••••••••"}
                          </span>
                          <button
                            type="button"
                            disabled={deletingVaultKey}
                            onClick={() => void handleDeleteVaultKey()}
                            className="inline-flex items-center gap-1 rounded border border-rose-500/30 bg-rose-500/10 px-1.5 py-0.5 text-[10px] font-medium text-rose-300 transition hover:bg-rose-500/20 disabled:opacity-50"
                            title="Delete saved API key for this provider from the vault"
                          >
                            {deletingVaultKey ? (
                              <Loader2 className="h-2.5 w-2.5 animate-spin" />
                            ) : (
                              <Trash2 className="h-2.5 w-2.5" />
                            )}
                            Clear Saved Key
                          </button>
                        </div>
                      )}
                    </div>
                    <div className="relative">
                      <input
                        type={showApiKey ? "text" : "password"}
                        value={apiKeyInput}
                        onChange={(e) => setApiKeyInput(e.target.value)}
                        onBlur={() => {
                          if (apiKeyInput.trim().length > 0) {
                            void fetchProviderModels();
                          }
                        }}
                        placeholder={
                          hasSavedKeyForActiveProvider
                            ? "Leave blank to keep existing saved API key"
                            : activeProviderMeta.requiresKey
                            ? `Enter ${activeProviderMeta.name} API key...`
                            : "Optional API key (not required for local servers)"
                        }
                        className="w-full rounded-md border border-slate-700 bg-slate-950 py-1.5 pl-2.5 pr-9 font-mono text-xs text-slate-100 placeholder-slate-500 focus:border-sky-500 focus:outline-none"
                      />
                      <button
                        type="button"
                        onClick={() => setShowApiKey((v) => !v)}
                        className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-400 hover:text-slate-200"
                        title={showApiKey ? "Hide API key" : "Show API key"}
                      >
                        {showApiKey ? (
                          <EyeOff className="h-3.5 w-3.5" />
                        ) : (
                          <Eye className="h-3.5 w-3.5" />
                        )}
                      </button>
                    </div>
                  </div>
                </div>

                {/* Temperature & Default Persona */}
                <div className="mt-4 grid gap-4 border-t border-slate-800 pt-4 sm:grid-cols-2">
                  <div>
                    <div className="mb-1 flex items-center justify-between text-[11px]">
                      <span className="font-medium text-slate-300">
                        Temperature
                      </span>
                      <span className="font-mono font-semibold text-sky-400">
                        {temperature.toFixed(2)}
                      </span>
                    </div>
                    <input
                      type="range"
                      min={0}
                      max={1.5}
                      step={0.05}
                      value={temperature}
                      onChange={(e) => setTemperature(Number(e.target.value))}
                      className="h-1.5 w-full cursor-pointer appearance-none rounded-lg bg-slate-800 accent-sky-500"
                    />
                    <div className="mt-1 flex justify-between text-[10px] text-slate-500">
                      <span>0.0 (Deterministic)</span>
                      <span>1.5 (Creative)</span>
                    </div>
                  </div>

                  <div>
                    <label className="mb-1 block text-[11px] font-medium text-slate-300">
                      Default Persona
                    </label>
                    <select
                      value={defaultPersona}
                      onChange={(e) =>
                        setDefaultPersona(e.target.value as PersonaId)
                      }
                      className="w-full rounded-md border border-slate-700 bg-slate-950 px-2.5 py-1.5 text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
                    >
                      {PERSONAS.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.label} — {p.description}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>
              </section>

              {/* Privacy & Air-Gap Security Toggles */}
              <section className="rounded-lg border border-slate-800 bg-slate-900/70 p-4">
                <h2 className="mb-3 flex items-center gap-1.5 text-sm font-semibold text-slate-100">
                  <Shield className="h-4 w-4 text-emerald-400" />
                  Privacy &amp; Air-Gap Controls
                </h2>

                <div className="space-y-2.5">
                  <label className="flex cursor-pointer items-start justify-between gap-3 rounded-md border border-slate-800 bg-slate-950/70 p-3">
                    <div className="space-y-0.5">
                      <div className="text-xs font-medium text-slate-100">
                        Redact PII before cloud calls
                      </div>
                      <div className="text-[11px] text-slate-400">
                        Automatically masks emails, SSNs, EINs, and card/account
                        numbers before sending context to external LLM APIs.
                      </div>
                    </div>
                    <input
                      type="checkbox"
                      checked={redactPii}
                      onChange={(e) => setRedactPii(e.target.checked)}
                      className="mt-0.5 h-4 w-4 shrink-0 rounded border-slate-700 bg-slate-900 text-emerald-500 focus:ring-emerald-500/40"
                    />
                  </label>

                  <label className="flex cursor-pointer items-start justify-between gap-3 rounded-md border border-slate-800 bg-slate-950/70 p-3">
                    <div className="space-y-0.5">
                      <div className="text-xs font-medium text-slate-100">
                        Local-Only Lock (block cloud endpoints)
                      </div>
                      <div className="text-[11px] text-slate-400">
                        Hard-blocks non-loopback endpoints so financial records
                        can only hit localhost / LAN inference servers.
                      </div>
                    </div>
                    <input
                      type="checkbox"
                      checked={localOnlyLock}
                      onChange={(e) => setLocalOnlyLock(e.target.checked)}
                      className="mt-0.5 h-4 w-4 shrink-0 rounded border-slate-700 bg-slate-900 text-violet-500 focus:ring-violet-500/40"
                    />
                  </label>

                  <label className="flex cursor-pointer items-start justify-between gap-3 rounded-md border border-slate-800 bg-slate-950/70 p-3">
                    <div className="space-y-0.5">
                      <div className="text-xs font-medium text-slate-100">
                        Offline Mode
                      </div>
                      <div className="text-[11px] text-slate-400">
                        Never calls any LLM network endpoint; uses Ledger&apos;s
                        built-in deterministic accounting heuristics instead.
                      </div>
                    </div>
                    <input
                      type="checkbox"
                      checked={offlineMode}
                      onChange={(e) => setOfflineMode(e.target.checked)}
                      className="mt-0.5 h-4 w-4 shrink-0 rounded border-slate-700 bg-slate-900 text-amber-500 focus:ring-amber-500/40"
                    />
                  </label>
                </div>

                {/* Action bar */}
                <div className="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-slate-800 pt-4">
                  <button
                    type="button"
                    disabled={testingConn}
                    onClick={() => void handleTestConnection()}
                    className="inline-flex items-center gap-1.5 rounded-md border border-sky-500/40 bg-sky-500/15 px-3 py-1.5 text-xs font-medium text-sky-300 transition hover:bg-sky-500/25 disabled:opacity-50"
                  >
                    {testingConn ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Activity className="h-3.5 w-3.5" />
                    )}
                    Test Connection
                  </button>

                  <button
                    type="button"
                    disabled={savingConfig}
                    onClick={() => void handleSaveConfig()}
                    className="inline-flex items-center gap-1.5 rounded-md border border-emerald-500/50 bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-slate-950 transition hover:bg-emerald-400 disabled:opacity-50"
                  >
                    {savingConfig ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Check className="h-3.5 w-3.5" />
                    )}
                    Save Configuration
                  </button>
                </div>

                {configDirty && (
                  <p className="mt-2 text-[10px] text-amber-400">
                    Note: Test Connection checks your currently saved
                    configuration. Save changes first to test updated values.
                  </p>
                )}

                {connTestResult && (
                  <div
                    className={`mt-3 rounded-md border p-3 text-xs ${
                      connTestResult.ok
                        ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-200"
                        : "border-rose-500/35 bg-rose-500/10 text-rose-200"
                    }`}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5 font-semibold">
                        {connTestResult.ok ? (
                          <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                        ) : (
                          <AlertOctagon className="h-4 w-4 text-rose-400" />
                        )}
                        {connTestResult.ok
                          ? "Connection succeeded"
                          : "Connection failed"}
                        <span className="font-mono text-[11px] font-normal text-slate-300">
                          ({connTestResult.provider} · {connTestResult.model})
                        </span>
                      </div>
                      <span className="rounded border border-slate-700 bg-slate-950 px-1.5 py-0.5 font-mono text-[10px] text-slate-300">
                        {connTestResult.latency_ms} ms
                      </span>
                    </div>
                    <p className="mt-1 text-[11px] opacity-90">
                      {connTestResult.message}
                    </p>
                  </div>
                )}
              </section>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
