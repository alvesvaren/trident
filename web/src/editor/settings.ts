import { useSyncExternalStore } from "react";

const AUTO_FORMAT_KEY = "trident-auto-format";
const VIM_MODE_KEY = "trident-vim-mode";

function booleanSetting(key: string, defaultValue: boolean) {
  const listeners = new Set<() => void>();
  let value = defaultValue;
  try {
    const stored = localStorage.getItem(key);
    if (stored === "true" || stored === "false") value = stored === "true";
  } catch {
    // Storage unavailable; keep the default for this visit.
  }

  const get = () => value;
  const set = (enabled: boolean) => {
    value = enabled;
    try {
      localStorage.setItem(key, String(enabled));
    } catch {
      // The choice still applies for this visit.
    }
    for (const listener of listeners) listener();
  };
  const use = (): boolean =>
    useSyncExternalStore(listener => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    }, get);

  return { get, set, use };
}

const autoFormat = booleanSetting(AUTO_FORMAT_KEY, true);
const vimMode = booleanSetting(VIM_MODE_KEY, false);

/** Whether finished statements and canvas edits are formatted. On unless the user turned it off. */
export const getAutoFormat = autoFormat.get;
export const setAutoFormat = autoFormat.set;
export const useAutoFormat = autoFormat.use;

/** Whether Vim keybindings are active in the editor. Off unless the user turned them on. */
export const getVimMode = vimMode.get;
export const setVimMode = vimMode.set;
export const useVimMode = vimMode.use;
