import { useSyncExternalStore } from "react";

const AUTO_FORMAT_KEY = "trident-auto-format";
const listeners = new Set<() => void>();

function readAutoFormat(): boolean {
  try {
    return localStorage.getItem(AUTO_FORMAT_KEY) !== "false";
  } catch {
    return true;
  }
}

let autoFormat = readAutoFormat();

/** Whether finished statements and canvas edits are formatted. On unless the user turned it off. */
export const getAutoFormat = () => autoFormat;

export function setAutoFormat(enabled: boolean) {
  autoFormat = enabled;
  try {
    localStorage.setItem(AUTO_FORMAT_KEY, String(enabled));
  } catch {
    // The choice still applies for this visit.
  }
  for (const listener of listeners) listener();
}

export function useAutoFormat(): boolean {
  return useSyncExternalStore(listener => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  }, getAutoFormat);
}
