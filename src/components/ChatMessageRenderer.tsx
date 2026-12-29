import React, { useEffect, useId, useMemo, useRef, useState } from "react";
import {
  BarChart3,
  Check,
  ChevronDown,
  ChevronRight,
  Code2,
  Copy,
  Database,
  ExternalLink,
  PieChart as PieChartIcon,
  ShieldCheck,
  Table2,
  TrendingUp,
} from "lucide-react";

export type ChartType = "bar" | "line" | "area" | "pie" | "donut";
export type ValueFormat = "currency" | "percent" | "number";

export interface NormalizedSeries {
  key: string;
  label: string;
  color: string;
}

export interface NormalizedChartSpec {
  type: ChartType;
  title: string;
  subtitle?: string;
  valueFormat: ValueFormat;
  xKey: string;
  series: NormalizedSeries[];
  data: Array<Record<string, string | number>>;
  rawJson: string;
}

const CHART_PALETTE = [
  "#38bdf8", // sky-400
  "#34d399", // emerald-400
  "#fbbf24", // amber-400
  "#a78bfa", // violet-400
  "#fb7185", // rose-400
  "#2dd4bf", // teal-400
  "#f97316", // orange-500
  "#818cf8", // indigo-400
];

function isValidHttpUrl(raw: string): boolean {
  const trimmed = raw.trim();
  if (!/^https?:\/\//i.test(trimmed)) return false;
  try {
    const parsed = new URL(trimmed);
    return parsed.protocol === "http:" || parsed.protocol === "https:";
  } catch {
    return false;
  }
}

function toFiniteNumber(val: unknown): number | null {
  if (typeof val === "number" && Number.isFinite(val)) return val;
  if (typeof val === "string") {
    const cleaned = val.replace(/[$,%\s,]/g, "");
    if (!cleaned) return null;
    const n = Number(cleaned);
    if (Number.isFinite(n)) return n;
  }
  return null;
}

function normalizeChartType(raw: unknown): ChartType {
  const s = typeof raw === "string" ? raw.toLowerCase().trim() : "bar";
  if (s === "line") return "line";
  if (s === "area") return "area";
  if (s === "pie") return "pie";
  if (s === "donut" || s === "doughnut") return "donut";
  return "bar";
}

function normalizeValueFormat(raw: unknown): ValueFormat {
  const s = typeof raw === "string" ? raw.toLowerCase().trim() : "currency";
  if (s === "percent" || s === "percentage" || s === "%") return "percent";
  if (s === "number" || s === "count" || s === "integer") return "number";
  return "currency";
}

function formatChartValue(
  value: number,
  format: ValueFormat,
  compact = false
): string {
  if (!Number.isFinite(value)) return "0";
  const abs = Math.abs(value);
  const sign = value < 0 ? "-" : "";

  if (format === "percent") {
    return `${sign}${abs.toFixed(abs >= 100 ? 0 : 1)}%`;
  }

  if (compact) {
    let suffix = "";
    let scaled = abs;
    if (abs >= 1_000_000_000) {
      scaled = abs / 1_000_000_000;
      suffix = "B";
    } else if (abs >= 1_000_000) {
      scaled = abs / 1_000_000;
      suffix = "M";
    } else if (abs >= 1_000) {
      scaled = abs / 1_000;
      suffix = "k";
    }
    const formatted =
      suffix && scaled < 10
        ? scaled.toFixed(1).replace(/\.0$/, "")
        : Math.round(scaled).toString();
    return format === "currency"
      ? `${sign}$${formatted}${suffix}`
      : `${sign}${formatted}${suffix}`;
  }

  if (format === "currency") {
    const hasFraction = Math.abs(value - Math.round(value)) > 0.005;
    return `${sign}$${abs.toLocaleString(undefined, {
      minimumFractionDigits: hasFraction ? 2 : 0,
      maximumFractionDigits: hasFraction ? 2 : 0,
    })}`;
  }

  return value.toLocaleString(undefined, {
    maximumFractionDigits: 2,
  });
}

function formatNiceTicks(minVal: number, maxVal: number, targetCount = 4): number[] {
  const safeMin = Math.min(0, minVal);
  const safeMax = Math.max(0, maxVal);
  let range = safeMax - safeMin;
  if (range <= 0) {
    range = 100;
    return [0, 25, 50, 75, 100];
  }
  const rawStep = range / targetCount;
  const pow = Math.pow(10, Math.floor(Math.log10(rawStep)));
  const frac = rawStep / pow;
  let niceFrac = 1;
  if (frac <= 1) niceFrac = 1;
  else if (frac <= 2) niceFrac = 2;
  else if (frac <= 2.5) niceFrac = 2.5;
  else if (frac <= 5) niceFrac = 5;
  else niceFrac = 10;
  const step = niceFrac * pow;
  const start = Math.floor(safeMin / step) * step;
  const end = Math.ceil(safeMax / step) * step;
  const ticks: number[] = [];
  for (let v = start; v <= end + step * 0.001; v += step) {
    ticks.push(Math.abs(v) < 1e-9 ? 0 : Number(v.toFixed(6)));
  }
  return ticks;
}

export function normalizeChartSpec(
  raw: unknown,
  strictJsonCheck = false
): NormalizedChartSpec | null {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const obj = raw as Record<string, unknown>;

  if (strictJsonCheck) {
    const hasAllowedType =
      typeof obj.type === "string" &&
      ["bar", "line", "area", "pie", "donut", "doughnut"].includes(
        obj.type.toLowerCase().trim()
      );
    const hasChartJs =
      Array.isArray(obj.labels) &&
      (Array.isArray(obj.datasets) || Array.isArray(obj.values));
    const hasSeries = Array.isArray(obj.series) && Array.isArray(obj.data);
    if (!hasAllowedType && !hasChartJs && !hasSeries) {
      return null;
    }
  }

  const type = normalizeChartType(obj.type);
  const title =
    typeof obj.title === "string" && obj.title.trim()
      ? obj.title.trim()
      : "Chart";
  const subtitle =
    typeof obj.subtitle === "string" && obj.subtitle.trim()
      ? obj.subtitle.trim()
      : undefined;
  const valueFormat = normalizeValueFormat(
    obj.valueFormat ?? obj.value_format ?? obj.format
  );
  const rawJson = JSON.stringify(raw, null, 2);

  // Format 3: Chart.js shorthand { labels, datasets } or { labels, values }
  if (Array.isArray(obj.labels) && obj.labels.length > 0) {
    const labels = obj.labels.map((l) => String(l ?? ""));
    if (Array.isArray(obj.datasets) && obj.datasets.length > 0) {
      const series: NormalizedSeries[] = [];
      const rows: Array<Record<string, string | number>> = labels.map(
        (label) => ({ label })
      );
      obj.datasets.forEach((dsRaw, dsIdx) => {
        if (!dsRaw || typeof dsRaw !== "object") return;
        const ds = dsRaw as Record<string, unknown>;
        const key = `series_${dsIdx}`;
        const label =
          typeof ds.label === "string" && ds.label.trim()
            ? ds.label.trim()
            : `Series ${dsIdx + 1}`;
        const color =
          typeof ds.backgroundColor === "string"
            ? ds.backgroundColor
            : typeof ds.borderColor === "string"
            ? ds.borderColor
            : CHART_PALETTE[dsIdx % CHART_PALETTE.length];
        series.push({ key, label, color });
        const vals = Array.isArray(ds.data) ? ds.data : [];
        labels.forEach((_, idx) => {
          const n = toFiniteNumber(vals[idx]);
          rows[idx][key] = n ?? 0;
        });
      });
      if (series.length > 0 && rows.length > 0) {
        return {
          type,
          title,
          subtitle,
          valueFormat,
          xKey: "label",
          series,
          data: rows,
          rawJson,
        };
      }
    }

    if (Array.isArray(obj.values) && obj.values.length > 0) {
      const rows = labels.map((label, idx) => ({
        label,
        value: toFiniteNumber(obj.values ? (obj.values as unknown[])[idx] : 0) ?? 0,
      }));
      return {
        type,
        title,
        subtitle,
        valueFormat,
        xKey: "label",
        series: [{ key: "value", label: title, color: CHART_PALETTE[0] }],
        data: rows,
        rawJson,
      };
    }
  }

  // Format 1 & 2: { data: [...] } with optional series / xKey
  if (!Array.isArray(obj.data) || obj.data.length === 0) return null;
  const rawRows = obj.data.filter(
    (r): r is Record<string, unknown> =>
      Boolean(r) && typeof r === "object" && !Array.isArray(r)
  );
  if (rawRows.length === 0) return null;

  const first = rawRows[0];
  const xKeyCandidates = [
    typeof obj.xKey === "string" ? obj.xKey : "",
    typeof obj.x_key === "string" ? obj.x_key : "",
    "label",
    "name",
    "x",
    "category",
    "period",
    "month",
    "date",
  ].filter(Boolean);

  const xKey =
    xKeyCandidates.find((k) => k in first) ??
    Object.keys(first).find((k) => typeof first[k] === "string") ??
    Object.keys(first)[0];

  let series: NormalizedSeries[] = [];
  if (Array.isArray(obj.series) && obj.series.length > 0) {
    series = obj.series
      .map((sRaw, idx) => {
        if (!sRaw || typeof sRaw !== "object") return null;
        const s = sRaw as Record<string, unknown>;
        const key =
          typeof s.key === "string" && s.key.trim()
            ? s.key.trim()
            : typeof s.dataKey === "string" && s.dataKey.trim()
            ? s.dataKey.trim()
            : "";
        if (!key) return null;
        const label =
          typeof s.label === "string" && s.label.trim() ? s.label.trim() : key;
        const color =
          typeof s.color === "string" && s.color.trim()
            ? s.color.trim()
            : CHART_PALETTE[idx % CHART_PALETTE.length];
        return { key, label, color };
      })
      .filter((x): x is NormalizedSeries => Boolean(x));
  }

  if (series.length === 0) {
    const numericKeys = Object.keys(first).filter(
      (k) => k !== xKey && toFiniteNumber(first[k]) !== null
    );
    const preferred = ["amount", "value", "y", "total", "balance"].filter((k) =>
      numericKeys.includes(k)
    );
    const keysToUse =
      preferred.length > 0 && numericKeys.length === 1
        ? preferred
        : numericKeys.length > 0
        ? numericKeys
        : [];
    series = keysToUse.map((key, idx) => ({
      key,
      label: key.replace(/[_-]+/g, " ").replace(/\b\w/g, (c) => c.toUpperCase()),
      color: CHART_PALETTE[idx % CHART_PALETTE.length],
    }));
  }

  if (series.length === 0) return null;

  const data: Array<Record<string, string | number>> = rawRows.map((row, rIdx) => {
    const out: Record<string, string | number> = {
      [xKey]:
        row[xKey] !== undefined && row[xKey] !== null
          ? String(row[xKey])
          : `#${rIdx + 1}`,
    };
    for (const s of series) {
      out[s.key] = toFiniteNumber(row[s.key]) ?? 0;
    }
    return out;
  });

  return {
    type,
    title,
    subtitle,
    valueFormat,
    xKey,
    series,
    data,
    rawJson,
  };
}

function splitProposalsTrailer(content: string): {
  mainContent: string;
  proposalsJson: string | null;
} {
  const match = /(?:^|\n)PROPOSALS_JSON:\s*/.exec(content);
  if (!match || match.index === undefined) {
    return { mainContent: content, proposalsJson: null };
  }
  const splitStart = match.index;
  const jsonStart = match.index + match[0].length;
  const trailer = content.slice(jsonStart).trim();
  if (!trailer) {
    return { mainContent: content.slice(0, splitStart).trim(), proposalsJson: null };
  }
  return {
    mainContent: content.slice(0, splitStart).trim(),
    proposalsJson: trailer,
  };
}

export function hasRichContent(content: string): boolean {
  if (!content) return false;
  if (/```(?:chart|html|htm|svg)\b/i.test(content)) return true;
  if (/<svg\b[\s\S]*?<\/svg>/i.test(content)) return true;
  // GFM table pattern: header row + separator row
  if (/^\|.+\|\s*\n\|[\s:|-]+\|/m.test(content)) return true;
  // JSON block that looks like a chart spec
  const jsonBlocks = content.match(/```json\s*\n([\s\S]*?)```/gi);
  if (jsonBlocks) {
    for (const b of jsonBlocks) {
      const inner = b.replace(/^```json\s*\n/i, "").replace(/```$/, "");
      try {
        if (normalizeChartSpec(JSON.parse(inner), true)) return true;
      } catch {
        // ignore invalid json
      }
    }
  }
  return false;
}

const CopyButton: React.FC<{ text: string; className?: string }> = ({
  text,
  className = "",
}) => {
  const [copied, setCopied] = useState(false);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // clipboard API may be unavailable
    }
  };

  return (
    <button
      type="button"
      onClick={() => void handleCopy()}
      className={`inline-flex items-center gap-1 rounded border border-slate-700 bg-slate-900 px-1.5 py-0.5 text-[10px] font-medium text-slate-300 transition hover:border-slate-500 hover:text-slate-100 ${className}`}
      title="Copy to clipboard"
    >
      {copied ? (
        <>
          <Check className="h-2.5 w-2.5 text-emerald-400" />
          <span className="text-emerald-400">Copied!</span>
        </>
      ) : (
        <>
          <Copy className="h-2.5 w-2.5" />
          <span>Copy</span>
        </>
      )}
    </button>
  );
};

const CodeBlockCard: React.FC<{ language: string; code: string }> = ({
  language,
  code,
}) => (
  <div className="my-2 overflow-hidden rounded-md border border-slate-800 bg-slate-950">
    <div className="flex items-center justify-between border-b border-slate-800 bg-slate-900/90 px-2.5 py-1">
      <span className="inline-flex items-center gap-1 font-mono text-[10px] uppercase tracking-wider text-slate-400">
        <Code2 className="h-3 w-3 text-sky-400" />
        {language || "text"}
      </span>
      <CopyButton text={code} />
    </div>
    <pre className="overflow-x-auto p-2.5 font-mono text-[11px] leading-relaxed text-emerald-300">
      {code}
    </pre>
  </div>
);

function describeArc(
  cx: number,
  cy: number,
  rOuter: number,
  rInner: number,
  startAngle: number,
  endAngle: number
): string {
  const rad = (deg: number) => ((deg - 90) * Math.PI) / 180;
  const full = endAngle - startAngle >= 359.99;
  if (full) {
    // Two semicircles for full ring/pie
    const p1 = { x: cx + rOuter * Math.cos(rad(0)), y: cy + rOuter * Math.sin(rad(0)) };
    const p2 = { x: cx + rOuter * Math.cos(rad(180)), y: cy + rOuter * Math.sin(rad(180)) };
    if (rInner <= 0) {
      return `M ${p1.x} ${p1.y} A ${rOuter} ${rOuter} 0 1 1 ${p2.x} ${p2.y} A ${rOuter} ${rOuter} 0 1 1 ${p1.x} ${p1.y} Z`;
    }
    const i1 = { x: cx + rInner * Math.cos(rad(0)), y: cy + rInner * Math.sin(rad(0)) };
    const i2 = { x: cx + rInner * Math.cos(rad(180)), y: cy + rInner * Math.sin(rad(180)) };
    return `M ${p1.x} ${p1.y} A ${rOuter} ${rOuter} 0 1 1 ${p2.x} ${p2.y} A ${rOuter} ${rOuter} 0 1 1 ${p1.x} ${p1.y} M ${i1.x} ${i1.y} A ${rInner} ${rInner} 0 1 0 ${i2.x} ${i2.y} A ${rInner} ${rInner} 0 1 0 ${i1.x} ${i1.y} Z`;
  }
  const large = endAngle - startAngle > 180 ? 1 : 0;
  const sx = cx + rOuter * Math.cos(rad(startAngle));
  const sy = cy + rOuter * Math.sin(rad(startAngle));
  const ex = cx + rOuter * Math.cos(rad(endAngle));
  const ey = cy + rOuter * Math.sin(rad(endAngle));
  if (rInner <= 0) {
    return `M ${cx} ${cy} L ${sx} ${sy} A ${rOuter} ${rOuter} 0 ${large} 1 ${ex} ${ey} Z`;
  }
  const isx = cx + rInner * Math.cos(rad(endAngle));
  const isy = cy + rInner * Math.sin(rad(endAngle));
  const iex = cx + rInner * Math.cos(rad(startAngle));
  const iey = cy + rInner * Math.sin(rad(startAngle));
  return `M ${sx} ${sy} A ${rOuter} ${rOuter} 0 ${large} 1 ${ex} ${ey} L ${isx} ${isy} A ${rInner} ${rInner} 0 ${large} 0 ${iex} ${iey} Z`;
}

const InlineChartCard: React.FC<{ spec: NormalizedChartSpec }> = ({ spec }) => {
  const [viewMode, setViewMode] = useState<"chart" | "data" | "json">("chart");
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);
  const gradPrefix = useId().replace(/:/g, "");

  const isRadial = spec.type === "pie" || spec.type === "donut";

  const chartStats = useMemo(() => {
    let minVal = 0;
    let maxVal = 0;
    for (const row of spec.data) {
      for (const s of spec.series) {
        const v = Number(row[s.key] ?? 0);
        if (v < minVal) minVal = v;
        if (v > maxVal) maxVal = v;
      }
    }
    if (minVal === 0 && maxVal === 0) maxVal = 100;
    const ticks = formatNiceTicks(minVal, maxVal, 4);
    const domainMin = ticks[0];
    const domainMax = ticks[ticks.length - 1];
    return { minVal, maxVal, ticks, domainMin, domainMax };
  }, [spec]);

  const radialSlices = useMemo(() => {
    if (!isRadial) return [];
    const primaryKey = spec.series[0]?.key ?? "value";
    const items = spec.data.map((row, idx) => ({
      label: String(row[spec.xKey] ?? `#${idx + 1}`),
      rawValue: Number(row[primaryKey] ?? 0),
      absValue: Math.max(0, Math.abs(Number(row[primaryKey] ?? 0))),
      color: CHART_PALETTE[idx % CHART_PALETTE.length],
    }));
    const total = items.reduce((s, x) => s + x.absValue, 0);
    let angle = 0;
    return items.map((item) => {
      const pct = total > 0 ? (item.absValue / total) * 100 : 0;
      const sweep = total > 0 ? (item.absValue / total) * 360 : 0;
      const startAngle = angle;
      const endAngle = angle + sweep;
      angle = endAngle;
      return {
        ...item,
        total,
        pct,
        startAngle,
        endAngle,
      };
    });
  }, [isRadial, spec]);

  const radialTotal = radialSlices[0]?.total ?? 0;

  const ChartIcon = isRadial
    ? PieChartIcon
    : spec.type === "bar"
    ? BarChart3
    : TrendingUp;

  const renderCartesianSvg = () => {
    const W = 620;
    const H = 248;
    const padL = 62;
    const padR = 18;
    const padT = 18;
    const padB = 40;
    const plotW = W - padL - padR;
    const plotH = H - padT - padB;
    const { ticks, domainMin, domainMax } = chartStats;
    const span = domainMax - domainMin || 1;
    const yOf = (val: number) => padT + ((domainMax - val) / span) * plotH;
    const zeroY = yOf(0);
    const n = spec.data.length;
    const groupW = plotW / Math.max(1, n);
    const barGap = 4;
    const usableGroupW = Math.max(10, groupW * 0.72);
    const barW = Math.max(
      6,
      Math.min(
        48,
        (usableGroupW - barGap * (spec.series.length - 1)) /
          Math.max(1, spec.series.length)
      )
    );
    const totalBarsW =
      barW * spec.series.length + barGap * (spec.series.length - 1);

    const xCenterOf = (i: number) =>
      spec.type === "bar"
        ? padL + i * groupW + groupW / 2
        : n === 1
        ? padL + plotW / 2
        : padL + (i / (n - 1)) * plotW;

    const maxLabelChars = n > 10 ? 8 : n > 6 ? 12 : 18;
    const labelStep = n > 12 ? Math.ceil(n / 8) : 1;

    return (
      <div className="relative">
        <svg
          viewBox={`0 0 ${W} ${H}`}
          className="h-auto w-full select-none overflow-visible"
          role="img"
          aria-label={spec.title}
        >
          <defs>
            {spec.type === "area" &&
              spec.series.map((s, si) => (
                <linearGradient
                  key={s.key}
                  id={`${gradPrefix}-area-${si}`}
                  x1="0"
                  y1="0"
                  x2="0"
                  y2="1"
                >
                  <stop offset="0%" stopColor={s.color} stopOpacity="0.35" />
                  <stop offset="100%" stopColor={s.color} stopOpacity="0.02" />
                </linearGradient>
              ))}
          </defs>

          {/* Gridlines & Y-axis labels */}
          {ticks.map((t, ti) => {
            const y = yOf(t);
            const isZero = Math.abs(t) < 1e-6;
            return (
              <g key={ti}>
                <line
                  x1={padL}
                  y1={y}
                  x2={W - padR}
                  y2={y}
                  stroke={isZero ? "#475569" : "#1e293b"}
                  strokeWidth={isZero ? 1.2 : 1}
                  strokeDasharray={isZero ? undefined : "3 3"}
                />
                <text
                  x={padL - 8}
                  y={y + 3.5}
                  textAnchor="end"
                  fontSize="10"
                  fill="#94a3b8"
                  className="font-mono"
                >
                  {formatChartValue(t, spec.valueFormat, true)}
                </text>
              </g>
            );
          })}

          {/* Hover band highlight */}
          {hoveredIdx !== null && (
            <rect
              x={
                spec.type === "bar"
                  ? padL + hoveredIdx * groupW
                  : xCenterOf(hoveredIdx) - Math.max(12, groupW * 0.35)
              }
              y={padT}
              width={
                spec.type === "bar" ? groupW : Math.max(24, groupW * 0.7)
              }
              height={plotH}
              fill="#334155"
              fillOpacity="0.22"
              rx="3"
            />
          )}

          {/* Bars */}
          {spec.type === "bar" &&
            spec.data.map((row, ri) => {
              const cx = xCenterOf(ri);
              const startX = cx - totalBarsW / 2;
              return (
                <g key={ri}>
                  {spec.series.map((s, si) => {
                    const val = Number(row[s.key] ?? 0);
                    const yVal = yOf(val);
                    const top = Math.min(yVal, zeroY);
                    const h = Math.max(val === 0 ? 1 : 2, Math.abs(zeroY - yVal));
                    return (
                      <rect
                        key={s.key}
                        x={startX + si * (barW + barGap)}
                        y={top}
                        width={barW}
                        height={h}
                        rx="2"
                        fill={s.color}
                        fillOpacity={
                          hoveredIdx === null || hoveredIdx === ri ? 0.92 : 0.45
                        }
                        className="transition-opacity duration-150"
                      />
                    );
                  })}
                </g>
              );
            })}

          {/* Line / Area */}
          {(spec.type === "line" || spec.type === "area") &&
            spec.series.map((s, si) => {
              const pts = spec.data.map((row, ri) => ({
                x: xCenterOf(ri),
                y: yOf(Number(row[s.key] ?? 0)),
              }));
              const linePath = pts
                .map((p, i) => `${i === 0 ? "M" : "L"} ${p.x} ${p.y}`)
                .join(" ");
              const areaPath =
                pts.length > 0
                  ? `${linePath} L ${pts[pts.length - 1].x} ${zeroY} L ${
                      pts[0].x
                    } ${zeroY} Z`
                  : "";
              return (
                <g key={s.key}>
                  {spec.type === "area" && areaPath && (
                    <path d={areaPath} fill={`url(#${gradPrefix}-area-${si})`} />
                  )}
                  <path
                    d={linePath}
                    fill="none"
                    stroke={s.color}
                    strokeWidth="2.2"
                    strokeLinejoin="round"
                    strokeLinecap="round"
                  />
                  {pts.map((p, ri) => (
                    <circle
                      key={ri}
                      cx={p.x}
                      cy={p.y}
                      r={hoveredIdx === ri ? 4.5 : 3}
                      fill={hoveredIdx === ri ? "#0f172a" : s.color}
                      stroke={s.color}
                      strokeWidth="2"
                    />
                  ))}
                </g>
              );
            })}

          {/* X-axis labels */}
          {spec.data.map((row, ri) => {
            if (ri % labelStep !== 0 && ri !== n - 1) return null;
            const rawLabel = String(row[spec.xKey] ?? "");
            const shortLabel =
              rawLabel.length > maxLabelChars
                ? `${rawLabel.slice(0, maxLabelChars - 1)}…`
                : rawLabel;
            return (
              <text
                key={ri}
                x={xCenterOf(ri)}
                y={H - 14}
                textAnchor="middle"
                fontSize="10"
                fill={hoveredIdx === ri ? "#e2e8f0" : "#94a3b8"}
              >
                {shortLabel}
              </text>
            );
          })}

          {/* Invisible hit targets for hover tooltip */}
          {spec.data.map((_, ri) => (
            <rect
              key={`hit-${ri}`}
              x={spec.type === "bar" ? padL + ri * groupW : xCenterOf(ri) - groupW / 2}
              y={padT}
              width={groupW}
              height={plotH + 22}
              fill="transparent"
              onMouseEnter={() => setHoveredIdx(ri)}
              onMouseLeave={() => setHoveredIdx(null)}
            />
          ))}
        </svg>

        {/* Tooltip */}
        {hoveredIdx !== null && spec.data[hoveredIdx] && (
          <div className="pointer-events-none absolute right-2 top-1 z-10 min-w-[140px] rounded-md border border-slate-700 bg-slate-950/95 px-2.5 py-1.5 text-[11px] shadow-lg">
            <div className="mb-1 border-b border-slate-800 pb-0.5 font-semibold text-slate-100">
              {String(spec.data[hoveredIdx][spec.xKey] ?? "")}
            </div>
            <div className="space-y-0.5">
              {spec.series.map((s) => (
                <div
                  key={s.key}
                  className="flex items-center justify-between gap-3"
                >
                  <span className="inline-flex items-center gap-1.5 text-slate-300">
                    <span
                      className="h-2 w-2 rounded-full"
                      style={{ backgroundColor: s.color }}
                    />
                    {s.label}
                  </span>
                  <span className="font-mono font-semibold text-slate-100 tabular-nums">
                    {formatChartValue(
                      Number(spec.data[hoveredIdx][s.key] ?? 0),
                      spec.valueFormat
                    )}
                  </span>
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    );
  };

  const renderRadialSvg = () => {
    const cx = 110;
    const cy = 110;
    const rOuter = 88;
    const rInner = spec.type === "donut" ? 52 : 0;
    const activeSlice =
      hoveredIdx !== null ? radialSlices[hoveredIdx] ?? null : null;

    return (
      <div className="grid items-center gap-4 sm:grid-cols-[220px_1fr]">
        <div className="relative mx-auto w-[220px]">
          <svg
            viewBox="0 0 220 220"
            className="h-[220px] w-[220px] select-none"
            role="img"
            aria-label={spec.title}
          >
            {radialTotal <= 0 ? (
              <circle
                cx={cx}
                cy={cy}
                r={rOuter}
                fill="#1e293b"
                stroke="#334155"
                strokeWidth="1"
              />
            ) : (
              radialSlices.map((sl, idx) => (
                <path
                  key={idx}
                  d={describeArc(
                    cx,
                    cy,
                    hoveredIdx === idx ? rOuter + 5 : rOuter,
                    rInner,
                    sl.startAngle,
                    sl.endAngle
                  )}
                  fill={sl.color}
                  stroke="#0f172a"
                  strokeWidth="1.5"
                  fillOpacity={
                    hoveredIdx === null || hoveredIdx === idx ? 0.95 : 0.45
                  }
                  className="cursor-pointer transition-all duration-150"
                  onMouseEnter={() => setHoveredIdx(idx)}
                  onMouseLeave={() => setHoveredIdx(null)}
                />
              ))
            )}
            {spec.type === "donut" && (
              <g textAnchor="middle">
                <text x={cx} y={cy - 6} fontSize="10" fill="#94a3b8">
                  {activeSlice ? activeSlice.label.slice(0, 16) : "Total"}
                </text>
                <text
                  x={cx}
                  y={cy + 12}
                  fontSize="14"
                  fontWeight="700"
                  fill="#f1f5f9"
                  className="font-mono"
                >
                  {formatChartValue(
                    activeSlice ? activeSlice.rawValue : radialTotal,
                    spec.valueFormat,
                    true
                  )}
                </text>
              </g>
            )}
          </svg>
        </div>

        <div className="space-y-1.5">
          {radialSlices.map((sl, idx) => (
            <div
              key={idx}
              onMouseEnter={() => setHoveredIdx(idx)}
              onMouseLeave={() => setHoveredIdx(null)}
              className={`flex cursor-pointer items-center justify-between gap-2 rounded border px-2.5 py-1.5 text-[11px] transition ${
                hoveredIdx === idx
                  ? "border-slate-600 bg-slate-800/80"
                  : "border-slate-800/80 bg-slate-950/60"
              }`}
            >
              <span className="flex min-w-0 items-center gap-2">
                <span
                  className="h-2.5 w-2.5 shrink-0 rounded-sm"
                  style={{ backgroundColor: sl.color }}
                />
                <span className="truncate text-slate-200">{sl.label}</span>
              </span>
              <span className="flex shrink-0 items-center gap-2.5 font-mono tabular-nums">
                <span className="text-slate-400">{sl.pct.toFixed(1)}%</span>
                <span className="font-semibold text-slate-100">
                  {formatChartValue(sl.rawValue, spec.valueFormat)}
                </span>
              </span>
            </div>
          ))}
        </div>
      </div>
    );
  };

  return (
    <div className="my-2.5 overflow-hidden rounded-lg border border-slate-700/80 bg-slate-950/95">
      {/* Header toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 bg-slate-900/90 px-3 py-2">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5 text-xs font-semibold text-slate-100">
            <ChartIcon className="h-3.5 w-3.5 shrink-0 text-sky-400" />
            <span className="truncate">{spec.title}</span>
          </div>
          {spec.subtitle && (
            <div className="truncate text-[10px] text-slate-400">
              {spec.subtitle}
            </div>
          )}
        </div>

        <div className="flex items-center gap-1">
          {(
            [
              { id: "chart", label: "Chart", icon: ChartIcon },
              { id: "data", label: "Data", icon: Table2 },
              { id: "json", label: "JSON", icon: Database },
            ] as const
          ).map((btn) => {
            const BIcon = btn.icon;
            const active = viewMode === btn.id;
            return (
              <button
                key={btn.id}
                type="button"
                onClick={() => setViewMode(btn.id)}
                className={`inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[10px] font-medium transition ${
                  active
                    ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                    : "border-slate-800 bg-slate-950 text-slate-400 hover:text-slate-200"
                }`}
              >
                <BIcon className="h-2.5 w-2.5" />
                {btn.label}
              </button>
            );
          })}
          {viewMode === "json" && <CopyButton text={spec.rawJson} className="ml-1" />}
        </div>
      </div>

      {/* Body */}
      <div className="p-3">
        {viewMode === "chart" && (
          <div>
            {isRadial ? renderRadialSvg() : renderCartesianSvg()}
            {!isRadial && spec.series.length > 1 && (
              <div className="mt-2 flex flex-wrap items-center justify-center gap-3 border-t border-slate-800/70 pt-2 text-[11px]">
                {spec.series.map((s) => (
                  <span
                    key={s.key}
                    className="inline-flex items-center gap-1.5 text-slate-300"
                  >
                    <span
                      className="h-2.5 w-2.5 rounded-sm"
                      style={{ backgroundColor: s.color }}
                    />
                    {s.label}
                  </span>
                ))}
              </div>
            )}
          </div>
        )}

        {viewMode === "data" && (
          <div className="overflow-x-auto rounded border border-slate-800">
            <table className="w-full text-left text-[11px]">
              <thead className="border-b border-slate-800 bg-slate-900/80 text-slate-400">
                <tr>
                  <th className="px-2.5 py-1.5 font-medium capitalize">
                    {spec.xKey.replace(/[_-]+/g, " ")}
                  </th>
                  {spec.series.map((s) => (
                    <th
                      key={s.key}
                      className="px-2.5 py-1.5 text-right font-medium"
                    >
                      {s.label}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {spec.data.map((row, ri) => (
                  <tr key={ri} className="hover:bg-slate-900/50">
                    <td className="px-2.5 py-1.5 font-medium text-slate-200">
                      {String(row[spec.xKey] ?? "")}
                    </td>
                    {spec.series.map((s) => (
                      <td
                        key={s.key}
                        className="px-2.5 py-1.5 text-right font-mono text-slate-100 tabular-nums"
                      >
                        {formatChartValue(
                          Number(row[s.key] ?? 0),
                          spec.valueFormat
                        )}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {viewMode === "json" && (
          <pre className="max-h-60 overflow-auto rounded border border-slate-800 bg-slate-900/60 p-2.5 font-mono text-[11px] leading-relaxed text-emerald-300">
            {spec.rawJson}
          </pre>
        )}
      </div>
    </div>
  );
};

const InlineHtmlCard: React.FC<{ html: string; label?: string }> = ({
  html,
  label = "HTML",
}) => {
  const [viewMode, setViewMode] = useState<"preview" | "source">("preview");
  const [frameHeight, setFrameHeight] = useState(200);
  const iframeRef = useRef<HTMLIFrameElement | null>(null);
  const frameId = useId();

  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      if (event.source !== iframeRef.current?.contentWindow) return;
      const data = event.data;
      if (
        !data ||
        typeof data !== "object" ||
        data.type !== "ledger-html-height" ||
        data.frameId !== frameId
      ) {
        return;
      }
      const next = Number(data.height);
      if (Number.isFinite(next)) {
        const clamped = Math.max(80, Math.min(680, Math.ceil(next)));
        setFrameHeight(clamped);
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [frameId]);

  const srcDoc = useMemo(() => {
    const isFullDoc = /<!doctype\s+html/i.test(html) || /<html[\s>]/i.test(html);
    const cspMeta =
      `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data: blob:;">`;
    const baseStyle = `<style>
      *, *::before, *::after { box-sizing: border-box; }
      html, body {
        margin: 0;
        padding: 12px;
        background: #0f172a;
        color: #e2e8f0;
        font-family: ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
        font-size: 12px;
        line-height: 1.5;
      }
      table { width: 100%; border-collapse: collapse; margin: 6px 0; }
      th, td { border: 1px solid #334155; padding: 6px 8px; text-align: left; }
      th { background: #1e293b; color: #f1f5f9; font-weight: 600; }
      h1, h2, h3, h4 { color: #f8fafc; margin: 0 0 8px 0; }
      svg { max-width: 100%; height: auto; display: block; margin: 0 auto; }
      .card { background: #1e293b; border: 1px solid #334155; border-radius: 8px; padding: 12px; }
    </style>`;
    const resizeScript = `<script>
      (function () {
        var frameId = ${JSON.stringify(frameId)};
        function postHeight() {
          var h = Math.max(
            document.documentElement ? document.documentElement.scrollHeight : 0,
            document.body ? document.body.scrollHeight : 0
          );
          window.parent.postMessage({ type: "ledger-html-height", frameId: frameId, height: h + 8 }, "*");
        }
        window.addEventListener("load", function () {
          postHeight();
          setTimeout(postHeight, 120);
        });
        if (typeof ResizeObserver !== "undefined") {
          new ResizeObserver(postHeight).observe(document.documentElement);
        }
        setTimeout(postHeight, 30);
      })();
    </script>`;

    if (isFullDoc) {
      let doc = html;
      if (/<head[^>]*>/i.test(doc)) {
        doc = doc.replace(/<head[^>]*>/i, (m) => `${m}\n${cspMeta}\n${baseStyle}`);
      } else {
        doc = doc.replace(/<html[^>]*>/i, (m) => `${m}\n<head>${cspMeta}${baseStyle}</head>`);
      }
      if (/<\/body>/i.test(doc)) {
        doc = doc.replace(/<\/body>/i, `${resizeScript}\n</body>`);
      } else {
        doc = `${doc}\n${resizeScript}`;
      }
      return doc;
    }

    return `<!doctype html><html><head><meta charset="utf-8">${cspMeta}${baseStyle}</head><body>${html}${resizeScript}</body></html>`;
  }, [html, frameId]);

  return (
    <div className="my-2.5 overflow-hidden rounded-lg border border-slate-700/80 bg-slate-950">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 bg-slate-900/90 px-3 py-1.5">
        <div className="flex items-center gap-2">
          <span className="inline-flex items-center gap-1 rounded border border-emerald-500/30 bg-emerald-500/10 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
            <ShieldCheck className="h-3 w-3" />
            Sandboxed {label}
          </span>
        </div>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => setViewMode("preview")}
            className={`rounded border px-2 py-0.5 text-[10px] font-medium transition ${
              viewMode === "preview"
                ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                : "border-slate-800 bg-slate-950 text-slate-400 hover:text-slate-200"
            }`}
          >
            Preview
          </button>
          <button
            type="button"
            onClick={() => setViewMode("source")}
            className={`rounded border px-2 py-0.5 text-[10px] font-medium transition ${
              viewMode === "source"
                ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                : "border-slate-800 bg-slate-950 text-slate-400 hover:text-slate-200"
            }`}
          >
            Source
          </button>
          <CopyButton text={html} className="ml-1" />
        </div>
      </div>

      {viewMode === "preview" ? (
        <iframe
          ref={iframeRef}
          sandbox="allow-scripts"
          srcDoc={srcDoc}
          title={`Sandboxed ${label} preview`}
          style={{ height: `${frameHeight}px` }}
          className="block w-full border-0 bg-slate-900"
        />
      ) : (
        <pre className="max-h-72 overflow-auto p-2.5 font-mono text-[11px] leading-relaxed text-sky-200">
          {html}
        </pre>
      )}
    </div>
  );
};

function renderInlineMarkdown(text: string, keyPrefix: string): React.ReactNode {
  const tokenRegex =
    /(\*\*[^*]+\*\*|~~[^~]+~~|`[^`]+`|\[[^\]]+\]\([^)]+\)|\*[^*\n]+\*)/g;
  const parts = text.split(tokenRegex);
  return parts.map((part, idx) => {
    const key = `${keyPrefix}-${idx}`;
    if (!part) return null;
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      return (
        <strong key={key} className="font-semibold text-slate-100">
          {part.slice(2, -2)}
        </strong>
      );
    }
    if (part.startsWith("~~") && part.endsWith("~~") && part.length > 4) {
      return (
        <del key={key} className="text-slate-400 line-through">
          {part.slice(2, -2)}
        </del>
      );
    }
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <code
          key={key}
          className="rounded border border-slate-800 bg-slate-950 px-1 py-0.5 font-mono text-[11px] text-sky-300"
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    const linkMatch = /^\[([^\]]+)\]\(([^)]+)\)$/.exec(part);
    if (linkMatch) {
      const label = linkMatch[1];
      const url = linkMatch[2].trim();
      if (isValidHttpUrl(url)) {
        return (
          <a
            key={key}
            href={url}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-0.5 text-sky-400 underline decoration-sky-500/40 underline-offset-2 transition hover:text-sky-300"
          >
            {label}
            <ExternalLink className="h-2.5 w-2.5 shrink-0" />
          </a>
        );
      }
      // Reject non-http(s) links (javascript:, data:, file:, etc.)
      return <span key={key}>{label}</span>;
    }
    if (part.startsWith("*") && part.endsWith("*") && part.length > 2) {
      return (
        <em key={key} className="italic text-slate-200">
          {part.slice(1, -1)}
        </em>
      );
    }
    return <React.Fragment key={key}>{part}</React.Fragment>;
  });
}

function splitTableCells(line: string): string[] {
  const trimmed = line.trim().replace(/^\|/, "").replace(/\|$/, "");
  return trimmed.split("|").map((c) => c.trim());
}

function isTableSeparatorLine(line: string): boolean {
  const trimmed = line.trim();
  if (!trimmed.includes("|") && !trimmed.includes("-")) return false;
  const cells = splitTableCells(trimmed);
  if (cells.length === 0) return false;
  return cells.every((c) => /^:?-{2,}:?$/.test(c));
}

function parseTableAlignments(line: string): Array<"left" | "center" | "right"> {
  return splitTableCells(line).map((c) => {
    const left = c.startsWith(":");
    const right = c.endsWith(":");
    if (left && right) return "center";
    if (right) return "right";
    return "left";
  });
}

const MarkdownProse: React.FC<{ text: string; keyBase: string }> = ({
  text,
  keyBase,
}) => {
  const lines = text.split("\n");
  const blocks: React.ReactNode[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i += 1;
      continue;
    }

    // Horizontal rule
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
      blocks.push(
        <hr key={`${keyBase}-hr-${i}`} className="my-2.5 border-slate-800" />
      );
      i += 1;
      continue;
    }

    // Heading
    const headingMatch = /^(#{1,4})\s+(.+)$/.exec(trimmed);
    if (headingMatch) {
      const level = headingMatch[1].length;
      const content = renderInlineMarkdown(
        headingMatch[2],
        `${keyBase}-h-${i}`
      );
      const cls =
        level === 1
          ? "mt-3 mb-1.5 text-sm font-bold text-slate-50 border-b border-slate-800 pb-1"
          : level === 2
          ? "mt-2.5 mb-1 text-[13px] font-semibold text-slate-100"
          : level === 3
          ? "mt-2 mb-1 text-xs font-semibold text-sky-300"
          : "mt-1.5 mb-0.5 text-xs font-medium text-slate-200";
      blocks.push(
        <div key={`${keyBase}-h-${i}`} className={cls}>
          {content}
        </div>
      );
      i += 1;
      continue;
    }

    // GFM Table
    if (
      trimmed.includes("|") &&
      i + 1 < lines.length &&
      isTableSeparatorLine(lines[i + 1])
    ) {
      const headers = splitTableCells(line);
      const aligns = parseTableAlignments(lines[i + 1]);
      const rows: string[][] = [];
      let r = i + 2;
      while (r < lines.length && lines[r].trim().includes("|")) {
        rows.push(splitTableCells(lines[r]));
        r += 1;
      }
      blocks.push(
        <div
          key={`${keyBase}-tbl-${i}`}
          className="my-2 overflow-x-auto rounded-md border border-slate-800 bg-slate-950/90"
        >
          <table className="w-full border-collapse text-[11px]">
            <thead className="border-b border-slate-700 bg-slate-900/90 text-slate-300">
              <tr>
                {headers.map((h, hi) => {
                  const align = aligns[hi] ?? "left";
                  return (
                    <th
                      key={hi}
                      className={`px-2.5 py-1.5 font-semibold whitespace-nowrap ${
                        align === "right"
                          ? "text-right"
                          : align === "center"
                          ? "text-center"
                          : "text-left"
                      }`}
                    >
                      {renderInlineMarkdown(h, `${keyBase}-th-${i}-${hi}`)}
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/80">
              {rows.map((row, ri) => (
                <tr key={ri} className="hover:bg-slate-900/50">
                  {headers.map((_, ci) => {
                    const cell = row[ci] ?? "";
                    const align = aligns[ci] ?? "left";
                    return (
                      <td
                        key={ci}
                        className={`px-2.5 py-1.5 text-slate-200 tabular-nums ${
                          align === "right"
                            ? "text-right font-mono"
                            : align === "center"
                            ? "text-center"
                            : "text-left"
                        }`}
                      >
                        {renderInlineMarkdown(
                          cell,
                          `${keyBase}-td-${i}-${ri}-${ci}`
                        )}
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
      i = r;
      continue;
    }

    // Blockquote
    if (/^>\s?/.test(trimmed)) {
      const quoteLines: string[] = [];
      let q = i;
      while (q < lines.length && /^>\s?/.test(lines[q].trim())) {
        quoteLines.push(lines[q].trim().replace(/^>\s?/, ""));
        q += 1;
      }
      blocks.push(
        <blockquote
          key={`${keyBase}-bq-${i}`}
          className="my-2 border-l-2 border-sky-500/60 bg-slate-950/60 py-1.5 pl-3 pr-2 text-slate-300"
        >
          {quoteLines.map((ql, qi) => (
            <p key={qi}>
              {renderInlineMarkdown(ql, `${keyBase}-bql-${i}-${qi}`)}
            </p>
          ))}
        </blockquote>
      );
      i = q;
      continue;
    }

    // Task list / Bullet list
    if (/^\s*[-*•]\s+/.test(line)) {
      const items: Array<{ checked?: boolean; text: string }> = [];
      let l = i;
      while (l < lines.length && /^\s*[-*•]\s+/.test(lines[l])) {
        const body = lines[l].replace(/^\s*[-*•]\s+/, "");
        const taskMatch = /^\[( |x|X)\]\s+(.*)$/.exec(body);
        if (taskMatch) {
          items.push({
            checked: taskMatch[1].toLowerCase() === "x",
            text: taskMatch[2],
          });
        } else {
          items.push({ text: body });
        }
        l += 1;
      }
      blocks.push(
        <ul key={`${keyBase}-ul-${i}`} className="my-1.5 space-y-1 pl-1">
          {items.map((item, ii) => (
            <li key={ii} className="flex items-start gap-2">
              {item.checked !== undefined ? (
                <span
                  className={`mt-0.5 inline-flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded border text-[9px] ${
                    item.checked
                      ? "border-emerald-500/60 bg-emerald-500/20 text-emerald-300"
                      : "border-slate-600 bg-slate-950"
                  }`}
                >
                  {item.checked ? <Check className="h-2.5 w-2.5" /> : null}
                </span>
              ) : (
                <span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-slate-400" />
              )}
              <span className="min-w-0 flex-1">
                {renderInlineMarkdown(item.text, `${keyBase}-li-${i}-${ii}`)}
              </span>
            </li>
          ))}
        </ul>
      );
      i = l;
      continue;
    }

    // Ordered list
    if (/^\s*\d+[.)]\s+/.test(line)) {
      const items: Array<{ num: string; text: string }> = [];
      let l = i;
      while (l < lines.length && /^\s*\d+[.)]\s+/.test(lines[l])) {
        const m = /^\s*(\d+)[.)]\s+(.*)$/.exec(lines[l]);
        if (m) items.push({ num: m[1], text: m[2] });
        l += 1;
      }
      blocks.push(
        <ol key={`${keyBase}-ol-${i}`} className="my-1.5 space-y-1 pl-1">
          {items.map((item, ii) => (
            <li key={ii} className="flex items-start gap-2">
              <span className="shrink-0 font-mono text-[11px] font-semibold text-sky-400">
                {item.num}.
              </span>
              <span className="min-w-0 flex-1">
                {renderInlineMarkdown(item.text, `${keyBase}-oli-${i}-${ii}`)}
              </span>
            </li>
          ))}
        </ol>
      );
      i = l;
      continue;
    }

    // Paragraph (gather contiguous normal lines)
    const paraLines: string[] = [line];
    let p = i + 1;
    while (p < lines.length) {
      const next = lines[p];
      const nt = next.trim();
      if (
        !nt ||
        /^(#{1,4})\s+/.test(nt) ||
        /^(-{3,}|\*{3,}|_{3,})$/.test(nt) ||
        /^>\s?/.test(nt) ||
        /^\s*[-*•]\s+/.test(next) ||
        /^\s*\d+[.)]\s+/.test(next) ||
        (nt.includes("|") && p + 1 < lines.length && isTableSeparatorLine(lines[p + 1]))
      ) {
        break;
      }
      paraLines.push(next);
      p += 1;
    }
    blocks.push(
      <p key={`${keyBase}-p-${i}`} className="my-1 whitespace-pre-wrap">
        {renderInlineMarkdown(paraLines.join("\n"), `${keyBase}-pt-${i}`)}
      </p>
    );
    i = p;
  }

  return <div className="space-y-0.5">{blocks}</div>;
};

const ProposalsTrailerDisclosure: React.FC<{ raw: string }> = ({ raw }) => {
  const [open, setOpen] = useState(false);
  const formatted = useMemo(() => {
    try {
      return JSON.stringify(JSON.parse(raw), null, 2);
    } catch {
      return raw;
    }
  }, [raw]);

  return (
    <div className="mt-2 border-t border-slate-800 pt-1.5">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="inline-flex items-center gap-1 text-[10px] font-medium text-slate-400 transition hover:text-slate-200"
      >
        <Code2 className="h-3 w-3" />
        View raw proposals payload
        {open ? (
          <ChevronDown className="h-3 w-3" />
        ) : (
          <ChevronRight className="h-3 w-3" />
        )}
      </button>
      {open && (
        <pre className="mt-1.5 max-h-48 overflow-auto rounded border border-slate-800 bg-slate-950 p-2 font-mono text-[10px] leading-relaxed text-slate-300">
          {formatted}
        </pre>
      )}
    </div>
  );
};

interface Segment {
  kind: "text" | "fence" | "svg";
  language?: string;
  body: string;
}

function splitRichSegments(content: string): Segment[] {
  const segments: Segment[] = [];
  const fenceRegex = /```([a-zA-Z0-9_-]*)\r?\n([\s\S]*?)```/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;

  const pushProseWithSvgs = (prose: string) => {
    if (!prose) return;
    const svgRegex = /(<svg\b[\s\S]*?<\/svg>)/gi;
    let sLast = 0;
    let sMatch: RegExpExecArray | null;
    while ((sMatch = svgRegex.exec(prose)) !== null) {
      if (sMatch.index > sLast) {
        segments.push({ kind: "text", body: prose.slice(sLast, sMatch.index) });
      }
      segments.push({ kind: "svg", body: sMatch[1] });
      sLast = sMatch.index + sMatch[0].length;
    }
    if (sLast < prose.length) {
      segments.push({ kind: "text", body: prose.slice(sLast) });
    }
  };

  while ((match = fenceRegex.exec(content)) !== null) {
    if (match.index > lastIndex) {
      pushProseWithSvgs(content.slice(lastIndex, match.index));
    }
    segments.push({
      kind: "fence",
      language: (match[1] || "").toLowerCase().trim(),
      body: match[2].replace(/\r?\n$/, ""),
    });
    lastIndex = match.index + match[0].length;
  }

  if (lastIndex < content.length) {
    pushProseWithSvgs(content.slice(lastIndex));
  }

  return segments;
}

export const ChatMessageRenderer: React.FC<{
  content: string;
  isUser?: boolean;
}> = ({ content, isUser = false }) => {
  const { mainContent, proposalsJson } = useMemo(
    () => (isUser ? { mainContent: content, proposalsJson: null } : splitProposalsTrailer(content)),
    [content, isUser]
  );

  const segments = useMemo(
    () => (isUser ? [] : splitRichSegments(mainContent)),
    [mainContent, isUser]
  );

  if (isUser) {
    return <div className="whitespace-pre-wrap break-words">{content}</div>;
  }

  return (
    <div className="space-y-1 break-words">
      {segments.map((seg, idx) => {
        if (seg.kind === "svg") {
          return <InlineHtmlCard key={`svg-${idx}`} html={seg.body} label="SVG" />;
        }

        if (seg.kind === "fence") {
          const lang = seg.language ?? "";
          if (lang === "chart") {
            try {
              const parsed = JSON.parse(seg.body);
              const spec = normalizeChartSpec(parsed, false);
              if (spec) return <InlineChartCard key={`chart-${idx}`} spec={spec} />;
            } catch {
              // fall back to code block below
            }
            return <CodeBlockCard key={`code-${idx}`} language="chart" code={seg.body} />;
          }

          if (lang === "json") {
            try {
              const parsed = JSON.parse(seg.body);
              const spec = normalizeChartSpec(parsed, true);
              if (spec) return <InlineChartCard key={`jchart-${idx}`} spec={spec} />;
            } catch {
              // fall back to code block below
            }
            return <CodeBlockCard key={`code-${idx}`} language="json" code={seg.body} />;
          }

          if (lang === "html" || lang === "htm" || lang === "svg") {
            return (
              <InlineHtmlCard
                key={`html-${idx}`}
                html={seg.body}
                label={lang === "svg" ? "SVG" : "HTML"}
              />
            );
          }

          return <CodeBlockCard key={`code-${idx}`} language={lang} code={seg.body} />;
        }

        if (!seg.body.trim()) return null;
        return (
          <MarkdownProse key={`md-${idx}`} text={seg.body} keyBase={`s${idx}`} />
        );
      })}

      {proposalsJson && <ProposalsTrailerDisclosure raw={proposalsJson} />}
    </div>
  );
};
