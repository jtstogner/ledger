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

