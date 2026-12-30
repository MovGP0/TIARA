import { useSyncExternalStore } from "react";

export type Theme = "dark" | "light" | "contrast";

// Each canvas can opt into a black background without changing the controls.
// Same-window views remain synchronized even with WebView storage disabled.
function preference<T extends string>(key: string, parse: (value: string | null) => T)
{
  function read()
  {
    try { return parse(window.localStorage.getItem(key)); }
    catch { return parse(null); }
  }

  let current = read();
  const listeners = new Set<() => void>();
  function publish(value: T)
  {
    if (current === value) { return; }
    current = value;
    for (const listener of listeners) { listener(); }
  }
  function onStorage(event: StorageEvent)
  {
    if (event.key === key || event.key === null) { publish(read()); }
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
  function set(value: T)
  {
    try { window.localStorage.setItem(key, value); }
    catch { /* The active session still uses this selection. */ }
    publish(value);
  }
  return { subscribe, snapshot: () => current, set };
}

const theme = preference<Theme>("tiara.workbench-theme.v1", value =>
  value === "light" || value === "contrast" ? value : "dark");

export const setTheme = theme.set;

// Mirror the native preference for detached canvases and other open WebViews.
const wheel = preference("tiara.mouse-wheel.v1", value => value === "scroll" ? "scroll" : "zoom");
let wheelRevision = 0;
export function setWheelZoom(enabled: boolean)
{
  wheelRevision++;
  wheel.set(enabled ? "zoom" : "scroll");
}

export async function restoreWheelZoom(read: () => Promise<{ mouseWheelZooming?: boolean }>)
{
  const revision = wheelRevision;
  const options = await read();
  if (revision === wheelRevision && typeof options?.mouseWheelZooming === "boolean")
  {
    setWheelZoom(options.mouseWheelZooming);
  }
}

export function useWheelZoom()
{
  return useSyncExternalStore(wheel.subscribe, wheel.snapshot) === "zoom";
}

export function useTheme()
{
  return useSyncExternalStore(theme.subscribe, theme.snapshot);
}

const background = (value: string | null) => value === "black" ? "black" : "theme";
const canvases = {
  schematic: preference("tiara.schematic-background.v1", background),
  results: preference("tiara.results-background.v1", background),
};

export function useBlackCanvas(name: keyof typeof canvases)
{
  const store = canvases[name];
  const black = useSyncExternalStore(store.subscribe, store.snapshot) === "black";
  return { black, toggle: () => store.set(black ? "theme" : "black") };
}
