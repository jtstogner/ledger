import React, { useEffect, useRef } from "react";

export interface QbContextMenuItem {
  label: string;
  shortcut?: string;
  icon?: React.ReactNode;
  danger?: boolean;
  disabled?: boolean;
  dividerBefore?: boolean;
  onClick: () => void;
}

interface QuickBooksContextMenuProps {
  x: number;
  y: number;
  title?: string;
  items: QbContextMenuItem[];
  onClose: () => void;
}

export const QuickBooksContextMenu: React.FC<QuickBooksContextMenuProps> = ({
  x,
  y,
  title,
  items,
  onClose,
}) => {
  const menuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const handlePointerDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("mousedown", handlePointerDown);
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("mousedown", handlePointerDown);
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [onClose]);

  const clampedX = Math.min(x, Math.max(16, window.innerWidth - 250));
  const clampedY = Math.min(y, Math.max(16, window.innerHeight - 280));

  return (
    <div
      ref={menuRef}
      style={{ left: clampedX, top: clampedY }}
      className="fixed z-50 w-60 rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 shadow-xl py-1 text-xs select-none"
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      {title && (
        <div className="px-3 py-1.5 text-[10px] font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400 border-b border-slate-100 dark:border-slate-800 truncate">
          {title}
        </div>
      )}
      {items.map((item, idx) => (
        <React.Fragment key={idx}>
          {item.dividerBefore && (
            <div className="my-1 border-t border-slate-200 dark:border-slate-800" />
          )}
          <button
            type="button"
            disabled={item.disabled}
            onClick={() => {
              if (!item.disabled) {
                item.onClick();
                onClose();
              }
            }}
            className={`w-full flex items-center justify-between gap-2 px-3 py-1.5 text-left transition-colors ${
              item.disabled
                ? "opacity-40 cursor-not-allowed text-slate-400"
                : item.danger
                ? "text-rose-600 dark:text-rose-400 hover:bg-rose-50 dark:hover:bg-rose-950/40 cursor-pointer"
                : "text-slate-800 dark:text-slate-200 hover:bg-indigo-50 dark:hover:bg-indigo-950/50 hover:text-indigo-700 dark:hover:text-indigo-300 cursor-pointer"
            }`}
          >
            <span className="flex items-center gap-2 font-medium truncate">
              {item.icon}
              {item.label}
            </span>
            {item.shortcut && (
              <span className="text-[10px] font-mono text-slate-400 dark:text-slate-500 shrink-0">
                {item.shortcut}
              </span>
            )}
          </button>
        </React.Fragment>
      ))}
    </div>
  );
};

