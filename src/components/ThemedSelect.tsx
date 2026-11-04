import React, { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ChevronDown, Check, Search } from "lucide-react";
import {
  AccountType,
  AccountWithBalance,
  formatCents,
} from "../types/ledger";

export interface SelectOption {
  value: string;
  label: string;
  code?: string;
  badge?: string;
  badgeColorClass?: string;
  sublabel?: string;
  description?: string;
  group?: string;
}

interface ThemedSelectProps {
  value: string;
  onChange: (value: string) => void;
  options: SelectOption[];
  placeholder?: string;
  searchable?: boolean;
  className?: string;
  size?: "sm" | "md";
}

export const ThemedSelect: React.FC<ThemedSelectProps> = ({
  value,
  onChange,
  options,
  placeholder = "Select...",
  searchable = true,
  className = "",
  size = "sm",
}) => {
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState("");
  const [menuRect, setMenuRect] = useState<{
    top: number;
    left: number;
    width: number;
  } | null>(null);

  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  const selectedOption = useMemo(
    () => options.find((o) => o.value === value) ?? null,
    [options, value]
  );

  const filteredOptions = useMemo(() => {
    if (!search.trim()) return options;
    const q = search.trim().toLowerCase();
    return options.filter(
      (o) =>
        o.label.toLowerCase().includes(q) ||
        o.value.toLowerCase().includes(q) ||
        (o.code && o.code.toLowerCase().includes(q)) ||
        (o.badge && o.badge.toLowerCase().includes(q)) ||
        (o.sublabel && o.sublabel.toLowerCase().includes(q)) ||
        (o.description && o.description.toLowerCase().includes(q))
    );
  }, [options, search]);

  const updatePosition = () => {
    if (!triggerRef.current) return;
    const rect = triggerRef.current.getBoundingClientRect();
    const viewportHeight = window.innerHeight;
    const estimatedMenuHeight = 280;
    const flipUp =
      rect.bottom + estimatedMenuHeight > viewportHeight &&
      rect.top > estimatedMenuHeight;

    setMenuRect({
      top: flipUp ? rect.top - 6 : rect.bottom + 4,
      left: rect.left,
      width: Math.max(rect.width, 280),
    });
  };

  const toggleOpen = () => {
    if (!open) {
      updatePosition();
      setSearch("");
      setOpen(true);
    } else {
      setOpen(false);
    }
  };

  useEffect(() => {
    if (!open) return;
    setTimeout(() => {
      searchInputRef.current?.focus();
    }, 10);

    const handleOutside = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        triggerRef.current?.contains(target) ||
        menuRef.current?.contains(target)
      ) {
        return;
      }
      setOpen(false);
    };

    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpen(false);
      }
    };

    const handleScrollOrResize = () => {
      updatePosition();
    };

    window.addEventListener("mousedown", handleOutside);
    window.addEventListener("keydown", handleKey);
    window.addEventListener("scroll", handleScrollOrResize, true);
    window.addEventListener("resize", handleScrollOrResize);

    return () => {
      window.removeEventListener("mousedown", handleOutside);
      window.removeEventListener("keydown", handleKey);
      window.removeEventListener("scroll", handleScrollOrResize, true);
      window.removeEventListener("resize", handleScrollOrResize);
    };
  }, [open]);

  const paddingClass =
    size === "md" ? "px-3.5 py-2 text-sm" : "px-2.5 py-1.5 text-xs";

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        onClick={toggleOpen}
        className={`w-full flex items-center justify-between gap-2 bg-slate-950 border ${
          open
            ? "border-emerald-500 ring-1 ring-emerald-500/30"
            : "border-slate-800 hover:border-slate-700"
        } rounded-lg ${paddingClass} text-left transition-colors cursor-pointer ${className}`}
      >
        <div className="flex items-center gap-2 min-w-0 truncate">
          {selectedOption ? (
            <>
              {selectedOption.code && (
                <span className="font-mono font-semibold text-emerald-400 shrink-0">
                  {selectedOption.code}
                </span>
              )}
              <span className="text-slate-100 font-medium truncate">
                {selectedOption.label}
              </span>
              {selectedOption.badge && (
                <span
                  className={`text-[10px] px-1.5 py-0.5 rounded font-medium shrink-0 ${
                    selectedOption.badgeColorClass ??
                    "bg-slate-800 text-slate-300"
                  }`}
                >
                  {selectedOption.badge}
                </span>
              )}
            </>
          ) : (
            <span className="text-slate-500 truncate">{placeholder}</span>
          )}
        </div>
        <ChevronDown
          className={`w-3.5 h-3.5 text-slate-400 shrink-0 transition-transform ${
            open ? "rotate-180 text-emerald-400" : ""
          }`}
        />
      </button>

      {open &&
        menuRect &&
        createPortal(
          <div
            ref={menuRef}
            style={{
              position: "fixed",
              top: menuRect.top,
              left: menuRect.left,
              width: menuRect.width,
              zIndex: 9999,
            }}
            className="bg-slate-900 border border-slate-700 rounded-xl shadow-2xl overflow-hidden flex flex-col max-h-72"
          >
            {searchable && (
              <div className="p-2 bg-slate-950 border-b border-slate-800 flex items-center gap-2">
                <Search className="w-3.5 h-3.5 text-slate-400 shrink-0 ml-1" />
                <input
                  ref={searchInputRef}
                  type="text"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="Search by name, code, or description..."
                  className="w-full bg-transparent text-xs text-slate-100 placeholder-slate-500 focus:outline-none"
                />
              </div>
            )}

            <div className="overflow-y-auto divide-y divide-slate-800/50 py-1">
              {filteredOptions.length === 0 ? (
                <div className="py-4 px-3 text-center text-xs text-slate-500">
                  No matching options
                </div>
              ) : (
                filteredOptions.map((opt) => {
                  const isSelected = opt.value === value;
                  return (
                    <button
                      key={opt.value || "__empty__"}
                      type="button"
                      onClick={() => {
                        onChange(opt.value);
                        setOpen(false);
                      }}
                      className={`w-full px-3 py-2 text-left flex items-center justify-between gap-2 text-xs transition-colors cursor-pointer ${
                        isSelected
                          ? "bg-emerald-500/15 text-emerald-200"
                          : "text-slate-200 hover:bg-slate-800"
                      }`}
                    >
                      <div className="flex items-center gap-2 min-w-0 truncate">
                        {opt.code && (
                          <span className="font-mono font-semibold text-emerald-400 shrink-0 w-11">
                            {opt.code}
                          </span>
                        )}
                        <span className="truncate font-medium">
                          {opt.label}
                        </span>
                      </div>

                      <div className="flex items-center gap-2 shrink-0">
                        {opt.sublabel && (
                          <span className="font-mono text-[11px] text-slate-400 tabular-nums">
                            {opt.sublabel}
                          </span>
                        )}
                        {opt.badge && (
                          <span
                            className={`text-[10px] px-1.5 py-0.5 rounded font-medium ${
                              opt.badgeColorClass ??
                              "bg-slate-800 text-slate-400"
                            }`}
                          >
                            {opt.badge}
                          </span>
                        )}
                        {isSelected && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </div>
                    </button>
                  );
                })
              )}
            </div>
          </div>,
          document.body
        )}
    </>
  );
};

