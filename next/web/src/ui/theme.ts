import { useSyncExternalStore } from "react";

export type Theme = "light" | "dark";

/** The key the previous app saved under, so a chosen theme carries over. */
const STORAGE_KEY = "trident-theme";
const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

function stored(): Theme | null {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return value === "light" || value === "dark" ? value : null;
  } catch {
    return null;
  }
}

let chosen = stored();
const listeners = new Set<() => void>();

const current = (): Theme => chosen ?? (darkQuery.matches ? "dark" : "light");

function apply() {
  document.documentElement.dataset.theme = current();
  for (const listener of listeners) listener();
}

darkQuery.addEventListener("change", apply);
apply();

export function setTheme(theme: Theme) {
  chosen = theme;
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // The choice still applies for this visit.
  }
  apply();
}

/** The active theme: the user's choice, or the system's. */
export function useTheme(): Theme {
  return useSyncExternalStore(
    listener => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    current,
  );
}
