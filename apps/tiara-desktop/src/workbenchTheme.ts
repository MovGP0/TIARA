import { useSyncExternalStore } from "react";

const storageKey = "tiara.workbench-theme.v1";
export type Theme = "dark" | "light" | "contrast";

function parse(value: string | null): Theme
{
  return value === "light" || value === "contrast" ? value : "dark";
}

function initialTheme(): Theme
{
  try { return parse(window.localStorage.getItem(storageKey)); }
  catch { return "dark"; }
}

// Keep same-window dialogs in sync even when WebView storage is unavailable.
let current = initialTheme();
const listeners = new Set<() => void>();

function publish(theme: Theme)
{
  if (current === theme) { return; }
  current = theme;
  for (const listener of listeners) { listener(); }
}

function onStorage(event: StorageEvent)
{
  if (event.key === storageKey || event.key === null) { publish(initialTheme()); }
}

function subscribe(notify: () => void)
{
  if (!listeners.size) { window.addEventListener("storage", onStorage); }
  listeners.add(notify);
  return () =>
  {
    listeners.delete(notify);
    if (!listeners.size) { window.removeEventListener("storage", onStorage); }
  };
}

export function useTheme()
{
  return useSyncExternalStore(subscribe, () => current);
}

export function setTheme(theme: Theme)
{
  try { window.localStorage.setItem(storageKey, theme); }
  catch { /* The active session still uses this selection. */ }
  publish(theme);
}
