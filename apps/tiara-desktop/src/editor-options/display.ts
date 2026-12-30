import { useSyncExternalStore } from "react";
import type { DisplayOptions } from "../Schematic";
import { packageNumbersPreference, readTolerancePreference, saveTolerancePreference } from "../workbenchLayout";

const key = "tiara.schematic-display.v1";
function read(): DisplayOptions
{
  let saved: Partial<DisplayOptions> = {};
  try { saved = JSON.parse(localStorage.getItem(key) ?? "{}") ?? {}; }
  catch { /* Use defaults if settings storage is unavailable. */ }
  const values = saved.values !== false;
  return {
    grid: saved.grid !== false, pins: saved.pins !== false, labels: saved.labels !== false,
    values, units: values && saved.units === true, tolerance: values && readTolerancePreference(),
    packageNumbers: packageNumbersPreference.read(),
  };
}

let current = read();
const listeners = new Set<() => void>();
function publish(next: DisplayOptions)
{
  current = next;
  for (const listener of listeners) { listener(); }
}
function reload(event: StorageEvent)
{
  if (event.key === key || event.key === null || event.key.startsWith("tiara.schematic-")) { publish(read()); }
}
function subscribe(listener: () => void)
{
  if (!listeners.size) { window.addEventListener("storage", reload); }
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
    if (!listeners.size) { window.removeEventListener("storage", reload); }
  };
}

export function useDisplayOptions()
{
  return useSyncExternalStore(subscribe, () => current);
}

export function setDisplay(next: DisplayOptions)
{
  if (next.packageNumbers !== current.packageNumbers) { packageNumbersPreference.save(!!next.packageNumbers); }
  if (next.tolerance !== current.tolerance) { saveTolerancePreference(!!next.tolerance); }
  const { grid, pins, labels, values, units } = next;
  try { localStorage.setItem(key, JSON.stringify({ grid, pins, labels, values, units })); }
  catch { /* Continue with the current session's display settings. */ }
  publish(next);
}

export function toggleDisplay(display: DisplayOptions, key: keyof DisplayOptions): DisplayOptions
{
  if (key === "values") { return { ...display, values: !display.values, units: false, tolerance: false }; }
  return { ...display, [key]: !display[key] };
}