const TYPE_PILL_CLASSES: Record<AccountType, string> = {
  Asset: "bg-emerald-500/15 text-emerald-300",
  Liability: "bg-amber-500/15 text-amber-300",
  Equity: "bg-indigo-500/15 text-indigo-300",
  Revenue: "bg-sky-500/15 text-sky-300",
  Expense: "bg-rose-500/15 text-rose-300",
};

interface AccountSelectProps {
  accounts: AccountWithBalance[];
  value: string;
  onChange: (accountId: string) => void;
  placeholder?: string;
  showBalance?: boolean;
  allowEmpty?: boolean;
  emptyLabel?: string;
  size?: "sm" | "md";
  className?: string;
}

export const AccountSelect: React.FC<AccountSelectProps> = ({
  accounts,
  value,
  onChange,
  placeholder = "Select Account...",
  showBalance = false,
  allowEmpty = false,
  emptyLabel = "— Top-Level Account —",
  size = "sm",
  className = "",
}) => {
  const options: SelectOption[] = useMemo(() => {
    const list: SelectOption[] = [];
    if (allowEmpty) {
      list.push({
        value: "",
        label: emptyLabel,
      });
    }
    for (const a of accounts) {
      list.push({
        value: a.account.id,
        code: a.account.code,
        label: a.account.name,
        badge: a.account.account_type,
        badgeColorClass: TYPE_PILL_CLASSES[a.account.account_type],
        sublabel: showBalance ? formatCents(a.balance_cents) : undefined,
        description: `${a.account.description} ${a.account.account_subtype}`,
      });
    }
    return list;
  }, [accounts, allowEmpty, emptyLabel, showBalance]);

  return (
    <ThemedSelect
      value={value}
      onChange={onChange}
      options={options}
      placeholder={placeholder}
      searchable={true}
      size={size}
      className={className}
    />
  );
};

