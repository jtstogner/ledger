import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import { ThemeProvider } from "./lib/theme";
import "./index.css";

// Disable all default WebView/browser right-click context menus ("Reload", "Inspect Element", etc.)
// and browser-only reload/inspector shortcuts so Ledger behaves strictly as a native desktop app.
window.addEventListener(
  "contextmenu",
  (e) => {
    e.preventDefault();
  },
  { capture: true }
);

window.addEventListener(
  "keydown",
  (e) => {
    const key = e.key.toLowerCase();
    // Block F5, F12, Ctrl+Shift+I, Ctrl+Shift+J, Ctrl+Shift+C, Ctrl+U
    if (
      e.key === "F5" ||
      e.key === "F12" ||
      ((e.ctrlKey || e.metaKey) &&
        e.shiftKey &&
        (key === "i" || key === "j" || key === "c" || key === "r")) ||
      ((e.ctrlKey || e.metaKey) && key === "u")
    ) {
      e.preventDefault();
      e.stopPropagation();
    }
  },
  { capture: true }
);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ThemeProvider>
      <App />
    </ThemeProvider>
  </React.StrictMode>
);
