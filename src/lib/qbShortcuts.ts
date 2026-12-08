import { todayIsoDate } from "../types/ledger";

/**
 * Classic QuickBooks Desktop date field shortcuts:
 * - t: Today
 * - + / =: Next day
 * - -: Previous day
 * - m: First day of current month
 * - h: Last day of current month
 * - y: First day of current year
 * - r: Last day of current year
 */
export function applyQuickBooksDateShortcut(
  currentIso: string,
  key: string
): string | null {
  const k = key.toLowerCase();
  const base = currentIso && /^\d{4}-\d{2}-\d{2}$/.test(currentIso)
    ? new Date(`${currentIso}T12:00:00`)
    : new Date(`${todayIsoDate()}T12:00:00`);

  const fmt = (d: Date) => {
    const yyyy = d.getFullYear();
    const mm = String(d.getMonth() + 1).padStart(2, "0");
    const dd = String(d.getDate()).padStart(2, "0");
    return `${yyyy}-${mm}-${dd}`;
  };

  if (k === "t") return todayIsoDate();
  if (k === "+" || k === "=") {
    base.setDate(base.getDate() + 1);
    return fmt(base);
  }
  if (k === "-") {
    base.setDate(base.getDate() - 1);
    return fmt(base);
  }
  if (k === "m") {
    return fmt(new Date(base.getFullYear(), base.getMonth(), 1));
  }
  if (k === "h") {
    return fmt(new Date(base.getFullYear(), base.getMonth() + 1, 0));
  }
  if (k === "y") {
    return `${base.getFullYear()}-01-01`;
  }
  if (k === "r") {
    return `${base.getFullYear()}-12-31`;
  }
  return null;
}

/**
 * Safely evaluates simple arithmetic expressions like "125.50 + 49.99 * 2"
 * typed into QuickBooks numeric/amount fields without using eval().
 */
export function evalQuickBooksMath(raw: string): string | null {
  const cleaned = raw.replace(/[$,\s]/g, "");
  if (!/^[0-9+\-*/().]+$/.test(cleaned)) return null;
  if (!/[+\-*/]/.test(cleaned)) return null;

  try {
    const tokens = cleaned.match(/(\d+(?:\.\d+)?|\.\d+|[+\-*/()])/g);
    if (!tokens) return null;
    let pos = 0;

    const parseExpr = (): number => {
      let val = parseTerm();
      while (tokens[pos] === "+" || tokens[pos] === "-") {
        const op = tokens[pos++];
        const rhs = parseTerm();
        val = op === "+" ? val + rhs : val - rhs;
      }
      return val;
    };

    const parseTerm = (): number => {
      let val = parseFactor();
      while (tokens[pos] === "*" || tokens[pos] === "/") {
        const op = tokens[pos++];
        const rhs = parseFactor();
        val = op === "*" ? val * rhs : rhs !== 0 ? val / rhs : NaN;
      }
      return val;
    };

    const parseFactor = (): number => {
      if (tokens[pos] === "(") {
        pos++;
        const val = parseExpr();
        if (tokens[pos] === ")") pos++;
        return val;
      }
      if (tokens[pos] === "-") {
        pos++;
        return -parseFactor();
      }
      const num = parseFloat(tokens[pos++] ?? "");
      return Number.isFinite(num) ? num : NaN;
    };

    const result = parseExpr();
    if (!Number.isFinite(result)) return null;
    return result.toFixed(2);
  } catch {
    return null;
  }
}

const ONES = [
  "",
  "One",
  "Two",
  "Three",
  "Four",
  "Five",
  "Six",
  "Seven",
  "Eight",
  "Nine",
  "Ten",
  "Eleven",
  "Twelve",
  "Thirteen",
  "Fourteen",
  "Fifteen",
  "Sixteen",
  "Seventeen",
  "Eighteen",
  "Nineteen",
];
const TENS = [
  "",
  "",
  "Twenty",
  "Thirty",
  "Forty",
  "Fifty",
  "Sixty",
  "Seventy",
  "Eighty",
  "Ninety",
];
const SCALES = ["", "Thousand", "Million", "Billion", "Trillion"];

function underThousandToWords(n: number): string {
  const parts: string[] = [];
  const hundreds = Math.floor(n / 100);
  const rem = n % 100;
  if (hundreds > 0) {
    parts.push(`${ONES[hundreds]} Hundred`);
  }
  if (rem >= 20) {
    const ten = Math.floor(rem / 10);
    const one = rem % 10;
    parts.push(one > 0 ? `${TENS[ten]}-${ONES[one]}` : TENS[ten]);
  } else if (rem > 0) {
    parts.push(ONES[rem]);
  }
  return parts.join(" ");
}

/**
 * Formats an integer cent amount into classic check legal line wording,
 * e.g. 123456 -> "One Thousand Two Hundred Thirty-Four and 56/100***".
 */
export function amountCentsToCheckWords(cents: number): string {
  const safeCents = Math.max(0, Math.round(Number.isFinite(cents) ? cents : 0));
  const wholeDollars = Math.floor(safeCents / 100);
  const remCents = safeCents % 100;
  const centsStr = String(remCents).padStart(2, "0");

  if (wholeDollars === 0) {
    return `Zero and ${centsStr}/100***`;
  }

  const groups: string[] = [];
  let remaining = wholeDollars;
  let scaleIdx = 0;
  while (remaining > 0) {
    const chunk = remaining % 1000;
    if (chunk > 0) {
      const words = underThousandToWords(chunk);
      const scale = SCALES[scaleIdx] ?? "";
      groups.unshift(scale ? `${words} ${scale}` : words);
    }
    remaining = Math.floor(remaining / 1000);
    scaleIdx++;
  }

  return `${groups.join(" ")} and ${centsStr}/100***`;
}


