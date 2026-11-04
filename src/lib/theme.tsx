import React, {
  createContext,
  useContext,
  useEffect,
  useState,
} from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ledgerApi } from "./api";

export type ThemeMode = "system" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";

interface ThemeContextValue {
  mode: ThemeMode;
  resolvedTheme: ResolvedTheme;
  setMode: (mode: ThemeMode) => void;
}

const ThemeContext = createContext<ThemeContextValue>({
  mode: "system",
  resolvedTheme: "light",
  setMode: () => {},
});

export const ThemeProvider: React.FC<{ children: React.ReactNode }> = ({
  children,
}) => {
  const [mode, setMode] = useState<ThemeMode>("system");
  const [osTheme, setOsTheme] = useState<ResolvedTheme>(() => {
    if (
      typeof window !== "undefined" &&
      window.matchMedia &&
      window.matchMedia("(prefers-color-scheme: dark)").matches
    ) {
      return "dark";
    }
    return "light";
  });

  // Listen to OS theme via Rust gsettings/window.theme(), Tauri window event, and CSS media query
  useEffect(() => {
    let active = true;

    const checkOsTheme = async () => {
      try {
        const detected = await ledgerApi.getOsTheme();
        if (active && (detected === "light" || detected === "dark")) {
          setOsTheme(detected);
        }
      } catch {
        // Fallback to matchMedia if outside Tauri
        if (active && window.matchMedia) {
          setOsTheme(
            window.matchMedia("(prefers-color-scheme: dark)").matches
              ? "dark"
              : "light"
          );
        }
      }
    };

    checkOsTheme();
    const pollId = window.setInterval(checkOsTheme, 1000);

    const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
    const handleMediaChange = (e: MediaQueryListEvent) => {
      if (active) setOsTheme(e.matches ? "dark" : "light");
    };
    mediaQuery.addEventListener("change", handleMediaChange);

    let unlistenTauri: (() => void) | null = null;
    try {
      getCurrentWindow()
        .onThemeChanged(({ payload }) => {
          if (active && (payload === "light" || payload === "dark")) {
            setOsTheme(payload);
          }
        })
        .then((fn) => {
          unlistenTauri = fn;
        })
        .catch(() => {});
    } catch {
      // ignore if window handle unavailable
    }

    return () => {
      active = false;
      window.clearInterval(pollId);
      mediaQuery.removeEventListener("change", handleMediaChange);
      if (unlistenTauri) unlistenTauri();
    };
  }, []);

  const resolvedTheme: ResolvedTheme = mode === "system" ? osTheme : mode;

  useEffect(() => {
    const root = document.documentElement;
    root.classList.remove("light", "dark");
    root.classList.add(resolvedTheme);
    root.style.colorScheme = resolvedTheme;
  }, [resolvedTheme]);

  return (
    <ThemeContext.Provider value={{ mode, resolvedTheme, setMode }}>
      {children}
    </ThemeContext.Provider>
  );
};

export function useTheme() {
  return useContext(ThemeContext);
}

